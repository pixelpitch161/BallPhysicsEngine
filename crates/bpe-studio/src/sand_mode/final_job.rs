//! A Sand scene's final in the editor (Sand S2, Task 10): what the scene's final is now (found in the
//! finals folder by its print, again only when what it needs changes), Make final, and the final made
//! by itself while the editor rests, exactly as a Water scene's (Water fixes R1,
//! `water_mode::final_job`): one finals folder, one switch, one budget and one quiet time (all
//! `WaterFinal`'s), the same rules, the make on a thread with a graphics device of its own
//! ([`FinalJob`]), and the take's moments for the stage where it is made.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bpe_core::{Resolved, Scene, SimKind};
use bpe_kit::things::sand::finals::{SandBook, SandMake, SandStatus, read_book};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::{gb, this_card};
use bpe_sand::take::{TakeMoment, TakeReader};
use glam::Vec2;

use crate::water_mode::final_job::{FinalJob, QUIET, WaterFinal, Working, millions, trim};

/// The shortest time between two looks in the finals folder while the scene is being edited.
const FIND_EVERY: Duration = Duration::from_millis(250);

/// The bytes a grain takes in a take, a second, before a make measured it (the S1 table: about 20 MB
/// a second for a 1 px pour of 300,000 grains).
const BYTES_A_GRAIN_SECOND: f64 = 64.0;

/// How much of a Fill's outline its grains fill (round grains packed loosely).
const PACKED: f32 = 0.8;

/// What the scene's final is now.
#[derive(Clone)]
pub struct SandFound {
    /// The scene's revision it was found for, and what it needs (its print and frames).
    revision: u64,
    need: u64,
    pub make: SandMake,
    pub status: SandStatus,
    /// The scene's own take's book, when there is one.
    pub book: Option<SandBook>,
    /// The bytes the scene's own take holds, once a second of it is made.
    take_bytes: Option<u64>,
    /// About how many grains the final holds at its end (the spouts' sand and the fills').
    pub grains_about: u32,
}

impl SandFound {
    /// The seconds the final holds.
    pub fn length(&self) -> f64 {
        f64::from(self.make.frames.saturating_sub(1)) / 60.0
    }

    /// The grains the final holds at its fullest: the take's once it is whole, else about.
    pub fn grains(&self) -> u32 {
        match &self.book {
            Some(book) if self.status.complete() => book.grains,
            Some(book) => book.grains.max(self.grains_about),
            None => self.grains_about,
        }
    }

    /// The room on the disk a make from where it would start takes, about: what the take measured
    /// a second (once it made one), else 64 bytes a grain a second.
    pub fn room(&self) -> u64 {
        let left = f64::from(self.make.frames.saturating_sub(self.status.restart)) / 60.0;
        let made = self.status.made.min(self.make.frames);
        let measured = self.take_bytes.filter(|_| made >= 60).map(|bytes| bytes as f64 / f64::from(made) * 60.0);
        let a_second = measured.unwrap_or(f64::from(self.grains()) * BYTES_A_GRAIN_SECOND);
        (a_second * left).ceil() as u64
    }

    /// About how long a make takes from where it would start (`None` before a make of this scene
    /// measured it).
    pub fn seconds_to_make(&self) -> Option<f64> {
        let book = self.book.as_ref()?;
        Some(book.seconds_a_frame()? * f64::from(self.make.frames.saturating_sub(self.status.restart) + 1))
    }

    /// What making it takes, in words: "about 3 min and 1.2 GB", or "about 1.2 GB" before a make
    /// measured the time.
    pub fn making_words(&self) -> String {
        let room = gb(self.room());
        match self.seconds_to_make() {
            Some(s) => format!("about {} and {room}", crate::export_window::minutes(s as f32)),
            None => format!("about {room}"),
        }
    }
}

