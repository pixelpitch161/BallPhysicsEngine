//! The sand draft (Sand S2, Task 8): a thread that plays a Sand scene's sand on the window's graphics
//! card with its grains a factor of 1 to 4 bigger (`auto`), following the playhead, as Water's draft
//! does (`water_mode::draft`).
//!
//! It plays a whole frame at a time under the body's lock; the stage draws whenever the thread is
//! between frames, and the thread lets it in before taking the next ([`SandDraftJob::body`]). Going back
//! plays on from the newest restart copy at or before the playhead (one at the start and one every
//! [`COPY_EVERY`] frames reached), and a copy plays on exactly, so going back never changes the sand. A
//! new setup (a physics edit, or another factor) builds a new body; a look edit never reaches here.
//!
//! The factor never makes the grains so big that an opening the true sand passes chokes
//! (`bpe_kit::things::sand::most_factor`): the narrowest neck is found on the course at
//! [`NECK_FIELD_CELL`] once a course, its sources and gravity change ([`SandRun::factor_for`]).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bpe_core::{Resolved, Scene, Settings, SimKind, SlotId, ThingId};
use bpe_gfx::wgpu;
use bpe_kit::modules::sand::SandWorldCard;
use bpe_kit::things::sand::{SandSetup, most_factor, narrowest_neck};
use bpe_sand::{Report, Sand, SandDraw, SandDrawGpu, SandGpu, SandState};
use bpe_water::SolidField;
use bpe_water::copies::Copies;

use super::auto::{MOST, SandAuto};
use crate::water_mode::pace::DraftPace;

/// Frames between two restart copies (2 s).
pub const COPY_EVERY: u32 = 120;
/// The most the restart copies may hold, in bytes.
pub const COPIES_MOST: u64 = 1 << 30;
/// Frames the playhead may run ahead of the draft while it plays: past them it waits for the sand.
pub const LEAD: u32 = 6;
/// Pixels a cell of the course the narrowest neck is found on.
pub const NECK_FIELD_CELL: f32 = 2.0;

/// The playhead's sand frame at `time` seconds (a time worked out from a frame lands on it).
pub fn frame_of(time: f64) -> u32 {
    if time.is_finite() && time > 0.0 { (time * 60.0 + 1e-6).floor().min(f64::from(u32::MAX - 1)) as u32 } else { 0 }
}

/// Where the playhead goes `dt` seconds after `time` while a Sand scene plays: on in real time, but
/// never more than [`LEAD`] frames past the frame the draft has `reached`, past `duration` or back.
pub fn next_time(time: f64, dt: f64, reached: u32, duration: f64) -> f64 {
    let most = f64::from(reached.saturating_add(LEAD)) / 60.0;
    (time + dt).min(duration).min(most).max(time)
}

/// The factor a Sand scene's draft plays at, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DraftFactor {
    /// How many times bigger the draft's grains are (1: the final's own sand).
    pub factor: u32,
    /// Picked by Auto (the Sand world's Draft grains on Auto).
    pub auto: bool,
    /// When an opening capped it: the factor wanted, and how wide the opening is (pixels).
    pub capped: Option<(u32, f32)>,
}

impl DraftFactor {
    /// The status line's words for it: "draft, grains 3 times bigger, Auto", "draft at true size: the
    /// final's own sand", or, capped, "draft, grains 3 times bigger, not 4: an opening is only 40 px
    /// wide, so the draft plays slower".
    pub fn words(&self) -> String {
        let size = match self.factor {
            1 => "draft at true size".to_owned(),
            f => format!("draft, grains {f} times bigger"),
        };
        match self.capped {
            Some((wanted, neck)) => {
                let not = if self.factor == 1 { format!("not {wanted} times bigger") } else { format!("not {wanted}") };
                format!("{size}, {not}: an opening is only {neck:.0} px wide, so the draft plays slower")
            }
            None if self.factor == 1 => format!("{size}: the final's own sand"),
            None if self.auto => format!("{size}, Auto"),
            None => size,
        }
    }
}

