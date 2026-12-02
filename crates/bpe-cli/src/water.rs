//! A Water scene's video (Water mode part 8): the camera's shot at each video frame's water time,
//! drawn in the scene's look (part 6) from the scene's final take, its drops moved on
//! to the exact moment, with a silent track. The final is never worked out again here, only read;
//! a missing final is made first when asked (the command line), and the draft is exported only when
//! asked for by name.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bpe_gfx::yuv::PixelLayout;
use bpe_water::copies::Copies;

use anyhow::Context;
use bpe_core::{Registry, Resolved, Scene, Settings, ThingId};
use bpe_gfx::{Readback, wgpu};
use bpe_kit::things::water::camera::{FollowData, Shots};
use bpe_kit::things::water::draft::{DRAFT_MOST, Speeds, WaterSetup};
use bpe_kit::things::water::finals::{Finals, Status};
use bpe_kit::things::water::look::look_of;
use bpe_kit::things::water::make::{MakeFinal, MakeProgress, this_card};
use bpe_kit::{Kit, SceneSettings};
use bpe_water::draw::wet::HeldWet;
use bpe_water::draw::{LookDraw, LookGpu, StoredDrops, View, WetField};
use bpe_water::follow::{FollowFrame, FollowGrid, Summary};
use bpe_water::take::{Chunk, FrameCodec, TakeFrame, chunk};
use bpe_water::{Movers, Pose, SolidField, Water, WaterGpu};
use glam::Vec2;

use crate::{CANCELLED, ExportOptions, FRAMES_IN_FLIGHT, Picture, output_size};

/// What a Water scene's export says when the final doesn't cover the video.
pub const FINAL_MISSING: &str = "The final isn't made for the whole video yet: make it first, or export the draft.";
/// What Preview final frame says at a moment the final hasn't made.
pub const FRAME_NOT_MADE: &str =
    "This moment of the final isn't made yet: press Make final, or see the draft on the stage.";

/// Where a Water scene's pictures come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaterSource {
    /// The final (made first when `make`, else refused when it doesn't cover the video).
    #[default]
    Final,
    MakeFinal,
    /// The draft, worked out as the stage plays it.
    Draft,
}

/// A Water scene's video: its settings, its water length and its Speed.
pub struct WaterVideo {
    pub resolved: Resolved,
    pub settings: SceneSettings,
    pub speeds: Speeds,
}

impl WaterVideo {
    pub fn of(scene: &Scene, kit: &Kit) -> anyhow::Result<WaterVideo> {
        let resolved = bpe_kit::resolve_scene(scene, &kit.registry);
        let root = resolved.things.get(&ThingId::ROOT).context("the scene has no root")?;
        let settings = SceneSettings::from_params(&root.params);
        let speeds = Speeds::of(scene, &resolved, f64::from(settings.duration.max(0.0)));
        Ok(WaterVideo { resolved, settings, speeds })
    }

    /// The water seconds the scene plays (its Length).
    pub fn length(&self) -> f64 {
        f64::from(self.settings.duration.max(0.0))
    }

    /// The video's seconds (longer with slow motion and Un-mix).
    pub fn video_seconds(&self) -> f64 {
        self.speeds.video_length(self.length())
    }

    /// The video's frames.
    pub fn frames(&self) -> u32 {
        (self.video_seconds() * f64::from(self.settings.fps.max(1))).round().max(1.0) as u32
    }

    /// The scene's final.
    pub fn final_of(&self, scene: &Scene) -> MakeFinal {
        MakeFinal::of(scene, &self.resolved, self.length())
    }
}

/// The camera's keyed 9:16 shot at water time `tau` (its Position and Zoom then, with no follow): its
/// middle and its size, in world pixels.
pub fn shot_at(scene: &Scene, reg: &Registry, tau: f64) -> (Vec2, Vec2) {
    let (centre, zoom) = bpe_kit::things::water::camera::keyed_at(scene, reg, tau);
    (centre, bpe_kit::modules::water::SCREEN / zoom)
}

/// What a draft export of a course too big for the card says (a Final's says to pick a coarser Final detail).
pub const DRAFT_TOO_BIG: &str =
    "This course is too big for this graphics card at this detail: pick a coarser Draft detail or fewer screens.";

