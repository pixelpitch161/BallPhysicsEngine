# Water review fixes R4: truer water (plan)

> **For agentic workers:** built natively in one thread (Aedan's project rule: one Opus review per part, no
> approval stops after the design). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the all-drops water behaves more like real water at Final detail: Surface pull does something across its
whole slider, a stream breaks up at the same height at every Final detail, and big air pockets in a pool rise and
close instead of staying ragged holes.

**Spec:** `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, "R4: truer water" (docs PR #257).
Hand-over: `/mnt/project-files/ballphysics/water-fixes/handover.md` ("R4"). Background: `docs/notes/water.md` (C1, C2,
2c, 4b), `plans/water-mode/core-c1-engine.md` ("Changes from the plan": why frames stop at 32 steps).

**Tech stack:** Rust, wgpu/WGSL, `bpe-water` only (`src/drops/`, `src/shaders/`, `src/scenes.rs`, its tests).

## Global constraints

- Only `bpe-water` moves. R1 (bpe-studio `water_mode` draft/final, bpe-kit `modules/water/scene.rs`), R2 (carving,
  chooser) and R3 (`shaders/look.wgsl`, `draw/`, bpe-kit `modules/water/look(s).rs`) are built beside this part; this
  part touches none of their files.
- Balls scenes are byte-for-byte unchanged: no Balls golden or pinned picture moves.
- Every frame of up to 32 steps whose skin was never capped plays the same to the bit as before step 1 (the new rules
  only act on steps shorter than a 32nd of a frame): drafts at 12, 8 and 6 px with the default liquid do not move.
- Water physics stays deterministic and the same on every platform: host maths through `bpe_core::maths`, no new
  float atomics, no order-dependent sums.
- Numbers in world pixels and seconds (the "same water at every detail" rule).
- Measures and their tests live in `crates/bpe-water/tests/truer.rs`, every one `#[ignore]` (they are measures, not
  checks); the checks that stay are small and fast.
- No exe built or installed, no new built-in scenes, no demo videos (pictures only for my own looking).
- Pinned pictures refresh only through the "Refresh GPU pictures" workflow; physics goldens blessed once in debug and
  once in release at the end, diffed against main.

## The measures (built first, used by every step)

`crates/bpe-water/src/scenes.rs` gets the review's shots, rebuilt from the review's scene files
(`/mnt/project-files/ballphysics/water-review/card-run/scenes/`):

- `CAVERN` (300, 600) and `review_pour(cell, width)`: the review's cavern (a stadium of rock 600 px wide, its round
  ends centred at y = +-600) with a pour at (0, -780), 300 px/s, the default liquid. `tap` is width 40 (the review's
  `pour-plain`), `tapwide` width 120 (`pourwide-plain`).
- `review_stream(cell, width)`: the same pour in an open 240 px column with nothing to land on (the caller opens the
  edges), so a stream can be measured without paying for a pool: on the cloud's software card the full cavern takes
  about 15 s a scene second at 3 px.
- `review_gap(cell)`: the review's draining pool (`gap-plain`): a room with a floor of three slabs and two 12 px
  gaps, filled to 540 px above the floor.

`tests/truer.rs` (all `#[ignore]`, run with `--ignored --nocapture`, settings by `WATER_*` and `BPE_WATER_*`):

