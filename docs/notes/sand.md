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
  container (sleep about 20 minutes, contact about 14, the rest a few each; `--test-threads=2`). `behaviour` (the
  sketch's slopes, the same knobs at 2, 4 and 10 px, a mixed pour, rocks steeper) is slow on a software card: run it
  in `--release`.
- `draw_pinned` against `tests/golden-sand-draw.txt`, made on the owner's card by "Refresh GPU pictures" only.
- `look` (ignored): the full-size look check, 1080 x 1920 pictures of the heaps and the hourglass with their 1:1
  quarters and a still heap's two frames and their difference.
- `shots` (ignored): `pace` and `clips` for the owner's card.
- CI: `affected.py` sets `sand` when `bpe-sand` is affected; the card job then runs "Sand speed on the owner's card"
  (`continue-on-error`, the `sand pace:` lines in the job summary).

**Sand on the owner's card** (`.github/workflows/sand-card.yml`): `pace`, `clips` or `look` on the owner's card,
the result as the run's artifact (kept 7 days). Until the workflow is on main it can't be started from Actions; a
label on the pull request starts it from the branch: `sand-card-pace`, `sand-card-clips`, `sand-card-look`,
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
within a second of the pour stopping. So a long pour of fine sand costs more as its heap grows. For comparison,
Water's final takes about 10 s of work a scene second.

### Rulings made in S1 (the plan's ledger)

- Held is the sketch's (a contact pointing down more than 0.3 of its length); a few still grains rest on contacts
  0 to 17 degrees under level and stay awake, so the sleep tests let one grain in a hundred stay awake deep.
- The flow rule (nothing draining under a grain) is added to the spec's "nothing it leans on moving": that alone let
  an arch over the funnel hole sleep in a pause and stop the flow.
- A test hourglass's neck is measured between the walls' faces, not their middles.
- The heap test's awake share is under 30 % (a heap of ~1,100 8 px grains has about three layers in the surface band
  the spec keeps awake); a still heap's change moment is under 2 % of its key (measured 1.4 %).
- A spout pours at most what its mouth carries (the sketch's cap), so the pour tests' counts follow it.
- Rolling resistance stops at most min(1/2, 1/N) of a pair's roll in a step, N the grain's contacts the step before.
- A pair's grip, rolling and bounce are the mean of the two kinds'.

### What S2 needs

- A Sand scene kind and the chooser's fourth button; Sand things (kinds of sand, spouts, fills, rock) and their
  cards; the draft played on `Sand` on a thread of its own, drawn with `SandDraw` every frame.
- Finals made by themselves into a take (`TakeWriter`), played back with `TakeReader` and `draw_moment`, restart
  points for scrubbing.
- The look scenes into `bpe-kit`'s `full_size_look.rs`.
- The decision on the finest size (below), from Aedan.
