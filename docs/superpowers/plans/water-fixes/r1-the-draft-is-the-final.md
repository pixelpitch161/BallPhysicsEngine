# Water fixes R1: the draft is the final (Implementation Plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a Water scene's stage shows water that is (or soon becomes) the video's: the draft runs at the finest
detail the card plays live (**Auto**, up to the Final detail itself), and the final is **made by itself** in the
background whenever the scene rests, the stage showing its frames wherever they are made.

**Architecture:** the kit gains Auto and Very fine draft details, a way to build the draft at any cell (at the
Final cell it *is* the final's setup), a by-itself mark and a budget on the finals folder, and a make that can be
held and paced. The studio's draft thread times its frames; a small `AutoDetail` picks the cell before plays from
those times and the drops estimate; `WaterFinal` starts, holds and stops a by-itself make by rules on the editor's
state; the stage shows a made final in Draft view too.

**Tech Stack:** Rust, wgpu (the window's device for the draft, a headless device for the make), egui 0.37 +
egui_kittest for the editor tests.

**Spec:** `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, section "R1: the draft is the final".
Background: `docs/notes/water.md` parts 2b (the draft), 8 (Make final, takes, the finals folder), 9b (too big for
the card), 10 (`WaterStore`); hand-over `/mnt/project-files/ballphysics/water-fixes/handover.md` (R1).

## Global Constraints

- One pull request and one merge for R1; focused tests while building; full CI once at the end; merge after CI is
  green and one review. Notes (`docs/notes/water.md`, "R1 as built") in the same PR.
- Never build or install the exe. No new built-in scenes. No demo videos.
- Physics code (bpe-core, bpe-runtime, bpe-kit) never calls `f32::sin/exp/powf/...` (clippy refuses): R1's maths
  is plain arithmetic and comparisons only.
- No colour is made up outside `style/` (a test checks); plain-language words in the UI, no symbols the default fonts
  lack.
- kittest: every new control named (`labelled_by`), pickers as `menu_button`s.
- Sibling threads R2 (carve tools, `carve_tool.rs`, `solid_edit.rs`, `chooser.rs`), R3 (`look.wgsl`, lamps, the
  stage's lamp markers and `stage.rs::look_now`), R4 (`bpe-water drops/`) run at the same time: R1 does not edit
  those files' parts. In `stage.rs` R1 changes only `water()` and the one `setup_of` call in `update_preview`.
- Old scene files open; a scene that never set Draft detail opens at Auto (see decision 2).

## Decisions

1. **Auto's ladder** is 12, 8, 6, 4, 3 px, then the scene's Final cell (Coarse 3, Normal 2, Fine 1.5); a rung not
   coarser than the Final cell is left out, so Final Coarse gives 12, 8, 6, 4, 3. Auto never goes finer than Final.
2. **Default.** `DraftDetail` gains `Auto` (the `#[default]`, first in the list) and `VeryFine` (4 px, after Fine).
   Choices are saved by name, so a scene that set a detail keeps it; a scene that left it at the old default had
   nothing saved and opens at Auto (scene files store only changed settings, and old scenes need not look the same,
   CLAUDE.md). Outside the editor (the command line's `--draft`, Video mode's draft clips, the Scenes window's
   posters) Auto means 8 px, as Normal did: `DraftDetail::Auto.cell_px()` is 8.
3. **The draft at a picked cell.** `WaterSetup::draft_at(scene, resolved, cell)`: the scene's draft at `cell`; when
   `cell` equals the Final cell it returns `WaterSetup::final_of(..)` itself, so its print is the take's setup print
   and its water is the final's by construction (same cell, Numbers, steps, Surface pull cap, inputs). Every setup's
   print now also hashes its cell's bits, so a new pick restarts the draft.
4. **Keeping the draft's frames as the take: no.** The draft follows the playhead and goes back through copies; a
   take is written in order by one maker holding its lock, with restart points, wet marks and follow maps per
   chunk. Recording from the draft would split `MakeFinal::play` in two and race the by-itself make for the same
   take. The final made by itself covers it (spec allows this). So the spec's "never starts while the draft keeps its
   frames" never applies.
5. **What a draft holds.** With Auto the draft holds up to `FINAL_MOST` (8 M) drops at every rung (Auto only picks a
   rung the card plays live, and a draft at the Final cell must pour what the final pours); a fixed detail keeps
   `DRAFT_MOST` (500 k). `WaterRun` passes the most with each setup (`DraftJob::restart(setup, most)`).
6. **How a draft frame is timed** (`DraftPace`, in the draft thread): a frame that follows the last one at once
   (catching up) is timed from the end of the last (`Water::frame` waits for the report of two frames back, so back
   to back this is the card's own pace); a frame after the thread was idle (playing live) is timed from its start to
   the card finishing it: an empty `queue.submit` after the frame gives a submission index, polled with
   `PollType::Wait` **after the body's lock is let go** (the stage is never kept waiting by the timing). The first
   `WARM` = 10 frames of a body aren't timed. Frames are grouped in seconds of 60; the pace keeps the slowest
   second's mean ms, its liquid drops and its mean steps a frame, and how many whole seconds were timed. A new body
   starts a new pace.
7. **When Auto picks** (never while playing):
   - *First pick* for a scene (opened, made, or Final detail changed), once `WaterFinal::find` has the drops estimate
     `drops_about`: with a known card cost (decision 9), the finest rung whose predicted ms a frame is at most half a
     frame; with none, 8 px. Rungs too big for the window's card (`bpe_water::too_big`) are never picked.
   - *After frames*: when a play stops, and when a physics edit restarts the draft while paused, from the body's
     pace if it has at least one whole second at the rung in use: slowest second over a frame (16.67 ms) → one rung
     coarser, and that rung is remembered as too slow at this `drops_about`; under half a frame → one rung finer,
     unless that finer rung was found too slow at `drops_about × 0.8` or fewer drops; else it stays. A draft that is
     too big for the card at its rung (`DraftJob::too_big`) goes one rung coarser at once.
   - A change of rung rebuilds the setup and restarts the draft (`WaterRun::set`), which is a restart the edit or
     stop makes anyway or one the paused stage absorbs.
8. **Flapping.** Coarser above one frame, finer below half, the too-slow memory and one rung a move keep it from
   swinging: a rung found too slow is only tried again when the drops estimate falls under 0.8 of what it was.
9. **Card cost** (`CardCost { card, ms_per_mega }`): ms a frame per million drop-steps, learned from the pace at each
   decision (slowest second's ms / (drops × steps / 1e6)), kept per card in the settings folder. Prediction for rung
   `c`: `ms_per_mega × drops_about × (final_cell / c)² × min(32, 128 / c) / 1e6` (128 / c is 16 steps at 8 px as
   measured in part 2b; per drop-step cost falls as drops grow, so finer rungs are predicted slower than they are:
   Auto errs coarse and the after-frames rule moves it finer).
10. **The status line** says the rung: `· Water: 52,300 drops (draft 3 px, Auto)`, and at the Final cell
    `· Water: 52,300 drops (draft 2 px, Auto: the same as the final)`. Fixed details read as today.
11. **Made by itself starts** when all hold: the switch is on; a Water scene; not Video mode; no export running; no
    make running; the scene's final is found and not complete, with frames to make; the scene has had no edit
    (`revision` unchanged) and no pointer held for `QUIET` = 1.5 s; the print isn't one the owner stopped by hand or
    one whose by-itself make failed (`auto_off`); and the budget has room (decision 13). It is `start_make` with
    `MakeFinal.by_itself = true` and the job's progress `paced`.
12. **Made by itself stops** (`stop_make`, its whole chunks kept): at once when the scene's physics print is no longer
    the job's (worked out from `MakeFinal::of(..).print()` on the revision that changed, not waiting for the 250 ms
    find), when the switch goes off, on entering Video mode, when an export starts, or when another scene opens
    (today's rule). A print stopped by an edit is put on `superseded`; once the next by-itself make has begun
    (progress phase ≥ 1, its links to the old take made) every superseded print that is not the scene's current
    print is removed **if it is still marked by itself** (`Finals::clear_by_itself`). Owner's makes (Make final,
    Make final and export) behave as today: an edit doesn't stop them.
13. **The budget.** A take made by itself has a `by-itself` file in its folder. `Make final` (and any make that is not
    by itself, e.g. the command line's) removes the mark from its take; so does an export that starts from a
    complete final (Build mode: the scene's; Video mode: each kept Water scene's complete take). Before a by-itself
    start, by-itself takes other than the scene's current print and not locked are removed oldest first (head's
    `last_used`) until their bytes plus the make's `room()` fit the budget (20 GB default, 2 to 1000 GB). If the make
    alone is more than the budget it doesn't start; the status line says so. The 30-day sweep stays for every take.
14. **Yielding.** The by-itself make's progress has `hold` and `paced`. The editor sets `hold` every frame while it is
    playing, a pointer is held, a run is due (`runs_due`), or the draft is busy (`DraftJob::busy`: building or
    catching up); the make waits before its next frame while `hold` is on (10 ms naps, `stop` still checked).
    `paced`: after each frame the make waits for the card (`Water::wait`), so at most one make frame is ever queued
    ahead of the stage. Owner's makes are neither held nor paced (as today). Task 7 times this on the owner's card;
    if a paced, held make still costs the stage more than a frame at its 95th percentile, R1 also naps the make
    between frames while the window is focused (set from that measure) and the notes say so.
15. **The stage** shows the final's moment wherever it is made and right (`FinalShown::Made`) in Draft view too, with
    no pill; Final view is as today. The draft always follows the playhead (also while a final is shown), so leaving
    the made stretch never waits for the draft to catch up. During any make `WaterFinal` looks in the finals folder
    again each time the make finishes a second of water (`progress.at / 60` changes), so made frames appear as they
    are made.
16. **Words.** Status line: `· Making the final by itself: 40 %`, `· Making the final by itself: laying out the
    course`, with ` (waiting while you work)` while held; a failed by-itself make: `· The final couldn't make
    itself: <why>` (problem colour); too big for the budget: `· Final: about <room>, more than the <budget> for finals
    made by themselves: press Make final to make it`. The Final lane: `being made by itself, at 0:01.00`. A by-itself
    make that ends by itself sets no status message unless it finished (`The final is made.`). Draft toggle hover:
    `Show the water as you edit: the final where it is made and up to date, the draft elsewhere.` Draft detail's help
    (doc comment): `How finely the water is worked out while you edit: coarser plays faster. Auto picks the finest
    your graphics card plays live for this scene, up to the Final detail itself.`
17. **The Finals menu** gains, at its top: a checkbox **Make the final by itself** (hover: `When the scene rests for a
    moment, its final is worked out in the background and the stage shows it where it is made. Kept with the
    editor's settings, not in the scene.`) and **Room for finals made by themselves** (a labelled drag value in GB;
    hover: `When finals made by themselves need more room than this, the oldest of them are removed. Finals made with
    Make final, or exported, are never removed this way.`). Stop making pressed on a by-itself make puts its print in
    `auto_off` (it doesn't start again until the physics changes) and says `Stopped making the final. What was made is
    kept.` as today.
18. **Kept with the editor's settings**: `water-finals-next.txt` in the settings folder, lines `by_itself=true`,
    `budget_gb=20`, `card=<name>`, `cost=<ms_per_mega>`; read at start, written when changed, only when
    `persist_settings` (tests never write).

## Review Focus

1. **A course too big for the card at a fine rung** (a 16-screen course): Auto must skip rungs `too_big` refuses and
   step coarser at once if the draft reports too big; it must never leave the stage with no water. Test in Task 4.
2. **A scene shorter than a second, or a play stopped after a few frames**: no whole second is timed, so Auto must not
   move on no evidence. Test in Task 4.
3. **A final bigger than the whole budget**: it must not start by itself, must say so, and Make final must still
   make it. Test in Task 5.
4. **Undo back to a print whose by-itself take was put on `superseded`**: cleaning must never remove the take of the
   scene's current print. Test in Task 5.
5. **An auto make running when an export or Video mode starts**: it must stop (no lock clash with the command line's
   make, no card contention); a by-itself make that fails (no room on the disk) must not start again and again for
   that print. Tests in Task 5.

---

### Task 1: Auto and Very fine, and the draft at any cell (kit)

**Files:**
- Modify: `crates/bpe-kit/src/modules/water/scene.rs` (`DraftDetail`, `WaterWorld` default and doc, `auto_ladder`)
- Modify: `crates/bpe-kit/src/modules/water/mod.rs` (re-export, `detail_reads_as_the_design_says`)
- Modify: `crates/bpe-kit/src/things/water/draft.rs` (`of_detail` takes the cell, `draft_at`, print hashes the cell)
- Test: `crates/bpe-kit/src/things/water/draft/tests.rs`

**Interfaces:**
- Produces: `DraftDetail::{Auto, Coarse, Normal, Fine, VeryFine}` (`Auto` default); `DraftDetail::cell_px()` (Auto 8,
  VeryFine 4); `pub fn auto_ladder(final_detail: FinalDetail) -> Vec<f32>` (coarsest first, ends at the Final cell);
  `WaterSetup::draft_at(scene: &Scene, resolved: &Resolved, cell: f32) -> WaterSetup`.

- [ ] **Step 1: Write the failing tests**
  - `modules::water::tests::detail_reads_as_the_design_says`: `[Coarse, Normal, Fine, VeryFine].map(cell_px) ==
    [12, 8, 6, 4]`, `DraftDetail::Auto.cell_px() == 8.0`, `WaterWorld::default().draft_detail == DraftDetail::Auto`,
    `DraftDetail::from_name("very_fine") == Some(VeryFine)`, `from_name("auto") == Some(Auto)`.
  - `auto_ladder(Normal) == [12, 8, 6, 4, 3, 2]`, `auto_ladder(Fine) == [12, 8, 6, 4, 3, 1.5]`,
    `auto_ladder(Coarse) == [12, 8, 6, 4, 3]`.
  - `draft::tests::the_draft_at_a_cell_and_at_the_final_cell`: on the tests' chamber scene with Draft detail Auto,
    `draft_at(.., 4.0).cell == 4.0`, `draft_at(.., 4.0).print != draft_at(.., 6.0).print`,
    `draft_at(.., 2.0).print == WaterSetup::final_of(..).print` and its `detail == Detail::Final`,
    `draft_at(.., 8.0).print == WaterSetup::of(..).print` (Auto outside the editor is 8 px).
- [ ] **Step 2: Run** `cargo test -p bpe-kit --lib water::draft::tests::the_draft_at modules::water::tests` → fail
  (no `Auto`, no `draft_at`).
- [ ] **Step 3: Implement.** `of_detail(scene, resolved, detail, cell: Option<f32>)` (the explicit cell wins over the
  card's); `draft_at` = `final_of` when `cell.to_bits() == final cell's bits`, else `of_detail(.., Draft, Some(cell))`;
  hash `cell.to_bits()` into the print next to the detail key. Update `WaterWorld`'s Draft detail doc comment to
  decision 16's help text. Keep `with_cell` (tests use it).
- [ ] **Step 4: Run** the step 2 tests and `cargo test -p bpe-kit --lib things::water` → pass (the `what_restarts`
  test still passes: Draft detail still restarts the draft).
- [ ] **Step 5: Commit** `water R1: Auto and Very fine draft details, the draft at any cell`.

### Task 2: by-itself takes, the budget, a held and paced make (kit)

**Files:**
- Modify: `crates/bpe-kit/src/things/water/finals.rs`
- Modify: `crates/bpe-kit/src/things/water/make.rs`
- Test: `finals.rs` unit tests; `crates/bpe-kit/tests/water_final.rs`

**Interfaces:**
- Produces (`Finals`): `mark_by_itself(&self, print: u64)`, `keep(&self, print: u64)` (removes the mark),
  `by_itself(&self, print: u64) -> bool`, `by_itself_bytes(&self, except: &[u64]) -> u64`,
  `room_by_itself(&self, budget: u64, needed: u64, spare: &[u64]) -> bool` (removes oldest unlocked by-itself takes
  not in `spare` until `bytes + needed <= budget`; false when it still doesn't fit), `clear_by_itself(&self, print:
  u64) -> bool` (removes it only if marked and not locked by a fresh lock). Const `BY_ITSELF: &str = "by-itself"`.
- Produces (`MakeFinal`): `pub by_itself: bool` (false from `of`). (`MakeProgress`): `pub hold: AtomicBool`,
  `pub paced: AtomicBool`.

- [ ] **Step 1: Write the failing tests**
  - `finals::tests::by_itself_takes_are_marked_kept_and_made_room_for`: three takes made with `made(..)`, marked by
    itself, `last_used` 3, 2, 1 days ago and one kept take; `room_by_itself(budget = bytes of one take, needed =
    one take's bytes, spare = [newest])` removes the two older marked takes, never the kept one or the spared one,
    and returns false when `needed` alone is over the budget; a take with a fresh `make.lock` is never removed;
    `clear_by_itself` on a kept take returns false and leaves it; `keep` then `by_itself` is false.
  - `tests/water_final.rs::a_make_by_itself_is_marked_and_make_final_keeps_it`: a 1 s scene made with `by_itself =
    true` → `finals.by_itself(print)`; the same made again with `by_itself = false` (complete already, the early
    return) → not marked.
  - `tests/water_final.rs::a_held_make_waits_and_a_paced_make_makes_the_same_take`: a 1 s scene; progress `hold` on
    for 300 ms from the start → `progress.at` stays at its start meanwhile, then off → finishes; a paced make of the
    same scene into another folder → every chunk file's bytes equal the unpaced take's.
- [ ] **Step 2: Run** `cargo test -p bpe-kit --lib things::water::finals` and `cargo test -p bpe-kit --test
  water_final a_make_by_itself a_held_make` → fail.
- [ ] **Step 3: Implement.** Marks are empty files written with `write_whole`. In `make()`: on the complete early
  return, `keep` unless by itself; after `finals.begin`, `mark_by_itself` when by itself and the take wasn't the
  scene's own already, else `keep` when not by itself. In `play()`: before each frame, while `progress.hold` and not
  `stop`, sleep 10 ms; after `frame_keeping`, `water.wait()` when `progress.paced`.
- [ ] **Step 4: Run** the step 2 tests → pass; `cargo test -p bpe-kit --test water_final` (the make's other tests)
  → pass.
- [ ] **Step 5: Commit** `water R1: finals made by themselves, their budget, a held and paced make`.

### Task 3: the draft's pace and its most (studio)

**Files:**
- Modify: `crates/bpe-studio/src/water_mode/draft.rs` (`Run`, `Shared`, `DraftJob`)
- Create: `crates/bpe-studio/src/water_mode/pace.rs` (`DraftPace`, pure)
- Modify: `crates/bpe-studio/src/water_mode/mod.rs`
- Test: `pace.rs` unit tests; `crates/bpe-studio/src/water_mode/draft/tests.rs`

**Interfaces:**
- Produces: `pub struct DraftPace { pub cell: f32, pub seconds: u32, pub worst_ms: f32, pub drops: u32, pub steps:
  f32 }` (`Copy`, `Default`) with `DraftPace::new(cell)`, `record(&mut self, ms: f32, drops: u32, steps: u32)`
  (ignores the first `WARM` = 10 frames; closes a second every 60 frames, keeping the slowest mean);
  `DraftJob::pace(&self) -> Option<DraftPace>` (`None` until one whole second); `DraftJob::restart(&self, setup:
  Arc<WaterSetup>, most: u32)`.

- [ ] **Step 1: Write the failing tests**
  - `pace::tests::the_slowest_second_is_kept`: 10 warm frames at 99 ms are ignored; 60 frames at 5 ms then 60 at
    12 ms → `seconds == 2`, `worst_ms == 12`, its drops and steps the second second's means; 59 more frames don't
    make a third second.
  - `draft::tests::the_draft_times_its_frames`: a chamber at Coarse, `wait_for(job, 90)` → `job.pace()` is `Some`,
    `cell == 12`, `seconds >= 1`, `worst_ms > 0`, `drops > 0`; after `job.restart(new setup, most)` and
    `wait_for(job, 5)` → `pace()` is `None` again.
  - `draft::tests::a_draft_holds_the_most_it_is_given_with_each_setup`: restart with `most = 50` → the body stops
    pouring at 50 (`full()`), as `start` with 50 does today.
- [ ] **Step 2: Run** `cargo test -p bpe-studio --lib water_mode::pace water_mode::draft::tests::the_draft_times
  water_mode::draft::tests::a_draft_holds_the_most` → fail.
- [ ] **Step 3: Implement** decision 6: `Run` keeps `pace: DraftPace`, `last_end: Option<Instant>` (cleared on a new
  body, a step back, and when the thread parks); `work` returns what to time (`None`, or the frame's start and the
  index of an empty submit to wait on); the loop polls outside the lock, then `record`s and publishes the pace
  (`Shared.pace: Mutex<Option<DraftPace>>`, set `None` by `begin`). `pending` carries `(setup, most)`.
- [ ] **Step 4: Run** the step 2 tests and `cargo test -p bpe-studio --lib water_mode::draft` → pass.
- [ ] **Step 5: Commit** `water R1: the draft times its frames`.

### Task 4: Auto draft detail in the editor (studio)

**Files:**
- Create: `crates/bpe-studio/src/water_mode/auto.rs` (`AutoDetail`, `CardCost`, decisions 7 to 9)
- Modify: `crates/bpe-studio/src/water_mode/draft.rs` (`WaterRun.auto`, `WaterRun::setup_of(&self, ..)`,
  `WaterRun::most_of`), `crates/bpe-studio/src/app/{runs,files,mod,playing,panels}.rs`,
  `crates/bpe-studio/src/water_mode/final_ui.rs` (first pick after find), `crates/bpe-studio/src/water_mode/stage.rs`
  (the `setup_of` call in `update_preview` only), `crates/bpe-studio/src/settings.rs` (the prefs file, decision 18)
- Test: `auto.rs` unit tests; `crates/bpe-studio/src/app/water_tests.rs`

**Interfaces:**
- Consumes: Task 1's `auto_ladder`, `draft_at`; Task 3's `DraftPace`, `DraftJob::pace`, `restart(setup, most)`.
- Produces: `pub enum Move { Coarser, Finer, Stay }`; `pub fn move_after(pace_ms: f32, finer_too_slow_at:
  Option<u32>, drops: u32) -> Move`; `AutoDetail { step: Option<usize>, too_slow: Vec<Option<u32>>, cost:
  Option<CardCost>, .. }` with `cell(&self, final_detail) -> f32`, `first_pick(&mut self, final_detail, drops:
  u32, fits: impl Fn(f32) -> bool) -> bool` (changed), `after_frames(&mut self, final_detail, pace: Option<DraftPace>,
  drops: u32, too_big: bool, card: &str) -> bool` (changed), `forget_scene(&mut self)`; `pub struct WaterPrefs {
  by_itself: bool, budget_gb: u32, cost: Option<CardCost> }` with `load_in(dir)`, `save_in(dir)`;
  `Studio::retune_water_draft(&mut self)` (rebuilds the setup, `set` when its print changed); `water_readout(drops,
  cell, full, auto: Option<bool>)` (`Some(at_final)` when Auto).

- [ ] **Step 1: Write the failing tests**
  - `auto::tests::moves_follow_the_slowest_second`: `move_after(17.0, None, n) == Coarser`, `(12.0, ..) == Stay`,
    `(8.0, None, n) == Finer`, `(8.0, Some(1000), 900) == Stay` (too slow at 1000, 900 ≥ 800),
    `(8.0, Some(1000), 700) == Finer`.
  - `auto::tests::the_first_pick_and_the_ladder`: no cost → 8 px; cost 3.0 ms a million drop-steps with 40 k drops
    at Final Normal → 2 px (prediction `3 × 40k × 1 × 32 / 1e6 = 3.84` ≤ 8.33); with 1 M drops → the finest rung
    whose prediction is ≤ 8.33; a `fits` that refuses under 6 px → never finer than 6 px; Final changed to Coarse
    with step 5 → cell 3.
  - `auto::tests::no_whole_second_means_no_move` (Review Focus 2) and `too_big_steps_coarser_at_once` (Review
    Focus 1): `after_frames(.., None, .., too_big: true, ..)` moves one rung coarser.
  - `auto::tests::a_rung_found_too_slow_is_not_tried_again`: 6 → 4 (fast) → 4 measured slow → 6 → 6 measured fast →
    stays 6 at the same drops; at 0.7 × the drops → 4.
  - `auto::tests::the_cost_is_learned_and_kept`: `after_frames` with a pace learns `cost` for the card;
    `WaterPrefs::save_in` / `load_in` round-trip in a temp folder (and a missing file gives `by_itself: true`,
    `budget_gb: 20`, no cost).
  - `app::water_tests::auto_detail_picks_before_plays_and_says_so`: a headless Water scene with a carve and a tap
    (Draft detail left at its default) → the setup's cell is 8 and the status readout says `(draft 8 px, Auto)`;
    a pretend pace (a test hook `WaterRun::pretend_pace`) of 5 ms set, `set_playing(true)` then `set_playing(false)`
    → the setup's cell is 6 and the draft restarted (`job.plays()` is the new print once built); a pace of 20 ms →
    back to 8; while playing a pace never moves it; with Draft detail Fine → 6 px and no ` Auto` in the readout.
- [ ] **Step 2: Run** `cargo test -p bpe-studio --lib water_mode::auto app::water_tests::auto_detail` → fail.
- [ ] **Step 3: Implement** decisions 7 to 10 and 18: `WaterRun::setup_of` reads the resolved Water card's Draft
  and Final detail; `Auto` → `WaterSetup::draft_at(.., self.auto.cell(final))`. `most_of(setup)` is `FINAL_MOST`
  for Auto, `DRAFT_MOST` else. `WaterRun::set(None)` keeps `auto` (only `forget_scene` on a new scene). Hooks:
  `set_playing(false)` from playing → `after_frames` then `retune_water_draft`; `restart_runs` when the water
  changes and not playing → `after_frames` first (its setup is then built at the new rung); `replace_scene` →
  `forget_scene`; `follow_water_final` after `find` → `first_pick` when `step` is `None`, the scene is at Auto and a
  `found` exists, then `retune_water_draft`. `fits(c)` is `bpe_water::too_big(device limits, &layout_for(size,
  c)).is_none()` with the window's device (no device: everything fits). Prefs load in `Studio::new` with the grid's,
  save when the cost or a Finals switch changes.
- [ ] **Step 4: Run** the step 2 tests, `cargo test -p bpe-studio --lib water_mode app::water_tests` → pass (the
  status line test's words change only for Auto).
- [ ] **Step 5: Commit** `water R1: Auto draft detail`.

### Task 5: the final made by itself (studio)

**Files:**
- Modify: `crates/bpe-studio/src/water_mode/final_job.rs` (`WaterFinal` fields and rules, `FinalJob.by_itself`,
  words), `crates/bpe-studio/src/water_mode/final_ui.rs` (`follow_water_final`, toolbar Stop making, the Finals menu),
  `crates/bpe-studio/src/timeline/mod.rs` (the lane's words only), `crates/bpe-studio/src/video_mode/finals.rs`
  (`VideoFinals::complete_takes() -> Vec<u64>`)
- Test: `crates/bpe-studio/src/app/final_tests.rs`

**Interfaces:**
- Consumes: Task 2's `Finals` marks and budget, `MakeFinal.by_itself`, `MakeProgress.{hold, paced}`; Task 4's
  `WaterPrefs`.
- Produces: `WaterFinal { pub by_itself: bool, pub budget: u64, quiet: (u64, Instant), pub auto_off: Option<u64>,
  superseded: Vec<u64>, seen_second: u32, .. }`; `WaterFinal::start_by_itself(&mut self, ctx) -> bool`;
  `FinalJob.by_itself: bool`; `const QUIET: Duration = 1.5 s`; `Studio::make_final_by_itself(&mut self, ctx,
  pointer_down: bool)` called from `follow_water_final`.

- [ ] **Step 1: Write the failing tests** (on `small(..)`, its quiet time set back by hand: `wf.quiet = (revision,
  Instant::now() - 2 s)`; jobs started for real on the tiny scene and stopped, or pretend jobs where only the rules
  are under test)
  - `final_tests::the_final_makes_itself_when_the_scene_rests`: before 1.5 s quiet no job; after → a job,
    `by_itself`, `progress.paced`; it finishes; the take is marked by itself; the status says `The final is made.`;
    the stage would show the final (`final_view::shown_at == Made` at 0.1 s).
  - `final_tests::an_edit_stops_it_and_a_look_edit_does_not`: a pretend by-itself job of the current print; a colour
    edit → still running; a fill size edit → `stopping()`, its print in `superseded`; once a new by-itself job's
    progress phase is 1, a marked take of the superseded print is gone and the current print's take is not
    (Review Focus 4: an undo back to the superseded print before that keeps it).
  - `final_tests::it_holds_while_you_work`: with a pretend by-itself job, `playing` → `hold` on; paused and the
    draft idle → off; pointer held → on; an owner's job is never held.
  - `final_tests::it_waits_for_video_mode_exports_and_the_switch` (Review Focus 5): Video mode, an export running, or
    the switch off → no start, and a running by-itself job is stopped; a by-itself make that failed puts its print in
    `auto_off` and doesn't start again; Stop making on a by-itself job does the same.
  - `final_tests::a_final_too_big_for_the_budget_waits_for_make_final` (Review Focus 3): budget 1 MB → no start, the
    words say `more than the 1 MB for finals made by themselves`; Make final still starts an owner's make.
  - `final_tests::the_finals_menu_has_the_switch_and_the_room`: the checkbox and the drag value are there and named;
    unticking stops a running by-itself job.
  - `final_tests::an_export_keeps_the_final`: a by-itself complete take, export started → no longer marked.
- [ ] **Step 2: Run** `cargo test -p bpe-studio --lib app::final_tests` → the new tests fail.
- [ ] **Step 3: Implement** decisions 11 to 17 (and 15's re-find during a make). The print check for stopping uses
  `MakeFinal::of(scene, resolved, length).print()` once per revision.
- [ ] **Step 4: Run** `cargo test -p bpe-studio --lib app::final_tests water_mode` → pass.
- [ ] **Step 5: Commit** `water R1: the final made by itself`.

### Task 6: the stage shows the final in Draft view (studio)

**Files:**
- Modify: `crates/bpe-studio/src/water_mode/stage.rs` (`water()` only), `crates/bpe-studio/src/water_mode/final_view.rs`
  (`pub fn shows_final(view: WaterView, shown: FinalShown) -> bool`), `final_ui.rs` (Draft toggle hover)
- Test: `crates/bpe-studio/src/water_mode/tests.rs` or `final_tests.rs`

- [ ] **Step 1: Write the failing test** `final_view::tests::draft_view_shows_the_final_where_it_is_made`:
  `shows_final(Draft, Made)` true, `(Draft, OutOfDate{..})` false, `(Draft, NotMade)` false, `(Final, OutOfDate{..})`
  true, `(Final, NotMade)` false; and in `final_tests` a made `small` scene's stage drawn in Draft view keeps the draft
  following the playhead (`job.target() == frame_of(time)`).
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement** decision 15 in `water()`: `job.follow(target)` before the final is drawn; the final is
  drawn when `shows_final(view, shown)`; the Final view's pills unchanged.
- [ ] **Step 4: Run** the tests and `cargo test -p bpe-studio --lib water_mode app::final_tests` → pass.
- [ ] **Step 5: Commit** `water R1: Draft view shows the final where it is made`.

### Task 7: timing on the owner's card

**Files:**
- Modify: `crates/bpe-kit/tests/water_final.rs` (an ignored test the card job's "Timings on the card" step runs)

- [ ] **Step 1: Write** `#[ignore] fn water_final_beside_the_draft()`: the `water_final_speed` scene (one screen two
  thirds full with a tap, 10 s). Prints, each line starting `water final:` (the step summary keeps those):
  the draft's ms a frame (frame and wait, 300 frames, the slowest second's mean, p95) at 12, 8, 6, 4, 3 and 2 px with
  its drops; then on the window-like device at 6 px, the stage frames' p50, p95 and max ms alone, beside an
  owner's make on a second headless device, beside a paced make, beside a held make; and the make's wall seconds
  for 5 s of water unpaced and paced.
- [ ] **Step 2: Run it in the container** once (`cargo test --release -p bpe-kit --test water_final
  water_final_beside -- --ignored --nocapture`) to see it runs and prints (numbers meaningless on lavapipe).
- [ ] **Step 3:** the final CI run prints it on the card (`Timings on the card`); write the numbers into the notes;
  apply decision 14's fallback if the paced, held make costs the stage more than a frame at p95.
- [ ] **Step 4: Commit** `water R1: timing the draft and the final on the card`.

### Task 8: notes, checks, review, merge

- [ ] `docs/notes/water.md`: "R1: the draft is the final (as built)" (what, where, decisions, measured, tests,
  known); this plan's "As built" section.
- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] Focused tests again where changed (`bpe-kit --lib things::water modules::water`, `--test water_final`,
  `bpe-studio --lib water_mode app::water_tests app::final_tests`).
- [ ] Push, draft PR (template headings), CI; one review (superpowers:requesting-code-review); fix; merge when green;
  message the coordinator.

## Not to do

- No change to how water moves (R4), to lamps or the look (R3), to carving tools (R2), to `look_now` in `stage.rs`.
- No recording of the draft's frames into a take (decision 4).
- Auto never changes the rung while playing; never finer than the Final detail.
- A by-itself make never removes a take that isn't marked by itself, and never one that is locked.
- Don't hold or pace the owner's own makes.

## As built

Built as planned, with these differences (the notes, `docs/notes/water.md` "R1: the draft is the final", have the
whole as-built summary):

- **The most drops travel with the setup**: `WaterSetup.most` (kit) is `DRAFT_MOST` for a draft at its own detail and
  `FINAL_MOST` for the final and for `draft_at`, and the print hashes it, so `WaterRun::most_of` wasn't needed;
  `WaterRun` passes `setup.most` to `DraftJob::start`/`restart`.
- **Studio glue** for Auto lives in `water_mode/auto_ui.rs` (`Studio::{pick_water_detail, water_frames_played,
  retune_water_draft, water_prefs, use_water_prefs, save_water_prefs, water_card}`); the first pick runs each frame from
  `follow_water_final` (and again when the scene's Final detail changes, `AutoDetail::final_is`); a draft too big for
  the card steps coarser there too. `WaterRun::pace()` reads the thread's pace (tests set `pretend_pace`).
- **`WaterPrefs`** lives in `settings.rs` with `budget_gb: u32`; `WaterFinal::new` starts with the switch off and
  `Studio::new` turns it on from the prefs (default on), so tests opt in.
- **`auto_off` is a list** of prints (stopped by hand, cleared by hand, or failed); a make by itself that ran to its end
  is remembered by what it needed (`ran`, `Found::need`) instead, so a longer scene or new slow motion makes the rest
  (review fix); a budget refusal is remembered per (print, budget) so the folder isn't
  read every frame (cleared by Clear this scene's final and Clear every final).
- **Make final while the final makes itself** (`then_make`): the make by itself stops and Make final's starts from where
  it got to; Make final and export waits for that.
- **The timing test** prints the draft at each of Auto's cells, the 6 px draft played live alone and beside an owner's,
  a paced and a held make on a second device, and a make's wall time unpaced and paced.
- **Review fixes** (one Opus review): Auto never steps finer to a cell the card can't hold and a too-big rung is never
  tried again; drops estimated well past Auto's pick (1.25 times) pick again while paused, coarser only; the drops are
  estimated at 8 px at the finest and from a part-made own take; the toolbar shows Make final beside Stop making while
  the final makes itself; a held make keeps its take's lock fresh and doesn't count its held time; a scene opened
  clears the superseded list; the course as it will be (carving's preview) at a grid of more than 150,000 nodes is
  worked out on its own thread, since Auto can make it the Final cell (11 ms at 2 px a screen, more on big courses).
- **Decision 14's fallback isn't built**: on the owner's card a held make leaves the stage's p95 at 15.56 ms (15.54 ms
  alone), so no nap is needed (`docs/notes/water.md`, R1 "Measured on the card").
