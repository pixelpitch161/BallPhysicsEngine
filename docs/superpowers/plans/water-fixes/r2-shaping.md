# Water fixes R2: shaping (plan)

> **For agentic workers:** built natively in one thread (Aedan's project rule: one Opus review per part, no approval
> stops after the design). Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** carving a Water course stops being one brush. Beside the brush the Carve strip gets **Box** (with a Corner
radius), **Oval**, **Polygon** and **Lasso**, each digging or filling as the brush does; **Fill area** flips a closed
region with one click; **Mirror** carves the other side of the course's middle too; **Whole course** offers Smooth
all, Clear to rock and Clear to open; **Working light** draws the course evenly lit while Carve is in hand. The New
Water scene page gets a second choice beside the look: the **starting room** (All rock, Open box, Tall jar, Wide
basin, Funnel into a jar, Stepped cascade, Zigzag), carved into the course when the scene is made.

**Architecture:** everything is still strokes on the Course's Carving card, applied in order into the `CarveMask`
(`bpe-kit modules/water/carve.rs`), so the physics, the drawing, the restart print, undo and the stage preview all
work as they do for the brush. One thing is added to a stroke: `Stroke.closed` (saved and hashed only when on, like
`square`) says its points are closed outlines and the stroke is their inside (even-odd) grown by `size`. Box, Oval,
Polygon, Lasso, Fill area and Smooth all make closed strokes; Mirror adds a mirrored twin of each stroke; the
clears and Smooth all replace the whole list as one undo step. The region and contour work (flood fill, marching
squares, blur, simplifying) lives in a new `modules/water/carve_region.rs`; the shape builders and the starting rooms
in new `modules/water/carve_shapes.rs` and `modules/water/rooms.rs`. The editor's tools are in `bpe-studio
water_mode/carve_tool.rs` (brush, strip, dispatch) and a new `water_mode/carve_shapes.rs` (the shape tools and
helpers).

**Tech stack:** Rust, egui 0.37 + kittest (`bpe-studio`), `bpe-kit`'s deterministic maths (`bpe_core::maths::Maths`).

**Design:** `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, section "R2: shaping". Hand-over:
`/mnt/project-files/ballphysics/water-fixes/handover.md` ("R2"). Aedan's picks on the review page: `c-shapes`,
`c-rooms`, `c-helpers` all "do", no notes.

## Global constraints

- Balls scenes byte for byte unchanged; no physics golden or pinned picture moves (a stroke without `closed` saves
  and hashes as before, and no golden scene carves).
- Editor colours only from `style/` tokens (`no_panel_names_its_own_colour`); the chooser's room pictures are scene
  colours (the look's swatch and `style::chooser::WATER_BACK`) mixed with `Color32::lerp_to_gamma`, never a new
  literal colour.
- Every control named for kittest (`labelled_by`, or `widget_info` on painted buttons); no `ComboBox`.
- `bpe-kit` uses `bpe_core::maths::Maths` (`det_sin_cos`, `det_exp`), never the platform's; the closed-stroke
  maths uses only `+ - * /`, `sqrt`, comparisons and a `total_cmp` sort, so it is the same on every platform.
- Sibling parts run at the same time: R1 (`draft`, `final_job`, `final_ui`, `stage.rs` status), R3 (`look.wgsl`,
  `looks.rs`, `look.rs`, `stage.rs` lamp marks, maybe `look_now`), R4 (`bpe-water drops/`). R2's edits in shared
  files stay small: `stage.rs` gets three short calls (the strip call, the working light, the mirror line), not a
  rewrite. `things/water/mod.rs` gets `start_water_scene_in` beside `start_water_scene` (R3 was told, 2026-12-01).
- No exe built or installed. No new built-in scenes (the starting rooms are carving, not scenes). No demo videos.
- Test only what R2 adds or changes; one push and the full CI at the end.

## Decisions

1. **Shapes are strokes.** A shape is a `Stroke` with `closed: true`: its `points` are one or more rings, each ring
   written closed (it ends with its own first point repeated; a last ring left open closes by itself), and the
   stroke covers what is inside the rings by the even-odd rule, grown by `size` (world px; 0 is the outline itself).
   `softness` and `erase` mean what they do for the brush (`k = softness × size`; `erase` is Fill). `square` is
   ignored on a closed stroke. Nothing else about how a course is stored changes: old scenes load and carve exactly
   as before, and an old editor reading a closed stroke ignores the field (serde default) and would draw a line
   along the outline (no backward-compatibility promise yet, and old editors never read new files).
2. **Rings, not bridges.** Holes are rings, so Fill area and Smooth all are exact for rooms inside pillars inside
   rooms. The builders (`carve_shapes::outline`, `rings_stroke`) never repeat a ring's first point inside it, so a
   ring can't end early.
3. **Box corners:** the box's outline is the box inset by the Corner radius `r` and the stroke grows it by `r`, which
   is exactly a rounded box. `r` is kept to half the shorter side (then the inset box is a line or a point and the
   grow makes a stadium or a disc).
4. **Ovals** are outlines of `n` points, `n` from the larger radius so the outline is within 0.25 px of the ellipse
   (`n = clamp(ceil(π / acos(1 − 0.25 / r)), 16, 256)`), made with `det_sin_cos` (the rooms are made in the kit).
5. **Evaluating a closed stroke** (`CarveMask::apply`, `CarvePaint`): over the box of its points plus the usual
   reach (`size + k + BAND + STEP`), the distance to the nearest ring edge (each edge visits only the samples within
   the reach of it), the inside by crossings along each sample row (sorted with `total_cmp`), `g = size ± distance`.
   Combined with the course as every stroke is (`Brush::combine`). A closed stroke with `size` 0 is allowed (the
   brush needs a radius above 0).
6. **Painting a shape shows exactly what letting go gives.** `CarvePaint` keeps each of its strokes' own shape (one,
   or two with Mirror) and combines them in order, so the preview equals `apply` of the strokes one after another.
   An open stroke still grows a segment at a time; a closed one is worked out whole each time it changes (cheap: a
   box is four edges, a lasso of 400 points about 0.3 M distance checks).