/// A Sand scene's draft as the editor holds it: the newest setup, the thread playing it (started by
/// the stage once the window's graphics card is there), its picture, Auto's pick and the scene's
/// narrowest opening.
#[derive(Default)]
pub struct SandRun {
    /// What the draft plays, or is starting over with. `None` in any other scene.
    pub setup: Option<Arc<SandSetup>>,
    pub job: Option<SandDraftJob>,
    pub picture: super::picture::SandPicture,
    /// Auto's pick (kept when the draft stops: what it learned of the card).
    pub auto: SandAuto,
    /// The narrowest opening the sand passes (pixels; `None`: none), and what it was found for.
    pub neck: Option<(u64, Option<f32>)>,
    /// The factor the setup is at, and why.
    pub factor: Option<DraftFactor>,
    /// A pace the tests set in place of the thread's.
    #[cfg(test)]
    pub pretend_pace: Option<DraftPace>,
}

/// What the narrowest neck depends on: the course, where sand comes in and which way it falls.
fn neck_key(one: &SandSetup, down: glam::Vec2) -> u64 {
    let mut h = DefaultHasher::new();
    // (The course's own print, before the sand's cell is hashed in: the same at every factor.)
    let base = (*one.course).clone().with_cell(NECK_FIELD_CELL);
    base.print.hash(&mut h);
    for p in one.sources() {
        (p.x.to_bits(), p.y.to_bits()).hash(&mut h);
    }
    (down.x.to_bits(), down.y.to_bits()).hash(&mut h);
    h.finish()
}

/// The narrowest neck the sand of `one` passes falling `down`.
fn find_neck(one: &SandSetup, down: glam::Vec2) -> Option<f32> {
    let field = (*one.course).clone().with_cell(NECK_FIELD_CELL).field();
    narrowest_neck(&field, &one.sources(), down)
}

/// What the true sizes of a scene's Sands are: Auto picks again when they change.
fn sizes_key(one: &SandSetup) -> u64 {
    let mut h = DefaultHasher::new();
    for k in &one.true_kinds {
        k.size.to_bits().hash(&mut h);
    }
    h.finish()
}

impl SandRun {
    /// The factor `scene`'s draft plays at (`None` unless it is a Sand scene): the Sand world's Draft
    /// grains, or Auto's pick, capped at the scene's narrowest opening. With `fresh` the opening is
    /// found again when the course, the sources or gravity changed; without (a drag), the last one
    /// found stands.
    pub fn factor_for(&mut self, scene: &Scene, resolved: &Resolved, fresh: bool) -> Option<DraftFactor> {
        let one = SandSetup::of(scene, resolved, 1)?;
        let down = one.gravity_at(0);
        let key = neck_key(&one, down);
        let neck = match self.neck {
            Some((k, neck)) if k == key || !fresh => neck,
            _ => {
                let neck = find_neck(&one, down);
                self.neck = Some((key, neck));
                neck
            }
        };
        let cap = most_factor(neck, one.largest_size());
        let world = resolved.things.get(&ThingId::ROOT).and_then(|r| r.slots.get(&SlotId::SandWorld));
        let fixed = world.and_then(|w| SandWorldCard::from_params(&w.params).draft.fixed());
        let wanted = match fixed {
            Some(f) => f.clamp(1, MOST),
            None => self.auto.first_pick(sizes_key(&one), one.smallest_size(), MOST),
        };
        let factor = wanted.min(cap);
        let capped = (factor < wanted).then(|| (wanted, neck.unwrap_or(0.0)));
        Some(DraftFactor { factor, auto: fixed.is_none(), capped })
    }

    /// The setup `scene`'s draft plays and its factor (`None` unless it is a Sand scene).
    pub fn setup_of(&mut self, scene: &Scene, resolved: &Resolved, fresh: bool) -> Option<(SandSetup, DraftFactor)> {
        if scene.sim != SimKind::Sand {
            return None;
        }
        let factor = self.factor_for(scene, resolved, fresh)?;
        SandSetup::of(scene, resolved, factor.factor).map(|s| (s, factor))
    }

    /// The cap at the scene's narrowest opening, for the factor in use.
    pub fn cap(&self) -> u32 {
        let largest = self.setup.as_ref().map_or(0.0, |s| s.largest_size());
        most_factor(self.neck.and_then(|(_, n)| n), largest)
    }

