# Army first build, part A: the battle engine (`bpe-army`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task
> (the project's rule is one thread per part, with one review at the end). Steps use checkbox (`- [ ]`) syntax.

**Goal:** A new crate, `bpe-army`, that turns a setup of squads into a battle that fights itself, the same on every
computer and every run. Nothing in the program changes yet.

**Architecture:** A port of the playable sketch's rules to Rust, on the processor, in field units (270 x 480), with
a fixed step of 1/60 s. Every stage of a step reads the state the stage before left and gathers its writes, so the
result never depends on the order fighters are visited in. All chance comes from a hash, never a shared generator.

**Tech Stack:** Rust (the pinned toolchain), `bpe-core` for `maths::Maths` and `dice`. No other dependency.

**Spec:** `docs/superpowers/specs/2026-12-01-army-first-build-design.md` (copy:
`/mnt/project-files/ballphysics/army-mode/first-build-design.md`). Read it first. The rules' reference is
`docs/superpowers/plans/army-mode/sketch-sim.js` (copy: `/mnt/project-files/ballphysics/army-mode/sketch-sim.js`).

## Global Constraints

- Aedan approved the design on 2026-12-01 22:31Z ("Yes, build it. Use Opus 5.5 on Extra Effort to build").
- The engine's numbers are the sketch's. **Don't tune a value unless a test in this plan can't pass without it**;
  if one has to move, write the old and new value and the reason in "As built" and in the hand-over.
- No platform maths: `f32::sin`, `cos`, `atan2`, `hypot`, `exp`, `powf`, `mul_add` and the like are refused by
  `clippy.toml`. Use `bpe_core::maths::Maths` (`det_sin`, `det_cos`, `det_atan2`). A length is
  `(dx * dx + dy * dy).sqrt()`. `sqrt`, `abs`, `floor`, `%`, `min`, `max` and `clamp` are fine.
- One core. No `rayon`, no threads, no `bpe-gfx`, no `wgpu`, no `serde` on engine types.
- No settings for strength, speed or behaviour. `Kind::values()` is the only source of a kind's numbers.
- Tests check what squads do and that battles end. **No test asserts which side wins.**
- Only the tests in this plan. Don't run the workspace suite locally; CI runs it once, on the one push at the end.
- One pull request for the part, pushed once at the end (CI runs on every push). Back up meanwhile with a git
  bundle in `/mnt/project-files/ballphysics/army-mode/`.
- Never build or install the exe. Never `#[ignore]` a test to get green (the speed test is ignored by design: it
  measures a machine).
- Commit messages and the pull request carry no model name.

## Review Focus

Inputs the design doesn't spell out, each pinned by a test in the task that owns the code:

1. **Two squads dropped on exactly the same spot.** Bodies at the very same place must still push apart (the sketch
   skips a pair at distance 0, so they would stay stuck together for ever). Task 4.
2. **A setup with nonsense numbers:** a place that is not a number or far off the field, wide or deep 0 or 5,000.
   It must become a legal setup, never a panic. Task 2.
3. **A very crowded field** (6,000 fighters, squads overlapping): steps stay finite and on the field, and a step
   doesn't go quadratic. Task 4 and the speed test in task 9.
4. **Going back in time:** `run_to` an earlier step gives exactly the battle a fresh run gives. Task 8.
5. **Luck at its ends** (0 and `u32::MAX`) and a battle that was over before it began (one side empty, or nothing
   placed): no panic, no winner declared, squads hold. Tasks 3 and 5.

## How the engine differs from the sketch

Port `faceSetup`, `slot`, `think`, `backAway`, `act`, `strike`, `shoot`, `separate` and the arrows' landing from
`sketch-sim.js` rule for rule and number for number, except:

1. **Stages gather, then write.** In the sketch a fighter moves and strikes while later fighters still read it.
   Here each stage is a function of the battle as the stage before left it, returning what to write; the writes
   happen after the whole stage, in fighter order. Hits on one fighter in one step are summed in fighter order.
   This is what lets cores be added later without changing a battle.
2. **Step order:** (a) grid of living fighters; (b) each squad's living count and middle; (c) squads think, reading
   every other squad's state as of the end of the last step, and the contact count the last step's fighters
   gathered; (d) fighters act: turn, move, choose a strike or a shot; (e) hits land, fighters fall; (f) grid again,
   bodies push apart, fighters are kept on the field; (g) arrows due this step land; (h) the outcome.
3. **Chance** is `luck(setup.luck, step, fighter, what_for)` (task 3), never a stream.
4. **Time is the step number.** `time() = step as f32 / 60.0`. An arrow stores `shot_at` and `lands_at` steps:
   `lands_at = shot_at + ((0.45 + d / 190.0) * 60.0).ceil() as u32`.
5. **No draw at 150 s.** The engine has no time limit.
6. **The outcome** is decided only if both sides had fighters at step 0. It is `Won(side)` when the other side has
   no living fighter in a squad that isn't running, and `NobodyLeft` when that is true of both in the same step.
   Once set it never changes. Stepping goes on working afterwards (winners hold, runners keep leaving).
7. **Fighters stay on the field:** after the push, a fighter whose squad isn't running is clamped to
   `body..=270 - body` and `body..=480 - body`. A running fighter that passes 6 beyond an edge is gone (not alive,
   and not added to the fallen).
8. **Bodies at the same place** (distance under 0.001) push apart along a direction from the two fighter numbers:
   the lower-numbered one goes towards `angle = 2.399963 * lower as f32` (`det_sin_cos`), the other the opposite way.
9. **An arrow lands** on the nearest living enemy within 4.5 of its landing point, found through the grid, not by
   scanning every fighter.
10. **The word "won"** is dropped: a squad with no enemy left is `Hold`.
11. Numbers are `f32`.

## File structure

```
crates/bpe-army/
  Cargo.toml          name, description, bpe-core only; feature `test-setups`; dev-dep on itself with it
  clippy.toml         a copy of crates/bpe-core/clippy.toml
  src/lib.rs          crate doc, constants, re-exports
  src/kinds.rs        Side, Kind, KindValues
  src/setup.rs        SquadSetup, Setup, Setup::mended, facing at the start
  src/luck.rs         For, luck
  src/strikes.rs      StrikeOdds, strike_odds
  src/battle.rs       Battle, Fighter, Squad, SquadState, Arrow, Fallen, Outcome; new, step, run_to, hash
  src/grid.rs         Grid (10-unit cells over the field, fighters outside go to the edge cells)
  src/think.rs        what a squad does (stage c)
  src/act.rs          what a fighter does (stage d), hits landing (stage e)
  src/push.rs         bodies push apart, the field's edge (stage f)
  src/arrows.rs       arrows land (stage g)
  src/setups.rs       the eight test setups (behind `test-setups`)
  tests/behaviour.rs  tasks 4 to 7
  tests/ends.rs       task 8
  tests/golden.rs, tests/golden-army.txt   task 8
  tests/speed.rs      task 9 (ignored)
```

Workspace `Cargo.toml`: add `bpe-army = { path = "crates/bpe-army" }` after the `bpe-water` line.

## The public interface (part B builds on exactly this)

```rust
// lib.rs
pub const FIELD: (f32, f32) = (270.0, 480.0);
pub const STEPS_PER_SECOND: u32 = 60;
pub const UP: f32 = -std::f32::consts::FRAC_PI_2;   // y runs down the screen
pub const DOWN: f32 = std::f32::consts::FRAC_PI_2;
pub const MAX_WIDE: u32 = 100;
pub const MAX_DEEP: u32 = 50;

// kinds.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side { Blue, Red }                    // Side::ALL, name() -> "Blue" | "Red", other()
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind { Spearmen, Archers, Riders }    // Kind::ALL, name() -> "Spearmen" | "Archers" | "Riders", values()
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindValues { pub body: f32, pub spacing: f32, pub speed: f32, pub health: i32, pub reach: f32,
                        pub hit: f32, pub turn: f32, pub range: Option<f32> }

// setup.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadSetup { pub side: Side, pub kind: Kind, pub x: f32, pub y: f32, pub wide: u32, pub deep: u32 }
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Setup { pub squads: Vec<SquadSetup>, pub luck: u32, pub can_run_away: bool }
impl Setup { pub fn mended(&self) -> Setup; pub fn fighters(&self) -> u32; }

// battle.rs
#[derive(Clone, Debug)]
pub struct Battle { /* private; keeps its mended Setup */ }
impl Battle {
    pub fn new(setup: &Setup) -> Battle;
    pub fn step(&mut self);
    pub fn run_to(&mut self, step: u32);          // forwards steps; backwards starts again from the setup
    pub fn step_no(&self) -> u32;
    pub fn time(&self) -> f32;
    pub fn setup(&self) -> &Setup;                // the mended one
    pub fn fighters(&self) -> &[Fighter];         // every fighter ever placed, in setup order, rank by rank
    pub fn squads(&self) -> &[Squad];             // in setup order
    pub fn arrows(&self) -> &[Arrow];             // in flight
    pub fn fallen(&self) -> &[Fallen];            // oldest first
    pub fn count(&self, side: Side) -> u32;       // living fighters in squads that aren't running
    pub fn outcome(&self) -> Option<Outcome>;
    pub fn hash(&self) -> u64;
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fighter { pub x: f32, pub y: f32, pub facing: f32, pub side: Side, pub kind: Kind, pub squad: u32,
                     pub health: i32, pub alive: bool, /* private: slot offset, cool, charged */ }
#[derive(Clone, Debug, PartialEq)]
pub struct Squad { pub side: Side, pub kind: Kind, pub x: f32, pub y: f32, pub facing: f32, pub middle: (f32, f32),
                   pub started: u32, pub alive: u32, pub state: SquadState, pub target: Option<u32>, /* private */ }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SquadState { Ready, Advance, Shoot, KeepAway, Wait, GoRound, Charge, Fight, Run, Hold }
impl SquadState { pub fn word(self) -> &'static str; }
    // "ready" "advance" "shoot" "keep away" "wait" "go round" "charge" "fight" "run" "hold"
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow { pub from: (f32, f32), pub to: (f32, f32), pub shot_at: u32, pub lands_at: u32, pub side: Side }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallen { pub x: f32, pub y: f32, pub facing: f32, pub side: Side, pub kind: Kind, pub step: u32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Won(Side), NobodyLeft }
```

`Battle` must be `Send` (a test asserts it): part B steps it on a worker thread.

The sketch's names map as: `cols` = `wide`, `rows` = `deep`, `q.a` = `Squad::facing`, `q.mx, q.my` = `middle`,
`q.n0` = `started`, `f.a` = `Fighter::facing`, `'away'` = `KeepAway`, `'flank'` = `GoRound`, `'rout'` = `Run`.

---

### Task 1: The crate, the sides and the kinds

**Files:** Create `crates/bpe-army/Cargo.toml`, `clippy.toml`, `src/lib.rs`, `src/kinds.rs`. Modify the workspace
`Cargo.toml` (one line).

**Interfaces:** Produces `Side`, `Kind`, `KindValues`, the constants above.

- [ ] **Step 1: Write the failing test** in `src/kinds.rs`:

```rust
#[test]
fn the_kinds_have_the_sketchs_numbers() {
    let v = Kind::Spearmen.values();
    assert_eq!((v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range), (2.2, 5.2, 13.0, 3, 5.5, 0.55, 1.6, None));
    let v = Kind::Archers.values();
    assert_eq!((v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range), (1.9, 6.4, 15.0, 1, 3.0, 0.3, 5.0, Some(135.0)));
    let v = Kind::Riders.values();
    assert_eq!((v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range), (3.1, 8.5, 36.0, 4, 4.5, 0.6, 3.0, None));
    assert_eq!(Kind::ALL.map(Kind::name), ["Spearmen", "Archers", "Riders"]);
    assert_eq!(Side::ALL.map(Side::name), ["Blue", "Red"]);
    assert_eq!(Side::Blue.other(), Side::Red);
}
```

- [ ] **Step 2:** `cargo test -p bpe-army kinds` fails to build (no crate).
- [ ] **Step 3:** Make the crate. `Cargo.toml` follows `crates/bpe-water/Cargo.toml`'s shape: `bpe-core.workspace =
  true` is the only dependency; `[features] test-setups = []`; `[dev-dependencies] bpe-army = { path = ".",
  features = ["test-setups"] }`. Description: "Army mode's own engine: squads of spearmen, archers and riders that
  fight on their own, on the processor, the same on every computer". Copy `clippy.toml` from `bpe-core` unchanged.
- [ ] **Step 4:** `cargo test -p bpe-army kinds` passes; `cargo clippy -p bpe-army --all-targets -- -D warnings` is
  clean.
- [ ] **Step 5:** Commit: "Army part A: the bpe-army crate, sides and kinds". This first commit also adds the design
  as `docs/superpowers/specs/2026-12-01-army-first-build-design.md`, this plan as
  `docs/superpowers/plans/army-mode/part-a-engine.md` and `docs/superpowers/plans/army-mode/sketch-sim.js`, copied
  from `/mnt/project-files/ballphysics/army-mode/`.

### Task 2: A setup becomes a battle at step 0

**Files:** Create `src/setup.rs`, `src/battle.rs` (types, `new`, the read-only methods), `src/setups.rs`.

**Interfaces:** Consumes task 1. Produces `SquadSetup`, `Setup`, `Setup::mended`, `Setup::fighters`, `Battle::new`
and every read-only method; `setups::all() -> Vec<(&'static str, Setup)>` and `setups::get(name) -> Setup`.

Decisions:
- `Setup::mended()`: `wide` to `1..=MAX_WIDE`, `deep` to `1..=MAX_DEEP`; an `x` or `y` that isn't finite becomes the
  field's middle (135, 240); then `x` to `8.0..=262.0`, `y` to `8.0..=472.0`. `Battle::new` mends first.
- Facing at the start (`faceSetup`): towards the nearest squad of the other side, by squad places; with none,
  Blue faces `UP` and Red `DOWN`. Ties go to the earlier squad.
- A fighter's slot is the sketch's `slot`: offsets `ox = (col - (wide - 1) / 2) * spacing`,
  `oy = (rank - (deep - 1) / 2) * spacing`, turned by the squad's facing. Fighters are made rank by rank, column by
  column, and start on their slots, facing as the squad does, with full health.
- A squad starts `Ready`. `started = alive = wide * deep`.
- The first strike wait: `cool = luck(luck, 0, fighter, For::StartWait) * 1.2` (task 3 fills this in; until then 0).
- `setups.rs` (field units; `Setup { luck: 1, can_run_away: false }`; "B"/"R" = side, then kind, x, y, wide x deep):

| Name | Squads |
| --- | --- |
| `example` | B spear 92,362 9x3; B spear 178,362 9x3; B archer 135,404 11x2; B rider 240,380 3x3; R spear 135,122 12x4; R archer 135,76 13x2; R rider 36,108 3x4; R rider 234,108 3x4 |
| `spears_riders` | B spear 135,360 10x3; R rider 135,120 4x4 |
| `spears_archers` | B spear 135,360 10x3; R archer 135,120 12x2 |
| `riders_archers` | B rider 135,360 4x3; R archer 135,120 12x2 |
| `archers_archers` | B archer 135,360 10x2; R archer 135,120 10x2 |
| `riders_riders` | B rider 135,360 4x3; R rider 135,120 4x3 |
| `spears_spears` | B spear 135,360 10x3; R spear 135,120 10x3 |
| `lone_rider` | B rider 135,360 1x1; R archer 135,120 20x10 |

- [ ] **Step 1: Write the failing tests** in `src/battle.rs` and `src/setup.rs`:

```rust
#[test]
fn a_squad_stands_in_ranks_facing_its_nearest_enemy() {
    let b = Battle::new(&setups::get("spears_riders"));
    assert_eq!((b.fighters().len(), b.squads().len(), b.step_no()), (30 + 16, 2, 0));
    assert_eq!((b.count(Side::Blue), b.count(Side::Red)), (30, 16));
    assert!((b.squads()[0].facing - UP).abs() < 1e-5 && (b.squads()[1].facing - DOWN).abs() < 1e-5);
    // Blue's front rank is nearer the enemy than its back rank, 5.2 apart, 10 across.
    let ys: Vec<f32> = b.fighters()[..30].iter().map(|f| f.y).collect();
    let (front, back) = (ys.iter().cloned().fold(f32::MAX, f32::min), ys.iter().cloned().fold(f32::MIN, f32::max));
    assert!((back - front - 2.0 * 5.2).abs() < 1e-3);
    assert!(b.fighters().iter().all(|f| f.alive && f.health == f.kind.values().health));
    assert_eq!(b.squads()[0].state, SquadState::Ready);
    assert!(b.outcome().is_none() && b.arrows().is_empty() && b.fallen().is_empty());
}
#[test]
fn with_no_enemy_blue_faces_up_and_red_down() { /* one Blue squad alone: facing == UP; one Red alone: DOWN */ }
#[test]
fn a_nonsense_setup_is_mended() {
    let s = Setup { squads: vec![
        SquadSetup { side: Side::Blue, kind: Kind::Spearmen, x: f32::NAN, y: -9e9, wide: 0, deep: 5_000 }], ..Default::default() }.mended();
    assert_eq!((s.squads[0].x, s.squads[0].y, s.squads[0].wide, s.squads[0].deep), (135.0, 8.0, 1, MAX_DEEP));
    assert_eq!(Battle::new(&s).fighters().len(), 50);
}
#[test]
fn a_battle_can_cross_threads() { fn is_send<T: Send>() {} is_send::<Battle>(); }
#[test]
fn the_eight_setups_are_the_sketchs() { /* setups::all().len() == 8; "example" has 190 Blue and 99 Red; "lone_rider" 1 and 200 */ }
```

- [ ] **Step 2:** `cargo test -p bpe-army` fails (nothing defined).
- [ ] **Step 3:** Implement the types, `Setup::mended`, `Setup::fighters` (the sum of `wide * deep` after mending),
  `Battle::new` and the read-only methods. `step` and `run_to` are `todo!()` until task 4.
- [ ] **Step 4:** The five tests pass.
- [ ] **Step 5:** Commit: "Army part A: a setup becomes a battle at step 0".

### Task 3: Luck and the odds of a strike

**Files:** Create `src/luck.rs`, `src/strikes.rs`.

**Interfaces:** Produces

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum For { StartWait = 1, StrikeWait, StrikeLands, ChargeBackfires, ShotWait, ShotAt, ShotAimX, ShotAimY, ArrowLands }
/// A number from 0 up to (not including) 1, the same every time for the same four inputs.
pub(crate) fn luck(luck: u32, step: u32, fighter: u32, what: For) -> f32;   // dice::unit24(dice::hash(&[luck, step, fighter, what as u32]))

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrikeOdds { pub lands: f32, pub takes: i32, pub backfires: f32 }   // backfire: the striker loses 2 health
pub(crate) fn strike_odds(striker: Kind, foe: Kind, from_the_front: bool, first_of_a_charge: bool) -> StrikeOdds;
```

`from_the_front` is the sketch's `front`: `cos(foe.facing) * (f.x - foe.x) + sin(foe.facing) * (f.y - foe.y) > 1`.
`first_of_a_charge` is true only for a rider whose `charged` is still false. The arrow's `ArrowLands` draw uses the
shooter's fighter number and the landing step.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn the_odds_are_the_sketchs() {
    use Kind::*;
    let o = |a, b, front, first| { let s = strike_odds(a, b, front, first); (s.lands, s.takes, s.backfires) };
    assert_eq!(o(Spearmen, Spearmen, true, false), (0.55, 1, 0.0));
    assert_eq!(o(Spearmen, Spearmen, false, false), (0.75, 2, 0.0));     // side or behind: 2, and 0.2 likelier
    assert_eq!(o(Spearmen, Riders, true, false), (0.70, 1, 0.0));        // spears hit riders 0.15 likelier
    assert_eq!(o(Archers, Riders, true, false), (0.30, 1, 0.0));
    assert_eq!(o(Riders, Spearmen, true, true), (0.20, 1, 0.6));         // a head-on charge at spears fails
    assert_eq!(o(Riders, Spearmen, false, true), (0.95, 3, 0.0));        // the same charge from behind
    assert_eq!(o(Riders, Archers, true, true), (0.95, 3, 0.0));
    assert_eq!(o(Riders, Archers, true, false), (0.60, 1, 0.0));         // after the first strike, an ordinary one
}
#[test]
fn luck_is_spread_evenly_and_repeats() {
    assert_eq!(luck(7, 3, 11, For::StrikeLands), luck(7, 3, 11, For::StrikeLands));
    assert_ne!(luck(7, 3, 11, For::StrikeLands), luck(7, 3, 11, For::StrikeWait));
    for l in [0, 1, u32::MAX] {
        let n = 20_000; let mean: f32 = (0..n).map(|i| luck(l, i, i * 7, For::ShotAt)).sum::<f32>() / n as f32;
        assert!((mean - 0.5).abs() < 0.01, "luck {l}: {mean}");
        assert!((0..n).all(|i| (0.0..1.0).contains(&luck(l, i, 3, For::ArrowLands))));
    }
}
```

(Compare the `f32` sums with a 1e-6 tolerance if exact equality fails on 0.55 + 0.2.)

- [ ] **Step 2:** They fail. **Step 3:** Implement both; set a fighter's first `cool` in `Battle::new` as task 2
  says. **Step 4:** They pass. **Step 5:** Commit: "Army part A: luck and the odds of a strike".

### Task 4: Bodies: squads walk, fighters keep their slots, bodies push apart

**Files:** Create `src/grid.rs`, `src/think.rs` (the walk at the nearest enemy only), `src/act.rs` (turn and move
only), `src/push.rs`. `Battle::step` runs stages a, b, c, d, f. Test: `tests/behaviour.rs`.

**Interfaces:** Produces `Battle::step`, `Battle::run_to` (forwards only for now). Internal shapes are the
implementer's, under difference 1: each stage takes `&Battle` and returns its writes.

Decisions: a fighter with no enemy within its search distance (20, riders 30) steers to its slot at up to
`speed * 1.3` and turns towards the squad's facing at 4 rad/s. The squad's anchor walks at the kind's speed and
turns at 1.4 rad/s (riders 2.4). The push is the sketch's `separate` (overlap times 0.6, shared 0.5 / 0.5, or
0.8 / 0.2 when a rider meets a foot soldier), gathered then applied, with differences 7 and 8.

- [ ] **Step 1: Write the failing tests** (`tests/behaviour.rs`; helper `run(setup, steps) -> Battle`):

```rust
#[test]
fn spearmen_walk_at_the_nearest_enemy() {
    let mut b = Battle::new(&setups::get("spears_spears"));
    let gap0 = b.squads()[0].middle.1 - b.squads()[1].middle.1;
    b.run_to(120);
    let gap = b.squads()[0].middle.1 - b.squads()[1].middle.1;
    assert!(b.squads().iter().all(|q| q.state == SquadState::Advance));
    assert!((gap0 - gap - 2.0 * 2.0 * 13.0).abs() < 6.0, "two squads at 13 a second for 2 s: {gap0} -> {gap}");
}
#[test]
fn bodies_never_end_up_inside_each_other() {
    // Two squads of the same side dropped on the same spot, and one enemy far away so they have somewhere to go.
    let s = |x, y, side| SquadSetup { side, kind: Kind::Spearmen, x, y, wide: 6, deep: 3 };
    let mut b = Battle::new(&Setup { squads: vec![s(135.0, 400.0, Side::Blue), s(135.0, 400.0, Side::Blue), s(135.0, 60.0, Side::Red)], luck: 1, can_run_away: false });
    b.run_to(180);
    let f = b.fighters();
    for i in 0..36 { for j in i + 1..36 {
        let d = ((f[i].x - f[j].x).powi(2) + (f[i].y - f[j].y).powi(2)).sqrt();
        assert!(d > 2.0, "fighters {i} and {j} are {d} apart");   // two bodies of 2.2 that share a slot settle about 3.5 apart
    } }
}
#[test]
fn a_crowded_field_stays_finite_and_on_the_field() {
    // 6,000 fighters: twelve 50 x 10 blocks stacked on four spots.
    let mut squads = vec![];
    for i in 0..12 { let side = if i % 2 == 0 { Side::Blue } else { Side::Red };
        squads.push(SquadSetup { side, kind: Kind::Spearmen, x: 70.0 + 130.0 * (i % 2) as f32, y: 120.0 + 240.0 * ((i / 2) % 2) as f32, wide: 50, deep: 10 }); }
    let mut b = Battle::new(&Setup { squads, luck: 1, can_run_away: false });
    b.run_to(60);
    assert!(b.fighters().iter().all(|f| f.x.is_finite() && f.y.is_finite() && (0.0..=270.0).contains(&f.x) && (0.0..=480.0).contains(&f.y)));
}
```

- [ ] **Step 2:** They fail (`todo!()`). **Step 3:** Implement. **Step 4:** `cargo test -p bpe-army --test
  behaviour` passes. **Step 5:** Commit: "Army part A: squads walk and bodies push".

### Task 5: Fighting: contact, strikes, the fallen, the outcome

**Files:** Modify `src/think.rs` (contact makes `Fight`; 0.8 s without contact ends it; a fighting squad moves at
0.22 of its speed), `src/act.rs` (foe choice, strikes through `strike_odds`, hits gathered and landed), `src/battle.rs`
(stage h, `count`, `outcome`). Test: `tests/behaviour.rs`.

Decisions: the sketch's `act` and `strike` exactly: nearest enemy within 20 (riders 30); within 13 counts as contact
for the squad; a strike needs the foe within `reach + foe body`; the wait between strikes is
`0.5 + luck(StrikeWait) * 0.5` s; a fighter that strikes stands still that step. A fighter at 0 health or less
falls: `alive = false` and a `Fallen` with the step. The living count a squad thinks with is stage b's.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn squads_that_meet_fight_and_fighters_fall() {
    let mut b = Battle::new(&setups::get("spears_spears"));
    b.run_to(15 * 60);
    assert!(b.squads().iter().all(|q| q.state == SquadState::Fight), "they have met by 15 s");
    b.run_to(25 * 60);
    assert!(!b.fallen().is_empty() && b.fallen().windows(2).all(|w| w[0].step <= w[1].step));
    assert_eq!(b.count(Side::Blue) + b.count(Side::Red) + b.fallen().len() as u32, 60);
}
#[test]
fn the_front_is_the_side_a_fighter_faces() {        // in src/act.rs, beside `from_the_front`
    let foe = |facing| (100.0, 100.0, facing);       // a fighter at (100, 100)
    let front = |(x, y, facing): (f32, f32, f32), sx: f32, sy: f32| from_the_front(x, y, facing, sx, sy);
    assert!(front(foe(UP), 100.0, 90.0), "straight ahead of a fighter facing up");
    assert!(front(foe(UP), 93.0, 93.0), "ahead and to one side");
    assert!(!front(foe(UP), 100.0, 110.0), "behind");
    assert!(!front(foe(UP), 110.0, 100.0), "level with it, at its side");
    assert!(front(foe(DOWN), 100.0, 110.0) && !front(foe(DOWN), 100.0, 90.0));
}
#[test]
fn the_battle_is_over_when_one_side_is_gone() {
    let mut b = Battle::new(&setups::get("lone_rider"));
    while b.outcome().is_none() && b.step_no() < 9_000 { b.step(); }
    let o = b.outcome().expect("it ends");
    b.run_to(b.step_no() + 300);
    assert_eq!(b.outcome(), Some(o), "the outcome never changes");
    assert!(b.squads().iter().filter(|q| q.alive > 0).all(|q| q.state == SquadState::Hold));
}
#[test]
fn nothing_to_fight_means_no_winner() {
    for squads in [vec![], vec![SquadSetup { side: Side::Red, kind: Kind::Riders, x: 100.0, y: 100.0, wide: 3, deep: 3 }]] {
        for luck in [0, u32::MAX] {
            let mut b = Battle::new(&Setup { squads: squads.clone(), luck, can_run_away: true });
            let before = b.fighters().to_vec();
            b.run_to(120);
            assert!(b.outcome().is_none());
            assert!(b.squads().iter().all(|q| q.state == SquadState::Hold));
            assert!(b.fighters().iter().zip(&before).all(|(a, z)| (a.x - z.x).abs() < 0.5 && (a.y - z.y).abs() < 0.5));
        }
    }
}
```

`from_the_front(foe_x, foe_y, foe_facing, striker_x, striker_y) -> bool` is `pub(crate)` in `src/act.rs`: the
sketch's `cos(facing) * (sx - x) + sin(facing) * (sy - y) > 1`. With `strike_odds` (task 3) it is the whole of "a hit
from the side or behind hurts twice as much"; no battle-level test of it is asked for, because in the sketch the
difference between two whole battles is mostly luck (checked: 8 Lucks, no steady margin).

- [ ] **Steps 2 to 5:** fail, implement, pass, commit: "Army part A: fighting and the outcome".

### Task 6: Archers and arrows

**Files:** Modify `src/think.rs` (archers: Advance, Shoot, KeepAway, cornered), `src/act.rs` (`shoot`); create
`src/arrows.rs`.

Decisions, the sketch's: Shoot when the nearest enemy squad's middle is within 135 of the archers' middle; the
threat is the nearest enemy squad that isn't archers, measured from the archers' anchor; KeepAway starts within 50
and lasts until 78; `backAway` moves the anchor at the kind's speed, clamped to `8..=262`, `8..=472`; moving less
than 0.35 of the wanted distance for 0.5 s makes the squad cornered, and cornered ends when the threat is beyond 95.
A shooter waits `1.5 + luck(ShotWait) * 1.1` s, picks the living fighter number `floor(luck(ShotAt) * living)` of
its squad's target, skips a target further than 160, and aims `(luck(ShotAimX) - 0.5) * 9`, `(luck(ShotAimY) - 0.5)
* 9` off it. An arrow hits when `luck(ArrowLands) < 0.3` on spearmen, `< 0.55` on anyone else, and takes 1. Arrows
never hit their own side.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn archers_stop_in_range_and_shoot() {
    let mut b = Battle::new(&setups::get("archers_archers"));
    let mut shot_at_step = None;
    while b.step_no() < 30 * 60 && shot_at_step.is_none() { b.step(); if !b.arrows().is_empty() { shot_at_step = Some(b.step_no()); } }
    assert!(shot_at_step.is_some());
    let (a, z) = (b.squads()[0].middle, b.squads()[1].middle);
    assert!(((a.0 - z.0).powi(2) + (a.1 - z.1).powi(2)).sqrt() <= 136.0, "they stopped once in range");
    assert!(b.squads().iter().all(|q| q.state == SquadState::Shoot));
    assert!(b.arrows().iter().all(|w| w.lands_at > w.shot_at));
}
#[test]
fn archers_keep_away_then_stand_when_cornered() {
    let mut b = Battle::new(&setups::get("spears_archers"));
    let (mut shot, mut kept_away, mut fought) = (false, false, false);
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        match b.squads()[1].state { SquadState::Shoot => shot = true, SquadState::KeepAway => kept_away = true, SquadState::Fight => fought = true, _ => {} }
    }
    assert!(shot && kept_away && fought, "shoot {shot}, keep away {kept_away}, fight {fought}");
}
#[test]
fn arrows_never_hit_their_own_side() {
    // Blue archers shoot over Blue spearmen at Red spearmen. Until the two spear squads meet, Blue loses nobody.
    let s = |side, kind, y, wide, deep| SquadSetup { side, kind, x: 135.0, y, wide, deep };
    let mut b = Battle::new(&Setup { squads: vec![s(Side::Blue, Kind::Archers, 300.0, 12, 2), s(Side::Blue, Kind::Spearmen, 270.0, 10, 2), s(Side::Red, Kind::Spearmen, 190.0, 10, 3)], luck: 1, can_run_away: false });
    while b.squads()[1].state != SquadState::Fight && b.step_no() < 600 { b.step(); assert_eq!(b.count(Side::Blue), 44); }
}
```