7. **Mirror** is about the course's middle (`x = 0`), which is the shot's middle where a new scene's camera is. Not
   the camera's shot at the playhead: with Follow or a Camera path that line would move while carving. A dashed line
   down the course shows it while Mirror is on and Carve is in hand. Every stroke a Carve action adds gets its
   mirrored twin in the same undo step (`carve_shapes::mirrored`: `x → −x`); a stroke on the line overlaps its twin,
   which changes nothing. Whole-course actions don't mirror (they act on everything).
8. **Fill area flips the region under the click:** rock joined to the click is dug out, open room joined to it is
   filled in (Dig | Fill and Alt don't apply to it; the strip says so). Regions are the mask's samples of one kind
   joined side by side (4-connected), the course's edge counting as rock. The new stroke is the region's rings
   (marching squares at the zero crossing, saddles split so diagonal samples stay apart), simplified to within
   0.3 px, grown by `STEP / 2` (2 px) so no hairline is left where the old face was (the grow reaches only into the
   other kind, which the stroke turns into the same thing). Clicking the rock that reaches the course's edge digs
   everything but the rooms open: allowed, one undo step.
9. **Smooth all** blurs the mask (Gaussian, σ = the amount, 1 to 48 px, 8 by default, `det_exp` weights, the course's
   edge included) and replaces the carving with one closed dig stroke of every zero crossing of the blur (even-odd
   of all of them is the open area exactly), grown by 0. One undo step. Straight faces stay put; corners round by
   about σ; an opening narrower than about 2.5 σ can close (so the default 8 px keeps 24 px openings; the amount is
   beside the button). Nothing carved: it says so and does nothing.
10. **Clear to rock** sets the carving to no strokes; **Clear to open** to one closed dig stroke of the course's
    outline pushed `BAND` past it. Each is one undo step and adds the Carving card to a Course from before it, as the
    brush does.
11. **Working light** (on by default, the editor's own): while Carve is in hand the stage's look gets
    `light = LightLook { quality: kept, ..LightLook::default() }` (Ambient 1, no shafts) and no lamps. It is applied
    only to the stage's look in `stage::water`, after `look_now`; finals, exports, Grade mode and the Shot view's
    picture made for the video never see it. The scene is not changed.
12. **The tools' keys:** Alt does the other of Dig and Fill (as the brush), so in Carve Alt does not hold the grid
    off; Shift keeps a box square and an oval round (from the pressed corner), and a polygon's next edge on the
    top bar's angle step (`grid.angle`); corners land on the grid when the top bar's snapping is on; the brush and
    the lasso never snap. Polygon: a click adds a corner, a double-click or Enter (not while typing) or a click on the
    first corner ends it (three corners at least, else it is dropped), Escape drops it, Alt held at its first corner
    makes it Fill. Box, Oval, Lasso: Alt held when the press starts. Escape drops any of them mid-way; switching shape
    or tool drops it.
13. **While dragging** a box or an oval the stage shows its size ("240 × 360 px") in a pill by the pointer; a polygon
    shows its next edge ("180 px, 45°"). The shape's outline is drawn over the preview.
14. **Starting rooms** (`rooms::StartingRoom`) are lists of shapes for one screen (1080 × 1920, centred), scaled
    evenly to a course of another size (a new scene is always one screen). Carved into the Carving card by
    `start_water_scene_in` **before** the look is applied (R3's lamps can then find the room). Not saved as a choice:
    the scene just has those strokes. The page shows each room as a little picture of its actual mask in the picked
    look's swatch colours (an egui texture cached per room and look).
15. **The strip** (Carve): the six tools as painted icon buttons (Brush, Box, Oval, Polygon, Lasso, Fill area, each
    named and with a hover line), Dig | Fill (not for Fill area), the tool's own settings (Brush: Size, Hardness,
    Round | Square, Straight, Smooth; Box: Corner; Fill area: one line saying what a click does), then Mirror,
    Working light and a **Whole course…** menu (Smooth all by N px, Clear to rock, Clear to open). It must take no
    more rows than today's strip at the same stage width with the Brush picked (measured in a test at 700 and
    1000 px); "Brush size" becomes "Size" if needed to get there.

## Edge cases

- A box or oval smaller than 1 px either way, or a polygon or lasso with under three distinct points: nothing is
  carved and nothing goes on the undo list.
- A press outside the course (in the Shot view, outside the shot) does nothing, as for the brush.
- An undo made while a shape is being dragged is kept: the shape goes on the carving as it is when let go.
- Mirror on with a shape crossing the middle: both carve; the overlap is harmless.
- A course of several screens: Mirror's line is still `x = 0`; a starting room is only made for a new (one-screen)
  scene, scaled evenly if the course were ever another size.
- Fill area on an all-rock course: the one rock region reaches the edge; digging it opens the course (as Clear to
  open). On an open room with an island holding a chamber: only the room fills.
- Smooth all at the largest amount on a course of thin channels can close them (undo brings them back).
- Lasso points closer than 2 screen points are skipped; a lasso point equal to its first point is skipped (rule 2).
- Big courses (part 9, up to the card limits): flood fill, blur and marching squares are linear in samples; a 3 × 3
  course is 1.2 M samples, well under a second.

## Not to do

- No new value type, no cut things, no editable shapes on the rail (not picked), no carving from pictures or words.
- No change to the brush's strokes, `CarveMask`'s sampling, `STEP` or `BAND`, the solid field, the physics, the
  look drawing or any shader.
- Don't touch `apply_look`, `looks.rs`, `look_now`'s light-quality lines or the lamp marks (R3), the draft or final
  code (R1), `drops/` (R4).
- Don't make the strip taller than it is today; don't add a third chooser page.
- Don't commit the measuring scratch tests.

## Tasks

### Task 1: closed strokes (`bpe-core value.rs`, `bpe-kit modules/water/carve.rs`)

- [x] `Stroke.closed: bool` (`#[serde(default, skip_serializing_if = "is_false")]`), in `Default`, hashed only when on
  (as `square`). Doc: "Water carving: the points are closed outlines and the stroke is what is inside them".
- [x] Update the few literal `Stroke { .. }` without `..Default::default()` (value.rs tests, `look/layers/gpu.rs`,
  `paint/brush.rs` test, `carve_tool.rs`, `tests/water_draft.rs`).
- [x] `carve.rs`: `Brush::of` allows `size == 0` when `closed`; `fn rings_of(points) -> Vec<Vec<Vec2>>` (decision 1);
  `fn shape_inside(&self, rings, size, reach, area) -> Vec<f32>` (decision 5); `apply` takes the closed path.
- [x] `CarvePaint` holds `strokes: Vec<Stroke>`, `gs: Vec<Vec<f32>>`, `mirror: Option<f32>`;
  `start_mirrored(base, stroke, mirror)`, `start` = no mirror; `push` (open: a segment each; closed: worked out
  whole); `reset`; `stroke()` (the first) and `strokes()`.
- **Checks:** `value.rs` test that `closed` saves and hashes only when on; carve tests: a closed box digs a box
  (distance at a face's middle, a corner, inside, outside within 0.6 px), a rounded box's corner is `r` from the
  inset corner, a ring inside a ring leaves the hole rock, a closed Fill puts rock back, `size 0` is allowed for
  closed only, painting a closed stroke and a mirrored open or closed stroke equals building the strokes one after
  another (to 1e-4), an empty or one-point closed stroke does nothing odd (a dot of its grow).

### Task 2: shape builders and regions (`modules/water/carve_shapes.rs`, `carve_region.rs`)

- [x] `carve_shapes`: `box_stroke(a, b, corner, fill)`, `oval_stroke(a, b, fill)`, `outline_stroke(points, grow,
  fill)` (drops repeats of the first point and closes it), `rings_stroke(rings, grow, fill)`, `mirrored(&Stroke, x)`,
  `course_outline(size)` (for Clear to open).
- [x] `carve_region`: `CarveMask::region_at(p) -> Option<Region { open, rings }>` (flood fill + marching squares +
  simplify), `CarveMask::smoothed(by) -> Strokes` (blur + contours of all), `fn simplify(ring, tol)` (Douglas-Peucker
  on a closed ring), the marching-squares walk shared by both.
- **Checks:** an oval's outline is within 0.3 px of the ellipse; a box with too big a corner is a stadium; a dug
  ring's inside is a rock region whose stroke digs it (the mask then open across, within 0.6 px of a single dig);
  filling an open room puts it all back to rock (no sample above 0 in it); a room with an island holding a chamber:
  filling the room leaves the chamber open; region rings are within 0.5 px of the faces; Smooth all keeps a
  straight face within 0.5 px, rounds a square room's corner (distance at the corner point grows by at least 2 px
  at σ 8), keeps a 24 px opening open at σ 8; an all-rock course has no region rings for open and smoothed is empty;
  `mirrored` twice is the stroke.

### Task 3: starting rooms (`modules/water/rooms.rs`, `things/water/mod.rs`)

- [x] `StartingRoom` { AllRock, OpenBox, TallJar, WideBasin, FunnelIntoJar, SteppedCascade, Zigzag }, `ALL`,
  `title()`, `words()`, `strokes(size) -> Strokes` (shapes for one screen, scaled evenly round the middle):
  - Open box: dig a box 60 px in from every edge, corners 40.
  - Tall jar: an open band at the top (y −900 to −520), a neck 220 wide down to −330, a body 520 wide down to 880 with
    120 corners.
  - Wide basin: the room's top (to y 0, corners 40) and a box to y 560, then an oval 960 × 600 round (0, 560): a
    wide bowl for a floor.
  - Funnel into a jar: an open band at the top, a funnel from 960 wide at y −640 to 120 wide at y −260, a spout to
    y −60, a jar 600 wide down to 880 with 100 corners.
  - Stepped cascade: the open box, then rock steps from the left (four treads 300 px apart, each with a 30 px lip at
    its front), leaving a pit 220 wide at the right.
  - Zigzag: the open box, then four slanted shelves filled with a 40 px round brush, from the left and right walls
    in turn, each stopping 240 px short of the other wall and falling about 160 px across.
- [x] `things::water::start_water_scene_in(reg, look, room, name)`: the bare scene, the room's strokes on the
  Course's Carving card, then the Liquid and `apply_look` as now; `start_water_scene` calls it with All rock.
- **Checks:** every room but All rock carves, all its open samples are one region, (0, −800) is open (a pour at the
  top has room), and the strokes are finite; All rock carves nothing; `start_water_scene_in` carries the strokes,
  resolves without problems and saves and loads; the same room twice gives the same strokes.

### Task 4: the editor's shape tools (`bpe-studio water_mode/carve_tool.rs`, new `carve_shapes.rs`)

- [x] `CarveBrush` gains `tool: CarveTool { Brush, Box, Oval, Polygon, Lasso, FillArea }`, `corner`, `mirror`,
  `working_light` (true), `smooth_by` (8).
- [x] `Painting` gains the tool and, for a polygon, its corners; `paint()` dispatches by tool; the brush code keeps
  its behaviour and now starts `CarvePaint::start_mirrored`. Letting go puts every stroke of the paint on the card in
  one undo step (`carve`).
- [x] Box, Oval, Lasso (drag), Polygon (clicks), Fill area (click) per decisions 8, 12 and 13; the outline and the
  size pill; the crosshair at the landing point for shape tools (the brush keeps its circle).
- [x] The strip (decision 15) with painted icons; the Whole course menu; Smooth all, Clear to rock, Clear to open.
- [x] `stage.rs`: the strip call takes the studio; after `look_now` in `water()`, `carve_tool::working_light`; the
  mirror line drawn with the other Carve marks.
- **Checks (kittest, `water_mode/carve_tests.rs`):** each tool is on the strip and picking it shows its settings;
  a Box drag makes one closed stroke with the dragged corners (and snapped ones with the grid on), Shift a square,
  Alt a Fill, Corner a rounded one, one undo step; an Oval drag and Shift a circle; a Polygon of three clicks and a
  double-click (and Enter, and a click on the first corner) ends as one stroke, Escape drops it, two corners carve
  nothing; a Lasso drag; Fill area digs a dug ring's inside and fills an open room; Mirror makes the twin for the
  brush and a box, in one undo step, and the preview equals the result; Smooth all, Clear to rock and Clear to open
  are one undo step each and undo back; the working light takes the lamps away and sets Ambient 1 only with Carve in
  hand, and never changes the scene; the strip's rows with the Brush at 700 and 1000 px wide are no more than before.

### Task 5: the New Water scene page (`water_mode/chooser.rs`, `app/files.rs`)

- [x] `Chooser.room` and `NewScene.room` (All rock by default); the look page gets a "Start from" row of seven room
  tiles (picture of the room's mask in the look's colours, title, hover words); double-click a room creates.
- [x] `new_scene` calls `start_water_scene_in`.
- **Checks:** the page shows the seven rooms, All rock picked first, picking Tall jar and creating gives a
  `NewScene` with it; `answer_chooser` with a room gives a scene whose carving is the room's strokes.

### Task 6: notes, full checks, review, merge

- [x] `docs/notes/water.md` "R2: shaping (as built)"; this plan's "As built".
- [x] `cargo fmt`, clippy with warnings as errors, the focused tests; push; one Opus review; fix; full CI green;
  merge; message the coordinator (R2 unblocks R5).

## As built

Built as planned, with these changes (the full picture is in `docs/notes/water.md`, "R2: shaping"):

- **Fill area joins, not grows** (decision 8): `Region::flipped()` is a closed stroke of the region and everything of
  the other kind touching it (`Region.joined`), grown by 0, instead of the region's own rings grown 2 px. Growing
  left a 2 px dip in the distance field where the old face was (the max of two distance fields underestimates inside
  their union), which the water would feel as a face. The joined outline keeps every remaining face where it was and
  gives the old face's place the joined area's own distance (tests check 24 px there on a ring 24 px wide).
- **Fill area with Mirror** flips the area under the mirrored click on the course after the first flip, and only when
  it is still of the kind clicked, instead of mirroring the first flip's stroke (which, as a stroke of everything the
  area joins, would carve the mirror image of the whole room on an uneven course).
- **The strip** (decision 15): Dig | Fill became one Fill toggle, Round | Square one Square toggle, "Brush size"
  "Size", the icons 22 px, and Mirror and Working light went into the **Helpers…** menu with Smooth all and the
  clears ("Whole course…" would have read as the top bar's Whole course switch). With them on the strip it took a row
  more than before at every width; now it takes the same rows as before at all seven widths measured.
- **Working light** is applied to the draft's look only (not the Final view's picture of the final) and never in
  Grade mode, whose stage draws through the same `stage::water`.
- **The chooser's room tiles** are 90 px wide, seven in one row under the looks, the words on hover.
- **After review**: closed strokes use the nonzero winding rule instead of even-odd (a mirrored frame kept its hole
  only by luck of direction before; rooms and holes now run opposite ways), and a lasso or polygon that crosses itself
  is untangled when let go (`CarveMask::untangled`), because the distance to all its edges left a face inside the open
  area where it crossed. A polygon ends on a double-click only on its last corner (egui calls any two quick clicks a
  double-click), an unfinished polygon is rebuilt after an undo, a double-click on Fill area flips once, and the
  restarted draft's look gets the working light too.
