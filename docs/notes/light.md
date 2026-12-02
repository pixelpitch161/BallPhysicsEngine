# Light mode

Spec: `docs/superpowers/specs/2026-11-26-light-mode-design.md` (light through glass on a table, eleven parts). Plans:
`docs/superpowers/plans/light-mode/`. Builder notes from the second design round:
`/mnt/project-files/ballphysics/light-mode/review-round-findings.md`.

## Part 1: the light engine (as built)

A new crate, `bpe-light` (after `bpe-gfx`, which it uses only for `headless_device` / `test_device`). **Nothing in the
program changes**: no Light things, no scene kind, no editor. Part 2 wires it in.

### What it is

A frozen description of a light table (`LightScene`: the table and its four walls, haze, pieces with an outline, a
material, a finish and their poses across the shutter, lights with a spectrum and power) becomes a picture of the
light on the graphics card (`LightEngine`). Paths carry four wavelengths at once, bend, split and bounce by Snell,
Fresnel (with polarisation shares) and the materials' rules, and the light they show (haze along the way, glow where
a surface scatters) is added up in whole numbers. `reference` is a slow exact tracer in f64 on the processor that the
tests compare the card with, event by event (`probe`) and picture by picture.

Units: metres, origin at the table's centre, y up. A `View` is the table rectangle the camera sees (centre and
height; width from the picture's aspect).

### The interface part 2 uses

- `LightEngine::new(device, queue)`; `draw(&scene, &frame) -> DrawStats` (clears, then one pass); `add_pass` (adds a
  pass with new samples; "clean when still" is passes added until clean); `sums()` (XYZ per pixel, light per m²,
  passes averaged); `raw_sums()`; `set_exposure`; `picture_texture()` (`Rgba16Float`, for the shared finish);
  `picture_srgb8()`; `probe(&scene, &rays)`; `set_batch_roots(Option<u32>)` (tests and measurements only).
- `FrameDesc::new(&scene, width, height, samples)` then set `draw` (`Strips` or `Lines`), `scatter_samples`,
  `frame` (the frame number picks every random choice, never the clock), `exposure`, `moment_mode` (`Lerp`, or
  `Nearest` for the measurement only). `slices: 0` (the default) lets the picture's size pick each light's slices.
- `Quality::{Draft, Good, Best, Final}` with `samples()` and `scatter_samples()` (numbers below).
- `measure::{grain, exposure_for, resolve_srgb8}`: the grain of a frame from two seeds, an exposure that puts the
  brightest half percent near white, and the card's picture curve on the processor.
- `scenes` (feature `test-scenes`): the test and harness scenes.

### How a frame is drawn

1. **Roots.** Each light's every sample (its wavelength offset, moment in the shutter and, for a lamp, start point)
   is cut into slices; a root is one slice of one sample, one thread on the card. The picture's size picks a light's
   slices (`pack::slices_for`): about 4 pixels of its spread each (a beam's or laser's width; a lamp's circle at half
   the table's diagonal), 32 to 4,096, so a root's work stays about the same at every picture size.
2. **Tracing** (`trace/strips.wgsl`, `path.wgsl`). *Strips* trace a slice's two edges and its middle together, event
   by event. Where all three meet the same surface the same way and the middle lies within 0.35 px of the edges'
   middle, the strip between the edges is filled. Where they part, the strip is cut in two halves (each re-traced
   from the light, drawn from this event on) until it is under half a pixel; at clear glass both the reflected and the
   passed strip are followed when each holds 2% or more of the light. Each root has a budget of 256 tasks per
   wavelength lane; past it, a strip that can't be split is spread into 8 lone lines across it. Scattering (a white
   surface, frosted glass, smoke) ends a strip: its glow is laid along the surface between the edges, and
   `scatter_samples` lone lines go on from points across it. *Lines* send `paths_per_root` (16) independent paths
   across the slice, every choice random. Lone paths of both kinds go through one job queue so the tracing function
   has one call site (inlining six copies made the software card take over 20 minutes to build the program).