    /// Whether `new` plays other sand than the setup held.
    pub fn changes(&self, new: Option<&SandSetup>) -> bool {
        match (new, &self.setup) {
            (Some(new), Some(old)) => new.print != old.print,
            (None, None) => false,
            _ => true,
        }
    }

    /// Plays `new` from the start (`None`: stops the draft and lets its picture go).
    pub fn set(&mut self, new: Option<(SandSetup, DraftFactor)>, render: Option<&egui_wgpu::RenderState>) {
        match new {
            Some((setup, factor)) => {
                let setup = Arc::new(setup);
                // (A thread that stopped by a fault is started afresh by the stage.)
                if self.job.as_ref().is_some_and(SandDraftJob::failed) {
                    self.job = None;
                }
                if let Some(job) = &self.job {
                    job.restart(setup.clone());
                }
                self.setup = Some(setup);
                self.factor = Some(factor);
            }
            None => {
                self.picture.free(render);
                let auto = std::mem::take(&mut self.auto);
                *self = SandRun { auto, ..SandRun::default() };
            }
        }
    }

    /// Takes `new` in when it plays the same sand as the setup held, with no new body: its look and
    /// notes may have changed (a colour, a Sand turned off), and its words (an Auto pick and a fixed
    /// choice of the same size play the same sand).
    pub fn renew(&mut self, new: Option<(SandSetup, DraftFactor)>) {
        if let (Some((new, factor)), Some(old)) = (new, &self.setup)
            && new.print == old.print
        {
            if new.look != old.look || new.notes != old.notes {
                self.setup = Some(Arc::new(new));
            }
            self.factor = Some(factor);
        }
    }

    /// Starts the thread on the window's card when there is a setup and no thread yet.
    pub fn start_on(&mut self, render: &egui_wgpu::RenderState) {
        if self.job.is_none()
            && let Some(setup) = &self.setup
        {
            self.job = SandDraftJob::start(&render.device, &render.queue, setup.clone());
        }
    }

    /// How long the draft's frames took, once a whole second of them is timed.
    pub fn pace(&self) -> Option<DraftPace> {
        #[cfg(test)]
        if self.pretend_pace.is_some() {
            return self.pretend_pace;
        }
        self.job.as_ref().and_then(SandDraftJob::pace)
    }
}

/// The body the stage draws, and its drawing.
pub struct SandLive {
    pub sand: Sand,
    /// The course the body runs on (the drawing's own may differ while a carve stroke is painted).
    pub field: SolidField,
    pub draw: SandDraw,
    /// Goes up with every new body (a new setup).
    pub generation: u64,
}

/// What the thread and the editor share.
struct Shared {
    target: AtomicU32,
    stop: AtomicBool,
    /// The newest setup asked for, and how many have been asked for (counted under its lock).
    pending: Mutex<(Option<Arc<SandSetup>>, u64)>,
    /// How many setups asked for the body is built from.
    built: AtomicU64,
    /// The print of the setup the body plays.
    plays: AtomicU64,
    live: Mutex<Option<SandLive>>,
    /// The stage is waiting for the body: the thread lets it in before its next frame.
    wanted: AtomicBool,
    /// The Spouts whose mouths are in the rock of the body's course.
    in_rock: Mutex<Vec<ThingId>>,
    /// The body's frame (`u32::MAX`: none yet).
    reached: AtomicU32,
    /// The card's latest report.
    report: Mutex<Report>,
    failed: AtomicBool,
    /// How long the body's frames took, once a whole second is timed.
    pace: Mutex<Option<DraftPace>>,
}

/// The sand draft's thread.
pub struct SandDraftJob {
    shared: Arc<Shared>,
    /// (Taken when the job is let go, to wait for the thread to end.)
    thread: Option<JoinHandle<()>>,
}

