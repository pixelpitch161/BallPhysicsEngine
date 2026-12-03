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
  `DrawStats` gives the roots, the time, the batches and the longest one, the records written, the tasks handed on
  and the most work one thread did in one pass (speed part). `set_options` (hidden) turns saved strips or handing on
  off, for the tests that compare the picture with and without them.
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
   from the light, drawn from this event on) until it is under half a pixel; at clear glass, in the first 8 glass
   events, both the reflected and the passed strip are followed when each holds 2% or more of the light. Each root has a budget of 256 tasks per
   wavelength lane; past it, a strip that can't be split is spread into 8 lone lines across it. Scattering (a white
   surface, frosted glass, smoke) ends a strip: its glow is laid along the surface between the edges, and
   `scatter_samples` lone lines go on from points across it. *Lines* send `paths_per_root` (16) independent paths
   across the slice, every choice random. Lone paths of both kinds go through one job queue so the tracing function
   has one call site (inlining six copies made the software card take over 20 minutes to build the program).
3. **Records** (`trace/deposit.wgsl`). The tracing pass never touches the picture: every piece of light it shows (a
   strip segment's fill; a line of haze; a glow at a point) is written as a record of 20 words carrying its own seed
   (speed part: one record for a whole strip segment when its sub-lines walk the same axis, else 16 sub-lines a
   record).
4. **Filling** (`trace/fill.wgsl`). One workgroup to each record adds the light to 64-bit whole-number sums (two
   32-bit atomic adds with a carry, each value rounded by a dither hashed from the record's seed and the pixel). A
   whole-segment record is filled a column at a time, all its sub-lines added up before the pixel is written once.
   Because the sums are whole numbers and each record carries its seed, the picture never depends on the order or
   the batching: **the same frame twice is the same to the last bit**.
5. **Batches** (`engine.rs`). Roots go to the card in batches: the first of `batch_roots(w, h)` (4,096 up to
   540 x 960, fewer for bigger pictures), then doubled while tracing takes under 150 ms (speed part). Each batch is
   the roots' pass and relay passes for the work they hand on (speed part). A batch whose records or handed-on tasks
   overflow the room is sent again as two halves.
6. **Picture** (`trace/resolve.wgsl`): XYZ to linear Rec.709, exposure, a hue-keeping gamut map (towards the grey of
   the same luminance), highlights rolling towards white, extended Reinhard with white point 16; written as
   `Rgba16Float` and as dithered sRGB8.

### Decisions as built (where the plan's numbers moved)

- `EPS_MIN 1e-6 m`, `EPS_SAME 2e-6 m`, start offset `4e-6 m`, as planned. **`WALL_SLACK = 1e-5 m`**: a point that
  far outside the room still counts as inside, or about a quarter of the light in a mirror room "left" through its
  corners (both tracers).
- **A path takes 20,000 steps at most** (`path::MOST_STEPS`, events and graded steps together, both tracers): light
  trapped in a graded piece ends instead of keeping one thread busy for seconds.
- **A root has a work budget** (`deposit.wgsl`: a path step, each of a strip's three paths counting, or a record
  written is one unit). Past `ROOT_WORK_SPLIT` (24,576) its strips stop splitting and branching and finish as lone
  lines; past `ROOT_WORK_MOST` (49,152) the root stops. Found by the harness film: on its second frame one Lighthouse
  root, its light caught in hundreds of thin strips bouncing inside a prism, wrote 214,000 records and took 2.4 s
  on the card, and Windows reset the card. Harness roots at full size use at most 18,000 units (the graded arc as
  lines; Lighthouse 8,800, mirror room 5,500, ball in water 16,600), so only trapped light meets the budget. The
  card runs a root on one thread, so a root's time is what the budget bounds, not a batch's.
- **Re-traced strips follow their parent by event number.** A branch is recorded as a bit at its glass event's
  number (and which way the task went); every other choice, and the roulette below 5% of a strip's light, is a draw
  hashed from the root and the event number, so a half re-traced from the light makes the same choices without using
  bits (keyed by a running count, one half crossing the roulette floor where its parent didn't shifted every later
  bit). While replaying, a half doesn't split where its parent matched.
- **Drawing starts at half-steps** (`Task.draw_from`): a step's segment, then its surface. Halves cut where the
  edges meet different kinds of surface draw that surface (its glow, its scattered light) but not the segment their
  parent drew; before, a seam's last half-pixel of light was lost.
- The record count stops at 2^30 (never wraps); `paths_per_root` and
  `scatter_samples` are held to 1..=256; a pass of another picture size starts again.
- Smoke: when the job queue is full, a strip's remaining smoke work goes back on the task stack instead of being
  dropped.
- Lone-path jobs past the queue's four are dropped (rare: the smoke guard sends a strip back as a task first while
  the stack has room).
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

### Measured on the card (AMD Radeon RX 9070 XT, driver 26.11.2, 2026-12-02)

From `tests/card_look.rs` on the owner's card (workflow run 46878559832). Grain is measured at exposure 1 from two
seeds of the same frame (sRGB levels of 255; *clean* is rms 0.6 or less and 99.9th percentile 4 or less). Times are
the card's, for one 1080 x 1920 frame unless marked.

**Strips against lines at the same time** (full size):

| Scene | Strips | Lines | Better |
| --- | --- | --- | --- |
| Lamp in a tank (clear) | clean at 32 samples, 1.9 s | rms 0.65 at 4,096, 22.5 s, not clean | strips, by far |
| Lighthouse (clear, haze) | rms 1.38 at 64, 11.7 s; 0.68 at 256, 48 s | rms 1.50 at 1,024, 9.3 s; 0.79 at 4,096, 35 s | even |
| Laser focus (clear) | rms 2.9 at 256, 0.26 s | rms 4.7 at 4,096, 0.40 s | strips |
| Red, green, blue lasers and a prism | rms 5.2 at 512, 0.47 s | rms 6.7 at 2,048, 0.40 s | strips |
| Mirror room, 20 mirrors | clean at 2, 51 ms | clean at 8, 19 ms | even |
| Ball in water (a ball lens) | rms 6.7 at 256, 3.5 s | rms 8.6 at 4,096, 0.35 s | lines |
| Frosted glass, smoke, white wall (scattered) | rms 6.6 at 512, 0.58 s | rms 5.1 at 512, 0.40 s | lines, a little |
| Dim glow | clean at 16, 35 ms | clean at 16, 83 ms | strips |

**Verdict.** *Clear light: strips.* They are what makes a lamp's light or a focused beam smooth at all; lines need
ten to a hundred times the paths there. The ball lens is the exception (its curved faces keep cutting strips in
two). *Scattered light: lone lines.* Past a white surface, frosted glass or smoke the light goes every way and a
strip has nothing to hold together; strips already hand scattered light on to lone lines (`scatter_samples`), which
is the right split. Strips stay the engine's way of drawing; `Draw::Lines` stays as a switch for measuring.

**Whole-number sums: kept.** The same frame twice is the same to the last bit on the card and the software card, in
both ways of drawing, moving or still; a laser focused to a point does not wrap round.

**Moments: blended (`Lerp`).** A path's moment poses the table by blending the pose keys, so a turning piece blurs
smoothly; nearest keys would show stepped copies. Both cost the same (the same work per path); the test checks that
they differ only when pieces move.

**Quality levels** (strips, `Quality::samples`; Draft at 540 x 960, the rest at full size):

| Scene | Draft (4) | Good (16) | Best (64) | Final (256) |
| --- | --- | --- | --- | --- |
| Lighthouse, still | 152 ms, rms 5.9 | 2.9 s, rms 2.4 | 11.7 s, rms 1.4 | 47.8 s, rms 0.68 |
| Lighthouse, turning (shutter 1/60 s at a quarter turn a second) | 142 ms, rms 6.3 | 3.0 s, rms 2.9 | 12.2 s, rms 1.7 | 48.9 s, rms 0.74 |
| Lamp in a tank | 47 ms | 0.9 s, rms 0.81 | 3.8 s, clean | 15.2 s, clean |
| Mirror room | 52 ms | 55 ms, clean | 168 ms, clean | 671 ms, clean |
| Laser focus | 15 ms | 19 ms | 71 ms | 265 ms, rms 2.9 |

A turning frame needs as many samples as a still one at this shutter: the blur is a few pixels, too small to hide
grain.

The table is from before the review's fixes. On the final code (runs 46906437252 and 46928294099) the still
Lighthouse at Final takes 58 s and the film's turning Lighthouse at Best 14.9 s a frame (16.0 s at most), about a
fifth slower: the fixes draw the light at seams and surface splits that the first build lost. The 240-frame film
holds its brightness from frame to frame (the frame average moves at most 0.4 of 255 levels between frames).

**Against the targets** (spec section 2):

- *Draft plays at 30 frames a second at the stage's size*: the Lighthouse Draft frame takes 152 ms, about 6.5 frames
  a second. **Missed** by about five times.
- *Final draws a clean full-size Lighthouse frame in under 5 seconds*: 58 s on the final code (48 s before the
  review's fixes), and still just short of clean (rms 0.68, 99.9% 6.4). **Missed** by about twelve times.
- *A 30-second video with moving pieces at Best exports in under 30 minutes*: the harness film (240 frames of the
  turning Lighthouse at Best) took 14.9 s a frame on the final code (16.0 s at most), so 1,800 frames take about
  **7.5 hours**. **Missed** by about fifteen times.

Where the time goes: the Lighthouse's lamp sits inside a ring of flint prisms in haze, and at every glass face a strip
keeps both the reflected and the passed light (each over 2% of the root's), so one sample fills the haze many times
over with fans. One strips sample of the Lighthouse at full size takes about 180 ms; 16 lines from each of the same
roots take 9 ms. The levers, none built yet: fill each strip as a shape (one write per pixel instead of about three
for the sub-lines), keep fewer weak branches as whole fans, and trace the Lighthouse at a lower picture size for
Draft. The spec's "Risks" says Aedan is told before part 2 when the export target can't be met.

### What part 2 takes, and what is left

Part 2 makes Light things and the Light scene in the editor and draws them with `LightEngine` (`FrameDesc`,
`add_pass` until clean when still, `picture_texture` into the shared finish). It has to know: `draw` and `add_pass`
block until the pass is done (3.4 s at Final for the Lighthouse since the speed part), so the editor draws on a worker and can only stop
between passes; a lost device panics in the read-backs; the sums take 24 bytes a pixel (a 2160 x 3840 picture is over
the default 128 MiB storage binding). Left for later parts: the Material and
Look cards (part 3; `edge_catch` and `glow_inside` exist as engine numbers at 0), the Shutter setting and rigs (part
4), Spotlight, Strip, Sun and Panel lights, more materials, graded media drawn as strips (part 9; today a graded step
is a line).

## Speed part (as built)

Plan: `docs/superpowers/plans/light-mode/speed-part.md`. Aedan chose "Speed up the engine first" (2026-12-02) when
part 1 missed every speed target. The light the engine draws is part 1's: the tests below hold it to rounding, and
the grain at every quality level matches part 1's table.

### What changed

- **Handing work on** (`trace/strips.wgsl`, `trace_main`, `relay_main`). A root runs on one thread, and one thread is
  slow (each step waits on memory), so a batch took as long as its slowest root, about 30 times the average in the
  Lighthouse. Now a thread that has done `HAND_ON` (64) units of work with two or more tasks waiting writes the tasks
  out after the records (`SPILL_WORDS` 68 words each: the root, the task, its own record seed sequence, the work and
  lane-task counts so far, its saved strip) and stops; relay passes run each on a thread of its own until none are
  left (`HAND_ON_DEPTH` 48 hand-ons at most). A handed-on task counts on from its thread's numbers, so the work
  budgets count along each branch: a root under them does exactly the same work, and a root that reaches them (light
  trapped in glass) may do more than on one thread, never less. The total stays bounded by the record and hand-on
  room; a lone root that overflows it is sent again with hand-ons off. The processor sends relay passes in rounds of eight (`RELAY_ROUND`), the window and the workgroups worked
  out on the card and copied to their own dispatch buffer (a buffer can't be a pass's storage and its dispatch source
  at once).
- **Saved reflected strips.** A reflected branch at clear glass keeps its three paths, already reflected, in one of
  eight per-thread slots and goes on from them instead of being traced again from the light (four in ten of a
  Lighthouse root's work was that). All slots taken: traced from the light as before. Whole numbers are kept in their
  own array (`g_cpu`): carried as a float's bits they can be flushed to zero.
- **Exact starting light per lane.** `init_path` and `set_mask` keep `start` to the lanes a strip holds. Part 1's
  strip keeping one lane of four kept the four-lane start, so its roulette floor was four times too high (and a saved
  strip and one traced from the light disagreed).
- **Reflected strips keep their lanes.** At dispersive glass only the passed light splits into lanes; the reflected
  strip carries all four, each with its own Fresnel share (`lane_reflectance`).
- **Strip fill in columns** (`trace/fill.wgsl`). A strip segment whose first and last sub-lines walk the same axis is
  one record, filled a column at a time with all its sub-lines added up before each pixel is written once (dither
  hashed from the record's seed, the column and the row). The first and last sub-lines must also run the same way
  along that axis, or some between would turn onto the other. One Lighthouse sample at full size went from 215 million
  pixel writes to 52 million.
- **Records of 20 words**, plain stores, each edge's start colour and one keep (haze thins every wavelength alike).
- **Bigger batches.** The record room comes from the device's storage binding (up to 2^21 records, and room for one
  handed-on task every eight records; 2 GiB bindings on the owner's card, so the full room). Batches double while
  tracing takes under 150 ms, halve past 300 ms, and keep to half the room at the records and hand-ons per root just
  seen. A batch that overflows is sent again in halves, and a lone root again on one thread with hand-ons off (its
  work budget keeps it far under the room), so part 1's rounds for one root are gone.
- **Poses in the tables** (`pose_base`): wgpu allows eight storage buffers a stage, and the counters needed one.
- **A lamp's starting medium** is worked out once a thread (every path of a sample starts at the same disc point).
- Kept: part 1's sample sequence. A four-dimensional Kronecker sequence cut the Lighthouse's worst grain by a third
  but more than doubled the lamp in a tank's (rms 0.83 to 2.01 at 16 samples).
- Not done: more slices (a narrower slice doesn't shorten the slowest root, and every root re-traces its start; work
  rose with slices on both cards); halves still re-trace their paths from the light (saving their two edges would
  need a middle-only replay: the next lever for Draft).

### Measured on the card (RX 9070 XT, runs 46974202517 and 46977971234, 2026-12-02)

| Scene (strips) | Draft (4, 540 x 960) | Good (16) | Best (64) | Final (256) |
| --- | --- | --- | --- | --- |
| Lighthouse, still | 55 ms, rms 5.9 | 0.27 s, rms 2.4 | 0.87 s, rms 1.4 | 3.4 s, rms 0.69 |
| Lighthouse, turning | 54 ms, rms 6.3 | 0.30 s, rms 2.9 | 0.91 s, rms 1.7 | 3.6 s, rms 0.74 |
| Lamp in a tank | 16 ms | 0.11 s, rms 0.81 | 0.39 s, clean | 1.4 s, clean |
| Mirror room | 46 ms | 49 ms, clean | 55 ms, clean | 136 ms, clean |
| Laser focus | 10 ms | 12 ms | 14 ms | 22 ms, rms 2.9 |
| Ball in water | 34 ms | 43 ms | 85 ms | 127 ms, rms 6.7 |

Part 1 on the same card: Lighthouse Draft 152 ms, Final 58 s, Best film 14.9 s a frame; lamp in a tank Final 15.1 s;
ball in water Final 3.5 s. The 240-frame turning Lighthouse film at Best: **0.89 s a frame** on average (2.3 s at
most), so a 30 s video takes about **27 minutes**.

On card profiles: the Draft frame is the critical path of handed-on work (the sum over relay passes of each pass's
slowest thread), about 28 µs a unit; handing on at 64 units gave 51 ms, at 128 61 ms, at 256 68 ms, at 512 88 ms.
Bigger frames are now limited by the fill (about 40 ms for 260,000 records) as much as the tracing.

**Against the targets:** *Final under 5 s*: **met** (3.4 s, rms 0.69 as before). *A 30 s moving video at Best under
30 minutes*: **met** (about 27 minutes, from the film). *Draft at 30 frames a second*: the Lighthouse, the hardest
scene, plays at about 18 (55 ms), **still missed** by about 1.7 times; the other harness scenes are at 30 or over
except the mirror room (46 ms) and frosted glass with smoke (95 ms, its scattered lone lines).

### Checks added

- `tests/pictures.rs`: `the_picture_does_not_depend_on_the_batches` (Lighthouse at 270 x 480 in batches of 64 roots
  and as sent: the same to the last bit); `handing_work_on_and_saved_strips_keep_the_picture` (each turned off with
  `set_options`: no pixel moves by more than 1e-4 of the brightest, total light within 1e-6; measured worst pixel 2.2e-7 with hand-ons off and 1.1e-5 with saved strips off, total
  light about 1e-8 for both).
- `tests/card_look.rs`: a `levels` part (the quality table alone).

## Part 2: Light scenes in the editor (as built)

Plan: `docs/superpowers/plans/light-mode/part2-light-scenes.md` (18 decisions). A fifth scene kind, **Light**, opens from
the New scene chooser (five tiles, 180 wide) on its own stage.

### The data

- `bpe-core`: `SimKind::Light`; slots `Table`, `LightAir` ("Air"), `Engine`, `Source`, `Spectrum`, `Medium` appended
  (so no slot's place moved); `Form` ("Shape") and `Material` also go in Light scenes. Scene files are **format 16**
  (12 to 15 still open). New sections "Walls", "Haze", "Paths", "Source", "Light colour", "Outline", "Made of",
  "Smoke patch" (not "Smoke": the Particles smoke look groups under that, and ranking it would move that group).
- `bpe-kit/src/things/light_table/`: things `light_source` "Light" (Source, Spectrum), `light_piece` "Piece" (Shape,
  Material), `light_volume` "Volume" (Shape, Medium), family "Light table", no settings of their own.
  `new_light_scene`: Table, Air and Engine on the root, the Camera, a "White beam" at (-480, 192) px turned -20° and a
  flint "Prism" of side 260 px in the middle.
- `bpe-kit/src/modules/light_table/`: the eight cards (`light.table` ... `light.medium`). Lengths are screen pixels;
  no setting keys or pulses yet (part 4).
- **Units**: a thing's place is its `transform.position` in pixels of the 1080 x 1920 screen (y down) and its turn
  `transform.rotation` (clockwise), as Water's and Sand's. The engine's table is 1 m tall: `PX_PER_M = 1920`, metres =
  `(x, -y) / 1920`, engine angle = `-rotation` (`to_metres`, `to_px`, `pose_of`).
- **`LightSetup::of(scene, resolved)`** (`setup.rs`): the `bpe_light::LightScene` the engine draws, which thing each
  piece and light came from, notes, and `print` (a hash of the scene's `Debug` text: it moves exactly when the picture
  can; `tests/light_edits.rs` changes every setting of every card and checks the print moves, and a rename doesn't).
  Pieces keep the list order (earlier holds the place). A **see-through Line** (glass, water or air, or any Volume) is
  left out with `LINE_SEE_THROUGH`, shown in the strip when it is picked.
- **Brightness**: the default stays 1, and the engine's power is `brightness * POWER_PER_BRIGHTNESS` (0.02): at power
  1 the new scene wanted an exposure of 0.021 at every picture size, so 0.02 puts its brightest light near white at the
  stage's exposure of 1 (`the_new_scene_sits_well_at_exposure_one`).
- `bpe-light` gained only `LightEngine::picture_into(texture)` (resolve, then copy the dithered sRGB8 bytes into an
  `Rgba8Unorm` texture; width a multiple of `PICTURE_ALIGN` = 64). No shader changed.

### The editor (`bpe-studio/src/light_mode/`)

- `job.rs`: `LightJob`, a low-priority thread owning a `LightEngine` on the window's device and queue. `ask` replaces
  any request not yet started (`LightRequest { setup: Arc<LightSetup>, size, seen }`); a new request is cleared and
  drawn as one Draft pass, then passes of the same frame are added until `CLEAN_SAMPLES` (256) are in, the picture
  copied into the job's own texture after each (every new request draws into a texture of its own, `Shown.generation`). A panic in a pass
  stops the thread (`Gathered::Stopped`, `LIGHT_STOPPED`). Dropping the job joins the thread.
- `picture.rs`: registers the job's texture with egui (once per generation) and draws it over the part of the table it
  was drawn for. `picture_size`: still, the seen part's width in physical pixels rounded down to 64 (at most 1088);
  moving (a drag on the stage, or the setup changed less than 150 ms ago), half that.
- `stage.rs`: Water's layout and zoom/pan (`water_stage` holds the tool, zoom and drag, as for Sand); the strip shows
  the tool, its chips, the picked thing's note and "Draft" / "Gathering light 40 %" / "Clean" at its right end.
- `tools.rs`: the rail's Light (White beam; Red, Green, Blue laser at 638, 532, 450 nm, 2 px; Lamp), Glass (Prism of
  flint, Block, Ball, Lens), Mirror (a 200 px line), Screen (White card 300 px, Black stop 150 px) and Volume (a 300 px
  smoke ball); Select picks a light's marker first, then pieces in list order (inside a closed outline, within 6
  points of an open one) and drags; helpers are outlines (volumes dashed, picked ones strong) and light markers with
  an arrow and a beam's width. The toolbar's **Preview** switch hides them.
- A Light scene runs no ball engine and refuses Grade, video, export (`bpe_cli::NO_LIGHT_EXPORT`) and dropped files in
  plain words; the playhead runs in real time (nothing moves yet); the Camera offers nothing and the root shows only
  the Video card.

### What part 3 takes

The Look card (edge catch, frosted and coloured glass, the material list), pen shapes and Filter, and pictures on the
options strip's chips. Turning and sizing handles on the stage are still to come (Rotation and sizes are in the
inspector).

## Part 3: pieces and materials, first set (as built)

Plan: `docs/superpowers/plans/light-mode/part3-pieces-materials.md` (31 decisions, "As built" at its end).

### Engine (`bpe-light`)

- **Glass kinds** `FusedQuartz` (Malitson), `Acrylic` (PMMA, Sultanova), `Diamond` (Peter) beside Crown, Flint, Water,
  Air and Custom. **Metals** `Aluminium` and `Gold` beside Silver (reflectance curves at normal incidence).
- `Material::HalfMirror { reflect }` (open or closed, reflects that share, passes the rest straight on); coloured glass
  (`Material::Glass.tint: Option<Tint { filter, depth }>`, soaking each colour per metre inside it by the filter's
  curve); frosted glass stays `Finish::Frosted`.
- **Lights**: `Spot { size, cone, cone_soft }`, `Strip { length }`, `Panel { length }` (one side), the Sun as a `Beam`
  that enters from outside the room (`enter: true`, its paths started at the wall they cross). **Rays** on beams
  (`rays` N: the width cut into 2N-1 cells, the even ones lit, each ray's own soft edges; the spread is over the rays
  only, and the strips are cut into a whole number of slices a ray, so a slice never straddles a dark gap: the
  strips' total matched the exact tracer only after both). **Fades** (`fade`, metres): light times
  `1 / (1 + d / fade)` after `d` metres of path (the spreading itself comes from the paths), the loss counted as absorbed.
- **Spectra** `Weighted(lines)` (each line its own share) and `Sampled(values)` (values spread evenly from 380 to 780).
- `reference::aim` (the middle of a light's beam through every face, at one colour, the stronger way at glass) and
  `reference::sample_near` (the light passing within a radius, in 40 bins of 10 nm): the editor's aim guide and probe.
- Checks: `tests/optics.rs` (indices, metals, tints, spectra), `tests/probe.rs` (the card's events against the exact
  tracer on the new scenes), `tests/reference.rs` (energy kept or soaked as it should), `tests/pictures.rs` (strips and
  lines against the exact tracer on `half_mirror_and_colours`, `spot_strip_panel`, `sun_rays`, `fading_lamps`).
  `look_dump` takes `LIGHT_SIZE=1080x1920` for the full-size look.
- **Known**: a Strip's or Panel's own line shows as a row of beads up close until its samples gather, each bead the
  colour its sample drew (every sample starts its paths from one point along the light, so a fan can fill between
  neighbouring paths): 4 beads at Draft, 64 at Good, nearly smooth at Clean (256). The light it throws is smooth.
  Seen in the full-size look of `spot_strip_panel`; the exact tracer, which starts every path anywhere along it, shows
  a smooth line.

### Kit (`bpe-kit`)

- Slots `Switching` and `PieceLook` ("Look") appended; `LIGHT_ORDER` Table, Air, Engine, Source, Spectrum, Switching,
  Shape, Material, Medium, Look. `Thing.locked` (saved only when true).
- Cards (`modules/light_table/`, split into `room.rs`, `lights.rs`, `pieces.rs`): Source kinds White beam, Laser,
  Lamp, Spotlight, Strip, Sun, Panel with Cone, Soft cone, Length, Rays, Fades; Spectrum presets (Daylight, Sunlight,
  Candle, Warm bulb, Halogen, LED bulb, Fluorescent tube, Sodium lamp, Neon, Mercury lamp, the three lasers, One colour,
  Glow); **Switching** (Steady, Blink, Off then on; `SwitchingCard::shines_at`); Shape forms (23: prisms, block, balls,
  lenses, rods, gem, ring, line, curved line, parabola, oval, drum, slit, blades, Fresnel lens, Pen, Letter); Material
  kinds with Colour, Depth, Frost and Reflect; **Look** (Edge catch, Glow inside, Outline Off/Thin/Thick and its
  colour, Tint and its colour).
- `things/light_table/`: `shapes.rs` (every form's outline in metres; open forms are mirrors or screens),
  `biarc.rs` (curves as two arcs meeting on one tangent: pen curves, ovals, parabolas, letters), `palette.rs` (the
  ready pieces on six shelves, a few greyed "Coming in part 8", and each one's picture scene), `word.rs` (a word laid
  out by the text engine as a Folder of Letter pieces), `setup.rs` (`LightSetup::of_at(scene, resolved, time)`: the
  light at a moment, so Switching shows; `overlays` for the Outline and Tint, drawn on top, never in the light sums).
- Checks: `tests/light_edits.rs` changes every setting of every Light card (now Bool, Colour, Text, Points too) at
  several moments and checks what shows moves.

### Editor (`bpe-studio/src/light_mode/`)

- Rail: Select, Light, Glass, Mirror, Filter, Screen, Volume, Pen. Each placing tool's strip shows its shelf's chips:
  a 64-point picture with the name under it, scrolling sideways; later ones greyed.
- `thumbs.rs` + `job.rs`: pictures are asked by name (`chip:<id>`, `material:<id>`) and drawn by the light thread when
  the stage's picture is clean (128 x 128, 64 samples, exposed to suit each), kept for the session.
- `tools.rs`: Select picks (Ctrl adds), drags, and on one picked unlocked thing shows a **turn dot** (15° steps, Alt
  free) and a **size dot** (every length on the Shape card scaled together, at least 4 px; pen points and a letter's
  size with them). Locked things pass a stage click by. Each piece's Outline and Tint are drawn over the light (also
  in Preview); the **aim guide** (dotted, a dot at each stop) follows the picked light or the lights meeting a picked
  piece.
- `pen.rs`: clicks add points, a click on the first closes (glass, or a mirror if asked), double-click or Enter ends
  open (always a mirror), Escape drops; Curved; **Word** (text, font, size; a click places it).
- `probe.rs`: the pointer resting 0.3 s with Select shows a card with the 40-colour bar and "Light here: 0.42" (a new
  white beam reads about 1), worked out on a thread (20,000 paths, 6 px); the newest ask wins.
- `arrange.rs`: Align (left, centre, right, top, middle, bottom) with two or more picked, Space evenly (across, down)
  with three or more; arrows nudge the picked things 1 px (Shift 10) and `[` `]` turn them 15° (Alt 1°); a pasted or
  duplicated Light thing moves 20 px right and down (a Folder's letters with it).
- `materials.rs` + `inspector/light_material.rs`: the **Material** row above a Piece's cards: families, pictures,
  facts from the index curve ("Bends 1.517 · Splits colour a little · Light slows to 66%"), one undo step for every
  selected Piece (`Edit::UseMaterial`). Part 8's coatings and gratings show greyed.
- The tree shows a lock beside the eye for Light, Piece and Volume things.