/// About how many grains `make` holds at its end: what its spouts pour (a quarter second at a time,
/// as their keyframes say) and its fills hold, each in grains of its Sand's size.
fn grains_about(make: &SandMake) -> u32 {
    let setup = &make.setup;
    let grain = |kind: u8| {
        let size = setup.kinds.get(usize::from(kind)).map_or(4.0, |k| k.size.max(0.5));
        f64::from(size * size * std::f32::consts::FRAC_PI_4)
    };
    let mut grains = 0.0;
    for quarter in 0..make.frames.saturating_sub(1).div_ceil(15) {
        for spout in setup.spouts_at(quarter * 15) {
            grains += f64::from(spout.rate) * 0.25 / grain(spout.kind);
        }
    }
    for fill in &setup.fills {
        let area = f64::from(area_of(&fill.outline) * fill.fullness.clamp(0.0, 1.0) * PACKED);
        grains += area / grain(fill.kind);
    }
    grains.min(f64::from(bpe_sand::numbers::MOST_GRAINS)) as u32
}

/// The area inside a closed outline.
fn area_of(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n).map(|i| outline[i].perp_dot(outline[(i + 1) % n])).sum::<f32>().abs() / 2.0
}

/// Starts making `make` into `finals` on a thread of its own; `ctx` is asked to draw again as it goes.
fn start_job(make: SandMake, finals: Finals, ctx: Option<eframe::egui::Context>) -> FinalJob<SandBook> {
    let (print, by_itself) = (make.print(), make.by_itself);
    FinalJob::start_with(print, by_itself, "sand final", ctx, move |device, queue, progress, halt| {
        let gpu = bpe_sand::SandGpu::new(device, queue);
        make.make(&gpu, &finals, progress, halt)
    })
}

/// A Sand scene's final in the editor.
pub struct SandFinal {
    pub job: Option<FinalJob<SandBook>>,
    pub found: Option<SandFound>,
    /// Look in the finals folder again (a make ended or made another second, a final was cleared).
    pub stale: bool,
    last_find: Option<Instant>,
    /// How the last make ended when it didn't finish (the status line says it), and whether it was
    /// a make by itself's.
    pub problem: Option<String>,
    problem_by_itself: bool,
    /// The make that just ended was a make by itself that stopped without being asked to by hand
    /// (the status line says nothing of it).
    pub ended_quietly: bool,
    /// The scene's revision last seen, and since when it has rested.
    pub quiet: (u64, Instant),
    /// The finals that don't make themselves again: stopped by hand, cleared by hand, or a make by
    /// itself of it failed.
    pub auto_off: Vec<u64>,
    /// What the finals made by themselves that ran to their end needed: not made by themselves
    /// again for the same need.
    ran: Vec<u64>,
    /// The need of the final the make by itself in hand was started for.
    making_need: Option<u64>,
    /// The finals made by themselves that an edit stopped: removed once the next one has begun,
    /// unless the scene is back at one.
    pub superseded: Vec<u64>,
    /// A final that needs more room than the budget lets it make by itself: its print, the budget
    /// then and the room it needs (not tried again until one of them changes).
    pub over_budget: Option<(u64, u64, u64)>,
    /// Make final was asked for while the final was making itself: that make stops, and Make
    /// final's starts once it has.
    pub then_make: bool,
    /// The second of sand the make had made when the finals folder was last looked in.
    seen_second: u32,
    /// The scene's final's print at a revision (a make by itself stops at once when it changes).
    print_at: Option<(u64, Option<u64>)>,
    /// The take the stage reads its moments from, and its print.
    reader: Option<(u64, TakeReader)>,
}

impl Default for SandFinal {
    fn default() -> Self {
        SandFinal::new()
    }
}

impl SandFinal {
    pub fn new() -> SandFinal {
        SandFinal {
            job: None,
            found: None,
            stale: true,
            last_find: None,
            problem: None,
            problem_by_itself: false,
            ended_quietly: false,
            quiet: (0, Instant::now()),
            auto_off: Vec::new(),
            ran: Vec::new(),
            making_need: None,
            superseded: Vec::new(),
            over_budget: None,
            then_make: false,
            seen_second: 0,
            print_at: None,
            reader: None,
        }
    }

