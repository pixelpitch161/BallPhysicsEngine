# Army part C: fighters on their own (plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task by task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** every fighter acts on its own under its squad's intent (its own pace, reaction time, legs, eyes, choice of
enemy and a strike you can see), squads turn the way people do, ranks close up, and every squad gets a **Keeps
ranks** dial (Spearmen 90 %, Archers 45 %, Riders 60 % to start).

**Architecture:** the sketch's `actOwn` and its helpers are ported into `bpe-army` inside the engine's
gather-then-write stages: a fighter's deed carries its whole new self plus what it does to others (a strike with its
knock and stagger, an arrow, a spark); hits, knocks and staggers land summed in fighter order in the hits stage,
where ranks are then dressed squad by squad. The squad keeps every habit; three things change in how its plate of
places moves (turning, about turns, waiting for its fighters). The kit gains the dial and draws lunges, flashes,
sparks, drawn bows and sway; the editor gains one Kind rule.

**Tech Stack:** Rust, `bpe-army` (CPU, `bpe_core::maths` only), `bpe-kit` sprites, egui editor.

**Spec:** `docs/superpowers/specs/2026-12-02-army-own-fighters-design.md` (approved by Aedan 2026-12-02 05:41Z).
Behaviour reference: `docs/superpowers/plans/army-mode/own-fighters-sketch-sim.js` (`actOwn`, `pick`, `land`,
`aimAndLoose`, `dress`, `aboutTurn`, `census`, `think`'s `q.o !== null` branch). The sketch's drawing (`markTop`,
the sparks in `drawBattle`) is in `/mnt/project-files/ballphysics/new-modes/army-own-fighters.html`. Map of the code
as it was: `docs/notes/army.md` (parts A and B, and the zoom thread's section).

## Global Constraints

- Physics code never calls platform maths (`sin`, `atan2`, `exp`, `powf`, `mul_add`): `bpe_core::maths::Maths`
  only (`det_sin_cos`, `det_atan2`, `det_sin`, `det_cos`); `bpe-army/clippy.toml` refuses the others. The knock's
  fade is the constant `0.8607` (exp(-9/60)), never an `exp`.
- Every stage reads the battle as the stage before left it and gathers its writes; writes land after the stage, in
  fighter order. No result may depend on the order fighters or squads are visited in.
- All chance is `luck::luck(Luck, step, fighter, For::…)`. No shared stream.
- One golden file for debug and release (`crates/bpe-army/tests/golden-army.txt`), re-blessed once in each.
- Don't change who attacks whom, any kind's numbers (`Kind::values` body, spacing, speed, health, reach, hit, turn,
  range), the strike odds (`strikes::strike_odds`) or the arrow odds.
- Don't tune anything to change who wins. Don't keep the first build's fighter. No scripted moves, no keyframes on
  squads, no example Army scenes. None of the ideas under the spec's "Not in this build".
- Clippy with warnings as errors, `cargo fmt` (width 120). Plain words in every message the editor shows.
- Don't build or install the exe.

## Review Focus

1. **A squad that loses many fighters at once** (a charge into its rear, a volley): dressing runs once per squad
   per stage after all its falls; the block must never put two living fighters in one place or leave a file
   empty. Pinned by `dressing_closes_gaps_balances_files_and_keeps_the_front` (several falls at once, a whole file
   gone).
2. **A fighter whose enemy falls in the middle of its lunge**: the strike is not settled, and it is not stuck
   facing nobody. Pinned by `a_lunge_at_an_enemy_that_fell_is_not_settled`.
3. **Several strikes landing on one fighter in one step** (riders' first strikes): knocks are summed, then held to
   at most 40 units a second, so nobody is flung. Pinned by `no_fighter_jumps_in_one_step` (new bound) and
   `knocks_on_one_fighter_add_up_and_are_held`.
4. **Archers whose squad stops shooting mid-draw** (keep away, a target that falls): the draw is let go, the bow is
   not drawn forever. Pinned by `a_draw_is_let_go_when_the_squad_stops_shooting`.
5. **Old scenes and the dial**: a squad saved by part B opens at the card's default (90 %), the slider shows the
   value the battle uses, and changing Kind on it moves the dial only when it stands at the old kind's start.
   Pinned by the kit's `the_dial_follows_kind_only_when_untouched` and the editor's
   `changing_kind_moves_an_untouched_dial`.

---

## Decisions

1. **Built on the zoom thread's branch.** PR #268 ("Army: bigger field, zoom and pan, white ground") changes
   `bpe-army` (the setup's `field`, grids sized from it, `walk`/`back_away` take the field) and rewrites
   `things/army/draw.rs`. This branch merges its head (`f22619c`) first, so this build uses `b.setup().field`
   everywhere the old code used `FIELD`. The pull request opens only after #268 is on main; then main is merged in.
2. **The dial in the engine** is `SquadSetup.order: f32`, 0.0 to 1.0. `KindValues` gains `order` (the kind's
   starting value: Spearmen 0.9, Archers 0.45, Riders 0.6), the only place those numbers live. `SquadSetup::new(side,
   kind, x, y, wide, deep)` gives a squad at its kind's starting order (every test and the setups use it).
   `Setup::mended` clamps `order` to `0..=1` and turns one that isn't a number into the kind's starting value.
   `Squad` gains `pub order: f32`.
3. **The dial on the card** is `SquadCard.keeps_ranks: f32`, "Keeps ranks", `range(0, 100)`, `unit = "%"`,
   `simple`, group Squad, default **90.0** (the default card is a Spearmen squad, so a default card is a default
   spearmen squad and stays empty when saved). `add_squad` writes the kind's start (stored only when not 90).
   `setup_of` passes `keeps_ranks / 100`. The settings system stores values sparsely (`Scene::set_at` drops a value
   equal to the default), so it can't tell a missing value from a 90 set by hand: a squad saved by part B opens at
   90 % whatever its kind (the spec allows one card default; noted in `docs/notes/army.md`).
4. **The Kind rule** (spec section 1): `bpe_kit::things::army::follow_kinds(scene: &mut Scene, before: &Scene) ->
   bool` sets, for every squad whose Kind differs from its Kind in `before`, `keeps_ranks` to the new kind's start
   when it stands (within 1e-3) at the old kind's start. The editor calls it in `Studio::record_frame` beside
   `fit_squads` (same frame, so one undo step with the Kind change).
5. **Time.** A battle's clock is its step number `n`. Things scheduled for later are step numbers: `pick_at`,
   `see_at`, `wander_at: u32`, `start_at: Option<u32>`; `later(n, secs) = n + ceil(secs * 60)` (the sketch's
   `sim.t >= t0 + secs` with `t = n / 60`). Things that run down are seconds: `cool`, `stun`, `lunge_left`,
   `aim_left: f32`, lowered by `DT` as the sketch does.
6. **A deed is the fighter's whole new self** (`Deed { me: Fighter, contact, hit, backfired, arrow, strike }`):
   `act` copies the fighter, changes the copy, and the write-back stage stores it (health and alive are never
   changed by `act`). What it does to others is the `hit`; what the hits stage must also do to itself is
   `backfired` (2 health); the striker's own knock, stagger and stopped horse go straight into `me` (the sketch
   applies them before the striker moves, and so does the port).
7. **The hits stage** (stage e): for each hit in fighter order, health falls by its total, its knocks are added to
   the struck fighter's knock velocity, its stagger becomes `max(stun, 0.25)`, and `struck_at = Some(n)`; then the
   knock velocity is held to at most `KNOCK_MOST = 40.0` units a second (a guard the sketch lacks: several first
   strikes of a charge on one fighter would otherwise fling it; one knock is at most 30). Then fighters at 0 health
   fall (in fighter order), and every squad that lost a fighter in the stage, isn't running and has `order > 0.35`
   is dressed (squad order). The arrows stage (g) does the same through the same function.
8. **Ranks** live on the fighter: `rank`, `file: u32`, with `ox`, `oy` as today. The squad keeps `deep: u32` (the
   sketch's `rows0`, the depth its front rank is measured from: the setup's Deep, or the depth at its last about
   turn) and `files: u32` (`cols0`). Dressing is `dress::dress(fighters, squad)` (spec "Ranks close up"; sketch
   `dress`): living fighters by file then rank (then fighter number), the deepest file's last moved to the
   shallowest while they differ by two or more (ties: the first such file), files renumbered from 0, `ox = (file -
   (files - 1) / 2) * spacing`, `oy = -(deep - 1) / 2 * spacing + rank * spacing`.
9. **About turn** is decided in `think` (it needs only the squad and its fighters' ranks, read-only): the `Thought`
   carries `about: Option<About { deep, files }>` and the squad already turned (anchor moved forward by `(deep_before
   - deep_now) / 2 * spacing`, `deep` = the deepest living file, facing `+ PI`). Writing the thought mirrors the
   squad's fighters (`rank = deep - 1 - rank`, `file = files - 1 - file`) and dresses it.
10. **The census** (stage b/h) also works out each squad's `half_width` (the widest living `|ox|`), `lag` (from the
    middle of its living fighters' places to their middle) and `held` (how far, on average, the fighters that have
    an enemy stand behind their places, along the squad's facing; 0 when none has).
11. **"How many friends are on that enemy"** is `on: Vec<u16>`, counted at the start of each step (after the grids)
    from the fighters' enemies as the last step left them (living fighters whose enemy is alive).
12. **The lunge's target and the archer's mark are two fields** (`lunge_at`, `mark: Option<u32>`), where the sketch
    shares one (`f.tg`); the sketch never uses both at once.
13. **A draw is let go when the squad stops shooting** (a fix to the sketch, where `aim` froze above 0 and the
    archer faced its old mark with a drawn bow forever): an archer not in a shooting squad, or with an enemy of its
    own, or crowded, has `aim_left = 0` and `mark = None`.
14. **Fighters start inside the field**: `Battle::new` places each at its place plus its first wander, then keeps it
    `body..=field - body` (a loose squad at the edge would otherwise start a little off it).
15. **Strikes for drawing**: `Battle::strikes() -> &[Strike]`, `Strike { x, y, step, landed }`, every strike settled
    in the last quarter second (`STRIKE_SHOWN = 15` steps), oldest first. Not in `hash()`.
16. **Drawing reads** `Fighter::lunge() -> f32` (how far through its lunge, 0 to 1; 0 when not lunging),
    `Fighter::drawing_bow() -> bool`, and the public fields `struck_at: Option<u32>`, `at_rest: bool`, `pace: f32`,
    `phase: f32`; `Squad::order`; `Battle::strikes()`; the public constant `LUNGE = 0.26`.
17. **Luck** gets explicit numbers so a variant added later never shifts another: StartWait 1, StrikeWait 2,
    StrikeLands 3, ChargeBackfires 4, ShotWait 5, ShotAimX 7, ShotAimY 8, ArrowLands 9 (unchanged), ShotAt (6) is
    gone, new: Pace 10, Wit 11, Phase 12, FirstPick 13, FirstWanderAt 14, WanderX 15, WanderY 16, WanderWait 17,
    Glance1 18, Glance2 19, Glance3 20. Draws at step 0: Pace, Wit, Phase, StartWait, FirstPick, FirstWanderAt and
    the first WanderX/Y. Each later wander: WanderWait, WanderX, WanderY at its step.
18. **Ties go to the lower fighter number** in the pick (score), the look (distance), and the nearest of three
    glances goes to the first glance.
19. **The friend in the way** is looked for in the fighter's own side's grid within 7.5 (the spec's "within 7 ahead
    and 2.6 to the side": the sketch searched the cells round 6 and tested only ahead/aside).
20. **Runners** (Squads can run away on) run exactly as today; their fighters' lunge, draw, enemy and mark are
    cleared so nothing is drawn mid-strike.
21. **No dressing and no about turn at `order <= 0.35`**; a squad of one dresses trivially.
22. **Facing at rest** for `order >= 0.7` is `known_facing` (learnt every `0.15 + wit` s), so a drilled squad's
    fighters come round one by one after it turns.

## What changes where

| File | Change |
| --- | --- |
| `crates/bpe-army/src/kinds.rs` | `KindValues.order` |
| `crates/bpe-army/src/setup.rs` | `SquadSetup.order`, `SquadSetup::new`, mending |
| `crates/bpe-army/src/luck.rs` | `For` numbers and new draws |
| `crates/bpe-army/src/battle.rs` | fighter and squad state, `Strike`, the step's stages, census, hits stage |
| `crates/bpe-army/src/dress.rs` (new) | `dress`, `deepest_file` |
| `crates/bpe-army/src/think.rs` | the plate's turning, about turn, waiting, holding in a fight, backing away facing |
| `crates/bpe-army/src/act.rs` | the new fighter (eyes, own enemy, lunge, legs, archers' draw); the old one removed |
| `crates/bpe-army/src/pick.rs` (new) | `pick` (the wide look) |
| `crates/bpe-army/src/own_tests.rs` (new, `cfg(test)`) | the spec's checks that need the battle's insides |
| `crates/bpe-army/src/lib.rs` | modules, re-exports (`Strike`, `LUNGE`) |
| `crates/bpe-army/tests/behaviour.rs` | updated rule tests, new public checks |
| `crates/bpe-army/tests/golden-army.txt` | re-blessed |
| `crates/bpe-kit/src/modules/army/mod.rs` | `keeps_ranks` |
| `crates/bpe-kit/src/things/army/{mod.rs,setup.rs}` | `add_squad` writes it, `setup_of` passes it, `follow_kinds` |
| `crates/bpe-kit/src/things/army/{draw.rs,look.rs}` | lunges, flash, sparks, drawn bow, sway |
| `crates/bpe-kit/tests/full_size_look.rs` | an Army picture at a moment with lunges, a drawn bow and a spark |
| `crates/bpe-studio/src/app/runs.rs` | `follow_kinds` in `record_frame` |
| `crates/bpe-studio/src/army_mode/tests.rs` | the slider and the Kind rule |
| `docs/notes/army.md` | "Part C: fighters on their own (as built)" |

---

### Task 1: Docs in the repository

**Files:** Create `docs/superpowers/specs/2026-12-02-army-own-fighters-design.md` (the approved design, unchanged),
`docs/superpowers/plans/army-mode/own-fighters-sketch-sim.js` (the sketch's rules, unchanged), this plan.

- [x] **Step 1:** copy both from `/mnt/project-files/ballphysics/army-mode/`, add this plan, commit
  ("Army part C: design, sketch rules and plan").

### Task 2: The dial and the fighter's new state (no behaviour change yet)

**Files:** `kinds.rs`, `setup.rs`, `luck.rs`, `battle.rs`, `lib.rs`; every `SquadSetup { .. }` literal in
`bpe-army`, `bpe-kit`, `bpe-studio` becomes `SquadSetup::new(..)` (or sets `order`).

**Interfaces (Produces):**
- `KindValues { .., order: f32 }`; `SquadSetup { side, kind, x, y, wide, deep, order }`,
  `SquadSetup::new(side, kind, x, y, wide, deep) -> SquadSetup`.
- `Fighter` gains `pub struck_at: Option<u32>`, `pub at_rest: bool`, `pub pace: f32`, `pub phase: f32`, and
  `pub(crate)`: `rank, file: u32`, `vx, vy, kvx, kvy, ride: f32` (a rider's speed along its heading), `wit: f32`,
  `stun: f32`, `lunge_left: f32`, `struck: bool`, `lunge_at: Option<u32>`, `aim_left: f32`, `mark: Option<u32>`,
  `foe: Option<u32>`, `look: Option<u32>`, `pick_at: u32`, `see_at: u32`, `known_facing: f32`, `idle: f32`,
  `start_at: Option<u32>`, `wander: (f32, f32)`, `wander_at: u32`. Methods `lunge() -> f32`, `drawing_bow() -> bool`.
- `Squad` gains `pub order: f32`, `pub(crate)`: `deep, files: u32`, `half_width, lag, held: f32`, `moving: bool`,
  `velocity: (f32, f32)`.
- `Strike { pub x, pub y: f32, pub step: u32, pub landed: bool }`, `Battle::strikes()`.
- `pub const LUNGE: f32 = 0.26` (lib.rs), `pub(crate) fn later(n: u32, secs: f32) -> u32`,
  `pub(crate) fn ang_diff(from: f32, to: f32) -> f32` (battle.rs, beside `turn_towards`).

- [x] **Step 1: Write the failing tests** (unit tests in `setup.rs`, `kinds.rs`, `battle.rs`):
  - `the_kinds_have_the_sketchs_numbers` also asserts `order` 0.9 / 0.45 / 0.6.
  - `a_nonsense_setup_is_mended`: `order: f32::NAN` on Riders becomes 0.6; `order: 7.0` becomes 1.0; `-1.0` → 0.0.
  - `each_fighter_gets_its_own_pace_wit_and_waits`: on `spears_spears` Luck 1, every `pace` in `0.88..1.12`, `wit`
    in `0.08..0.48`, `phase` in `0..TAU`, `pick_at <= 30`, `wander_at <= 180`; not all paces equal; Luck 2 differs.
  - `a_loose_squad_starts_staggered_and_a_drilled_one_in_line`: a 10 x 3 Riders squad at order 0 has fighters
    off their places by up to `0.8 * 8.5` each way and not all on them; at order 1 all on their places (1e-4); every
    fighter starts inside the field.
  - `the_census_knows_width_lag_and_held`: at step 0 of a 9 x 3 spearmen squad, `half_width == 4 * 5.2`,
    `held == 0`, `lag < 0.5`.
- [x] **Step 2:** run `cargo test -p bpe-army --lib` and see them fail (missing fields).
- [x] **Step 3:** implement the fields, `SquadSetup::new`, mending, the luck numbers (decision 17), `Battle::new`'s
  first draws (decision 17: `pace = 0.88 + 0.24 u`, `wit = 0.08 + 0.4 u`, `phase = TAU u`, `pick_at = later(0, 0.5
  u)`, `wander_at = later(0, 3 u)`, `wander = ((u - 0.5) * 2 * amp, ..)` with `amp = (1 - order) * spacing * 0.8`,
  `known_facing = facing`, `at_rest = true`, `struck = true`), starting places kept on the field (decision 14), and
  the census additions (decision 10). The step is unchanged so far.
- [x] **Step 4:** `cargo test -p bpe-army` passes except the golden (positions at step 0 moved by the wander) — note
  it and go on; it is re-blessed in Task 6.
- [x] **Step 5:** commit.

### Task 3: Ranks close up, and the about turn's arithmetic

**Files:** Create `crates/bpe-army/src/dress.rs`; `lib.rs` (`mod dress`).

**Interfaces (Produces):** `pub(crate) fn dress(fighters: &mut [Fighter], q: &mut Squad)` (decision 8);
`pub(crate) fn deepest_file(fighters: &[Fighter], q: &Squad) -> u32` (the deepest living file's length, 0 when
none is alive); `pub(crate) fn about_turn(fighters: &mut [Fighter], q: &mut Squad, deep: u32, files: u32)` (mirror,
then dress; the anchor and facing are already turned by `think`).

- [x] **Step 1: tests in `dress.rs`:**
  - `dressing_closes_gaps_balances_files_and_keeps_the_front`: a 6 x 4 spearmen squad; kill fighters (set `alive =
    false`) at (file 2, rank 0), (2, 1), (2, 2), (2, 3) (a whole file) and (4, 0), dress: 5 files remain, numbered
    0..5, no two living share (rank, file), every file's ranks are 0..len, lengths differ by at most 1, the front
    rank's `oy` is `-(4 - 1) / 2 * 5.2`, and `files == 5`.
  - `an_about_turn_moves_no_place_more_than_one_spacing`: a 7 x 5 squad worn by eight deaths spread over ranks
    (dressed after them); record each living fighter's world place (`slot`); apply `think`'s anchor shift and flip
    with `about_turn`; every place moves by at most `spacing + 1e-3`, and those in the deepest files by under 1e-3.
- [x] **Step 2:** run, fail. **Step 3:** implement. **Step 4:** pass. **Step 5:** commit.

### Task 4: The squad's plate (think.rs)

**Files:** `think.rs`, `battle.rs` (writing thoughts with `about`).

**Interfaces:** `Thought { squad, fresh_charges, about: Option<About> }`, `About { deep: u32, files: u32 }`.
`walk(q, goal, speed, field)` and `back_away(q, from, speed, field)` keep the zoom thread's field argument.

The numbers are the spec's section 2, every one:
- At think's start `moving = false`, `velocity = (0, 0)`.
- `walk`: with `d > 1`: `want = atan2`, `base` 1.4 (riders 2.4), `diff = ang_diff(facing, want)`; if `|diff| > 2.2 &&
  order > 0.35`, the about turn (decision 9) and `diff` again; turn rate `mix(base * 1.6, min(base, 2 * speed /
  (half_width + spacing)), order)`; plate speed `speed * 0.92 * mix(1, 0.25 + 0.75 * max(0, cos diff), order) *
  clamp(1 - (lag - 5) / 14, 0.3, 1)`; in Fight `speed * clamp(1 - (held - 1) / 2, 0, 1)` (speed already 0.22 of the
  kind's) and, past `held > 3`, back along the facing by `min(kind speed * 0.5, (held - 3) * 2) * DT`; moves `min(d,
  sp * DT)` towards `want`; `moving` and `velocity` when the move is over 0.02. Then the field clamp.
- `back_away`: as today, but faces the threat (`turn_towards(facing, atan2(from - anchor), 1.2 * DT)`), `moving =
  true`, `velocity = moved / DT`.
- `mix(a, b, t) = a + (b - a) * t`.

- [x] **Step 1: test** in `own_tests.rs`: `a_wide_block_turns_its_places_slower_than_a_narrow_one` (two Blue
  spearmen blocks, 30 x 2 and 4 x 2, order 1, each with a Red enemy placed 90 degrees to its side via
  `Setup`; after 0.5 s the narrow one's facing has come round further) and `the_plate_waits_for_fighters_behind`
  (teleport every fighter of a marching squad 20 units back; the anchor's next-second travel is under half of an
  unhindered one's).
- [x] **Step 2–4:** fail, implement, pass. **Step 5:** commit.

### Task 5: The fighter (act.rs, pick.rs) and the step's stages

**Files:** `act.rs` (rewritten), `pick.rs` (new), `battle.rs` (`step`, `land`, the `on` counts, strikes).

**Interfaces:**
- `pub(crate) fn act(b: &Battle, on: &[u16], i: usize, n: u32) -> Deed`.
- `pub(crate) struct Deed { me: Fighter, contact: bool, hit: Option<Hit>, backfired: bool, arrow: Option<Arrow>,
  strike: Option<Strike> }`, `pub(crate) struct Hit { on: u32, takes: i32, knock: (f32, f32) }`.
- `pub(crate) fn pick(b: &Battle, on: &[u16], i: usize, me: &Fighter, sight: f32) -> (Option<u32>, Option<u32>)`
  (its enemy, the nearest enemy within 60 to look at), scored as the spec's "Its own enemy".
- `Battle::land(&mut self, hits: &[Hit], n)` (decision 7) replaces today's `land`; arrows give `Hit`s with no knock.

The fighter, in this order each step (the sketch's `actOwn`; every number is the spec's section 3):
1. runner → as today (decision 20) and return.
2. `stun -= DT` (not below 0); `see_at` → learn the squad's facing.
3. near look (14, archers 24) → `contact` within 13.
4. `sight` (spec "Eyes"), the enemy dropped when fallen or beyond `1.25 * sight + 4` (pick now), the pick when
   `n >= pick_at` (`pick_at = later(n, 0.35 + 0.8 * wit)`, skipped while lunging).
5. the lunge running down; at its middle, if not settled, settle it against `lunge_at` when alive and within
   `reach + its body + 2`: `strike_odds` (unchanged), `ChargeBackfires`, `StrikeLands`; landed → `Hit` with knock
   `9` (first strike of a charge `30`) times 0.4 on a rider along the blow, and a `Strike` at the struck body's near
   edge; missed → own knock 3 back and a grey `Strike`; backfired → own knock 20 back, `stun = 0.5`, `ride = 0`,
   `backfired`.
6. with an enemy / without one (spec section 3, the sketch's two branches; archers' draw per decision 13).
7. the wander (when `n >= wander_at` and `order < 1`).
8. the legs (foot: velocity change at most `70 * DT`; riders: the spec's "Legs"), facing, then the move by velocity
   plus knock, and the knock times `KNOCK_FADE = 0.8607`.

Stages of `Battle::step`: (a) grids, `on` counts; (c) think, write thoughts (about turns); (d) act, write each
`me`, contact counts, hits (backfires as `Hit { on: self, takes: 2, knock: (0, 0) }`), arrows, strikes; (e) `land`;
(f) grids, pushes, field; (g) arrows → `land`; (h) census, outcome, strikes older than `STRIKE_SHOWN` dropped.

- [x] **Step 1: tests** in `own_tests.rs` (written now, most fail until the fighter exists):
  - `a_lunge_at_an_enemy_that_fell_is_not_settled`: a fighter mid-lunge whose `lunge_at` is set not alive before
    the middle: no hit, no strike, and it picks again (its `foe` is `None` or another) within `0.35 + 0.8 * wit`.
  - `knocks_on_one_fighter_add_up_and_are_held`: three `Hit`s of knock 30 on one fighter in one `land`: its knock
    speed is 40 (1e-3), its health falls by the sum, `struck_at == Some(n)`.
  - `a_draw_is_let_go_when_the_squad_stops_shooting`: an archer with `aim_left > 0` whose squad is set to KeepAway
    has `aim_left == 0` and no mark after one step.
- [x] **Step 2:** implement `pick.rs`, `act.rs`, the stages. **Step 3:** `cargo test -p bpe-army --lib`; the golden
  and some rule tests fail (expected until Task 6). **Step 4:** commit.

### Task 6: The spec's checks, the rule tests, the golden, speed

**Files:** `own_tests.rs`, `tests/behaviour.rs`, `tests/ends.rs` (unchanged unless a setup fails to end — then
debug, never loosen), `tests/golden-army.txt`.

New checks (spec section 7), each a test:
- `own_tests.rs`:
  - `nobody_turns_in_unison`: a 12 x 4 spearmen squad, order 0.9, whose enemy is moved to its side (90 degrees) at
    step 1 by moving the enemy squad's fighters and anchor; at 0.6 s the spread (max - min) of its fighters'
    facings is over 0.3 rad, and the steps on which its fighters left rest are not all one step (at least 4
    different steps).
  - `marching_fighters_keep_their_own_pace`: after 4 s of a march (no contact), the fighters' own speeds
    (`|(vx, vy)|`) are not all within 0.5 of each other.
  - `an_about_turn_on_an_enemy_behind`: whole and worn (8 killed, dressed): an enemy placed straight behind a
    drilled 10 x 4 block; on the step `about` lands no place moves by more than one spacing (1e-3), and within 2 s
    every fighter faces within 0.5 rad of the way to the enemy's middle.
  - `fighters_spread_over_enemies`: a line fight (spearmen 16 x 3 against 16 x 3, order 0.9); from first contact
    for 20 s, no enemy has four or more fighters on it for 60 steps in a row while another living enemy within
    `reach + body` of one of those four has none.
  - `ranks_close_up_after_a_front_rank_fighter_falls`: a lone 8 x 4 block (Hold); set a front-rank fighter's health
    to 0; within 2 s a living fighter stands within `0.5 * spacing` of that place.
  - `nobody_is_crushed_through`: two 12 x 6 drilled blocks fight for 20 s: no two living bodies ever closer than
    `0.45 *` the sum of their bodies after the first second of contact, and each squad's rank-0 fighters are on
    average ahead (along its facing) of its rank-3-and-back fighters.
  - `riders_are_horses`: riders against spearmen and archers for 30 s: a rider's facing never changes by more than
    `3.6 * DT + 1e-4` in a step, and the part of its own velocity across its heading is under 3 + 1e-3.
  - `the_dial_changes_how_far_fighters_stray`: one 10 x 3 archer squad marching at a far enemy with order 0, 0.5,
    1: the mean distance from fighter to place at 6 s strictly grows as the dial falls.
- `tests/behaviour.rs`:
  - `the_longer_line_folds_in` (public): the sketch's "lines" (Blue spearmen 22 x 4 at (135, 350), Red 14 x 6 at
    (135, 130)); 10 s after the first contact, at least 3 Blue fighters from the 4 outer files on either side stand
    past Red's front (y less than Red's living fighters' greatest y) within 9 of a Red fighter.
  - `archers_step_back_alone` (public): a Blue archer line 20 x 1 at (135, 300), a Red spearmen block 10 x 3 at
    (135, 190) (their target), a lone Red spearman at (20, 330); while Blue still shoots, every Blue archer between
    9 and 24 from the lone spearman moves away from it over the next 10 steps at least once, and arrows are loosed
    from the line's far end (x > 170) in that time.
  - Updated: `spearmen_walk_at_the_nearest_enemy` (the gap closes by 30 to 50 in 2 s: 0.92 of the speed less the
    fighters' own starts; nobody drifts sideways: middles within 1.0 of x 135); `nothing_to_fight_means_no_winner`
    (no fighter ends further from its start than `0.8 * (1 - order) * spacing * 1.5 + 1.2 + 1.1 * (1 - order) *
    spacing + 0.5`); `no_fighter_jumps_in_one_step` (bound `(speed * 1.12 * 1.25 + 3 + KNOCK_MOST) / 60 + body`).
    Every other test stays as it is (the rules are unchanged).
- [x] **Step 1:** write them; **Step 2:** run `cargo test -p bpe-army` and debug failures systematically
  (`superpowers:systematic-debugging`): a failing check is a bug in the port or the test, never a reason to loosen
  the check to match; compare with the sketch run in node (`node -e` on `own-fighters-sketch-sim.js`).
- [x] **Step 3:** `BLESS_GOLDEN=1 cargo test -p bpe-army --test golden`, then `cargo test -p bpe-army --test golden`
  and `cargo test --release -p bpe-army --test golden` without it: both pass with the one file.
- [x] **Step 4:** speed: `cargo test --release -p bpe-army --test speed -- --ignored --nocapture`; 4,800 fighters
  must stay several times faster than real time (under 4 ms a step in the container); CI's card job prints it for
  Aedan's PC.
- [x] **Step 5:** commit.

### Task 7: The kit: the dial, the Kind rule, the drawing

**Files:** `modules/army/mod.rs`, `things/army/{mod.rs,setup.rs,draw.rs,look.rs}`, `tests/full_size_look.rs`.

- Card: decision 3. `add_squad`: `keeps_ranks = kind.values().order * 100`. `setup_of`: `order = keeps_ranks /
  100`. `follow_kinds`: decision 4.
- Drawing (sketch's `markTop`), in field units scaled by `SCALE`:
  - `p = sin(PI * f.lunge())`; foot marks move forward `0.9 * p`, riders `1.3 * p`; the spear moves a further
    `2.2 * p`; a rider lunging (`p > 0`) shows a lance (`look::LANCE` #4d4a44) from `(0.2 r, 0.5 r)` to
    `(0.2 r + 1.5 p r, 0.5 r)`.
  - Sway: at rest, the marks turn by `sin(t * (1.2 + pace) + phase) * 0.1 * (1 - 0.7 * order)` (`t` the battle's
    time).
  - Flash: `age = (step - struck_at) / 60`; while `age < 0.16`, a dot over the body (riders 0.9 r) in `look::FLASH`
    (white) at alpha `min(0.85, (0.16 - age) / 0.16)`.
  - Drawn bow: an arrow streak along the facing from `-0.5 r` to `2.2 r` in `look::ARROW`.
  - Sparks: for each strike, `p = age / 0.25`, alpha `1 - p`, colour `look::SPARK_HIT` #f08a1c or
    `look::SPARK_MISS` #8a8a8a, 5 rays (landed) or 3, ray `i` at angle `i * TAU / n + strike.x`, from `0.6 + 1.2 p`
    to `1.4 + 2.6 p` field units, width 0.45.
- [x] **Step 1: tests**: `modules::army` — `keeps_ranks` range 0..100, default 90, never keyed;
  `things::army` — `a_squad_starts_at_its_kinds_keeps_ranks` (archers card holds 45, spearmen card empty),
  `the_dial_follows_kind_only_when_untouched`, `setup_of` passes `order`; `draw` — at step 0 the particle count is
  unchanged; `a_strike_shows_rays_and_a_flash` (a battle run until `strikes()` is not empty: the frame has more
  particles than one without strikes drawn, the rays' colours are the spark colours); `a_lunge_moves_the_marks`;
  `a_drawn_bow_shows_its_arrow`.
- [x] **Step 2:** implement; `cargo test -p bpe-kit army` passes.
- [x] **Step 3:** `full_size_look.rs`: `army-example-*` stays (0, 8, 20 s on the white ground); add a moment picked
  by stepping the example battle until a lunge, a drawn bow and a strike are all on screen (`army-moment`).
- [x] **Step 4:** commit.

### Task 8: The editor's Kind rule

**Files:** `crates/bpe-studio/src/app/runs.rs`, `crates/bpe-studio/src/army_mode/tests.rs`.

- [x] **Step 1: tests**: `the_keeps_ranks_slider_shows_saves_and_opens` (the inspector shows "Keeps ranks" on a
  picked squad; setting it to 30 saves and opens as 30); `changing_kind_moves_an_untouched_dial` (a spearmen squad
  at 90 changed to Archers reads 45, one undo brings back Spearmen at 90 in one step; a squad set to 70 then changed
  to Riders keeps 70).
- [x] **Step 2:** call `bpe_kit::things::army::follow_kinds(&mut self.scene, &before)` before `fit_squads` in
  `record_frame`. **Step 3:** `cargo test -p bpe-studio army` passes. **Step 4:** commit.

### Task 9: Finish

- [x] Clippy (`cargo clippy -p bpe-army -p bpe-kit -p bpe-studio --all-targets -- -D warnings`), `cargo fmt --all`.
- [x] Full-size look check `LOOK_ONLY=army`, open the pictures and their 1:1 crops: the marks read on the white
  ground, sparks and flashes look right, no seams.
- [x] `docs/notes/army.md`: "Part C: fighters on their own (as built)" (what changed, the decisions above that
  differ from the sketch, the checks, speed numbers).
- [x] One review (`superpowers:requesting-code-review`), fix what it finds.
- [x] Once #268 is merged: merge main, push, open the draft PR, mark it ready, CI green, merge.

## Things not to do

- Don't copy the sketch's change-as-you-go order: no fighter reads another's state written this stage.
- Don't keep `actNow` or any switch back to the first build's fighter.
- Don't let a test say who wins; don't loosen a check to make a port bug pass.
- Don't touch the zoom thread's field, grid or stage code beyond what this build needs.

## As built

Built as planned, in one pull request on top of #268 (merged into main first). `docs/notes/army.md` "Part C:
fighters on their own (as built)" has the summary. Where the build differs from the text above:

- `pick` takes the fighter (`pick(b, on, me, sight)`), not its number; `deepest_file` is `dress::depth_now` (the
  deepest living rank plus one, which is the deepest file once ranks have closed up).
- `Hit` carries `stagger` as well as `knock`; `land` keeps the larger stagger. `Fighter::hold_knock` holds a knock to
  `KNOCK_MOST` in `land` and after a fighter's own knock (a miss or a backfire), so no fighter is ever knocked faster
  than 40.
- A lunge's time left never goes below 0.
- `set_card` (kit) clears the card's values before writing it: `to_params` leaves defaults out, so a dial going back
  to 90 % (or Kind back to Spearmen) used to stay written.
- `an_about_turn_on_an_enemy_behind` checks facings at 3 s, not 2 s: a fighter notices the new facing within 0.15 +
  0.48 s and turns at its kind's unchanged 1.6 radians a second, so turning half round takes up to about 2.3 s.
  Every place still moves at most one spacing (plus the block's own walk in that step).
- `marching_fighters_keep_their_own_pace` counts the steps of the first 4 s on which the marchers' speeds spread more
  than 0.5 (224 of 240), which is stricter than one look at 4 s (the review measured a spread of 1.6 to 2.7 units a
  second at every whole second from 3 s to 10 s).
- A fighter's wait to set off (`start_at`) is let go when it comes to rest, so one left over from before it had an
  enemy never makes it set off at once (the sketch keeps it; the review found it).
- Left for later (review): `Battle::step` makes new lists each step (`deeds`, `on`, `lost`); buffers kept on the
  battle would help the biggest zoomed-out battles.
- `the_plate_waits_for_fighters_behind` measures half a second (the plate went 1.8 against 6.0).
- The about turn's place check allows the block's own walk in that step (`13 x DT`).
- The saving check is in the kit (`an_army_scene_saves_and_opens_again_with_its_squads` sets 30 % and reads 0.3 back);
  the inspector check adds "Keeps ranks" to `the_inspector_shows_only_what_an_army_scene_has`; the Kind rule's editor
  check is `app::army_tests::changing_kind_moves_an_untouched_dial`.
- Speed (container, release): 4,800 fighters 2.31 ms a step (7x real time), about twice the first build's.