/// The camera's 9:16 shot at water time `tau` as a `width` x `height` picture, following the water
/// as `data` has it (part 9c; the keyed shot without, or with Follow off).
pub fn shot_view_following(
    scene: &Scene,
    reg: &Registry,
    tau: f64,
    (width, height): (u32, u32),
    shots: &mut Shots,
    data: Option<FollowData>,
) -> View {
    let (centre, shot) = shots.shot_at(scene, reg, tau, data);
    View { lo: centre - shot / 2.0, scale: width as f32 / shot.x, width, height }
}

/// The world box `view` shows, lo and hi: where a Sun's light comes in from (R3).
fn seen(view: &View) -> (Vec2, Vec2) {
    (view.lo, view.lo + Vec2::new(view.width as f32, view.height as f32) / view.scale.max(1e-6))
}

/// Reads a take's moments by water time, keeping the chunks it read last open.
pub struct TakeReader {
    dir: PathBuf,
    layout: bpe_water::Layout,
    good: u32,
    chunks: Vec<(u32, Chunk)>,
    codec: FrameCodec,
    /// The wet marks of the chunk read last (`None`: none there).
    wet: Option<(u32, Option<Arc<Vec<u32>>>)>,
    /// The take's print, and what the camera follows at the end of each frame it made (read once).
    print: u64,
    follow: Option<Arc<Vec<FollowFrame>>>,
}

impl TakeReader {
    /// The take `status` names, its first `status.good` frames to be read.
    pub fn open(finals: &Finals, status: &Status) -> Option<TakeReader> {
        let take = status.take.as_ref()?;
        Some(TakeReader {
            dir: finals.take_dir(take.print),
            layout: take.layout(),
            good: status.good,
            chunks: Vec::new(),
            codec: FrameCodec::new(),
            wet: None,
            print: take.print,
            follow: None,
        })
    }

    /// What the camera follows at the end of each frame the take made (part 9c), from its chunks'
    /// follow maps, read the first time it is asked for. A chunk whose maps don't read ends it: the
    /// camera holds its last shot from there.
    pub fn follow(&mut self) -> Arc<Vec<FollowFrame>> {
        if let Some(f) = &self.follow {
            return f.clone();
        }
        let mut summary = Summary::new(FollowGrid::of(&self.layout));
        for second in 0..self.good.div_ceil(60) {
            let Ok(maps) = chunk::read_follow(&self.dir, second) else { break };
            for m in maps.iter().filter(|m| m.frame < self.good) {
                summary.push(m);
            }
        }
        let frames = Arc::new(summary.frames().to_vec());
        self.follow = Some(frames.clone());
        frames
    }

    /// The take's print.
    pub fn print(&self) -> u64 {
        self.print
    }

    pub fn layout(&self) -> bpe_water::Layout {
        self.layout
    }

    fn chunk(&mut self, second: u32) -> anyhow::Result<&mut Chunk> {
        if let Some(i) = self.chunks.iter().position(|c| c.0 == second) {
            return Ok(&mut self.chunks[i].1);
        }
        let chunk = Chunk::open(&self.dir, second)?;
        if self.chunks.len() >= 2 {
            self.chunks.remove(0);
        }
        self.chunks.push((second, chunk));
        Ok(&mut self.chunks.last_mut().expect("just pushed").1)
    }

    /// The wet marks by water time `tau` (the marks kept with its chunk) and the water frame to read
    /// them against; `None` when the final has not made that moment, or its marks don't read.
    pub fn wet(&mut self, tau: f64) -> Option<(Arc<Vec<u32>>, u32)> {
        let k = (tau.max(0.0) * 60.0).floor() as u32;
        if k >= self.good {
            return None;
        }
        let second = k / 60;
        if self.wet.as_ref().is_none_or(|w| w.0 != second) {
            let marks = chunk::read_wet(&self.dir, second, self.layout.nodes()).ok().map(Arc::new);
            self.wet = Some((second, marks));
        }
        self.wet.as_ref().and_then(|w| w.1.clone()).map(|m| (m, k))
    }

