# Light mode part 3: pieces and materials, first set (plan)

Spec: `docs/superpowers/specs/2026-11-26-light-mode-design.md`, "Parts" item 3, with sections 3 (materials, the Look
card), 4 (lights), 5 (Word), 8 (palette, material list, handles, probe, aim guide, everyday tools). Hand-over:
`/mnt/project-files/ballphysics/light-mode/part-3-handover.md`. Built on part 2 (`part2-light-scenes.md`, main
a5f0e85). Aedan approved the design and asked for each part to be built without approval stops (2026-12-02).

## What this part delivers

1. **Materials, first set** (spec section 3, "Materials as built in part 3"): Crown glass, Flint glass, Fused quartz,
   Acrylic, Water, Diamond, Custom and Air; smooth Silver, Aluminium and Gold; the half mirror; screens (White) and
   black velvet (Black); coloured glass; frosted glass; haze and smoke (already there).
2. **The Look card** on Pieces (Edge catch, Glow inside, Outline, Tint) and Volumes (Outline, Tint).
3. **Lights**: Spotlight, Strip, Sun and Panel beside White beam, Laser and Lamp; **Rays** on White beam and Sun;
   **Fades with distance** on Lamp and Spotlight; **real light spectra** (presets); **Switching** (Steady, Blink, Off
   then on).
4. **The palette** of ready pieces on the options strip, each chip with a picture the engine draws; pieces that come
   later show greyed. **Filter** and **Pen** on the rail; pen shapes (open or closed, straight or curved) and the
   **Word** piece.
5. **Handles** on the stage: a turn dot (15° steps, Alt for free) and a size dot.
6. The **material list** above a Piece's cards (families, engine-made pictures, plain facts).
7. The **light probe** (hover: a small spectrum and the strength) and the **aim guide** (the beam's middle, surface by
   surface, as a dotted line).
8. **Everyday tools**: duplicate (Ctrl+D), copy and paste of things (already in the editor; checked in Light scenes),
   grid snapping and 15° turns (Alt for free), align and space evenly for several picked things, **lock** and hide in
   the tree.

## Decisions

### Engine (`bpe-light`)

1. **Glass kinds.** `Glass` gains `FusedQuartz` (Malitson 1965 Sellmeier), `Acrylic` (PMMA, Sultanova 2009: one
   term, `n² - 1 = 1.1819 λ² / (λ² - 0.011313)`) and `Diamond` (Peter 1923: `0.3306 / 0.1750²`, `4.3356 / 0.1060²`).
   They need no card change: a material's Sellmeier numbers are already packed per piece. Checked against the d-line
   index and Abbe number from the data sheets in `tests/optics.rs` (1.4585 / 67.8; 1.4917 / about 57; 2.4175 / 55).
2. **Metals.** `Metal` gains `Aluminium` and `Gold`, each a reflectance curve at normal incidence from published data
   (Rakić 1995 for aluminium, Johnson and Christy 1972 for gold), tabulated every 20 nm and joined straight
   (`optics::metal_reflectance`). The colour tables grow to silver, aluminium and gold (`TABLE_SILVER`,
   `TABLE_ALUMINIUM`, `TABLE_GOLD`, each 401 entries); a mirror material carries the offset of its table in the spare
   `GMaterial` word (`reflect`), walls keep silver. `Surf` carries the table so `mirror_apply` reads the right one.
3. **Half mirror.** `Material::HalfMirror { reflect: f32 }`: an acting piece (open or closed) that reflects that share
   at every wavelength and both polarisations and passes the rest straight on, in whatever medium surrounds it. On the
   card it is a clear-glass surface with `n1 = n2` and `rs = rp = r = reflect` (`Surf.half = 1`), so strips branch at
   it exactly as at glass (both ways followed while each holds 2 %) and `lane_reflectance` returns the fixed share. The
   reference tracer does the same.
