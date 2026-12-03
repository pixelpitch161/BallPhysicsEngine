//! The light on a Light scene's stage (plan decision 7): a thread of its own owns a `LightEngine` made on the window's
//! graphics card and draws the newest request: a new one is cleared and drawn as one Draft pass, then passes of the same
//! size are added until [`CLEAN_SAMPLES`] samples are in, and after every pass the picture is copied into a texture the
//! stage shows. The window never waits on a pass.
//!
//! When the stage's picture is clean and nothing new is asked, the thread draws the small pictures the chips and the
//! material list show (part 3 decision 25), one at a time, newest asks last.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use bpe_gfx::wgpu;
use bpe_kit::things::light_table::{LightSetup, PX_PER_M, to_metres};
use bpe_light::{FrameDesc, LightEngine, Quality, View};
use glam::Vec2;

/// Samples a still picture gathers before it is clean: a final's.
pub const CLEAN_SAMPLES: u32 = 256;
/// The stage's exposure (the Camera's Exposure card comes in part 5).
pub const STAGE_EXPOSURE: f32 = 1.0;
/// How long the thread rests between passes, so the window's own frames get the card.
const BETWEEN_PASSES: Duration = Duration::from_millis(2);
/// A chip's picture's side, pixels.
pub const THUMB_PX: u32 = 128;
/// Samples a chip's picture gathers.
const THUMB_SAMPLES: u32 = 64;

/// A small picture asked for: its name, the scene and the part of the table it shows.
#[derive(Clone, Debug)]
pub struct ThumbAsk {
    pub key: String,
    pub setup: Arc<LightSetup>,
    pub view: View,
}

/// What the stage asks the light to draw.
#[derive(Clone, Debug)]
pub struct LightRequest {
    /// The scene as the light engine wants it (shared with the stage: a request costs no copy).
    pub setup: Arc<LightSetup>,
    /// The picture's size; the width a multiple of `bpe_light::PICTURE_ALIGN`.
    pub size: (u32, u32),
    /// The part of the table the picture covers: its lowest corner and size, screen pixels, y down.
    pub seen: (Vec2, Vec2),
    /// The video's frame number: it picks the light's paths (part 4).
    pub frame: u64,
}

impl LightRequest {
    /// Whether `other` asks for the same picture.
    fn same(&self, other: &LightRequest) -> bool {
        self.setup.print == other.setup.print
            && self.size == other.size
            && self.seen == other.seen
            && self.frame == other.frame
    }
}

/// The picture the light last drew.
#[derive(Clone, Debug)]
pub struct Shown {
    pub texture: wgpu::Texture,
    /// Moves whenever `texture` is a new one: each new request draws into a texture of its own, and only its later
    /// passes write into it again, so a picture is never drawn over a part of the table it doesn't show.
    pub generation: u64,
    pub print: u64,
    pub size: (u32, u32),
    pub seen: (Vec2, Vec2),
    /// Samples in it.
    pub samples: u32,
}

/// How far the newest request's picture has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gathered {
    /// Nothing drawn of it yet.
    Waiting,
    /// One Draft pass.
    Draft,
    /// More, this share of the way to clean.
    Gathering(f32),
    Clean,
    /// The thread stopped: the card had a problem.
    Stopped,
}

/// The light's thread.
pub struct LightJob {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    stop: AtomicBool,
    failed: AtomicBool,
    request: Mutex<Option<LightRequest>>,
    /// Bumped by each new request, so the thread sees one as new even when it asks for the same picture again.
    asked: AtomicU64,
    shown: Mutex<Option<Shown>>,
    /// Small pictures waiting to be drawn, and those drawn and not yet taken.
    thumbs_wanted: Mutex<Vec<ThumbAsk>>,
    thumbs_made: Mutex<Vec<(String, wgpu::Texture)>>,
}

