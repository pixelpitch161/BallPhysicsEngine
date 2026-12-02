//! An Army scene's battle in the editor: the setup the scene makes ([`ArmyRun`]), and a thread that
//! works the battle out and follows the playhead ([`BattleJob`]), so a big battle can play slower
//! but never holds the window up. The thread gets the engine's `Setup` and nothing else: it never
//! reads the scene. A battle always replays the same, so going back starts it again from the setup.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

use bpe_army::{Battle, Setup};
use bpe_core::ThingId;
use eframe::egui::{Rect, pos2};

/// How long the thread works before showing what it has.
const STRETCH: Duration = Duration::from_millis(40);

/// What the thread and the editor share.
struct Shared {
    /// The step the editor wants.
    target: AtomicU32,
    stop: AtomicBool,
    latest: Mutex<Option<Arc<Battle>>>,
    /// How often the thread started the battle again (asked for an earlier step).
    restarts: AtomicU32,
}

/// A battle worked out on its own thread, following the step the editor asks for.
pub struct BattleJob {
    shared: Arc<Shared>,
    thread: Thread,
    handle: Option<JoinHandle<()>>,
}

impl BattleJob {
    /// Starts working out the battle `setup` gives, from step 0.
    pub fn start(setup: Setup) -> BattleJob {
        let shared = Arc::new(Shared {
            target: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            latest: Mutex::new(None),
            restarts: AtomicU32::new(0),
        });
        let theirs = shared.clone();
        let handle = std::thread::Builder::new()
            .name("battle".into())
            .spawn(move || {
                crate::thread_priority::set_this_thread(crate::thread_priority::Priority::Low);
                let mut battle = Battle::new(&setup);
                let mut published = None;
                while !theirs.stop.load(Ordering::Relaxed) {
                    let target = theirs.target.load(Ordering::Acquire);
                    if target < battle.step_no() {
                        battle = Battle::new(&setup);
                        theirs.restarts.fetch_add(1, Ordering::Relaxed);
                    }
                    let started = Instant::now();
                    while battle.step_no() < target && started.elapsed() < STRETCH {
                        battle.step();
                        if theirs.stop.load(Ordering::Relaxed) {
                            return;
                        }
                    }
                    if published != Some(battle.step_no()) {
                        published = Some(battle.step_no());
                        // (Copied before the lock and the old one let go after it: the window, which
                        // reads `latest` every frame, never waits for a big battle being copied.)
                        let fresh = Some(Arc::new(battle.clone()));
                        let old = theirs.latest.lock().map(|mut latest| std::mem::replace(&mut *latest, fresh));
                        drop(old);
                    }
                    if battle.step_no() == theirs.target.load(Ordering::Acquire) {
                        // Woken when the editor wants another step.
                        std::thread::park_timeout(Duration::from_millis(100));
                    }
                }
            })
            .expect("a thread for the battle");
        BattleJob { shared, thread: handle.thread().clone(), handle: Some(handle) }
    }

    /// Asks for the battle at `step`.
    pub fn follow(&self, step: u32) {
        if self.shared.target.swap(step, Ordering::AcqRel) != step {
            self.thread.unpark();
        }
    }

    /// The battle as the thread last showed it.
    pub fn latest(&self) -> Option<Arc<Battle>> {
        self.shared.latest.lock().ok().and_then(|l| l.clone())
    }

    /// The step asked for last.
    pub fn target(&self) -> u32 {
        self.shared.target.load(Ordering::Acquire)
    }

    /// How often the battle was started again.
    #[cfg(test)]
    pub fn restarts(&self) -> u32 {
        self.shared.restarts.load(Ordering::Relaxed)
    }
}

impl Drop for BattleJob {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.thread.unpark();
        // (Not joined: the window never waits for it. It ends within one stretch.)
        self.handle.take();
    }
}

/// An Army scene's battle as the editor holds it.
#[derive(Default)]
pub struct ArmyRun {
    /// The engine's setup the scene makes, and the squad each of its squads is: squad `i` of the
    /// battle is `ids[i]`. `None` outside an Army scene.
    pub setup: Option<Setup>,
    pub ids: Vec<ThingId>,
    /// The battle at its start, made here when the setup changes: what Setup shows and what a
    /// click on the field is tested against.
    pub start: Option<Arc<Battle>>,
    /// Counts the setups, so the picture knows a new one from an old one at the same step.
    pub generation: u64,
    /// The battle being worked out, once the playhead has left the start.
    pub job: Option<BattleJob>,
    /// The boxes the squads stand in at the start ([`ArmyRun::bounds`]), made with the start.
    boxes: Vec<Option<Rect>>,
}