- [ ] **Steps 2 to 5:** fail, implement, pass, commit: "Army part A: archers and arrows".

### Task 7: Riders, and running away

**Files:** Modify `src/think.rs` (riders: target score, Wait, Charge, GoRound; Run), `src/act.rs` (the first strike of
a charge, `charged` reset when the squad stops fighting; running fighters).

Decisions, the sketch's: the score is the distance between middles, less 120 for archers, less 70 for a squad in
`Fight`, plus 160 for spearmen not in `Fight`; lowest wins, ties to the earlier squad. Against spearmen not in
`Fight`: `Wait`, and within 55 (and not cornered) back away at half speed. Archers: `Charge`. Anyone else: when the
riders are more than 8 in front of the target and more than 26 away, `GoRound` to the point 62 to that side and 14
behind (clamped `12..=258`, `10..=470`), and `Charge` once within 16 of it; otherwise `Charge`. A charge on a target
is kept until the target changes. Running (only when `can_run_away`): a squad that started with more than one and
has fewer than `started * 0.34` living runs along the line away from its nearest enemy's middle at 1.2 times its
speed, for good.

- [ ] **Step 1: Write the failing tests:**

```rust
#[test]
fn riders_never_charge_ready_spearmen() {
    let mut b = Battle::new(&setups::get("spears_riders"));
    let mut waited = false;
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        let (spears, riders) = (&b.squads()[0], &b.squads()[1]);
        waited |= riders.state == SquadState::Wait;
        assert!(!(riders.state == SquadState::Charge && spears.state != SquadState::Fight), "step {}", b.step_no());
    }
    assert!(waited && b.outcome().is_some());
}
#[test]
fn riders_ride_down_archers() {
    let mut b = Battle::new(&setups::get("riders_archers"));
    b.run_to(30); assert_eq!(b.squads()[0].state, SquadState::Charge);
    let mut met = false;
    while b.step_no() < 20 * 60 && !met { b.step(); met = b.squads()[0].state == SquadState::Fight; }
    assert!(met, "they reach the archers within 20 s");
}
#[test]
fn riders_wait_then_go_round_a_squad_that_is_busy() {
    // Blue riders stand behind Blue spearmen, straight in front of Red spearmen. While Red is ready they wait.
    // Once the spearmen are fighting they go round Red's side, and then they are in the fight.
    let s = |side, kind, y, wide| SquadSetup { side, kind, x: 135.0, y, wide, deep: 3 };
    let mut b = Battle::new(&Setup { squads: vec![s(Side::Blue, Kind::Spearmen, 300.0, 10), s(Side::Red, Kind::Spearmen, 200.0, 10), s(Side::Blue, Kind::Riders, 360.0, 3)], luck: 1, can_run_away: false });
    let (mut seen, mut red_before) = (vec![], SquadState::Ready);
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        let (red, riders) = (&b.squads()[1], &b.squads()[2]);
        if seen.last() != Some(&riders.state) { seen.push(riders.state); }
        // Squads think with what the others were doing at the end of the last step, so allow that one step.
        if matches!(riders.state, SquadState::GoRound | SquadState::Charge) {
            assert!(red.state == SquadState::Fight || red_before == SquadState::Fight, "step {}", b.step_no());
        }
        red_before = red.state;
    }
    let at = |want| seen.iter().position(|s| *s == want);
    let (wait, round, fight) = (at(SquadState::Wait), at(SquadState::GoRound), at(SquadState::Fight));
    assert!(wait.is_some() && round.is_some() && fight.is_some() && wait < round && round < fight, "{seen:?}");
}
#[test]
fn nobody_runs_unless_the_switch_is_on() {
    for (name, mut setup) in setups::all() {
        for on in [false, true] {
            setup.can_run_away = on;
            let mut b = Battle::new(&setup);
            let mut ran = false;
            while b.outcome().is_none() && b.step_no() < 9_000 { b.step(); ran |= b.squads().iter().any(|q| q.state == SquadState::Run); }
            if !on { assert!(!ran, "{name}: a squad ran with the switch off"); }
            if on && name == "spears_spears" { assert!(ran, "the losing block runs at a third"); }
            if name == "lone_rider" { assert_ne!(b.squads()[0].state, SquadState::Run, "a squad of one never runs"); }
        }
    }
}
```

