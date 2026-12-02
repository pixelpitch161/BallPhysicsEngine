# Army mode

Spec: `docs/superpowers/specs/2026-12-01-army-first-build-design.md` (the first, basic build: three kinds, two
sides, play in the editor; two parts). Plans: `docs/superpowers/plans/army-mode/`. The behaviour reference is the
playable sketch Aedan tested, `docs/superpowers/plans/army-mode/sketch-sim.js`. The big Army design
(`specs/2026-12-01-army-mode-design.md` on draft PRs #255 and #256) is parked as an ideas backlog: never build from it.

## Part A: the battle engine (as built)

A new crate, `bpe-army` (after `bpe-core`, before `bpe-kit`; it depends on `bpe-core` only). **Nothing in the
program changes**: no scene kind, no drawing, no editor. Part B wires it in.

### What it is

A port of the sketch's battle rules to Rust, on the processor, on one core, in field units: the field is
`FIELD = (270, 480)`, y down, `UP = -PI/2`, `DOWN = PI/2`. The editor scales by 4 to the 1080 x 1920 video. A step
is fixed at 1/60 s (`STEPS_PER_SECOND`). The crate's `clippy.toml` is `bpe-core`'s, so no platform maths: every
angle goes through `bpe_core::maths::Maths` (`det_atan2`, `det_sin_cos`); lengths are `(dx * dx + dy * dy).sqrt()`.

### The interface part B uses (`lib.rs`)

- `Side { Blue, Red }` (`ALL`, `name()`, `other()`), `Kind { Spearmen, Archers, Riders }` (`ALL`, `name()`,
  `values() -> KindValues { body, spacing, speed, health, reach, hit, turn, range }`). `Kind::values` is the only
  place a kind's numbers live (the sketch's: spearmen 2.2 / 5.2 / 13 / 3 / 5.5 / 0.55 / 1.6, archers 1.9 / 6.4 / 15 /
  1 / 3 / 0.3 / 5 / range 135, riders 3.1 / 8.5 / 36 / 4 / 4.5 / 0.6 / 3).
