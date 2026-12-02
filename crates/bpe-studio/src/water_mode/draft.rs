//! The water draft (Water mode part 2b): a thread that plays a Water scene's water on the graphics
//! card at draft detail and follows the playhead, as the particle playback does for a Balls scene.
//!
//! It runs on the window's own device (the stage draws the drops straight from the card's buffers
//! with the look drawing), a whole frame at a time under the body's lock. The stage draws
//! whenever the thread is between frames; when it hasn't got in for a while it waits for the
//! frame the thread is on, and the thread lets it in before taking the next ([`DraftJob::body`]). Going back plays from the newest restart copy at or
//! before the playhead (one at the start and one every [`COPY_EVERY`] frames reached), and a copy
//! repeats exactly, so going back never changes the water. A new setup (a physics edit) builds a
//! new body; an edit to a look never reaches here. Each frame played marks the body's wet marks
//! (part 6b); going back keeps them (read against the playhead's frame), a new body clears them.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::JoinHandle;
use std::time::Duration;
use std::time::Instant;

use bpe_gfx::wgpu;
use bpe_kit::modules::water::{DraftDetail, FinalDetail};
use bpe_kit::things::water::draft::{WaterSetup, water_world};
use bpe_water::copies::Copies;
use bpe_water::draw::{LookDraw, LookGpu, WetField};
use bpe_water::follow::{FollowFrame, Summary};
use bpe_water::{SolidField, Water, WaterGpu};

use super::auto::AutoDetail;
use super::pace::DraftPace;

/// Frames between two restart copies (2 s).
pub const COPY_EVERY: u32 = 120;

/// The most the restart copies may take on the card, as estimated by [`copy_size`].
pub const COPIES_MOST: u64 = 1 << 30;

/// The playhead's water frame at `time` seconds.
pub fn frame_of(time: f64) -> u32 {
    if time.is_finite() && time > 0.0 { (time * 60.0).floor().min(f64::from(u32::MAX - 1)) as u32 } else { 0 }
}

/// A Water scene's draft as the editor holds it: the newest setup, the thread playing it (started
/// by the stage once the window's graphics card is there) and the stage's picture of it.
#[derive(Default)]
pub struct WaterRun {
    /// What the draft plays, or is starting over with. `None` in a Balls scene.
    pub setup: Option<Arc<WaterSetup>>,
    pub job: Option<DraftJob>,
    pub picture: super::picture::StagePicture,
    /// Auto draft detail's pick, and what it knows of the card (Water fixes R1; kept when the
    /// draft stops).
    pub auto: AutoDetail,
    /// A pace the tests set in place of the thread's (they have no graphics card).
    #[cfg(test)]
    pub pretend_pace: Option<DraftPace>,
}

impl WaterRun {
    /// The setup for `scene`: `None` for a Balls scene. At Auto draft detail, at the cell Auto
    /// picked (the final's own setup at the Final detail's cell).
    pub fn setup_of(&self, scene: &bpe_core::Scene, resolved: &bpe_core::Resolved) -> Option<WaterSetup> {
        (scene.sim == bpe_core::SimKind::Water).then(|| {
            let w = water_world(scene, resolved);
            match w.draft_detail {
                DraftDetail::Auto => WaterSetup::draft_at(scene, resolved, self.auto.cell(w.final_detail)),
                _ => WaterSetup::of(scene, resolved),
            }
        })
    }

    /// How long the draft's frames took, once a whole second of them is timed.
    pub fn pace(&self) -> Option<DraftPace> {
        #[cfg(test)]
        if self.pretend_pace.is_some() {
            return self.pretend_pace;
        }
        self.job.as_ref().and_then(DraftJob::pace)
    }