- [ ] **Steps 2 to 5:** fail, implement, pass, commit: "Army part A: riders, and running away".

### Task 8: Every battle ends, replays the same, and is pinned

**Files:** `src/battle.rs` (`hash`, `run_to` backwards); create `tests/ends.rs`, `tests/golden.rs`,
`tests/golden-army.txt`.

Decisions: `hash` folds, with `bpe_core::dice::splitmix64`, the step number, then for every fighter `x.to_bits()`,
`y.to_bits()`, `facing.to_bits()`, `health`, `alive`, then the number of arrows and of fallen. `run_to(step)` with
`step < step_no()` rebuilds from the kept setup and steps forward. The golden: for `example`, `spears_riders` and
`archers_archers`, Lucks 1 and 2, one line per second from 1 to 40: `name\tluck\tsecond\tblue\tred\thash` (hash as
`{:016x}`), first line `# setup\tluck\tsecond\tblue\tred\thash`. One file for debug and release. Bless with
`BLESS_GOLDEN=1`, the same way `crates/bpe-kit/tests/golden.rs` does (LF kept, CRLF mended on read).

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/ends.rs
#[test]
fn every_setup_ends_and_stays_sane() {
    for (name, mut setup) in setups::all() { for on in [false, true] { for luck in 1..=4 {
        setup.can_run_away = on; setup.luck = luck;
        let mut b = Battle::new(&setup);
        while b.outcome().is_none() && b.step_no() < 150 * 60 {
            b.step();
            for (i, f) in b.fighters().iter().enumerate() {
                assert!(f.x.is_finite() && f.y.is_finite() && f.facing.is_finite(), "{name} luck {luck}: fighter {i} at step {}", b.step_no());
                if f.alive && b.squads()[f.squad as usize].state != SquadState::Run { assert!((0.0..=270.0).contains(&f.x) && (0.0..=480.0).contains(&f.y)); }
            }
        }
        assert!(b.outcome().is_some(), "{name}, run away {on}, luck {luck}: still going after 150 s");
    } } }
}
#[test]
fn a_battle_replays_the_same_and_luck_changes_it() {
    let s = setups::get("example");
    let (mut a, mut z) = (Battle::new(&s), Battle::new(&s));
    a.run_to(1_200); for t in [300, 900, 40, 1_200] { z.run_to(t); }      // z goes back in time twice
    assert_eq!(a.hash(), z.hash()); assert_eq!(a.fighters(), z.fighters());
    let mut other = Battle::new(&Setup { luck: 2, ..s }); other.run_to(1_200);
    assert_ne!(a.hash(), other.hash());
}
// tests/golden.rs
#[test]
fn the_pinned_battles_keep_their_hashes() { /* as described above */ }
```

- [ ] **Step 2:** They fail. **Step 3:** Implement `hash` and backwards `run_to`; write the golden test.
- [ ] **Step 4:** `BLESS_GOLDEN=1 cargo test -p bpe-army --test golden`, then run it again **without** the variable
  in debug and with `--release`. Both must pass against the one file. If release differs from debug, find the cause
  (a platform maths call, a `mul_add`, an uninitialised order) and fix it; only if the cause is the compiler itself,
  add `golden-army-debug.txt` and say why in "As built". `cargo test -p bpe-army --test ends` passes.
- [ ] **Step 5:** Commit: "Army part A: battles end, replay the same, and are pinned".

### Task 9: Speed, and the checks know the crate

**Files:** Create `crates/bpe-army/tests/speed.rs`. Modify `.github/scripts/affected.py`,
`.github/workflows/ci.yml`, `docs/notes/checks.md`.

- `tests/speed.rs`, `#[ignore]`: for 600, 1,200, 2,400 and 4,800 fighters (two facing blocks of spearmen, each
  `wide = 60`, as deep as needed, Blue at y 330 and Red at y 150 so they meet quickly), run 20 s of battle and print
  `army speed: {fighters} fighters, {ms:.2} ms a step, {x:.1}x real time`. It asserts only that the 600 case is
  faster than real time.
