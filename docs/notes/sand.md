# Sand mode

Spec: `docs/superpowers/specs/2026-12-02-sand-mode-design.md` (real grains, from extremely fine sand to rocks; two
parts, S1 the engine and its drawing, S2 Sand scenes in the editor). Plan: `docs/superpowers/plans/sand-mode/`
(`s1-engine.md`, with its "As built and measured" section). The behaviour reference is Aedan's Sand Feel sketch,
`/mnt/project-files/ballphysics/new-modes/sand-feel-src/` (`dem.js` the engine, `page3.src.html` the presets,
palettes and drawing, `measure-slope.js` its heap's slope in Node).

## Part S1: the sand engine and its drawing (as built)

A new crate, `bpe-sand` (after `bpe-water`, before `bpe-kit`; it depends on `bpe-core`, `bpe-gfx` and `bpe-water`).
**Nothing in the program changes**: no scene kind, no editor. S2 wires it in.

### What it is

Every grain is a hard stone on the graphics card (wgpu compute, WGSL in `src/body/shaders/`): a port of the sketch's
soft-sphere engine with a sideways spring that holds until it slips (grip), rolling resistance and bounce, and clumps
of circles for grains with corners. The world is the 1080 px wide screen, y down. The sketch's numbers are scaled
from its 360 px box by 3 (gravity 4,200 px/s², stiffness x 9, so a grain sinks into its neighbours the same share of
its size); every number is in `src/numbers.rs` and the plan's table "The numbers". Walls are `bpe-water`'s
`SolidField` (rock, thin walls, the course's edge); the field's cell is half the smallest grain (0.5 to 4 px).

The step is the sketch's, `0.36 / sqrt(2k / m)` for the lightest grain any kind can make, and a frame is the same
whole number of steps every frame (`clock_for`): about 700 steps a frame at 1 px, 233 at 3 px, 70 at 10 px, 18 for
45 px rocks. That cost is what the speed table below measures.

### The interface S2 builds on (`lib.rs`)

- `SandKind { size, mix, corners, grip, rolling, bounce, seed }` (`kind.rs`), `Preset` (Extremely fine, Fine sand,
  Beach sand, Coarse sand, Gravel, Rocky, Sand with pebbles, at the sizes their names say), `SketchFeel` and
  `SandKind::from_sketch` (a feel saved in the Sand Feel page), `mended()` (any kind made legal).
- `Shapes::make(kind)` (`shape.rs`): 32 shapes a kind made from its seed and Corners, plus one round shape for
  grains under 3 px (`ROUND_BELOW`; their Corners add to Rolling instead). A shape is up to 12 circles and its hull.
- `SandGpu::new(device, queue)` (the programs, made once a device), `Sand::new(gpu, field, gravity, kinds)`,
  `Sand::field_layout(kinds, lo, hi)` (the field's layout for these kinds), `set_field`, `set_spouts(&[Spout])`,
  `fill(&[Fill])` (packs and settles before frame 0), `add(&[Grain])` (exactly as given), `frame()`,
  `frame_scaled(s)` (slow motion), `wait()`, `read() -> Vec<GrainOut>`, `count()`, `report()` (two frames late,
  never waiting), `buffers()` (for drawing), `set_most_grains`, `state()` / `from_state` (restart points, bytes with
  `SandState::to_bytes`), `card_bytes()`.
- `Spout { kind, at, aim, width, rate (px² a second), speed, start, stop, level, drift }`, `Fill { kind, outline,
  fullness, level, bands }` (`pour.rs`).
- Takes (`take/`): `TakeWriter::new(dir)`, `push(&sand)` once a frame, `finish()`; `TakeReader::open(dir)`,
  `moment(frame)` (any frame, in any order), `point(frame) -> SandState` (a restart point, every 120 frames; one
  past the take's end, left by a longer take in the same folder, is refused).
- Drawing (`draw/`): `SandDrawGpu::new`, `SandDraw::new(gpu, field, kinds)`, `draw(&buffers, &View, &SandLook)`,
  `draw_moment(&TakeMoment, ..)`, `read()`; `SandLook::of(Palette, kinds)`, `KindLook`, `Palette` (Natural and the
  sketch's palettes, 64 levels).
- `scenes` (feature `test-scenes`): the sketch's heap, steps and hourglass, a column, a funnel; `probe`: column tops,
  a heap's slope as the sketch reads it, a neck counter, PNG saving.

### A frame (`body/mod.rs::play`)

Grains keep their place in the buffers (a grain's serial is its index; a grain that leaves is marked gone and its
serial never reused). Every grain sums the forces of its own contacts in a fixed order (gather, never scatter), and a
pair is worked out as its owner sees it, the other side taking the exact negative, so a run repeats to the bit on the
same card.

1. The spouts' candidates are made on the processor, each as if it left the mouth a moment before the frame (up to a
   frame, plus the time its own size takes to come out), at the place and speed that fall gives it, so a stream is
   one even fall (born all at the frame's start, a frame's batch fell together and the stream showed as a ladder).
   Its fall is traced against the solids first (`pour::clear_fall`), and a grain whose fall meets one within that
   moment is born at the last place it was clear, coming at it: never past a thin wall under the mouth, nor in it.
   A mouth carries at most what its width and speed pack (the sketch's cap). At the frame's first step a birth
   pass on the card drops any that overlap a grain or a solid, so a buried spout stops pouring, and places the rest
   in order up to the most grains (every candidate goes to the card: a cut on the processor would hang on how late
   the card's reports come back, and a buried spout's dropped births once took all the room).
2. Each step: the moving grid of the awake grains (hashed bins by size level, five levels, a grain searching every
   level), then `cs_contact` (pushes, the sideways springs kept in history double-buffered by step parity, rolling
   resistance, walls from the field), then `cs_move` (the step, the speed cap, and a hard face guard: a circle whose
   middle went inside a solid is put back on its face and its speed into it taken away).
3. Once a whole frame of steps (so four quarter frames of slow motion equal one frame to the bit): the touches
   (`cs_touch`: held from below, on an awake grain, on a fast one; each column's top and its flow), sleeping and
   waking (`cs_sleep`), and the still grid of the sleepers. The still grid is also made before the steps whenever
   sleepers changed outside the frames (a restart point, a bigger table).

**Sleeping.** A grain sleeps when it has been slow for 15 frames, is buried 1.8 sizes under the lowest top of the
columns two either side, is held (a contact pointing down more than 0.3 of its length, or a floor), nothing it leans
on is awake and fast, and nothing anywhere under it in its column or the next either side falls faster than its
sleep speed (so sand over a neck or a hole stays awake while anything below it drains, and the hourglass needs no
hand-placed zone). A sleeper wakes when an awake grain hits it, when it is dug out, when nothing holds it, or when a
grain under it is awake and fast. Sleepers are frozen and infinitely heavy to awake grains.

**Fills** pack nesting rows at the kind's own sizes, settle inside their outline for up to 240 frames before frame
0, are topped up (up to three passes), and their colour levels are set again by each grain's settled height.

### Takes

Sixty moments a scene second, one chunk file a second (`bpe-water`'s chunk files): a key moment (every grain's pose)
then change moments (only the grains whose quantized pose changed, found on the card by `take/shaders/moved.wgsl`).
Places in 1/16 px (1/8 px on a course over 4,096 px), angles in 1/65,536 of a turn; a round grain's turning alone is
not a change. A grain's looks are kept once, in the looks file of the second it is born. A take made by another
engine (a hash of the engine's sources and `ENGINE_VERSION`) is refused. A still heap's change moment is about 1.4 %
of its key moment. A broken moment or restart point is refused, never a panic (sizes bounded by what their packed
bytes could unpack to, serials checked before they are added, a restart point's springs matching its grains).

### Drawing (`draw/shaders/grains.wgsl`)

Two passes: every grain as a quad, summed into a float picture (colour times coverage, and coverage), then the back,
the solids (a 1 px smoothed edge) and the grains over them. Round grains are discs lit from the upper left (the
sketch's sprite) whose smoothed edges add up to the disc's area; rocks are their hull in a darker body and a lighter
face nudged toward the light; a grain under 2 px across is a tent two pixels wide holding its area, so fine sand
never flickers as it moves by part of a pixel. Every place is rounded first as a take keeps it, so a take's moment
draws exactly as the body did. Natural colours: sand tones under 10 px, stone tones above, picked by serial.

### Checks

- `tests/` (each a file): `body`, `grid`, `contact`, `sleep`, `pours`, `repeat`, `take`, `draw` run on lavapipe in a
  container (sleep about 20 minutes, the rest a few each; `--test-threads=2`). `behaviour` (the sketch's slopes, the
  same knobs at different sizes, a mixed pour, rocks steeper) is slow on a software card: run it in `--release`.
- **Quick and full size** (S2, 2026-12-02): the six slowest checks took 11 to 23 minutes each in the card job's
  debug build and stretched its test step from about 8 to 30 minutes. Each now runs quick on every pull request and
  at full size as a measuring run (`*_full_size`, ignored; `sand-card.yml` what `checks`, or the `sand-card-checks`
  label). Quick: the 28.4 px heaps poured 6 s and left 2 s from two seeds, held within 4 degrees of what they measured
  on the software card (Beach 20.4, Rocky 24.7: a smaller heap stands lower, rocks the most) and Rocky at least 2
  degrees steeper (4.3 apart); the same knobs at 5 and 10 px within 8 degrees (23.4 and 26.1 on the software card, 27.2 and 21.1 on the owner's:
  two seeds read far apart in heaps this small); the mixed pour from
  one seed, left still 1 s (1.10); the thin wall dropped from 600 px for 60 frames; the knobs at their ends for 60
  frames with three times the rates and speeds. In release on lavapipe the quick `behaviour` took 13 minutes and
  `contact` 4 (two at a time); in the card job each quick check takes 4 to 6 minutes (from 11 to 23), and the job's
  test step went from about 30 minutes to 23 (with Light part 1's checks added). The full-size ones keep the S1
  numbers below.
- `draw_pinned` against `tests/golden-sand-draw.txt`, made on the owner's card by "Refresh GPU pictures" only.
- `look` (ignored): the full-size look check, 1080 x 1920 pictures of the heaps and the hourglass with their 1:1
  quarters and a still heap's two frames and their difference.
- `shots` (ignored): `pace` and `clips` for the owner's card.
- CI: `affected.py` sets `sand` when `bpe-sand` is affected; the card job then runs "Sand speed on the owner's card"
  (`continue-on-error`, the `sand pace:` lines in the job summary).

**Sand on the owner's card** (`.github/workflows/sand-card.yml`): `pace`, `clips`, `look` or `checks` (the full-size
sand checks, one at a time) on the owner's card, the result as the run's artifact (kept 7 days). A workflow change
can't be started from Actions until it is on main; a label on the pull request starts it from the branch:
`sand-card-pace`, `sand-card-clips`, `sand-card-look`, `sand-card-checks`,
`sand-card-finest` (the clip of extremely fine sand), `sand-card-long-pour` (a 1 px heap poured 30 s, a pace line
every 5 s, `SAND_PACE_EVERY`). Remove and add the label again to run it again. A fork's pull request never runs it.

### How fast, on the owner's card

Measured by `shots::pace` on the owner's AMD RX 9070 XT (2026-12-02): Beach-knob sand, 4 s of scene each, a take
written as it goes. "Work" is seconds of making a second of scene (physics and take together).

| Size | Steps a frame | Heap: grains, work | Hourglass: grains (awake), work | Steps scene: grains, work |
| --- | --- | --- | --- | --- |
| 1 px | 701 | 40,678, 8.3 s | 213,851 (75,610), 17.6 s | 43,726, 8.5 s |
| 2 px | 427 | 12,702, 4.1 s | 62,323 (17,689), 5.2 s | 13,575, 4.4 s |
| 4 px | 214 | 3,106, 1.8 s | 15,578 (7,046), 2.5 s | 3,336, 1.9 s |
| 10 px | 86 | 475, 0.6 s | 2,510 (2,132), 0.9 s | 510, 0.6 s |
| 30 px | 29 | 143, 0.2 s | 300 (156), 0.3 s | 119, 0.2 s |
| 90 px | 10 | 21, 0.1 s | 37 (22), 0.1 s | 17, 0.1 s |

The take is about 7 MB a scene second for the 1 px heap and 32 MB for the full 1 px hourglass. Filling and settling
the 1 px hourglass takes 76 s before frame 0. A heap being poured from high up stays awake right through while the
stream lands (the stream hits at about 3,500 px/s and the young heap's base still spreads); it sleeps from below
within a second of the pour stopping. For comparison, Water's final takes about 10 s of work a scene second.

**A long pour** (`sand-card-long-pour`, the same 1 px heap poured 30 s): 9.0 s of work a scene second over the
first 5 s, then 16.4, 16.3, 16.5, 17.5 and 17.8 s for each 5 s after; the awake grains level off at 64,000 to 71,000
(of 296,000 by 30 s: the stream, the surface and the spreading foot), so the cost levels off too, at about 1.7 times
Water's. The take is about 20 MB a scene second.

### Rulings made in S1 (the plan's ledger)

- Held is the sketch's (a contact pointing down more than 0.3 of its length); a few still grains rest on contacts
  0 to 17 degrees under level and stay awake, so the sleep tests let one grain in a hundred stay awake deep.
- The flow rule (nothing draining under a grain) is added to the spec's "nothing it leans on moving": that alone let
  an arch over the funnel hole sleep in a pause and stop the flow.
- A test hourglass's neck is measured between the walls' faces, not their middles.
- The heap test's awake share is under 30 % (a heap of ~1,100 8 px grains has about three layers in the surface band
  the spec keeps awake); a still heap's change moment is under 2 % of its key (measured 1.4 %).
- A spout pours at most what its mouth carries (the sketch's cap), so the pour tests' counts follow it.
- Rolling resistance takes away the turn the contact's own push and spring give the pair in the step, plus at most
  min(1/2, 1/N) of the pair's roll so far, N the grain's contacts the step before; all within Rolling times the push
  times the pair's radius. Taking only the share let a round grain on a gentle slope creep at 0.7 to 1 px/s for ever
  (the owner's card found it; the sketch does the same), so a grain on a slope gentler than its Rolling now stays put.
- A pair's grip, rolling and bounce are the mean of the two kinds'.
- Slopes are compared with the sketch's own means over fourteen seeds (its six-seed means read a few degrees high):
  Beach 18.4 px 25.9 (here 22.1), Beach 28.4 px 22.6 (21.5), Rocky 29.6 (30.3), each a mean over four seeds.
- A mixed pour's foot over top only has to be over 1 (the spec's words), measured on a heap of 9.2 px grains (117
  across the box; 1.03 to 1.17 by seed, a mean of 1.09). The sketch's 18.4 px heap (59 across) sorted partly by its
  buried small grains spinning back and forth; without that and without the creep it reads 0.93 to 1.01 here: a
  face only a few grains deep sorts little. "Still" is under a tenth of a pixel a frame (a surface grain crept at
  3.7 px/s on the owner's card before the rolling fix).
- A spout's grains are born clear of the solids along their fall, and every candidate goes to the card, which
  places them up to the most grains (the final review's findings).

### What S2 needs

- A Sand scene kind and the chooser's fourth button; Sand things (kinds of sand, spouts, fills, rock) and their
  cards; the draft played on `Sand` on a thread of its own, drawn with `SandDraw` every frame.
- Finals made by themselves into a take (`TakeWriter`), played back with `TakeReader` and `draw_moment`, restart
  points for scrubbing.
- The look scenes into `bpe-kit`'s `full_size_look.rs`.
- The decision on the finest size, from Aedan (below).

### The decision before S2

1 px sand works and is about as dear as Water in a heap of the size the pace runs pour in 4 s (8.3 s of work a scene
second), and levels off at 16 to 18 s in a long pour or a full hourglass (about 1.7 times Water). 2 px costs about
half that. Aedan chose (2026-12-02 15:24Z): **keep 1 px as the finest**. S2 builds on it.

## Part S2: Sand scenes in the editor (as built)

Plan `docs/superpowers/plans/sand-mode/s2-editor.md` (decisions 1 to 25 are the calls; its ledger's rulings are
below). Sand is the editor's fourth scene kind: the New scene chooser has a Sand tile.

### The core and the kit

- `bpe-core`: `SimKind::Sand` ("a Sand scene"), four slots after `Squad` (`SandWorld` "Sand world", `Grains`,
  `SandFeel` "Feel", `SandColour` "Colour"; `SlotId::SAND_ORDER`). `Form` and `Main` are in Water and Sand; `Look`,
  `Shader` and `Grade` only in Balls and Water. Scene files are format 15.
- `bpe-kit/src/things/sand/`: the Sand things (`sand`, `sand_spout`, `sand_fill`; no settings of their own) and
  `new_sand_scene` (decision 19: a box course open at the top, one Beach sand, one Spout at (0, -700), 10 s). A Sand
  scene's course is Water's own Course, Pieces and Walls with only their Shape card (`add_thing` skips slots the
  scene kind can't have), always fixed.
  - `setup.rs`: `SandSetup`, the scene as the engine's inputs at a draft factor 1 to 4 (every Grain size times the
    factor; a Sand under 3 px true keeps its round draft with corners as rolling). `play_frame` hands each video
    frame's Spouts (keyframes and Starts/Stops read at the video time, an off spout a Rate of 0), gravity and Speed
    (slow motion as `frame_scaled`). `print` covers everything decision 5 lists (Colour's Drift included, the palette,
    Back, Rock and Draft grains not). A spout in rock or with no Sand pours nothing and says why (`IN_ROCK`, `NO_SAND`);
    the ninth Sand on is left out (`TOO_MANY_SANDS`).
  - `field.rs`: the course's distances worked out again away from its faces (the carved field holds 48 px at most
    and reads seams where strokes overlap, which a big grain would feel as shelves). Water's field is untouched.
  - `neck.rs`: the narrowest neck from the spouts and fills (widest path on a 4 px field, never against gravity);
    `most_factor` caps the draft where a neck is under 6 draft grains.
  - `finals.rs`: `SandMake` makes the final at factor 1 into a take in the shared finals folder (`Finals::take_dir`,
    a `"sand"` tag in the print) with its book `sand.ron` (`SandBook`); `Finals::book` reads either kind's book, so
    the budget, the 30-day sweep and the by-itself marks see Sand takes. A make resumes its own take from the newest
    restart point (every 120 frames); a take of the scene as it was is not reused. The engine print is the sand
    engine's, Sand's own build print (`sand_sources_print.rs`) and Water's (the course is Water's carving).
- `bpe-kit/src/modules/sand/`: the cards (Sand world, Grains, Feel, Colour, Spout, Fill), `PRESETS`, `preset_of`
  and `size_name` (Extremely fine under 1.5 px, Fine sand, Sand, Coarse sand, Grit, Gravel, Rocky from 30).
- `bpe-sand` additions: `Sand::set_gravity` (wakes every grain), the take's head written after every whole second,
  `TakeWriter::resume`, `TakeReader::open_stored` (the pinned take, no engine check), and `TakeReader::moment`
  hands the moment it last built back as it is (the stage asks each time it repaints).
- The pinned take: `bpe-kit/tests/data/sand-take/` (212 grains of 8 px, 2 s, made once by an ignored test) and
  `sand_take_pinned.rs` against `golden-sand-take.txt`, text only (frame, grains, a hash of poses and looks): how a
  moment draws is S1's `golden-sand-draw`, so S2 has no card picture of its own.
- `full_size_look.rs` has the four sand scenes (`sand-extremely-fine`, `sand-beach`, `sand-gravel`, `sand-rocky`).

### The editor (`bpe-studio/src/sand_mode/`)

- `draft.rs`: the draft on a thread on the window's card, a frame at a time under the body's lock (the thread waits
  for each frame's card work with the lock let go), restart copies every 120 frames so going back is exact, and the
  playhead at most 6 frames past the draft where no final is made. `auto.rs`: Auto's factor (first pick 8 px, else
  4 times; moves only after a play or before a paused physics edit, Water's `move_after`), capped by the neck
  (found on a 2 px field in the editor, keyed by the course, sources and gravity).
- `stage.rs`, `tools.rs`: the stage laid out as Water's and sharing its state (`studio.water_stage`) and course
  tools; Spout (a click places one) and Fill (a click places a box, a drag draws its outline) with their markers and
  handles (Water's Pour and Fill handles). The strip's right end says what the draft is ("draft, grains 3 times
  bigger", "draft at true size: the final's own sand", "not 4: an opening is only 40 px wide, so the draft plays
  slower"); while playing, the grains and how fast the draft plays.
- `picture.rs`: `SandDraw` draws the draft, or the final's take moment where it is made (drawn by the draft body's
  own drawing, only while that body is the scene's current setup).
- `final_job.rs`, `final_ui.rs`: `SandFinal` beside `WaterFinal`, on R1's folder, switch, budget, quiet time and
  rules (`FinalJob` is generic over its result). The Finals menu's switch, budget and Clear act on both; a Sand
  scene hides Preview final frame and has no timeline Final lane (the status line and the stage show the final).
  The room a final needs is 64 bytes a grain a second until a make has measured a second of its own. Opening
  another scene stops the Sand final, by hand or by itself, and keeps its half-made take (it isn't put aside as
  an edit's is). Where the final is made the playhead plays at real time; past it, it waits for the draft.
- The inspector: a Sand's Grains and Feel sliders are knobs (`widgets::Knob` through the grid's `knobs` hook: Grain
  size on a log rail, words at the rail's ends, a readout under the rail) and a Start from row of the seven presets
  sets the six knobs on every selected Sand in one undo step (`Edit::SandPreset`), the matched preset picked. Saved
  feels (`SAVED_FEELS`) follow, none yet. A Sand scene's root shows Video and Sand world; no Effects, Grade,
  export, Video mode, sound or lights (each says so).

### Rulings made in S2 (the plan's ledger)

- The course's field is worked out again for sand and the neck finder works out its own clearance: a carved
  field's seams and 48 px band would be walls for big grains.
- Colour's Drift is physics (the take keeps each grain's colour level); the palette is look only.
- No free-room check before a Sand make (takes are small); a take folder that isn't this scene's usable own is
  emptied before a fresh make, and the sweep skips locked takes (Water's too).
- A Sand final is remade when Water's engine changes (the course is Water's carving), never the other way round.
- The pinned take keeps only its text golden; the card check runs only for drawing changes (Aedan via the
  coordinator, 2026-12-02 16:21Z).
- A Spout and a Fill show Position only (a spout aims by its Aim, a fill's shape is its card's).
- The draft factor carries why it is what it is (`DraftFactor { factor, auto, capped }`), and Auto keeps its own
  pick past the cap so the words can say what the opening holds it to.
- The Sand stage shares the Water stage's state and calls Water's course tools directly, and the course preview
  while carving is worked out on a thread past Water's limit, as Water's.
- A knob's readout sits under its rail (the label column is too narrow); `Edit::SandPreset` carries a `SandKind`
  so saved feels use the same edit.