impl LightJob {
    /// Starts the thread on `device` and `queue` (the window's card).
    pub fn start(device: &wgpu::Device, queue: &wgpu::Queue) -> LightJob {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            request: Mutex::new(None),
            asked: AtomicU64::new(0),
            shown: Mutex::new(None),
            thumbs_wanted: Mutex::new(Vec::new()),
            thumbs_made: Mutex::new(Vec::new()),
        });
        let (device, queue, theirs) = (device.clone(), queue.clone(), shared.clone());
        let thread = std::thread::Builder::new()
            .name("light".into())
            .spawn(move || {
                crate::thread_priority::set_this_thread(crate::thread_priority::Priority::Low);
                let run = std::panic::catch_unwind(AssertUnwindSafe(|| work(&device, &queue, &theirs)));
                if run.is_err() {
                    theirs.failed.store(true, Ordering::Release);
                }
            })
            .ok();
        if thread.is_none() {
            shared.failed.store(true, Ordering::Release);
        }
        LightJob { shared, thread }
    }

    /// Asks for `request`'s picture, in place of any request not yet started.
    pub fn ask(&self, request: LightRequest) {
        if let Ok(mut held) = self.shared.request.lock() {
            if held.as_ref().is_some_and(|r| r.same(&request)) {
                return;
            }
            *held = Some(request);
            self.shared.asked.fetch_add(1, Ordering::AcqRel);
        }
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// Asks for a small picture, drawn when the stage's picture is clean.
    pub fn ask_thumb(&self, ask: ThumbAsk) {
        if let Ok(mut wanted) = self.shared.thumbs_wanted.lock() {
            wanted.push(ask);
        }
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// The small pictures drawn since the last call: each one's name and texture.
    pub fn take_thumbs(&self) -> Vec<(String, wgpu::Texture)> {
        self.shared.thumbs_made.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default()
    }

    /// The picture drawn last, if any.
    pub fn shown(&self) -> Option<Shown> {
        self.shared.shown.lock().ok().and_then(|s| s.clone())
    }

    /// How far the newest request's picture has come.
    pub fn gathered(&self) -> Gathered {
        if self.failed() {
            return Gathered::Stopped;
        }
        let request = self.shared.request.lock().ok().and_then(|r| r.clone());
        let (Some(request), Some(shown)) = (request, self.shown()) else { return Gathered::Waiting };
        if shown.print != request.setup.print || shown.size != request.size || shown.seen != request.seen {
            Gathered::Waiting
        } else if shown.samples >= CLEAN_SAMPLES {
            Gathered::Clean
        } else if shown.samples <= Quality::Draft.samples() {
            Gathered::Draft
        } else {
            Gathered::Gathering(shown.samples as f32 / CLEAN_SAMPLES as f32)
        }
    }

    /// Whether the newest request's picture is still being drawn.
    pub fn busy(&self) -> bool {
        matches!(self.gathered(), Gathered::Waiting | Gathered::Draft | Gathered::Gathering(_))
            && self.shared.request.lock().is_ok_and(|r| r.is_some())
    }

    /// Whether the thread stopped by a fault.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Acquire)
    }
}

