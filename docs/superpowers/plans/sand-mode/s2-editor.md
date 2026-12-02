# Sand S2: Sand scenes in the editor (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A fourth scene kind, Sand: chosen in the New scene chooser, edited on a stage with Water's course tools plus
Spouts and Fills, played live as a draft on the graphics card (bigger grains when the true ones don't play live, never
so big that they choke an opening), and made into a final by itself while the editor rests, exactly as Water R1 does.

**Architecture:** `bpe-core` learns `SimKind::Sand` and four card slots. `bpe-kit` gets the Sand things and cards,
`SandSetup` (a scene's sand as the `bpe-sand` engine wants it, at any draft factor; the draft at factor 1 is the
final by construction), a neck finder for the choke rule, and the Sand final's make into the shared finals folder.
`bpe-studio` gets `sand_mode/`: a draft thread on the window's card (as Water's), the stage (Water's course tools,
shared, plus Spout and Fill tools), Auto's factor, and `SandFinal`, which follows R1's rules with R1's folder, switch,
budget, quiet time and make thread.

**Tech Stack:** Rust (toolchain pinned), wgpu, egui 0.37 + egui_kittest, `bpe-sand` (S1), `bpe-water` (fields,
chunk files), ron.

**Spec:** `docs/superpowers/specs/2026-12-02-sand-mode-design.md` (sections 1, 3, 5, 6, 7; S2 in Parts). S1's
interface and rulings: `docs/notes/sand.md`; S1's deferred minors: `/mnt/project-files/ballphysics/sand-mode/s1-done.md`.
R1 (the system Sand joins): `docs/notes/water.md` "R1: the draft is the final (as built)".

## Global Constraints

- Physics code (bpe-core, bpe-runtime, bpe-kit, bpe-sand host code) never calls `f32::sin`, `exp`, `powf`, `atan2`,
  `mul_add` and the like: use `bpe_core::maths::Maths` (`det_sin`, `det_powf`, ...). Each crate's `clippy.toml`
  refuses the platform ones. Editor-only code (bpe-studio drawing, handles) may use the platform's.
- Balls goldens, Water and Army behaviour and every pinned picture must not change. `golden*.txt` stay untouched.
- Scene file format goes from 14 to **15** (`Scene::FORMAT`); `OLDEST_FORMAT` stays (12 still opens).
- No Follow (sound, light, health) and no Vary in a Sand scene; keyframes only on Spout settings and on Sand world's
  Gravity and Speed.
- No export, no Video mode, no Grade mode, no Effects, no sound, no lights in a Sand scene: each refuses in plain words.
- The finest grain is **1 px** (Aedan, 2026-12-02 15:24Z: keep 1 px as the finest).
- The editor's colours come only from `style/` (a test checks).
- Plain words in everything the editor says; no command-line instructions to Aedan.
- Format with `cargo fmt --all` (max width 120); clippy with `-D warnings`.
- Picture tests use `bpe_gfx::test_device()`; the card goldens are made only by the "Refresh GPU pictures" workflow.
- Commits end with the session's attribution lines; no model names in code, commits or the PR.

## Decisions (every call this plan makes)

1. **Slots.** New `SlotId`s, appended after `Squad` so no other slot's place moves: `SandWorld` ("Sand world", the
   root's card), `Grains` ("Grains"), `SandFeel` ("Feel"), `SandColour` ("Colour"). A Spout's and a Fill's one card go
   in Water's `Main`; the course's cards stay in `Form`. `Form` and `Main` become `in_sim` for Water and Sand;
   `Material` and `Moves` stay Water's only (a Sand course is plain rock, fixed). `Look`, `Shader` and `Grade` are
   Balls and Water only (a Sand scene has no Effects or Grade). `SlotId::SAND_ORDER = [SandWorld, Form, Grains,
   SandFeel, SandColour, Main]`.
2. **The course is Water's own things.** `water_course`, `water_piece` and `water_wall` are allowed in Sand scenes
   (with only their Form card: `bpe_kit::add_thing` skips a kind's default slots the scene kind can't have). The
   other Water kinds stay Water's. Moves is not offered, so every piece and wall is fixed.
3. **Rock and back colours** are on Sand world (Back and Rock, a look group), not on the course: the sand drawing
   draws solids flat (`SandLook.solid`). Defaults are the Natural palette's: back `#141216`, rock `#4b4850`.