    /// The kept moment nearest water time `tau` (seconds), unpacked, and how far `tau` is past it;
    /// `None` when the final has not made that moment (or it is out of date).
    pub fn near(&mut self, tau: f64) -> anyhow::Result<Option<(TakeFrame, f64)>> {
        let k = (tau.max(0.0) * 60.0).floor() as u32;
        if k >= self.good {
            return Ok(None);
        }
        let mut best: Option<(u32, usize, f64)> = None;
        let mut consider = |second: u32, i: usize, t: f64| {
            if best.is_none_or(|b| (t - tau).abs() < (b.2 - tau).abs()) {
                best = Some((second, i, t));
            }
        };
        let second = k / 60;
        let here: Vec<(usize, f64)> = self
            .chunk(second)?
            .moments()
            .enumerate()
            .filter(|(_, m)| m.frame == k)
            .map(|(i, m)| (i, m.time()))
            .collect();
        for (i, t) in here {
            consider(second, i, t);
        }
        if k + 1 < self.good {
            let next = (k + 1) / 60;
            let there: Option<(usize, f64)> = self
                .chunk(next)?
                .moments()
                .enumerate()
                .find(|(_, m)| m.frame == k + 1 && m.steps == 0)
                .map(|(i, m)| (i, m.time()));
            if let Some((i, t)) = there {
                consider(next, i, t);
            }
        }
        let Some((second, i, t)) = best else { return Ok(None) };
        let bytes = self.chunk(second)?.bytes(i)?;
        let layout = self.layout;
        let frame = self.codec.decode(&bytes, &layout)?;
        Ok(Some((frame, tau - t)))
    }
}

/// The look drawing of a course, at the export's size, with its moving parts (part 5) and where
/// they were last drawn.
pub(crate) struct Drawing {
    pub(crate) look: LookDraw,
    stored: StoredDrops,
    wet: HeldWet,
    movers: Option<Movers>,
    posed: Option<Vec<Pose>>,
}

impl Drawing {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, gpu: Arc<LookGpu>, setup: &WaterSetup) -> Drawing {
        let movers = setup.movers();
        let mut look = LookDraw::new(gpu, &setup.field(), setup.numbers().wall_off);
        let posed = movers.as_ref().map(|m| {
            let poses = setup.poses_at(0.0);
            look.set_movers(m, &poses);
            poses
        });
        Drawing { look, stored: StoredDrops::new(device, queue, &[]), wet: HeldWet::default(), movers, posed }
    }

    /// Shows the moving parts at `poses` (when they moved since they were last drawn).
    fn pose(&mut self, poses: Vec<Pose>) {
        let Some(movers) = &self.movers else { return };
        if poses.len() == movers.len() && self.posed.as_ref() != Some(&poses) {
            self.look.set_movers(movers, &poses);
            self.posed = Some(poses);
        }
    }
}

/// A moment's picture: the take's moment (or a draft body's frame) as the camera shows it then.
pub(crate) enum Source {
    Final { reader: TakeReader, shots: Shots, parts: Vec<ThingId> },
    Draft { run: Box<DraftRun>, shots: Shots, parts: Vec<ThingId> },
}

impl Source {
    /// The draft's run (the editor keeps it between pictures, part 10).
    pub(crate) fn into_run(self) -> Option<Box<DraftRun>> {
        match self {
            Source::Draft { run, .. } => Some(run),
            Source::Final { .. } => None,
        }
    }
}

/// Frames between two of a draft run's restart copies (2 s, as the editor's own draft keeps them).
pub const COPY_EVERY: u32 = 120;

/// A Water scene's draft as an export or a video's clip plays it: the body, its course, its wet
/// marks and what the camera follows (part 9c), played forwards from the start; keeping restart
/// copies (Video mode's still frame and player, part 10), it also goes back from the newest copy at
/// or before the frame asked for, which repeats exactly.
pub(crate) struct DraftRun {
    pub(crate) setup: Arc<WaterSetup>,
    gpu: Arc<WaterGpu>,
    pub(crate) water: Box<Water>,
    field: SolidField,
    pub(crate) wet: WetField,
    pub(crate) follow: Summary,
    /// The restart copies, and the most room they may take on the card (`None`: none kept).
    copies: Option<(Copies<Water>, u64)>,
}

impl DraftRun {
    /// `setup`'s draft from the start, on `gpu`; with `copies`, keeping restart copies in at most
    /// that much room. A course too big for the card at its draft's detail is refused.
    pub(crate) fn new(gpu: Arc<WaterGpu>, setup: Arc<WaterSetup>, copies: Option<u64>) -> anyhow::Result<DraftRun> {
        let field = setup.field();
        if bpe_water::too_big(&gpu.device().limits(), &field.layout).is_some() {
            anyhow::bail!(DRAFT_TOO_BIG);
        }
        let water = Box::new(setup.start(gpu.clone(), &field, DRAFT_MOST));
        let wet = WetField::new(gpu.device(), gpu.queue(), field.layout);
        wet.mark(&water.drop_buffers(), water.frames());
        let follow = Summary::new(water.follow_grid());
        let copies = copies.map(|most| {
            let mut list = Copies::default();
            list.keep(0, water.card_bytes(), water.copy());
            (list, most)
        });
        Ok(DraftRun { setup, gpu, water, field, wet, follow, copies })
    }