impl SandDraftJob {
    /// Starts the draft of `setup` on `device` and `queue`.
    pub fn start(device: &wgpu::Device, queue: &wgpu::Queue, setup: Arc<SandSetup>) -> Option<SandDraftJob> {
        let shared = Arc::new(Shared {
            target: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            pending: Mutex::new((Some(setup), 1)),
            built: AtomicU64::new(0),
            plays: AtomicU64::new(0),
            live: Mutex::new(None),
            wanted: AtomicBool::new(false),
            in_rock: Mutex::new(Vec::new()),
            reached: AtomicU32::new(u32::MAX),
            report: Mutex::new(Report::default()),
            failed: AtomicBool::new(false),
            pace: Mutex::new(None),
        });
        let (device, queue, theirs) = (device.clone(), queue.clone(), shared.clone());
        let handle = std::thread::Builder::new()
            .name("sand draft".into())
            .spawn(move || {
                crate::thread_priority::set_this_thread(crate::thread_priority::Priority::Low);
                let _guard = FailGuard(theirs.clone());
                let mut run = Run {
                    sand_gpu: SandGpu::new(&device, &queue),
                    draw_gpu: SandDrawGpu::new(&device, &queue),
                    setup: None,
                    copies: Copies::default(),
                    generation: 0,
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
        Some(SandDraftJob { shared, thread: Some(handle) })
    }

    /// Starts the draft over with `setup` (the newest one given wins).
    pub fn restart(&self, setup: Arc<SandSetup>) {
        if let Ok(mut pending) = self.shared.pending.lock() {
            pending.0 = Some(setup);
            pending.1 += 1;
        }
        self.unpark();
    }

    fn unpark(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// Asks for the sand at frame `frame`.
    pub fn follow(&self, frame: u32) {
        if self.shared.target.swap(frame, Ordering::AcqRel) != frame {
            self.unpark();
        }
    }

    /// The body and its drawing: at once if the thread is between frames, else `None`, or with
    /// `wait` once the thread is done with the frame it is on.
    pub fn body(&self, wait: bool) -> Option<MutexGuard<'_, Option<SandLive>>> {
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

    /// Whether Spout `id`'s mouth is in the rock of the course the body runs on.
    pub fn in_rock(&self, id: ThingId) -> bool {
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

    /// The print of the setup the body plays (`SandSetup::print`).
    pub fn plays(&self) -> u64 {
        self.shared.plays.load(Ordering::Acquire)
    }

    /// The card's latest report of the body (two frames late).
    pub fn report(&self) -> Report {
        self.shared.report.lock().map(|r| *r).unwrap_or_default()
    }

    /// Whether the thread stopped by a fault.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Acquire)
    }

    /// How long the body's frames took, once a whole second of them is timed.
    pub fn pace(&self) -> Option<DraftPace> {
        self.shared.pace.lock().ok().and_then(|p| *p)
    }

    /// Whether it still has a frame or a setup to get to.
    pub fn busy(&self) -> bool {
        let asked = self.shared.pending.lock().map(|p| p.1).unwrap_or(0);
        let built = self.shared.built.load(Ordering::Acquire);
        !self.failed() && (built != asked || self.reached() != Some(self.target()))
    }
}

impl Drop for SandDraftJob {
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

    /// Waits while the stage is waiting for the body.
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
    Nothing,
    /// A new body or a step back.
    Other,
    Frame(FrameTiming),
}

/// What it takes to time a frame played (as Water's draft times its frames).
struct FrameTiming {
    started: Instant,
    /// The card's work to wait for (the sand engine sends a frame without waiting for it).
    wait: wgpu::SubmissionIndex,
    /// Whether the frame came right after the last one (else its time is the card's alone).
    after_rest: bool,
    grains: u32,
    steps: u32,
    timed: bool,
}

/// The thread's own side.
struct Run {
    sand_gpu: Arc<SandGpu>,
    draw_gpu: Arc<SandDrawGpu>,
    setup: Option<Arc<SandSetup>>,
    copies: Copies<SandState>,
    generation: u64,
    pace: DraftPace,
    last_end: Option<Instant>,
}

impl Run {
    /// Waits for the frame's work on the card (with the body's lock let go, so the stage is never
    /// kept waiting by this), and times it.
    fn time(&mut self, shared: &Shared, frame: FrameTiming) {
        let wait = wgpu::PollType::Wait { submission_index: Some(frame.wait), timeout: None };
        let _ = self.sand_gpu.device().poll(wait);
        if !frame.timed {
            self.last_end = None;
            return;
        }
        let started = if frame.after_rest { frame.started } else { self.last_end.unwrap_or(frame.started) };
        let seconds = self.pace.seconds;
        self.pace.record(started.elapsed().as_secs_f32() * 1000.0, frame.grains, frame.steps);
        if self.pace.seconds != seconds
            && let Ok(mut pace) = shared.pace.lock()
        {
            *pace = self.pace.timed();
        }
        self.last_end = Some(Instant::now());
    }

    /// Does one piece of work: a new body, a step back or a frame on.
    fn work(&mut self, shared: &Shared) -> Worked {
        let pending = shared.pending.lock().ok().and_then(|mut p| p.0.take().map(|s| (s, p.1)));
        if let Some((setup, asked)) = pending {
            self.begin(shared, setup);
            shared.built.store(asked, Ordering::Release);
            return Worked::Other;
        }
        let Some(setup) = self.setup.clone() else { return Worked::Nothing };
        let target = shared.target.load(Ordering::Acquire);
        let Ok(mut live) = shared.live.lock() else { return Worked::Nothing };
        let Some(live) = live.as_mut() else { return Worked::Nothing };
        let at = live.sand.frames();
        let worked = if target < at {
            self.copies.drop_after(target);
            live.sand = match self.copies.newest_at_or_before(target) {
                Some(copy) => Sand::from_state(self.sand_gpu.clone(), copy),
                None => setup.start(self.sand_gpu.clone(), &live.field),
            };
            Worked::Other
        } else if at < target {
            let after_rest = self.last_end.is_none();
            let started = Instant::now();
            setup.play_frame(&mut live.sand);
            let now = live.sand.frames();
            let report = live.sand.report();
            let steps = live.sand.steps_per_frame();
            // (The frame's own work is waited for with the lock let go.)
            let wait = self.sand_gpu.queue().submit(std::iter::empty());
            let copied = now.is_multiple_of(COPY_EVERY) && !self.copies.has(now);
            if copied {
                let state = live.sand.state();
                self.copies.keep(now, copy_size(&state), state);
                self.copies.prune(COPIES_MOST);
            }
            if let Ok(mut r) = shared.report.lock() {
                *r = report;
            }
            Worked::Frame(FrameTiming { started, wait, after_rest, grains: report.alive, steps, timed: !copied })
        } else {
            return Worked::Nothing;
        };
        shared.reached.store(live.sand.frames(), Ordering::Release);
        worked
    }

    /// A new body for `setup`, built with the body's lock let go, then swapped in.
    fn begin(&mut self, shared: &Shared, setup: Arc<SandSetup>) {
        self.pace = DraftPace::new(setup.factor as f32);
        self.last_end = None;
        if let Ok(mut pace) = shared.pace.lock() {
            *pace = None;
        }
        let field = setup.field();
        let sand = setup.start(self.sand_gpu.clone(), &field);
        let state = sand.state();
        self.copies = Copies::default();
        self.copies.keep(0, copy_size(&state), state);
        let draw = SandDraw::new(self.draw_gpu.clone(), &field, &setup.kinds);
        let in_rock = setup.spouts_in_rock(&field);
        self.generation += 1;
        let generation = self.generation;
        if let Ok(mut live) = shared.live.lock() {
            *live = Some(SandLive { sand, field, draw, generation });
        }
        if let Ok(mut ids) = shared.in_rock.lock() {
            *ids = in_rock;
        }
        if let Ok(mut r) = shared.report.lock() {
            *r = Report::default();
        }
        shared.plays.store(setup.print, Ordering::Release);
        self.setup = Some(setup);
        shared.reached.store(0, Ordering::Release);
    }
}

/// About how much memory a restart copy takes.
fn copy_size(state: &SandState) -> u64 {
    let grains = std::mem::size_of_val(state.grains.as_slice()) as u64;
    let springs = state.springs.iter().map(|s| std::mem::size_of_val(s.as_slice()) as u64).sum::<u64>();
    let field = (state.field.distance.len() * 4 + state.field.wetting.len() * 4 + state.field.owner.len() * 2) as u64;
    grains + springs + field
}