- `affected.py`: add output `goldens_army` = `code and "bpe-army" in packages`, and name it in the docstring.
- `ci.yml`: add `goldens_army` to the `changes` outputs; the `release-goldens` job's `if` gains
  `|| needs.changes.outputs.goldens_army == 'true'`; add a step there, after "Physics goldens":
  `- name: Army golden` / `if: needs.changes.outputs.goldens_army == 'true' && !cancelled()` /
  `run: flock "${BUILD_LOCK:-/tmp/bpe-build.lock}" cargo test --release -p bpe-army --test golden`.
  In the card job, after "Timings on the card", add a step "Army speed on the owner's PC" with the same `if` on
  `goldens_army`, `continue-on-error: true`, that runs
  `cargo test --release -p bpe-army --test speed -- --ignored --nocapture` through `cmd /c ... 2>&1` and adds the
  lines matching `army speed:` to the step summary, the way the step above it does.
- `docs/notes/checks.md`: one paragraph on the Army golden and the speed lines.

- [ ] **Step 1:** Write `speed.rs`; run `cargo test --release -p bpe-army --test speed -- --ignored --nocapture` in
  the container and keep the four lines for "As built" (marked "in the container").
- [ ] **Step 2:** Edit `affected.py`; check `printf 'crates/bpe-army/src/lib.rs\n' | python3
  .github/scripts/affected.py` prints `goldens_army=true` and `printf 'docs/notes/army.md\n' | python3 ...` prints
  `goldens_army=false`.
