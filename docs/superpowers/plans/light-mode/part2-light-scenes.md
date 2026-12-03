# Light mode part 2: Light scenes open (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A fifth scene kind, Light: chosen in the New scene chooser, edited on a Light stage laid out as Water's (tree,
rail, options strip, inspector, timeline), with Light things and their cards as data, the light engine's picture live
under the pieces' helper outlines (Draft while something changes, then gathering light until Clean when still), and a
Preview switch that hides every helper.

**Architecture:** `bpe-core` learns `SimKind::Light` and six card slots. `bpe-kit` gets the Light things (Light, Piece,
Volume) and cards (`modules::light_table`) and `LightSetup`, which turns a scene into a `bpe_light::LightScene` (pixels
to metres, the list order kept). `bpe-light` gains one host-only method that copies its picture into a texture.
`bpe-studio` gets `light_mode/`: a worker thread that owns a `LightEngine` on the window's card and draws passes until
clean, the stage (Water's view, zoom, pan and rail, with Light's own tools and helpers), and the plumbing every new
scene kind needs (as Sand S2 did, `docs/superpowers/plans/sand-mode/s2-editor.md` Task 7).

**Tech Stack:** Rust (toolchain pinned), wgpu, egui 0.37 + egui_kittest, `bpe-light` (part 1 and the speed part).

**Spec:** `docs/superpowers/specs/2026-11-26-light-mode-design.md` (sections 1, 2, 6, 8, 9; part 2 under "Parts").
Engine interface and its limits: `docs/notes/light.md` ("The interface part 2 uses", "What part 2 takes, and what is
left", "Speed part (as built)"). Hand-over: `/mnt/project-files/ballphysics/light-mode/part-2-handover.md`.

## Global Constraints

- Balls, Water, Army and Sand scenes do not change: every golden and pinned picture stays as it is.
- `bpe-light`'s shaders are not touched (its pictures stay exactly part 1's and the speed part's).
- Scene file format goes from 15 to **16** (`Scene::FORMAT`); `OLDEST_FORMAT` stays 12.
- A Light scene has no sound, no Follow, no Vary, no Effects, no Grade, no export and no video yet: each refuses in plain
  words ("Light scenes can't ... yet. That comes in a later update.").
- No setting on a Light card takes keyframes or pulses in part 2 (poses and keyframes come in part 4).
- The editor's colours come only from `style/` (a test checks). Controls are named for kittest; no `ComboBox`.
- Engine work on the window's card runs off the UI thread; the UI never waits on a pass.
- Plain words in everything the editor says; no command-line instructions to Aedan.
- `cargo fmt --all` (width 120); `cargo clippy --workspace --all-targets -- -D warnings`.
- New picture tests use `bpe_gfx::test_device()`.
- Commits end with the session's attribution lines; no model names in code, commits or the PR.

## Decisions (every call this plan makes)

1. **Light only.** `SimKind::Light` is appended after `Sand` (`name` "Light", `a_scene` "a Light scene"). Slow light
   (`SimKind::SlowLight`, its tile) is part 6. The chooser gets a fifth tile; the kind tiles narrow to 180 wide so five
   fit (`WIDTH = 5 * 180 + 4 * 12`), six will fit later.
2. **Slots**, appended after `SandColour` so no slot's place moves: `Table` ("Table"), `LightAir` ("Air"), `Engine`
   ("Engine"), `Source` ("Source"), `Spectrum` ("Spectrum"), `Medium` ("Medium"). `Form` ("Shape") becomes in_sim for
   Water, Sand and Light; `Material` for Water and Light. `Look`, `Shader`, `Grade`, `Moves` stay as they are (the Look
   card is part 3, Moves part 4, Effects and Grade part 5). `LIGHT_ORDER = [Table, LightAir, Engine, Source, Spectrum,
   Form, Material, Medium]`.
3. **Things** (`bpe_kit::things::light_table`): `light_source` "Light" (cards Source, Spectrum), `light_piece` "Piece"
   (Shape, Material), `light_volume` "Volume" (Shape, Medium). Family "Light table"; icons: Light the lamp, Piece the
   shape, Volume the specks. No settings of their own; in_sim only Light. Rig (part 4) and Sensor (part 10) later.
4. **Units.** A Light thing's place is its `transform.position` in pixels of the 1080 x 1920 screen (origin at the
   middle, y down, `bpe_kit::modules::water::SCREEN`), and its turn `transform.rotation` (radians, clockwise on screen),
   as every Water and Sand thing; Placement shows Position and Rotation and nothing else. Lengths on cards are pixels
   too. The engine's table is 1 m tall: `PX_PER_M = 1920`, metres = `(x, -y) / 1920`, the engine's angle =
   `-rotation`. The table is the whole screen (0.5625 x 1 m). The Table card's Size (metres, for Slow light's timing)
   comes with part 6, where it matters: geometric optics is the same at any scale, and haze per metre is then read on
   a 1 m table.