- `SquadSetup { side, kind, x, y, wide, deep }` (the squad's middle, field units from the top-left corner),
  `Setup { squads, luck, can_run_away }`. `Setup::mended()` makes any setup legal (wide `1..=MAX_WIDE` (100), deep
  `1..=MAX_DEEP` (50), a place that isn't a number goes to (135, 240), then the middle is kept `8..=262` x
  `8..=472`); `Setup::fighters()` counts the mended setup. Nothing is ever refused. Moving a block that is partly off
  the field in so that it fits is the editor's job (part B); the engine only keeps the middle on the field.
- `Battle::new(&setup)`, `step()`, `run_to(step)` (backwards starts again from the setup: the same battle a fresh run
  gives), `step_no()`, `time()`, `setup()` (the mended one), `fighters()` (every fighter ever placed, in setup order,
  each squad rank by rank from the front, left to right; never removed), `squads()`, `arrows()` (in flight),
  `fallen()` (oldest first), `count(side)` (living fighters in squads that aren't running), `outcome()`
  (`Won(side)` or `NobodyLeft`, never changes once set), `hash()`. `Battle` is `Send` (part B steps it on a worker).
- `Fighter { x, y, facing, side, kind, squad, health, alive }`, `Squad { side, kind, x, y (the anchor the block keeps
  its places round), facing, middle (of its living fighters), started, alive, state, target }`,
  `SquadState { Ready, Advance, Shoot, KeepAway, Wait, GoRound, Charge, Fight, Run, Hold }` with `word()` ("ready",
  "advance", "shoot", "keep away", "wait", "go round", "charge", "fight", "run", "hold"), `Arrow { from, to,
  shot_at, lands_at, side }` (draw it between the two by `(step - shot_at) / (lands_at - shot_at)`),
  `Fallen { x, y, facing, side, kind, step }`.
- After `new` and after every step the squads' `alive` and `middle` and the side counts are current (the census).

### A step (`Battle::step`)

Every stage reads the battle as the stage before left it and gathers its writes; the writes land after the whole
stage, in fighter order (hits on one fighter are summed). So a battle never depends on the order fighters are
visited in. Chance is `luck::luck(Luck, step, fighter, For::…)`, a hash (`dice::hash` then `dice::unit24`), never
a stream.

1. (a) Two grids of the living, one per side (`grid.rs`: 10-unit cells, the field plus one cell all round,
   fighters outside go to the edge cells; rebuilt in place, each cell in fighter order). A fighter looking for an
   enemy searches only the other side's grid, only the cells its radius touches; ties go to the lower number.
2. (b) The census: each squad's living count and middle, kept from the end of the last step (nothing moves between
   steps, so it is the same as counting at the start).
3. (c) Squads think (`think.rs`), each from the squads as the last step left them and last step's contact count:
   runners keep running; a squad down below 34 % of more than one runs (only with `can_run_away`, and only while an
   enemy is on the field: a winner that an arrow still in flight brings that low holds); no enemy left is Hold; contact is Fight (0.8 s without contact ends it, and riders' charges start again); a fighting squad moves at
   0.22 of its speed. Spearmen advance at the nearest enemy squad. Archers keep away (within 50, until 78) from the
   nearest enemy squad that isn't archers, measured to their anchor; shoot once the nearest enemy squad is within
   135; are cornered after half a second of hardly moving, until the threat is beyond 95. Riders pick a target by
   distance less 120 for archers, less 70 for a squad in Fight, plus 160 for spearmen not in Fight; wait (and give
   ground at half speed within 55) before ready spearmen; charge archers; go round other squads to 62 beside and 14
   behind, then charge; a charge is kept until the target changes.
4. (d) Fighters act (`act.rs`): runners run at 1.2 times their speed along the squad's run angle. Otherwise the
   nearest enemy within 20 (riders 30); within 13 counts as contact; a shooting archer only fights a foe within 14,
   and a squad going round, keeping away or waiting only one within 9. With a foe: turn to it, strike if within
   reach plus its body (and stand still), else close in. Without: back to its place in the block, turning to the
   squad's facing at 4 rad/s, and a shooting archer shoots. Moves are at most 1.3 times the speed.
   A strike waits 0.5 to 1 s; its odds are `strikes::strike_odds` (side or behind: 2 health and 0.2 likelier; a
   rider's first strike of a charge: 3 health at 0.95, or, onto the front of spearmen, 0.2 with a 0.6 chance of
   costing the rider 2; spearmen hit riders 0.15 likelier). A shot waits 1.5 to 2.6 s, picks a living fighter of the
   squad's target, skips one further than 160, aims up to 4.5 off, and flies `ceil((0.45 + d / 190) * 60)` steps.
5. (e) Hits land; a fighter at 0 health or less falls (a `Fallen` at its place, this step).
6. (f) Grids again, bodies push apart (the sketch's `separate`: overlap x 0.6, shared 0.5 / 0.5, or 0.8 / 0.2 when a
   rider meets a foot soldier; bodies at the very same place go apart along `2.399963 * lower number`), with a
   fighter's whole push in a step at most its body's radius (so a pile-up spreads over a few steps), then every
   fighter not running is kept `body..=270 - body` x `body..=480 - body`, and a runner 6 beyond an edge is gone (not
   alive, not fallen).
7. (g) Arrows due this step land, on the nearest living enemy within 4.5 of where they come down (grids rebuilt
   after the push): 0.3 on spearmen, 0.55 on anyone else, 1 health. Never on their own side.
8. (h) The census again, then the outcome: only when both sides had fighters at the start, `Won` when the other side
   has nobody alive in a squad that isn't running, `NobodyLeft` when both go in the same step.

### How it differs from the sketch

Gather-then-write stages (above); one hash per draw instead of a shared stream; time is the step number; no draw at
150 s (no time limit at all); "won" is "hold"; bodies at the same place push apart instead of staying stuck;
arrows find their fighter through the grid; a fighter's whole push in a step is capped at its body's radius (the
sketch had no cap; in ordinary fighting a push is far below it, and the golden didn't move); a squad with no enemy
left never runs; `f32`. Squads think with the others' state from the end of the last
step, so a squad reacts one step (1/60 s) later than in the sketch, where squads later in the list saw the earlier
ones' new state.

### Checks

- `src/*` unit tests: the kinds' numbers, the odds, luck, a setup at step 0, mending nonsense, the first wait, the
  grid, the front.
- `tests/behaviour.rs`: spearmen walk at the nearest enemy, bodies never end up inside each other (two squads
  dropped on one spot), a crowded field (6,000) stays finite and on the field, squads meet and fall, the battle ends
  and the outcome holds, nothing to fight means no winner, archers stop in range and shoot, keep away then stand
  when cornered, arrows never hit their own side, riders never charge ready spearmen, ride down archers, wait then go
  round a busy squad, nobody runs with the switch off (and a squad of one never runs), winners never run after the
  battle is won, no fighter jumps in one step (a crowd, blocks wider than the field, 20 units dropped on one spot).
- `tests/ends.rs`: the eight test setups (`setups.rs`, feature `test-setups`), with running away off and on, Lucks
  1 to 4, all end within 150 s with every fighter a number and on the field; going back in time replays exactly.
- `tests/golden.rs`, `golden-army.txt`: a hash of every fighter once a second for 40 s, `example`, `spears_riders`
  and `archers_archers` at Lucks 1 and 2. One file for debug and release (checked: they match). CI runs it in release
  in "Goldens (release)" when `bpe-army` is picked (`docs/notes/checks.md`).
- `tests/speed.rs` (ignored; CI's card job prints it): two blocks of spearmen 60 across, 20 s of battle. In the
  container (release): 600 fighters 0.11 ms a step (148x real time), 1,200 0.26 ms (64x), 2,400 0.50 ms (33x),
  4,800 1.01 ms (17x). On Aedan's PC: see the part A pull request's card-job summary.
- **The number of squads counts too**: every squad looks at every other squad when it thinks, so thousands of
  single-fighter squads are slower than the same fighters in a few blocks (6,000 squads of one: about 71 ms a step,
  four times slower than real time; 120 squads of 100: 10.9 ms). Part B's "This many may play slower than real time"
  warning should count squads as well as fighters.

### What part B picks up

The scene kind, the Squad thing and the Battle and Squad cards, a scene turned into a `Setup` (video pixels divided
by 4, the origin moved from the screen's centre to the field's top-left corner), the drawing into a `Frame`, the
worker thread and the transport. **Wide against the field**: only about 52 spearmen, 42 archers or 31 riders fit
across the field's 270 units (spacing 5.2, 6.4, 8.5), and the engine turns every block to face its nearest enemy at
the start, so a block's extent depends on that facing. A block that doesn't fit is squeezed onto the field by the
engine (fighters kept at the edge, the push spreading them over a few steps), which looks crowded; part B decides
whether to cap Wide per kind or move blocks in. Hand-over: `/mnt/project-files/ballphysics/army-mode/part-a-handover.md`.

## Part B: Army scenes in the editor (as built)

Plan: `docs/superpowers/plans/army-mode/part-b-editor.md` (decisions 1 to 38, and its "As built").

- **The scene kind** (`bpe-core`): `SimKind::Army` (`a_scene()` gives "an Army scene" for sentences), two cards
  `SlotId::Battle` (the root's) and `SlotId::Squad` (`ARMY_ORDER`), shown only in an Army scene; Look, Shader and
  Grade are never an Army scene's. Scene files are format 14. `EditError::WrongScene` says "An Army scene can't have
  a ...". Things in an Army scene: Scene settings, Camera (it offers nothing there), Squad, Folder.
- **The kit** (`bpe-kit/src/things/army/`, `modules/army/`): the Squad thing (`army_squad`, no settings of its own),
  the Battle card (`army.battle`: Luck 1..999999, Squads can run away, off) and the Squad card (`army.squad`: Side,
  Kind, Wide 1..100, Deep 1..50). `new_army_scene` (settings with Battle, 60 s, the camera; no squads),
  `add_squad` (named "Blue spearmen", "Blue spearmen 2", and fitted), `name_and_fit`, `fit_squads` (every squad
  moved in so its whole block is on the field; the editor runs it on each recorded edit, so a squad is never kept
  where the battle doesn't show it). `field.rs`: the field is the 1080 x 1920 screen, 4 world units a field unit
  (`to_field`, `to_world`, `fit`: moved in from an edge, never with its middle nearer one than 8 field units
  (`field::EDGE`, as the battle's `Setup::mended` has it), or in the middle along a side it is too big for; a test
  pins `fit` to the battle's own places). Fitting is sticky: a squad made wider and narrower again stays moved in.
  **Wide against the field** (part A's question): Wide stays 1 to 100 for every kind; a block wider than the field
  stands in its middle across, and the battle squeezes it on (it looks crowded). A block turned at the start to face
  a diagonal enemy may still reach past an edge for the same reason.
  `setup_of(scene, resolved)` turns the scene into the engine's `Setup` (squads in tree order, disabled ones left
  out) and the squad ids in the same order.
- **The picture** (`things/army/draw.rs`, `look.rs`): `army_frame(resolved, battle, frame)` draws the battle as
  sprites (the ground as the background, the fallen fading out over 20 s,
  shadows, each fighter's marks, arrows rising and landing on their line). The field fills a 9:16 video and stands
  whole in the middle of any other shape. Text and the placing aids never go into the frame.
- **Refused for now, in plain words**: export (`bpe_cli::NO_ARMY_EXPORT`, in the CLI and greyed in the editor),
  Grade (greyed, and the editor leaves Grade mode with `NO_ARMY_GRADE`), videos (`NO_ARMY_VIDEO`: not kept, and a
  new video from an Army scene starts empty), pictures, songs and fonts dropped (`NO_ARMY_DROPS`), keyframes (the
  timeline says why). No sound: `has_sound` is false for any scene but Balls.
- **The editor** (`bpe-studio/src/army_mode/`): `Studio::army()`, `balls()`; `Centre::Army` shows the stage. The
  chooser has a third tile, Army (one step: a name and Create Army scene). The toolbar shows an "Army scene" chip and
  the **Show what squads are doing** switch (the editor's own, never in a video); no grid. The inspector shows a
  squad's Position only (no turn, no riding), the Battle and Squad cards have no Remove, and nothing can be keyed.
- **The stage** (`stage.rs`): a strip (Side: Blue | Red, Spearmen | Archers | Riders, Back to setup when a battle
  shows; under them one line of what is happening, cut short rather than wrapped so the field never moves), then
  the field as the video shows it. **Setup** is the playhead at the start and not playing: only then is a click a
  fighter, a drag a squad as big as the drag (`placing.rs`: past 5 field units; Wide and Deep from the drag's size
  over the kind's spacing), a press on a squad picks it and a drag moves it (fitted, one undo step), and Escape
  lets a drag go with no change. The picked squad has a dashed white box; the ghost shows the would-be fighters and
  "9 × 3 = 27 spearmen".
- **The battle job** (`run.rs`): `ArmyRun` holds the setup the scene makes (followed on every change, even during a
  drag, before the held-runs check), its start (`Battle::new`, drawn in Setup and used to hit-test squads) and,
  once the playhead leaves the start, a `BattleJob`: a low-priority thread with the `Setup` alone, stepping towards
  the step asked for in 40 ms stretches and publishing a clone; asked for an earlier step it starts again from the
  setup (a battle always replays the same). Any change to the setup drops the job and goes back to Setup; a rename,
  the length, bloom or exposure leave the battle where it is. The playhead waits for the job (`army_next` and
  `next_time`: at most `LEAD` = 6 steps past the last step shown, never past the video's end), and asks the job for
  the very step it lands on (asked for a later step and then an earlier one, the job would replay from the start).
  So a big battle plays slower and the window never waits (the job copies a battle before it takes the lock). When
  the battle shown is more than the lead from the playhead either way, the field says "Working out the battle…
  12 s". Step 0 always shows the start. Opening any other scene drops the job.
- **The words** (`status.rs`): "Place squads on both sides to see a fight.", "Setup. Blue 85, Red 98." (with "This
  many may play slower than real time." past `SLOW_FIGHTERS` = 15,000 fighters or `SLOW_SQUADS` = 2,500 squads, from
  part A's measurements, which match on Aedan's PC: 4,800 fighters in two blocks take about 1 ms a step), "Fighting.
  Blue 181, Red 72. 8 s.", "Paused. …", "Blue won." / "Red won." / "Nobody is left.", and "The video ended before the
  fight was over. Make the video longer to see the end." Over the field: each squad's one word with Show what squads
  are doing on, and the winner.
- **Tests**: `bpe-kit` `things::army` and `modules::army`; `bpe-studio` `app::army_tests`, `army_mode::tests`,
  `army_mode::run`, `army_mode::placing`, `army_mode::status`,
  `inspector::tests::the_inspector_shows_only_what_an_army_scene_has`,
  `water_mode::chooser::tests::army_is_one_click_and_create`; `bpe-cli` `an_army_scene_is_refused_in_plain_words`.
  Full-size pictures: `LOOK_ONLY=army` (the example setup at 0, 8 and 20 s).
- **Next** (Aedan tests first): the Mind, then saving a video (lift `NO_ARMY_EXPORT`, `army_frame` is already what a
  video would draw), then sound.

## A bigger field, zoom and pan, and a white ground (as built)

Plan: `docs/superpowers/plans/army-mode/zoom-and-white-ground.md` (decisions 1 to 10). Aedan asked after testing part
B (2026-12-02) to zoom out for much larger battles and for a plain white-ish ground. **No behaviour changed**: on a
one-screen field every battle is the same as before (`golden-army.txt` didn't move).

- **Field size** (Battle card, `field_size`, 1 to 10 screens, decimals, default 1; also a drag value on the stage's
  strip, one undo step a drag): the field is that many screens across and down, keeping 9:16. It grows from the
  world's middle, so squads keep their world places; a smaller field moves squads in (`fit_squads`).
- **Engine**: `Setup.field: (f32, f32)` in field units (`Default` is `FIELD`; `mended()` makes a size that isn't a
  number `FIELD` and keeps it `MIN_FIELD` (40 x 40) to `MAX_FIELD` (2700 x 4800)). Mending middles, squads walking
  and backing away (`think.rs`), keeping fighters on the field and runners leaving it (`push.rs`) use it; the grids
  are sized from it (`Grid::new`, cells across = ceil(width / 10) + 2). Speed (container, release): 20,000 fighters
  in 20 blocks on a ten-screen field, 5.5 ms a step (3x real time); one-screen numbers unchanged.
- **Kit**: `field::Field { screens }` (`ONE`, `screens()`, `of_scene`, `of_resolved`, `size`, `world`,
  `to_field`, `to_world`, `fit`) replaces the free `to_field` / `to_world` / `fit` and `FIELD` (callers say which
  field). `setup_of` sets the setup's field. `draw::army_frame` draws the whole field into the picture
  (`whole_field(field, video)`: a field of 4 screens a quarter as big); the stage changes `frame.camera` to zoom.
- **Ground** (`look.rs`): one plain warm white, `GROUND = #EDEBE6`, as a two-stop even blend (the background
  pass's fast path); no patches. Spear `#6E5A42`, bow `#7A5A30` and arrow `#3B342B` are darker so they show on white.
  The stage's ghost outline is the side's main colour and the picked squad's box `#22252B` (`style/army.rs`).
- **Stage zoom and pan** (`field_view.rs`, `stage.rs`, as Water's whole course): `ArmyStage.zoom: Option<Zoom { by,
  centre, field }>`; the wheel or a pinch zooms about the pointer from 1 (the whole field) to `4 x Field size`
  (`ZOOM_PER_SCREEN`); a middle drag or Space + drag pans; a double middle-click or **Fit** (on the strip while
  zoomed) shows the whole field again. `Zoom::kept` keeps the picture all field. The picture's rect never moves; only
  the renderer's camera does (`FieldView.camera`, in the picture's redraw key). A zoom is let go when the Field size
  changes or another scene opens. Placing is main-button only and skipped while panning; aids and words are clipped
  to the picture (a squad's word only when its middle is in it). Space over the field holds like over Water's course
  (`ArmyStage.over_field`, the shared `water_stage.space_hold` in `app/shortcuts.rs`). The Setup hint adds "Scroll
  to zoom."
- **Tests**: bpe-army `setup::tests::a_field_is_mended_and_middles_kept_on_it`, `grid::tests::a_big_field_has_cells_all_over_it`,
  `push::tests::runners_are_gone_past_the_edge_of_their_field_and_others_kept_on_it`,
  `behaviour::a_big_field_holds_a_battle_far_past_one_screen`, `speed::a_big_battle_on_the_biggest_field` (ignored);
  bpe-kit `field::tests` (a bigger field grows from the middle, fits where the battle puts it), `setup::tests::the_field_size_makes_the_battles_field`,
  `tests::a_smaller_field_moves_squads_in_and_a_bigger_one_keeps_them`, `draw::tests::a_big_field_is_drawn_whole`,
  `the_ground_is_plain_white`; bpe-studio `field_view::tests` (zoom about the pointer, kept on the field) and
  `army_mode::tests` (a bigger field in the same picture, wheel zoom and middle pan, double middle-click and Fit, a
  click on a zoomed field, Field size on the strip is one undo step, Space + drag pans without placing or playing).
  Full-size pictures: `LOOK_ONLY=army-big` (a field of 4 screens, 1,768 fighters, at 0 and 20 s).
