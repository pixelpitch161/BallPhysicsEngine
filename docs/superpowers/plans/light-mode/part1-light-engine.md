# Light mode part 1: the light engine (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task
> (the design is approved; project rule: no approval stops, one pull request and one merge for the part). Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** a new crate `bpe-light` that turns a frozen description of a light table (pieces, materials, lights, haze,
walls, and each piece's motion across the shutter) into a clean picture of the light on the graphics card, plus a
slow exact tracer on the processor that the tests compare it with, measured on the RX 9070 XT to settle lines versus
fans, whole-number sums, the quality levels and the export times.

**Architecture:** a Rust side (`scene`, `optics`, `reference`, `quality`) builds flat GPU tables; one WGSL program
(`trace/*.wgsl`, joined at build time) traces paths in compute and adds their light into a 64-bit whole-number XYZ
picture with atomic adds; a resolve pass turns it into a tone-mapped screen picture. Paths are traced in **strips**
(pairs of neighbours, split adaptively where they part) or as independent **lines**, chosen per frame, so the two
drawing methods share every other line of code. Nothing outside `crates/bpe-light/` changes except the workspace's
`Cargo.lock`, one index line and one crate-map line in `CLAUDE.md`, the new notes file and a temporary workflow.

**Tech stack:** Rust 1.97 (pinned), wgpu 30 compute, WGSL, `glam`, `bytemuck`, `png` (pictures from tests),
`bpe-gfx` (only for `headless_device` / `test_device` / `test_device_name`).

**Spec:** `docs/superpowers/specs/2026-11-26-light-mode-design.md` (section 2 "The light engine", section 3 for the
part-1 materials, section 4 for White beam / Laser / Lamp, section 10 "Checks", "Parts" item 1, "Risks"). Builder
notes: `/mnt/project-files/ballphysics/light-mode/review-round-findings.md` ("Builder notes that are not on the page").
Hand-over: `/mnt/project-files/ballphysics/light-mode/build-handover.md`.

## Global constraints

- Part 1 touches only `crates/bpe-light/` (plus `Cargo.lock`, `CLAUDE.md` index + crate map lines,
  `docs/notes/light.md`, this plan). Balls and Water goldens and pinned pictures must not change.
- wgpu devices only through `bpe_gfx::headless_device()` (harness) and `bpe_gfx::test_device()` (every test that
  draws). Never `headless_device()` in a test.
- "A frame is the same every time it is drawn on the same card, driver and program version, and the order paths
  finish in never matters": sums are whole numbers; each frame's paths come from the frame number and the scene,
  never the clock.
- Wavelengths 380 to 780 nm; colour added up as CIE 1931 2° XYZ; turned into screen colours only at the end.
- Weak paths end at random with their strength raised to match, never simply cut.
- Bounces: up to 64 surface events a path by default, settable to 512. Scatter bounces 0 to 8, default 2.
- Pieces inside pieces: the see-through piece higher in the list (lower index) wins; the bend is by the ratio of the
  two indexes; equal index on both sides and no finish means straight on with no reflection; open lines and closed
  opaque pieces always act; a finish belongs to its piece's surface, the higher piece's finish wins where surfaces lie
  on each other.
- Room for curved paths: the path loop moves a path through its medium in one straight step (uniform) or short curved
  steps (graded, `d/ds (n d) = grad n`), and adds up travel time by the group index along the same steps.
- Each path picks its own moment inside the shutter; the table is posed at that moment for that path.
- The light engine has no platform-maths rule (it never feeds the balls' physics); its CPU code may use `f64::sin`
  and friends.
- Windows-friendly: no Linux-only APIs; the harness runs on the owner's card through a GitHub Actions job on
  `bpe-gpu-1` (no exe is built or installed).
- Speed numbers given to Aedan as facts are measured on the RX 9070 XT; an estimate is always called one.
- Line width: `cargo fmt` max width 120; clippy `-D warnings`.

## Review focus

1. **A path that starts inside a piece** (a lamp inside a tank, a beam whose start lies in glass): the starting medium
   comes from the point query, not "air". Test: `lamp_inside_a_tank_starts_in_water` (Task 4, probe vs reference).
2. **Grazing hits at a polygon corner and two surfaces at one place** (touching blocks, a ball resting on a tank wall,
   a piece half out of the water): no leak, no double bend. Tests: `touching_blocks_bend_nothing`,
   `ball_resting_on_the_tank_wall_matches_the_reference`, `half_out_of_the_water_matches_the_reference` (Tasks 3, 4).
3. **A focus point thousands of times brighter than the haze**: the sums never wrap. Test:
   `laser_focused_to_a_point_does_not_wrap` (Task 6) checks the brightest pixel against the reference and that the
   picture's total equals the energy put in.
4. **A scene with no light, a light outside the table, or a light pointing out of the room**: a black picture, no
   panic, no NaN. Test: `empty_and_outward_scenes_draw_black` (Task 6).
5. **Too many pieces / deep bounce chains** (mirror room, 200 small mirrors, 512 bounces): finishes, splits its work
   into short dispatches (no Windows driver timeout), stays within the measured budget. Test:
   `mirror_room_with_200_mirrors_finishes` (Task 6) plus the card timing (Task 8).

---

## Decisions (made here, written into `docs/notes/light.md` as built)

These are the choices the spec left to part 1, or that the spec does not determine.

- **Units.** Table units are metres, origin at the table's centre, y up. The picture is a `View`: the table
  rectangle the camera sees (centre, height in metres; width from the picture's aspect). Part 1 uses a camera that
  shows the whole table.
- **Search structure.** A binary BVH over **pieces** (one piece per leaf, `2N-1` nodes), built on the processor each
  frame from each piece's bounds **swept over the shutter** (union of its outline's bounds at every pose key, grown by
  the largest chord sagitta between keys). Inside a piece, its outline's segments are tested one by one in the
  piece's own frame. The room's walls are a box tested on their own. A path's moment picks its pose by **linear
  interpolation between pose keys** (position, angle, scale), "the structure carries each outline's motion across the
  shutter". The alternative (several structures, the nearest one) is measured by snapping the moment to the nearest
  key (`MomentMode::Nearest`, a test-only switch) and is expected to cost the same and to show stepped ghosts; the
  verdict is recorded from the card numbers.
- **Which medium is where.** At every surface event the engine asks "which see-through piece holds the point just past
  the surface" (point query: BVH by point, then a crossing count on each candidate piece's closed outline in its own
  frame at the path's moment). The path carries the medium it is in; the query decides the medium after a crossing.
  This needs no "inside" list that a missed hit could corrupt, and a path's first medium comes from the same query.
- **Coincident surfaces.** While searching for the next hit, candidates within `EPS_SAME = 2e-6 m` of the nearest are
  one event: an acting surface (open line, closed opaque piece) beats a see-through one; among see-through ones the
  lower list index wins (its finish is used). The point query then decides the media.
- **Offsets.** After an event the path restarts `EPS_START = 4e-6 m` along its new direction; hits nearer than
  `EPS_MIN = 1e-6 m` are ignored.
- **Fresnel and polarisation.** Each path carries its energy per wavelength lane and its share in each polarisation
  (`s` = across the table, `p` = in the table's plane; the plane of incidence is always the table's). Reflect
  probability = `fs*Rs + (1-fs)*Rp`; the chosen branch's `fs` is renormalised.
- **Wavelength lanes.** A path carries **4 wavelengths** (the light's spectrum split into four even quantiles, all four
  rotated by one offset per sample). It keeps all four until it meets a refraction where the lanes' indexes differ;
  there the strip engine splits into one task per lane (the lines engine keeps one lane at random with its energy
  times the lane count). White stays exactly white until something splits it.
- **Strips (the "fans" of the spec).** One GPU thread takes a *root*: one light, one sample (its wavelength offset,
  moment and, for a disc lamp, start point) and a slice `[a, b]` of the light's spread (across a beam's width, or
  round a lamp's angle). It traces the slice's two edges and its middle in step, event by event:
  - **Match** when all three meet the same surface (piece and segment, or wall side) with the same response, and the
    middle's end lies within `MID_TOL = 0.35 px` of the edges' interpolated middle: the strip between the edges is
    **filled** by `K = ceil(max width / 0.75 px)` interpolated sub-lines (each the Wu line below), energy shared
    evenly, so a strip is brighter where it narrows.
  - **No match**: if the strip is wider than `SPLIT_MIN = 0.5 px` there and its depth is under 14, it is cut in two
    halves pushed on the thread's stack, each re-traced from the light and drawn only from this event on; otherwise
    each edge carries on alone as a **line** with half the strip's light.
  - **Branches** at clear glass: when both reflected and passed shares are above `BRANCH_MIN = 0.02` of the root's
    light and the stack has room, both are followed (the reflected one as a stack task); otherwise one is picked at
    random with the middle's probability, each edge's energy corrected by its own share. Every such choice is a bit
    in the task's choice word (64 bits), so a task re-traced from the light follows exactly its parent's choices.
  - **Scatter** (white wall, frosted surface, smoke) ends the strip: its glow is laid along the surface between the
    two edges (smooth), and `scatter_samples` lines start from points spread across the strip, each with its own
    random direction and a share of the light. This is the lever for scattered light, set apart from clear light.
  - **Graded media**: strips become lines (each curved step drawn as a line); part 9 revisits.
- **Lines (the other way).** The same root makes `paths_per_root` independent paths at jittered places in its slice,
  each drawn as lines, every choice random. Same tracing code; only the drawing and choice policy differ.
- **Line drawing.** A segment is walked along its major axis one column at a time; each column's share of the segment
  length goes to the two pixels nearest the line across the minor axis in proportion to distance (a Wu line), so a
  line is smooth with few paths and sub-lines tile a strip without stripes.
- **Whole-number sums.** Six `u32` per pixel: X, Y, Z each as a 64-bit number (low word with `atomicAdd`, carry into
  the high word when the add wrapped). A deposit is `floor(value * K_SCALE + dither)` with `dither` hashed from the
  pixel and the path, so the rounding is fair and repeatable. `K_SCALE` is set per frame on the processor so that the
  largest possible single deposit (a root's whole energy in one pixel) is under `2^30`; 64-bit sums can't wrap.
  Fans are filled in compute by the same deposits, so no fractional pictures and no triangle blending exist. Decided
  without needing a float-blend proof; the "same frame twice" test stands anyway.
- **Picture units.** A pixel's value is light per unit area of table: haze adds `energy × haze visibility (1/m) ×
  length`, a surface glow adds `energy × share`, each divided by the pixel's area, so a picture's brightness does not
  depend on its size.
- **Batches.** Roots are dispatched in batches of at most `BATCH_ROOTS = 8192` threads per submit (the root offset in
  a small uniform written before each submit), so no dispatch runs long enough for Windows' driver timeout.
- **Accumulating.** `draw` can add a new *pass* (a new sample offset) to the same sums; the resolve divides by the
  pass count. "Clean when still" in the editor (part 2) is passes added until clean.
- **Resolve.** XYZ → linear Rec.709 → exposure → hue-keeping gamut map (desaturate towards the grey of the same
  luminance until no channel is negative) → highlights roll towards white (mix with the max channel as it passes 1)
  → extended Reinhard per channel (white point 16) → written as linear `Rgba16Float` (for the shared finish, part 2)
  and as dithered sRGB8 (for pictures and tests).
- **Grain measure** (for "clean"): draw the same frame with two different seeds, convert both to sRGB8, take the
  per-pixel difference divided by √2 (one picture's noise). `grain_rms` = its root mean square over pixels that are
  not black in either; `grain_p999` = its 99.9th percentile. **Clean** = `grain_rms <= 0.6` and `grain_p999 <= 4`
  levels of 255 (one level is invisible; four only in rare single pixels). Tuned once on the first card pictures and
  written down.
- **Quality levels** are a number of samples (roots per light = samples × slices) and scatter samples; their values
  come from Task 8's measurements and are written into `quality.rs` and the notes.
- **The graded test medium** is a linear index ramp: `n(p) = n0 + g·p` in the piece's own frame, no colour split,
  group index = phase index. Steps of `GRADED_STEP = 1 mm`.
- **Materials in part 1** (engine data; the Material card is part 3): Crown glass (N-BK7), Flint glass (N-SF11, for
  the Lighthouse; the spec's hero wheel looks best in flint), Water, Air, Custom (index and Abbe number), the graded
  test medium, Silver mirror, Black, White (screen/wall), Frosted finish (roughness) on any glass, Smoke. Haze is
  the room's air.
- **Lights in part 1**: White beam (width, edge softness), Laser (width 1 mm, one or more lines), Lamp (point or small
  disc). Spectra: D65 daylight table, laser lines, blackbody. Each light has a `power`.
- **Edge catch and glow inside** exist as engine numbers on every piece and medium (default 0) so part 3's Look card
  only sets them.

## File structure

```
crates/bpe-light/
  Cargo.toml                 deps: bpe-gfx, wgpu, bytemuck, glam, anyhow, pollster; dev: png; feature test-scenes
  build.rs                   joins src/trace/*.wgsl into one program (OUT_DIR/light.wgsl)
  src/lib.rs                 crate docs, re-exports
  src/scene.rs               LightScene, Table, Wall, Haze, Piece, Outline, Seg, Pose, Motion, Material, Finish,
                             Light, LightKind, Spectrum, View, EngineSettings
  src/optics/mod.rs          index curves (Sellmeier, Cauchy-from-Abbe), group index, Fresnel (s, p), Snell, TIR
  src/optics/cie.rs          CIE 1931 2° table (380..780 step 5), D65 table, xyz_of(λ), blackbody
  src/optics/spectrum.rs     spectra → inverse CDF tables (256 entries), lane wavelengths for an offset
  src/geom.rs                pose maths, segment hits (line, arc) and crossing counts, in f64 and f32 forms
  src/pack.rs                LightScene + FrameDesc → GPU tables (pieces, segs, poses, nodes, materials, lights,
                             tables) and the BVH
  src/engine.rs              LightEngine: pipelines, buffers, draw (batches, passes), resolve, read-backs, probe
  src/quality.rs             Quality { Draft, Good, Best, Final } → path budgets (from measurements)
  src/measure.rs             grain_rms / grain_p999, block comparison helpers (pub for tests and the harness)
  src/reference/mod.rs       the slow exact tracer in f64: trace_ray (event list), render (XYZ picture)
  src/scenes.rs              (feature test-scenes) the test scenes
  src/trace/params.wgsl      structs and bindings
  src/trace/rng.wgsl         hashes (pcg), Wu line deposit, 64-bit add
  src/trace/geom.wgsl        pose, segment hits, BVH walk, point query
  src/trace/optics.wgsl      index of a material at λ, Fresnel, events (respond)
  src/trace/path.wgsl        one path's step: next event, medium after, response, graded stepping
  src/trace/strips.wgsl      the strip engine (tasks, match, fill, split, lines fallback) and the lines engine
  src/trace/resolve.wgsl     sums → screen picture
  src/trace/probe.wgsl       single rays → event lists
  tests/optics.rs            textbook numbers (CPU)
  tests/reference.rs         the exact tracer's own checks (CPU)
  tests/probe.rs             card single rays vs the exact tracer (test_device)
  tests/pictures.rs          card pictures vs the exact tracer, same frame twice, overflow, moving (test_device)
  tests/card_look.rs         #[ignore] harness: full-size pictures, lines vs fans, quality levels, timings, film frames
docs/notes/light.md          new area notes (verdicts and as built)
.github/workflows/light-look.yml   TEMPORARY (removed before the PR): runs card_look on bpe-gpu-1 on push to this branch
```

## Interfaces (the names later tasks and parts use)

```rust
// scene.rs
pub struct LightScene { pub table: Table, pub pieces: Vec<Piece>, pub lights: Vec<Light>, pub engine: EngineSettings }
pub struct Table { pub size: Vec2 /* metres */, pub walls: [Wall; 4] /* left, right, bottom, top */, pub haze: Haze }
pub enum Wall { Open, Black, White { albedo: f32, glow: f32 }, Mirror }
pub struct Haze { pub visibility: f32 /* 1/m */, pub thinning: f32 /* 1/m */ }
pub struct Piece { pub outline: Outline, pub material: Material, pub finish: Finish, pub motion: Motion,
                   pub edge_catch: f32 }            // list order = priority (index 0 is highest)
pub struct Outline { pub segs: Vec<Seg>, pub closed: bool }  // closed outlines run anticlockwise
pub enum Seg { Line { a: Vec2, b: Vec2 }, Arc { centre: Vec2, radius: f32, start: f32, sweep: f32 } }
pub struct Pose { pub pos: Vec2, pub angle: f32, pub scale: f32 }
pub struct Motion { pub keys: Vec<Pose> }           // evenly across the shutter; one key = still
pub enum Material { Glass { kind: Glass, glow_inside: f32 }, Graded { n0: f32, gradient: Vec2 },
                    Mirror(Metal), Black, White { albedo: f32, glow: f32 }, Smoke { density: f32, visibility: f32 } }
pub enum Glass { Crown, Flint, Water, Air, Custom { index: f32, abbe: f32 } }
pub enum Metal { Silver }
pub enum Finish { Smooth, Frosted { roughness: f32 } }
pub struct Light { pub kind: LightKind, pub spectrum: Spectrum, pub power: f32, pub motion: Motion }
pub enum LightKind { Beam { width: f32, softness: f32 }, Laser { width: f32 }, Lamp { radius: f32 } }
pub enum Spectrum { Daylight, Lines(Vec<f32>), Blackbody(f32) }
pub struct EngineSettings { pub colour_split: f32, pub max_events: u32, pub scatter_bounces: u32 }
pub struct View { pub centre: Vec2, pub height: f32 }   // width from the picture's aspect

// engine.rs
pub enum Draw { Strips, Lines }
pub enum MomentMode { Lerp, Nearest }               // Nearest: measurement only
pub struct FrameDesc { pub width: u32, pub height: u32, pub view: View, pub draw: Draw, pub samples: u32,
                       pub slices: u32, pub paths_per_root: u32, pub scatter_samples: u32, pub frame: u64,
                       pub exposure: f32, pub moment_mode: MomentMode }
pub struct LightEngine { .. }
impl LightEngine {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self;
    pub fn draw(&mut self, scene: &LightScene, frame: &FrameDesc) -> DrawStats;      // clears, then one pass
    pub fn add_pass(&mut self, scene: &LightScene, frame: &FrameDesc) -> DrawStats;  // adds a pass
    pub fn sums(&self) -> Vec<[f64; 3]>;            // XYZ per pixel, divided by passes (light per m²)
    pub fn picture_srgb8(&mut self) -> Vec<u8>;     // RGBA8, resolved with frame.exposure
    pub fn picture_texture(&self) -> &wgpu::Texture; // Rgba16Float, for the shared finish (part 2)
    pub fn probe(&mut self, scene: &LightScene, rays: &[ProbeRay]) -> Vec<Vec<ProbeEvent>>;
}
pub struct DrawStats { pub roots: u32, pub gpu_ms: f64 }
pub struct ProbeRay { pub pos: Vec2, pub dir: Vec2, pub wavelength: f32, pub moment: f32, pub choices: u64 }
pub struct ProbeEvent { pub pos: Vec2, pub kind: EventKind, pub piece: i32, pub energy: f32, pub s_share: f32,
                        pub time_ns: f32, pub medium_after: i32 }
pub enum EventKind { Refract, Reflect, Absorb, Scatter, Leave, Step }

// reference/mod.rs (f64, tests only but compiled always)
pub fn trace_ray(scene: &LightScene, ray: &ProbeRay) -> Vec<RefEvent>;
pub fn render(scene: &LightScene, w: u32, h: u32, view: View, paths: u64, seed: u64) -> Vec<[f64; 3]>;

// measure.rs
pub fn grain(a: &[u8], b: &[u8]) -> Grain;   // Grain { rms: f64, p999: f64 }
pub fn blocks(sums: &[[f64; 3]], w: u32, h: u32, bw: u32, bh: u32) -> Vec<[f64; 3]>;
```

---

## Task 1: the crate, scene data and optics (CPU)

**Files:** create `crates/bpe-light/{Cargo.toml, src/lib.rs, src/scene.rs, src/optics/{mod,cie,spectrum}.rs,
src/geom.rs}`, `tests/optics.rs`. Modify `CLAUDE.md` (index line, crate-map line), `Cargo.lock`.

- [ ] **Step 1: failing optics tests** in `tests/optics.rs`:
  - `crown_flint_and_water_match_their_data`: `index(Glass::Crown, 587.56) ≈ 1.5168 ± 2e-4`, Crown at 486.13 ≈
    1.5224, Crown at 656.27 ≈ 1.5143; `Flint` (N-SF11) at 587.56 ≈ 1.7847 ± 3e-4; `Water` at 589.3 ≈ 1.3330 ± 5e-4;
    `Air` = 1 everywhere; `Custom { index: 1.6, abbe: 40 }` gives 1.6 at 587.56 and `(n_d-1)/(n_F-n_C) ≈ 40 ± 0.5`.
  - `colour_split_scales_the_spread`: with split 0 every λ gives `index(587.56)`; with split 2 the F-C spread doubles.
  - `fresnel_textbook_values`: n 1→1.5 at normal incidence `Rs = Rp = 0.04 ± 1e-6`; at Brewster `atan(1.5)` `Rp <
    1e-9`; at 60° `Rs ≈ 0.1774`, `Rp ≈ 0.0017` (± 1e-4); glass→air past `asin(1/1.5)` total reflection (`R = 1`).
  - `snell_bends_by_the_ratio`: 30° in air into n 1.5 gives `asin(sin30/1.5)` to 1e-12; into the same index goes
    straight.
  - `group_index_of_crown`: `n_g(587.56) ≈ 1.5363 ± 1e-3` (from `n - λ dn/dλ`); `slab_time_ns(0.1 m, Crown, 587.56)`
    = `0.1 * n_g / c` in ns.
  - `daylight_is_white`: the D65 table weighted by the CIE curves gives chromaticity `(0.3127, 0.3290) ± 0.002`;
    four lanes of D65 at offset 0.37 sum to the same chromaticity within 0.02.
  - `spectrum_lanes_follow_the_spectrum`: `Lines(vec![532.0])` gives four lanes at 532; Blackbody 1900 K's lanes'
    mean wavelength > Blackbody 6500 K's.
- [ ] **Step 2:** `cargo test -p bpe-light --test optics` fails (crate missing).
- [ ] **Step 3:** implement. Sellmeier `n² = 1 + Σ Bᵢλ²/(λ²-Cᵢ)` (λ in µm) with N-BK7 (B 1.03961212, 0.231792344,
  1.01046945; C 0.00600069867, 0.0200179144, 103.560653), N-SF11 (B 1.73759695, 0.313747346, 1.89878101; C
  0.013188707, 0.0623068142, 155.23629), water (Daimon–Masumura 20 °C: B 5.684027565e-1, 1.726177391e-1,
  2.086189578e-2, 1.130748688e-1; C 5.101829712e-3, 1.821153936e-2, 2.620722293e-2, 1.069792721e1). Custom is a
  Cauchy `A + B/λ²` fitted from index and Abbe. Colour split `s`: `n(λ) = n_d + s·(n(λ) − n_d)`. `fresnel(n1, n2,
  cos_i) -> (rs, rp, cos_t)` returning `None` for cos_t on total reflection. CIE 1931 2° at 5 nm (81 rows) and D65
  at 5 nm, linear interpolation. `Spectrum::lanes(offset) -> [f32; 4]` from a 256-entry inverse CDF. All CPU maths in
  f64; GPU tables are f32 copies. `Cargo.toml` as the file structure says; `[features] test-scenes = []`, and the
  dev-dependency on itself with the feature (the `bpe-water` pattern).
- [ ] **Step 4:** the tests pass. `CLAUDE.md`: one index row "Light mode (the light engine `bpe-light`, ...)" →
  `light.md` | `specs/2026-11-26-light-mode-design.md`, `plans/light-mode/`; one crate-map bullet for `bpe-light`
  (after `bpe-gfx`/`bpe-water`).
- [ ] **Step 5:** commit "bpe-light: scene data and optics".

## Task 2: geometry and the exact tracer (CPU, f64)

**Files:** `src/geom.rs`, `src/reference/mod.rs`, `src/scenes.rs`, `tests/reference.rs`.

**Interfaces produced:** `geom::pose_at(motion, moment, nearest: bool) -> Pose`; `geom::hit_seg(seg, o, d) ->
Option<(t, normal)>` (f64; normal points out of a closed outline, to the left of an open line);
`geom::contains(outline, p) -> bool` (crossing count); `reference::trace_ray`, `reference::render` (lines, random
choices, one lane picked at the first split, f64 sums with the same Wu deposit); `scenes::{prism, lens_focus,
ball_in_air, ball_in_water, bubble_in_block, touching_blocks, ball_on_tank_wall, half_out_of_water, lighthouse(moment
turns, shutter turns), mirror_room(n_mirrors), frosted_smoke_wall, rgb_lasers, graded_arc, dim_glow, laser_focus,
lamp_in_tank}` each `-> LightScene`.

- [ ] **Step 1: failing tests** in `tests/reference.rs`:
  - `prism_deviation_matches_the_formula`: a thin laser through `scenes::prism()` (60° Crown, symmetric entry) at 450,
    550, 650 nm leaves at deviation `δ = θi + asin(n·sin(A − asin(sin θi / n))) − A` within 1e-9 rad.
  - `ball_lens_focus_in_air_and_under_water`: paraxial rays (offset 1% of R) through a Crown ball of radius R cross the
    axis at distance `f = n_rel R / (2 (n_rel − 1))` from the centre, `n_rel = n_glass / n_outside`, within 0.5%, in air
    (`ball_in_air`) and with the ball listed above a water tank (`ball_in_water`).
  - `touching_blocks_bend_nothing`: a ray at 30° through two touching Crown blocks shows one event at the outer entry,
    none at the join, one at the exit; same as a single block of their union to 1e-9 m.
  - `bubble_in_block_spreads_light`: two parallel rays either side of an Air circle inside Crown leave diverging.
  - `total_reflection_and_energy_kept`: in `reference::render` bookkeeping, light in = light left + absorbed + haze
    thinned to 1e-9 relative, for `prism`, `mirror_room(20)`, `frosted_smoke_wall`.
  - `graded_medium_keeps_its_snell_invariant`: along `graded_arc`'s laser in `n = n0 + g·y`, `n(y)·cos θ` stays within
    1e-4 of its start, and the path curves towards higher index.
  - `lamp_inside_a_tank_starts_in_water`: the first event of a ray from a lamp inside the tank is a refraction water →
    air with `n1 = 1.333`.
  - `ball_resting_on_the_tank_wall_matches_the_reference` and `half_out_of_the_water_matches_the_reference` are in
    Task 4 (they need the probe); here only that the reference's events there are finite and end.
- [ ] **Step 2:** they fail.
- [ ] **Step 3:** implement. Event resolution exactly as "Decisions" (nearest hit with `EPS_SAME`, acting beats
  see-through, lower index wins; point query just past the surface for the medium after). Responses: dielectric
  (Fresnel/Snell, polarisation shares), frosted (normal tilted by an angle drawn from a normal distribution of width
  `roughness × 0.5 rad`, then Fresnel/Snell on the tilted normal; a tilt that would turn the path back retries up to
  four times, then reflects), mirror (Silver reflectance table 380..780 from Johnson & Christy-like values 0.92 →
  0.98), black (absorb), white (glow share then Lambert reflection in 2D: `sin θ = 2u − 1` about the normal, energy ×
  albedo; counts a scatter bounce; past `scatter_bounces` it only glows), smoke (free flight with `density` as the
  scatter coefficient; phase: wrapped Cauchy g = 0.3), graded (RK2 step of `GRADED_STEP`, surface hits tested along
  each step's chord). Haze: energy × `exp(−thinning·len)` per segment; deposit `visibility × energy × len`. Russian
  roulette below 5% of the start energy: survive with probability `e / 0.05`, raised to 0.05. Walls as `Wall` says
  (Open = leave). Max events from `EngineSettings`.
- [ ] **Step 4:** pass. **Step 5:** commit "bpe-light: geometry and the exact tracer".

## Task 3: GPU tables and the BVH (CPU)

**Files:** `src/pack.rs`, unit tests inside it.

- [ ] **Step 1: failing tests** (`#[cfg(test)]` in `pack.rs`):
  - `bvh_finds_every_piece_a_ray_could_hit`: for `mirror_room(200)` and 2,000 random rays, the BVH walk (CPU copy of
    the WGSL walk) visits every piece the brute-force test hits.
  - `swept_bounds_cover_every_moment`: for `lighthouse(0.0, 0.02)` (moving), every prism's outline at 50 moments
    inside the shutter lies inside its node's bounds.
  - `k_scale_keeps_one_root_under_2_pow_30`: for every test scene at 1080 × 1920, the largest single deposit
    computed from `k_scale` is `<= 2^30`.
  - `tables_are_plain_old_data`: the packed structs' sizes are multiples of 16 bytes and match the WGSL structs' sizes
    (asserted against constants the WGSL also declares).
- [ ] **Step 2:** fail. **Step 3:** implement `pack(scene, frame) -> Packed` (bytemuck `Pod` structs `GPiece`,
  `GSeg`, `GPose`, `GNode`, `GMaterial`, `GLight`, f32 `tables` holding the CIE rows, the D65 rows, each light's
  inverse CDF, each material's reflectance rows) and `k_scale`. BVH: median split on the longer axis of centroids.
  Root bookkeeping: per light `samples × slices` roots, lights in order, a prefix table in the params.
- [ ] **Step 4:** pass. **Step 5:** commit.

## Task 4: the card engine's path tracing and the probe

**Files:** `build.rs`, `src/trace/{params,rng,geom,optics,path,probe}.wgsl`, `src/engine.rs` (new, probe only),
`tests/probe.rs`.

- [ ] **Step 1: failing tests** in `tests/probe.rs` (all through `bpe_gfx::test_device()`):
  - `probe_matches_the_exact_tracer`: for every test scene, 64 rays (fixed seeds; choice words 0, all-ones and two
    mixed) traced by `engine.probe` and `reference::trace_ray` give the same event kinds and pieces in order, positions
    within 2e-5 m, energies within 1e-4 relative, `s_share` within 1e-4, `time_ns` within 1e-4 relative, for the
    first 24 events (graded: within 5e-4 m, events of kind `Step` compared every tenth).
  - `touching_blocks_bend_nothing` (card), `ball_resting_on_the_tank_wall_matches_the_reference`,
    `half_out_of_the_water_matches_the_reference`, `lamp_inside_a_tank_starts_in_water`: as in Task 2, on the card.
  - `a_ray_at_a_moment_sees_the_table_posed_then`: for `lighthouse(0.0, 0.1)`, a probe at moment 0.6 equals a probe at
    moment 0 of `lighthouse(0.06, 0.0)` (still, posed at 0.6 of the shutter) to 2e-5 m.
- [ ] **Step 2:** fail. **Step 3:** implement. `build.rs` concatenates the WGSL files in a fixed order into
  `OUT_DIR/light.wgsl` (rerun-if-changed each). One bind group: params uniform, then storage `pieces`, `segs`,
  `poses`, `nodes`, `materials`, `lights`, `tables`, and `out` (the sums for drawing, the event list for the probe):
  8 storage buffers, inside the default limit. `path.wgsl` exposes `fn next_event(state) -> Hit`, `fn medium_at(p,
  moment) -> i32`, `fn respond(state, hit, choice_bit) -> Response` so the strip and lines engines share it. The probe
  pipeline follows a ray's choice word at every binary choice, else the stronger branch.
- [ ] **Step 4:** pass on lavapipe in the container. **Step 5:** commit.

## Task 5: drawing: strips, lines, sums, resolve

**Files:** `src/trace/{strips,resolve}.wgsl`, `src/engine.rs` (draw, add_pass, sums, picture_srgb8,
picture_texture), `src/measure.rs`, `tests/pictures.rs`.

- [ ] **Step 1: failing tests** in `tests/pictures.rs` (270 × 480, `test_device()`):
  - `the_same_frame_twice_is_identical`: `draw` twice with the same `FrameDesc` → `sums()` equal bit for bit, both
    `Draw::Strips` and `Draw::Lines`, for `lighthouse(0, 0.02)` (moving) and `frosted_smoke_wall`.
  - `strips_match_the_exact_tracer` and `lines_match_the_exact_tracer`: for `prism`, `lens_focus`, `ball_in_water`,
    `bubble_in_block`, `mirror_room(20)`, `frosted_smoke_wall`, `graded_arc`: the card's sums and `reference::render`
    (4M paths, 135 × 240) compared in 9 × 16 blocks: every block holding at least 0.5% of the picture's light agrees
    in Y within 6% and in chromaticity (x, y) within 0.01; the whole picture's Y within 2%.
  - `white_stays_white`: a D65 beam through `touching_blocks` (no split) gives pixel chromaticity within 0.003 of D65
    everywhere the beam is brighter than 1% of its peak.
  - `a_strip_fills_where_lines_leave_gaps`: `lens_focus` with 8 samples: strips leave no pixel inside the beam's
    straight part dark (all > 25% of the median), lines at the same root count do.
- [ ] **Step 2:** fail. **Step 3:** implement as "Decisions". Stack of 24 tasks a thread (each: `a`, `b`, `choices:
  vec2<u32>`, `nchoices`, `draw_from`, `lane_mask`, `depth`); `vec4` lane energies; choice bits in event order;
  `u = hash(root_seed, event_index, salt)` for random choices so a re-trace makes the same ones. The deposit helper
  `deposit_line(p0, p1, xyz0, xyz1, per_len)` walks columns and does the 64-bit adds; `deposit_point` splats
  bilinearly. Resolve: one thread a pixel, writes `picture_texture` (`Rgba16Float` storage texture) and a packed
  RGBA8 buffer with a hashed dither of ±0.5 level.
- [ ] **Step 4:** pass on lavapipe. **Step 5:** commit.

## Task 6: hard cases and safety

**Files:** `tests/pictures.rs` (more tests), fixes in the WGSL/engine as they show.

- [ ] **Step 1: tests**:
  - `laser_focused_to_a_point_does_not_wrap`: `laser_focus` at 1080 × 1920, `Final`-like 4,096 samples: the brightest
    pixel's Y within 5% of the exact tracer's same pixel (both at that resolution only in a 64 × 64 window), and the
    whole picture's Y equals the expected haze total within 1%.
  - `empty_and_outward_scenes_draw_black`: a scene with no lights; a beam outside the table; a beam pointing out
    through an open wall at the edge: every sum 0 or finite, the picture black where nothing is, no panic.
  - `mirror_room_with_200_mirrors_finishes`: `mirror_room(200)` with `max_events = 512` draws at 270 × 480 and its
    picture is finite and lit.
  - `moment_mode_nearest_steps_and_lerp_blurs`: moving `lighthouse(0, 0.2)`: Nearest with 4 keys shows four separate
    copies of a prism edge's glint, Lerp shows a smooth arc (counted along a ring of pixels: Lerp has no gap darker
    than 30% of its neighbours).
- [ ] **Step 2–4:** fail, fix, pass. **Step 5:** commit.

## Task 7: the harness

**Files:** `tests/card_look.rs` (`#[ignore]`, release), `src/quality.rs`, `.github/workflows/light-look.yml`
(temporary).

- [ ] **Step 1:** `card_look` writes into `LIGHT_OUT` (default `target/light-look`):
  - **Pictures** at 1080 × 1920 PNG plus four 1:1 quarter crops each: prism, lens focus, ball in air, ball under water,
    bubble in a block, lighthouse at three moments (still) and one moving, mirror room, frosted + smoke + white wall,
    red/green/blue lasers and a rainbow, graded arc, dim glow; each with strips and with lines at the same time
    budget.
  - **Lines versus strips**: for the lighthouse (still and moving), prism, lens focus and the hard-cases scene, at time
    budgets 0.25, 1 and 4 s: samples reached, `grain` (two seeds), for each method. Clear light and scattered light
    reported apart (the hard-cases scene's wall/smoke region versus its beam region, masks from the scene).
  - **Quality levels**: the samples where the lighthouse first comes out clean still (→ Final) and moving at a 180°
    shutter, 60 fps (→ Best); Good = Best / 4; Draft = the most samples that draw a 540 × 960 lighthouse in 33 ms.
    Times: Final still frame at 1080 × 1920, Best moving frame, and a 30 s, 60 fps video estimate at Best.
  - **The film**: 240 frames (4 s, 60 fps) of the turning lighthouse at Best, numbered PNGs; the workflow joins them
    with ffmpeg into `lighthouse.mp4` (H.264, yuv420p, crf 16).
  - A `report.md` with every number and the card's name (`bpe_gfx::test_device_name()`).
- [ ] **Step 2:** the temporary workflow (on push to `claude/project-thread-gt6vns` only, `runs-on: [self-hosted,
  Windows, bpe-gpu]`, PowerShell like the card job, `CARGO_TARGET_DIR` from `BPE_GPU_TARGET\light-look`) runs
  `cargo test --release -p bpe-light --test card_look -- --ignored --nocapture --test-threads=1`, ffmpeg, and uploads
  `LIGHT_OUT` as an artifact. Pushing the branch before the PR starts no other check (CI runs on pull requests).
- [ ] **Step 3:** run it on the card; read `report.md`; look at the full-size pictures and crops for jagged edges,
  light leaks, banding, seams, flicker between film frames and anything that makes no sense. Fix and re-run until
  clean.
- [ ] **Step 4:** write the measured numbers into `quality.rs` (`Quality::samples()`, `scatter_samples()`) with a
  comment naming the run. **Step 5:** commit.

## Task 8: verdicts, notes, checks, review, merge

- [ ] Write `docs/notes/light.md`: what the crate is, the decisions above as built, the verdicts (strips vs lines
  for clear and scattered light; whole-number sums; moments: lerp vs nearest; the quality table for still and moving;
  measured export times against both targets, with the card's name), what part 2 takes from it (`LightEngine`,
  `FrameDesc`, `picture_texture`), what is left for later parts.
- [ ] Remove the temporary workflow. `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test -p bpe-light` (container, lavapipe).
- [ ] Push, open the draft PR (attribution lines, assignee, review request), subscribe to its activity. Run one Opus
  review of the branch; fix what it finds. When every check is green (the card job runs bpe-light's picture tests),
  merge.
- [ ] Post the pictures, the film and the numbers to Aedan; write `part-2-handover.md` in
  `/mnt/project-files/ballphysics/light-mode/`; message the coordinator.

## Things not to do

- Don't add Light things, `SimKind::Light` or anything editor-side (part 2). Don't add `full_size_look.rs` scenes
  (bpe-kit) or card-pinned pictures for Light yet (part 2, when the editor draws them).
- Don't use float atomics or blend states for the sums; don't read the clock for a path's randomness.
- Don't split dispatches by time measured on the card (batches are by root count, so the work is the same every
  run).
- Don't add materials beyond the part-1 list, Spotlight/Strip/Sun/Panel, or the Look card's Outline/Tint.
- Don't keep the temporary workflow in the merged PR.