    /// Whether the draft is too big for the card at its cell, so no water plays.
    pub fn too_big(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.too_big() && !job.busy())
    }

    /// Whether `scene` is a Water scene at Auto draft detail, and its Final detail.
    pub fn auto_of(scene: &bpe_core::Scene, resolved: &bpe_core::Resolved) -> Option<FinalDetail> {
        let w = (scene.sim == bpe_core::SimKind::Water).then(|| water_world(scene, resolved))?;
        (w.draft_detail == DraftDetail::Auto).then_some(w.final_detail)
    }

    /// Whether `new` plays other water than the setup held.
    pub fn changes(&self, new: Option<&WaterSetup>) -> bool {
        match (new, &self.setup) {
            (Some(new), Some(old)) => new.print != old.print,
            (None, None) => false,
            _ => true,
        }
    }

    /// Takes `new`'s notes when it plays the same water as the setup held: a note can change with
    /// no physics (a Force turned into a Heater in a scene with no Liquid to move).
    pub fn renote(&mut self, new: Option<&WaterSetup>) {
        if let (Some(new), Some(old)) = (new, &self.setup)
            && new.print == old.print
            && new.notes != old.notes
        {
            self.setup = Some(Arc::new(new.clone()));
        }
    }

    /// Plays `new` from the start (`None`: stops the draft and lets its picture go).
    pub fn set(&mut self, new: Option<WaterSetup>, render: Option<&egui_wgpu::RenderState>) {
        match new {
            Some(setup) => {
                let setup = Arc::new(setup);
                // (A thread that stopped by a fault is started afresh by the stage.)
                if self.job.as_ref().is_some_and(DraftJob::failed) {
                    self.job = None;
                }
                if let Some(job) = &self.job {
                    job.restart(setup.clone(), setup.most);
                }
                self.setup = Some(setup);
            }
            None => {
                self.picture.free(render);
                let auto = std::mem::take(&mut self.auto);
                *self = WaterRun { auto, ..WaterRun::default() };
            }
        }
    }

    /// Starts the thread on the window's card when there is a setup and no thread yet.
    pub fn start_on(&mut self, render: &egui_wgpu::RenderState) {
        if self.job.is_none()
            && let Some(setup) = &self.setup
        {
            self.job = DraftJob::start(&render.device, &render.queue, setup.clone(), setup.most);
        }
    }
}

/// The body the stage draws, and its drawing.
pub struct Live {
    pub water: Water,
    /// The solid field the body runs on (the drawing's own may differ while a carve stroke is
    /// being painted).
    pub field: SolidField,
    /// Kept from body to body (its pictures and the renderer that finishes them).
    pub look: LookDraw,
    /// Where the liquid has been: each node's first wet frame, as far as the body has played.
    pub wet: WetField,
    /// Goes up with every new body (a new setup).
    pub generation: u64,
}

/// A setup asked for, with the most drops its body holds.
type Asked = (Arc<WaterSetup>, u32);

/// What the thread and the editor share.
struct Shared {
    target: AtomicU32,
    stop: AtomicBool,
    /// The newest setup asked for with the most drops its body holds, and how many have been asked
    /// for (counted under its lock).
    pending: Mutex<(Option<Asked>, u64)>,
    /// How many setups asked for the body is built from.
    built: AtomicU64,
    /// The print of the setup the body plays.
    plays: AtomicU64,
    live: Mutex<Option<Live>>,
    /// The stage is waiting for the body: the thread lets it in before its next frame.
    wanted: AtomicBool,
    /// The taps whose spouts are in the rock of the body's course (`WaterSetup::taps_in_rock`).
    in_rock: Mutex<Vec<bpe_core::ThingId>>,
    /// The body's frame (`u32::MAX`: none yet).
    reached: AtomicU32,
    count: AtomicU32,
    full: AtomicBool,
    failed: AtomicBool,
    /// The newest setup's course is too big for the card at its detail: no body plays (part 9b).
    too_big: AtomicBool,
    /// What the camera follows at the end of each frame the body has played (part 9c), and the
    /// body's generation they are of.
    follow: Mutex<(u64, Vec<FollowFrame>)>,
    /// How long the body's frames took, once a whole second is timed (Water fixes R1).
    pace: Mutex<Option<DraftPace>>,
}

/// The water draft's thread.
pub struct DraftJob {
    shared: Arc<Shared>,
    /// (Taken when the job is let go, to wait for the thread to end.)
    thread: Option<JoinHandle<()>>,
}