4. **Coloured glass.** `Material::Glass` gains `tint: Option<Tint>` with `Tint { filter: Filter, depth: f32 }`:
   `Filter` is Red, Amber, Yellow, Green, Cyan, Blue (cobalt), Violet, Magenta; each a smooth transmission curve
   `T(λ)` for a reference thickness of 2 mm (long-pass edges for red, amber, yellow; band-pass for green, cyan, blue,
   violet; a notch for magenta) shaped after common filter glasses. The absorption coefficient is
   `a(λ) = -ln(max(T, 1e-4)) / 0.002 * depth` per metre, so `depth` 1 is the catalogue glass and the colour deepens
   with thickness, as Beer's law says. Tabulated every 4 nm (101 entries) in the colour tables; `GMaterial.absorb` is
   the offset (0 = clear). `travel` multiplies each lane's light by `exp(-a(λ) t)`. The record's single `keep` (one
   colour along a segment) becomes the luminance ratio of end to start inside coloured glass: the light shown *inside*
   tinted glass (Glow inside) keeps its start colour along each segment; everything after the glass is exact.
5. **Frosted glass** stays `Finish::Frosted { roughness }` on the whole piece. Frosting one face only comes with
   brushed finishes in part 8 (it needs a per-segment finish).
6. **Light kinds.** `LightKind` gains:
   - `Spot { radius, half_angle, softness }`: a lamp sending only inside a cone of `half_angle` either side of its
     +x, the edge fading over `softness` radians (smoothstep, as a beam's soft edge); weight normalised so the power is
     the light sent.
   - `Strip { length }`: a line of light along its pose's y, every point sending every way (a row of lamps).
   - `Panel { length }`: the same line sending only to its +x side, with a cosine (Lambert) spread.
   - `Sun { softness }` is **not** an engine kind: see decision 13.
   Each sample of a strip or panel picks its start point along the line from the sample's stratified number (as a
   lamp picks its disc point), so a sample's paths share a start and its medium is worked out once (`g_lamp_medium`).
   Slices (`slices_for`): spot by the cone's arc at half the table's diagonal; strip like a lamp; panel half that.
7. **Rays** (`GLight.rays`, beams only): the beam's width is cut into `2 N - 1` equal cells, the even ones lit; each
   ray's edges fade over the beam's soft share of the ray's width. Gaps are part of the beam's spread with weight 0
   (as a soft edge's outer part is), so a strip crossing a ray's edge splits there like at any soft edge, and no
   strip ever fills a gap. `rays = 1` keeps the old profile to the bit.
8. **Fades with distance** (`GLight.fade`, metres, 0 = off; Lamp and Spot): a path's light is multiplied by
   `D / (D + d)` where `d` is the distance it has travelled from the lamp (a new `Path.dist`, kept in the spare word of
   every saved and handed-on path) and `D` is the fade's near distance (the kit passes 0.1 m, 192 px). `travel`
   applies the change over each segment. Records of a fading root carry a flag (`REC_HARMONIC`, bit 31 of the first
   word) and the fill blends their light along a segment as `1 / mix(1, 1/keep, t)`: for `D / (D + d)` with `d`
   growing straight along the segment that is exact, so long first segments fall as `1/d` instead of a straight line.
   The reference tracer splits such segments into 64 pieces. ("Gently", the default, is the flat table's own falloff:
   no fade.)
9. **Spectra.** `Spectrum` gains `Weighted(Vec<(f32, f32)>)` (lines with their own shares, drawn as discrete) and
   `Sampled(Vec<f32>)` (a density every nanometre from 380 to 780, continuous). The kit's presets build them:
   Daylight (D65), Sunlight (5778 K blackbody), Candle (1900 K), Warm bulb (2800 K), Halogen (3200 K), White LED (a
   450 nm blue peak of 20 nm with a phosphor hump at 560 nm, 100 nm wide, about 1 to 2.5 by area), Fluorescent tube
   (mercury lines at 405, 436, 546, 577 nm on the three rare-earth phosphor peaks at 450, 545, 611 nm), Sodium lamp
   (the 589.0 and 589.6 nm doublet), Neon (its 15 strongest lines), Mercury lamp (404.7, 435.8, 546.1, 577.0, 579.1),
   Red, Green and Blue lasers, One colour (any line), Glow (blackbody at any temperature). Lines inside a sampled
   spectrum are 2 nm wide bumps. Ultraviolet comes with fluorescence (part 8). A drawn custom spectrum is left for
   part 8 (the inspector has no curve editor for card settings).
10. **The probe and the aim guide** live in `reference` (processor, f64), as two new sinks/walkers:
    - `reference::aim(scene, light, nm) -> Vec<AimStop>`: one path from the light's middle (a beam's centre line, a
      lamp's or spot's +x), at `nm` (550), taking the stronger way at glass and half mirrors (reflect when the share
      is over a half, so total internal reflection turns it), stopping at black, white, frosted, smoke and open walls,
      at most 64 stops. Each stop: the point, what it met.
    - `reference::sample_near(scene, at, radius, paths, seed) -> Sampled { spectrum: [f64; 40], light: f64 }`: `paths`
      random paths from every light (as `render` sends them); every segment passing within `radius` of `at` adds its
      lanes' light, weighted by the length inside, into 10 nm bins. The editor shows the bins as a small spectrum and
      `light` as the strength.