    /// Finds the final of `scene` as it is at `revision` in `finals` (at most every [`FIND_EVERY`]
    /// while it keeps changing, and in the finals folder only when what it needs changed). Returns
    /// whether a find is still due.
    pub fn find(&mut self, revision: u64, scene: &Scene, resolved: &Resolved, finals: &Finals) -> bool {
        if scene.sim != SimKind::Sand {
            self.found = None;
            self.reader = None;
            return false;
        }
        let current = self.found.as_ref().is_some_and(|f| f.revision == revision);
        if current && !self.stale {
            return false;
        }
        if !self.stale && self.last_find.is_some_and(|t| t.elapsed() < FIND_EVERY) {
            return true;
        }
        self.last_find = Some(Instant::now());
        let root = resolved.things.get(&bpe_core::ThingId::ROOT);
        let settings = root.map(|r| <bpe_kit::SceneSettings as bpe_core::Settings>::from_params(&r.params));
        let length = f64::from(settings.unwrap_or_default().duration.max(0.0));
        let Some(make) = SandMake::of(scene, resolved, length) else {
            self.found = None;
            return false;
        };
        let mut h = DefaultHasher::new();
        (make.print(), make.frames).hash(&mut h);
        let need = h.finish();
        if !self.stale
            && let Some(found) = &mut self.found
            && found.need == need
        {
            (found.revision, found.make) = (revision, make);
            return false;
        }
        self.stale = false;
        // (The take may have grown or been cut back to a restart point: read afresh.)
        self.reader = None;
        let status = make.status(finals, this_card());
        let dir = finals.take_dir(make.print());
        let book = read_book(&dir).filter(|_| status.own);
        let take_bytes = book.as_ref().and_then(|_| TakeReader::open(&dir).ok()).map(|r| r.head().bytes);
        let grains_about = grains_about(&make);
        self.found = Some(SandFound { revision, need, make, status, book, take_bytes, grains_about });
        false
    }

    /// Starts making the scene's final into `finals` (nothing if one is being made or none is
    /// found); a make by itself gives way to it.
    pub fn start_make(&mut self, finals: &Finals, ctx: Option<&eframe::egui::Context>) {
        if let Some(job) = &self.job {
            // (A make by itself gives way: it stops, and this one starts from where it got to.)
            if job.by_itself {
                self.then_make = true;
                job.stop();
            }
            return;
        }
        let Some(found) = &self.found else { return };
        self.problem = None;
        self.job = Some(start_job(found.make.clone(), finals.clone(), ctx.cloned()));
    }

    /// The scene's final's print at `revision` (worked out again only when it changes).
    pub fn print_at(&mut self, revision: u64, scene: &Scene, resolved: &Resolved) -> Option<u64> {
        if let Some((r, print)) = self.print_at
            && r == revision
        {
            return print;
        }
        let print = SandMake::of(scene, resolved, 0.0).map(|make| make.print());
        self.print_at = Some((revision, print));
        print
    }

    /// The final made by itself, each frame, as [`WaterFinal::by_itself_frame`] (its switch, budget
    /// and folder are `shared`'s): a make by itself is held while you work, and stopped when it
    /// mustn't run or the scene's final's print (`print`, at `revision`, asked only while one runs)
    /// is no longer its own; once the next has begun, the finals made by themselves that an edit
    /// stopped are removed. With none running, one starts when the scene has rested for [`QUIET`],
    /// its final isn't made, it isn't one that is not to make itself, and the budget has room.
    pub fn by_itself_frame(
        &mut self,
        revision: u64,
        print: Option<u64>,
        working: Working,
        now: Instant,
        shared: &WaterFinal,
        ctx: Option<&eframe::egui::Context>,
    ) {
        if self.quiet.0 != revision || working.pointer {
            self.quiet = (revision, now);
        }
        if let Some(job) = &self.job {
            if !job.by_itself {
                return;
            }
            job.progress().hold.store(working.busy, Ordering::Release);
            let changed = print != Some(job.print);
            if (changed || !working.allowed || !shared.by_itself) && !job.stopping() {
                if changed && !self.superseded.contains(&job.print) {
                    self.superseded.push(job.print);
                }
                job.stop();
            }
            if job.progress().phase.load(Ordering::Acquire) >= 1 && !job.stopping() {
                let (finals, keep) = (&shared.finals, [Some(job.print), print]);
                self.superseded
                    .retain(|p| keep.contains(&Some(*p)) || (!finals.clear_by_itself(*p) && finals.by_itself(*p)));
            }
            return;
        }
        if !shared.by_itself || !working.allowed || working.busy || now.saturating_duration_since(self.quiet.1) < QUIET
        {
            return;
        }
        let Some(found) = self.found.as_ref().filter(|f| f.revision == revision) else { return };
        let own = found.make.print();
        let tried = self.over_budget.is_some_and(|(print, budget, _)| print == own && budget == shared.budget);
        if found.status.complete() || self.auto_off.contains(&own) || self.ran.contains(&found.need) || tried {
            return;
        }
        let room = found.room();
        if !shared.finals.room_by_itself(shared.budget, room, &[own]) {
            self.over_budget = Some((own, shared.budget, room));
            return;
        }
        self.over_budget = None;
        let make = SandMake { by_itself: true, ..found.make.clone() };
        self.making_need = Some(found.need);
        self.problem = None;
        self.job = Some(start_job(make, shared.finals.clone(), ctx.cloned()));
    }

