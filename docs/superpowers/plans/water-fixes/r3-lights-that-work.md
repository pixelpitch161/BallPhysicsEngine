# Water fixes R3: lights that work (plan)

Design: `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, section R3. Review page with the owner's
picks: the Water mode review of 2026-12-01. One pull request, one merge, from branch `claude/project-thread-0237ai`.

Sibling parts R1 (draft and final: `bpe-studio/src/water_mode/{draft,final_job,final_ui,stage}.rs`,
`bpe-kit/src/modules/water/scene.rs`), R2 (`carve_tool.rs`, `solid_edit.rs`, `chooser.rs`, a starting-room helper in
`bpe-kit/src/things/water/mod.rs`, one line in `stage.rs::water()` for the Carve tool's working light) and R4
(`bpe-water/src/drops/`) run at the same time. R3 keeps its edits in their files small and local: in `stage.rs` only
`look_now`, `lamp_marks` and the lamp marker paint, in `solid_edit.rs` one call at the top of `select`. New code goes
in new files. `LightLook`'s new field defaults to the neutral white, so R2's working light stays even.

## What the glitches are (systematic debugging, before any fix)

Each was reproduced with drops laid by hand on the software card (a throwaway test, not committed), comparing the
light map with one input changed at a time.

1. **Specks in still water.** They are the Look's Bubbles' *fizz* (`fizz_at` in `look.wgsl`): a lattice of small
   bubbles drawn wherever the water is deep enough and *still* (`FIZZ_STILL` fades fizz out in fast water, so still
   water has the most). Nothing ties a bubble to air or churn, so a calm pool is dotted everywhere and reads as dust.
2. **Pale curtain under a film that meets a pool** (and the pale streaks down both pool edges under Strip lamps).
   They are caustics. A drop-sized lump on the surface (16 px across) throws a bright streak straight down to the
   floor 400 px under it, with Caustics 1, and nothing with Caustics 0; mid-pool lumps do the same, the walls only
   collect the lumps (films land there). Cause: `caustic_at` reads the surface's curve blurred over `depth x seen`
   (the lamp's size), and a lump blurred wider is a weaker lens with a longer focal length, so every depth finds
   itself near the lump's focus: a lump focuses at all depths at once instead of at one depth (about 45 px for an
   8 px lump) and spreading out past it. A second, smaller cause: the amount's coarse levels count rock as empty, so
   where a pool meets a wall its top reads as a rounded corner, which is a lens too.
3. **Shadow line in Paint on paper.** Not the ramp's tip: a lone drop of paint thrown up (too small to draw) casts
   it. Two paint drops under a Sun with Shadows off and Softness 1 cast a fully black line 16 to 24 px wide that runs
   over 600 px. Cause: liquid takes light away as `exp(-sigma x amount x step)`, and an opaque liquid's sigma (21 to
   63 a px) is so large that even a lone drop spread thin over a coarse level stops all of it; a few drops are a
   wall to the light, the line keeps the coarse level's width, and liquid shadows never soften with the lamp's
   Softness the way solid shadows do. (Water's own lone drop takes about 1 %, so it never showed.)
4. **Hard shadow blocks under a Strip.** A Strip is marched as one ray to the nearest point of its line. A point
   whose one ray hits a block is fully dark, so the shadow is the block's full width at every Softness (0, 0.3 and
   1 measured the same: 0.32 to 0.0 within 25 px), where a 400 px strip should leave a penumbra about 300 px wide.
   The soft term only darkens near misses; it can't lighten a point whose ray is blocked.

And for the fixes: **the Sun in a closed room** is dark because its ray runs to the *course's* edge
(`to_edge(p, -aim)` against `lu.course`), through the rock roof.

## Decisions

1. **Lamp position**: a Lamp keeps its place in `transform.position` (its *place*), and its Lamp card gets a
   **Motion** group like a Piece's Moves card: **Position** (`offset: Vec2`, keyframable, "How far it is from its
   place.") and **Rides on** (`rides: Target`, default `Target::Me`, shown as "Itself": stays where it is). The lamp
   is at `transform.position + offset(time)`. A Target naming a Piece or Wall (Thing, or the first enabled Piece or
   Wall a Tag or Kind names, in scene order) that moves (Keyframed or Driven) carries the lamp: the lamp's place and
   aim are as at the part's start and go where the part takes them (its turn turns the aim; its scale is ignored).
2. **Carrying** is done by the drawing, from the parts' texture maps it already has (`LookDraw::textures`, from
   `Movers::textures`, `[a, b, tx, ty]` taking a world point now to the point at the start): `Lamp.rides:
   Option<u16>` is the part's owner number (its index among the enabled Pieces and Walls in scene order, plus 1, the
   same as the drawing's materials and the draft's movers), and `LookDraw::draw` moves the lamp with the inverse map:
   `p_now = [[a, b], [-b, a]] (q - t) / (a^2 + b^2)`, `aim_now = aim - atan2(b, a)` (degrees). No map for its owner
   (the part is still): the lamp stays. The stage's markers do the same from the draft's poses.
3. **Kinds**: `LampKind::Point` is added last (saved by name). Shader kind code 3; light all round, falling off
   with Reach, shadows soft by Softness like a Spot.
4. **Reach and Falloff** (Spot, Strip, Point; not Sun): `reach: f32` (px, default 600, range 1 to 1e9, span 50 to
   3000), `falloff: LampFalloff { Gentle (default), Real, Soft, Linear, None }`. Gentle is today's light,
   `reach / (reach + d)`, so a lamp with the defaults is lit as before. With `x = d / reach`: Real `w = 1 - x^4`,
   `w^2 / (1 + 16 x^2)` (the Balls' Real), Soft `(1 - x^2)^2`, Linear `1 - x`, None 1; these four are 0 past Reach.
   Code in `more.y`: Gentle 0, Real 1, Soft 2, Linear 3, None 4.
5. **Cone edge** (Spot only): `cone_edge: f32` in degrees, default 9 (today's default edge: Softness 0.3 times half
   of Spread 60), range 0 to 180, span 0 to 90. The edge is centred on the cone's side as today:
   `smoothstep(half - edge/2, half + edge/2, angle)`, at least 0.5 degrees. **Softness** then softens only the
   shadows (and a Strip's facing edge); its help line becomes "How soft its shadows are." The ready looks that set a
   Softness other than 0.3 also set the Cone edge that gives the same edge as before (Lamp-lit rock: 0.4 x 35 = 14).
6. **Shadow colour and Shadow strength** (every kind, shown when Shadows is on): `shadow_colour: Color` (black) and
   `shadow_strength: f32` (1, range 0 to 1). The lamp's light at a point is multiplied by
   `mix(1, shadow_colour, (1 - vis) x strength)` instead of `vis` (the Balls' rule): the defaults give `vis`, as
   today. Liquid's own shadow (its colour taken away) is not tinted.
7. **Ambient colour** on the Light card: `ambient_colour: Color`, default white, keyframable. The shader's ambient
   becomes `lu.ambient.rgb = linear(colour) x Ambient` wherever it lights something; `lu.light.x` keeps the amount
   for the places that use it as a number. White keeps every picture as it is, and R2's working light
   (`LightLook::default()`) stays even.
8. **Flicker** (every kind): `flicker: f32` (Amount, 0 to 1, default 0, keyframable), `flicker_speed: f32` (Speed,
   default 8, keyframable) and `flicker_seed: u32` (Seed, default 0). Worked out on the CPU in `look_of` with the
   Balls' `things::light::draw::flicker(time, amount, speed, FlickerStyle::Candle, seed)`, which is pure in time, so
   every frame drawn again, scrubbed or exported is the same; it multiplies Brightness.
9. **Sun from outside**: `Look.sun_from: Option<(Vec2, Vec2)>`, the box the Sun's light comes into (world lo, hi).
   `look_of` sets it to the shot at that time (the Camera's place and Zoom, keyframes read at `time`); the editor's
   stage sets the shot it follows (`follow::shot_at`), and the exports (`bpe-cli` `water.rs`, `water_clip.rs`) set
   the view they draw (their view is the shot, following). `None` (tests, old callers) is the course's box, as
   today. In the shader the Sun's ray starts at that box's edge on its side and comes in through any rock it meets
   there: from the edge the march goes inward while it is in the course's rock (owner 0, sphere-stepping inside
   the rock by its depth), and the light starts where it first comes out into open space. Rock further in, every
   Piece and Wall (owner over 0, glass tints) still cast its shadows. (This makes the spec's decision work in the
   real scenes, where a band of rock shows inside the shot's edge: starting at the shot's edge alone would still be
   blocked by that band.) The soft term ignores the last stretch where the nearest face is the one the light came
   out of (`dist - t <= 1.5 d`), so the room's ceiling doesn't darken the room.
10. **Strip shadows**: a Strip is marched as four rays, to the middles of its four quarters (each clamped to its
    facing side as today), each weighted a quarter with its own falloff and facing, each soft with
    `k = min(k_soft, dist / (length / 8))` (a quarter's angular half-size), so the penumbra is the strip's width.
    Four marches cost four times one; only Strips pay it.
11. **Liquid shadows soften like solid ones** (the shadow line): (a) a march step takes the share of light a
    liquid's lumps can cover, `sigma_eff = a x mix((1 - exp(-sigma w)) / w, sigma, smoothstep(0.25, 0.75, a))` per
    colour, with `a` the amount at that level, `sigma = rgb / a`, `w` half a cell (a drop's spacing). For water
    (`sigma w` about 0.02) this is the same light; a body of any liquid (`a` near 1) is as dark as before; a few lone
    drops of paint take only what they cover. (b) The level the march reads grows with the lamp's size as well as
    with the step: `level = log2(max(step, t / k_soft) / cell)`, so a lone drop's shadow widens and fades with
    distance as a solid's soft shadow does, and stays sharp under a sharp lamp.
12. **Caustics**: the focal length comes from the surface's own curve (`bend_at(q, 12)`, the finest the lens reads),
    and the lamp's size washes the caustic out by how much of that curve survives the blur it sees:
    `c = mix(1, c_fine, clamp(kappa_blur / kappa_fine, 0, 1))`. A wave wider than the blur keeps its caustics (the
    ratio is near 1); a lump focuses just under itself, spreads past its focus and fades, and no streak reaches the
    floor. The lens also fades within 12 px of a solid (`smoothstep(0, 12, field_at(q))`): the amount's edge
    against rock is not the water's curve.
13. **Fizz from churn and air**: a fizz bubble is drawn only as much as its birth point (below it, where it was
    born: `w + (0, FIZZ_RISE x age x life)`) is churned (`churn_at(birth, 2 x FOAM_REACH).spread`, from 0 at
    `FOAM_CHURN.x / 2` to all at `FOAM_CHURN.x`) or holds trapped air (the splats' air there, when it is in the
    picture). The bubbles are 0.6 of the Bubble size. Still water with no air shows none. The trapped air's own
    bubbles (the pockets) are unchanged.
14. **Lamp in rock (F1)**: `things::water::lamp_in_rock(scene, resolved, id, time) -> bool`: a lamp that isn't a
    Sun, has Shadows on, and whose place now (with its Position and carried by its part, at `time`) is inside the
    carved rock (`mask_for(size, strokes).at(p) < 0`) or inside a Piece or Wall that isn't glass (its body at its pose
    at `time`). The stage draws a red ring and a cross on its marker; its inspector shows a line in the Lamp card's
    header area: "This lamp is inside rock and lights nothing."
15. **A look's lamps in the open (F2)**: `apply_look` places each lamp at the open place nearest its share of the
    shot: searched on an 8 px grid in growing squares out to the shot's size, first at least 24 px from rock and
    pieces, then 8 px, then any open point. With no open place at all (a scene that is all rock), the lamp is put at
    its share and marked with a hidden flag `waits_for_room` (a Lamp card setting never shown: `when = "thing=none"`).
    The stage settles waiting lamps on the first frame the course has an open place: each goes to the open place
    nearest where it is, and its flag is cleared, in the same frame as the carve that made the room (one undo step
    with it). Moving a lamp (on the stage, by a handle, or its Position in the inspector) clears its flag, so a lamp
    the owner has moved is never moved again.
16. **Dim the room (F4)**: a Lamp's inspector shows, when the scene's Ambient (at the playhead) is 1 or more and it
    is the scene's first enabled lamp, the line "The room is fully lit (Ambient 1), so this lamp barely shows." and a
    button "Dim the room so this lamp shows": `Edit::DimTheRoom` sets the Light card's Ambient to 0.25 (a key at the
    playhead if Ambient is keyed). Nothing changes unless it is pressed.
17. **Quality while a light setting is dragged (F5)**: the stage keeps a note of the press (`WaterStage::held:
    Option<Held>`): at the press, the look without its lamps and Light card, the course's preview version and the
    playhead. While the press lasts, the light drops to Draft only once something else differs from that note (the
    rest of the look, the course, or the playhead when it is not playing). So dragging a Lamp's or the Light card's
    setting, a lamp on the stage or its handles keeps the quality; moving a piece, carving or scrubbing drops it as
    before (from the frame it first changes, which costs one frame at full quality). `look_now` keeps its signature.
18. **Handles** (new file `water_mode/lamp_handles.rs`): for the picked Lamp, screen handles like the Piece's.
    Spot: a dot at the cone's tip (drag to aim: Aim = angle from the lamp), two dots at the ends of the cone's sides
    (drag either for Spread: twice the angle from the aim), a ring at Reach (drag for Reach). Point: the Reach ring.
    Strip: dots at both ends (drag for Length, symmetric, and Aim stays), a tick out from the middle (drag to aim),
    the Reach ring. Sun: an arrow tip (drag to aim). Every handle writes with `set_or_key` semantics (a key at the
    playhead when keyed, else the value), Shift snaps aims to 15 degrees. `solid_edit::select` asks
    `lamp_handles::grab_at` first (one call), and `lamp_handles::paint` draws them.
19. **Dragging a lamp**: the marker drag keeps writing `transform.position`, except when its Position is keyed (then
    it keys Position at the playhead as `where - place`) or it rides a part (the place is un-carried first). It
    clears `waits_for_room`.
20. **Rotation**: `placement.rs` leaves out Rotation for a Water scene's Lamp (it never did anything).

## Files

### bpe-water

- `src/draw/look/inputs.rs`: `LampKind::Point`; `LampFalloff { Gentle, Real, Soft, Linear, None }`; `Lamp` gains
  `reach: f32` (600), `falloff`, `cone_edge: f32` (degrees, 9), `shadow_colour: [f32; 3]` (black),
  `shadow_strength: f32` (1), `rides: Option<u16>`; `LightLook` gains `ambient_colour: [f32; 3]` (white); `Look`
  gains `sun_from: Option<(Vec2, Vec2)>`. Defaults are the cards' defaults (the existing tests keep their meaning
  with `..Lamp::default()`).
- `src/draw/look/numbers.rs`: `LampU` gains `more: [f32; 4]` (reach, falloff code, cone edge in radians, shadow
  strength) and `shade: [f32; 4]` (linear shadow colour, 0); `LookU` gains `sun: [f32; 4]` and `ambient: [f32; 4]`
  after `time`; `look_u` fills them (sun: `sun_from` or the course box). Kind code 3 for Point. A function
  `carried(lamp, textures) -> Lamp` (pure; unit-tested) does decision 2.
- `src/draw/look/mod.rs`: `draw` carries the lamps (`carried`) before `look_u`.
- `src/shaders/look.wgsl`: `LampL` and `LU` as above; `lamp_light` rebuilt as geometry plus a `march` function
  (one ray: vis, glass tint, tau, caustic); Point kind; Reach and Falloff; Cone edge; Strip's four rays; Sun's box
  and its way in through the roof; shadow colour and strength; liquid's `sigma_eff` and the level from the lamp's
  size; `caustic_at` with the fine focal length, the blur ratio and the wall fade; `lamp_way` for Point; ambient
  colour where ambient lights (`back_lit`, `composed`, `fs_extra`); fizz from its birth point's churn and air.
- `tests/look.rs`: new tests (below); test 21 (a lone drop's whole shadow) rewritten to the new rule.

### bpe-kit

- `src/modules/water/look.rs`: `LampKind::Point`; `LampFalloff`; `LampCard` gains `reach`, `falloff`
  (`when = "kind=spot or kind=strip or kind=point"`), `cone_edge` (`when = "kind=spot"`), `shadow_colour`,
  `shadow_strength` (`when = "shadows"`), `offset` (label Position, group Motion, keyframe), `rides` (Rides on,
  group Motion), `flicker`, `flicker_speed`, `flicker_seed` (group Flicker; speed and seed `when = "flicker"`),
  `waits_for_room` (hidden). `WaterLightCard` gains `ambient_colour`. Softness's help line changes.
- `src/things/water/look.rs`: `look_of` passes the new fields, the lamp's place now (`place + offset`), its owner
  (`rides`), its flicker, the sun box (`shot_box(scene, reg, time)`); new `pub fn lamp_place(scene, resolved, id,
  time) -> Option<(Vec2, Option<u16>)>` (place with Position, and owner) used by the kit and the stage;
  `lamp_in_rock`.
- `src/modules/water/looks.rs`: Lamp-lit rock's rows set Cone edge 14; `apply_look` places lamps in the open and
  flags them (decision 15); `pub fn settle_lamps(scene, reg) -> bool` (moves waiting lamps once there is room;
  false when nothing moved); the test `each_look_writes_its_row` checks a carved scene's lamps sit at their shares
  and an all-rock scene's lamps wait.
- `src/things/water/mod.rs`: the Lamp's help line names Point ("A light in the course: a spot, a point, a strip or
  the sun.").

### bpe-studio

- `src/water_mode/stage.rs`: `look_now` reads `studio.water_stage.held` (decision 17) and sets `sun_from` to the
  followed shot; `lamp_marks` draws Point (a small ring of rays) and the in-rock mark, from the lamp's place now;
  `placed()` gives a lamp's place now (`lamp_place`, carried by the draft's poses).
- `src/water_mode/held.rs` (new): `Held` and `update(studio)` (called once a frame where the stage updates its
  preview) for decision 17.
- `src/water_mode/lamp_handles.rs` (new): decision 18, plus the lamp drag of decision 19 (`drag_lamp`), and
  `settle(studio)` calling the kit's `settle_lamps` once a frame when any lamp waits.
- `src/water_mode/solid_edit.rs`: one call to `lamp_handles::grab_at` before the solids' handles, and the lamp
  branch of the marker drag goes through `lamp_handles::drag_lamp`.
- `src/water_mode/mod.rs`: the new modules; `WaterStage` gains `held` and `lamp_grab`.
- `src/inspector/water_lamp.rs` (new): the in-rock line and the Dim the room note and button, shown after the header
  for a Water Lamp; `inspector/mod.rs` calls it (beside `use_liquid::menu`); `edits.rs` gains `Edit::DimTheRoom`.
- `src/inspector/placement.rs`: no Rotation row for a Water scene's Lamp.

### bpe-cli

- `src/water.rs`, `src/water_clip.rs`: the look's `sun_from` is the view they draw.

### docs

- `docs/notes/water.md`: an "R3 as built" section.
- This plan's "As built" section at the end.

## Edge cases

- A lamp with Brightness 0 is left out as today (and its flicker is irrelevant).
- More than 16 lamps: as today, the first 16 lit.
- Reach under 1 px is taken as 1. Falloff past Reach is 0 for all but Gentle (Gentle never ends, as today).
- Cone edge 0: half a degree, so the cone's side never aliases. Spread 360: no cone, all round (as today).
- Rides on a part that is off, gone, not moving, or a thing that is not a Piece or Wall: the lamp stays. A Tag or
  Kind naming several: the first enabled Piece or Wall in scene order. Rides on Itself or Anything: stays.
- A Sun's box with zero size, or the point outside it: the light reaches the point unblocked from that side (as a
  march of length 0), the same as a point outside the course today.
- A Sun whose box is all rock along a ray: the light comes out where the rock ends, or reaches nothing if the ray
  never comes out (inside rock the point is drawn as rock anyway).
- `apply_look` on a course with Pieces but no carving: pieces count as not open.
- `settle_lamps` with carving that opened nothing (a stroke undone) moves nothing.
- Dim the room on a scene whose Ambient is keyed: keys 0.25 at the playhead.
- The Held note when the editor is in Grade mode: Grade mode never drops to Draft (as today).
- A keyed Position dragged before its first key: the key goes at the playhead (as Pieces do).

## Not to do

- No change to the physics, its prints or goldens; no lamp setting restarts physics, sound or the draft
  (`bpe-kit/tests/restarts.rs` must still pass; the Lamp card is out of the take's print).
- No bounce, lit rock or glowing liquids lighting pieces (R6), no lasers, gobos, haze colours, rainbows, light shows.
- No new built-in scenes; no demo videos; no exe build or install.
- Don't bless pinned GPU pictures locally: start "Refresh GPU pictures" on the branch.
- Don't touch R1's, R2's or R4's code beyond the calls named above.
- Never read a texture at a mip level worked out per pixel (the `level_share` loop for every new level read).

## Tests (focused while building; the whole suite runs once at the end in CI)

bpe-water `tests/look.rs` (software card, 270 x 480 or less, light read back with `light_at`):

1. `a_point_lamp_lights_all_round_and_casts_shadows`: lit on all four sides at the same distance, dark behind a
   block.
2. `reach_and_falloff_shape_the_light`: Gentle at the default matches the old curve (a lamp built with defaults
   draws the same picture as before the change: compared against a light read at fixed points, values from main);
   Linear at Reach 300 is half at 150 and 0 past 300; None is flat to Reach.
3. `cone_edge_softens_the_spots_side`: the light across the cone's side ramps over the Cone edge's angle.
4. `shadow_colour_and_strength_tint_the_shadow`: behind a block, Strength 0 is as lit as the open; a red shadow
   colour leaves red light there.
5. `ambient_colour_tints_the_ambient`: the back under no lamp takes the Ambient colour.
6. `a_sun_comes_in_through_the_roof`: a carved room under a rock band, Sun from above with Shadows on: the room is
   lit; a ledge inside the room still shadows the floor under it; a piece above the room inside the box shadows.
7. `a_strips_shadow_has_a_wide_penumbra`: under a block, the light across the shadow rises over at least 150 px.
8. `a_lone_paint_drop_casts_no_line`: two opaque drops, Sun at Softness 1: 300 px down their shadow keeps 90 % of
   the light; a body of paint still casts a full shadow.
9. `a_lump_throws_no_curtain`: a lump on a pool's top: 200 px under it the light is within 15 % of beside it; test
   5 (waved surface caustics) still holds.
10. `fizz_only_where_churned_or_aired`: a still pool with Bubbles 1 draws no fizz; a churning one does (replaces
    `fizz_rises_inside_still_water`'s premise, which pinned the specks).
11. `a_riding_lamp_goes_with_its_part`: `carried` maps a lamp with a part's map (place and aim), and a lamp drawn
    on a turned part lights where the part took it.

Rewritten: test 21 `a_lone_drop_casts_a_whole_shadow` keeps "no dashes" and "deep just under it" (first 40 px) and
fades smoothly; `fizz_rises_inside_still_water` becomes test 10.

bpe-kit (unit tests beside the code): `look_of` passes every new field and the flicker (pure in time; Amount 0 is
Brightness exactly); `lamp_place` with Position keys and `rides`; `lamp_in_rock` (rock, piece, glass, Sun, Shadows
off); `apply_look` places lamps in a carved room at their shares and in the open nearest them, flags them in an
all-rock scene; `settle_lamps` moves them once and never again; the restarts test unchanged.

bpe-studio (kittest / app tests): the in-rock line shows for a lamp in rock and not in the open; Dim the room sets
Ambient 0.25 and only on the press; no Rotation row for a Water Lamp; held light: a press that changes a Lamp's
Brightness keeps Good, one that moves a Piece drops to Draft; a handle drag sets Aim, Spread and Reach (keyed when
keyed); dragging a lamp with a keyed Position keys it.

Full-size look: `LOOK_ONLY=water-looks` and the water lamp scenes, looked at full size and 1:1 crops (bubbles,
caustics under lumps, Paint on paper, a Strip's shadows, a Sun in a carved room). Pinned water pictures refreshed
with the "Refresh GPU pictures" workflow on the branch; its commit's diff checked (every lit water picture changes a
little, from decisions 11 to 13).

## Order of work

1. bpe-water inputs, numbers, shader (fixes 2 to 4, 9 to 13), with tests 1 to 11.
2. bpe-kit cards, `look_of`, looks, placement and settling, with their tests.
3. bpe-studio: held light, marks, handles, drag, inspector notes, Rotation; with their tests.
4. bpe-cli sun box.
5. Clippy, fmt, focused tests; the full-size look check; notes; PR; GPU pictures; CI; review; merge.

## As built

Built as planned, in one pull request; the summary is in `docs/notes/water.md` ("Water review fixes R3"). Where it
differs from the plan:

- **The curtain's cause was churn, not only small lumps.** After decisions 11 and 12 the review's lamp-lit scene
  (rendered on the software card) still showed the pale streaks under the film. Rendered with Caustics 0 they were
  gone, so they were caustics; the lumps that threw them were the churn where the film comes into the pool, a lens
  that holds still in the drawing but not in real water. `caustic_at` now also fades the lens where the surface
  churns (`churn_at` over 60 px, spread 30 to 60 px/s), which needed the motion field bound in the light pass. With
  it the streaks are gone and a steady lump keeps its focus (test 31 checks both).
- **The lens's fine read**: decision 11's 12 px read at every depth beaded the deep caustic lines under a wave into
  chains of dots at full size (the drops' grain at that level moves a weak lens's far focus a long way; main's
  lines were whole). The fine read now follows the blur from 12 px up to 24 px (`LENS_READ`), a fine curve within
  0.004 / px of the blurred one counts as the blurred one (`lens_curve`), the ripples stay blurred by the blur as
  before, and `kept` compares the two curves' sizes with a floor (0.004 / px), as their bare ratio flickered where
  the surface is nearly straight. Test 31 still passes; the full-size caustics match main's whole lines.
- **Strip penumbra**: each quarter's ray is as soft as its quarter is wide (`far / quarter`, not half that), or the
  four penumbras left flat steps between them (test 29 checks the ramp is even).
- **Test 21** keeps "no dashes" and "deepest just under the drop" (below 0.7 of the open light over the first 40 px,
  fading further down): a few drops of murky liquid in a 6 px level take about 40 % of the light, as their size
  says, where the old rule made any drop black.
- **Held light** also counts a piece or wall being moved or moulded and a stroke being carved as changing the
  course (`moulding`, `painting`), not only the preview's count, so it holds where the stage draws no preview.
- **Sections**: the Lamp card's new groups are "Its shadows", "Its motion" and "Its flicker" (the Arcs layer
  already groups under "Flicker", and a Water section must be no ball group's name), added to `bpe-core`
  `SECTION_ORDER` after Lamp (the inspector refuses a card group that is not a section, and sorts by that order,
  so a name used by other cards, like Motion, would have put Position above the lamp's Kind).
- The Sun box is not clipped to the course box (the walk through the rock covers the band of rock inside the
  shot's edge). A point outside the shot's box (a course wider than the shot) takes its Sun from the course's edge,
  and the plan's soft-term skip (`dist - t <= 1.5 d`, the last stretch before the face it came out of) became
  "no course rock the Sun's light comes in through casts a soft edge" (`sun_comes_through`: the solid nearest the
  step is rock, and rock goes on 64 px toward the Sun from its face). The plan's rule never held for a Sun slanted
  more than about 40 degrees off the face, so the full-size pictures showed a dark wedge off a side wall and a line
  down from a wall's end (the light beside those rays comes through the rock too). A Piece, a Wall or a thin ledge
  in the open still casts its soft edge.
- Test 28 builds its rock as a course's carving does (distances only to the band, 48 px): with exact distances
  far from the rock a march could step over a moving part's band, a test-only line of light.
- **From the review**: `lamp_in_rock` judges a riding lamp where its Keyframed part has taken it
  (`lamp_carried`); `nearest_open` takes each place's openness once and stops when nothing is open, and settling
  looks within a screen and a half; a press goes to the Reach ring only when no dot, handle, marker or body is
  under it.