11. **Nothing else in the engine moves.** Balls, Water and Sand never touch `bpe-light`. Part 1's tests must pass
    unchanged (same pictures to the bit for the old kinds; `rays = 1`, no fade, no tint, silver).

### Kit (`bpe-kit`)

12. **New slots** `SlotId::Switching` appended last ("Switching"); `SlotId::Look` joins `LIGHT_ORDER` (after
    Material) for the Look card. Section names: "Light catch", "Drawn on top", "Switching", "Rays", "Spread",
    "Colour glass", "Frost" (none is a ball setting group; the existing test `a_water_section_is_no_ball_settings_group`
    pattern is extended to Light's).
13. **Source card** gains kinds Spotlight, Strip, Sun, Panel and settings `cone` (spot, degrees, 1 to 89, default
    20), `length` (strip, panel, px, default 300), `rays` (beam and sun, 1 to 40, default 1), `gaps` is not a setting
    (rays and gaps are equal), `fades` (lamp and spot: Gently / Like a real lamp). **Sun** is a beam the kit makes: it
    shines along the light's turn across the whole table (its width the table's diagonal, centred on the table's
    middle, started just inside the wall the light comes from by placing it at the middle moved back by half the
    diagonal; the engine keeps paths that start outside the room by moving them to where they enter it, decision 14).
    Its brightness is per metre of width, scaled so Brightness 1 lights the table like a 0.2 m wide beam spread
    across it (`SUN_WIDTH_PER_BRIGHTNESS`).
14. **Paths that start outside the room** (Sun only): `init_path` moves a path that starts outside the walls along its
    direction to where it enters the room (slab test); one that never enters starts dead. Only kind Beam with
    `enter = 1` does this, so every other light is untouched.
15. **Spectrum card**: `colour` becomes the preset list (Daylight, Sunlight, Candle, Warm bulb, Halogen, White LED,
    Fluorescent tube, Sodium lamp, Neon, Mercury lamp, Red laser, Green laser, Blue laser, One colour, Glow). The old
    `line` and `glow` names keep their meaning (One colour, Glow). Old files keep opening: unknown names fall back.