impl Drop for LightJob {
    /// Stops the thread and waits for it to finish the pass it is on, so it never outlives the window's card.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

/// The part of the table `seen` (screen pixels, y down) as the engine's view (metres, y up).
pub fn view_of(seen: (Vec2, Vec2)) -> View {
    let (lo, size) = seen;
    View { centre: to_metres(lo + size / 2.0), height: size.y / PX_PER_M }
}

/// The thread's loop: draws the newest request, then gathers it until clean, then waits for another.
fn work(device: &wgpu::Device, queue: &wgpu::Queue, shared: &Shared) {
    let mut engine = LightEngine::new(device.clone(), queue.clone());
    engine.set_exposure(STAGE_EXPOSURE);
    // The request being drawn, the ask it came with, its frame and the samples in.
    let mut current: Option<(LightRequest, u64, FrameDesc, u32)> = None;
    let mut texture: Option<(wgpu::Texture, u64)> = None;
    let mut generation = 0;
    while !shared.stop.load(Ordering::Acquire) {
        let asked = shared.asked.load(Ordering::Acquire);
        let newest = shared.request.lock().ok().and_then(|r| r.clone());
        let fresh = match (&current, &newest) {
            (_, None) => None,
            (Some((_, at, ..)), Some(_)) if *at == asked => None,
            (_, Some(r)) => Some(r.clone()),
        };
        let started = fresh.is_some();
        if let Some(request) = fresh {
            let draft = Quality::Draft;
            let scene = &request.setup.scene;
            let mut frame = FrameDesc::new(scene, request.size.0, request.size.1, draft.samples());
            frame.view = view_of(request.seen);
            frame.scatter_samples = draft.scatter_samples();
            frame.exposure = STAGE_EXPOSURE;
            frame.frame = request.frame;
            engine.draw(scene, &frame);
            current = Some((request, asked, frame, draft.samples()));
        } else if let Some((request, _, frame, samples)) = current.as_mut()
            && *samples < CLEAN_SAMPLES
        {
            engine.add_pass(&request.setup.scene, frame);
            *samples += frame.samples;
        } else {
            let thumb = shared.thumbs_wanted.lock().ok().and_then(|mut w| (!w.is_empty()).then(|| w.remove(0)));
            match thumb {
                Some(ask) => {
                    let texture = draw_thumb(device, &mut engine, &ask);
                    if let Ok(mut made) = shared.thumbs_made.lock() {
                        made.push((ask.key, texture));
                    }
                    std::thread::sleep(BETWEEN_PASSES);
                }
                None => std::thread::park_timeout(Duration::from_millis(100)),
            }
            continue;
        }
        let Some((request, _, _, samples)) = &current else { continue };
        let size = request.size;
        if started || texture.as_ref().is_none_or(|(t, _)| (t.width(), t.height()) != size) {
            generation += 1;
            texture = Some((picture_texture(device, size), generation));
        }
        let (tex, generation) = texture.as_ref().expect("just made");
        engine.picture_into(tex);
        let shown = Shown {
            texture: tex.clone(),
            generation: *generation,
            print: request.setup.print,
            size,
            seen: request.seen,
            samples: *samples,
        };
        if let Ok(mut held) = shared.shown.lock() {
            *held = Some(shown);
        }
        std::thread::sleep(BETWEEN_PASSES);
    }
}

/// Draws a small picture at [`THUMB_SAMPLES`], exposed to sit well whatever its light (a laser's line, a lamp's glow).
fn draw_thumb(device: &wgpu::Device, engine: &mut LightEngine, ask: &ThumbAsk) -> wgpu::Texture {
    let scene = &ask.setup.scene;
    let good = Quality::Good;
    let mut frame = FrameDesc::new(scene, THUMB_PX, THUMB_PX, good.samples());
    frame.view = ask.view;
    frame.scatter_samples = good.scatter_samples();
    engine.draw(scene, &frame);
    for _ in 1..THUMB_SAMPLES / good.samples() {
        engine.add_pass(scene, &frame);
    }
    let exposure = bpe_light::measure::exposure_for(&engine.sums()).clamp(0.25, 8.0);
    engine.set_exposure(exposure);
    let texture = picture_texture(device, (THUMB_PX, THUMB_PX));
    engine.picture_into(&texture);
    engine.set_exposure(STAGE_EXPOSURE);
    texture
}

/// A texture the stage shows the light in.
fn picture_texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("light stage picture"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_kit::things::light_table::new_light_scene;
    use std::time::Instant;

    /// The new Light scene's setup.
    fn new_scene() -> LightSetup {
        let reg = bpe_kit::registry();
        let scene = new_light_scene(&reg, "");
        LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap()
    }

    fn whole() -> (Vec2, Vec2) {
        (Vec2::new(-540.0, -960.0), Vec2::new(1080.0, 1920.0))
    }

    fn request(setup: &LightSetup, size: (u32, u32)) -> LightRequest {
        LightRequest { setup: Arc::new(setup.clone()), size, seen: whole(), frame: 0 }
    }

    /// Waits up to a minute for `done`.
    fn wait(job: &LightJob, done: impl Fn(&LightJob) -> bool) {
        let since = Instant::now();
        while !done(job) {
            assert!(!job.failed(), "the light stopped");
            assert!(since.elapsed() < Duration::from_secs(60), "waited a minute: {:?}", job.gathered());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Reads a texture back as RGBA8 bytes.
    fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
        let (w, h) = (texture.width(), texture.height());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(w * h * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        buffer.slice(..).get_mapped_range().expect("mapped").to_vec()
    }

    #[test]
    fn the_light_gathers_until_clean() {
        let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
        let setup = new_scene();
        let job = LightJob::start(&device, &queue);
        assert_eq!(job.gathered(), Gathered::Waiting);
        job.ask(request(&setup, (128, 224)));
        wait(&job, |j| j.gathered() == Gathered::Clean);
        let shown = job.shown().unwrap();
        assert_eq!((shown.samples, shown.print, shown.size), (CLEAN_SAMPLES, setup.print, (128, 224)));
        assert!(!job.busy());
        let bytes = read(&device, &queue, &shown.texture);
        assert!(bytes.chunks(4).any(|p| p[0] > 40 || p[1] > 40 || p[2] > 40), "the light shows");
    }

    #[test]
    fn the_newest_request_wins() {
        let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
        let reg = bpe_kit::registry();
        let mut scene = new_light_scene(&reg, "");
        let job = LightJob::start(&device, &queue);
        let mut last = 0;
        for x in 0..6 {
            scene.things.get_mut(&scene.order[3]).unwrap().transform.position.x = x as f32 * 10.0;
            let setup = LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap();
            job.ask(request(&setup, (128, 224)));
            last = setup.print;
        }
        wait(&job, |j| j.shown().is_some_and(|s| s.print == last) && j.gathered() != Gathered::Waiting);
        wait(&job, |j| j.gathered() == Gathered::Clean);
        assert_eq!(job.shown().unwrap().print, last, "an older picture never comes after the newest");
    }

    #[test]
    fn a_new_size_starts_over() {
        let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
        let setup = new_scene();
        let job = LightJob::start(&device, &queue);
        job.ask(request(&setup, (128, 224)));
        wait(&job, |j| j.shown().is_some());
        let first = job.shown().unwrap().generation;
        wait(&job, |j| j.shown().is_some_and(|s| s.samples > Quality::Draft.samples()));
        assert_eq!(job.shown().unwrap().generation, first, "later passes of a request write into its texture");
        job.ask(request(&setup, (64, 112)));
        wait(&job, |j| j.shown().is_some_and(|s| s.size == (64, 112)));
        let shown = job.shown().unwrap();
        assert_ne!(shown.generation, first, "a new request draws into a texture of its own");
        assert!(shown.samples < CLEAN_SAMPLES || job.gathered() == Gathered::Clean);
        wait(&job, |j| j.gathered() == Gathered::Clean);
    }

    #[test]
    fn letting_the_job_go_stops_its_thread() {
        let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
        let setup = new_scene();
        let job = LightJob::start(&device, &queue);
        job.ask(request(&setup, (128, 224)));
        let since = Instant::now();
        drop(job);
        assert!(since.elapsed() < Duration::from_secs(10), "the thread ends after the pass it is on");
    }

    #[test]
    fn the_view_is_the_seen_part_in_metres() {
        let v = view_of(whole());
        assert_eq!((v.centre, v.height), (Vec2::ZERO, 1.0));
        let v = view_of((Vec2::new(0.0, -960.0), Vec2::new(540.0, 960.0)));
        assert_eq!((v.centre, v.height), (Vec2::new(0.140625, 0.25), 0.5));
    }
}

#[cfg(test)]
mod thumb_tests {
    use super::*;
    use bpe_kit::things::light_table::palette;

    #[test]
    fn small_pictures_are_drawn_when_the_stage_is_clean() {
        let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
        let reg = bpe_kit::registry();
        let job = LightJob::start(&device, &queue);
        let ready = palette::find("prism").unwrap();
        let scene = palette::picture_scene(&reg, &ready);
        let setup = Arc::new(LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap());
        let side = palette::PICTURE_PX;
        let view = view_of((Vec2::splat(-side / 2.0), Vec2::splat(side)));
        job.ask_thumb(ThumbAsk { key: "chip:prism".into(), setup, view });
        let since = std::time::Instant::now();
        let made = loop {
            let made = job.take_thumbs();
            if !made.is_empty() {
                break made;
            }
            assert!(since.elapsed() < Duration::from_secs(60), "no picture in a minute");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(made[0].0, "chip:prism");
        assert_eq!((made[0].1.width(), made[0].1.height()), (THUMB_PX, THUMB_PX));
    }
}