    /// The physics' print (which draft this is).
    pub(crate) fn print(&self) -> u64 {
        self.setup.print
    }

    /// Plays to water frame `k`: on from where the body is, or, when it is past `k`, again from the
    /// newest copy at or before `k` (else from the start). Gives up with "stopped" between frames
    /// once `stop` is set.
    pub(crate) fn run_to(&mut self, k: u32, stop: Option<&AtomicBool>) -> anyhow::Result<()> {
        self.toward(k, stop, None).map(|_| ())
    }

    /// [`DraftRun::run_to`] until `until`: false when the time ran out first (it is somewhere
    /// on the way, and a later call carries on).
    pub(crate) fn toward(
        &mut self,
        k: u32,
        stop: Option<&AtomicBool>,
        until: Option<std::time::Instant>,
    ) -> anyhow::Result<bool> {
        if self.water.frames() > k {
            let copy = self.copies.as_ref().and_then(|(c, _)| c.newest_at_or_before(k)).map(Water::copy);
            *self.water = match copy {
                Some(copy) => copy,
                None => self.setup.start(self.gpu.clone(), &self.field, DRAFT_MOST),
            };
        }
        while self.water.frames() < k {
            if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
                anyhow::bail!("stopped");
            }
            if until.is_some_and(|u| std::time::Instant::now() >= u) {
                return Ok(false);
            }
            self.setup.set_inputs(&mut self.water, &self.field, DRAFT_MOST);
            self.water.frame();
            let now = self.water.frames();
            self.wet.mark(&self.water.drop_buffers(), now);
            for m in self.water.follow_maps() {
                self.follow.push(&m);
            }
            if let Some((copies, most)) = &mut self.copies
                && now.is_multiple_of(COPY_EVERY)
                && !copies.has(now)
            {
                copies.keep(now, self.water.card_bytes(), self.water.copy());
                copies.prune(*most);
            }
        }
        Ok(true)
    }
}