- [ ] **Step 3:** Edit `ci.yml` and `checks.md`. **Step 4:** Commit: "Army part A: speed test and CI".
- **If 4,800 fighters run slower than real time in the container:** profile before changing anything. The likely
  costs are the grid's allocation each step (keep and reuse the cell lists) and per-step `Vec`s (reuse them). Don't
  add threads. The number that counts is the one from Aedan's PC in the pull request's summary.

### Task 10: Notes, the checks, the review, the merge

**Files:** Create `docs/notes/army.md`. Modify `CLAUDE.md`, this plan ("As built").

- [ ] **Step 1:** `docs/notes/army.md`: "Part A: the battle engine (as built)": the interface, the stage order, the
  differences from the sketch, the golden, the speed lines, what part B picks up.
- [ ] **Step 2:** `CLAUDE.md`: one Area index line ("Army mode (a scene of squads that fight on their own; the
  `bpe-army` engine) | `army.md` | `specs/2026-12-01-army-first-build-design.md`, `plans/army-mode/`") and one Crate
  map line for `bpe-army` after `bpe-water`. Nothing else.
- [ ] **Step 3:** Add "As built" to this plan: any number that moved, the speed lines, anything left for part B.
- [ ] **Step 4:** `cargo fmt --all`, `cargo clippy -p bpe-army --all-targets -- -D warnings`, `cargo test -p
  bpe-army`, `cargo test --release -p bpe-army --test golden`. All clean.