4. **Timeline time is video time.** Speed (0.125 to 1, keyframed) plays each video frame as `speed` of a sand frame
   (`Sand::frame_scaled`, S1's slow motion: four quarter frames equal one frame to the bit). Spouts' Starts at and
   Stops at, and every keyframe, are read at the video frame's time. Faster than 1 is not offered: a video frame
   plays at most one frame of sand. The take keeps one moment a video frame (60 a second), so slow motion stays
   smooth with no extra moments.
5. **What changes the final** (the physics print): every Grains, Feel and Spout setting, every Fill setting, a
   Spout's or Fill's place, Gravity and Speed, the course, the Sand things' order, and Colour's **Drift** (the take
   keeps each grain's colour level, and Drift sets the levels). Colours (the palette), Back, Rock and Draft grains
   don't. This refines the spec's "Colour does not" (the palette doesn't; Drift is baked into the levels).
6. **Fills have no keyframes**: a fill is packed once, before the first frame, so a key would only ever be read at 0.
7. **Spout timing**: Starts at (s), and Stops (on/off) with Stops at (s) when on. Off pours to the end of any length,
   so a longer scene keeps its made final. A spout is on for a video frame when `starts <= t` and not
   (`stops && t >= stop_at`), `t = frame / 60`; off frames hand the engine a Rate of 0 (the spout keeps its place in
   the list, so the engine's per-spout carry-over stays put).
8. **Draft grains** (Sand world): Auto (default), True size, Twice the size, Three times the size, Four times the
   size. A factor `f` multiplies every Sand's Grain size; Size mix, Grip, Rolling, Bounce, every Spout and Fill stay.
   A Sand whose true largest grain is under 3 px (`bpe_sand::numbers::ROUND_BELOW`) is drawn round in the final with
   its corners as rolling (`SandKind::rolling_small`); its draft keeps that: corners 0, rolling `rolling_small()`.
9. **Never choke an opening**: the narrowest neck the sand can reach from its spouts and fills (a widest-path search
   on the course's distance field at 4 px, moving never against gravity) must be at least 6 draft grains (the largest
   Sand's middle size times `f`). The factor is capped there, for Auto and for a fixed choice alike; a capped draft
   that plays slower than real time says so. No neck found: no cap.
10. **Auto's pick** (Water R1's rule, never during a play): the first pick for a scene is the smallest `f` whose
    smallest true middle size times `f` is at least 8 px (else 4), capped; when a play stops, or before a physics edit
    restarts the draft while paused, a slowest second over a frame (16.7 ms) steps one factor bigger and marks the
    factor too slow at these grains; under half a frame steps one smaller unless that factor was too slow with at
    least 0.8 of these grains. Water's `auto::move_after` and `Move` are reused.
11. **The draft at factor 1 is the final**: the same `SandSetup` (same print), the same per-frame inputs
    (`SandSetup::play_frame`), so the draft's sand is the final's.
12. **The playhead waits for the draft** where no final is made: at most `LEAD` (6) frames past the frame the draft
    has reached (as Army's), so a slow draft plays slower, smoothly, never stale. Where the final is made, real time.
13. **How Sand joins R1**: one finals folder (`studio.water_final.finals`), one switch (`water_final.by_itself`), one
    budget (`water_final.budget`), one quiet time (`QUIET`) and `Working`, one make thread (`FinalJob`, made generic
    over its result), one progress (`MakeProgress`), one room-maker (`Finals::room_by_itself`), and R1's rules
    (start after the quiet, held while you work, paced, stopped by a physics edit, a stopped one removed once the next
    has begun unless the scene is back at it, `auto_off`, `ran`, over budget waits for Make final, Make final takes
    over). `SandFinal` holds Sand's own find and make state beside `WaterFinal`; `WaterFinal` is not restructured, so
    R1's tested behaviour can't move. The Finals menu's switch, budget and Clear all act on both.
14. **A Sand take's folder** is `Finals::take_dir(print)` (the print hashes a `"sand"` tag) holding `bpe-sand`'s take
    files and a `sand.ron` book (`SandBook`). The folder's budget, the 30-day sweep and the by-itself marks read
    either book: `Finals::book(dir)` gives `(print, last_used)` from Water's `head.ron` or Sand's `sand.ron`, so a
    Sand take is never swept as headless. Water's `find` still reads Water heads only.
15. **Resume, own take only**: a make starts from the newest restart point (every 120 frames) at or before the frames
    its own take has made (`bpe_sand::take::TakeWriter::resume`). A take of the scene as it was is not reused (S2
    leaves Water's cross-take sharing out: Sand's restart points are large; a later part can add it).
16. **`bpe-sand` additions**: `Sand::set_gravity` (wakes every grain when it changes), `TakeWriter` writes the head
    after every whole second (a part-made take reads to its last whole second) and `TakeWriter::resume`. These change
    the engine's print, so takes made before are remade (there are none yet).
17. **Root cards**: a Sand scene's root shows **Video** only (Length, size, rate) and the Sand world card: Picture's
    Bloom and Exposure do nothing to the sand drawing.
18. **Camera**: one fixed screen; a Sand scene's camera offers no settings (as Army's), and the stage shows the whole
    screen (no Shot view, no camera path).
19. **The default Sand scene**: Scene settings (Sand world), Camera, Course carved open at the top with a floor 60 px
    thick and side walls 60 px thick (`box_stroke((-480, -1000), (480, 900), 0)` on the 1080 x 1920 screen), one Sand
    named "Beach sand" at the Beach sand preset (3 px), one Spout at (0, -700) pouring it down at the defaults. Length
    10 s. No Fill.
20. **Start from**: a row of the seven presets above a Sand's cards (as a Pour's Flow row), setting Grain size, Size
    mix, Corners, Grip, Rolling and Bounce in one undo step; the preset the Sand matches shows picked. Aedan's saved
    feels (`SAVED_FEELS`, empty now) are listed after them.
21. **Knobs**: the generic settings grid gains an optional `knobs` hook (as `rails`): a log slider, end labels under
    the rail and a readout beside the label. Grain size: log, "fine" / "rocks", readout its name ("Sand, 3.0 px");
    Size mix: "even" / "mixed", "2.5 to 3.6 px"; Corners: "round" / "jagged", "rounded"; Grip: "slippery" /
    "grippy", "friction 0.60"; Rolling: "rolls" / "holds", "rolling resistance 0.45"; Bounce: "dead" / "bouncy",
    "restitution 0.20". Size names (the spec's): Extremely fine under 1.5 px, Fine sand under 2.5, Sand under 4,
    Coarse sand under 7, Grit under 12, Gravel under 30, Rocky from 30.
22. **Fill shapes**: Box (Size, dragged by its corners as a Water Fill at the start) or Drawn (Area: a closed
    outline relative to its place, drawn by dragging with the Fill tool; a click places a box). How full: 0 to 1 of
    the outline's height, from its bottom up. A Fill's colour bands come from its Sand's Drift, read as levels per
    100 px of height.
23. **Which Sand**: a Spout's and a Fill's Sand is a `Target` (default the first Sand), found as a Pour finds its
    Liquid. At most 8 Sands (`bpe_sand::numbers::MOST_KINDS`): the ninth and on are left out with a note.
24. **Stage words**: "draft, grains 3 times bigger" / "draft at true size: the final's own sand" / "draft, grains 2
    times bigger, not 4: an opening is only 40 px wide, so the draft plays slower". The readout while playing:
    "41,200 grains, 9,800 awake · the draft plays at 0.6 times real time".
25. **The pinned take**: a small take (a few hundred 8 px grains, 2 s) stored in `bpe-kit/tests/data/sand-take/`,
    made once by an ignored test; its moments' decoded poses are pinned in a text golden (any machine) and its drawn
    tiles in a card golden (the owner's card, by "Refresh GPU pictures"). `TakeReader::open_stored` reads it without
    the engine-print check (the format check stays), so engine changes don't break it; a format change does.

## Review Focus

1. **A Sand scene opened, saved and reopened** keeps every Sand thing, card and keyframe, and an old program refuses
   it (format 15). Pinned by `sand_scenes_save_and_reopen` (Task 3).
2. **A spout inside the rock, or with no Sand to pour**, pours nothing and says why on the strip, never a panic or
   a silent nothing. Pinned by `a_spout_with_no_sand_or_in_rock_says_so` (Task 4) and the stage note (Task 9).
3. **Editing while a final makes itself**: a physics edit stops it at once and the next one starts from the restart
   point of its own take after an undo; a look edit (palette, back) doesn't stop it. Pinned by
   `an_edit_stops_the_sand_final_and_a_colour_edit_does_not` and `undo_resumes_its_own_take` (Task 10).
4. **A course whose narrowest neck is narrow** (an hourglass) never gets draft grains that choke it, Auto or fixed.
   Pinned by `the_neck_caps_the_draft_factor` (Task 4) and `a_capped_draft_says_it_plays_slower` (Task 8).
5. **Switching scenes and kinds** (Sand to Water to Balls and back, New while a draft or final runs) stops Sand's
   threads and lets their pictures go; Water and Army behave as before. Pinned by
   `leaving_a_sand_scene_stops_its_draft_and_final` (Task 7).

---

### Task 1: The Sand scene kind in the core

**Files:**
- Modify: `crates/bpe-core/src/sim.rs`, `crates/bpe-core/src/ids.rs`, `crates/bpe-core/src/save.rs` (FORMAT 15),
  `crates/bpe-core/src/scene.rs` (wherever `FORMAT` is defined)
- Test: in the same files' test modules

**Interfaces:**
- Produces: `SimKind::Sand` (`ALL` has 4; `name()` "Sand"; `a_scene()` "a Sand scene"); `SlotId::{SandWorld,
  Grains, SandFeel, SandColour}` (indices 24 to 27); `SlotId::SAND_ORDER`; `SlotId::shown_in(SimKind::Sand)`.

- [ ] **Step 1: Tests.** In `ids.rs`: `sand_slots_are_sand_only` (the four new slots are in_sim only for Sand;
  `Form` and `Main` are in Water and Sand; `Material`, `Moves`, `Look`, `Shader`, `Grade` not in Sand;
  `shown_in(Sand) == SAND_ORDER`; names "Sand world", "Grains", "Feel", "Colour"); extend
  `sound_and_mixer_slots_are_last_and_hidden` to `ALL.len() == 28` with `ALL[24..28]` the new four. In `sim.rs`:
  `SimKind::ALL.len() == 4`, `Sand.name() == "Sand"`, `Sand.a_scene() == "a Sand scene"`. In `save.rs`: a Sand scene
  saves `sim: Sand` and reads back; `Scene::FORMAT == 15`.
- [ ] **Step 2: Run** `cargo test -p bpe-core ids sim save` and see them fail.
- [ ] **Step 3: Implement.** Append the four slots to the enum, `ALL`, `name()` and `in_sim`; `Look | Shader |
  Grade => matches!(sim, Balls | Water)`; `Form | Main => matches!(sim, Water | Sand)`. `every_slot_belongs_to_a_scene_kind_and_shows_once`
  must still hold for all four kinds. Bump `Scene::FORMAT` to 15.
- [ ] **Step 4: Run** `cargo test -p bpe-core` (only this crate's tests). PASS.
- [ ] **Step 5: Commit** "Sand S2: the Sand scene kind and its slots".

### Task 2: Engine additions in `bpe-sand`

**Files:**
- Modify: `crates/bpe-sand/src/body/mod.rs` (`set_gravity`), `crates/bpe-sand/src/take/mod.rs` (head each second,
  `resume`, `open_stored`), `crates/bpe-sand/src/take/point.rs` (nothing new unless needed)
- Test: `crates/bpe-sand/tests/take.rs` (add), `crates/bpe-sand/tests/body.rs` (add)

**Interfaces:**
- Produces: `Sand::set_gravity(&mut self, g: Vec2)`; `TakeWriter::resume(dir: &Path, from: u32) ->
  anyhow::Result<TakeWriter>` (then `push` the body made from point `from`, at frame `from`, first);
  `TakeReader::open_stored(dir: &Path) -> anyhow::Result<TakeReader>` (no engine-print check); a part-made take's
  `take.bin` says the whole seconds written (`frames` a multiple of 60).

- [ ] **Step 1: Tests** (lavapipe, small: 8 px grains, a spout, 4 s):
  - `a_part_made_take_reads_to_its_last_whole_second`: push 130 frames, don't finish; `TakeReader::open` gives
    `frames() == 120`; moment 119 equals the moment the finished take gives.
  - `a_resumed_take_is_the_take_made_in_one_go`: make 300 frames in one go (A); make 250 frames (B) and drop the
    writer; `TakeWriter::resume(B, 240)` with `Sand::from_state(reader.point(240))`, push on to 300, finish; every
    moment's poses and looks in B equal A's; B's `point(240)` equals A's.
  - `resume_refuses_a_frame_off_a_point` (`from` 100, or past the head's frames, is an error).
  - In `body.rs`: `gravity_set_later_is_the_gravity_given_at_the_start`: a body made with gravity G and one made with
    0 and `set_gravity(G)` before frame 0 play the same 60 frames to the bit; `set_gravity` with a new value wakes a
    sleeping heap (awake count rises within 2 frames).
- [ ] **Step 2: Run** `cargo test -p bpe-sand --test take --test body -- --test-threads=2` and see the new ones fail.
- [ ] **Step 3: Implement.** `set_gravity`: when different, store it and set `wake_all` (the frame uniform already
  carries `self.gravity`). `close_second`: after the chunk and looks, write the head with `frames = self.frames`
  (the moments before the key moment being pushed), `bytes` so far. `resume`: read the head (format and print
  checked), require `from > 0`, `from % POINT_EVERY == 0`, `from <= head.frames`; count the looks files of seconds
  `0..from / 60` (contiguous, as the reader checks) for `count`; write the head truncated to `frames = from` before
  anything else; `frames = from`, `looks_first = count`, `per_px` from the head. `open_stored`: `open` without the
  print check.
- [ ] **Step 4: Run** the same command. PASS. Then `cargo clippy -p bpe-sand --all-targets -- -D warnings`.
- [ ] **Step 5: Commit** "Sand S2: gravity that can change, part-made takes and resume".

### Task 3: Sand things and cards in the kit

**Files:**
- Create: `crates/bpe-kit/src/modules/sand/mod.rs` (cards, choices, registration),
  `crates/bpe-kit/src/things/sand/mod.rs` (kinds, registration, new scene, presets)
- Modify: `crates/bpe-kit/src/lib.rs` (register both), `crates/bpe-kit/src/modules/mod.rs`,
  `crates/bpe-kit/src/things/mod.rs`, `crates/bpe-kit/src/starters.rs` (`add_thing` skips default slots not
  `in_sim`), `crates/bpe-kit/src/things/water/mod.rs` (`WaterKind.also_sand`; course, piece and wall in Sand),
  `crates/bpe-kit/src/things/scene/mod.rs` (`root_cards(Sand) == ["Video"]`, `SandWorld` in the root's slots),
  `crates/bpe-kit/src/things/camera/mod.rs` (`Sand => false`), `crates/bpe-kit/src/lib.rs` `ensure_mixer` (only
  Balls already)
- Test: unit tests in the new files; `crates/bpe-kit/tests/sand_edits.rs` (save/reopen part here)

**Interfaces:**
- Produces (cards, `bpe_kit::modules::sand`): ids `WORLD = "sand.world"`, `GRAINS = "sand.grains"`, `FEEL =
  "sand.feel"`, `COLOUR = "sand.colour"`, `SPOUT = "sand.spout"`, `FILL = "sand.fill"`; `CARDS: [&str; 6]`.
  - `SandWorldCard { gravity: Vec2 (0, 4200) "Gravity" px/s² keyframe group "Sand"; speed: f32 1.0 "Speed"
    range(0.125, 1) "×" keyframe group "Slow motion"; draft: DraftGrains Auto "Draft grains" group "Draft"; back:
    Color #141216 "Back" group "Look"; rock: Color #4b4850 "Rock" group "Look" }`
  - `DraftGrains { Auto, TrueSize, TwiceTheSize, ThreeTimesTheSize, FourTimesTheSize }` with
    `fixed(self) -> Option<u32>` (None for Auto).
  - `GrainsCard { size: f32 3.0 "Grain size" range(1, 100) px; mix: f32 (Beach's) "Size mix" range(1, 10) ×;
    corners: f32 0 "Corners" range(0, 1) }`, group "Grains"; `FeelCard { grip 0.6 range(0.1, 1); rolling 0.45
    range(0, 0.6); bounce 0.2 range(0.02, 0.85) }`, group "Feel"; `ColourCard { colours: SandColours Natural
    "Colours"; drift: f32 4.0 "Drift" range(0, 1000) span(0, 30) "/s" when "colours!=natural" }` group "Colour";
    `SandColours { Natural, DesertDusk, Rainbow, Ocean, Candy, Earth }` with `palette(self) -> bpe_sand::Palette`.
  - `SpoutCard { sand: Target (Kind "sand") "Sand"; width 30 px range(1, 1e4) span(1, 400) keyframe; rate 20000
    "Rate" px²/s range(0, 1e7) span(0, 100000) keyframe; speed 600 px/s range(0, 1e5) span(0, 2000) keyframe; aim 90
    "Aim" ° span(-180, 180) keyframe; starts 0 "Starts at" s range(0, 600); stops: bool false "Stops"; stop_at 5
    "Stops at" s range(0, 600) when "stops" }` group "Spout".
  - `FillCard { sand: Target; shape: FillShape Box "Shape"; fill_size: Vec2 (600, 400) "Size" px when "shape=box";
    area: Vec<[f32; 2]> (empty) "Area" when "shape=drawn"; fullness 1.0 "How full" range(0, 1) }` group "Fill";
    `FillShape { Box, Drawn }`. No setting here is `keyframe` but those listed, none `pulse`.
  - `GrainsCard::kind(&self, feel: &FeelCard) -> bpe_sand::SandKind` (seed 11, mended) and
    `presets: fn preset_cards(p: Preset) -> (GrainsCard, FeelCard)`; `PRESETS: [(Preset, &str); 7]` titles
    "Extremely fine", "Fine sand", "Beach sand", "Coarse sand", "Gravel", "Rocky", "Sand with pebbles";
    `size_name(px: f32) -> &'static str` (decision 21).
- Produces (things, `bpe_kit::things::sand`): `SAND = "sand"`, `SPOUT = "sand_spout"`, `FILL = "sand_fill"`;
  `KINDS: [&str; 3]`; `is_placed(kind) -> bool` (Spout, Fill); `NEW_NAME = "Sand"`; `NEW_LENGTH = 10.0`;
  `new_sand_scene(reg, name) -> Scene` (decision 19); `apply_preset(scene, reg, id, p: Preset)`;
  `SAVED_FEELS: &[(&str, SketchFeel)] = &[]`.

- [ ] **Step 1: Tests.**
  - `sand_kinds_go_only_in_sand_scenes_and_the_course_in_both`: `add_thing` of SAND/SPOUT/FILL into a Water or Balls
    scene is `WrongScene`; course, piece and wall go in a Sand scene with only a `Form` card; Liquid, Pour, Lamp
    don't.
  - `every_sand_card_is_registered_once_under_its_id` (slot in_sim Sand, fits only its thing).
  - `sand_settings_follow_nothing_and_vary_nothing`; keyframe flags exactly: Spout's width, rate, speed, aim; World's
    gravity, speed.
  - `the_presets_are_the_sketchs`: `preset_cards(BeachSand)` gives size 3, Beach's mix, corners 0, grip 0.6,
    rolling 0.45, bounce 0.2; `GrainsCard::kind` of each preset equals `SandKind::preset(p)`.
  - `size_names_mean_the_real_size`: 1.0 "Extremely fine", 2.0 "Fine sand", 3.0 "Sand", 5 "Coarse sand", 10 "Grit",
    18 "Gravel", 45 "Rocky".
  - `a_new_sand_scene_pours_beach_sand`: sim Sand, root has Sand world, camera, course carved (one stroke), one Sand
    named "Beach sand" with three cards, one Spout aimed at it; Length 10; `resolve` reports no problems.
  - `sand_scenes_save_and_reopen` (in `tests/sand_edits.rs`): the new scene with a keyframe on a Spout's Rate saves
    and loads equal; the text says `sim: Sand` and `format: 15`.
  - Existing `water_kinds_go_only_in_water_scenes_and_ball_kinds_only_in_balls_scenes` updated for the course kinds.
- [ ] **Step 2: Run** `cargo test -p bpe-kit --lib things::sand modules::sand things::water things::scene` and
  `--test sand_edits`; see them fail.
- [ ] **Step 3: Implement** the cards as Water's `WaterCard` table does (one `card(...)` per id); the kinds as a
  `SandThingKind` table (Sand: slots `[Grains, SandFeel, SandColour]`, default all, family "Sand", icon "sand";
  Spout and Fill: `[Main]`, icons "spout" and "fill", `slot_label(Main)` their name); `in_sim == Sand`.
  `WaterKind` gains `also_sand: bool` (true for course, piece, wall). Tree icons: add "sand", "spout", "fill" to the
  editor's `paint_icon` in Task 7.
- [ ] **Step 4: Run** the Step 2 commands. PASS.
- [ ] **Step 5: Commit** "Sand S2: Sand things and cards".

### Task 4: `SandSetup` and the neck

**Files:**
- Create: `crates/bpe-kit/src/things/sand/setup.rs`, `crates/bpe-kit/src/things/sand/neck.rs`
- Modify: `crates/bpe-kit/src/things/water/draft.rs` (make `Keyed` usable from `things::sand`: `pub(crate)`
  already; add `Keyed::hash_keys(&self, keys: &[&str], h: &mut impl Hasher)`)
- Test: unit tests in both files

**Interfaces:**
- Consumes: Task 3's cards; `WaterSetup::of(scene, resolved)` for the course; `bpe_sand::{Sand, SandGpu, Spout,
  Fill, SandKind, SandLook, KindLook}`.
- Produces:
  ```rust
  pub struct SpoutSetup { pub id: ThingId, pub kind: u8, pub at: Vec2, card: Keyed }
  pub struct SandSetup {
      pub factor: u32, pub kinds: Vec<SandKind>, pub true_kinds: Vec<SandKind>, pub sands: Vec<ThingId>,
      pub spouts: Vec<SpoutSetup>, pub fills: Vec<Fill>, pub course: Arc<WaterSetup>, pub look: SandLook,
      pub notes: Vec<(ThingId, &'static str)>, pub length: f64, pub print: u64, /* world: Keyed (private) */
  }
  impl SandSetup {
      pub fn of(scene: &Scene, resolved: &Resolved, factor: u32) -> Option<SandSetup>; // None unless Sand
      pub fn layout(&self) -> bpe_water::Layout;      // Sand::field_layout(&kinds, -SCREEN/2, SCREEN/2)
      pub fn field(&self) -> SolidField;               // the course at layout().cell
      pub fn field_with(&self, mask: &CarveMask) -> SolidField;
      pub fn spouts_at(&self, frame: u32) -> Vec<Spout>;
      pub fn gravity_at(&self, frame: u32) -> Vec2;
      pub fn speed_at(&self, frame: u32) -> f32;       // clamped to 0.125..=1
      pub fn start(&self, gpu: Arc<SandGpu>, field: &SolidField) -> Sand; // spouts of frame 0, gravity, fill
      pub fn play_frame(&self, sand: &mut Sand);       // inputs of sand.frames(), then frame_scaled(speed)
      pub fn sources(&self) -> Vec<Vec2>;              // spouts' places, fills' middles
      pub fn largest_size(&self) -> f32;               // the largest true middle size
      pub fn note_for(&self, id: ThingId) -> Option<&'static str>;
  }
  pub const NO_SAND: &str = "This spout has no Sand to pour.";
  pub const NO_FILL_SAND: &str = "This fill has no Sand to fill with.";
  pub const TOO_MANY_SANDS: &str = "A scene tells at most 8 Sands apart: this one isn't used.";
  pub const IN_ROCK: &str = "This spout is inside a solid: carve round it, or move it, to pour.";
  // neck.rs
  pub const NECK_CELL: f32 = 4.0;
  pub const GRAINS_ACROSS: f32 = 6.0;
  pub fn narrowest_neck(field: &SolidField, sources: &[Vec2], down: Vec2) -> Option<f32>;
  pub fn most_factor(neck: Option<f32>, largest_size: f32) -> u32;   // 1..=4
  ```
- [ ] **Step 1: Tests.**
  - `the_draft_at_factor_one_is_the_final`: `of(.., 1).print` is the same for every Draft grains choice and differs
    from `of(.., 3).print`; at 3 every kind's size is 3 times, mix/grip/rolling/bounce equal, `true_kinds` equal
    factor 1's kinds.
  - `fine_sand_draft_grains_stay_round`: a 1 px Sand with corners 0.5 at factor 4: corners 0, rolling equals the
    true kind's `rolling_small()`.
  - `spouts_follow_their_keys_and_times`: a Rate keyed 0 at 0 s to 10000 at 1 s gives rate 5000 at frame 30; Starts
    at 2 gives rate 0 at frame 119 and the keyed rate at 120; Stops on at 3 gives 0 from frame 180; aim 90 is down.
  - `gravity_and_speed_follow_their_keys` (speed 2 typed into the file clamps to 1, 0.05 to 0.125).
  - `a_spout_with_no_sand_or_in_rock_says_so`: a Spout targeting a deleted Sand is left out with `NO_SAND`; the ninth
    Sand gets `TOO_MANY_SANDS`.
  - `fills_are_boxes_or_drawn_areas`: a box at (100, 200) size (60, 40) has the outline of its four corners; a drawn
    area is its points plus its place; bands equal the Sand's drift (0 for Natural).
  - `the_print_moves_only_with_the_physics` (the per-key list is Task 6's; here: back and colours don't, drift does).
  - `the_neck_caps_the_draft_factor`: a course carved as two 400 x 500 rooms joined by a 40 px wide, 60 px tall
    neck: from a source in the top room, `narrowest_neck` is within 8 px of 40; from a source in the bottom room,
    `None`; a plain open box, `None`; `most_factor(Some(40.0), 3.0) == 2`, `most_factor(Some(10.0), 3.0) == 1`,
    `most_factor(None, 3.0) == 4`.
- [ ] **Step 2: Run** `cargo test -p bpe-kit --lib things::sand` and see them fail.
- [ ] **Step 3: Implement.** Sands in scene order (enabled ones), at most 8. Draft kinds per decision 8. Spout
  inputs per decision 7, `aim` degrees to `(det_cos, det_sin)`, `drift` from its Sand's Colour (0 when Natural),
  `level` 0. The print hashes: the factor, each kind, the course's print, each Spout's place and its card (params and
  tracks), each Fill's place and card, World's gravity and speed (values and tracks), each Sand's drift. The neck: a
  max-bottleneck Dijkstra over the field's nodes (8 neighbours, a move allowed when its step's dot with `down` is
  at least 0; all moves when `down` is zero), a node's clearance its field distance; the neck is the least
  `2 * bottleneck(c)` over reached nodes whose `bottleneck(c) + NECK_CELL < distance(c)` (a node behind a narrower
  place); none such: `None`.
- [ ] **Step 4: Run** the Step 2 command. PASS.
- [ ] **Step 5: Commit** "Sand S2: a scene's sand as the engine wants it, and the neck".

### Task 5: Sand finals in the shared folder

**Files:**
- Create: `crates/bpe-kit/src/things/sand/finals.rs`
- Modify: `crates/bpe-kit/src/things/water/finals.rs` (`Finals::book`, `takes_by_itself` and `sweep` read either
  book; `pub(crate) fn write_whole`; a `TakeLock`), `crates/bpe-kit/build.rs` only if the kit's source print must
  include the new files (it hashes the water sources; add `things/sand/*` to it so a changed make remakes takes)
- Test: unit tests in `finals.rs`; `crates/bpe-kit/tests/sand_final.rs` (lavapipe)

**Interfaces:**
- Consumes: Task 4's `SandSetup` (factor 1), Task 2's `TakeWriter::resume`, `MakeProgress`, `this_card()`.
- Produces:
  ```rust
  pub struct SandBook { pub format: u32, pub engine: u64, pub program: String, pub card: String, pub print: u64,
      pub frames: u32 /* whole seconds made */, pub points: Vec<u32>, pub grains: u32,
      pub seconds_making: f64, pub frames_made: u32, pub last_used: u64 }
  pub fn read_book(dir: &Path) -> Option<SandBook>;
  pub struct SandStatus { pub made: u32, pub needs: u32, pub restart: u32, pub own: bool }
  impl SandStatus { pub fn complete(&self) -> bool; pub fn good_at(&self, frame: u32) -> bool }
  #[derive(Clone)] pub struct SandMake { pub setup: Arc<SandSetup>, pub frames: u32, pub by_itself: bool }
  impl SandMake {
      pub fn of(scene: &Scene, resolved: &Resolved, length: f64) -> Option<SandMake>; // frames = round(length*60)+1
      pub fn print(&self) -> u64;                      // hash("sand", setup.print)
      pub fn status(&self, finals: &Finals, card: &str) -> SandStatus;
      pub fn make(&self, gpu: &Arc<SandGpu>, finals: &Finals, progress: &MakeProgress, stop: &AtomicBool)
          -> anyhow::Result<SandBook>;
  }
  // water/finals.rs
  impl Finals { pub fn book(dir: &Path) -> Option<(u64, u64)>; pub fn lock_take(&self, print: u64)
      -> anyhow::Result<TakeLock>; }
  pub struct TakeLock { /* keep_fresh(&mut self); Drop removes the lock */ }
  ```
- [ ] **Step 1: Tests.**
  - `a_sand_take_counts_for_the_budget_and_is_not_swept`: a folder with a `sand.ron` book is in
    `room_by_itself`'s takes when marked by itself, is removed oldest first, and `sweep(30)` keeps it while used in
    the last 30 days (and removes it after); a Water take beside it behaves as before
    (`by_itself_takes_are_marked_kept_and_made_room_for` and `old_takes_are_swept_and_clear_empties` still pass).
  - In `tests/sand_final.rs` (8 px grains, one spout, 3 s, lavapipe): `a_sand_final_is_made_and_found` (status
    complete, book frames 181, take reads every frame); `a_stopped_make_resumes_from_its_last_point` (stop at about
    frame 200, then make again: it starts at 120, and the take equals a make in one go); `a_held_make_waits`
    (`progress.hold` on: `at` doesn't move for 300 ms); `a_take_on_another_card_is_not_used` (a book with another
    card's name counts as not made).
- [ ] **Step 2: Run** `cargo test -p bpe-kit --lib things::water::finals things::sand::finals` and `cargo test -p
  bpe-kit --test sand_final -- --test-threads=2`; see them fail.
- [ ] **Step 3: Implement** the make as Water's `MakeFinal::make` does its loop: lock (`lock_take`), phase 0 while
  the field is built and the fills settle, then per frame: hold (10 ms naps, lock kept fresh), stop check,
  `setup.play_frame`, `writer.push`, paced wait, `progress.at`; at each whole second the book is written (frames,
  points at multiples of 120, grains from the report, time made, `last_used`); `by_itself` marks the folder
  (`mark_by_itself`), a make by hand `keep`s it. A make whose own take has made more than 120 frames resumes from
  `max(points <= made)`.
- [ ] **Step 4: Run** the Step 2 commands. PASS.
- [ ] **Step 5: Commit** "Sand S2: Sand finals in the finals folder".

### Task 6: The kit's Sand checks: edits, the pinned take, the look scenes

**Files:**
- Create: `crates/bpe-kit/tests/sand_take_pictures.rs`, `crates/bpe-kit/tests/data/sand-take/` (made by the ignored
  test), `crates/bpe-kit/tests/golden-sand-take.txt` (text part made here; card part by the workflow)
- Modify: `crates/bpe-kit/tests/sand_edits.rs` (the restarts twin), `crates/bpe-kit/tests/full_size_look.rs` (four
  Sand scenes), `.github/workflows/gpu-pictures.yml` (run and commit `golden-sand-take.txt`)

- [ ] **Step 1: The edits twin** `every_sand_setting_changes_the_print_exactly_when_it_should`: for every def of
  every Sand card (World on the root, Grains/Feel/Colour on a Sand, Spout, Fill), set a different valid value
  (numbers moved inside their range, choices to another name, bools flipped, colours changed, vectors moved, the
  area given three points) on the default Sand scene with one Fill added; the print changes exactly when the key is
  not in `LOOK_ONLY = ["draft", "back", "rock", "colours"]`, and `when`-hidden settings are set with their condition
  on. Also: moving a Spout or Fill changes it; renaming a Sand doesn't.
- [ ] **Step 2: The pinned take**: `make_the_stored_sand_take` (ignored; `BLESS_SAND_TAKE=1`) makes 120 frames of
  300 8 px Beach-feel grains poured in a small box into `tests/data/sand-take/`; `the_stored_take_reads_as_pinned`
  decodes frames 0, 59, 60, 119 with `open_stored` and compares a hash of their poses and looks with the `poses`
  line of `golden-sand-take.txt` (any machine); `the_stored_take_draws_as_pinned` draws those moments at 270 x 480
  with `SandDraw::draw_moment` and compares 10 x 10 tile averages with the card line (`bpe_gfx::card_golden`, as
  `draw_pinned.rs`).
- [ ] **Step 3: The look scenes**: `full_size_look.rs` gains `sand-extremely-fine`, `sand-beach`, `sand-gravel`,
  `sand-rocky`: the default Sand scene with that preset and a Fill box 900 x 600 at the bottom, half full, plus the
  spout, played `LOOK_SECONDS` (default 2) through `SandSetup::play_frame` at factor 1 and drawn with the scene's
  look at 1080 x 1920 (whole, four 1:1 quarters, contact sheet), as the file's other scenes are saved.
- [ ] **Step 4: Run** `cargo test -p bpe-kit --test sand_edits --test sand_take_pictures -- --test-threads=2`
  (after making the take once with the ignored test). PASS (the card line is checked only on the owner's card).
- [ ] **Step 5: Commit** "Sand S2: the Sand edits test, a pinned take and the look scenes".

### Task 7: Sand scenes in the editor: the kind's plumbing

**Files:**
- Create: `crates/bpe-studio/src/sand_mode/mod.rs`, `crates/bpe-studio/src/app/sand_tests.rs`
- Modify: `crates/bpe-studio/src/main.rs` (module), `water_mode/chooser.rs` (Sand tile, `NewScene::sand()`),
  `app/files.rs` (new Sand scene, status words), `app/mod.rs` (`Centre::Sand`, fields `sand_stage`, `sand_run`,
  `sand_final`; the toolbar chip "Sand scene"; Export refused), `app/panels.rs`, `app/playing.rs`, `app/runs.rs`,
  `app/shortcuts.rs`, `transport.rs`, `timeline/mod.rs`, `drops.rs`, `video_mode/scenes.rs` (refused),
  `grade_mode` entry (`keep_out_of_grade` covers Sand), `inspector/mod.rs` (`has_own_card`, `has_placement`, `keeps`,
  slot filtering), `inspector/own.rs` (no grade summary in Sand), `inspector/edits.rs` (keys allowed in Sand),
  `follow.rs` (`offered` false in Sand), `tree.rs` (`paint_icon` for sand, spout, fill),
  `crates/bpe-cli/src/lib.rs` (`check_exportable` refuses Sand with `NO_SAND_EXPORT`)

**Interfaces:**
- Produces: `Studio::sand(&self) -> bool`; `sand_mode::{NO_SAND_GRADE, NO_SAND_VIDEO, NEW_SAND_SCENE,
  NO_SAND_DROPS}`; `bpe_cli::NO_SAND_EXPORT = "Sand scenes can't be saved as a video yet. That comes in a later
  update."`; `sand_mode::SandStage` (the editor's, not saved).
  - Words: `NO_SAND_GRADE = "Sand scenes can't be graded yet. That comes in a later update."`, `NO_SAND_VIDEO =
    "Sand scenes can't go in a video yet. That comes in a later update."`, `NEW_SAND_SCENE = "Started a new Sand
    scene. Press Play to see the sand pour, or pick Spout or Fill to add more."`, `NO_SAND_DROPS = "Sand scenes
    don't use pictures, songs or fonts yet."`.
- [ ] **Step 1: Tests** (kittest, `app/sand_tests.rs`): `the_chooser_makes_a_sand_scene` (four tiles; Sand then
  Create gives `NEW_SAND_SCENE`, the "Sand scene" chip, the stage in the centre); `sand_scenes_refuse_what_they_cant_do`
  (Grade mode key, Export, Add to video, a dropped picture each give their words); `the_inspector_shows_sand_cards`
  (root: Video and Sand world, no Picture, no grade summary; a Sand: Grains, Feel, Colour; a Spout: Spout, with
  Placement); `leaving_a_sand_scene_stops_its_draft_and_final` (New Balls scene after a Sand one: `sand_run.setup`
  None, no job, `sand_final.job` None).
- [ ] **Step 2: Run** `cargo test -p bpe-studio sand_tests` and see them fail.
- [ ] **Step 3: Implement.** Every `water()`/`army()`/`SimKind` site listed in Files decides Sand explicitly: a Sand
  scene has no sound, no ball physics, no Grade, no video, no export; it has keyframes (not Army's no-keys hint).
  The Sand tile's picture: a small heap of tan dots under a spout drawn with the painter (style colours only).
- [ ] **Step 4: Run** the Step 2 command, then the existing chooser, Army and Water app tests that the touched sites
  carry (`cargo test -p bpe-studio chooser army_tests water_tests`). PASS.
- [ ] **Step 5: Commit** "Sand S2: Sand scenes in the editor".

### Task 8: The draft on the window's card

**Files:**
- Create: `crates/bpe-studio/src/sand_mode/draft.rs`, `crates/bpe-studio/src/sand_mode/auto.rs`,
  `crates/bpe-studio/src/sand_mode/picture.rs`
- Modify: `sand_mode/mod.rs` (`follow_sand_setup`, `sand_next`, readout and status words), `app/runs.rs` (called on
  every scene change), `app/playing.rs` (`sand_next`), `app/mod.rs` (`set_playing` asks Auto before a play)
- Test: `crates/bpe-studio/src/sand_mode/tests.rs`

**Interfaces:**
- Consumes: Task 4's `SandSetup`, `neck`; Water's `DraftPace`, `auto::{move_after, Move}`, `Copies`.
- Produces:
  ```rust
  pub struct SandRun { pub setup: Option<Arc<SandSetup>>, pub job: Option<SandDraftJob>, pub picture: SandPicture,
      pub auto: SandAuto, pub neck: Option<(u64, Option<f32>)> }
  impl SandRun { pub fn factor_for(&mut self, scene, resolved) -> (u32, Option<f32> /*capped at neck*/);
      pub fn set(&mut self, new: Option<SandSetup>, render: Option<&RenderState>);
      pub fn start_on(&mut self, render: &RenderState); pub fn pace(&self) -> Option<DraftPace>; }
  pub struct SandDraftJob { /* as Water's DraftJob: start, restart, follow(frame), body(wait), reached, plays,
      report() -> bpe_sand::Report, busy, failed, pace */ }
  pub struct SandLive { pub sand: Sand, pub field: SolidField, pub draw: SandDraw, pub generation: u64 }
  pub struct SandAuto { /* factor, too_slow: [Option<u32>; 5], picked_for: Option<u64> */ }
  impl SandAuto { pub fn first_pick(&mut self, scene_key: u64, smallest: f32, most: u32) -> u32;
      pub fn after_play(&mut self, pace: Option<DraftPace>, most: u32) -> bool /* moved */; pub fn factor(&self) -> u32 }
  pub const COPY_EVERY: u32 = 120; pub const COPIES_MOST: u64 = 1 << 30; pub const LEAD: u32 = 6;
  ```
- [ ] **Step 1: Tests.** `auto` unit tests: `first_pick_reaches_eight_pixels` (3 px gives 3, 1 px 4, 18 px 1, 3 px
  with a cap of 2 gives 2); `a_slow_second_steps_bigger_and_a_quick_one_smaller` (worst 30 ms at 3 goes to 4, and 4
  is not tried smaller again with as many grains; worst 5 ms at 3 goes to 2; never past the cap or under 1; no whole
  second, no move). Draft tests (lavapipe, as Water's `draft::tests`): `the_draft_follows_the_playhead_and_goes_back_exactly`
  (frame 90, back to 30, on to 90 again: the grains read back at 90 equal); `a_new_setup_starts_over`;
  `the_draft_at_factor_one_plays_the_finals_sand` (60 frames of the draft at factor 1 equal 60 frames of
  `SandMake`'s make, poses to the bit). App tests: `auto_picks_before_a_play_and_says_so` (status words "draft,
  grains 3 times bigger, Auto"); `a_capped_draft_says_it_plays_slower` (the neck scene, Auto wanting 4: words name
  the opening); `the_playhead_waits_for_the_draft` (with `reached` 10, a 1 s tick lands at frame 16).
- [ ] **Step 2: Run** `cargo test -p bpe-studio sand_mode -- --test-threads=2`; see them fail.
- [ ] **Step 3: Implement** the job as Water's (`water_mode/draft.rs`): low-priority thread on the window's device,
  one frame at a time under the body's lock, `let_the_stage_in`, a new body built with the lock let go, copies as
  `SandState` every `COPY_EVERY` frames under `COPIES_MOST` bytes (`Copies::<SandState>`), going back from the
  newest copy, frames timed into `DraftPace` (cell = the factor, drops = alive grains). The picture: `SandPicture`
  draws `live.draw.draw(&live.sand.buffers(), &view, &setup.look)` when the frame, size, view or look changed and
  shows the output as an egui native texture (as `StagePicture`), the view from Water's `picture_view`.
- [ ] **Step 4: Run** the Step 2 command. PASS.
- [ ] **Step 5: Commit** "Sand S2: the sand draft plays on the stage".

### Task 9: The Sand stage and its tools

**Files:**
- Create: `crates/bpe-studio/src/sand_mode/stage.rs`, `crates/bpe-studio/src/sand_mode/tools.rs`
- Modify: `water_mode/rail.rs` (`Tool::Spout`, `Tool::Fill`; `Tool::of(sim) -> &'static [Tool]`; `show` takes the
  list), `water_mode/stage.rs` (`rooms`, `zoom_and_pan`, `marker_at`, strip drawing helpers `pub(crate)`; `paint`'s
  course outline split out as `paint_course`), `water_mode/solid_edit.rs`, `piece_tool.rs`, `pen_tool.rs`
  (`studio.water_draft.setup` becomes `studio.course_setup()`), `water_mode/place_handles.rs` (Spout: tip and mouth;
  Fill box: corners), `app/mod.rs` (`Studio::course_setup(&self) -> Option<&WaterSetup>`: the Water draft's setup in
  a Water scene, the Sand run's course in a Sand scene), `water_mode/carve_tool.rs` (the preview for Sand: the
  course at the draft's cell on the editor thread up to `PREVIEW_HERE` nodes, else none)
- Test: `crates/bpe-studio/src/sand_mode/tests.rs`

**Interfaces:**
- Consumes: Tasks 7 and 8; Water's course tools unchanged in behaviour for Water scenes.
- Produces: `sand_mode::stage(ui, studio)`; `tools::place(studio, kind, at)`, `tools::draw_fill(ui, response, studio,
  view)`, `tools::marks(painter, studio, view)`.
- [ ] **Step 1: Tests** (kittest): `the_sand_rail_has_the_course_tools_and_spout_and_fill` (Select, Carve, Piece,
  Pen, Spout, Fill; no Pour, Drain, Lamp, Force, Camera path); `a_click_with_spout_places_a_spout_pouring_the_first_sand`;
  `a_click_with_fill_places_a_box_and_a_drag_draws_an_area` (the area's points relative to the press, at least 3);
  `the_spouts_tip_aims_and_its_mouth_sizes` (dragging the tip right sets aim 0 and a speed; the mouth sets width);
  `the_fill_corner_sizes_the_box`; `carving_in_a_sand_scene_changes_its_course` (a Carve stroke restarts the draft:
  `sand_run.setup.print` changes); `water_stage_tools_are_unchanged` (Water's rail lists exactly what it listed).
- [ ] **Step 2: Run** `cargo test -p bpe-studio sand_mode water_mode::rail` and see them fail.
- [ ] **Step 3: Implement** the stage as Water's skeleton: the strip (tool name, the tool's strip, a picked Spout's
  or Fill's note), the rail with `Tool::of(Sand)`, zoom and pan, the screen fitted (`SCREEN`), the tool's handling,
  the picture (Task 8, or Task 10's final where made), the course outline, markers for spouts (an arrow along its aim
  and its mouth's width) and fills (their outline, dashed), the picked solid's handles, the place handles. The Draft
  label sits at the strip's right end (decision 24's words); the readout pill at the room's bottom left while
  playing.
- [ ] **Step 4: Run** the Step 2 command and the Water stage tests that the shared helpers touch (`cargo test -p
  bpe-studio water_mode::solid_tests water_mode::place_tests water_mode::carve_tests water_mode::tests`). PASS.
- [ ] **Step 5: Commit** "Sand S2: the Sand stage, spouts and fills".

### Task 10: The final made by itself

**Files:**
- Create: `crates/bpe-studio/src/sand_mode/final_job.rs`
- Modify: `water_mode/final_job.rs` (`FinalJob<H = TakeHead>` with `start_with(print, by_itself, name, ctx, work)`;
  Water's `start` calls it), `water_mode/final_ui.rs` (toolbar Make final / Stop making and the Finals menu's Clear
  this final reach `sand_final` in a Sand scene; `Working` for Sand), `sand_mode/picture.rs` (draw a take's moment
  where the final is made), `app/mod.rs` (per frame: `sand_final.find`, `by_itself_frame`, `follow`), status words
- Test: `crates/bpe-studio/src/app/sand_tests.rs`

**Interfaces:**
- Consumes: Task 5's `SandMake`, `SandStatus`, `SandBook`; `WaterFinal`'s `finals`, `by_itself`, `budget`; `QUIET`,
  `Working`.
- Produces:
  ```rust
  pub struct SandFound { revision: u64, pub make: SandMake, pub status: SandStatus }
  pub struct SandFinal { pub job: Option<FinalJob<SandBook>>, pub found: Option<SandFound>, pub auto_off: Vec<u64>,
      pub superseded: Vec<u64>, pub over_budget: Option<(u64, u64, u64)>, pub problem: Option<String>, /* quiet, ran,
      making_need, then_make, stale, last_find, reader: Option<(u64, TakeReader)> */ }
  impl SandFinal { pub fn find(&mut self, revision, scene, resolved) -> bool; pub fn start_make(&mut self, finals,
      ctx); pub fn by_itself_frame(&mut self, revision, print, working, now, shared: &WaterFinal, ctx);
      pub fn follow(&mut self) -> Option<bool>; pub fn stop_by_hand(&mut self); pub fn clear_this(&mut self, finals);
      pub fn words(&self) -> Option<(String, bool)>; pub fn moment(&mut self, finals, frame) -> Option<&TakeMoment> }
  ```
  Words as R1's: "· Making the final by itself: 40 %" (" (waiting while you work)" while held; "laying out the
  course" in phase 0), "· The final couldn't make itself: <why>", "· Final: about <room>, more than the <budget> for
  finals made by themselves: press Make final to make it".
- [ ] **Step 1: Tests** (pretend jobs, as `final_tests.rs` does): `the_sand_final_makes_itself_when_the_scene_rests`;
  `an_edit_stops_the_sand_final_and_a_colour_edit_does_not`; `it_holds_while_you_work`; `undo_resumes_its_own_take`
  (status restart 120 after a part-made own take); `the_switch_and_the_budget_are_the_finals_menus` (switch off: no
  start; a budget too small: the over-budget words); `make_final_takes_over_in_a_sand_scene`;
  `the_stage_shows_the_final_where_it_is_made` (a made take of 2 s: at 1 s the picture is the take's moment, at 3 s
  the draft's); `water_finals_are_untouched_by_sand` (a Water scene's R1 tests still pass: run `final_tests`).
- [ ] **Step 2: Run** `cargo test -p bpe-studio sand_tests final_tests` and see the new ones fail.
- [ ] **Step 3: Implement** `SandFinal` per decision 13, step by step as `WaterFinal::by_itself_frame` reads; the
  room needed is `SandMake::room(&status)` = `grains_about * 64 bytes * seconds` (the S1 table's ~20 MB a scene
  second for a 1 px pour of 300,000 grains) until a book measured it.
- [ ] **Step 4: Run** the Step 2 command. PASS.
- [ ] **Step 5: Commit** "Sand S2: the Sand final makes itself".

### Task 11: The inspector's Sand knobs and Start from

**Files:**
- Create: `crates/bpe-studio/src/inspector/sand_presets.rs`
- Modify: `crates/bpe-studio/src/widgets/mod.rs` (`GridCx.knobs: Option<&KnobsOf>`, `pub struct Knob { log: bool,
  ends: Option<(&'static str, &'static str)>, readout: Option<String> }`, `KnobsOf = dyn Fn(&str, &Value) ->
  Option<Knob>`), `widgets/setting.rs` (draws them), `widgets/numbers.rs` (`NumberFeel.log`), `inspector/slots.rs`
  (Sand cards pass `sand_knobs`), `inspector/mod.rs` (the Start from row above a Sand's cards), `inspector/edits.rs`
  (`Edit::SandPreset(Preset)` as one undo step on every selected Sand); every other `GridCx { .. }` site gets
  `knobs: None`
- Test: `crates/bpe-studio/src/inspector/tests.rs` (add)

- [ ] **Step 1: Tests** (kittest): `a_sand_shows_its_knobs_with_ends_and_readouts` ("slippery", "grippy",
  "friction 0.60", "Sand, 3.0 px" are shown); `start_from_sets_the_six_knobs_in_one_undo` (Rocky: size 45, grip 0.7;
  one undo goes back to Beach); `grain_size_slides_on_a_log_scale` (the slider's middle is near 10 px:
  `sqrt(1 * 100)`).
- [ ] **Step 2: Run** `cargo test -p bpe-studio inspector::tests::sand` and see them fail.
- [ ] **Step 3: Implement** per decisions 20 and 21.
- [ ] **Step 4: Run** the Step 2 command and `cargo test -p bpe-studio widgets` (the grid's own tests). PASS.
- [ ] **Step 5: Commit** "Sand S2: Sand's knobs and Start from".

### Task 12: Notes, the look check, review and the pull request

**Files:**
- Modify: `docs/notes/sand.md` ("S2 as built", Aedan's 1 px decision recorded), `CLAUDE.md` (scene line: the Sand
  chooser tile; the `bpe-sand` crate-map line: "in the editor since S2"; the area index's Sand line names this plan)

- [ ] **Step 1:** `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] **Step 2:** The full-size look check of the four Sand scenes: `LOOK_OUT=<folder> LOOK_ONLY=sand LOOK_SECONDS=2
  cargo test --release -p bpe-kit --test full_size_look -- --ignored --nocapture`; open each picture and its 1:1
  quarters; look for shimmer in fine sand, gaps or seams at the rock, grains inside rock, banding in the back.
- [ ] **Step 3:** One review of the whole branch (a fresh reviewer, the spec and this plan beside it); fix what it
  finds.
- [ ] **Step 4:** Push the branch, open the draft PR (template headings), start "Refresh GPU pictures" on the branch
  for `golden-sand-take.txt`, check its commit's diff (only that file), wait for every check to be green, mark ready,
  merge.
- [ ] **Step 5:** Project memory: the Sand line updated (S2 merged, PR number); the thread's reply with the PR link.