impl DraftJob {
    /// Starts the draft of `setup` on `device` and `queue`; a body holds at most `most` drops
    /// (its pours stop there).
    pub fn start(device: &wgpu::Device, queue: &wgpu::Queue, setup: Arc<WaterSetup>, most: u32) -> Option<DraftJob> {
        let shared = Arc::new(Shared {
            target: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            pending: Mutex::new((Some((setup, most)), 1)),
            built: AtomicU64::new(0),
            plays: AtomicU64::new(0),
            live: Mutex::new(None),
            wanted: AtomicBool::new(false),
            in_rock: Mutex::new(Vec::new()),
            reached: AtomicU32::new(u32::MAX),
            count: AtomicU32::new(0),
            full: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            too_big: AtomicBool::new(false),
            follow: Mutex::new((0, Vec::new())),
            pace: Mutex::new(None),
        });
        let (device, queue, theirs) = (device.clone(), queue.clone(), shared.clone());
        let handle = std::thread::Builder::new()
            .name("water draft".into())
            .spawn(move || {
                crate::thread_priority::set_this_thread(crate::thread_priority::Priority::Low);
                let _guard = FailGuard(theirs.clone());
                let mut run = Run {
                    water_gpu: WaterGpu::new(&device, &queue),
                    look_gpu: LookGpu::new(&device, &queue),
                    setup: None,
                    copies: Copies::default(),
                    most,
                    generation: 0,
                    summary: None,
                    pace: DraftPace::default(),
                    last_end: None,
                };
                while !theirs.stop.load(Ordering::Relaxed) {
                    match run.work(&theirs) {
                        Worked::Nothing => {
                            run.last_end = None;
                            std::thread::park_timeout(Duration::from_millis(100));
                        }
                        Worked::Other => {
                            run.last_end = None;
                            theirs.let_the_stage_in();
                        }
                        Worked::Frame(timing) => {
                            run.time(&theirs, timing);
                            theirs.let_the_stage_in();
                        }
                    }
                }
            })
            .ok()?;
        Some(DraftJob { shared, thread: Some(handle) })
    }

    /// Starts the draft over with `setup`, its body holding at most `most` drops (the newest one
    /// given wins).
    pub fn restart(&self, setup: Arc<WaterSetup>, most: u32) {
        if let Ok(mut pending) = self.shared.pending.lock() {
            pending.0 = Some((setup, most));
            pending.1 += 1;
        }
        self.unpark();
    }

    /// How long the body's frames took, once a whole second of them is timed.
    pub fn pace(&self) -> Option<DraftPace> {
        self.shared.pace.lock().ok().and_then(|p| *p)
    }

    fn unpark(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// Asks for the water at frame `frame`.
    pub fn follow(&self, frame: u32) {
        if self.shared.target.swap(frame, Ordering::AcqRel) != frame {
            self.unpark();
        }
    }

    /// The body and its drawing, for tests.
    #[cfg(test)]
    pub fn live(&self) -> &Mutex<Option<Live>> {
        &self.shared.live
    }

    /// The body and its drawing: at once if the thread is between frames, else `None`, or with
    /// `wait` once the thread is done with the frame it is on (it then lets the stage in before it
    /// takes the next, whichever way the system hands out a lock).
    pub fn body(&self, wait: bool) -> Option<MutexGuard<'_, Option<Live>>> {
        match self.shared.live.try_lock() {
            Ok(body) => Some(body),
            Err(TryLockError::WouldBlock) if wait => {
                self.shared.wanted.store(true, Ordering::Release);
                let body = self.shared.live.lock().ok();
                self.shared.wanted.store(false, Ordering::Release);
                body
            }
            Err(_) => None,
        }
    }

    /// Whether tap `id`'s spout is in the rock of the course the body runs on.
    pub fn in_rock(&self, id: bpe_core::ThingId) -> bool {
        self.shared.in_rock.lock().is_ok_and(|ids| ids.contains(&id))
    }

    /// The frame the body is at, `None` before there is one.
    pub fn reached(&self) -> Option<u32> {
        let r = self.shared.reached.load(Ordering::Acquire);
        (r != u32::MAX).then_some(r)
    }

    /// The frame asked for.
    pub fn target(&self) -> u32 {
        self.shared.target.load(Ordering::Acquire)
    }

    /// The print of the setup the body plays (`WaterSetup::print`).
    pub fn plays(&self) -> u64 {
        self.shared.plays.load(Ordering::Acquire)
    }

    /// How many liquid drops the body holds (trapped air left out).
    pub fn count(&self) -> u32 {
        self.shared.count.load(Ordering::Acquire)
    }

    /// Whether the body holds its most drops and its pours have stopped.
    pub fn full(&self) -> bool {
        self.shared.full.load(Ordering::Acquire)
    }

    /// Whether the thread stopped by a fault.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Acquire)
    }

    /// What the camera follows at the end of each frame the body has played so far, and a number
    /// that changes with each new body (part 9c).
    pub fn follow_frames(&self) -> Option<MutexGuard<'_, (u64, Vec<FollowFrame>)>> {
        self.shared.follow.lock().ok()
    }

    /// Whether the setup's course is too big for the card at its detail, so no water plays.
    pub fn too_big(&self) -> bool {
        self.shared.too_big.load(Ordering::Acquire)
    }

    /// Whether it still has a frame or a setup to get to.
    pub fn busy(&self) -> bool {
        let asked = self.shared.pending.lock().map(|p| p.1).unwrap_or(0);
        let built = self.shared.built.load(Ordering::Acquire);
        !self.failed() && (built != asked || (!self.too_big() && self.reached() != Some(self.target())))
    }
}