5. **Cards** (`bpe_kit::modules::light_table`, ids `light.table`, `light.air`, `light.engine`, `light.source`,
   `light.spectrum`, `light.shape`, `light.material`, `light.medium`). Sections (new, appended to `SECTION_ORDER`, none a
   ball group): "Walls", "Haze", "Paths", "Source", "Light colour", "Outline", "Made of", "Smoke patch" (not "Smoke": the Particles smoke look groups under that).
   - `TableCard { left, right, top, bottom: WallKind }`, default all `Black`. `WallKind { Open, Black, White, Mirror }`;
     White is `Wall::White { albedo: 0.8, glow: 1.0 }`, Mirror `Wall::Mirror`.
   - `LightAirCard { haze: f32 = 1.0 "Haze" range(0, 20) span(0, 4) "/m"; thinning: f32 = 0.05 "Thins beams"
     range(0, 5) span(0, 1) "/m" }`.
   - `EngineCard { bounces: u32 = 64 "Bounces" range(1, 512); scatter: u32 = 2 "Scatter bounces" range(0, 8);
     split: f32 = 1.0 "Colour split" range(0, 5) span(0, 3) "×" }`.
   - `SourceCard { kind: SourceKind = WhiteBeam "Type"; width: f32 = 38 "Width" px range(0.5, 4000) span(1, 400) when
     "kind!=lamp"; soft: f32 = 0.05 "Soft edges" range(0, 1) when "kind=white_beam"; size: f32 = 8 "Size" px
     range(0, 400) span(0, 100) when "kind=lamp" (a disc of that diameter; 0 a point); brightness: f32 "Brightness"
     range(0, 1000) span(0, 10) }`. `SourceKind { WhiteBeam, Laser, Lamp }`. Brightness's default is set in Task 4
     (decision 11). A light shines along its turn's +x (to the right at 0°).
   - `SpectrumCard { colour: LightColour = Daylight "Colour"; nm: f32 = 532 "Wavelength" "nm" range(380, 780) when
     "colour=line"; kelvin: f32 = 3200 "Temperature" "K" range(1000, 15000) span(1000, 12000) when "colour=glow" }`.
     `LightColour { Daylight, Line, Glow }` becomes `Spectrum::Daylight`, `Lines(vec![nm])`, `Blackbody(kelvin)`.
   - `ShapeCard { form: PieceForm = Prism "Shape"; size: f32 = 260 "Size" px range(1, 4000) span(4, 1000) when
     "form!=block"; width: f32 = 300 "Width" px when "form=block"; height: f32 = 200 "Height" px when "form=block";
     thickness: f32 = 60 "Thickness" px range(1, 2000) span(1, 400) when "form=lens" }`. `PieceForm { Prism, Block, Ball,
     Lens, Line }`: Prism an equilateral triangle of side `size`, its middle at the place, a corner up
     (`Outline::regular(3, side / √3, π/2)`); Block a `width` x `height` rectangle; Ball a circle of diameter `size`;
     Lens `Outline::biconvex(size, thickness.min(0.9 * size))` (across = `size`, along y); Line an open line `size`
     long along x.
   - `MaterialCard { kind: LightMaterial = CrownGlass "Material"; index: f32 = 1.5 "Bends" range(1, 4) span(1, 3) when
     "kind=custom_glass"; abbe: f32 = 40 "Abbe number" range(5, 100) when "kind=custom_glass" }`. `LightMaterial {
     CrownGlass, FlintGlass, Water, Air, CustomGlass, Mirror, Black, White }` becomes `Glass { Crown | Flint | Water |
     Air | Custom { index, abbe } , glow_inside: 0 }`, `Mirror(Silver)`, `Black`, `White { albedo: 0.8, glow: 1.0 }`.
     Frosted and coloured glass, the material list and the rest of section 3 are part 3.
   - `MediumCard { density: f32 = 8 "Thickness" "/m" range(0, 200) span(0, 40); shows: f32 = 3 "Shows light" "/m"
     range(0, 50) span(0, 10) }` becomes `Material::Smoke { density, visibility: shows }`.
   - No setting is `keyframe` or `pulse`.
6. **`LightSetup`** (`things/light_table/setup.rs`) reads the scene at time 0 (nothing moves in part 2): the room from
   the root's cards (a missing card gives its defaults), then every enabled Piece and Volume in `scene.order` (earlier
   wins where see-through pieces overlap, spec section 2) and every enabled Light. A piece's outline is built in metres
   in its own frame (y up, closed outlines anticlockwise), posed by `Pose { pos, angle, scale: 1 }`; `edge_catch` 0 (the
   Look card is part 3). Engine numbers are clamped (`bounces` 1..=512, `scatter` 0..=8, `split` >= 0, sizes > 0).
   **A Line that is see-through** (a Piece of a glass kind or Air, or any Volume) can't be: it is left out and noted
   `LINE_SEE_THROUGH = "A line can't be glass or smoke: make it a Mirror, Black or White, or give it another shape."`.
   The print is a hash of the `LightScene`'s `Debug` text (every number to the bit), so it changes exactly when the
   picture can.