16. **Switching card** (new, every Light): `mode` Steady / Blink / Off then on; `on` and `off` seconds (Blink),
    `at` seconds (Off then on), `start` (Blink's first flash, seconds). `LightSetup::of_at(scene, resolved, time)`
    reads it: a light that is off at `time` is left out of the engine's scene (its marker stays). `of` stays as
    `of_at(.., 0.0)`. The stage asks with the playhead's time, so the light blinks while playing. (A blink faster than
    three a second gets its note in part 5, as the spec's parts list says.)
17. **Shape card**: forms grow to Prism, Right prism, Block, Ball, Half ball, Lens, Concave lens, Flat lens (flat on
    one side), Meniscus, Rod, Bent rod, Gem, Ring, Line, Curved line (an arc), Parabola (an open parabolic mirror),
    Oval, Drum (regular polygon), Slit (two collinear lines with a gap), Blades (two lines in a V), Pen (a drawn shape),
    Letter. New settings: `angle` (Prism's apex, degrees, any angle; the right prism has its own 90°), `sides` (Drum,
    3 to 24), `bend` (Bent rod's and Curved line's turn, degrees), `gap` (Slit), `path` (Pen, a `ShapePath`, in px
    around the piece's place), `closed` (Pen), `letter` and `font` (Letter, one character and a font name). Curves are
    exact arcs; pen curves and letters are cut into arcs by a **biarc fit** (decision 18). The shapes and sizes of
    each are in `light_table/shapes.rs`, with tests that every closed one runs one way, has area and holds its middle.
18. **Biarcs.** `light_table/biarc.rs`: a cubic Bézier side is split at even steps (8 per side, more for long ones)
    and each step joined by a biarc (two arcs meeting with one tangent) matching the curve's tangents at both ends,
    so normals turn smoothly; straight sides stay lines. A letter's merged polygon (the text engine's
    `glyph_outline`, non-zero rule) is turned into arcs the same way between its corners: a point where the outline
    turns by more than 35° is a corner, tangents elsewhere come from the neighbouring points. Contours become loops of
    one outline (holes work by the engine's crossing count).
19. **Material card**: kinds Crown glass, Flint glass, Fused quartz, Acrylic, Water, Diamond, Air, Custom glass,
    Silver, Aluminium, Gold, Half mirror, White, Black (the old `mirror` name is kept as Silver's id, `mirror`, so
    part 2 files still read; Silver shows as "Silver mirror"). New settings: `frost` (0 to 1, glass kinds), `colour`
    (Clear or a filter, glass kinds), `depth` (0.1 to 10, coloured), `reflect` (half mirror, 0 to 1, default 0.5).
    `see_through` stays: lines can't be glass, water or air.
20. **Look card** (`light.look`, Pieces): `edge` (Edge catch, 0 to 1, default tuned below), `glow` (Glow inside, per
    metre, 0 to 20, default tuned below), `outline` (Off / Thin / Thick), `outline_colour`, `tint` (0 to 1, default 0),
    `tint_colour`. **Volume Look** (`light.volume_look`, Volumes): `outline`, `outline_colour`, `tint`, `tint_colour`.
    Both in `SlotId::Look`. Edge catch and Glow inside go to the engine (`Piece::edge_catch`, `Material::Glass
    { glow_inside }`); Outline and Tint are drawn on top of the light: `LightSetup.overlays` lists each piece's
    outline points, line width (thin 2 px, thick 5 px of the 1080 x 1920 screen) and colours. **The editor paints the
    overlays over the light picture, also in Preview** (they are in the video). Part 5's export draws the same list
    with the shared finish (written into the part 4 and 5 hand-over). The tuned starting values are found with the full
    size look scenes (aim: a lit glass edge reads as a fine bright line; an unlit piece is invisible).
21. **Palette** (`light_table/palette.rs`): every ready piece is a `Ready { id, name, tool, later, kind, sets }`
    (the thing kind, its name and card settings), and a `thumb_scene(ready) -> LightScene` that puts it in a small
    table lit to show what it does (a prism splitting a beam, a lens focusing a comb of rays, a mirror turning a beam).
    The Light, Glass, Mirror, Filter, Screen and Volume chips all come from it; Grating, CD, Soap film, Corner
    reflector and Tank of milky water are `later: true` (part 8) and show greyed.
22. **Word** (`light_table/word.rs`): `make_word(text, font, size, material)` lays the word out with the text engine
    (`layout`, so kerning and spacing are the Text thing's) and returns one Piece per letter (Shape: Letter with its
    character, font and size; the letter's place its layout position), centred on the click. The editor puts them in a
    new Folder named after the word, as one undo step. Not kept live (spec section 5).
23. **`LightSetup`** gains `overlays`, the time it was read at, and a `lights_at` of each light's middle and turn
    (for the aim guide and markers). The print still hashes only what the engine is given.

### Editor (`bpe-studio`)

24. **Rail**: Select, Light, Glass, Mirror, Filter, Screen, Volume, Pen (Water's Pen tool id, Light's own behaviour).
25. **Options strip**: each placing tool shows its palette chips as small pictures (64 x 64 points) with the name
    under them; a later piece is greyed and says when it comes. Pictures are drawn by the light thread when it has
    nothing else to do (`job.rs`: a thumbnail queue after the stage's picture is clean; 128 x 128 at Good), kept for the
    session, and shown in place of a blank tile once ready.
26. **Handles** (Select, one picked piece or light, not locked): a turn dot above its box (15° steps, Alt free) and,
    for a piece, a size dot at its box's corner that scales every length on its Shape card together (at least 4 px).
    Dragging either is one undo step (the editor's drag edits already merge).
27. **Pen**: clicks add points (grid snap, Alt free); a click on the first point closes the shape, a double-click or
    Enter ends it open; Escape drops it. The strip: **Curved** (a smooth curve through the points: Catmull-Rom bends),
    **Makes** Glass / Mirror (an open shape is always a mirror; a closed one glass unless Mirror), and **Word** (a
    text box, the font menu of the Text thing's fonts, Size, and Make word: click the table to place it).
28. **Material list**: a "Material" row above a Piece's cards with a menu: the families of the spec (Liquids and ice,
    Glass and crystal, Coloured and frosted, Mirrors and metal, Where light lands; "Coatings and gratings" lists part 8's
    greyed), each row an engine-made picture, the name and its facts ("Bends 1.517 · Splits colour a little · Light
    slows to 65%"), worked out from the index curve (`n_d`, Abbe number, `1/n_g`). Picking one sets the Material card
    (one undo step, every selected Piece).
29. **Probe**: with Select, the pointer resting 0.3 s on the table away from any handle shows a small card by it: a
    spectrum bar (40 bins, each its own colour) and "Light here: 0.42". Worked out on a worker thread
    (`reference::sample_near`, 20,000 paths, 6 px radius); the newest ask wins; it hides while dragging. A **Probe**
    switch on Select's strip turns it off.
30. **Aim guide**: for the picked light, or every light whose aim reaches the picked piece, a dotted line (2 px dots
    every 6 points) through each stop with a dot at each; drawn as a helper (hidden in Preview). Worked out on the UI
    thread each frame from the setup (one path a light). An **Aim guide** switch on Select's strip.
31. **Everyday tools**: Ctrl+D, Ctrl+C / Ctrl+V already work on things; a pasted or duplicated Light thing is moved
    20 px right and down so it shows. **Align** (left, centre, right, top, middle, bottom) and **Space evenly**
    (across, down) buttons show on Select's strip when two or more are picked (one undo step). **Lock**: `Thing.locked`
    (new, saved only when true, so other scenes' files don't change) with a lock button beside the eye in the tree for
    Light scenes; a locked thing can't be picked or dragged on the stage (it can still be picked in the tree and edited
    in the inspector). Arrow keys move the picked things 1 px (Shift 10), `[` `]` turn them 15° (Alt 1°).

## Edge cases

- A light switched off by Switching at the playhead leaves an empty light list: the picture is black (part 1 checks).
- A pen shape with fewer than 3 points closed, or fewer than 2 open, is not made. A letter that draws nothing (a
  space) makes no Piece.
- A Word with a missing font uses the fallback font (the text engine's rule) and says so in the status line.
- A Ring, Half ball, Meniscus or Concave lens with a hole or inner face larger than its outer size is clamped (inner
  radius at most 0.95 of the outer).
- Size dot on a Pen or Letter piece scales the path points / letter size.
- The probe on a scene with no lights shows "No light here".
- Locked things are skipped by align and space evenly? No: align works on what is picked (picking in the tree is
  allowed); only the stage refuses to pick or drag them.

## Things not to do

- No motion, rigs or keyframes on Light settings (part 4). No export, Exposure card, looks, floor (part 5).
- Don't change any Balls, Water, Sand or Army picture or golden. The new `Thing.locked` must not appear in saved files
  when false.
- Don't put the Outline or Tint into the engine's light sums (they are drawn on top, not light).
- No films or speed tables (not a milestone). The PR runs the card check because drawing changes.

## Steps and how each is checked

1. Engine materials (decisions 1 to 5): `tests/optics.rs` new index and metal checks; `tests/probe.rs` gains half
   mirror, gold mirror and coloured glass scenes (card events against the exact tracer); `tests/pictures.rs` strips
   and lines match the exact tracer on a half mirror, coloured glass and gold scene (same tolerance as part 1).
2. Engine lights (decisions 6 to 9, 14): probe and picture checks for spot, strip, panel, sun with rays, a beam with
   rays and a fading lamp; `rays = 1` and no fade draw part 1's pictures to the bit (the existing determinism test plus
   one comparing a scene before and after: same raw sums).
3. Probe and aim (decision 10): unit tests: a beam through a prism's aim bends at both faces by Snell; a beam at a
   45° mirror turns 90°; total internal reflection turns the aim; the sample near a laser's line is that line's bin.
4. Kit (decisions 12 to 23): `setup.rs` tests for every new card value; `shapes.rs` and `biarc.rs` tests (a biarc
   stays within 0.05 px of its cubic; tangents match; letters' loops are closed and hold their middle);
   `tests/light_edits.rs` extended to Bool, Color, Text and Path settings and to the overlays; switching at times.
5. Editor (decisions 24 to 31): `light_mode/stage_tests.rs` (kittest): every chip places its piece; Pen makes an open
   mirror and a closed glass shape; Word makes a folder of letters; turn and size handles; align and space evenly;
   lock stops a stage pick; the material list sets the card; the probe and aim guide switches.
6. Pictures: `full_size_look.rs` gains Light scenes (spotlight through coloured glass, a half mirror splitting a laser,
   a gold and aluminium mirror pair, a glass word under a sun with rays, a lamp fading like a real lamp); looked at
   at full size with 1:1 crops before the PR.
7. Lint, format, the focused tests; then the PR with the card check; one Opus review; merge when green.

## As built

Everything above landed; the area notes (`docs/notes/light.md`, "Part 3") have the detail. Where it moved:

- **Rays** (decision 7): the beam's spread is over the rays only (each lit cell an equal share, each with its own soft
  edges), and the strips cut a whole number of slices per ray (`pack::whole_rays`). With the plan's fixed grid of
  slices, slices straddling a dark gap lost 13.5 % of the light against the exact tracer.
- **Sampled spectra** spread their values evenly from 380 to 780 nm (the plan's 20 nm steps fixed the count).
- **Fades** (decision 8) is `1 / (1 + d / fade)` along the path (the spreading itself comes from the paths), the loss
  counted as absorbed; Gently is 0.25 m, Like a real lamp 0.05 m.
- **Cards**: the Look card's slot is `SlotId::PieceLook` ("Look"; `SlotId::Look` is the balls'); the Light modules split
  into `room.rs`, `lights.rs`, `pieces.rs`. Material kind `Mirror` became `Silver`; Spectrum `Line` became
  `One colour`.
- **Editor**: the material list's pick is `Edit::UseMaterial` (one undo step of its own, as Sand's presets). Select's
  Ctrl-click adds to the pick on the stage (Align needs two). Arrows and brackets act only when something is picked
  (otherwise they still step frames). A Folder's letters move with a paste or duplicate (their places are their
  own). The tree's lock shows only on Light, Piece and Volume rows.
- **Pictures** (step 6): the ball renderer's `full_size_look.rs` doesn't draw Light scenes, so the full-size look is
  `bpe-light`'s `look_dump` with `LIGHT_SIZE=1080x1920` on the four new engine scenes, looked at with 1:1 crops.
  Outline and Tint are drawn by the editor over the light (they go into exported frames with part 5).
- Left for later parts as planned: keyframes and rigs (4), export, exposure and floor (5), coatings and gratings (8).