/// The final's status for `video`'s scene in `finals`, made first when `make`.
pub(crate) fn final_status(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    video: &WaterVideo,
    finals: &Finals,
    make: bool,
    making: &mut dyn FnMut(f32) -> bool,
) -> anyhow::Result<Status> {
    let fin = video.final_of(scene);
    let status = fin.status(finals, this_card());
    if status.complete() || !make {
        return Ok(status);
    }
    let gpu = WaterGpu::new(device, queue);
    let progress = MakeProgress::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| -> anyhow::Result<()> {
        let job = s.spawn(|| fin.make(&gpu, finals, &progress, &stop));
        while !job.is_finished() {
            if !making(progress.share()) {
                stop.store(true, Ordering::Release);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        job.join().map_err(|_| anyhow::anyhow!("making the final stopped unexpectedly"))?.map(|_| ())
    })?;
    if stop.load(Ordering::Acquire) {
        anyhow::bail!(CANCELLED);
    }
    Ok(fin.status(finals, this_card()))
}

/// The finals folder an export reads.
pub fn finals_for(options: &ExportOptions) -> Finals {
    Finals::at(options.finals.clone().unwrap_or_else(Finals::default_dir))
}

/// Exports a Water scene to an mp4 (as [`crate::export_video`] does a Balls scene), its pictures
/// from `options.water`; a graphics card encoder that fails is tried again on the CPU. `making`
/// is told how far a make it asked for is (0 to 1; `false` stops it), `progress` the frames drawn.
/// Gives back the encoder that made it.
pub fn export(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    kit: &Kit,
    options: &ExportOptions,
    making: &mut dyn FnMut(f32) -> bool,
    progress: &mut dyn FnMut(u32, u32) -> bool,
) -> anyhow::Result<crate::Encoder> {
    let encoder = crate::resolve_encoder(options.encoder, &options.ffmpeg);
    match export_water(device, queue, scene, kit, options, encoder, making, progress) {
        Err(error) if crate::retry_on_cpu(encoder, &error) && error.to_string() != FINAL_MISSING => {
            export_water(device, queue, scene, kit, options, crate::Encoder::Cpu, making, progress)
                .with_context(|| format!("the {} failed first ({error:#})", encoder.name()))?;
            Ok(crate::Encoder::Cpu)
        }
        result => result.map(|()| encoder),
    }
}

/// One go of [`export`] with `encoder`.
#[allow(clippy::too_many_arguments)]
fn export_water(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    kit: &Kit,
    options: &ExportOptions,
    encoder: crate::Encoder,
    making: &mut dyn FnMut(f32) -> bool,
    progress: &mut dyn FnMut(u32, u32) -> bool,
) -> anyhow::Result<()> {
    let mut frames = WaterFrames::prepare(device, queue, scene, kit, options, making)?;
    let (width, height) = frames.size();
    let picture = Picture { width, height, fps: frames.fps, total: frames.total, encoder };
    let output = output_path(options);
    let made = crate::encode_frames(options, &picture, &output, true, |layout, send| {
        frames.run(device, queue, scene, kit, layout, send, progress)
    });
    if made.is_err() {
        let _ = std::fs::remove_file(&output);
    }
    made
}

/// A Water scene's video frames, as its export draws them: in order from the first, from its final
/// (made first when the options ask) or its draft (`options.water`).
pub struct WaterFrames {
    video: WaterVideo,
    source: Source,
    drawing: Drawing,
    size: (u32, u32),
    fps: u32,
    total: u32,
}

impl WaterFrames {
    /// Everything the frames need: the final found (or made first, `making` told how far: 0 to 1,
    /// `false` stops it), or the draft started; refused when the final doesn't cover the video.
    pub fn prepare(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        kit: &Kit,
        options: &ExportOptions,
        making: &mut dyn FnMut(f32) -> bool,
    ) -> anyhow::Result<WaterFrames> {
        let mut video = WaterVideo::of(scene, kit)?;
        if options.water == WaterSource::Draft {
            // (The draft plays forwards only: an exported draft leaves Un-mix out.)
            video.speeds = video.speeds.without_unmix();
        }
        let size = output_size(video.settings.width, video.settings.height, options.scale);
        let fps = video.settings.fps.max(1);
        let total = options.max_frames.map_or(video.frames(), |m| m.min(video.frames())).max(1);
        let finals = finals_for(options);
        let source = match options.water {
            WaterSource::Draft => {
                let setup = Arc::new(WaterSetup::of(scene, &video.resolved));
                let parts = setup.mover_things();
                let run = DraftRun::new(WaterGpu::new(device, queue), setup, None)?;
                Source::Draft { run: Box::new(run), shots: Shots::new(), parts }
            }
            WaterSource::Final | WaterSource::MakeFinal => {
                let make = options.water == WaterSource::MakeFinal;
                let status = final_status(device, queue, scene, &video, &finals, make, making)?;
                // (The latest water time any frame shows: the last frame's, or Un-mix's To when the video
                // stops inside its stretch.)
                let last = video.speeds.reach(fps, 0, total);
                if !status.good_at((last * 60.0).floor() as u32) {
                    anyhow::bail!(FINAL_MISSING);
                }
                if let Some(take) = &status.take {
                    finals.touch(take.print);
                }
                let reader = TakeReader::open(&finals, &status).context(FINAL_MISSING)?;
                Source::Final { reader, shots: Shots::new(), parts: video.final_of(scene).setup.mover_things() }
            }
        };
        let look = LookGpu::new(device, queue);
        let drawing = match &source {
            Source::Final { .. } => Drawing::new(device, queue, look, &video.final_of(scene).setup),
            Source::Draft { run, .. } => Drawing::new(device, queue, look, &run.setup),
        };
        Ok(WaterFrames { video, source, drawing, size, fps, total })
    }

    /// The frames' size.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// How many frames there are.
    pub fn total(&self) -> u32 {
        self.total
    }

    /// Draws every frame in order, read back in `layout`, handing each to `send` (`false` stops),
    /// and tells `progress` the frames drawn (`false` stops too: then this gives back `false`).
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        kit: &Kit,
        layout: PixelLayout,
        send: &mut dyn FnMut(Vec<u8>) -> bool,
        progress: &mut dyn FnMut(u32, u32) -> bool,
    ) -> anyhow::Result<bool> {
        let (width, height) = self.size;
        let mut readback = Readback::with_layout(device, width, height, FRAMES_IN_FLIGHT, layout);
        for index in 0..self.total {
            let tau = self.video.speeds.water_time(f64::from(index) / f64::from(self.fps));
            let (source, drawing) = (&mut self.source, &mut self.drawing);
            draw_moment(device, queue, scene, kit, &self.video.resolved, source, drawing, tau, self.size, None)?;
            let (Some(texture), Some(view)) = (self.drawing.look.output(), self.drawing.look.output_view()) else {
                anyhow::bail!("the water was not drawn");
            };
            if let Some(pixels) = readback.push_texture(device, queue, texture, view)?
                && !send(pixels)
            {
                return Ok(true);
            }
            if !progress(index + 1, self.total) {
                return Ok(false);
            }
        }
        for pixels in readback.finish(device)? {
            if !send(pixels) {
                break;
            }
        }
        Ok(true)
    }
}