    /// A pretend make by itself of the scene's final as it is, as one started when the scene
    /// rested is (tests; its sender ends it).
    #[cfg(test)]
    pub fn pretend_by_itself(&mut self) -> std::sync::mpsc::Sender<Result<SandBook, String>> {
        let found = self.found.as_ref().expect("a scene's final");
        let (mut job, ended) = FinalJob::pretend(found.make.print(), 0, 3, 15);
        job.by_itself = true;
        self.making_need = Some(found.need);
        self.job = Some(job);
        ended
    }

    /// Looks in the finals folder again each time the make has made another second of sand, so the
    /// stage shows the frames as they are made.
    pub fn look_as_it_makes(&mut self) {
        let Some(job) = &self.job else { return };
        let second = job.progress().at.load(Ordering::Acquire) / 60;
        if second != self.seen_second {
            self.seen_second = second;
            self.stale = true;
        }
    }

    /// Stops the make at its next frame (its whole seconds are kept).
    pub fn stop_make(&mut self) {
        self.then_make = false;
        if let Some(job) = &self.job {
            job.stop();
        }
    }

    /// Stop making pressed: a make by itself of this final doesn't start again until the scene's
    /// physics changes.
    pub fn stop_by_hand(&mut self) {
        if let Some(job) = self.job.as_ref().filter(|job| job.by_itself)
            && !self.auto_off.contains(&job.print)
        {
            self.auto_off.push(job.print);
        }
        self.stop_make();
    }

    /// Follows the make: `Some(true)` the frame it finished, `Some(false)` the frame it stopped
    /// (whatever it had made by then is kept) or failed (the reason in `problem`).
    pub fn follow(&mut self) -> Option<bool> {
        let ended = self.job.as_mut()?.ended()?;
        let job = self.job.take()?;
        let stopped = job.stopping();
        self.stale = true;
        self.seen_second = 0;
        self.ended_quietly = job.by_itself && stopped && !self.auto_off.contains(&job.print);
        let need = self.making_need.take();
        match ended {
            Ok(_) if stopped => Some(false),
            Ok(_) => {
                // (A make by itself that ran to its end doesn't start again for the same need.)
                if let Some(need) = need.filter(|_| job.by_itself) {
                    self.ran.push(need);
                }
                Some(true)
            }
            Err(_) if stopped => Some(false),
            Err(why) => {
                // (Nor one that failed, for its final.)
                if job.by_itself && !self.auto_off.contains(&job.print) {
                    self.auto_off.push(job.print);
                }
                self.problem_by_itself = job.by_itself;
                self.problem = Some(why);
                Some(false)
            }
        }
    }

    /// Removes the scene's own final from `finals`; cleared by hand, it doesn't make itself again.
    pub fn clear_this(&mut self, finals: &Finals) -> anyhow::Result<()> {
        let Some(found) = &self.found else { return Ok(()) };
        let print = found.make.print();
        finals.clear(print)?;
        self.cleared(print);
        Ok(())
    }

    /// Every final was cleared: the scene's doesn't make itself again.
    pub fn cleared_all(&mut self) {
        if let Some(print) = self.found.as_ref().map(|f| f.make.print()) {
            self.cleared(print);
        }
    }