7. **The stage picture** comes from a worker thread (`light_mode/job.rs`, low priority) that owns a `LightEngine` made
   on the window's device and queue. It takes the newest request (the setup's scene, its print, the picture's size and
   the seen part of the table) whenever it finishes a pass: a new request clears and draws one Draft pass (`Quality::Draft`
   samples and scatter samples); a request unchanged adds passes of the same size until `CLEAN_SAMPLES` (=
   `Quality::Final.samples()`, 256) samples are in, then parks. After every pass it resolves into a texture it owns
   (decision 8) and publishes it with its generation, print, seen part and samples. It sleeps 2 ms between passes so
   the window's own frames get the card. Any panic in a pass (a lost device panics in the engine's read-backs) is
   caught: the job stops and says `LIGHT_STOPPED = "The light stopped: the graphics card had a problem. Save your work
   and open Ball Studio again."`.
8. **`bpe-light` gains `LightEngine::picture_into(&mut self, texture: &wgpu::Texture)`**: resolves the sums and copies
   the dithered sRGB8 picture (the bytes `picture_srgb8` reads) into an `Rgba8Unorm` texture of the picture's size with
   `COPY_DST`, in one submission; the width must be a multiple of `PICTURE_ALIGN` (64), so a row is 256 bytes aligned
   (it panics otherwise, documented). The stage shows that texture as an egui native texture, as Sand's stage shows its
   `Rgba8Unorm` sRGB picture. No shader changes.
9. **Picture size.** Still: the seen part's size in physical pixels, its width rounded down to a multiple of 64 and at
   most `STILL_MOST_W` (1088), its height from the seen part's shape (at least 64 each). Moving: half that width, rounded
   down to 64 (at least 64). The stage is **moving** while the pointer drags on it or the setup's print changed less than
   `REST` (150 ms) ago; the request it sends says so, so a drag draws small and fast and the picture sharpens and gathers
   once it rests. The shown picture is drawn over the world rectangle it was drawn for, so after a zoom or pan it stays
   where it belongs until the new one comes.