fn output_path(options: &ExportOptions) -> PathBuf {
    let mut output = options.output.clone();
    if output.extension().is_none() {
        output.set_extension("mp4");
    }
    output
}

/// Draws water time `tau` from `source` into `drawing` at `size`. A draft gives up with "stopped"
/// between frames once `stop` is set.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_moment(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    kit: &Kit,
    resolved: &Resolved,
    source: &mut Source,
    drawing: &mut Drawing,
    tau: f64,
    (width, height): (u32, u32),
    stop: Option<&AtomicBool>,
) -> anyhow::Result<()> {
    let mut look = look_of(scene, resolved, tau);
    let reg = &kit.registry;
    match source {
        Source::Final { reader, shots, parts } => {
            let frames = reader.follow();
            let data = FollowData { frames: &frames, parts, id: reader.print() };
            let view = shot_view_following(scene, reg, tau, (width, height), shots, Some(data));
            look.sun_from = Some(seen(&view));
            let (frame, ahead) = reader.near(tau)?.context(FRAME_NOT_MADE)?;
            drawing.pose(frame.poses_at(ahead));
            drawing.stored.set(device, queue, &frame.xv, &frame.kinds, &frame.mixes);
            let wet = reader.wet(tau);
            drawing.wet.give(device, queue, reader.layout(), wet.as_ref(), &mut drawing.look);
            drawing.look.draw_at(&drawing.stored.buffers(), &view, &look, ahead as f32);
        }
        Source::Draft { run, shots, parts } => {
            let k = (tau.max(0.0) * 60.0).round() as u32;
            run.run_to(k, stop)?;
            // (The shot reads the map of the frame before the moment: wait for the last ones.)
            for m in run.water.finish_reports() {
                run.follow.push(&m);
            }
            // (Only the frames the water is at: a run gone back to a copy has summed further, and
            // the shot is the same as a fresh run's.)
            let summed = run.follow.frames();
            let data = FollowData { frames: &summed[..summed.len().min(run.water.frames() as usize)], parts, id: 0 };
            let view = shot_view_following(scene, reg, tau, (width, height), shots, Some(data));
            look.sun_from = Some(seen(&view));
            let water = &run.water;
            let ahead = tau - f64::from(water.frames()) / 60.0;
            let poses = water.poses().iter().zip(water.move_speeds()).map(|(p, v)| p.moved_on(*v, ahead as f32));
            drawing.pose(poses.collect());
            drawing.look.set_wet(Some(&run.wet), water.frames());
            drawing.look.draw_at(&water.drop_buffers(), &view, &look, ahead as f32);
        }
    }
    Ok(())
}

/// Preview final frame of a Water scene: the final's moment at water time `time`, at `scale` of
/// the video's size: its RGBA pixels, its size and how long it took.
pub fn final_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    kit: &Kit,
    time: f64,
    scale: f32,
    finals: &Path,
) -> anyhow::Result<(Vec<u8>, (u32, u32), f32)> {
    let started = std::time::Instant::now();
    let video = WaterVideo::of(scene, kit)?;
    let (width, height) = output_size(video.settings.width, video.settings.height, scale);
    let finals = Finals::at(finals);
    let fin = video.final_of(scene);
    let status = fin.status(&finals, this_card());
    let reader = TakeReader::open(&finals, &status).context(FRAME_NOT_MADE)?;
    let parts = fin.setup.mover_things();
    let mut source = Source::Final { reader, shots: Shots::new(), parts };
    let mut drawing = Drawing::new(device, queue, LookGpu::new(device, queue), &fin.setup);
    let resolved = &video.resolved;
    draw_moment(device, queue, scene, kit, resolved, &mut source, &mut drawing, time, (width, height), None)?;
    let pixels = drawing.look.read();
    Ok((pixels, (width, height), started.elapsed().as_secs_f32()))
}