- `streams`: for each `WATER_CELLS`, the share of the fall from spout to floor (or to the column's foot) that is
  still one joined stream, each quarter second; two ways that agree: drops linked within 3 spacings from the spout,
  and the drawn picture flood-filled from the spout row. Prints the median and mean share from `WATER_FROM` seconds,
  the steps a frame and the wall time.
- `drains`: the share of `review_gap`'s liquid under the floor each second.
- `pockets`: the wide pour's pool on a 4 px raster: holes (air not joined to the open air above the pool), their
  area, the area of holes older than a second, the oldest, and the air drops.
- `calm`: a thin pour (`thin_pour`, `WATER_CELLS_WIDE` cells wide) at forced step counts: the fastest sideways speed
  and the furthest any drop gets above its spout, per frame (and dot pictures by `WATER_OUT`).
- `rest`, `keeps`: a resting blob's fastest drop, a still box's kept height and rms speed (for the stiffness change).

## Step 1: Surface pull across the whole slider

### What was found (systematic debugging, measured with `calm`)

The skin's bend (the Akinci-style term that pulls a surface flat) throws a pour's drops back out of its spout above
about 36 to 40 steps a frame (3 px, Surface pull 0.5: calm at 32 and 36, bursts of 1000 to 2400 px/s at 40, 48, 64
and 128). Turning the bend off (`BPE_WATER_CURV=0`) is calm at 64; so is the bend with a 16 times softer pressure
(`BPE_WATER_EPS` x16) or one sweep a step. So the burst is not the bend alone: it is the pressure growing stiffer with
every extra step. The pressure is a position-based solve whose correction is `C / (sum |grad C|^2 + eps)`; like any
such solve its stiffness a second grows as `1 / (eps dt^2)` when the steps shrink, and again with the sweeps a second.
At 64 steps the pressure is about 4 times stiffer a second than at 32, and the bend's push on the pour's newborn
drops is answered by a pressure kick hard enough to throw them out. Ideas that were tried and did not calm 64 steps:
a lagged or smoothed bend normal, the bend every k-th step only, no bend on newborn drops, a smaller `most_fix`, the
meeting's evening, more drag.

### Decisions

1. **The pressure is as stiff a second at any step count.** `Numbers::soft_at(dt)`: the softening is `eps` for a step
   of a 32nd of a frame or longer and `eps * (soft_step / dt)^2` for a shorter one, `soft_step = FRAME / 32`. It goes
   into `FrameGpu.k.z` (`frame_gpu`). A step of exactly `FRAME / 32` keeps `eps` (so every frame of up to 32 steps is
   bit-identical).
2. **Sweeps a second stay the same too.** `Numbers::iters_at(dt)`: below `soft_step` a step takes
   `ceil(iters * dt / soft_step)` sweeps (at least 1, at most `iters`): 4 at 32 steps, 4 at 33 to 42, 3 to 64,
   2 to 128, 1 above. Ceil, not round, so no frame ever takes fewer sweeps a frame than at 32 steps (the pressure is
   never weaker than today's). It also makes a strong-pull final cheaper.
3. **The skin gets its own ceiling.** `Numbers.most_steps` (32) stays the ceiling for the steps that fast water asks
   for (the movers' too-fast note in bpe-kit reads it and is unchanged). A new `Numbers.skin_most` (128) is the
   ceiling for the steps the skin asks for: `steps_for` = `max(floor, speed steps).min(most_steps)` then
   `.max(skin steps.min(skin_most))`, clamped to `1..=MOST_STEPS`. 128 covers the whole slider (0 to 1) at every Final
   detail: Surface pull 1 wants 41 steps at 3 px, 75 at 2 px and 115 at 1.5 px.
4. **The skin is capped only past its ceiling.** `capped` (drops/mod.rs, `play_frame`) becomes
   `n >= skin_most.min(MOST_STEPS)`; `feel_gpu` keeps `skin.min(pull_cfl / dt^2)` for that case only (a value typed
   past 1, e.g. Mercury's 1.0 at 1 px or 3 at 1.5 px).
5. **Nothing else follows the step.** The meeting, the evening, the thick stages and the air already scale with
   `dt`; the step buffers already allow `MOST_STEPS` (1024) steps. (As built, the review found the deep part's
   `push_out`, `most_out`, `fill_rate` and `deep_most` are shares a step, so a deep pool's excess goes out about 2 to
   4 times faster a second at 58 to 128 steps: the still box keeps its height at 64 and 128 steps, so it is left.)

### Edge cases

- A frame whose speed asks 32 and skin 20 takes 32 (as today, nothing changes).
- The default liquid (0.5) at 2 px now takes 37 steps with its full skin (it was 32 with the skin at 75 %), and at
  1.5 px 58 (was 32 at 30 %): every Final at Normal and Fine detail changes a little. 3 px with 0.5 wants 21: no
  change.
- Surface pull 0: the skin asks for nothing; frames are as before.
- Thick liquids: their stages are per frame, not per step; no change.

### Checks

- `numbers.rs` unit tests: `the_skin_gets_its_steps` (now 115 at 1.5 px Surface pull 1 with the default numbers, the
  cap only past `skin_most`), `fast_water_gets_its_steps` (speed still stops at 32), new
  `the_pressure_is_as_stiff_a_second_at_any_step` (`soft_at`, `iters_at`: unchanged at and above a 32nd of a frame,
  `eps * r^2` and `ceil` below).
- `tests/engine.rs`: `a_pour_stays_calm_at_the_most_steps_a_frame` becomes `a_pour_stays_calm_at_any_steps_a_frame`:
  the same thin pour at 2 px, Surface pull 1, forced to 48 and to 128 steps a frame: no drop above the spout, none
  faster sideways than 0.75 of the pour's speed.
- Measured with `calm`, `rest`, `keeps`: calm at 40 to 256 steps; a still box keeps its height within the
  existing test's limits at 64 and 128 steps.
- Judged at Final detail: `tap` at Surface pull 0.2, 0.5 and 1.0 at 2 px and 1.5 px are three clearly different
  pours (stream width, how soon it beads, the splash); timed per scene second on the cloud card and, if the
  owner's card is free, on it (both written in "As built").

## Step 2: streams the same at every detail (research)

Measured before any change (open column, 32 steps a frame, Surface pull 0.5, the joined share of the fall, median
over 0.75 to 3 s): 3 px 0.31, 2 px 0.52, 1.5 px 0.88. The spread is 0.57 of the fall; the pass is 0.1.

Order of work:

1. Re-measure after step 1 (the skin at full strength at 2 and 1.5 px may change the spread by itself), at 3, 2,
   1.5 px, and once at 12, 8, 6, 4 px for the record.
2. If the spread is still over 0.1, find which drop-size dependence makes a stream break: candidates, each tested by
   changing one thing on the measure: (a) the skin's strength a drop (`coh * pull / cell^3` is the plane's surface
   tension per drop; a stream's surface to volume grows as drops shrink), (b) the stream's width in drops (a 40 px
   stream is 13 drops wide at 3 px and 27 at 1.5 px, so the same noise is a smaller share of it), (c) the noise a
   sweep leaves (more sweeps a second at finer detail), (d) the meeting's evening and the drag, which act per
   neighbour.
3. Keep an idea only if the spread at 3, 2, 1.5 px falls within 0.1 and `drains` (the draining pool's loss in 6 s)
   agrees within 0.1 at the same details. If nothing clearly works, say so with the measures in "As built" and in
   the reply, and leave the engine as step 1 left it.

## Step 3: big air pockets rise and close

Found in part 2c: trapped air is found by marching from each cell up, down, left and right for `air_window`
(`air_reach` 48 px a cell, 3 to 64 cells); a pocket wider or taller than about twice that holds no air drops.

Order of work (systematic debugging):

1. Measure `pockets` on `tapwide` at 3 px before any change: the holes, the oldest, the air drops.
2. Find why such a hole holds: is it seen as trapped at all, does it get air drops, and what keeps the water from
   closing it when it has none (one-sided pressure gives a vacuum no pull, so only gravity closes it from above).
3. Fix at the root (likely a way to find trapped air that does not depend on the window, such as a flood of the open
   air from the course's open top and the air over the water), so a big pocket fills with air drops, which rise as
   one and burst like small ones.
4. Pass: `tapwide` at Final detail has no hole older than about a second in its pool.

## Not to do

- No change to thin films, threads, water climbing walls or a wide tap's mouth (not picked); note any change seen.
- No change to the drawing, the editor, the cards or the scenes in bpe-kit.
- Do not raise `most_steps` (fast water's ceiling) or `MOST_STEPS`.
- Do not bless pinned pictures locally.

## Finishing

- `docs/notes/water.md`: an "R4: truer water (as built)" section.
- Goldens: `BLESS_GOLDEN=1` in debug and release for `bpe-kit` and the water goldens; diff against main: only Water
  lines move. "Refresh GPU pictures" on the branch for pinned water pictures.
- Full CI once, one review, merge, message the coordinator.

## As built and measured

All measures on the cloud's software card (lavapipe) unless said; "joined share" is the share of the fall from the
spout that is one joined stream (median from 0.75 s, open column, 40 px pour at 300 px/s).

### Step 1

Built as decided (decisions 1 to 5). Measured with `calm` (a 7-cell pour, Surface pull 0.5 at 3 px, forced step
counts; the fastest sideways speed and the furthest drop above the spout over 12 frames):

| steps a frame | before | softening only | softening and sweeps (as built) |
| --- | --- | --- | --- |
| 32 | 160 px/s, 0 px | (the same) | (the same) |
| 40 | burst, 1000+ px/s | calm | 203 px/s, 0 px |
| 64 | 1479 px/s, 42.8 px | calm | calm |
| 128 | 2439 px/s, 42.8 px | 1078 px/s (bursts) | 189 px/s, 0 px |
| 256 | | | 186 px/s, 0 px |

A still box (4 px, 0.6 full) keeps its height at 64 steps (99.99 % after 1.5 s, rms 8.5 px/s against 12 at 16
steps) and at 128 (99.89 % at 0.5 s).

The strongest pull on the slider, a 21 px pour at Surface pull 1 at the steps it asks for: 3 px 41 steps, 523 px/s
sideways at most, 1.0 px above the spout; 2 px 75 steps, 810 px/s, 1.4 px; 1.5 px 115 steps, 1157 px/s, 0.8 px.
No burst: the speeds are the full skin pulling the new sheet's corners in, steady from frame to frame (a burst
grows and throws drops tens of px up). The engine test's sideways limit is 1.25 times the pour's speed for this.

Surface pull across the slider (joined share; wall time for the run on the software card):

| detail | 0.2 | 0.5 | 1.0 |
| --- | --- | --- | --- |
| 2 px | 0.64 (32 steps, 229 s for 3 s) | 0.53 (37 steps, 266 s for 3 s; 0.52 before) | 0.02: it drips (75 steps, 124 s for 2 s) |
| 1.5 px | 0.97 (32 steps, 315 s for 2.5 s) | 0.68 (58 steps, 443 s for 2.5 s; 0.88 before) | 0.02: it drips (115 steps, 517 s for 2.5 s) |

Three clearly different pours at both details: a long stream, a shorter one that beads lower down, and a tap that
drips (as the 8 px draft does at 1.0). Before R4 the finals at 2 and 1.5 px were capped to the same skin above 0.43
and 0.28. The time a final takes grows with the slider (more steps a frame); at 1.0 fewer drops are in the air at
once (it drips), so the run is not as much longer as its steps.

On the owner's card (RX 9070 XT, `timing`: the review's 40 px tap pour, 4 s, as built; the processor was busy with a
CI build during the run, the card was free), wall seconds for each second of water:

| detail | 0.2 | 0.5 | 1.0 |
| --- | --- | --- | --- |
| 2 px | 1.16 s (32 steps, 51,033 drops) | 1.49 s (38 steps) | 2.60 s (75 steps, 32,246 drops) |
| 1.5 px | 1.33 s (32 steps, 102,136 drops) | 2.68 s (58 steps) | 5.29 s (115 steps, 52,608 drops) |

Before R4 a final at 2 or 1.5 px never took more than 32 steps a frame, so it cost about what 0.2 costs now. The
default liquid (0.5) now costs about 1.3 times that at 2 px and 2 times at 1.5 px; Surface pull 1 about 2.2 and 4
times. (The before run on the card was left out to save time: the 32-step rows stand in for it.)

### Step 2: measured, nothing kept

The joined share at every detail after step 1 (open column, Surface pull 0.5), and how wide the stream is where it
breaks (worked out from the fall: the stream thins as it speeds up, `40 px * 300 / speed`):

| detail | 12 px | 8 px | 6 px | 4 px | 3 px | 2 px | 1.5 px |
| --- | --- | --- | --- | --- | --- | --- | --- |
| joined share | 0.12 | 0.14 | 0.17 | 0.22 | 0.31 | 0.53 (0.52 before) | 0.68 (0.88 before) |
| width where it breaks | 9.2 px | 8.6 px | 7.7 px | 6.9 px | 5.8 px | 4.5 px | 4.0 px |
| drops across there | 1.5 | 2.2 | 2.6 | 3.4 | 3.9 | 4.5 | 5.3 |

Step 1 narrowed the spread at 3, 2 and 1.5 px from 0.57 of the fall to 0.37; the pass is 0.1. What sets the rest:

- **A stream breaks where it is a few drops across.** At every final detail the break comes where the stream has
  thinned to about 4 to 5 drops (6 to 4 px). A column that few drops wide cannot hold a round neck, so the break
  follows the drop size. The geometry makes it sharp: near the bottom the stream thins slowly, so a break width of
  5.8 px against 4.0 px is a third of the fall against two thirds.
- **The skin is the same at every detail** (`wobble`: a 90 x 40 slab with no gravity swings with the same half
  period, 0.35 to 0.37 s, at 6, 4, 3 and 2 px), **but finer water calms its wobble much more**: the stretch after a
  whole swing is 0.17 at 6 px, 0.14 at 4 px, 0.08 at 3 px and 0.05 at 2 px. The calming comes from the pressure's
  stiffness and the evening of speeds together, none of them alone: at 2 px a 4 times softer pressure gives 0.11, half
  the share of a sweep 0.08, two sweeps 0.08, no evening 0.08; no closing loss 0.05 (unchanged); twice the steps at
  6 px 0.17 (unchanged), so it is not the steps a second.
- **Tried on the stream**: the softer pressure at the finer details (`eps` 9 at 2 px, 16 at 1.5 px, as 4 times 3 over
  the cell squared) gives 0.51 and 0.59: the spread with 3 px is still 0.28, and a softer pressure squeezes a pool.
  Surface pull moves the fine streams (2 px: 0.64 at 0.2, 0.53 at 0.5; 1.5 px: 0.97 and 0.68) much more than 3 px's
  (0.37 at 0.3, 0.31 at 0.5), which is at the drops' own limit.
- **Not tried**: a jolt at the spout so that every detail breaks from the same start. The owner's rule for threads is
  that a thread breaks into drops by Surface pull alone, and a pour that gave each drop a way of its own ruined
  streams (part 2a-2).

Nothing clearly narrows the spread, so the engine stays as step 1 left it: the finer details keep a longer joined
stream than the drafts, closest to what the skin alone would do at 1.5 px.

### Step 3: as built and measured

Found (systematic debugging, `hole`, `pockets`): `air_trapped` looks `air_reach` (48 px) each way from a cell, so in a
pocket wider or taller than about 96 px only the rim got air; the middle stayed an empty hole. An empty hole in
still water closes by itself (a 200 px hole in the still box is gone in a quarter to half a second); in the wide
pour's churning pool the water keeps opening new ones and holds them open, so the pool is a froth of ragged empty
holes. Built: the pieces of closed-in room (union-find on the card) with a cap of 400 px (the review: a slab of
water that spans a chamber must not rest on a cushion of air), the tiles' one exception written down.

`pockets` on the review's wide pour (120 px at 300 px/s into the cavern; 4 px squares under y = -600 that the open
air at the cavern's top does not reach, seal 1; "empty" = no air drop in the square), 3 px, cloud card:

| t | empty holes, before | empty holes, as built | oldest empty hole, before | as built |
| --- | --- | --- | --- | --- |
| 3.0 s | 179,840 px² | 390,320 px² | 0.6 s | 1.0 s |
| 4.0 s | 72,832 px² | 121,504 px² | 0.9 s | 0.7 s |
| 4.5 s | 39,184 px² | 52,560 px² | 1.4 s | 1.2 s |
| 5.0 s | 62,768 px² | 48 px² | 0.7 s | 0.1 s |
| 5.5 s | 4,816 px² | 576 px² | 0.2 s | 0.1 s |
| 6.0 s | 69,648 px² | 64 px² | 0.6 s | 0.2 s |

Until about 4.5 s both are a splash (the pour climbs the walls and arches over, room far wider than 400 px); once the
pool has formed the empty holes are gone as built (under 600 px² against 5,000 to 70,000), their room taken by air
that rises in round bubbles and bursts at the top. The pictures at 6 s: before, a pool with holes of 200 to 300 px;
as built, a whole pool with bubbles. No empty hole lasts more than about a second at any time (1.2 s at most, in
the splash). (The first runs of this measure counted only rows near the pool's top and seeded the open air there,
which missed the froth over it, and counted the room along every water face as a hole; both fixed.)

The same pour at 2 px on the owner's card (as built; a CI picture job shared the card, which moves only the wall
time, 38 s for the 6 s; the before run was left out to save time):

| t | empty holes | of them older than 1 s | oldest empty hole | holes with air | pool top |
| --- | --- | --- | --- | --- | --- |
| 3.0 s | 317,184 px² | 0 | 0.7 s | 20,672 px² | 880 |
| 3.5 s | 264,672 px² | 97,152 px² | 1.2 s | 32,768 px² | 884 |
| 4.0 s | 248,416 px² | 62,784 px² | 1.7 s | 63,440 px² | 800 |
| 4.5 s | 37,056 px² | 416 px² | 2.2 s | 102,096 px² | 840 |
| 5.0 s | 7,392 px² | 0 | 0.2 s | 95,248 px² | 576 |
| 5.5 s | 32,400 px² | 0 | 0.5 s | 120,800 px² | 612 |
| 6.0 s | 1,120 px² | 0 | 0.1 s | 24,560 px² | 460 |

At 2 px the splash lasts longer (the pool forms by about 5 s, not 4.5 s) and in it room stays empty for up to 2 s,
but by 4.5 s nearly all of it holds air. Once the pool has formed no empty hole is older than half a second; the
empty room left is young churn (at most 32,400 px², against under 600 px² at 3 px), and the closed-in air rises out
(120,800 px² with air at 5.5 s, 24,560 px² at 6 s).