impl Drop for DraftJob {
    /// Stops the thread and waits for it to finish the frame it is on, so it never outlives the
    /// window's graphics card.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

impl Shared {
    /// The longest the thread waits for the stage between two frames.
    const HANDOFF_MOST: Duration = Duration::from_millis(50);

    /// Waits while the stage is waiting for the body (it gets the body the moment this thread
    /// lets it go, but a system's lock need not hand it over before this thread takes it again).
    fn let_the_stage_in(&self) {
        let since = Instant::now();
        while self.wanted.load(Ordering::Acquire) && since.elapsed() < Self::HANDOFF_MOST {
            std::thread::yield_now();
        }
    }
}

/// Marks the draft failed if its thread ends by a panic.
struct FailGuard(Arc<Shared>);

impl Drop for FailGuard {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.failed.store(true, Ordering::Release);
        }
    }
}

/// What one piece of the thread's work was.
enum Worked {
    /// Nothing to do.
    Nothing,
    /// A new body, a step back or the last frames' follow maps.
    Other,
    /// A frame played.
    Frame(FrameTiming),
}

/// What it takes to time a frame played: when it started, the submission to wait for when it
/// came after a rest (`None`: right after the last frame, so the card's pace shows without
/// waiting), its drops and steps, and whether it is timed at all (not a frame that kept a copy).
struct FrameTiming {
    started: Instant,
    wait: Option<wgpu::SubmissionIndex>,
    drops: u32,
    steps: u32,
    timed: bool,
}

/// The thread's own side.
struct Run {
    water_gpu: Arc<WaterGpu>,
    look_gpu: Arc<LookGpu>,
    setup: Option<Arc<WaterSetup>>,
    copies: Copies<Water>,
    most: u32,
    generation: u64,
    /// The body's follow maps, summed (part 9c).
    summary: Option<Summary>,
    /// How long the body's frames took (Water fixes R1), and when the last frame played ended
    /// (`None` after anything but a frame).
    pace: DraftPace,
    last_end: Option<Instant>,
}

impl Run {
    /// Times a frame played: waits for the card when it came after a rest (with the body's lock
    /// let go, so the stage is never kept waiting by this), and shows each whole second to the
    /// editor.
    fn time(&mut self, shared: &Shared, frame: FrameTiming) {
        if let Some(index) = frame.wait {
            let wait = wgpu::PollType::Wait { submission_index: Some(index), timeout: None };
            let _ = self.water_gpu.device().poll(wait);
        }
        if !frame.timed {
            self.last_end = None;
            return;
        }
        let seconds = self.pace.seconds;
        self.pace.record(frame.started.elapsed().as_secs_f32() * 1000.0, frame.drops, frame.steps);
        if self.pace.seconds != seconds
            && let Ok(mut pace) = shared.pace.lock()
        {
            *pace = self.pace.timed();
        }
        self.last_end = Some(Instant::now());
    }

    /// Sums the follow maps `water` has handed out since the last time, and shows the new frames
    /// to the stage.
    fn sum_follow(&mut self, shared: &Shared, maps: Vec<bpe_water::follow::FollowMap>) {
        let Some(summary) = self.summary.as_mut() else { return };
        let before = summary.frames().len();
        for m in &maps {
            summary.push(m);
        }
        if summary.frames().len() > before
            && let Ok(mut follow) = shared.follow.lock()
        {
            let from = follow.1.len().min(before);
            follow.1.truncate(from);
            follow.1.extend_from_slice(&summary.frames()[from..]);
        }
    }