10. **Words on the stage** (the strip's right end): "Draft" while moving or before the first still pass, "Gathering light
    40 %" (samples in over `CLEAN_SAMPLES`), "Clean", or `LIGHT_STOPPED` in the problem colour.
11. **Exposure** is 1 on the stage in part 2 (the Camera's Exposure card is part 5): `STAGE_EXPOSURE = 1.0`. The
    Source card's default Brightness is chosen so that `bpe_light::measure::exposure_for` of the new Light scene drawn at
    270 x 480 is between 0.5 and 2 (pinned by a test), so the default scene sits well at exposure 1.
    *As built:* Brightness stays 1 by default and the engine's power is `brightness * POWER_PER_BRIGHTNESS` (0.02,
    `things/light_table/setup.rs`): at power 1 the new scene wanted an exposure of 0.021 at every picture size, and a
    dial whose friendly default reads 0.02 would be odd.
12. **The new Light scene** (`new_light_scene(reg, name)`, empty name "Light"): Scene settings with Table, Air and
    Engine cards; the Camera; a Light "White beam" at (-480, 192) px turned -20° (pointing up and right), 38 px wide;
    a Piece "Prism" of Flint glass, side 260 px, at (0, 0). So the light shows at once, splitting into a rainbow.
13. **Rail** (`water_mode::rail::Tool` gains `Light`, `Glass`, `Mirror`, `Screen`, `Volume`; `Tool::LIGHT` and
    `Tool::of(SimKind::Light)`): Select, Light, Glass, Mirror, Screen, Volume. Filter and Pen come with part 3's
    materials and pen shapes, Rig with part 4, Camera with part 5. Hints: Light "Pick a light, then click to place it.
    It shines to the right; turn it with Rotation."; Glass "Pick a piece of glass, then click to place it."; Mirror
    "Click to place a flat mirror."; Screen "Pick a screen or a stop, then click to place it."; Volume "Click to place a
    patch of smoke.".
14. **Options strip**: the tool's choices as named chips (engine-made pictures are part 3), the picked one remembered
    per tool in `LightStage`:
    Light: White beam, Red laser (638 nm), Green laser (532 nm), Blue laser (450 nm), Lamp. Lasers are `Laser`, 2 px
    wide, Colour `Line`. Glass: Prism (Flint), Block, Ball, Lens (Crown). Mirror: Flat mirror (Line 200 px, Mirror).
    Screen: White card (Line 300 px, White), Black stop (Line 150 px, Black). Volume: Smoke patch (Ball 300 px).
    A click on the table with one of these tools adds the thing at the point (snapped to the grid unless Alt), names it
    after the chip ("Green laser"), picks it and goes back to Select, in one undo step.
15. **Select**: a click picks the topmost thing under the pointer (a light's marker first, then pieces and volumes in
    the list's order: inside a closed outline, or within 6 points of an open one), an empty click clears the pick; a drag
    moves the thing (snapped to the grid unless Alt). Turning and sizing handles are part 3; Rotation and the card's
    sizes are in the inspector now.
16. **Helpers** (never in the video): every piece's outline thin in `style::MUTED` (its arcs at 64 points a turn), a
    volume's dashed, the picked ones in `style::TEXT_STRONG` and 1.5 wide; every light a marker (`MARKER_R`, its icon)
    with a short arrow along its direction and, for a beam, a line across its width; names beside markers only for
    lights. The **Preview** switch (toolbar, beside the "Light scene" chip, kept in `LightStage`, off in a new scene)
    hides them all. A noted thing's note shows in the strip when it is picked.
17. **Camera** offers no settings in a Light scene (the stage shows the whole table; camera moves are part 5). The root
    shows the Video card only (Picture's bloom and exposure do nothing to the light picture).
18. **Leaving** a Light scene (New, Open, another kind) stops the job and lets its texture go.

## Review Focus

1. **A Line given glass, or a Volume drawn as a line**: left out with the note, no panic, the rest still drawn. Pinned by
   `a_see_through_line_is_left_out_and_says_why` (Task 3) and `a_noted_piece_shows_its_note` (Task 8).
2. **Edits faster than passes** (a drag, typing a number): the shown picture ends as the newest scene, never an older
   one after a newer. Pinned by `the_newest_request_wins` (Task 6).
3. **Zoom, pan or a resized window while gathering**: the job starts over at the new size and the old picture stays at
   its own place meanwhile. Pinned by `a_new_size_starts_over` (Task 6) and `the_picture_shows_where_it_was_drawn`
   (Task 7).
4. **Switching scenes while a pass runs**: the job stops, the texture goes, nothing panics. Pinned by
   `leaving_a_light_scene_stops_its_light` (Task 5).
5. **A saved Light scene reopened**: every card and value as saved, and an older program refuses it. Pinned by
   `light_scenes_save_and_reopen` (Task 3) and `newer_files_are_refused` (Task 1).

---

### Task 1: The Light scene kind in the core

**Files:** Modify `crates/bpe-core/src/sim.rs`, `ids.rs`, `scene.rs` (`FORMAT` 16 and its comment), `save.rs` (tests),
`settings.rs` (`SECTION_ORDER` gains decision 5's sections after Sand's).

**Interfaces — Produces:** `SimKind::Light`; `SlotId::{Table, LightAir, Engine, Source, Spectrum, Medium}` (indices 28
to 33); `SlotId::shown_in(Light) == LIGHT_ORDER`.

- [ ] **Step 1: Tests.** `sim.rs`: `ALL.len() == 5`, names and `a_scene` end with "Light" / "a Light scene". `ids.rs`:
  `light_slots_are_light_only` (the six in_sim only Light and in the card list; `Form` in Water, Sand and Light;
  `Material` in Water and Light, not Sand; `Look`, `Shader`, `Grade`, `Moves` not in Light; `shown_in(Light)` is
  decision 2's order; names "Table", "Air", "Engine", "Source", "Spectrum", "Medium"); `ALL.len() == 34`, `ALL[28..34]`
  the six. `save.rs`: `format: 16`, 12 to 15 open, a Light scene saves `sim: Light` and reads back equal, `(format: 17)`
  is refused.
- [ ] **Step 2:** `cargo test -p bpe-core` and see them fail. **Step 3:** implement. **Step 4:** `cargo test -p
  bpe-core` PASS. **Step 5:** commit "Light part 2: the Light scene kind and its slots".

### Task 2: `picture_into` in `bpe-light`

**Files:** Modify `crates/bpe-light/src/engine.rs`, `src/lib.rs` (export `PICTURE_ALIGN`); test
`crates/bpe-light/tests/pictures.rs`.

**Interfaces — Produces:** `pub const PICTURE_ALIGN: u32 = 64;` `LightEngine::picture_into(&mut self, texture:
&wgpu::Texture)`.

- [ ] **Step 1: Test** `the_picture_copied_into_a_texture_is_the_srgb_picture`: the prism scene at 128 x 96, 4 samples;
  `picture_srgb8()` bytes equal the texture's bytes read back (`Rgba8Unorm`, `COPY_DST | COPY_SRC`) after
  `picture_into`.
- [ ] **Step 2:** `cargo test -p bpe-light --test pictures the_picture_copied -- --test-threads=2` fails to compile.
- [ ] **Step 3:** implement (resolve, then `copy_buffer_to_texture` with `bytes_per_row = width * 4`); assert the width
  and that the texture's size is the picture's.
- [ ] **Step 4:** the test PASSES. **Step 5:** commit "Light part 2: the light picture copied into a texture".

### Task 3: Light things, cards and `LightSetup` in the kit

**Files:** Create `crates/bpe-kit/src/modules/light_table/mod.rs` (cards, choices, registration),
`crates/bpe-kit/src/things/light_table/mod.rs` (kinds, `new_light_scene`), `things/light_table/setup.rs`; modify
`bpe-kit/Cargo.toml` (`bpe-light` dependency), `src/lib.rs` (register; the family list and the "no ball section" test
know the Light kinds and cards), `modules/mod.rs`, `things/mod.rs`, `things/scene/mod.rs` (root slots gain Table,
LightAir, Engine; `root_cards(Light) == ["Video"]`), `things/camera/mod.rs` (`Light => false`),
`things/water/mod.rs` (the kinds-per-scene test knows Light), `tests/light_edits.rs` (new).

**Interfaces — Produces:** `things::light_table::{SOURCE, PIECE, VOLUME, KINDS: [&str; 3], NEW_NAME = "Light",
PX_PER_M = 1920.0, new_light_scene(reg: &Registry, name: &str) -> Scene, to_metres(px: Vec2) -> Vec2, to_px(m: Vec2) ->
Vec2}`; `setup::{LightSetup, LINE_SEE_THROUGH}`:
```rust
pub struct LightSetup {
    pub scene: bpe_light::LightScene,
    pub pieces: Vec<ThingId>,  // scene.pieces[i] is pieces[i]'s
    pub lights: Vec<ThingId>,  // scene.lights[i] is lights[i]'s
    pub notes: Vec<(ThingId, &'static str)>,
    pub print: u64,
}
impl LightSetup {
    pub fn of(scene: &Scene, resolved: &Resolved) -> Option<LightSetup>; // None unless a Light scene
    pub fn note_for(&self, id: ThingId) -> Option<&'static str>;
    pub fn outline_px(&self, i: usize) -> (Vec<Vec2>, bool);          // piece i posed, screen px; closed?
}
pub fn outline_of(shape: &ShapeCard) -> bpe_light::Outline;            // metres, own frame
pub fn source_of(card: &SourceCard, spectrum: &SpectrumCard, place: Vec2, rotation: f32) -> bpe_light::Light;
```
`modules::light_table::{TABLE, AIR, ENGINE, SOURCE, SPECTRUM, SHAPE, MATERIAL, MEDIUM, CARDS: [&str; 8]}` and the card
structs and choices of decision 5.

- [ ] **Step 1: Tests.**
  - `light_kinds_go_only_in_light_scenes`: each kind is `WrongScene` in Balls, Water and Sand scenes; added to a Light
    scene it has exactly its decision 3 cards; Water's and Sand's kinds are `WrongScene` in a Light scene; folders go in.
  - `every_light_card_is_registered_once_under_its_id` (slot in_sim Light; fits only its things) and
    `light_settings_take_no_keys_or_pulses`.
  - `a_new_light_scene_splits_a_beam`: decision 12 exactly (kinds in order `scene, camera, light_source, light_piece`,
    the root's three cards, names, places, the beam turned -20°, Flint, side 260); `resolve` reports no problems.
  - `pixels_become_metres_with_y_up`: `to_metres((960, -480)) == (0.5, 0.25)`; a light at (-480, 192) turned -20° is
    at (-0.25, -0.1) with angle +20° in the setup.
  - `outlines_are_the_cards_shapes`: Prism side 192 px is `regular(3, 0.1/√3, π/2)`; Block 384 x 192 is `rect(0.2,
    0.1)`; Ball 192 is `circle(0.05)`; Lens size 192 thickness 300 is `biconvex(0.1, 0.09)`; Line 192 is open from
    (-0.05, 0) to (0.05, 0); every closed one has positive area (anticlockwise).
  - `cards_become_the_engines_numbers`: walls, haze, engine numbers (bounces 600 typed in a file becomes 512), every
    material and spectrum choice, a lamp's radius is half its Size, a beam's softness is `width * soft`.
  - `the_list_order_is_kept`: a ball listed above a tank is `pieces[0]`.
  - `a_see_through_line_is_left_out_and_says_why`: a Glass line and a Volume line are not in `scene.pieces`, each noted
    `LINE_SEE_THROUGH`; a Mirror line is in.
  - `the_new_scene_sits_well_at_exposure_one` (draws on `test_device()` at 270 x 480, Draft quality, 4 passes):
    `exposure_for(&engine.sums())` is within 0.5..=2. (This sets decision 11's default Brightness: start at 1.0, move it
    until the test holds, and write the number into the card's default.)
  - `light_scenes_save_and_reopen` (`tests/light_edits.rs`): the new scene with a second piece of Custom glass saves
    and loads equal; the text says `sim: Light` and `format: 16`.
  - `every_light_setting_changes_the_print` (`tests/light_edits.rs`, the spec's "Edits" check): for every def of every
    Light card on the new scene (a Volume added; `when`-hidden settings set with their condition on), a different valid
    value changes `LightSetup::print`; moving or turning a Light, Piece or Volume changes it; renaming one doesn't.
- [ ] **Step 2:** `cargo test -p bpe-kit --lib light_table things::water things::scene` and `--test light_edits`; see
  them fail.
- [ ] **Step 3:** implement as Sand's kinds and cards are made (`SandThingKind`, the `card(...)` table).
- [ ] **Step 4:** the Step 2 commands, then `cargo test -p bpe-kit --lib` (the kit's own registry checks). PASS.
- [ ] **Step 5:** commit "Light part 2: Light things and cards, and the scene as the light engine wants it".

### Task 4: Light scenes in the editor: the kind's plumbing

**Files:** Create `crates/bpe-studio/src/light_mode/mod.rs`, `crates/bpe-studio/src/app/light_tests.rs`; modify
`main.rs`, `water_mode/chooser.rs` (Light tile and its picture, `NewScene::light()`, `default_name`), `style/chooser.rs`
(the tile picture's colours), `app/files.rs` (new Light scene, status words, the job stopped and restarted on
`replace_scene`), `app/mod.rs` (`Centre::Light`, `light_stage`, `light_run`, `headless_light()`; Export refused),
`app/panels.rs` (the "Light scene" chip and Preview switch; export and grade disabled with their words; the status
line's light words), `app/playing.rs` (the playhead runs on in real time: nothing moves yet), `app/runs.rs` (`ball_side`
for Light; `follow_light_setup()` first in `restart_runs`), `app/shortcuts.rs` (Space pans over the table),
`army_mode/mod.rs` (`keep_out_of_grade` covers Light), `transport.rs` (no speaker), `timeline/mod.rs` (no hits lane),
`drops.rs`, `follow.rs` (comment only: `offered` is already Balls only), `video_mode/files.rs`, `video_mode/scenes.rs`,
`inspector/mod.rs` (`has_own_card`, `has_placement`, `keeps`), `inspector/own.rs` (no grade summary),
`inspector/placement.rs` (Light: Position and Rotation, no Attach), `tree.rs` (icons), `crates/bpe-cli/src/lib.rs`
(`NO_LIGHT_EXPORT`, `check_exportable`).

**Interfaces — Produces:** `Studio::light(&self) -> bool`; `light_mode::{NO_LIGHT_GRADE, NO_LIGHT_VIDEO, NEW_LIGHT_SCENE,
NO_LIGHT_DROPS, LightStage}`; `bpe_cli::NO_LIGHT_EXPORT`. Words: "Light scenes can't be graded yet. That comes in a later
update.", "Light scenes can't go in a video yet. That comes in a later update.", "Started a new Light scene. Pick Light,
Glass or Mirror to add more, or drag a piece to watch the light move.", "Light scenes don't use pictures, songs or fonts
yet.", "Light scenes can't be saved as a video yet. That comes in a later update.". `LightStage { preview: bool, light:
LightChip, glass: GlassChip, screen: ScreenChip, over_table: bool }` with `for_new_scene(&mut self)`.

- [ ] **Step 1: Tests** (kittest): `the_chooser_makes_a_light_scene` (five tiles; Light then "Create Light scene" gives
  `NEW_LIGHT_SCENE`, the "Light scene" chip, `Centre::Light`); `light_scenes_refuse_what_they_cant_do` (the Grade key,
  Export, New video, a dropped picture each give their words); `the_inspector_shows_light_cards` (root: Video, Table,
  Air, Engine, no Picture, no grade summary; a Light: Placement with Position and Rotation and no Attach, Source,
  Spectrum; a Piece: Shape, Material; a Volume: Shape, Medium); `leaving_a_light_scene_stops_its_light` (after New Balls
  scene: `light_run.job` and `light_run.setup` are None). In `bpe-cli`: `check_exportable` of a new Light scene gives
  `NO_LIGHT_EXPORT`.
- [ ] **Step 2:** `cargo test -p bpe-studio light_tests` and see them fail.
- [ ] **Step 3:** implement every site in Files (each decides Light explicitly, as each decides Sand).
- [ ] **Step 4:** `cargo test -p bpe-studio light_tests chooser sand_tests army_tests` and `cargo test -p bpe-cli
  exportable`. PASS.
- [ ] **Step 5:** commit "Light part 2: Light scenes in the editor".

### Task 5: The light run: the setup followed

**Files:** `crates/bpe-studio/src/light_mode/mod.rs` (`LightRun`), `app/runs.rs`, `app/files.rs`.

**Interfaces — Consumes:** Task 3's `LightSetup`; Task 6's `LightJob`. **Produces:**
```rust
pub struct LightRun {
    pub setup: Option<Arc<LightSetup>>,
    pub job: Option<job::LightJob>,
    pub picture: picture::LightPicture,
    pub changed_at: Option<Instant>,   // when the setup's print last changed
}
impl LightRun {
    pub fn set(&mut self, setup: Option<LightSetup>, render: Option<&egui_wgpu::RenderState>); // stops it for None
    pub fn start_on(&mut self, render: &egui_wgpu::RenderState);   // starts the job on the window's card if needed
    pub fn moving(&self, dragging: bool) -> bool;                  // decision 9
}
impl Studio { pub(crate) fn follow_light_setup(&mut self); }
```
- [ ] **Step 1: Tests**: `an_edit_changes_the_setup_and_a_rename_does_not` (headless: a Piece's Material changed gives a
  new `setup.print` and `changed_at`; renaming keeps both); `leaving_a_light_scene_stops_its_light` from Task 4 passes.
- [ ] **Step 2–4:** fail, implement (`follow_light_setup` keeps the old `Arc` when the print is the same, else sets the
  new one; it runs during drags, as Army's), pass: `cargo test -p bpe-studio light_tests`.
- [ ] **Step 5:** commit "Light part 2: the light follows the scene".

### Task 6: The light job on the window's card

**Files:** Create `crates/bpe-studio/src/light_mode/job.rs`, test module in it (lavapipe).

**Interfaces — Produces:**
```rust
pub const CLEAN_SAMPLES: u32;           // Quality::Final.samples()
pub const STAGE_EXPOSURE: f32 = 1.0;
#[derive(Clone)] pub struct LightRequest {
    pub scene: Arc<bpe_light::LightScene>, pub print: u64,
    pub size: (u32, u32),                 // width a multiple of 64
    pub seen: (Vec2, Vec2),               // the world rectangle (screen px, y down) the picture covers
}
#[derive(Clone)] pub struct Shown {
    pub texture: wgpu::Texture, pub generation: u64, pub print: u64,
    pub size: (u32, u32), pub seen: (Vec2, Vec2), pub samples: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Gathered { Waiting, Draft, Gathering(f32), Clean, Stopped }
impl LightJob {
    pub fn start(device: &wgpu::Device, queue: &wgpu::Queue) -> LightJob;
    pub fn ask(&self, request: LightRequest);   // replaces any request not yet started
    pub fn shown(&self) -> Option<Shown>;
    pub fn gathered(&self) -> Gathered;         // of the newest request
    pub fn busy(&self) -> bool;
}
impl Drop for LightJob { /* stops the thread and joins it */ }
pub fn view_of(seen: (Vec2, Vec2)) -> bpe_light::View; // the seen px rectangle as the engine's View (metres, y up)
```
`Shown.generation` moves whenever its texture is a new one (a new size); the same texture is written again by later
passes of the same size.

- [ ] **Step 1: Tests** (`test_device()`, the new Light scene's setup at 128 x 224 seen whole):
  - `a_request_draws_then_gathers_until_clean`: after `ask`, `gathered()` goes Draft then Gathering then `Clean`
    (waiting up to 120 s), the shown samples end at `CLEAN_SAMPLES`, the shown print is the request's, the texture is
    128 x 224.
  - `the_newest_request_wins`: ask A then at once B (the prism moved); once clean, the shown print is B's.
  - `a_new_size_starts_over`: once clean at 128 x 224, ask 64 x 112: generation moves, samples start again.
  - `a_failed_pass_stops_the_job` (a test-only hook makes the next pass panic): `gathered()` is `Stopped`, no panic
    reaches the test.
  - `view_of` maps the whole screen to centre 0 and height 1 m, and (0, 0)..(540, 480) px to centre (0.140625,
    -0.125) m, height 0.25.
- [ ] **Step 2:** `cargo test -p bpe-studio light_mode::job -- --test-threads=2` fails.
- [ ] **Step 3:** implement (decision 7; one `Mutex<Inner>` + `Condvar`; the thread named "light", low priority).
- [ ] **Step 4:** PASS. **Step 5:** commit "Light part 2: the light drawn on the window's card until clean".

### Task 7: The Light stage: picture, rail, strip, helpers

**Files:** Create `light_mode/picture.rs`, `light_mode/stage.rs`, `light_mode/tools.rs`, `light_mode/stage_tests.rs`;
modify `water_mode/rail.rs` (the five tools, `Tool::LIGHT`, `Tool::of(Light)`, their pictures), `app/mod.rs` (the
centre shows `light_mode::stage`).

**Interfaces — Consumes:** Tasks 3, 5, 6; Water's `CourseView`, `rooms`, `zoom_and_pan`, `keep_strip`, `pill`,
`STRIP_H`, `MARKER_R`. **Produces:** `light_mode::stage(ui, studio)`; `picture::LightPicture::show(&mut self, painter,
render, job, view) -> bool`, `free(&mut self, render)`; `tools::{place(studio, chip: Chip, at: Vec2), thing_at(studio,
view, at: Pos2) -> Option<ThingId>, helpers(ui, painter, studio, view), select(ui, response, studio, view)}`;
`pub enum Chip { WhiteBeam, RedLaser, GreenLaser, BlueLaser, Lamp, Prism, Block, Ball, Lens, FlatMirror, WhiteCard,
BlackStop, SmokePatch }` with `name()`, `tool()`, `chips_of(tool) -> &'static [Chip]`; `pub fn picture_size(seen_px:
egui::Vec2, moving: bool) -> (u32, u32)` (decision 9).

- [ ] **Step 1: Tests** (kittest unless marked):
  - `the_light_rail_has_its_six_tools` (Select, Light, Glass, Mirror, Screen, Volume; Water's rail unchanged).
  - `a_click_with_a_chip_places_its_thing` (Green laser: a `light_source` named "Green laser", Laser, 2 px, Line 532 nm,
    at the click's world point, picked, tool back to Select, one undo removes it; Prism: Flint prism; White card:
    a White line; Smoke patch: a Volume ball).
  - `select_picks_and_drags_a_piece` (a press inside the prism and a drag moves its place by the drag; a click on empty
    table clears the pick; a click on the beam's marker picks the light).
  - `preview_hides_the_helpers` (`tools::helper_shapes(studio, view)` (a test helper returning the shapes painted) is
    empty with Preview on, and has the prism's outline and the beam's marker with it off).
  - `picture_size_is_aligned` (plain test): (700.4, 1245.0) still gives (640, 1138); moving (320, 569); (2000, 3556)
    still gives (1088, 1934); (30, 50) gives (64, 107).
  - `the_picture_shows_where_it_was_drawn` (plain test of the rect maths in `picture.rs`): a `Shown` seen (−540, −960)..
    (0, 0) drawn in a view that shows the whole table lands on the top-left quarter of `seen_rect()`.
- [ ] **Step 2:** `cargo test -p bpe-studio light_mode water_mode::rail` fails.
- [ ] **Step 3:** implement (Sand's stage as the skeleton; the job asked each frame with decision 9's request; repaint
  every 16 ms while the job is busy).
- [ ] **Step 4:** the Step 2 command, then the Water and Sand stage tests that share the rail and rooms (`cargo test -p
  bpe-studio water_mode sand_mode`). PASS.
- [ ] **Step 5:** commit "Light part 2: the Light stage".

### Task 8: Words, notes and the look of it

**Files:** `light_mode/stage.rs` (strip words, the picked thing's note), `app/panels.rs` (status line: "· Light: Clean"),
`docs/notes/light.md` ("Part 2 (as built)"), `CLAUDE.md` (the scenes line names the Light tile).

- [ ] **Step 1: Tests**: `the_strip_says_how_far_the_light_has_gathered` (with a job pretending Gathering(0.4) the strip
  shows "Gathering light 40 %"; Clean shows "Clean"; Stopped shows `LIGHT_STOPPED`); `a_noted_piece_shows_its_note` (the
  prism made a Line of Flint glass and picked: the strip shows `LINE_SEE_THROUGH`).
- [ ] **Step 2–4:** fail, implement, `cargo test -p bpe-studio light_mode` PASS.
- [ ] **Step 5:** look at it: the release editor under Xvfb at 1440 x 960, a new Light scene, a screenshot once Clean
  (and one mid-drag) for this thread's own check: the rainbow sits under the prism's outline, colours as part 1's
  pictures, no seams, nothing stretched; the Preview switch hides the outline and marker. Not sent to Aedan.
- [ ] **Step 6:** commit "Light part 2: the stage's words, notes and guide".

### Task 9: Checks, review, pull request

- [ ] `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] One review of the whole branch by a fresh reviewer with the spec and this plan; fix what it finds.
- [ ] Push, open the draft PR (template headings), wait for every check. No pinned picture changes and no engine
  shader change, so no "Refresh GPU pictures" run; the card runs the PR's drawing tests as CI decides.
- [ ] Mark ready and merge when green; project memory and the part 3 hand-over
  (`/mnt/project-files/ballphysics/light-mode/part-3-handover.md`); tell the coordinator.

## Things not to do

- No Slow light, no Look card, no Moves or rigs, no Exposure card, no export, no Effects or Grade, no material list or
  engine-made pictures, no handles, no pen shapes, no keyboard tools beyond what the editor already has (parts 3 to 6).
- Don't change `bpe-light`'s shaders or its sample sequence; don't change Water's or Sand's stage behaviour.
- Don't hold the light behind `hold_runs`: the light follows a drag live (Draft while moving is the point).
- Don't read the sums back to the processor on the stage (no auto exposure in part 2).