    fn cleared(&mut self, print: u64) {
        if !self.auto_off.contains(&print) {
            self.auto_off.push(print);
        }
        self.stale = true;
        self.over_budget = None;
        self.reader = None;
    }

    /// Whether the make in hand is of the scene as it is now.
    pub fn making_this(&self) -> bool {
        match (&self.job, &self.found) {
            (Some(job), Some(found)) => job.print == found.make.print(),
            _ => false,
        }
    }

    /// Whether the scene's own final is made at `frame` (the stage shows it there).
    pub fn made_at(&self, frame: u32) -> bool {
        self.found.as_ref().is_some_and(|found| found.status.own && found.status.good_at(frame))
    }

    /// The scene's own take's moment `frame`, where it is made (`None`: the stage shows the draft).
    pub fn moment(&mut self, finals: &Finals, frame: u32) -> Option<&TakeMoment> {
        if !self.made_at(frame) {
            return None;
        }
        let print = self.found.as_ref()?.make.print();
        if self.reader.as_ref().is_none_or(|(p, reader)| *p != print || reader.frames() <= frame) {
            self.reader = TakeReader::open(&finals.take_dir(print)).ok().map(|reader| (print, reader));
        }
        let (_, reader) = self.reader.as_mut()?;
        reader.moment(frame).ok()
    }

    /// The print of the take [`SandFinal::moment`] reads.
    pub fn shown_print(&self) -> Option<u64> {
        self.found.as_ref().map(|f| f.make.print())
    }

    /// What the status line says of the final: its words and whether they tell a problem.
    /// `by_itself`: whether finals make themselves (the over-budget words say so only then).
    pub fn words(&self, by_itself: bool) -> Option<(String, bool)> {
        if let Some(job) = self.job.as_ref().filter(|job| job.by_itself) {
            let percent = (job.progress().share() * 100.0).floor() as u32;
            let waiting = if job.progress().hold.load(Ordering::Acquire) { " (waiting while you work)" } else { "" };
            return Some(match job.building() {
                true => (format!("· Making the final by itself: laying out the course{waiting}"), false),
                false => (format!("· Making the final by itself: {percent} %{waiting}"), false),
            });
        }
        if let Some(job) = &self.job {
            let percent = (job.progress().share() * 100.0).floor() as u32;
            let left = job.seconds_left().map(|s| format!(" · about {} left", crate::export_window::minutes(s)));
            let doing = match (job.building(), self.making_this()) {
                (true, _) => "· Making the final: laying out the course",
                (false, true) => "· Making the final:",
                (false, false) => "· Making the final of the scene as it was:",
            };
            return Some(match job.building() {
                true => (doing.to_owned(), false),
                false => (format!("{doing} {percent} %{}", left.unwrap_or_default()), false),
            });
        }
        if let Some(why) = &self.problem {
            return Some(match self.problem_by_itself {
                true => (format!("· The final couldn't make itself: {why}"), true),
                false => (format!("· The final stopped: {why}"), true),
            });
        }
        let found = self.found.as_ref()?;
        let status = &found.status;
        let over = self.over_budget.filter(|o| by_itself && !status.complete() && o.0 == found.make.print());
        if let Some((_, budget, room)) = over {
            return Some((
                format!(
                    "· Final: about {}, more than the {} for finals made by themselves: press Make final to make it",
                    gb(room),
                    gb(budget)
                ),
                false,
            ));
        }
        let words = match (&found.book, status.own) {
            (Some(book), true) => {
                let made = (f64::from(status.made) / 60.0).min(found.length());
                let bytes = found.take_bytes.map(|b| format!(", {}", gb(b))).unwrap_or_default();
                format!(
                    "· Final: {} grains, {} s of {} made{bytes}",
                    millions(book.grains),
                    trim(made),
                    trim(found.length())
                )
            }
            _ => format!("· Final: about {} grains, {} (estimate)", millions(found.grains()), found.making_words()),
        };
        Some((words, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_has_its_area() {
        let square = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)];
        assert_eq!(area_of(&square), 100.0);
        let mut back = square;
        back.reverse();
        assert_eq!(area_of(&back), 100.0, "either way round");
    }
}