3. **Records** (`trace/deposit.wgsl`). The tracing pass never touches the picture: every piece of light it shows (a
   strip's fill, up to 16 sub-lines a record; a line of haze; a glow at a point) is written as a record carrying its
   own seed.
4. **Filling** (`trace/fill.wgsl`). One workgroup to each record, its 64 threads sharing each sub-line's columns,
   adds the light to 64-bit whole-number sums (two 32-bit atomic adds with a carry, each value rounded by a dither
   hashed from the record's seed, the sub-line and the column). Because the sums are whole numbers and each record
   carries its seed, the picture never depends on the order or the batching: **the same frame twice is the same to
   the last bit**.
5. **Batches** (`engine.rs`). Roots go to the card in batches: the first of `batch_roots(w, h)` (4,096 up to
   540 x 960, fewer for bigger pictures), the next sized from the records per root just seen to fill about half the
   room (262,144 records). A batch whose records overflow is sent again as two halves; a single root with more than
   the room is sent in rounds, each keeping the next room's worth.
6. **Picture** (`trace/resolve.wgsl`): XYZ to linear Rec.709, exposure, a hue-keeping gamut map (towards the grey of
   the same luminance), highlights rolling towards white, extended Reinhard with white point 16; written as
   `Rgba16Float` and as dithered sRGB8.

### Decisions as built (where the plan's numbers moved)

- `EPS_MIN 1e-6 m`, `EPS_SAME 2e-6 m`, start offset `4e-6 m`, as planned. **`WALL_SLACK = 1e-5 m`**: a point that
  far outside the room still counts as inside, or about a quarter of the light in a mirror room "left" through its
  corners (both tracers).
- **A path takes 20,000 steps at most** (`path::MOST_STEPS`, events and graded steps together, both tracers): light
  trapped in a graded piece ends instead of keeping one thread busy for seconds.
- Smoke: when the job queue is full, a strip's remaining smoke work goes back on the task stack instead of being
  dropped.
- WGSL: a function never takes a pointer to an element of a local array picked by a varying index (naga's SPIR-V
  writer panics); `class` is a reserved word.
- The card's programs are made on first use (tracing on the first draw, the probe on the first probe). The software
  card in the cloud builds them in a few seconds.

### Why filling has its own pass

The first card runs reset the RX 9070 XT ("device lost") on the first full-size frame. Measured: at 540 x 960 one
batch of 64 Lighthouse roots took 1.6 s on the card (one wave of threads, each filling its own fan), slower than the
cloud's 4-core software card; filling was 80% of a root's time and the deposits 90%. A graphics card is fast only
when thousands of threads share work, and a strip's fan is uneven work for one thread. With fills as records shared
out by a second pass, a full-size Lighthouse frame at one sample went from 15 s (batches of 64) to 2.3 s on the
software card, and the card no longer resets.

### Checks

- `tests/optics.rs`, `tests/reference.rs`: indexes, Fresnel, Snell, group index, daylight white, prism deviation,
  ball lens focus in air and water, touching blocks bend nothing, energy kept, graded medium keeps its invariant.
- `tests/probe.rs`: 11 scenes x 48 rays, the card's first 12 events against the exact tracer (kind, piece, position
  within 2e-4 m growing by that much each event, energy, time, medium after).
- `tests/pictures.rs` (54 x 96): the same frame twice is the same to the last bit (strips and lines, moving and hard
  scenes); strips and lines each match the exact tracer (400,000 paths) in 6-pixel blocks on 8 scenes (worst block
  0.058, total light within 1%); daylight stays white; no lights, a beam pointing out, a beam outside the table and
  zero power all draw black; a mirror room with 200 mirrors finishes; blended and nearest moments differ only when
  pieces move.
- `tests/card_look.rs` (ignored): the harness below. `tests/look_dump.rs` (ignored): strips, lines and the exact
  tracer side by side at 270 x 480 (`LIGHT_OUT`, `LIGHT_ONLY`).
