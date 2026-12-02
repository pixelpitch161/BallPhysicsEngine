# Army mode part B: Army scenes in the editor (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task by task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A third kind of scene, Army, next to Balls and Water. Aedan picks Army in the chooser, places squads of
spearmen, archers and riders for Blue and Red on a grass field (click for one, drag for a squad), moves and deletes
them, presses Play and watches the battle `bpe-army` works out, with Pause, Back to setup and the playhead. Undo,
save and open work as in every scene. Export, grading, sound and videos say they come later.

**Architecture:** `bpe-core` gains `SimKind::Army` and two Army-only `SlotId`s (Battle, Squad), with the same
`in_sim` / `shown_in` rules Water uses, and the file format goes to 14. `bpe-kit` registers the Squad thing and the
Battle and Squad cards as plain settings (no sim, no draw: the ball runtime ignores them), turns a scene into a
`bpe_army::Setup` (`setup_of`), and draws a `bpe_army::Battle` into a `bpe_gfx::Frame` as sprites (`army_frame`).
In the editor an Army scene hands the ball engine the empty stand-in (as Water does); the central panel shows
`army_mode::stage`; a worker thread (`BattleJob`) owns the `Battle` and follows the playhead; the stage draws the
latest battle through its own `Renderer` and paints the placing aids over it with egui.

**Tech stack:** Rust (toolchain pinned), `bpe-core`, `bpe-army` (part A), `bpe-gfx` (sprites), `bpe-kit`,
`bpe-cli`, `bpe-sound`, `bpe-studio` (egui 0.37, egui_kittest).

**Spec:** `docs/superpowers/specs/2026-12-01-army-first-build-design.md`, sections 1, 3, 4, 5, 6 (editor and
picture checks) and 7. The engine's interface is part A's plan, `docs/superpowers/plans/army-mode/part-a-engine.md`,
"The public interface". The behaviour and look reference is the sketch
(`/mnt/project-files/ballphysics/new-modes/army-first-build.html`; rules in `plans/army-mode/sketch-sim.js`).
The model for every place a scene kind touches is Water part 1 (`docs/notes/water.md`, "Part 1",
`docs/superpowers/plans/water-mode/part1.md`).

## Global constraints

- **Balls and Water scenes do not change**: no file under `crates/*/tests/golden*` may differ from main, and no
  golden or pinned picture is re-blessed in this part.
- `Scene::FORMAT` becomes 14; `Scene::OLDEST_FORMAT` stays 12. A file with no `sim` is still a Balls scene.
- Things in an Army scene: Scene settings, Camera, Squad, Folder. Cards: the root's Battle and the Squad's Squad
  card, plus the root's own settings groups Video and Picture. Nothing else is offered, added or pasted there.
- No keyframes, Follow (sound, light, health) or Vary on any setting of an Army scene. No sound, no export, no
  Effects or Grade, no keeping an Army scene in a video, no rules, no lights.
- No built-in or example Army scenes. A new Army scene is Scene settings (with Battle) and the Camera only.
- Editor colours come only from `style/` (`no_panel_names_its_own_colour` checks). Controls are named for kittest
  (`labelled_by`), pickers are `menu_button`s or toggle buttons, never `ComboBox`.
- `bpe-core` and `bpe-kit` refuse platform maths (`clippy.toml`): use `bpe_core::maths::Maths` (`det_sin`,
  `det_cos`, `det_atan2`) in `setup_of`, `fit` and the drawing; the editor (`bpe-studio`) may use `f32` maths.
- `bpe-army`'s public interface is part A's, unchanged. Part B never edits `crates/bpe-army` except through the
  stub (Task 0), which is dropped before the pull request.
- Plain words in every sentence Aedan reads. Never say a habit "wins": say what squads do.
- Do not build or install the exe. Tests: only what this part adds or changes; CI runs the rest.

## Review focus

Inputs the spec implies but no step spells out. Each has a test in the task that owns the code.