- [ ] **Step 5:** Push once, open the pull request as a draft, and let CI run everything. Read the Army speed lines
  from the card job's summary and put them in the notes and the pull request.
- [ ] **Step 6:** One review of the whole branch (the project's one review per part). Give the reviewer the diff,
  the design and this plan's "Review Focus" and "How the engine differs from the sketch"; ask it to look hardest at
  whether any stage reads something another fighter wrote in the same stage. Fix what it finds.
- [ ] **Step 7:** When every check is green, mark ready and merge. Write the hand-over for part B to
  `/mnt/project-files/ballphysics/army-mode/part-a-handover.md` (the interface as built, the speed measured on the
  PC, anything that differs from this plan) and tell the part B thread it is merged.

## Things not to do

- Don't add kinds, settings, minds, ground, sight, sound, drawing, serde or a scene kind. That is part B or later.
- Don't make the engine order-dependent to save a copy: the gather-then-write stages are the design.
- Don't port the sketch's 150 s draw, its `'won'` word, its example button or its shared random stream.
- Don't change `bpe_core::dice` or `bpe_core::maths`.
- Don't bless a golden to hide a difference between debug and release.
- Don't tell Aedan a habit "wins". Say what squads do.

## As built

Built 2026-12-01 as planned, in ten commits on one branch. The notes are `docs/notes/army.md`, "Part A: the battle
engine (as built)".

- **No number moved.** Every kind value, odds, distance and wait is the sketch's; no test needed tuning.
- **The census** (stage b) runs at the end of `Battle::new` and of every step rather than at the start of the next
  step: the same numbers (nothing moves between steps), and `squads()` and `count()` are then current.
- **Grids**: one per side, so an enemy search scans only the other side's fighters; a query scans exactly the cells
  its radius touches. Ties in "nearest" go to the lower fighter number. Arrows due in a step use grids rebuilt after
  the push.
- **A rider's charge flag** (`charged`) was built with the strike in task 5, not in task 7.
- **Task 2's test**: the `example` setup has 85 Blue and 98 Red (the table and the sketch), not 190 and 99.
- **Task 8's replay test** also checks the battle straight after going back (step 40) against a fresh run: as first
  written its end state matched even with no going back at all.
- **From the review** (one Opus review of the whole branch): (1) a winning squad could run away after the battle
  was won, when arrows still in flight brought it below a third (switch on; 18 of 320 battles): a squad now runs only
  while an enemy is on the field (`think.rs`), test `winners_never_run_after_the_battle_is_won`. (2) Fighters piled
  on one spot were flung 25 to 60 units in one step (every pair's push added up): a fighter's whole push in a step is
  now at most its body's radius (`push.rs`), test `no_fighter_jumps_in_one_step`. This is a change to "the push is
  the sketch's `separate`"; in ordinary fighting no push comes near the cap and the golden didn't move.
- **Debug and release** give the one golden file (`golden-army.txt`); no `-debug` variant.
- **Speed, in the container** (release, two blocks of spearmen 60 across, 20 s, after the review's fixes): 600
  fighters 0.11 ms a step (147.9x real time), 1,200 0.26 ms (64.2x), 2,400 0.50 ms (33.1x), 4,800 1.01 ms (16.6x). The owner's PC's lines are
  in the pull request (the card job's summary). No speed work was needed.
- **Left for part B**: everything in the program (scene kind, things and cards, drawing, stage, worker thread);
  whether to cap Wide per kind (a block wider than the field can't be "moved in so that it fits"); counting squads,
  not only fighters, for the slower-than-real-time warning (thinking costs squads times squads).
