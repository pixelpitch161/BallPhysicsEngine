# Light mode part 4: motion and rigs (plan)

Spec: `docs/superpowers/specs/2026-11-26-light-mode-design.md`, "Parts" item 4, with section 5 (placing, motion and
rigs, videos that loop), section 2 ("Moving pieces and the shutter", "Geometry") and section 8 (the Rig tool, handles,
Show where things go, the timeline's Loops cleanly readout). Hand-over:
`/mnt/project-files/ballphysics/light-mode/part-4-handover.md`. Built on part 3 (`part3-pieces-materials.md`, main 89a004b). Aedan
approved the design and asked for each part to be built without approval stops (2026-12-02).

## What this part delivers

1. **Keyframed poses**: every Light thing (Light, Piece, Volume and the new Rig) has a **Moves** card whose own
   settings Shift, Turn and Size take keyframes, on top of its place and turn.
2. **Keyframes on every number** of the Shape, Material, Look, Medium, Source and Spectrum cards and the scene's Air
   card (no pulses: nothing to follow in a Light scene).
3. **Moves**: a list of motions on the Moves card, applied in order: Spin, Orbit, Swing, Slide along a path, Wobble,
   Ride on (the spec's "Attach to"), Gear link, Aim at, Ripple, Jiggle and Breathe. Each worked out from the time alone.
4. **Ride on chains** worked out from the root down; a loop is refused with a sentence.
5. **The Rig** thing (`light_rig`): an empty centre with a Moves card, shown on the stage as a hub.
6. **Rig tools** on a new Rig tool: Orbit, Ride on, Aim at (drag from the mover to what it follows, or an empty spot
   for a point), Spin (click), Copy around (a count), Mirror copy (drag the mirror line), Copy in a row (a count) and
   Copy in a grid (columns and rows). **Re-space** on a Rig's Moves card.
7. **Editing several picked things at once** (checked: the inspector's edits already reach every picked thing whose
   card is of the same kind; adding a move now does too).
8. **Show where things go**: faint ghosts of the picked thing over the next two seconds (a switch on Select's strip).
   A picked moving thing's own handles: an orbit's ring with a square to change its size, a swing's pivot, a slide's
   path points.
9. **The Shutter** setting on the Camera's new **Exposure** card (part 5 adds the rest of that card): the share of a
   frame the shutter is open; the engine gets each moving thing's poses across it.
10. **Loop** switch (Scene settings, Video, Light scenes only), the **Loops cleanly** readout on the timeline and
    **Nudge to loop**.

## Decisions

### Core (`bpe-core`)

1. `SlotId::Moves` is also a Light scene's (`in_sim`: Water or Light). A new `SlotId::Exposure` (the Camera's
   Exposure card) is appended after `Switching`, Light only, so no slot's place moves. `LIGHT_ORDER` becomes Table,
   Air, Engine, Exposure, Source, Spectrum, Switching, Shape, Material, Medium, Look, Moves.
2. The moves are layers of the Moves card in `LayerSection::Force` (Particles' forces and Liquid's already share it:
   a list applied in order that moves among itself, in no lane). Its doc comment is widened; nothing else in core
   changes. Scene files stay format 16 (a Light scene from part 3 opens; its things simply have no Moves card, and
   the setup reads a missing card as its defaults).

### Kit (`bpe-kit`): cards and things

3. **Moves card** `light.moves` (`modules/light_table/moves.rs`, `MovesCard`), slot `Moves`, on `light_source`,
   `light_piece`, `light_volume` and `light_rig`. Its own settings, group "Pose", all keyframed: **Shift** (Vec2 px,
   added to the place), **Turn** (degrees, clockwise, added to the turn), **Size** (×, range 0.01 to 100, span 0.1 to
   4; scales the outline, a light's width and length, never a light's brightness). They follow Water's Moves card
   (Position, Turn, Scale), so a pose is keyed the way Water's keyframed pieces are; the place in Placement stays the
   resting place.
4. **Move layer kinds** (`modules/light_table/moves.rs`, ids `light.move.*`, card `light.moves`, section Force,
   repeats, no sub-layers). Numbers take keyframes; angles in degrees, clockwise on the screen positive; lengths px.

   | Kind | Settings |
   | --- | --- |
   | Spin | Turns a minute (10), Direction (Clockwise / Anticlockwise), Speeds up over (s, 0), Slows down over (s, 0) |
   | Orbit | Around (a thing, or none for the point), Centre (px), Radius (200), Turns a minute (6), Direction, Start angle, Oval (1: a circle; across stays, down is times this), Keeps facing the centre (off) |
   | Swing | Pivot (px), Length (300), Starting angle (30°), Dies down (per s, 0: for ever) |
   | Slide along a path | Path (points from its place; a 300 px line), Speed (px/s, 100), Ends (Loop / There and back), Curved (off), Faces the way it goes (off) |
   | Wobble | How far (px, 20), How far it turns (°, 5), How fast (a second, 0.5) |
   | Ride on | On (a thing) |
   | Gear link | To (a thing), Turns (1), For each of its turns (1), Same way (off) |
   | Aim at | At (a thing, or none for the point), Point (px), Extra turn (°) |
   | Ripple | Edge (Whole outline / Top / Bottom / Left / Right), then three sets of Height, Length, Speed (set 1: 8 px, 120 px, 60 px/s; sets 2 and 3 start at height 0) |
   | Jiggle | How much (px, 10), How fast (a second, 1.5), Lobes (2 to 8, 3) |
   | Breathe | Way (All round / Along a direction), Direction (°), How far (%, 10), How fast (a second, 0.5) |

   "A thing" is a `Value::Target`: `Target::Thing(id)`, and `Target::Anything` (the default) means "none: the point
   below" for Orbit and Aim at and "nothing" for Ride on and Gear link (which then do nothing). The inspector shows its
   own picker for these (decision 30), so "Anything" never shows.
5. **Exposure card** `light.exposure` (`room.rs`), slot `Exposure`, on the Camera: **Shutter** (0 to 1, default 0.5,
   "how much of each frame the shutter is open: 0 freezes each frame, 0.5 blurs like film"). The Camera kind's
   `slots()` gains `Exposure` (in no other scene kind, so nothing else sees it); `empty_light_scene` puts the card on
   the Camera.
6. **Keyframes**: `keyframe` on every `f32` number of Source, Spectrum, Shape, Material, Medium, Look and Air (not on
   whole numbers such as Rays or a drum's sides, choices, switches or points, nor on Table, Engine or Switching: the
   walls, the engine's depth and the switching times are not numbers to animate). No `pulse` anywhere. The test
   `light_settings_take_no_keys_or_pulses` becomes `light_numbers_take_keys_but_no_pulses`.
7. **Loop**: `SceneSettings.loops` (bool, "Loop", group Video, off). The inspector shows it only in a Light scene
   (`LIGHT_ONLY_ROOT`); it changes nothing in a Balls, Water, Army or Sand scene. In part 4 it makes the frame number
   that seeds each frame's paths count round the Length in the editor's job (spec section 5, last bullet); Drift,
   Dust and long exposure come with part 5, Slow light with part 6.
8. **Rig thing** `light_rig` ("Rig", family "Light table", slots `Moves`, icon a hub). It is never in the light; the
   stage draws it as a hub marker and picks it like a light's marker. `on_table` includes it.

### Kit: working motion out (`things/light_table/motion.rs`)

9. **`Poser`**: built once from the scene, the unanimated resolved scene and the video's length; `poses_at(t)` gives
   every Light thing's pose at time `t` as `PosePx { pos: Vec2 (px), turn: f32 (radians, clockwise), size: f32 }`,
   plus each thing's outline changes at `t` (Ripple, Jiggle, Breathe along a direction) as `Deform`s. It applies the
   animation at `t` itself (`Animation::apply` on a clone of the resolved scene), so a keyed Radius or Shift is read at
   that moment. Nothing is remembered between times: any moment can be asked in any order.
10. **Order of a thing's pose**: its resting pose (place + Shift, turn + Turn, Size), then each shown move from the top
    of the list down:
    - Spin: turn += direction × phase, phase = the time integral of Turns a minute / 60 (decision 11).
    - Orbit: pos = centre + (r cos a, r × oval × sin a) with a = start + direction × phase; centre = the thing's posed
      place (Around a thing) or Centre. Keeps facing: turn += a − start.
    - Swing: an exact pendulum with g = 9.81 m/s² at 1920 px a metre: angle(t) = A e^(−k t) cos(2π t / T) with T the
      large-swing period `2π sqrt(L/g) / agm(1, cos(A/2))`; pos = pivot + L (sin, cos) (y down), turn += angle.
    - Slide: pos += path(s) (the path from its place), s = the integral of Speed, Loop going round (back to the first
      point) and There and back reflecting; Curved runs a Catmull-Rom curve through the points (16 steps a span), the
      distance measured along the drawn line. Faces the way it goes: turn += the path's direction there.
    - Wobble: three sines a component at f, 1.5 f and 2.5 f (so it repeats every 2/f s), phases from the thing's and
      the layer's ids (`bpe_core::dice`-style hash, no `rand`): pos += How far × (x, y), turn += How far it turns × w.
    - Ride on: pose = carrier ∘ pose, carrier = (the parent's posed pose) ∘ (the parent's resting place and turn)⁻¹. So a
      rider placed beside a Rig keeps its place relative to the Rig through every move, Shift and key the Rig has.
    - Gear link: turn += ratio × (the other's posed turn − its resting turn), ratio = Turns / For each, negative unless
      Same way.
    - Aim at: turn = the direction from pos to the target (a thing's posed place or Point) + Extra turn. A light shines
      along its turn, so a laser aimed at a mirror hits its middle.
    - Breathe all round: size ×= 1 + far × sin(2π f t). Along a direction, Ripple and Jiggle: a `Deform` (decision 14).
11. **Integrals** (`phase`): a rate that isn't keyed and has no ramps is rate × t exactly. Otherwise Simpson's rule
    (16 steps) on each piece between breakpoints (0, every key time, the end of Speeds up, the start of Slows down,
    t), so a spin keyed from 10 to 20 turns a minute turns by the area under its curve. Speeds up ramps the rate from 0
    at 0 s; Slows down ramps it to 0 at the video's end (Length). Rates read through `Track::value_at` so eases count.
12. **Things others follow**: Orbit around, Ride on, Gear link and Aim at name another thing. Things are posed in an
    order where each comes after what it follows (a depth-first walk). A chain that comes back on itself (X rides on Y
    which rides on X; also through Orbit, Gear and Aim) is broken where it closes: that move is skipped and the thing
    gets the note `RIDES_IN_A_LOOP` ("This thing follows something that follows it back. Take one of those moves
    off."), shown in the strip when it is picked, as part 2's notes are. The inspector's thing picker greys the
    choices that would close a loop (decision 30).
13. **Swing and Orbit set the place**: they put the thing on its ring or at the end of its string, so its own place no
    longer counts (the inspector's Placement says so under the place: "Its Orbit sets where it is."). Slide, Wobble and
    Shift add to the place.
14. **Outline changes** (`things/light_table/deform.rs`): `deform(outline, deforms, t) -> Outline` in the outline's own
    frame (metres). Each segment is cut into samples (at most 4 px apart and an eighth of the shortest wave, at most
    512 a piece); each sample moves (Ripple and Jiggle along the outward normal, Breathe along a direction by the
    stretch about the outline's middle); each moved sample's direction is taken from two moved points either side of
    it (a millionth of the segment apart); then every pair of neighbouring samples is joined by a biarc
    (`biarc::biarc`), so normals turn smoothly and the light bends without facets (spec section 2, Geometry).
    - Normal moves fade to nothing at a corner (an outline turning by more than `biarc::CORNER` between segments),
      over a third of the shorter neighbouring run or half a wave, whichever is shorter, so corners stay closed.
    - Ripple's waves run along x (Top, Bottom) or y (Left, Right) in the outline's own frame, and along the outline
      on Whole outline, where each wave's length is rounded so a whole number fits round a closed outline (seamless).
      One edge: the move is weighted by how much the outward normal faces that way (full past 30° off, none past 60°).
    - Jiggle: `How much × (cos(n θ) sin(2π f t) + 0.5 cos((n+1) θ + 1.3) sin(3π f t + 0.7))`, θ round the outline's
      middle; repeats every 2/f s.
    - A Line under Breathe stays a Line (its ends moved).
15. **The shutter in the setup**: `LightSetup::of_frame(scene, resolved, time, frame_seconds)` reads the Camera's
    Shutter; the shutter opens at `time` and stays open `shutter × frame_seconds`. `of_at(scene, resolved, time)` is
    the frozen moment (shutter 0), kept for the probe, thumbnails and tests. Poses go into each piece's and light's
    `Motion.keys` across the shutter: 1 key for a thing that doesn't move in it, otherwise 2, 3, 5, 9 or 17 keys, the
    fewest for which every moving thing's midway pose lies within 0.5 px and 0.5° of the straight blend the engine
    makes between keys. Everything else (outline changes, keyed Shape, Material, Look, Medium, Source and Spectrum
    numbers, Switching) is read at the middle of the shutter: a keyed lens thickening doesn't blur within one frame,
    which is invisible at 60 frames a second. No change to `bpe-light`.
16. **The setup lists where every Light thing is** at the frame's time (`LightSetup.poses: Vec<(ThingId, PosePx)>`,
    rigs too), and each piece's outline is the changed one. The stage draws helpers and picks from these, so a
    spinning prism's outline turns under the pointer and can be picked where it is.

### Kit: tools that make things (`things/light_table/rig_tools.rs`)

17. **`add_move(scene, reg, id, kind) -> LayerId`** adds a move layer (the Moves card is added first if missing).
    `orbit(scene, reg, id, around: Around, at_time)` (Around is a thing or a point) sets Radius and Start angle from
    where the thing is now, so nothing jumps; the same for `aim` and `ride`. Each is refused (with a sentence) when it
    would make a loop or the thing would follow itself.
18. **Copy around** `copy_around(scene, reg, id, centre, count) -> rig`: a Rig named "Wheel" (the next free name) at
    `centre`, placed in the list just before the piece; the piece becomes the first of `count` (2 to 64) things spaced
    evenly round the centre at its distance, each a full copy (`Scene::duplicate`-style: its cards, keys and moves),
    turned by its share of the turn so all face out alike, each with a Ride on → the Rig added last. Named "Prism 2",
    "Prism 3", … after the original.
19. **Mirror copy** `mirror_copy(scene, reg, ids, a, b)`: for each thing, a copy reflected across the line a–b: place
    reflected, turn → 2α − turn, the Shape card's new **Flipped** switch toggled (`ShapeCard.flip`, "Flipped": the
    outline mirrored across its own across-line, run backwards to stay anticlockwise; it matters only for shapes that
    aren't symmetric, but is set on all so pen shapes and letters come out right), Spin and Orbit directions reversed,
    Orbit's Centre, Aim's Point, Swing's Pivot reflected, a Slide's path points mirrored (as directions). A light is
    reflected the same way (it has no Shape). Named "<name> mirrored".
20. **Copy in a row** `copy_row(scene, reg, ids, step, count)` and **in a grid** `copy_grid(scene, reg, ids, across,
    down, columns, rows)`: `count` − 1 copies of the picked things at `k × step`; a grid's at `i × across + j × down`
    (the picked things are the top left). No Rig, nothing linked.
21. **Re-space** `respace(scene, rig) -> bool`: the things that Ride on the Rig with no Orbit, Swing or Slide of their
    own are laid out evenly round the Rig's place at their mean distance, in the order they go round, the first
    staying where it is; each turned by how far it moved round, so they keep facing out. False when fewer than two.
22. **Placing a moving thing** `place_at(scene, reg, resolved, id, time, want: Vec2) -> bool` (the stage's drag):
    changes the setting that holds where the thing shows so it shows at `want` at `time`: an Orbit round a point moves
    its Centre; an Orbit round a thing changes Radius and Start angle; a Swing moves its Pivot; otherwise the place
    (or Shift when Shift is keyed: a key at `time`), turned back through the carrier of a Ride on (decision 10). Each
    keyed setting gets a key at `time`, as the inspector's edits do (`set_or_key`). The turn dot likewise writes Turn
    when Turn is keyed, else the turn; it is hidden on a thing that Aims (its turn is the aim's).

### Kit: loops (`things/light_table/loops.rs`)

23. **The readout** `check(scene, resolved) -> Loops { clean: bool, out: Vec<String>, can_nudge: bool }`. The truth is
    the table: the setups (frozen) at 0 and at the Length, and at one frame after each, must be the same table, piece
    for piece, as sets: each piece at the end matched to an unused piece at the start with the same material, finish,
    edge catch and Look overlay (Outline, Tint) whose posed outline is the same set of points (every segment's ends and
    middle, within 0.5 px), so a wheel of six equal prisms turned a sixth of a turn, or a square drum a quarter turn,
    counts as the same; lights likewise (their kind, spectrum, power and pose). Clean when both pairs match.
24. **What is out** comes from each move, in the list's order, for the first five things that are out:
    - Spin: steps = turns over the video × the thing's **sameness** n (decision 25); out by the distance to the nearest
      whole step: "Wheel ends 0.2 of a step out" (n > 1) or "Prism ends 0.3 of a turn out".
    - Orbit: laps ("Moon ends 0.25 of a lap out"); Slide: trips; Wobble, Jiggle, Breathe: their repeats; Ripple: waves
      passed (on Whole outline also round the outline) – "of a wave out".
    - Swing: "Pendulum dies down, so it can't loop" when Dies down is above 0; else swings.
    - Gear link: its turns against its own sameness ("Gear ends 0.3 of a turn out: change its ratio").
    - A keyed setting whose value at the end differs from the start's: "Lens: Thickness ends at another value".
    - Blink: "Lamp blinks out of step with the Length" unless (on + off) goes into the Length a whole number of times and
      Starts at is a whole number of blinks; Off then on after 0: "Lamp switches on part way, so it can't loop".
    - When the table differs and no move explains it, the things that don't match: "Prism 3 isn't where it started".
25. **Sameness**: the largest n (1 to 24) for which the thing and everything riding on it (at time 0), turned by 1/n of
    a turn round the thing's posed place, is the same set (decision 23's comparison). A Rig made by Copy around with six
    equal prisms gets 6; a square mirror drum on its own gets 4; a Rig with nothing on it counts as 1 (but a lone Rig
    shows nothing, so the table matches anyway).
26. **Nudge to loop** `nudge(scene, reg, resolved) -> Vec<String>` changes, for every move that isn't whole, its speed
    to the nearest one that is (at least one step when it moved at all): Spin's and Orbit's Turns a minute, Slide's
    Speed, Wobble's, Jiggle's and Breathe's How fast, each Ripple set's Speed; a Swing's Length (its period then fits);
    a keyed rate has every key (and its plain value) scaled by the same factor. It lists what changed ("Wheel: Spin 13 →
    12.5 turns a minute"). One undo step in the editor. Gear links, keyed settings and Blink aren't nudged (they are
    named in the readout as before).

### Editor (`bpe-studio`)

27. **Following the setup**: `follow_light_setup` uses `of_frame` with the scene's frame time (1 / fps) and the Loop
    switch; the job's frame number becomes `round(time × fps)` (counted round the Length's frames when Loop is on), so a
    paused frame's grain is the frame's own. `LightRun::set` also compares `poses` (a rig moved changes no print).
28. **Rig tool** (`light_mode/rig_tool.rs`), on the rail after Pen (`Tool::Rig`, "Rig", hint "Pick what it does, then
    drag from the thing that moves"): the strip offers chips **Orbit**, **Ride on**, **Aim at**, **Spin**, **Copy
    around** with a count (2 to 64, default 6), **Mirror copy**, **Copy in a row** with a count (default 5), **Copy in a
    grid** with columns and rows (default 3 × 3), and a plain **+ Rig** button (adds a Rig in the middle of what is
    seen). While dragging: a dashed line from the mover and a label ("go round Prism", "go round this point", "ride on
    Wheel", "point at Mirror", "6 round here", "mirror across this line", "5 in a row", "3 × 3"). Let go: the edit, one
    undo step, the mover picked. Spin is a click on a thing. Mirror copy and the copies use the picked things (the
    strip says to pick some first when none are), dragged from anywhere. Refusals go to the status line.
29. **Stage**: helpers come from the setup's poses and outlines (decision 16). A Rig is a hub marker (a small circle
    with a cross) picked and dragged like a light. A drag uses `place_at`; the turn dot writes through decision 22.
    **Show where things go** (Select's strip, on until switched off): the picked things that move draw their outline
    (a light, its marker's dot) at 8 moments 0.25 s apart ahead of the playhead, faint and fading. The picked thing's
    move handles: an Orbit's ring (dashed, round its centre) with a square on it that drags Radius; a Swing's pivot dot
    that drags Pivot; a Slide's path (dashed) with its points as squares that drag them. Locked things show none.
30. **Inspector**: the Moves card's body (`look_editor/light_moves.rs`) shows Pose (Shift, Turn, Size), then the
    list of moves with "+ Add move" (every kind; one click adds it to every picked thing with a Moves card), each row
    with its eye ("Stop" / show) and the row menu (rename, duplicate, remove = "Let go"), then the picked move's
    settings. Its "thing" setting is a menu of the scene's Light things by name (not itself; ones that would make a
    loop greyed with "That would make a loop") with "None: the point below" (Orbit, Aim at) or "Nothing" first. A
    Rig's Moves card has a **Re-space** button. The root's Video card shows **Loop** only in a Light scene.
31. **Timeline**: in a Light scene the hint becomes the usual one (keys exist now); above the lanes a **Loops
    cleanly** row: a green "Loops cleanly" or, in the problem colour, "Doesn't loop: " and the first thing out, its hover
    listing all, and a **Nudge to loop** button when something can be nudged; after a nudge the status line lists what
    changed. Worked out again only when the scene changes (`revision`).
32. **Several picked**: the inspector's edits already reach each picked thing whose card is of the same kind
    (`reached_key`). `Edit::AddLayer` on a Moves card in a Light scene adds the move to every picked thing with a Moves
    card (each its own layer); other layer edits stay on the primary thing.

## Edge cases

- A move naming a thing that is gone or hidden: the move does nothing (Orbit and Aim fall back to their point).
- Ride on a thing in a hidden Folder: still rides (a hidden thing still has a pose).
- Length 0 never happens (the setting's range starts at 1 s). Fps from the scene (1 to 240).
- Size 0 or negative from a file: clamped to 0.01. Swing Length below 1 px: 1 px. Oval 0: treated as 0.01.
- A deformed outline that crosses itself (a huge ripple on a thin rod): drawn as given; the engine copes with crossing
  outlines as with any drawn shape. Sample cap 512 keeps the engine fast.
- Copy around with count 1: refused ("Copy around needs at least two"). Mirror line shorter than 4 px: refused.
- Copying a locked thing: the copies are unlocked.
- Nudge when everything already loops: nothing changes and the status line says so.
- Keys on a layer's setting go with the layer when it's removed (`Edit::RemoveLayer` already drops them).

## Things not to do

- Don't change `bpe-light` or its shaders: the engine already blends poses across the shutter (part 1).
- Don't remember motion between frames (no stepping): any time is worked out on its own.
- Don't use `f32::sin` and friends in the kit (clippy refuses): `bpe_core::maths`.
- Don't link copies: every copy owns its settings; Ride on is the only tie, and it's a move the user can see and remove.
- Don't build Slow light timing, the Camera's other Exposure settings, Drift or Dust (later parts).
- Don't run the graphics card check: nothing drawn by the engine changes (CI's fast checks decide).

## Steps and how each is checked

1. Core slots (decision 1, 2): `ids.rs` tests updated for the new slot's place. `cargo test -p bpe-core ids`.
2. Kit cards and kinds (3 to 8): registration tests in `modules/light_table/mod.rs` (every card, every move kind
   registered, keys on numbers, no pulses), `things/light_table/mod.rs` (Rig only in Light scenes, its slots).
3. Motion (9 to 13): `motion.rs` tests: a spin at 15 turns a minute is a quarter turn at 1 s; keyed 10 → 20 over 2 s
   turns 0.5 turns in 2 s; speeds up and slows down end at rest; an orbit's place at a quarter lap; the pendulum's
   period at a small and a large angle; slide loop and there-and-back distances; ride on carries a rider round a
   spinning rig keeping its distance; gear 3:2; aim points at the target; a ride loop is refused with the note.
4. Deform (14): a rippled block's outline is closed (each segment starts where the last ended), its corners stay where
   they were, its top edge moves by the height at a crest, tangents are continuous between samples (no turn over a
   degree between neighbouring arcs on a smooth run); jiggle and breathe on a ball keep it closed; breathe along x
   doubles a block's width.
5. Setup (15, 16): a spinning prism gives keys across a half-open shutter (more than one, the first at the frame's
   time); a still one 1 key; Shutter 0 gives 1 key; a keyed lens thickness reaches the engine's outline at the middle
   of the shutter; `tests/light_edits.rs` now also keys a number on each card and checks the print moves between two
   times.
6. Rig tools (17 to 22): copy around makes a Rig and N riders evenly spaced, each with Ride on; mirror copy reflects
   place, turn and flips the shape (a right prism's posed outline is the mirror image); row and grid counts and
   places; re-space; place_at for each case lands the thing at the point asked.
7. Loops (23 to 26): a Copy-around wheel of six at 13 turns a minute in a 4 s video doesn't loop, names "Wheel ends
   0.2 of a step out", nudges to 12.5 and then loops; a square drum loops at a quarter turn; a dying swing says so; a
   keyed value that ends differently is named; a still scene loops.
8. Editor (27 to 32): stage tests (kittest, headless studio) for the Rig tool's orbit drag, copy around, the hub
   marker picked and dragged, dragging an orbiting thing moves its centre, the turn dot on a keyed Turn adds a key;
   inspector test that Moves shows and + Add move reaches two picked things, Loop shows only in Light; timeline test
   that the readout and Nudge show and the nudge makes it loop.
9. `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, the touched crates' tests (`bpe-core` ids,
   `bpe-kit` light tests and `tests/light_edits.rs`, `tests/restarts.rs`, `bpe-studio` light_mode, inspector and
   timeline tests). CI runs the rest. No card check (nothing the engine draws changes).
10. Notes: `docs/notes/light.md` "Part 4 (as built)"; the plan's "As built" below.