1. **An edit while a battle is showing** (Wide typed in the inspector, a squad deleted from the tree, Undo, the
   Battle card's Luck): the stage goes back to Setup at once, the worker starts over from the new setup, and the
   picture never shows the old battle with the new squads (Task 7, `an_edit_during_a_battle_goes_back_to_setup`).
2. **Dragging the playhead backwards, or far forwards, on a big battle**: the window never waits for the worker;
   the stage shows the nearest moment the worker has and says it is working it out; letting go lands on exactly
   the battle a straight play gives (Task 7, `the_job_replays_the_same_battle_backwards_and_forwards`).
3. **A squad placed, moved or made bigger so it pokes off the field** (a drag that ends past the edge, Wide set to
   100 next to the edge, a 100 × 50 block of riders that is bigger than the field): it is moved in to fit, or
   centred when it can't fit, and never stored at a place the battle doesn't show (Task 2 `fit`, Task 5 tests).
4. **An Army scene file opened by an older program, or holding a ball thing** (hand-edited): the older program
   refuses it as newer; this program opens it, reports the ball thing as not belonging and leaves it out
   (Task 1, Task 2).
5. **Switching scenes while a battle plays** (New, Open, a Water or Balls scene after an Army one): the worker
   thread stops, no Army state is left behind, and the Balls jobs start again (Task 7,
   `opening_another_scene_stops_the_battle`).

---

## Design decisions (all of them)

### The scene kind (bpe-core)

1. **`SimKind::Army`** after Water: `ALL: [SimKind; 3]`, `name()` "Army". Add `SimKind::a_scene(self) ->
   &'static str` ("a Balls scene", "a Water scene", "an Army scene") and use it in `EditError::WrongScene`'s
   message ("An Army scene can't have a \"balls\"" reads wrong otherwise: the message becomes
   `"{} can't have a \"{k}\""` with the first letter capitalised by `capitalised(sim.a_scene())`) and in the
   paste status line (`app/actions.rs:42`: "those things don't go in an Army scene").
2. **Two `SlotId`s, `Battle` and `Squad`, appended after `Main`** (`ALL` grows to 24; the
   `sound_and_mixer_slots_are_last_and_hidden` test's length and indices move with it). `name()`: "Battle",
   "Squad". `in_sim`: both `sim == Army`; `Look | Shader | Grade` become `sim != Army` (no Look, Effects or Grade
   on an Army scene). `shown_in(Army) = &[SlotId::Battle, SlotId::Squad]` (`ARMY_ORDER`). Both are `in_card_list`
   (the inspector lists them with the others, as Water's slots).
3. **Format 14** (`scene.rs`: `FORMAT = 14`). Pins move: `save.rs` (`"format: 13"` → 14 in
   `a_file_with_no_sim_is_a_balls_scene_and_balls_files_gain_no_line`, `"(format: 14)"` → 15 in
   `newer_files_are_refused`), `rules/tests.rs:31`. Docs that state the number (`CLAUDE.md` line "Scene files are
   format 13", `docs/notes/engine.md`, `docs/notes/water.md`) say 14 and name Army mode as the reason.
4. **Section names** (`settings.rs` `SECTION_ORDER`): append `"Battle", "Squad"` with the comment "An Army scene's
   cards".

### Things and cards (bpe-kit)

5. **`things/army/mod.rs`**: `pub const SQUAD: &str = "army_squad"`, `pub const KINDS: [&str; 1] = [SQUAD]`,
   `pub const NEW_NAME: &str = "Battle"`. `SquadKind` (a unit struct implementing `ThingKind`): name "Squad", icon
   "squad", family "Army", help "A block of fighters of one side and one kind. It fights on its own.", no own
   settings, `slots` and `default_slots` `[SlotId::Squad]`, `slot_label(Squad)` "Squad", `can_stick_to_screen`
   false, `single` false, `in_sim(sim) = sim == Army`.
6. **`modules/army/mod.rs`**: `BATTLE = "army.battle"` (slot Battle, fits `"scene"`) and `SQUAD_CARD =
   "army.squad"` (slot Squad, fits `SQUAD`), registered as `ModuleKind`s the same way `modules/water` does
   (`WaterCard`'s shape: id, name, help, slot, defs, fits; `vary` returns `None`). Settings, with no `keyframe`
   and no `pulse` (Vary comes only from a card kind's `vary`, which stays `None`):
   - `BattleCard { luck: u32 (label "Luck", range(1, 999999), simple, default 1, group "Battle"),
     can_run_away: bool (label "Squads can run away", simple, default false, group "Battle") }`. Help on Luck:
     "Every number gives its own battle. The same setup and Luck always give the same battle."
   - `SquadCard { side: ArmySide (label "Side", simple, default Blue), kind: ArmyKind (label "Kind", simple,
     default Spearmen), wide: u32 (label "Wide", range(1, 100), simple, default 1, help "How many fighters
     across"), deep: u32 (label "Deep", range(1, 50), simple, default 1, help "How many ranks") }`, group "Squad".
   - `#[derive(Choice)] enum ArmySide { Blue, Red }` and `enum ArmyKind { Spearmen, Archers, Riders }` with
     `to_engine(self) -> bpe_army::Side / Kind` and `from_engine`. (The derive saves `blue`, `red`, `spearmen`,
     `archers`, `riders`.) Ranges use `bpe_army::MAX_WIDE` / `MAX_DEEP` values (100, 50); a test pins them equal.
7. **The root**: `SceneKind`'s slots gain `SlotId::Battle`. `root_cards(Army) = &["Video", "Picture"]` (the
   Battle card shows through `shown_in`). Camera: `offered` is `false` for every setting in an Army scene (the
   camera is the one fixed screen; it stays in the tree because every scene has one, `ensure_camera`).
   `a_water_section_is_no_ball_settings_group` (lib.rs) also leaves out the Army kinds and cards.
8. **A new Army scene** (`things/army/mod.rs`): `pub fn new_army_scene(reg: &Registry, name: &str) -> Scene`:
   `Scene::empty`, `sim = Army`, name (trimmed, else `NEW_NAME`), `ensure_camera`, `add_slot(ROOT, Battle,
   BATTLE)`, root `params.set("duration", Value::Number(60.0))`. No squads.
9. **Naming and adding**: `pub fn squad_name(side: Side, kind: Kind) -> String` ("Blue spearmen", "Red riders":
   side name, a space, kind name in lower case). `pub fn add_squad(scene: &mut Scene, reg: &Registry, side: Side,
   kind: Kind, wide: u32, deep: u32, at: Vec2) -> Result<ThingId, EditError>`: `crate::add_thing(…, SQUAD,
   ROOT)`, sets the Squad card's four values (only the ones that differ from the defaults are written, so a 1 × 1
   Blue spearman's card is empty like every new card), renames it `scene.free_name(&squad_name(..))`, and sets
   `transform.position` to `to_world(fit(kind, wide, deep, to_field(at)))`.
10. **Field units** (`things/army/field.rs`): `pub const SCALE: f32 = 4.0` (1080 / 270). `to_field(world: Vec2) ->
    Vec2 = (world + (540, 960)) / 4`; `to_world(field: Vec2) -> Vec2 = field * 4 - (540, 960)`. World units are the
    Balls scenes' (video pixels of a 1080 × 1920 video, origin at the centre, y down).
11. **Wide stays 1 to 100 for every kind** (the design's range), though only about 52 spearmen, 42 archers or 31
    riders fit across the field: a block too wide for the field stands in its middle across, and the engine
    squeezes it in (part A: an edge clamp plus a push of at most a body a step).
    **`fit(kind: Kind, wide: u32, deep: u32, at: Vec2) -> Vec2`** (field units): the block as it is laid out facing
    straight up or down (wide along x, deep along y; part A's slot layout with facing `UP`/`DOWN`). Half extents
    `hx = (wide - 1) / 2 * spacing + body`, `hy = (deep - 1) / 2 * spacing + body` (`Kind::values()`); x is clamped
    to `hx ..= 270 - hx`, or 135 when `hx > 135`; y to `hy ..= 480 - hy`, or 240 when `hy > 240`. Wide and deep
    are clamped to 1..=MAX first. A squad turned towards a diagonal enemy at the start may still reach past the
    edge: the engine keeps its fighters on the field.
12. **`setup_of(scene: &Scene, resolved: &Resolved) -> Option<(Setup, Vec<ThingId>)>`**
    (`things/army/setup.rs`): `None` unless `scene.sim == Army`. Luck and Squads can run away from the root's
    resolved Battle card (`BattleCard::from_params`; no card → defaults). Squads: every thing of kind `SQUAD` in
    `scene.order` (tree order) that `resolved.things` has (so a hidden squad, or one in a hidden folder, is left
    out), its Squad card read with `SquadCard::from_params` (no card → defaults), at `fit(kind, wide, deep,
    to_field(thing.transform.position))`. The ids come back in the same order: squad `i` of the battle is
    `ids[i]`. A squad's own position is used as it is (folders don't move things; Army placement has no Attach).
13. **The look** (`things/army/look.rs`, all colours sRGB hex from the sketch, turned linear with
    `Color::to_linear()` once): ground top `#44573a`, bottom `#34452b`; patches light `rgba(170,190,120,0.10)`,
    dark `rgba(20,35,18,0.14)`; sides `SIDES: [SideLook; 2]` with `main`, `lite`, `dark`: Blue `#3d6bff`,
    `#a9bcff`, `#1a2a66`; Red `#e0402a`, `#ffb2a3`, `#5e190f`; horse `#6b4a2e`; spear `#d8d2c0`; bow `#d8c49a`;
    arrow `#efe6c8`; shadow black at 0.3; highlight white at 0.24. The editor's `style/army.rs` builds its
    `Color32`s from these same constants (`// scene colour`), so the stage's pills and ghost match the picture.
14. **`army_frame(resolved: &Resolved, battle: &Battle, frame: &mut Frame)`** (`things/army/draw.rs`): clears the
    frame; size from the root's Video settings (`SceneSettings::from_params`: width, height, at least 2);
    `frame.video = (width, height)`; bloom and exposure from Picture; `frame.time = battle.time()`; the camera
    `CameraView { center: 0, zoom: min(width / 1080, height / 1920), turn: 0 }` so the field fits any video size;
    `background_on_screen = true`; background: a two-stop `Paint` from ground top to bottom spanning the video
    height, through `crate::paint::background_gpu` (check: the top row reads `#44573a` and the bottom `#34452b`).
    Then `frame.particles`, in this order (later ones cover earlier ones), every size and place in world units
    (field × 4), with `r = body * 4`:
    - **Patches**: 16, from a fixed hash of the patch number (`bpe_core::dice`'s pure hash, seed 4, never a
      stream): field place in 0..270 × 0..480, radius 18..48, light or dark half and half; each a soft `STREAKS`
      sprite (half length `r`, half width `0.7 r`, softness 0.9, angle 0).
    - **The fallen**, oldest first: alpha `0.8 * (1 - age / 20 s)` (age from `battle.step_no() - fallen.step`, at
      60 steps a second), skipped at 0; a `STREAKS` of the side's `dark` colour, half length `2.4 * 4`, half width
      `1.6 * 4`, turned to the fallen's facing.
    - **Shadows** of the living: `DOTS`, black at 0.3, at the fighter plus `(1.4, 1.8) * 4`, radius `r`.
    - **Marks** of the living, fighter by fighter, turned to its facing (local x along the facing):
      spearmen: the spear (`STREAKS`, spear colour, from local `(0, 0.55 r)` to `(2.7 r, 0.55 r)`, half width
      `0.3 * 4`), the body (`DOTS`, side `main`, radius `r`); archers: the body, then the bow (`STREAKS`, bow
      colour, centred at local `(1.25 r, 0)`, across the facing, half length `1.05 r`, half width `0.3 * 4`);
      riders: the horse (`STREAKS`, horse colour, half length `1.05 r`, half width `0.58 r`), the head (`DOTS`,
      horse colour, local `(r, 0)`, radius `0.36 r`), the rider (`DOTS`, side `main`, local `(-0.1 r, 0)`, radius
      `0.46 r`); every kind ends with the highlight (`DOTS`, white at 0.24, at the fighter plus
      `(-0.3 r, -0.35 r)` not turned, radius `0.4 r`).
    - **Arrows** in flight: progress `p = (step - shot_at) / (lands_at - shot_at)` clamped 0..1, place
      `from + (to - from) p`, height `h = sin(pi p) * 20` (field units); its shadow (`STREAKS`, black at 0.3, at
      `(x + 0.12 h, y + 0.16 h)`, half length `2.6`, half width `0.35`) and the arrow (`STREAKS`, arrow colour, at
      `(x, y - 0.45 h)`, half length `2.6`, half width `0.28`), both turned along `to - from`, all × 4.
    The spear and bow lines and the arc on the spearmen's front in the sketch become the one straight line each:
    the design asks for "a short line for the spear or bow on the side it faces". No text goes in the frame: the
    squads' words and the winner are the editor's overlay (they never belong in a video).
15. **Sprite counts are not limited.** A full field (about 5,000 fighters) is about 25,000 sprites, which the
    sprite list draws in one instanced call; there is no new `Frame` list (design section 5's condition is met).

### Sound and the renderer

16. `bpe-sound` `offline.rs` `has_sound`: false when `sim != Balls`.
17. `bpe-cli`: `pub const NO_ARMY_EXPORT: &str = "Army scenes can't be saved as a video yet. That comes in a later
    update."` and `pub fn check_exportable(scene: &Scene) -> anyhow::Result<()>` (an `anyhow!` with exactly that
    sentence for an Army scene). Called first in `export_video`, `final_frame`, `preview_clip`, `poster`, for each
    kept scene in `export_arranged_with` and `still_frame` (`arranged.rs`), and in `main.rs` before the device is
    made.

### The editor (bpe-studio)

18. **`Studio::army()`** (`sim == Army`) and **`Studio::balls()`** (`sim == Balls`). Everything Water part 1 hid
    "because it is a Water scene" is reviewed: what Balls-only means is now `balls()`, what Water-only means stays
    `water()`. `Centre::Army` → `army_mode::stage`; `bottom_view()` is Timeline when `!balls()`; transport views are
    empty when `!balls()` (no Rules); the left panel shows only Things and no tab switch when `!balls()`;
    `runs.rs::ball_side` gives the empty stand-in for `Water | Army`; the toolbar's grid controls show only when
    `!army()` (the stage has no grid).
19. **The chooser** (`water_mode/chooser.rs`): a third tile, Army, after Water. Tiles become `(220, 200)` so three fit
    the dialog's old width (`WIDTH = 3 * 220 + 2 * 12`). The Army tile's picture (`army_picture`) is two small
    blocks of dots, Blue below and Red above, on the grass ground (colours in `style/chooser.rs`, `// scene
    colour`). Clicking Army shows a one-step page like Balls': the name field and **Create Army scene** (the
    `NewScene { sim: Army, .. }` goes through `Pending::New`). `default_name(Army)` gives "Battle".
    `app/files.rs::new_scene`: `Army => new_army_scene(reg, &new.name)`, status "Started a new Army scene. Pick a
    side and a piece, then click the field for one fighter or drag for a squad."
20. **The toolbar**: an "Army scene" chip like Water's (hover: "This is an Army scene: squads that fight on their
    own on a grass field. New starts another kind of scene."), then the **Show what squads are doing** toggle
    (`style::toggle_button`; editor state `army_stage.show_doing`, not saved; hover "Show each squad's one-word
    state above it while the battle plays. It never shows in a video.").
21. **Export and Grade greyed** in an Army scene (not in Video mode, where Export exports the video): Export is
    `add_enabled(false)` with `NO_ARMY_EXPORT` as its disabled hover. `grade_mode::mode_switch` gains `grade_off:
    Option<&str>`: when `Some`, the Grade button is disabled with that hover. `NO_ARMY_GRADE = "Army scenes can't
    be graded yet. That comes in a later update."` A guard each frame, `Studio::keep_out_of_grade()`, puts the mode
    back to Build with that status when an Army scene is in Grade mode (the D shortcut, or opening an Army scene
    while grading).
22. **Videos**: `NO_ARMY_VIDEO = "Army scenes can't go in a video yet. That comes in a later update."`
    `video_mode::scenes::keep` returns `None` with that status for an Army scene (so Add open scene, a file and a
    drop all refuse it); `new_video` from an Army scene starts an empty video (`Video::new()`) with that status.
23. **Drops**: `NO_ARMY_DROPS = "Army scenes don't use pictures, songs or fonts yet."` (`drops.rs`, beside the Water
    branch).
24. **Inspector**: a Squad has no own card (`has_own_card` false for `KINDS`); Placement in an Army scene shows only
    Position (`placement.rs`: no Rotation, Scale, Stick to screen or Attach rows); the Battle and Squad cards have
    no Remove (the `water_keeps` rule becomes `keeps(sim, kind, slot)`: Water's list as now, and in Army
    `slot == Battle || slot == Squad`); no setting of an Army scene can be keyed (`inspector/edits.rs` key mark:
    `can_key = def.flags.keyframe && scene.sim != Army`) — Follow and Vary are already Balls-only. The timeline's
    hint in an Army scene: "An Army scene has no keyframes. Drag the playhead to see the battle at any moment."
25. **Tree**: `icon_shape(SQUAD) = Icon::Specks`. A squad added from the tree's Add menu goes through
    `Studio::place_added`: in an Army scene it is named from its card (`squad_name`) and put at the field's middle
    (world `(0, 0)`), fitted.
26. **The paste line** names the scene with `a_scene()` (decision 1).

### The Army stage (`bpe-studio/src/army_mode/`)

27. **Setup** is "the playhead at the start and not playing": `Studio::army_setup() -> bool = time == 0.0 &&
    !playing`. Placing, selecting on the field, moving and the ghost work only in Setup. The tree, the inspector
    and Delete work at any time; any change to what the battle reads sends the stage back to Setup (decision 31).
28. **The layout** (`stage.rs`), top to bottom inside the central panel: the strip, then the room. The strip
    (`style::PANEL` background, one row, wraps): **Side:** `Blue` | `Red` (toggle buttons), a gap, the three pieces
    `Spearmen` | `Archers` | `Riders` (toggle buttons), a gap, **Back to setup** (only when not in Setup), then the
    status line (decision 33). The room is the rest; the picture is the largest rectangle of the video's shape
    centred in it (the Video card's width:height; 9:16 by default); the field rectangle is the 1080 × 1920 world box
    through the frame's camera (decision 14), which is the whole picture for a 9:16 video.
29. **Mapping** (`field_view.rs`): `FieldView { field: Rect }` (the field on the screen) with `to_screen(field:
    Vec2) -> Pos2` and `to_field(screen: Pos2) -> Vec2` (linear: `field.min + p / (270, 480) * field.size()`).
30. **Placing** (`placing.rs`, the sketch's rules in field units): the room is one `Sense::click_and_drag()`
    widget, labelled "Field".
    - Press on a squad (hit test below): it is selected (`selection.set(id)`), and a drag moves it: the press
      remembers `offset = squad place - pointer`; while held, the thing's position is set every frame to
      `to_world(fit(kind, wide, deep, pointer + offset))` (one undo step: the history merges while the pointer is
      held). A press and release without moving only selects.
    - Press on empty field: the selection is cleared; moving more than 5 field units from the press makes it a
      place drag; letting go adds a squad `add_squad(side, piece, cols, rows, centre)` where `w, h` are the drag's
      size, `cols = clamp(round(w / spacing), 1, 100)`, `rows = clamp(round(h / spacing), 1, 50)` and the centre is
      the drag's middle; a click (no place drag) adds a 1 × 1 squad at the press. Either is one undo step
      (`separate_edit = true`) and selects the new squad.
    - **Hit test**: each squad's box is its fighters' bounds in the Setup battle plus `body + 3` field units; the
      last squad in setup order is tested first (it is drawn on top).
    - **The ghost** (place drag only, painted with egui): the drag's dashed rectangle in the side's `lite` colour;
      the would-be fighters as circles of radius `body` in the side's `main` colour at alpha 0.6, at the slot places
      facing up (Blue) or down (Red); a pill above the rectangle "9 × 3 = 27 spearmen" (kind name lower case).
    - **The selected squad** in Setup: a dashed white rectangle round its box.
    - Pointer positions outside the field are clamped to it for placing; Escape during a drag cancels it (no edit).
31. **Back to Setup on change**: `restart_runs` asks `army_run.changes(&setup)` with `setup_of(..)` *before* the
    `hold_runs` early return (the stage's own picture must follow a drag at once). When the setup changed: the job
    starts over from it, and if the stage was not in Setup, `time = 0` and playing stops. Renaming a squad, the
    video's length, bloom or exposure don't change the setup and leave the battle where it is.
32. **The battle job** (`run.rs`, the shape of `particle_job.rs`): `BattleJob::start(setup: Setup) -> BattleJob`,
    `follow(step: u32)`, `latest() -> Option<Arc<Battle>>`, `Drop` stops the thread (`stop` flag + unpark). The
    thread (named "battle", low priority like the particle thread) owns a `Battle`; each pass reads the target step;
    when the target is behind the battle it starts again with `Battle::new(&setup)`; it steps towards the target
    for at most 40 ms, then publishes `Arc::new(battle.clone())` if its step moved; when it is there it parks
    (`park_timeout(100 ms)`). `ArmyRun { setup: Option<Setup>, ids: Vec<ThingId>, start: Option<Arc<Battle>>,
    job: Option<BattleJob> }` lives on the `Studio` (`studio.army_run`): `start` is `Battle::new(&setup)` made on
    the UI thread when the setup changes (the Setup picture and the hit test use it); the job is made on the first
    frame that is not in Setup and dropped when the setup changes or another scene opens.
33. **Playing**: `tick` gets `_ if self.army() => self.army_next(self.time, dt)` beside Water's. `army_next`
    returns `time + dt`, held to at most the latest published step + 2 steps (so a slow battle plays slower and the
    window never waits). Play at the end of the video, Loop and Restart behave as for every scene (Loop goes back
    to 0, which is Setup for one frame and then plays again). The playhead's step is `round(time * 60)`; the stage
    asks the job for it every frame it is not in Setup.
34. **Which battle is drawn**: in Setup, `army_run.start`; otherwise the job's latest. When the latest is more than
    2 steps from the playhead's step, a pill in the middle of the field says "Working out the battle… 12 s" (the
    playhead's time, whole seconds).
35. **The status line** (`status.rs`, `fn status(studio: &Studio) -> String`), the counts from the setup (in
    Setup) or `battle.count(side)`:
    - either side has no squad: "Place squads on both sides to see a fight." (in Setup and after);
    - in Setup: "Setup. Blue 190, Red 99." then, in the muted colour, "Click for one fighter, drag for a squad." or,
      with a squad selected, "Selected: Blue spearmen, 27. Drag to move it."; past `SLOW_PAST` fighters it adds
      " This many may play slower than real time.";
    - playing: "Fighting. Blue 181, Red 72. 8 s." (whole seconds of battle time); paused: "Paused. Blue 181, Red
      72. 8 s.";
    - over: "Blue won." / "Red won." / "Nobody is left.";
    - the playhead at the video's end with no outcome yet: "The video ended before the fight was over. Make the
      video longer to see the end."
    The warning shows when `status::slow(setup)`: more fighters than `SLOW_FIGHTERS` or more squads than
    `SLOW_SQUADS` (part A: thinking costs squads times squads, so 6,000 squads of one take about 71 ms a step
    while 4,800 fighters in two blocks take about 1 ms). Both are set from what part A measured on Aedan's PC
    (`part-a-handover.md`); until then 4,800 fighters and 1,000 squads, marked as estimates.
36. **Overlays while not in Setup** (painted over the picture with egui, in style's Army colours): with Show what
    squads are doing on, each squad with fighters left gets a pill with `state.word()` at its middle, 11 field
    units above, text in the side's `lite`; when the battle has an outcome, a large pill in the field's middle:
    "Blue won" / "Red won" / "Nobody is left".
37. **The picture** (`picture.rs`): `ArmyPicture { renderer, texture, frame, drawn: Option<u64> }` made on demand
    from `studio.panels.inspector.render` (the egui wgpu `RenderState`), `share_programs(preview::shared_programs())`,
    redrawn only when the key (battle step, setup generation, pixel size, video size, bloom, exposure) changes, and
    `preview::redraw_when_built` honoured (the group view's pattern, `look_editor/group_view.rs`). Without a render
    state (tests), the field is painted plain `style::army::GROUND` and nothing else of the picture.
38. **Opening another scene** (`replace_scene`) and New reset `army_run` and `army_stage` (drops the job; the
    side, piece and Show what squads are doing switch stay as they were: they are the editor's).

## Things not to do

- Don't add a Side thing, a Field thing, a tool rail, edge handles for Wide/Deep, side colour settings or a moving
  camera.
- Don't let a squad be keyed, followed or varied; don't add orders or anything scripted.
- Don't port the sketch's Example, Clear or Remove buttons or its 900-fighter limit. Never refuse a setup's size.
- Don't draw text or the placing aids into the `Frame`: the video (later) shows only the battle.
- Don't make `Battle` or the job read the `Scene`: the worker gets a `Setup` and nothing else.
- Don't step the battle on the UI thread past step 0.
- Don't merge, base on or build from draft PRs #255 and #256.
- Don't push the stub crate. Don't change part A's interface; tell part A's thread if something in it is missing.

---

## File structure

| File | Change | What it holds |
| --- | --- | --- |
| `crates/bpe-core/src/sim.rs` | modify | `SimKind::Army`, `a_scene()` |
| `crates/bpe-core/src/ids.rs` | modify | `SlotId::Battle`, `SlotId::Squad`, `ARMY_ORDER`, `in_sim`, `shown_in` |
| `crates/bpe-core/src/edit.rs` | modify | `WrongScene` wording; a test for Army |
| `crates/bpe-core/src/scene.rs`, `save.rs`, `rules/tests.rs` | modify | format 14 |
| `crates/bpe-core/src/settings.rs` | modify | sections Battle, Squad |
| `crates/bpe-army/` | stub, then part A's | Task 0 only; dropped before the PR |
| `crates/bpe-kit/Cargo.toml` | modify | `bpe-army` (dev: with `test-setups`) |
| `crates/bpe-kit/src/things/army/mod.rs` | create | `SQUAD`, `SquadKind`, `NEW_NAME`, `new_army_scene`, `squad_name`, `add_squad`, `register` |
| `crates/bpe-kit/src/things/army/field.rs` | create | `SCALE`, `to_field`, `to_world`, `fit` |
| `crates/bpe-kit/src/things/army/setup.rs` | create | `setup_of` |
| `crates/bpe-kit/src/things/army/look.rs` | create | the colours and sizes of decision 13 |
| `crates/bpe-kit/src/things/army/draw.rs` | create | `army_frame` and its parts |
| `crates/bpe-kit/src/modules/army/mod.rs` | create | `BattleCard`, `SquadCard`, `ArmySide`, `ArmyKind`, `register` |
| `crates/bpe-kit/src/things/mod.rs`, `modules/mod.rs`, `lib.rs`, `things/scene/mod.rs`, `things/camera/mod.rs` | modify | registration, root cards, camera hidden, section test |
| `crates/bpe-kit/tests/full_size_look.rs` | modify | `army_pictures` |
| `crates/bpe-sound/src/offline.rs` | modify | `has_sound` |
| `crates/bpe-cli/src/lib.rs`, `arranged.rs`, `main.rs` | modify | `NO_ARMY_EXPORT`, `check_exportable` |
| `crates/bpe-studio/Cargo.toml` | modify | `bpe-army` |
| `crates/bpe-studio/src/style/army.rs` (+ `style/mod.rs`, `style/chooser.rs`) | create/modify | stage and chooser colours |
| `crates/bpe-studio/src/army_mode/mod.rs` | create | `ArmyStage`, `NO_ARMY_*` sentences, `Studio::army_setup`, `army_next`, `keep_out_of_grade` |
| `crates/bpe-studio/src/army_mode/field_view.rs` | create | `FieldView` |
| `crates/bpe-studio/src/army_mode/stage.rs` | create | `stage(ui, studio)`, the strip, overlays |
| `crates/bpe-studio/src/army_mode/placing.rs` | create | press, drag, ghost, hit test, selection box |
| `crates/bpe-studio/src/army_mode/status.rs` | create | `status`, `SLOW_PAST` |
| `crates/bpe-studio/src/army_mode/run.rs` | create | `ArmyRun`, `BattleJob` |
| `crates/bpe-studio/src/army_mode/picture.rs` | create | `ArmyPicture` |
| `crates/bpe-studio/src/army_mode/tests.rs` | create | stage kittests |
| `crates/bpe-studio/src/app/army_tests.rs` | create | the app holding an Army scene |
| `crates/bpe-studio/src/app/{mod,files,panels,playing,runs,actions}.rs`, `drops.rs`, `transport.rs`, `timeline/mod.rs`, `grade_mode/mod.rs`, `video_mode/{scenes,files}.rs`, `inspector/{mod,placement,slots,edits}.rs`, `tree.rs`, `water_mode/chooser.rs`, `lib.rs`/`main.rs` (module list) | modify | decisions 18 to 38 |
| `docs/notes/army.md` | modify (part A creates it) | "Part B: Army scenes in the editor (as built)" |
| `CLAUDE.md`, `docs/notes/engine.md`, `docs/notes/water.md` | modify | format 14 only |

---

## Tasks

Run tests with `CARGO_INCREMENTAL=0` and `--test-threads=2`. Commit after each task (messages start "Army part B:").

### Task 0: The shared documents, and a stub engine to build on

**Files:** `docs/superpowers/specs/2026-12-01-army-first-build-design.md`, `docs/superpowers/plans/army-mode/
part-a-engine.md`, `docs/superpowers/plans/army-mode/sketch-sim.js` (copied unchanged from the project files, as
part A copies them), this plan; `Cargo.toml`, `crates/bpe-army/` (stub).

The stub is the branch's **first** commit, so Task 8 drops it with one `git rebase --onto origin/main <stub>`.

- [ ] **Step 1:** A stub `crates/bpe-army` with exactly part A's public interface (its "The public interface"
  block, including `setups` behind `test-setups` with the names `example` and `spears_riders`). Inside: kinds'
  values from the design's table, `Setup::mended` clamping as part A says (x 8..262, y 8..472, wide 1..100, deep
  1..50), `Battle::new` laying fighters out with the sketch's `faceSetup` and `slot` (facing towards the nearest
  enemy squad, else `UP` for Blue and `DOWN` for Red), `step` adding 1 to the step only, `count` the living,
  `outcome` `None`, `hash` 0, every squad `Ready`. `cargo build -p bpe-army` passes. Commit alone: "STUB: drop
  before merge (part A's bpe-army interface, no battle)". Never push it.
- [ ] **Step 2:** Commit the three copies and this plan: "Army part B: the plan (and the shared design, part A's
  plan and the sketch's rules)".

### Task 1: The Army scene kind in the core

**Files:** `crates/bpe-core/src/{sim,ids,edit,resolve,scene,save,settings}.rs`, `rules/tests.rs`.

**Produces:** `SimKind::Army`, `SimKind::a_scene`, `SlotId::Battle`, `SlotId::Squad`, `SlotId::ARMY_ORDER`,
`Scene::FORMAT == 14`.

- [ ] **Step 1: Failing tests.**
  - `sim.rs` `a_scene_is_balls_unless_it_says_water` grows: `SimKind::ALL.map(SimKind::name) == ["Balls",
    "Water", "Army"]` and `SimKind::Army.a_scene() == "an Army scene"`.
  - `ids.rs` `army_slots_are_army_only`: `Battle` and `Squad` are `in_sim(Army)` and not in Balls or Water;
    `Look`, `Shader`, `Grade` are not `in_sim(Army)`; `shown_in(Army) == [Battle, Squad]`; both are
    `in_card_list`. `every_slot_belongs_to_a_scene_kind_and_shows_once` passes over `SimKind::ALL` with Army.
  - `save.rs`: an Army scene saves `sim: Army` and loads back equal; `format: 14` is written; 12 and 13 still open.
  - `resolve.rs` `an_army_scene_leaves_out_a_ball_thing` (beside the Water one): a hand-made Army scene holding
    the test kit's ball thing resolves without it and lists a problem for it.
  - `edit.rs` `an_army_scene_refuses_ball_things`: on `Scene { sim: Army, .. }` adding the test kit's ball kind is
    `EditError::WrongScene`, and its message is `An Army scene can't have a "…"`; a Water scene's message still
    starts "A Water scene".
- [ ] **Step 2:** `cargo test -p bpe-core sim ids save edit` fails as expected.
- [ ] **Step 3:** Implement decisions 1 to 4. Update the pinned numbers in `save.rs`, `rules/tests.rs` and the
  `sound_and_mixer_slots_are_last_and_hidden` test (24 slots; `Main` at 21; the `skip` index moves to the first
  slot after the Balls ones as before).
- [ ] **Step 4:** `cargo test -p bpe-core` passes (it is quick). Commit.

### Task 2: The Squad thing, the Battle and Squad cards, a new Army scene

**Files:** `crates/bpe-kit/Cargo.toml`, `src/things/army/{mod,field}.rs`, `src/modules/army/mod.rs`,
`src/things/mod.rs`, `src/modules/mod.rs`, `src/lib.rs`, `src/things/scene/mod.rs`, `src/things/camera/mod.rs`,
`crates/bpe-sound/src/offline.rs`.

**Consumes:** Task 1. `bpe_army::{Side, Kind, Kind::values, MAX_WIDE, MAX_DEEP, UP, DOWN}`.

**Produces:** `things::army::{SQUAD, KINDS, NEW_NAME, new_army_scene, squad_name, add_squad, field::{SCALE,
to_field, to_world, fit}}`, `modules::army::{BATTLE, SQUAD_CARD, BattleCard, SquadCard, ArmySide, ArmyKind}`.

- [ ] **Step 1: Failing tests** (`things/army/mod.rs` tests):
  - `a_new_army_scene_is_settings_and_a_camera`: things are the root and the camera; the root has a Battle card
    and no Mixer (`ensure_mixer` leaves it alone); `sim == Army`; resolved duration 60; resolved problems empty;
    name "Battle" for an empty name, the trimmed name otherwise.
  - `an_army_scene_offers_squads_and_folders_only`: `in_sim(Army)` over every registered kind is exactly scene,
    camera, folder, `army_squad`; `add_thing` of "balls" fails with `WrongScene`; `army_squad` in a Balls scene
    fails too.
  - `the_root_shows_video_picture_and_battle`: `root_cards(Army) == ["Video", "Picture"]`; every Camera setting is
    not `offered` in Army; the Battle card's defaults are Luck 1, can run away false.
  - `the_cards_never_key_follow_or_vary`: every def of `BattleCard` and `SquadCard` has `flags.keyframe ==
    false`, `flags.pulse == false`, and the module kinds' `vary` gives `None`; Wide's range is `(1, MAX_WIDE)`
    and Deep's `(1, MAX_DEEP)`.
  - `a_squad_is_named_and_fitted`: `squad_name(Red, Riders) == "Red riders"`; `add_squad(Blue, Spearmen, 9, 3,
    world(0, 0))` names it "Blue spearmen", its card reads side Blue, kind Spearmen, 9, 3; a second is "Blue
    spearmen 2" (whatever `free_name` gives); adding at the world's top-left corner stores a position whose field
    place is `fit(..)` of it (inside the field by the half extents).
  - `fit_keeps_the_block_on_the_field` (`field.rs`): a 1 × 1 spearman at (0, 0) goes to (2.2, 2.2); 9 × 3 at
    (270, 480) goes to (247.0, 472.6) (half extents 4 × 5.2 + 2.2 = 23.0 and 1 × 5.2 + 2.2 = 7.4); 100 × 50 riders
    at (3, 470) go to (135, 268.65) (too wide: the middle across); Wide 0 is taken as 1; `to_world(to_field(p)) == p`.
  - `bpe-sound` `offline.rs`: `has_sound` is false for an Army scene (one assert added to the Water test there).
- [ ] **Step 2:** `cargo test -p bpe-kit --lib army` fails.
- [ ] **Step 3:** Implement decisions 5 to 11 and 16. Register in `registry()` after Water. Extend
  `a_water_section_is_no_ball_settings_group` (lib.rs) to leave out `things::army::KINDS` and the Army cards.
- [ ] **Step 4:** `cargo test -p bpe-kit --lib army scene camera section` and `cargo test -p bpe-sound --lib
  offline` pass; `cargo test -p bpe-kit --test restarts` still passes (it walks Balls kinds only). Commit.

### Task 3: The renderer refuses an Army scene

**Files:** `crates/bpe-cli/src/{lib,arranged,main}.rs`.

- [ ] **Step 1: Failing test** (`lib.rs` tests) `an_army_scene_is_refused_in_plain_words`:
  `check_exportable(&new_army_scene(..))` is an error whose `to_string()` is exactly `NO_ARMY_EXPORT`;
  `check_exportable(&new_studio_scene(..))` is `Ok`.
- [ ] **Step 2:** Implement decision 17. **Step 3:** `cargo test -p bpe-cli --lib army` passes. Commit.

### Task 4: The editor holds an Army scene

**Files:** `crates/bpe-studio/Cargo.toml`, `src/army_mode/mod.rs` (the sentences, `ArmyStage` with `side`,
`kind`, `show_doing`, an empty `stage` that paints the ground and the strip), `src/style/army.rs`, the app,
chooser, toolbar, video, drops, inspector, tree and timeline files of decisions 18 to 26, `src/app/army_tests.rs`.

**Produces:** `Studio::army()`, `Studio::balls()`, `Studio::army_setup()`, `Studio::keep_out_of_grade()`,
`army_mode::{NO_ARMY_GRADE, NO_ARMY_VIDEO, NO_ARMY_DROPS}`, `bpe_cli::NO_ARMY_EXPORT` used for Export's hover,
`Centre::Army`, `Studio::headless_army()` (test constructor, an Army scene with no squads).

- [ ] **Step 1: Failing tests** (`app/army_tests.rs`, the harness of `app/water_tests.rs`):
  - `an_army_scene_starts_no_ball_jobs_and_keeps_no_mixer` (as Water's).
  - `an_army_scenes_toolbar_says_so_and_greys_export_and_grade`: "Army scene" and "Show what squads are doing"
    are there; "Export video…" and "Grade" are disabled; "Build" and "Video" are not; in Video mode Export is
    enabled. A Balls scene has neither label and nothing greyed.
  - `grade_mode_is_left_with_a_sentence`: an Army studio put in `EditorMode::Grade` is back in Build after one
    frame, with `NO_ARMY_GRADE` as the status.
  - `an_army_scene_has_no_lights_tab_no_mixer_tab_and_no_rules_view` (as Water's): `bottom_view()` is Timeline,
    no Lights/Mixer/Things tab labels, the transport has no Rules or Timeline buttons.
  - `an_army_scene_stays_out_of_videos`: `video_mode::scenes::keep(army)` is `None` with `NO_ARMY_VIDEO`;
    `new_video()` from an Army scene starts an empty video with that status.
  - `a_picture_song_or_font_dropped_on_an_army_scene_is_let_go_with_a_sentence` (Water's test's three files).
  - `pasting_ball_things_into_an_army_scene_says_why_not`: the status says "don't go in an Army scene".
  - `the_chooser_creates_an_army_scene` (`water_mode/chooser.rs` tests): the Army tile is there; clicking it then
    "Create Army scene" gives `NewScene { sim: Army, name: "Battle", .. }`; the app opens it with the status
    starting "Started a new Army scene."
  - `the_inspector_shows_only_what_an_army_scene_has` (inspector tests): with a squad selected, Position shows,
    Rotation and Attach don't, the Squad card has no "Remove card", its Wide setting's menu has "Create Keyframe"
    disabled; with the root selected, the cards are Video, Picture and Battle (no Sound, World, Background).
  - `a_squad_added_from_the_tree_is_named_and_placed`: `place_added` on a new `army_squad` in an Army scene gives
    "Blue spearmen" at world (0, 0).
- [ ] **Step 2:** `cargo test -p bpe-studio --lib army chooser` fails.
- [ ] **Step 3:** Implement decisions 18 to 26 and 38 (with a stage that shows only the ground and the strip).
- [ ] **Step 4:** The new tests pass, and so do `cargo test -p bpe-studio --lib water_tests chooser
  no_panel_names_its_own_colour` (the Water branches it touched). Commit.

### Task 5: Placing, selecting and moving squads on the stage

**Files:** `src/army_mode/{stage,field_view,placing,status}.rs`, `src/army_mode/tests.rs`,
`crates/bpe-kit/src/things/army/setup.rs`, `src/army_mode/run.rs` (the `ArmyRun` setup half: `setup`, `ids`,
`start`), `src/app/runs.rs` (calls it from `restart_runs`).

**Consumes:** `add_squad`, `fit`, `to_field`, `to_world` (Task 2); `bpe_army::{Setup, Battle::new, fighters,
Fighter::{x, y, squad}}`.

**Produces:** `things::army::setup_of(scene, resolved) -> Option<(Setup, Vec<ThingId>)>`; `army_mode::stage(ui,
studio)`; `army_mode::status::status(studio) -> String`; `ArmyRun::changes(&mut self, setup: Option<&Setup>) ->
bool`, `ArmyRun::set(&mut self, setup: Option<(Setup, Vec<ThingId>)>)`, `ArmyRun::squad_at(field: Vec2) ->
Option<ThingId>`, `ArmyRun::bounds(id) -> Option<Rect>` (field units).

- [ ] **Step 1: Failing tests.**
  - kit `setup.rs` `a_scene_becomes_the_engines_setup`: two squads (Blue 9 × 3 spearmen near the bottom, Red 3 × 3
    riders near the top), Luck 7, can run away on: `setup_of` gives exactly those two `SquadSetup`s in tree order
    with field places `fit(to_field(position))`, `luck == 7`, `can_run_away`; the ids match; a disabled squad and
    a squad in a disabled folder are left out; a Balls scene gives `None`.
  - stage tests (`army_mode/tests.rs`, the harness of `water_mode/tests.rs` at 540 × 1000 with the strip, using
    `Studio::headless_army()`):
    `a_click_drops_one_fighter` (click the field's middle: one squad, 1 × 1, Blue spearmen, at world ≈ (0, 0),
    selected, one undo step); `a_drag_lays_out_a_squad` (pick Red and Archers, drag 60 × 13 field units: one squad
    `round(60 / 6.4) = 9` wide and `round(13 / 6.4) = 2` deep, centred on the drag's middle, named "Red archers";
    while held the pill reads "9 × 2 = 18 archers"); `dragging_a_squad_moves_it` (drag from a squad's middle by
    (20, -30) field units: same squad, moved by that, one undo step, selected); `a_squad_dragged_off_the_field_is_fitted`
    (drag a 9 × 3 squad past the bottom-right corner: its field place is `fit` of the corner);
    `a_click_on_empty_field_clears_the_selection`; `undo_takes_a_placed_squad_away` (Ctrl+Z after a drop: no squad);
    `nothing_is_placed_while_a_battle_shows` (time 1.0: a click adds nothing);
    `the_status_line_counts_each_side` ("Place squads on both sides to see a fight." with no squads and with Blue
    only; "Setup. Blue 27, Red 9." with both).
  - app test `delete_removes_the_selected_squad` (`app/army_tests.rs`, the full left panel with the tree and the
    stage): select a squad by clicking it on the stage, press Delete: it is gone; Ctrl+Z brings it back.
- [ ] **Step 2:** The tests fail. **Step 3:** Implement decisions 12, 27 to 30, 35 (Setup lines) and the Setup half
  of 31. **Step 4:** `cargo test -p bpe-kit --lib army` and `cargo test -p bpe-studio --lib army` pass. Commit.

### Task 6: The battle drawn into a frame

**Files:** `crates/bpe-kit/src/things/army/{look,draw}.rs`.

**Consumes:** `bpe_army::{Battle, Fighter, Arrow, Fallen, Side, Kind}`; `bpe_gfx::{Frame, Particle}` and its shape
numbers; `crate::paint::background_gpu`.

**Produces:** `things::army::draw::army_frame(resolved: &Resolved, battle: &Battle, frame: &mut Frame)`,
`things::army::look::{SIDES, SideLook, GROUND_TOP, GROUND_BOTTOM}` (sRGB `[u8; 4]` constants the editor's style
reads too).

- [ ] **Step 1: Failing tests** (`draw.rs` tests; `Arrow` and `Fallen` have only public fields, so they are built
  directly):
  - `a_setup_draws_its_fighters_and_nothing_else_moves`: 9 × 3 Blue spearmen and 3 × 3 Red riders at step 0:
    `frame.particles.len() == 16 + 36 shadows + 27 * 3 + 9 * 4`; the frame is 1080 × 1920 with zoom 1; every
    sprite place is finite.
  - `a_wide_video_fits_the_field`: Video 1920 × 1080: the camera zoom is `1080 / 1920` and the field's corners
    land inside the picture.
  - `an_arrow_rises_and_lands`: `arrow_marks(arrow, step)` at the shot, halfway and the landing: the arrow sprite
    is at `from`, highest (y smallest, by `0.45 * 20 * 4`) halfway, and at `to`; the shadow stays on the line.
  - `the_fallen_fade_over_twenty_seconds`: alpha 0.8 at its step, 0.4 ten seconds later, not drawn at 20 s.
  - `the_ground_runs_top_to_bottom`: the frame's background ends are the two ground colours, linear.
- [ ] **Step 2:** The tests fail. **Step 3:** Implement decisions 13 to 15 (`arrow_marks` and `fallen_mark` are
  `pub(crate)` helpers that `army_frame` calls). **Step 4:** `cargo test -p bpe-kit --lib army` passes. Commit.

### Task 7: Play, Pause, Back to setup and the playhead

**Files:** `src/army_mode/{run,picture,stage,status,mod}.rs`, `src/app/{runs,playing,files,mod}.rs`,
`src/army_mode/tests.rs`, `src/app/army_tests.rs`.

**Consumes:** `setup_of`, `army_frame` (Tasks 5, 6); `bpe_army::{Battle::new, run_to, step, step_no, time,
count, outcome, squads, Squad::{middle, alive, state, side}, SquadState::word, Outcome, STEPS_PER_SECOND}`.

**Produces:** `army_mode::run::BattleJob::{start, follow, latest}`, `Studio::army_next(time, dt) -> f64`.

- [ ] **Step 1: Failing tests.**
  - `run.rs` `the_job_replays_the_same_battle_backwards_and_forwards`: a job on `setups::get("spears_riders")`
    followed to step 300, then 120, then 300 again: each wait (as `particle_job`'s `wait_for`) gets a battle at
    exactly that step, and the two at 300 have the same `hash()` as `Battle::new` stepped 300 times on this thread.
  - `run.rs` `a_dropped_job_stops_its_thread` (the thread's `JoinHandle` is finished within 1 s of the drop; keep
    the handle in the job for this).
  - app `play_runs_the_battle_and_back_to_setup_returns`: an Army studio with Blue and Red squads; Play (the
    transport's button) makes `playing` true; setting `time` to 2 s and waiting for the job gives a status
    starting "Fighting." with "2 s."; Pause gives "Paused."; "Back to setup" (the stage's button) gives time 0,
    not playing, the status starting "Setup.", and the button is gone.
  - app `an_edit_during_a_battle_goes_back_to_setup`: at time 3 s, paused, set the Red squad's Wide in its card and
    record the edit: time is 0, not playing, the new setup is the one drawn (`army_run.start`'s squad count), and
    the job (when made again) starts from it. Renaming the squad instead leaves time at 3 s.
  - app `army_next_waits_for_a_slow_battle`: with the job's latest at step 60, `army_next(1.0, 0.5)` is at most
    `62 / 60`; with no job yet it is `time` itself.
  - app `the_video_ending_says_the_fight_was_not_over`: time = the video's length, no outcome: the status is the
    "ended before the fight was over" sentence.
  - app `opening_another_scene_stops_the_battle`: an Army studio at time 2 s with its job, then a Balls scene
    opened (`replace_scene`): `army_run.job` is `None` and the Balls jobs exist again.
  - stage `show_what_squads_are_doing_writes_their_words` (with the switch on, at 2 s, a label with one of the
    squads' `state.word()` is in the tree; off, none is) and `the_winner_is_named` (a battle stepped until it has
    an outcome: the "won" or "Nobody is left" pill shows).
- [ ] **Step 2:** The tests fail. **Step 3:** Implement decisions 31 to 37 (`ArmyPicture` draws only when a render
  state exists). **Step 4:** `cargo test -p bpe-studio --lib army` passes. Commit.
- With the stub, battles don't move and never end: write the tests against part A's behaviour (an outcome is
  reached in `spears_riders` within 150 s) and let the ones that need movement fail until Task 8, noting which.

### Task 8: The real engine

- [ ] **Step 1:** When part A's thread says it has merged: `git fetch origin main`, read
  `/mnt/project-files/ballphysics/army-mode/part-a-handover.md` (the interface as built, the speed on Aedan's PC,
  anything that differs from part A's plan).
- [ ] **Step 2:** Back up the branch (`git bundle create /mnt/project-files/ballphysics/army-mode/
  part-b-backup.bundle HEAD`), then drop the stub: `git rebase --onto origin/main <stub commit>` (the stub is the
  first commit, so everything after it is replayed on main). Where the three shared document copies conflict,
  take main's (during a rebase that is `git checkout --ours`; check with `git diff origin/main -- <file>` that they
  end up identical to main's).
- [ ] **Step 3:** Fix anything the interface as built changed. Set `SLOW_PAST` from the handover's PC numbers
  (the largest fighter count at 1x real time or more), with a comment saying where it came from.
- [ ] **Step 4:** `cargo test -p bpe-kit --lib army`, `cargo test -p bpe-studio --lib army`, `cargo test -p
  bpe-cli --lib army` all pass, including the Task 7 tests that waited for movement. Commit.

### Task 9: One Army scene at full size

**Files:** `crates/bpe-kit/Cargo.toml` (dev-dependency `bpe-army` with `test-setups`),
`crates/bpe-kit/tests/full_size_look.rs`.

- [ ] **Step 1:** `army_pictures(gpu, only, out)` beside `water_pictures`, named "army": the `example` setup
  (`setups::get("example")`) placed into `new_army_scene` with `add_squad` at each squad's world place, its setup
  from `setup_of`, a `Battle` run to 0 s, 8 s and 20 s, each drawn with `army_frame` at 1080 × 1920 and saved
  with `save_all` (full PNG, quarter crops) and on the contact sheet.
- [ ] **Step 2:** `LOOK_OUT=/tmp/claude-0/look LOOK_ONLY=army cargo test --release -p bpe-kit --test full_size_look
  -- --ignored --nocapture`. Open the three pictures and their crops. Look for: marks that are jagged or blurred at
  1:1, spear and bow lines on the wrong side of the facing, shadows on top of bodies, patches with hard edges,
  arrows that float off their line, the fallen too strong or popping, banding in the grass. Fix and look again.
- [ ] **Step 3:** Commit.

### Task 10: Notes, checks, review, pull request, merge

- [ ] **Step 1:** `docs/notes/army.md` (part A made it): add "Part B: Army scenes in the editor (as built)": the
  scene kind's places (as Water part 1's list), the cards, `setup_of`, the drawing, the stage and the job, the
  sentences, `SLOW_PAST`, what is greyed, and what the next step (Mind) picks up. `CLAUDE.md`: only the format line
  (14). Add "As built" to this plan.
- [ ] **Step 2:** `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`; the focused test runs
  of Tasks 1 to 8 once more; `cargo test -p bpe-core`.
- [ ] **Step 3:** One review of the whole branch against the design, this plan's Review focus and decisions 27 to
  37 (look hardest at the job's thread: a stale battle drawn after an edit, a thread that outlives its scene, the
  UI thread waiting on the worker). Fix what it finds.
- [ ] **Step 4:** Push once; open the pull request as a draft (attribution lines first; the design, this plan,
  the speed limit used, and what Aedan can now do in plain words); assign and request review; subscribe to its
  activity. When every check is green, mark it ready and merge it. Message the coordinator; tell Aedan in plain
  words that Army scenes are ready to try and are installed when he asks in the project chat. Save to project
  memory (`army-basic-first`).

---

## As built

Built as planned, with these differences (each found while building, none changes what Aedan sees except where
said):

- **The lead** (decisions 33 and 34): the playhead runs at most `LEAD` = 6 steps (a tenth of a second) past the
  last battle the thread has shown, not 2, so an ordinary battle never stutters on a slow frame; the "Working out
  the battle…" pill shows past the same lead.
- **Squads are fitted on every edit** (Review focus 3): `things::army::fit_squads` moves every squad in so its whole
  block is on the field, and `Studio::record_frame` runs it on each recorded edit of an Army scene (Wide or Deep
  typed, a Position typed past the edge, a paste). So a squad is never kept at a place the battle doesn't show,
  rather than only being fitted when the setup is made.
- **The strip** (decision 28): the buttons wrap onto more rows only when the stage is narrow; what is happening sits
  on one line of its own under them, cut short rather than wrapped, so a longer sentence never moves the field.
- **No Grade card in an Army scene's settings** (decision 21): the inspector's Grade summary is left out there too,
  not only Grade mode.
- **The chooser's picture** (decision 19) reuses the stage's colours (`style::army`), not new ones in
  `style/chooser.rs`.
- **The fit keeps a middle 8 from each edge** (decision 11): the engine's `Setup::mended` holds every squad's middle
  at least 8 field units in, so `fit` clamps to `max(hx, 8)` and `max(hy, 8)` too (`field::EDGE`); otherwise a lone
  fighter or a one-rank line placed at an edge was kept up to 6 field units from where the battle shows it.
- **From the review**: the playhead asks the thread for the very step it lands on (`army_mode::next_time`, never
  past the video's end or the lead), since a step asked for and then taken back sent the thread back to the start
  of the battle; step 0 always shows the start; the thread copies a battle before taking the lock; the squads'
  boxes are made once a setup; a move let go with Escape leaves no undo step; D in an Army scene never shows Grade
  for a frame; an opened file's squads are fitted; the working note shows when the battle shown is more than the
  lead away either way (after going back too). The slow warning's numbers come from part A's cloud measurements
  (15,000 fighters or 2,500 squads).
- **Tests that needed the real engine**: with the stub, `army_mode::tests::the_winner_is_named` failed (the stub
  never ends a battle); every other test passed on the stub and ran again on part A's engine (Task 8).