impl ArmyRun {
    /// Whether `setup` differs from the one held.
    pub fn changes(&self, setup: Option<&Setup>) -> bool {
        self.setup.as_ref() != setup
    }

    /// Holds `found` (the setup and its squads), dropping the battle worked out for the last one.
    pub fn set(&mut self, found: Option<(Setup, Vec<ThingId>)>) {
        self.job = None;
        self.generation += 1;
        match found {
            Some((setup, ids)) => {
                let start = Battle::new(&setup);
                self.boxes = boxes(&start, ids.len());
                self.start = Some(Arc::new(start));
                self.setup = Some(setup);
                self.ids = ids;
            }
            None => *self = ArmyRun { generation: self.generation, ..Default::default() },
        }
    }

    /// The battle at `step`: the start at step 0 (the job, if any, going back there too), else the
    /// job's latest (started here if it wasn't). `None` outside an Army scene.
    pub fn battle_at(&mut self, step: u32) -> Option<Arc<Battle>> {
        let setup = self.setup.as_ref()?;
        if step == 0 {
            if let Some(job) = &self.job {
                job.follow(0);
            }
            return self.start.clone();
        }
        let job = self.job.get_or_insert_with(|| BattleJob::start(setup.clone()));
        job.follow(step);
        job.latest().or_else(|| self.start.clone())
    }

    /// The latest step the job has shown, if it is running and what it showed isn't from before
    /// it went back (a step past the one asked for).
    pub fn reached(&self) -> Option<u32> {
        let job = self.job.as_ref()?;
        job.latest().map(|b| b.step_no()).filter(|&step| step <= job.target())
    }

    /// The box squad `id` stands in at the start ([`boxes`]).
    pub fn bounds(&self, id: ThingId) -> Option<Rect> {
        let i = self.ids.iter().position(|&s| s == id)?;
        self.boxes.get(i).copied().flatten()
    }

    /// The squad standing at field point `at` at the start: the last one in the setup first, as it
    /// is drawn on top.
    pub fn squad_at(&self, at: eframe::egui::Pos2) -> Option<ThingId> {
        (0..self.ids.len())
            .rev()
            .find(|&i| self.boxes.get(i).copied().flatten().is_some_and(|b| b.contains(at)))
            .map(|i| self.ids[i])
    }
}

/// The boxes the `squads` of a battle at its start stand in, in field units, in setup order: each
/// one's fighters' bounds and their bodies, and 3 more to make it easy to grab.
fn boxes(start: &Battle, squads: usize) -> Vec<Option<Rect>> {
    let mut found: Vec<Option<Rect>> = vec![None; squads];
    for f in start.fighters() {
        let Some(b) = found.get_mut(f.squad as usize) else { continue };
        let reach = f.kind.values().body + 3.0;
        let r = Rect::from_min_max(pos2(f.x - reach, f.y - reach), pos2(f.x + reach, f.y + reach));
        *b = Some(b.map_or(r, |b| b.union(r)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_for(job: &BattleJob, step: u32) -> Arc<Battle> {
        let started = Instant::now();
        loop {
            if let Some(b) = job.latest().filter(|b| b.step_no() == step) {
                return b;
            }
            assert!(started.elapsed().as_secs() < 60, "it gets to step {step}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_job_replays_the_same_battle_backwards_and_forwards() {
        let setup = bpe_army::setups::get("spears_riders");
        let job = BattleJob::start(setup.clone());
        job.follow(300);
        let first = wait_for(&job, 300).hash();
        job.follow(120);
        assert_eq!(wait_for(&job, 120).step_no(), 120);
        job.follow(300);
        let again = wait_for(&job, 300).hash();
        let mut here = Battle::new(&setup);
        here.run_to(300);
        assert_eq!((first, again), (here.hash(), here.hash()));
    }

    #[test]
    fn a_dropped_job_stops_its_thread() {
        let job = BattleJob::start(bpe_army::setups::get("example"));
        job.follow(u32::MAX);
        let handle = {
            let mut job = job;
            let handle = job.handle.take().unwrap();
            drop(job);
            handle
        };
        let started = Instant::now();
        while !handle.is_finished() {
            assert!(started.elapsed() < Duration::from_secs(2), "the thread ends soon after the drop");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