    /// Does one piece of work: a new body, a step back or a frame on.
    fn work(&mut self, shared: &Shared) -> Worked {
        let pending = shared.pending.lock().ok().and_then(|mut p| p.0.take().map(|s| (s, p.1)));
        if let Some(((setup, most), asked)) = pending {
            self.most = most;
            self.begin(shared, setup);
            shared.built.store(asked, Ordering::Release);
            return Worked::Other;
        }
        let Some(setup) = self.setup.clone() else { return Worked::Nothing };
        let target = shared.target.load(Ordering::Acquire);
        let Ok(mut live) = shared.live.lock() else { return Worked::Nothing };
        let Some(live) = live.as_mut() else { return Worked::Nothing };
        let at = live.water.frames();
        let mut worked = Worked::Other;
        if target < at {
            self.copies.drop_after(target);
            match self.copies.newest_at_or_before(target) {
                Some(copy) => live.water = copy.copy(),
                None => live.water = setup.start(self.water_gpu.clone(), &live.field, self.most),
            }
        } else if at < target {
            // (Timed from the end of the last frame when it follows one at once: the card's pace.)
            let started = self.last_end.unwrap_or_else(Instant::now);
            let after_rest = self.last_end.is_none();
            // (As the final and the export play a frame: its moving parts where they are next, the
            // taps, rain and drains as the frame has them, none of the pours while the draft holds its
            // most liquid.)
            setup.set_inputs(&mut live.water, &live.field, self.most);
            let water = &mut live.water;
            water.frame();
            let now = water.frames();
            let maps = water.follow_maps();
            live.wet.mark(&live.water.drop_buffers(), now);
            let water = &mut live.water;
            let (drops, steps) = (water.liquid(), water.steps_last_frame());
            // (After a rest, the card's own time for the frame: an empty submission after it.)
            let wait = after_rest.then(|| self.water_gpu.queue().submit(std::iter::empty()));
            let copied = now % COPY_EVERY == 0 && !self.copies.has(now);
            if copied {
                let size = copy_size(water);
                self.copies.keep(now, size, water.copy());
                self.copies.prune(COPIES_MOST);
            }
            self.sum_follow(shared, maps);
            worked = Worked::Frame(FrameTiming { started, wait, drops, steps, timed: !copied });
        } else if self.summary.as_ref().is_some_and(|s| (s.frames().len() as u32) < at) {
            // (At the playhead: the last frames' follow maps, so the shot there is the water's.)
            let maps = live.water.finish_reports();
            self.sum_follow(shared, maps);
        } else {
            return Worked::Nothing;
        }
        shared.reached.store(live.water.frames(), Ordering::Release);
        shared.count.store(live.water.liquid(), Ordering::Release);
        shared.full.store(live.water.liquid() >= self.most, Ordering::Release);
        worked
    }

    /// A new body for `setup`, built with the body's lock let go, then swapped in.
    fn begin(&mut self, shared: &Shared, setup: Arc<WaterSetup>) {
        self.pace = DraftPace::new(setup.cell);
        self.last_end = None;
        if let Ok(mut pace) = shared.pace.lock() {
            *pace = None;
        }
        let field = setup.field();
        // (A course too big for the card at the draft's detail plays nothing and says so.)
        let too_big = bpe_water::too_big(&self.water_gpu.device().limits(), &field.layout).is_some();
        shared.too_big.store(too_big, Ordering::Release);
        if too_big {
            if let Ok(mut live) = shared.live.lock() {
                *live = None;
            }
            self.copies = Copies::default();
            self.setup = None;
            self.summary = None;
            if let Ok(mut follow) = shared.follow.lock() {
                *follow = (0, Vec::new());
            }
            shared.plays.store(setup.print, Ordering::Release);
            shared.reached.store(u32::MAX, Ordering::Release);
            shared.count.store(0, Ordering::Release);
            shared.full.store(false, Ordering::Release);
            return;
        }
        let water = setup.start(self.water_gpu.clone(), &field, self.most);
        let wet = WetField::new(self.water_gpu.device(), self.water_gpu.queue(), field.layout);
        wet.mark(&water.drop_buffers(), water.frames());
        self.copies = Copies::default();
        self.copies.keep(0, copy_size(&water), water.copy());
        self.generation += 1;
        let (count, generation) = (water.liquid(), self.generation);
        self.summary = Some(Summary::new(water.follow_grid()));
        if let Ok(mut follow) = shared.follow.lock() {
            *follow = (generation, Vec::new());
        }
        let in_rock = setup.taps_in_rock(&field);
        if let Ok(mut live) = shared.live.lock() {
            let rest = setup.numbers().wall_off;
            let look = match live.take() {
                Some(old) => {
                    let mut look = old.look;
                    look.renew(&field, rest);
                    look
                }
                None => LookDraw::new(self.look_gpu.clone(), &field, rest),
            };
            *live = Some(Live { water, field, look, wet, generation });
        }
        if let Ok(mut ids) = shared.in_rock.lock() {
            *ids = in_rock;
        }
        shared.plays.store(setup.print, Ordering::Release);
        self.setup = Some(setup);
        shared.reached.store(0, Ordering::Release);
        shared.count.store(count, Ordering::Release);
        shared.full.store(count >= self.most, Ordering::Release);
    }
}

/// About how much card memory a copy of `water` takes (`Water::card_bytes`).
fn copy_size(water: &Water) -> u64 {
    water.card_bytes()
}

#[cfg(test)]
mod tests;
