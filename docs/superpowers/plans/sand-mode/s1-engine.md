# Sand mode S1: the sand engine and its drawing (`bpe-sand`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task
> (the project's rule is one thread per part, with one review at the end). Steps use checkbox (`- [ ]`) syntax.

**Goal:** A new crate, `bpe-sand`, in which every grain of sand is a hard stone on the graphics card, from 1 px sand
to rocks a tenth of the screen wide. Sand pours from spouts or lies in fills, piles, slides, sleeps when buried,
drains through necks, keeps its colour level, is kept in takes on disk and is drawn as lit grains. Nothing in the
program changes yet: part S2 puts Sand scenes in the editor.

**Architecture:** A port of the Sand Feel sketch's engine (`dem.js`: soft-sphere contacts with a sideways spring
that holds until it slips, rolling resistance, clumps of circles for grains with corners, sleeping) to WGSL compute
passes. Grains stay in birth order in their buffers (a grain's serial is its index). Each step, grains are binned
into grids by size level; every grain *gathers* the forces of its own contacts in a fixed order, so the sums repeat
to the bit on the same card. Walls come from `bpe-water`'s `SolidField`. A frame (1/60 s) is a whole number of equal
steps fixed by the stiffness and the lightest grain.

**Tech Stack:** Rust (the pinned toolchain), wgpu compute and render, WGSL, `bytemuck`, `glam`, `lz4_flex`; `bpe-water`
for `SolidField`, `Layout`, `Solid`, `draw::View` and the take's chunk files; `bpe-gfx` for devices and
`card_golden`; `bpe-core` for `maths::Maths`.

**Spec:** `docs/superpowers/specs/2026-12-02-sand-mode-design.md` (copy:
`/mnt/project-files/ballphysics/sand-mode/design-spec.md`). Read it first, then the engine's reference: the sketch's
source in `/mnt/project-files/ballphysics/new-modes/sand-feel-src/` (`dem.js`: `makeShape`, `Dem`, `contact`,
`frameSleep`, `mayRest`, `held`; `feel.js`: the three setups, `pour`, `fillGlass`, `slope`; `page3.src.html`: the
presets, palettes and grain drawing). `measure-slope.js` there runs the sketch's heap in Node and prints its slope.

## Global Constraints

- Aedan approved the design on 2026-12-02 05:38Z ("Approve").
- **The contact law and its numbers are the sketch's**, scaled to 1080 wide (table below). Don't tune a value
  unless a test in this plan can't pass without it; if one moves, write old value, new value and why in "As built"
  and in the hand-over.
- **Same card, same result** (Water's rule, `docs/notes/water.md` C1): every float sum in a fixed order. Grains
  gather their own contacts; no float atomics. Integer atomics only for counts, minimums and maximums (their result
  doesn't depend on order). A run repeats to the bit on the same card, driver and program; across cards it may
  differ.
- CPU-side maths uses `bpe_core::maths::Maths` (`det_sin`, `det_cos`, `det_ln`, `det_powf`...); `clippy.toml`
  refuses the platform ones. WGSL may use its own built-ins.
- **Water and Army don't change.** `bpe-sand` uses `bpe-water`'s `SolidField`, `Layout`, `Solid`,
  `drops::LEAST_WALL`, `draw::View` and `take::chunk` as they are. No edits to `bpe-water`, `bpe-kit`,
  `bpe-studio`, `bpe-core` in this part.
- **World units:** pixels of a 1080 x 1920 screen, y down, the screen from (-540, -960) to (540, 960) (as
  `View::screen`), gravity (0, 4200) px/s².
- Run only the tests in this plan locally (`--test-threads=2` for anything that draws). CI runs the workspace once,
  on the one push at the end. One pull request, one merge, after one review on the whole branch.
- Back up the branch meanwhile with a git bundle in `/mnt/project-files/ballphysics/sand-mode/`.
- Never build or install the exe. Never `#[ignore]` a test to get green (the measuring tests are ignored by
  design). Commit messages and the pull request carry no model name.
- After the drawing exists (Task 9), run its full-size look test and open the pictures and 1:1 crops before the PR.

## The numbers

| Name | Value | From |
| --- | --- | --- |
| `DENSITY` | 1.0 mass a px² (a grain's mass is its shape's area times its size²) | sketch |
| `STIFFNESS` (k) | 9.0e7 | sketch 1.0e7 x 9 (gravity x 3, heights x 3 keep the overlap fraction) |
| `TANGENT` (kt / k) | 2/7 | sketch |
| normal damping | `gn = 2 ζ sqrt(k m_eff)`, `ζ = -ln e / sqrt(π² + ln² e)`, e = Bounce clamped to 0.001..0.999 | sketch |
| sideways damping | `gt = gn · 0.5 · sqrt(2/7)` | sketch |
| step | `dt = 0.36 / sqrt(2 k / m_min)`, m_min the lightest grain any kind can make | sketch |
| `GRAVITY` | (0, 4200) px/s² | sketch 1400 x 3 |
| sleep speed | `0.14 · sqrt(g · size)` (speed, and spin times reach) | sketch's 12 px/s at 5.5 px, g 1400 |
| wake speed | 1.5 x the sleep speed | sketch 18 / 12 |
| `SLEEP_FRAMES` | 15 | sketch |
| sleep depth | 1.8 sizes below the lowest surface of the columns 2 either side | sketch |
| dug out | under 0.6 x 1.8 sizes | sketch |
| wake overlap | over 6 % of the smaller circle's diameter | sketch |
| column width | the smallest kind's middle size, at least 1 px | sketch (`colW`) |
| `HISTORY` | 8 sideways springs a grain | my call (round grains in a pile own about 3) |
| `SPEED_CAP` | 8,000 px/s (a full-screen fall is about 4,000) | my call |
| `MOST_GRAINS` | 2,097,152 born in a body | spec |
| `MOST_KINDS` | 8 | my call |
| `SHAPES` | 32 a kind | sketch |
| `ROUND_BELOW` | 3 px: smaller grains are one circle; their Corners add `0.25 · corners` to Rolling (at most 0.6) | spec, my call |
| field cell | `clamp(0.5 · smallest size, 0.5, 4.0)` px, thin walls `LEAST_WALL` (1.5) cells thick | my call |

At 1 px a frame is about 700 steps, at 3 px about 233, at 10 px about 70, for 45 px rocks about 18. That cost is
the point of the S1 measuring runs (Task 11) and the spec's decision point.

## How the engine differs from the sketch

1. **Grains keep their place in the buffers.** Serial = index; nothing is reordered. The grids hold sorted lists of
   serials. A grain that leaves the course is marked dead and its serial is never reused.
2. **Gather, never scatter.** Each grain sums the forces of all its contacts itself, so every pair is worked out
   twice. A pair is always worked out **as its owner sees it** (`a` = owner, `b` = other, `n` from `a` to `b`), and
   the other grain takes the exact negative, so the two forces are bit-for-bit opposite.
3. **Who owns a pair's sideways spring:** if one of the two sleeps, the awake one; otherwise the smaller size, ties
   to the smaller serial. A wall's spring is the grain's. A spring is stored with its owner under the key
   `partner << 8 | owner_circle << 4 | partner_circle` (walls: `partner = 0xFF_FFFF`, partner circle = the wall
   contact's index), the scalar along `perp(n)`, which reads the same from both sides. Each step the previous
   spring is looked up in the owner's previous slots, and if missing, in the other grain's previous slots (so a
   spring survives an ownership flip for that one step). Only the owner writes the new value, into double-buffered
   history. Springs past `HISTORY` are not kept (the pair still pushes and slides) and are counted.
4. **Size levels.** A grain's reach is its shape's bounding radius times its size. Level `L =
   floor(log2(reach / reach_min))` clamped to 0..=4, cell `4 · reach_min · 2^L`. Each level has a *moving* grid
   (awake grains, rebuilt every step) and a *still* grid (sleeping grains, rebuilt once a frame when any grain slept
   or woke). A grain searches every level: for its own level and coarser, the 3 x 3 cells round it; for finer
   levels, every cell within `reach + cell/2` of it. Visiting order: levels 0 to 4, still grid then moving grid,
   cells in rows, within a cell by serial (Water's `cs_order` way: rank within the bin by counting smaller serials).
5. **Sleeping without awake zones.** A grain may sleep when it has been slow for `SLEEP_FRAMES`, is buried, and is
   **held only by sleepers or walls** (at least one contact below its middle with a wall or a sleeping grain, and
   none with an awake grain). So sleep grows up from the floor and never under a flowing region (the hourglass
   needs no hand-placed zone). A sleeper wakes when an awake grain hits it (relative speed over the wake speed, or
   overlap over the wake overlap), when it is dug out, when no contact holds it from below, or when a grain below
   that holds it is awake and faster than the sleep speed. A sleeper is frozen and infinitely heavy to awake grains
   (as in the sketch).
6. **Births are checked on the card.** The processor makes each frame's candidates per spout (non-overlapping among
   themselves); a birth pass at the frame's first step drops any candidate that overlaps a grain or a solid. A
   blocked spout therefore pours less, never into its own pile.
7. **Chance is a hash** of (kind seed, spout, frame, candidate), never a stream.
8. **Fills settle before frame 0**, inside their own outline as a temporary wall, for up to 4 s of physics or until
   nothing is awake; the outline goes at frame 0. Frame 0 is the settled fill.
9. **The clock** is fixed: `steps = ceil((1/60) / dt)` for the body's kinds, the same every frame. `frame_scaled(s)`
   takes `max(1, round(steps · s))` steps (slow motion). The card's report (counts, fastest speed, overflows) comes
   back two frames late without waiting, as Water's.

## File structure

```
crates/bpe-sand/
  Cargo.toml          deps above; feature `test-scenes`; dev-dep on itself with it
  build.rs            the sources print (bpe-water/build.rs's way; roots: src/body, src/take, src/kind.rs,
                      src/shape.rs, src/numbers.rs, src/pour.rs, src/lib.rs)
  clippy.toml         a copy of crates/bpe-water/clippy.toml
  src/lib.rs          crate doc, re-exports
  src/numbers.rs      the table above as constants; step_for(m_min), damping(e), sleep_speed(size)
  src/kind.rs         SandKind, Preset, SandKind::preset, SandKind::from_sketch, pick_size
  src/shape.rs        Circle, Shape, Shapes::make (port of makeShape), area, inertia, hull
  src/grain.rs        Grain (a birth), GrainOut (read back)
  src/body/mod.rs     SandGpu, Sand
  src/body/buffers.rs per-grain buffers, history, GrainBuffers (for the drawing)
  src/body/grid.rs    levels, cells, bins
  src/body/report.rs  Report, the read-back ring
  src/body/state.rs   SandState, Sand::state, Sand::from_state
  src/body/passes.rs  SOURCE (shader files joined), pipelines
  src/body/shaders/   common.wgsl, grid.wgsl, contact.wgsl, born.wgsl, move.wgsl, sleep.wgsl
  src/pour.rs         Spout, Fill, the processor's birth candidates, packing a fill
  src/take/           mod.rs (TAKE_FORMAT, engine_print, TakeWriter, TakeReader, TakeMoment), codec.rs, point.rs
  src/draw/           mod.rs (SandDrawGpu, SandDraw, SandLook, KindLook), palette.rs, sets.rs, shaders/grains.wgsl
  src/probe.rs        measures: column tops, heap slope, neck counter, still count, save_png
  src/scenes.rs       test scenes (behind `test-scenes`)
  tests/body.rs, grid.rs, contact.rs, sleep.rs, pours.rs, repeat.rs, take.rs, draw.rs, draw_pinned.rs,
  tests/golden-sand-draw.txt, behaviour.rs, look.rs (ignored), shots.rs (ignored)
```

Workspace `Cargo.toml`: `bpe-sand = { path = "crates/bpe-sand" }` after `bpe-water`. CI: Task 11.

## The public interface (S2 builds on exactly this)

```rust
// kind.rs
pub struct SandKind { pub size: f32, pub mix: f32, pub corners: f32, pub grip: f32, pub rolling: f32,
                      pub bounce: f32, pub seed: u32 }   // size px (middle of the mix), mix = largest/smallest 1..=10
pub enum Preset { ExtremelyFine, FineSand, BeachSand, CoarseSand, Gravel, Rocky, SandWithPebbles }
impl SandKind {
    pub fn preset(p: Preset) -> SandKind;
    pub fn from_sketch(feel: &SketchFeel) -> SandKind;   // a feel saved in the Sand Feel page
    pub fn mended(&self) -> SandKind;                    // every knob in range, NaN to default
    pub fn pick_size(&self, u: f32) -> f32;              // log-uniform in [size/√mix, size·√mix], at least 1 px
}
pub struct SketchFeel { pub size: f32, pub mix: f32, pub corners: f32, pub grip: f32, pub roll: f32, pub bounce: f32 }

// grain.rs
pub struct Grain { pub at: Vec2, pub vel: Vec2, pub angle: f32, pub spin: f32, pub size: f32,
                   pub kind: u8, pub shape: u8, pub level: u16 }
pub struct GrainOut { pub at: Vec2, pub vel: Vec2, pub angle: f32, pub spin: f32, pub size: f32, pub kind: u8,
                      pub shape: u8, pub level: u16, pub asleep: bool, pub alive: bool }

// pour.rs
pub struct Spout { pub kind: u8, pub at: Vec2, pub aim: Vec2, pub width: f32, pub rate: f32 /* px² a second */,
                   pub speed: f32, pub start: f32, pub stop: f32 /* s; INFINITY = never */,
                   pub level: f32 /* at start */, pub drift: f32 /* levels a second */ }
pub struct Fill { pub kind: u8, pub outline: Vec<Vec2>, pub fullness: f32 /* 0..=1 of the outline, from its
                  bottom up */, pub level: f32 /* at its bottom */, pub bands: f32 /* levels per 100 px up */ }

// body/mod.rs
pub struct SandGpu;  impl SandGpu { pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<SandGpu>; }
pub struct Sand;
impl Sand {
    pub fn new(gpu: Arc<SandGpu>, field: &SolidField, gravity: Vec2, kinds: &[SandKind]) -> Sand;
    pub fn field_layout(kinds: &[SandKind], lo: Vec2, hi: Vec2) -> Layout;  // the field cell rule above
    pub fn set_spouts(&mut self, spouts: &[Spout]);
    pub fn set_field(&mut self, field: &SolidField);       // a new course: every grain wakes
    pub fn fill(&mut self, fills: &[Fill]);              // before the first frame: packs, settles
    pub fn add(&mut self, born: &[Grain]) -> u32;        // births as given (tests), returns how many were kept
    pub fn frame(&mut self);                              // 1/60 s
    pub fn frame_scaled(&mut self, scale: f32);           // slow motion
    pub fn steps_per_frame(&self) -> u32;
    pub fn frames(&self) -> u32;
    pub fn count(&self) -> u32;                           // born so far (dead included)
    pub fn report(&self) -> Report;                       // the latest report back (two frames late)
    pub fn read(&self) -> Vec<GrainOut>;                  // waits for the card
    pub fn buffers(&self) -> GrainBuffers<'_>;            // for the drawing
    pub fn state(&self) -> SandState;                     // waits
    pub fn from_state(gpu: Arc<SandGpu>, field: &SolidField, state: &SandState) -> Sand;
    pub fn wait(&mut self);
}
pub struct Report { pub frame: u32, pub alive: u32, pub awake: u32, pub fastest: f32, pub overflow: u32,
                    pub dropped: u32, pub left: u32, pub full: bool }

// take/
pub const TAKE_FORMAT: u32 = 1;
pub fn engine_print() -> u64;
pub struct TakeWriter;  impl TakeWriter { pub fn new(dir: &Path) -> anyhow::Result<TakeWriter>;
    pub fn push(&mut self, sand: &Sand) -> anyhow::Result<()>;   // one moment, after each frame
    pub fn point(&mut self, sand: &Sand) -> anyhow::Result<()>;  // a restart point (every 120 frames)
    pub fn finish(self) -> anyhow::Result<TakeInfo>; }
pub struct TakeReader;  impl TakeReader { pub fn open(dir: &Path) -> anyhow::Result<TakeReader>;
    pub fn frames(&self) -> u32; pub fn moment(&mut self, frame: u32) -> anyhow::Result<&TakeMoment>;
    pub fn point(&self, frame: u32) -> anyhow::Result<SandState>; }
pub struct TakeMoment { pub frame: u32, pub poses: Vec<[f32; 3]> /* x, y, angle by serial; NaN = gone */,
                        pub looks: Vec<GrainLook> /* by serial */ }
pub struct GrainLook { pub size: f32, pub kind: u8, pub shape: u8, pub level: u16 }
pub struct TakeInfo { pub frames: u32, pub bytes: u64 }

// draw/
pub enum Palette { Natural, DesertDusk, Rainbow, Ocean, Candy, Earth }
pub struct KindLook { pub palette: Palette }
pub struct SandLook { pub back: [f32; 3], pub solid: [f32; 3], pub kinds: Vec<KindLook> }
pub struct SandDrawGpu;  impl SandDrawGpu { pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<SandDrawGpu>; }
pub struct SandDraw;
impl SandDraw {
    pub fn new(gpu: Arc<SandDrawGpu>, field: &SolidField, kinds: &[SandKind]) -> SandDraw;
    pub fn draw(&mut self, sand: &Sand, view: &View, look: &SandLook);
    pub fn draw_moment(&mut self, moment: &TakeMoment, view: &View, look: &SandLook);
    pub fn output_view(&self) -> Option<&wgpu::TextureView>;
    pub fn read(&self) -> Vec<u8>;   // RGBA8, waits
}
```

## Review Focus

Inputs the design doesn't spell out, each pinned by a test in the task that owns the code:

1. **Births onto sand or into rock**: a spout buried by its own heap, a fill outline that crosses carved rock. No
   grain is born overlapping another or a solid by more than 2 % of its size; the pour slows and stops instead;
   nothing explodes. Task 6.
2. **Knobs at their ends**: Bounce 0.85 with Grip 0.1 and Rolling 0; 1 px grains with a 10 x mix; 100 px jagged
   rocks. Nothing goes NaN or past `SPEED_CAP`, and everything stays in its box. Task 4.
3. **The fastest fall onto the thinnest wall**: 1 px grains and 45 px rocks dropped from the top of the screen onto
   a pen wall 1.5 px thick. Nothing passes through. Task 4.
4. **A sleeping pile disturbed**: a rock dropped onto a still heap; the floor under a sleeping column taken away.
   The pile wakes and moves; nothing stays frozen in mid-air. Task 5.
5. **The grain limit reached** (tests use a small limit): spouts stop, the report says full, nothing panics, and a
   restart point taken when full plays on the same. Task 6.

---

### Task 1: Crate, kinds, shapes and numbers (processor only)

**Files:**
- Create: `crates/bpe-sand/{Cargo.toml,build.rs,clippy.toml}`, `src/{lib.rs,numbers.rs,kind.rs,shape.rs,grain.rs}`
- Modify: `Cargo.toml` (workspace members and dependency)
- Test: unit tests in `kind.rs`, `shape.rs`, `numbers.rs`

**Interfaces:**
- Produces: `SandKind`, `Preset`, `SketchFeel`, `Grain`, `GrainOut`; `Circle { at: Vec2, r: f32 }` (unit size);
  `Shape { circles: Vec<Circle>, area: f32, inertia: f32, reach: f32, hull: Vec<Vec2> }` (unit size: a grain of
  size `s` has area `area·s²`, inertia `inertia·s⁴`, reach `reach·s`); `Shapes::make(kind: &SandKind) -> Shapes`
  (32 shapes), `Shapes::all(&self) -> &[Shape]`, `Shapes::for_size(&self, size: f32) -> &Shape` (the round shape
  under `ROUND_BELOW`); `numbers::{step_for(m_min: f32) -> f32, damping(e: f32) -> f32 /* ζ */, sleep_speed(g: f32, size:
  f32) -> f32}` and the constants of the table.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn presets_have_the_sizes_their_names_say() {
    let s = |p| SandKind::preset(p).size;
    assert_eq!([s(Preset::ExtremelyFine), s(Preset::FineSand), s(Preset::BeachSand), s(Preset::CoarseSand),
                s(Preset::Gravel), s(Preset::Rocky), s(Preset::SandWithPebbles)], [1.0, 2.0, 3.0, 5.0, 18.0, 45.0, 3.0]);
    let b = SandKind::preset(Preset::BeachSand);
    assert_eq!((b.grip, b.rolling, b.bounce, b.corners), (0.6, 0.45, 0.2, 0.0));
    assert!((b.mix - 2.2f32.det_powf(0.5)).abs() < 1e-4);               // the sketch's mix 0.25
    assert_eq!(SandKind::preset(Preset::SandWithPebbles).mix, 10.0);
}
#[test] fn a_sketch_feel_keeps_the_size_aedan_saw() {
    let k = SandKind::from_sketch(&SketchFeel { size: 0.0, mix: 1.0, corners: 0.5, grip: 0.4, roll: 0.2, bounce: 0.3 });
    assert!((k.size - 9.6).abs() < 1e-3);                                 // 3.2 px in the sketch's 360 box, x 3
    assert!((k.mix - 2.2f32.det_powf(2.0)).abs() < 1e-3);
    assert_eq!((k.corners, k.grip, k.rolling, k.bounce), (0.5, 0.4, 0.2, 0.3));
}
#[test] fn sizes_stay_in_the_mix_and_never_below_a_pixel() {
    let k = SandKind { size: 1.5, mix: 10.0, ..SandKind::preset(Preset::BeachSand) };
    for i in 0..1000 { let s = k.pick_size(i as f32 / 999.0); assert!((1.0..=1.5 * 10f32.sqrt() + 1e-4).contains(&s)); }
}
#[test] fn mended_kinds_are_in_range() { /* NaN size -> 3.0, size 0 -> 1.0, 500 -> 100.0, grip 9 -> 1.0,
    rolling -1 -> 0.0, bounce 1 -> 0.85, mix 0.5 -> 1.0, mix 50 -> 10.0 */ }
#[test] fn round_grains_are_one_circle_and_small_grains_stay_round() {
    let sh = Shapes::make(&SandKind::preset(Preset::BeachSand));
    assert!(sh.all().iter().all(|s| s.circles.len() == 1));
    let rocky = Shapes::make(&SandKind::preset(Preset::Rocky));
    assert!(rocky.all().iter().all(|s| (4..=12).contains(&s.circles.len())));
    assert!(Shapes::for_size(&rocky, 2.5).circles.len() == 1);          // under ROUND_BELOW
}
#[test] fn a_disc_weighs_and_turns_like_a_disc() {
    let disc = &Shapes::make(&SandKind::preset(Preset::BeachSand)).all()[0];
    assert!((disc.area - std::f32::consts::PI / 4.0).abs() < 0.02);
    assert!((disc.inertia - disc.area / 8.0).abs() / (disc.area / 8.0) < 0.03);   // m r²/2 with r = 1/2
}
#[test] fn the_hull_holds_every_circle() { /* every circle's edge lies within its shape's hull + 1e-3 */ }
#[test] fn the_step_and_damping_are_the_sketchs() {
    assert!((step_for(std::f32::consts::PI / 4.0) - 2.38e-5).abs() < 0.05e-5);  // a 1 px disc
    assert!((damping(0.2) - 0.456).abs() < 0.002);
}
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --lib` (fails to compile).
- [ ] **Step 3: Write the crate.** Port `makeShape` from `dem.js` with `det_sin`/`det_cos` and the kind's seed hashed
  per shape (`Shapes::make` makes 32 shapes plus one round shape used for any grain under `ROUND_BELOW`; `for_size`
  picks it). Area and inertia by sampling the union on a 48 x 48 grid as the sketch does (`inertia = Σ r² · da`).
  `from_sketch`: size `3 · 3.2 · (28/3.2)^size`, mix `2.2^(2·mix)`. Presets: the sketch's knobs (the spec's
  section 1 list; mix = `2.2^(2·m)` of the sketch's m) at the sizes in the test.
- [ ] **Step 4: Run them to pass** — `cargo test -p bpe-sand --lib`; `cargo clippy -p bpe-sand -- -D warnings`.
- [ ] **Step 5: Commit** — "Sand S1: the crate, kinds, shapes and numbers".

### Task 2: The body on the card: births, falling, read-back, leaving

**Files:**
- Create: `src/body/{mod.rs,buffers.rs,passes.rs,report.rs}`, `src/body/shaders/{common.wgsl,move.wgsl,born.wgsl}`
- Test: `tests/body.rs`

**Interfaces:**
- Consumes: Task 1.
- Produces: `SandGpu`, `Sand::{new, add, frame, frames, steps_per_frame, count, read, report, wait}`,
  `Report`. Per-grain buffers (by serial): `pose` (x, y, angle, size), `vel` (vx, vy, spin, 0), `info` (kind |
  shape << 8 | level << 16, flags: alive, asleep, slow-frame count), `force` (fx, fy, torque). A `shapes` storage
  buffer of every kind's circles and hulls; the kinds' numbers in a uniform.

- [ ] **Step 1: Write the failing tests** (each gets its card with `bpe_gfx::test_device()`, as
  `bpe-water/tests/engine.rs` does)

```rust
#[test] fn a_grain_falls_as_gravity_says() {
    // one 10 px grain at (0, -800), no walls (an empty field): after 30 frames y = -800 + ½ g t² within 0.1 px
}
#[test] fn grains_come_back_as_they_were_born() {
    // 1,000 grains of three kinds with given angles, spins, levels: read() returns them in serial order, unchanged
    // after add() and before a frame
}
#[test] fn a_grain_that_leaves_the_course_is_gone() {
    // a grain thrown sideways out of the field's layout: alive == false, report().left == 1 two frames later,
    // and it never comes back
}
#[test] fn speeds_are_capped() { /* a grain born at 20,000 px/s moves at SPEED_CAP */ }
#[test] fn the_steps_a_frame_follow_the_lightest_grain() {
    // kinds Beach (3 px middle, mix 1.48) -> steps == ceil((1/60) / step_for(m_min)) with m_min from the
    // smallest size the kind can pick; Rocky alone takes far fewer
}
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --test body -- --test-threads=2`.
- [ ] **Step 3: Write `SandGpu`, `Sand` and the first passes.** `SOURCE` joins the shader files as
  `bpe-water/src/drops/passes.rs` does. `move.wgsl`: `cs_move` (semi-implicit Euler: v += (F/m + g)·dt, spin +=
  τ/I·dt, then place += v·dt, angle += spin·dt; speed capped; asleep grains skipped; a grain whose middle leaves the
  field's layout less `Layout::MARGIN` cells is marked dead and counted). A frame is one command buffer of `steps`
  steps (Water's way, `Water::frame`). The report is copied into a ring of 3 read-back buffers and read two frames
  later without waiting (`bpe-water/src/drops/clock.rs`); `report()` returns the latest.
- [ ] **Step 4: Run them to pass.**
- [ ] **Step 5: Commit** — "Sand S1: grains on the card fall, come back and leave".

### Task 3: Grids by size level

**Files:**
- Create: `src/body/grid.rs`, `src/body/shaders/grid.wgsl`
- Test: `tests/grid.rs`

**Interfaces:**
- Consumes: Task 2's buffers.
- Produces: `grid::Levels { reach_min: f32, cells: [f32; 5], bins: [(u32, u32); 5] }` from the body's kinds and
  field layout; per level, a moving grid and a still grid (`counts`, `starts`, `sorted` serials); passes
  `cs_count`, `cs_sum_a/b/c`, `cs_scatter`, `cs_order` per grid (Water's `sort.wgsl` way); and a WGSL iterator the
  contact pass uses: `for each candidate b of a, in the fixed order of "How the engine differs" item 4`. A test
  entry `Sand::candidates(&self) -> Vec<Vec<u32>>` (behind `test-scenes`): each grain's candidates in visiting order.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_touching_pair_is_found_from_both_sides() {
    // 3,000 grains of a 10x mix (1 to 10 px) and 200 Rocky clumps scattered with overlaps, some asleep:
    // for every pair whose reaches overlap (brute force on the processor), b is among a's candidates and a among b's
}
#[test] fn candidates_come_in_the_same_order_every_time() {
    // build twice from the same grains: the lists are identical; and within one cell serials ascend
}
#[test] fn a_big_grain_does_not_make_every_grain_search_far() {
    // 1 px sand with one 10 px grain: the average candidate count of the small grains is under 1.5 x that of
    // 1 px sand alone (the levels keep the search small)
}
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --features test-scenes --test grid -- --test-threads=2`.
- [ ] **Step 3: Write the levels and grids.** Bins cover the field's layout; grains outside clamp to the edge bins.
  The still grids are rebuilt only when the frame's sleep pass changed any grain (a flag the sleep pass sets).
- [ ] **Step 4: Run them to pass.**
- [ ] **Step 5: Commit** — "Sand S1: grids by size level, the same order every time".

### Task 4: Contacts: the push, the sideways spring, rolling, walls

**Files:**
- Create: `src/body/shaders/contact.wgsl`
- Modify: `src/body/{mod.rs,buffers.rs}` (history buffers: `keys` and `springs`, `HISTORY` a grain, two of each)
- Test: `tests/contact.rs`

**Interfaces:**
- Consumes: Tasks 2 and 3; the field as a storage buffer of distances in pixels (row by row, `SolidField.distance`).
- Produces: `cs_contact` (one thread a grain, writes `force`), the springs written by owners, the overflow count.
  The contact law is `contact` in `dem.js`, worked out from the owner's side (item 2 and 3 above). Walls: for each
  circle, the field's distance at its middle (between nodes, as `SolidField::at`) minus its radius; below 0 is an
  overlap, the normal is the field's slope (central differences of the in-between values, half a cell apart).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_dropped_grain_bounces_as_its_bounce_says() {
    // a 10 px grain dropped 200 px onto a floor, Bounce 0.2, 0.5 and 0.8: the first rebound's speed / landing
    // speed within 0.05 of Bounce
}
#[test] fn a_grain_rests_on_a_gentle_slope_and_slides_on_a_steep_one() {
    // a Rocky 18 px clump (it can't roll) on a floor tilted 20 and 30 degrees, Grip 0.5 (tan 26.6):
    // after 2 s it has moved under 1 px on 20 and over 50 px on 30
}
#[test] fn a_round_grain_rolls_only_on_slopes_steeper_than_its_rolling_allows() {
    // a round 10 px grain, Grip 1, Rolling 0.3: on 10 degrees it stops within 1 s; on 35 degrees it rolls on
}
#[test] fn pairs_push_equal_and_opposite() {
    // 500 grains pressed together in a box with no gravity: total momentum after 60 frames equals before to
    // 1e-4 of its size, and no grain's force is NaN
}
#[test] fn nothing_passes_through_a_thin_wall() {
    // a pen wall 1.5 px thick across the screen at y = 600; 2,000 1 px grains and 20 Rocky 45 px rocks dropped
    // from y = -950: after 3 s none is below the wall
}
#[test] fn knobs_at_their_ends_stay_finite() {
    // Bounce 0.85 + Grip 0.1 + Rolling 0 pours of 1 px (mix 10) and 100 px jagged rocks into a box for 3 s:
    // every grain finite, none faster than SPEED_CAP, every grain in the box
}
#[test] fn springs_that_do_not_fit_are_counted() { /* a 40 px grain buried in 1 px sand: overflow > 0, finite */ }
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --test contact -- --test-threads=2`.
- [ ] **Step 3: Write `cs_contact`.** Per grain: zero the sums; walk candidates (Task 3); for each candidate grain
  whose reach overlaps, each circle pair that overlaps; work the pair out as its owner sees it (the sketch's lines,
  with `m_eff` from both grains, sleepers infinitely heavy); add or subtract; then wall contacts. The owner writes
  its spring under its key into the next history buffer, in the order it met them. Rolling: the sketch's
  `stop = 0.5 · wr / (iI · h)` clamped to `rolling · R* · Fn`.
- [ ] **Step 4: Run them to pass.** If the slope or rolling test needs a number moved, record it (Global
  Constraints).
- [ ] **Step 5: Commit** — "Sand S1: contacts with static friction, rolling and walls".

### Task 5: Sleeping and waking

**Files:**
- Create: `src/body/shaders/sleep.wgsl`, `src/probe.rs`, `src/scenes.rs` (first scenes)
- Test: `tests/sleep.rs`

**Interfaces:**
- Consumes: Tasks 2 to 4.
- Produces: once a frame after its last step, `cs_tops` (each column's lowest surface: `atomicMin` of the top of
  every slow grain, in 1/16 px whole numbers), `cs_sleep` (the rules of item 5), `cs_still_changed` (sets the still
  grids' rebuild flag). `Report.awake`. `probe::{column_tops, heap_slope (the sketch's slope()), still_count,
  NeckCounter (grains crossing a line, per second)}`. `scenes::{Scene, Running, heap, hourglass, steps, column,
  funnel}`: the sketch's setups scaled x 3 and moved to the world's middle (sketch `(x, y)` -> `((x - 180)·3,
  (y - 320)·3)`), with `Running::run_to(seconds)`.

- [ ] **Step 1: Write the failing tests** (8 px Beach-feel grains unless said: fast on any card)

```rust
#[test] fn a_heap_left_alone_goes_still_and_stays_still() {
    // heap: pour 6 s, stop, 5 s more: no grain faster than 1 px/s, report().awake under 2 % of alive
}
#[test] fn a_released_column_leaves_no_cliff() {
    // column: a 300 px tall block against the left wall, its right wall taken away at frame 1: after 4 s the
    // steepest 40 px stretch of the column tops is under 45 degrees
}
#[test] fn an_hourglass_drains_to_empty_at_a_steady_rate() {
    // hourglass (neck 7 sizes): every top-bulb grain is below the neck before 60 s; grains per second through the
    // neck in the last quarter within 15 % of the first quarter's
}
#[test] fn a_funnel_drains_to_empty() { /* funnel with a 6-size hole: empty within 30 s */ }
#[test] fn a_rock_dropped_on_a_still_heap_wakes_it() {
    // a still heap; a 45 px rock dropped on its side: grains near the impact wake and move (awake > 50 within 3
    // frames), the rock comes to rest, and 4 s later the heap is still again
}
#[test] fn taking_the_floor_away_wakes_what_it_held() {
    // a sleeping column on a floor; the floor taken away (a new field): every grain falls; none stays above its
    // old height after 1 s
}
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --features test-scenes --test sleep -- --test-threads=2`.
- [ ] **Step 3: Write the sleep passes** and `Sand::set_field(&mut self, field: &SolidField)` (a new course: every
  grain wakes). "Below its middle" means the contact's normal points down by more than 0.08 (the sketch's
  `held`).
- [ ] **Step 4: Run them to pass.**
- [ ] **Step 5: Commit** — "Sand S1: grains sleep from the floor up and wake when disturbed".

### Task 6: Spouts, fills, colour levels and the grain limit

**Files:**
- Create: `src/pour.rs`, `src/body/shaders/born.wgsl` (the check)
- Modify: `src/body/mod.rs` (`set_spouts`, `fill`, a test-only `set_most_grains`)
- Test: `tests/pours.rs`

**Interfaces:**
- Consumes: Tasks 2 to 5.
- Produces: `Spout`, `Fill`, `pour::candidates(spouts, kinds, shapes, frame, owed: &mut [f32]) -> Vec<Grain>`
  (the band behind each spout's mouth: `speed/60 + size` long, `width` wide, filled by dart throwing with the
  hash; never two candidates overlapping; the frame's area owed carried, at most 4 frames' worth, as the sketch);
  `cs_born` drops candidates overlapping a grain or a solid by more than 2 % of the smaller size and counts them
  (`Report.dropped`); `pour::pack(fill, kind, shapes) -> Vec<Grain>` (rows of the mix's largest size, jittered,
  sizes picked, inside the outline less half a size, up to `fullness` of its height); levels: a spout's grain gets
  `level + drift · t` (wrapping at 65,536), a fill's `level + bands · height / 100`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_spout_pours_its_rate() { /* free fall, rate 20,000 px²/s: born area over 3 s within 5 % */ }
#[test] fn born_grains_never_overlap() { /* the first frame after each birth: no pair overlaps by over 2 % */ }
#[test] fn a_buried_spout_stops_pouring_and_nothing_explodes() {
    // a spout 60 px above the floor: after the heap reaches it, born area per second falls under 10 % of the rate,
    // the fastest grain stays under 1,000 px/s, nothing overlaps by over 2 %
}
#[test] fn a_fill_is_settled_and_still_at_frame_zero() {
    // a fill of the hourglass's top bulb: at frames() == 0 nothing is faster than 2 px/s; the outline is gone at
    // frame 1 (grains start through the neck)
}
#[test] fn a_fill_crossing_rock_leaves_the_rock_empty() { /* no grain's middle inside a solid at frame 0 */ }
#[test] fn colour_levels_drift_and_band() {
    // spout drift 2 levels a second: a grain born at 3 s has level 6 (+-1); a fill with bands 4: grains 100 px
    // apart in height are 4 levels apart (+-1)
}
#[test] fn the_grain_limit_stops_the_spouts() {
    // set_most_grains(5,000): pour on: count() stops at 5,000, report().full, no panic, frames go on;
    // state() when full -> from_state -> 60 frames: identical to the body that went on (Task 7's state; write this
    // assertion when Task 7 lands)
}
```

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --features test-scenes --test pours -- --test-threads=2`.
- [ ] **Step 3: Write the pours and fills.** Settling a fill (item 8): the outline is added to the field as a hollow
  polygon for the settle only; the settle runs whole frames without counting them.
- [ ] **Step 4: Run them to pass.**
- [ ] **Step 5: Commit** — "Sand S1: spouts, fills, colour levels and the grain limit".

### Task 7: The clock, restart points and repeating

**Files:**
- Create: `src/body/state.rs`
- Modify: `src/body/mod.rs` (`frame_scaled`, `state`, `from_state`)
- Test: `tests/repeat.rs`

**Interfaces:**
- Consumes: Tasks 2 to 6.
- Produces: `SandState` (every grain buffer, both history buffers, the frame count, the spouts' owed areas and
  times, the kinds, the report ring's pending frames), `Sand::state`, `Sand::from_state`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_run_repeats_to_the_bit() { /* steps scene, 4 s, twice: read() identical, bit for bit */ }
#[test] fn a_run_resumed_from_a_restart_point_matches_one_run() {
    // steps scene: state() at 2 s, from_state, run to 4 s: identical to the run that went straight to 4 s
}
#[test] fn slow_motion_frames_add_up() {
    // a body whose steps_per_frame is a multiple of 4: four frame_scaled(0.25) == one frame(), bit for bit
}
```

- [ ] **Step 2: Run them to see them fail**, **Step 3: write the state**, **Step 4: run them to pass.** A failure of
  the first test means a sum isn't in a fixed order: find it (Water's C1 notes list the usual causes), never loosen
  the test.
- [ ] **Step 5: Commit** — "Sand S1: restart points; a run repeats to the bit".

### Task 8: Takes on disk

**Files:**
- Create: `src/take/{mod.rs,codec.rs,point.rs}`, `src/body/shaders/move.wgsl` addition `cs_moved`
- Test: `tests/take.rs`

**Interfaces:**
- Consumes: Tasks 2 to 7; `bpe_water::take::chunk::{ChunkWriter, Chunk}` for the chunk files.
- Produces: the take as in the spec's section 3: a chunk file a scene second, each starting with a **key moment**
  (every living grain's pose) followed by 59 **change moments** (only grains whose quantized pose changed since the
  last kept one, by serial, delta-coded). Poses quantized: place in 1/16 px (1/8 px when the course is over 4,096 px
  tall or wide), angle in 1/65,536 of a turn. Born grains' looks (size as f32, kind, shape, level) are kept in the
  moment they are born; the gone are listed by serial. `cs_moved` compares each grain's quantized pose with the last
  kept one and packs the serials that changed (a running count by workgroup, so the list comes out in serial
  order). Restart points every 120 frames (`point.rs`, the `SandState` lz4-compressed). `engine_print()` hashes the
  shader source, the sources print, `TAKE_FORMAT` and an `ENGINE_VERSION` of 1.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_take_plays_back_what_was_made() {
    // steps scene 3 s into a take: every moment's poses equal the body's quantized poses at that frame
}
#[test] fn any_moment_can_be_read_first() { /* moment(150) read fresh equals moment(150) read in order */ }
#[test] fn a_still_heap_costs_almost_nothing() {
    // heap still after a pour: a change moment of the still heap is under 1 % of its key moment's bytes
}
#[test] fn a_restart_point_from_the_take_plays_on_the_same() {
    // TakeReader::point(120) -> from_state -> frame to 180 == the take's moment 180
}
#[test] fn a_take_of_another_engine_is_refused() { /* a changed print in the head: open() errors */ }
```

- [ ] **Step 2: Run them to see them fail**, **Step 3: write the take**, **Step 4: run them to pass.** Print each
  test's bytes a second of scene into its output (for "As built").
- [ ] **Step 5: Commit** — "Sand S1: takes on disk, only the grains that moved".

### Task 9: Drawing the grains

**Files:**
- Create: `src/draw/{mod.rs,palette.rs,sets.rs}`, `src/draw/shaders/grains.wgsl`
- Test: `tests/draw.rs`, `tests/draw_pinned.rs`, `tests/golden-sand-draw.txt`, `tests/look.rs` (ignored)
- Modify: `.github/workflows/gpu-pictures.yml` (bless and check `cargo test -p bpe-sand --test draw_pinned`;
  add `crates/bpe-sand/tests/golden-sand-draw.txt` to its file list)

**Interfaces:**
- Consumes: `GrainBuffers` (Task 2), `TakeMoment` (Task 8), `bpe_water::draw::View`.
- Produces: `SandDrawGpu`, `SandDraw`, `SandLook`, `KindLook`, `Palette`; `palette::colour(palette, level, serial)
  -> [f32; 3]` (the sketch's tables, 64 levels; Natural: sand tones under 10 px, stone tones above, chosen by
  serial). A moment is drawn by uploading it into buffers laid out as the body's, so both go through one path.

How it draws (the spec's section 4, the sketch's `drawGrains`):
- The back colour, then the solids (the field's distance between nodes, a 1-pixel smoothed edge, `look.solid`).
- **Round grains** as quads, in serial order: when the grain is at least 1 px across on the picture, coverage
  `clamp(r_px + 0.5 - d, 0, 1)`; smaller, a quad 1 px across with coverage equal to the grain's area in pixels, so a
  tiny grain adds its true share of colour and never flickers on or off as it moves. Shade as a lit ball from the
  upper left (the sketch's light), per-grain tone ±8 % from the serial.
- **Rocks** as their hull (a fan of triangles) in a darker body, then the face (the sketch's shrink and shift
  toward the light) lighter, both 4x multisampled.

- [ ] **Step 1: Write the failing tests** (270 x 480 = `View::screen(0.25)` unless said)

```rust
#[test] fn fine_grains_keep_their_area() {
    // 20,000 1 px white grains laid by hand on black at View::screen(1.0) over a 200 x 200 patch:
    // the sum of brightness / 255 is within 5 % of their total area
}
#[test] fn moving_a_fine_heap_by_part_of_a_pixel_doesnt_flicker() {
    // the same patch shifted by 0.0, 0.25, 0.5 and 0.75 px: total brightness within 1 % between them
}
#[test] fn a_still_body_draws_the_same_twice() { /* two draws of one body: identical bytes */ }
#[test] fn a_rock_covers_its_hull_and_no_more() {
    // one 45 px rock at scale 1: drawn pixels within its hull + 1 px, covering at least 95 % of it
}
#[test] fn palettes_band_by_level() { /* Rainbow grains at levels 0, 16, 32: their colours are the table's */ }
#[test] fn a_moment_draws_as_the_body_does() { /* take moment vs live body at the same frame: identical bytes */ }
```

`draw_pinned.rs` follows `bpe-water/tests/plain_pinned.rs`: `sets::grains()` (rows of 1, 2, 3, 5, 18 and 45 px
grains in each palette, laid by hand, no physics) drawn at 270 x 480, 10 x 10 tile averages in
`golden-sand-draw.txt` with `bpe_gfx::card_golden`, made on the owner's card through the "Refresh GPU pictures"
workflow on the branch (never blessed in the container).

`look.rs` (ignored, release): `LOOK_OUT=<folder> cargo test --release -p bpe-sand --features test-scenes --test
look -- --ignored --nocapture`. Heap at Extremely fine, Beach sand, Gravel and Rocky, a Rainbow-drift heap and the
hourglass at Fine sand, each played 6 s, drawn at 1080 x 1920: the full PNG, its four 1:1 quarter crops, and two
frames a frame apart of the still heap with their difference picture; a contact sheet of all. (The same scenes go
into `bpe-kit`'s `full_size_look.rs` in S2.)

- [ ] **Step 2: Run them to see them fail** — `cargo test -p bpe-sand --features test-scenes --test draw -- --test-threads=2`.
- [ ] **Step 3: Write the drawing.** Port the palettes' stops from `page3.src.html`.
- [ ] **Step 4: Run them to pass**, then the look test; open every picture and crop. Look for: fine sand that reads
  as noise, shimmer between the two still frames, jagged rock edges, a bright or dark rim round grains, banding in
  the shading. Fix before going on.
- [ ] **Step 5: Commit** — "Sand S1: grains drawn as lit stones, fine sand that keeps still".

### Task 10: Behaviour at scale

**Files:**
- Test: `tests/behaviour.rs`
- Modify: `src/scenes.rs` (sizes and boxes scaled for test speed)

**Interfaces:**
- Consumes: everything above. Reference slopes from the sketch, measured with `measure-slope.js` (pour 10 s, stop,
  3 s more, seeds 3 and 7), in the hand-over's table (`/mnt/project-files/ballphysics/sand-mode/s1-handover.md`):
  Beach knobs at the sketch's 6.1 px read about 27°. Rocks are measured with their knobs at the sketch's 9.5 px (its
  size 0.5), because a heap of 23 px rocks in the sketch's 360 px box is too few grains across to have a slope.
  Measure any other you need the same way, with 6 seeds.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn heaps_stand_at_the_sketchs_slopes() {
    // the sketch's heap x 3 (its box, spout and pour), same knobs, sizes x 3: Beach at 18.4 px, Beach and Rocky
    // knobs at 28.4 px: the mean rested slope of 4 seeds (probe::heap_slope) within 4 degrees of the hand-over's
    // 6-seed mean (a heap this small reads a few degrees differently from seed to seed)
}
#[test] fn the_same_knobs_stand_alike_at_any_size() {
    // Beach knobs at 4, 8 and 16 px in a box scaled with them: slopes within 4 degrees of each other
}
#[test] fn a_mixed_pour_sends_big_grains_to_the_foot() {
    // mix 4.8 heap: the mean size in the outer quarter of each side's foot is 15 % over the mean in the top quarter
}
#[test] fn rocks_lock_steeper_than_round_sand() {
    /* Rocky knobs and Beach knobs both at 28.4 px, 4 seeds each: Rocky's mean rested slope is at least 3 degrees
       over Beach's (the sketch reads about 6 more) */ }
```

- [ ] **Step 2: Run them**; **Step 3**: if a slope misses, check the contact law against `dem.js` line by line before
  touching any number; **Step 4: run them to pass.**
- [ ] **Step 5: Commit** — "Sand S1: heaps, mixes and rocks behave as the sketch".

### Task 11: Measuring on the owner's card, and the clips

**Files:**
- Create: `tests/shots.rs` (ignored), `.github/workflows/sand-card.yml`
- Modify: `.github/scripts/affected.py` (`"sand": flag(code and "bpe-sand" in packages)`), `.github/workflows/ci.yml`
  (the card job: a step "Sand speed on the owner's card", `continue-on-error`, when `sand` is true, running `pace`
  and putting its `sand pace:` lines in the job summary, as "Army speed on the owner's PC" does)

**Interfaces:**
- Consumes: everything above.
- Produces: `shots::pace` (for 1, 2, 4, 10, 30 and 90 px Beach-knob sand in heap, hourglass and steps, 4 s of scene
  or 90 s of wall time each, whichever first: one line `sand pace: <setup> <size> px grains <n> awake <n> steps
  <n> ms/frame <x> s/scene-second <x> take KB/s <x>`), and `shots::clips` (heap, hourglass and steps at Fine sand,
  Beach sand and Rocky, plus a heap of Extremely fine sand if its pace is under 60 s a scene second: 8 s each, frames
  at 540 x 960, encoded to mp4 by the ffmpeg named in `SAND_FFMPEG`, frames deleted after).
- `sand-card.yml`: `workflow_dispatch` (inputs `branch`, `what`: `pace` or `clips`), `runs-on: [self-hosted,
  Windows, bpe-gpu]`, fetches a pinned, dated static ffmpeg build into the job's temp folder for `clips`, runs
  `cargo test --release -p bpe-sand --features test-scenes --test shots -- --ignored --nocapture --test-threads=1
  <what>` with `SAND_OUT` in the job's temp folder, and uploads `SAND_OUT` as an artifact (mp4s and the pace table,
  pinned `actions/upload-artifact` version).

- [ ] **Step 1:** Write `shots.rs` and run `pace` at 10 and 30 px in the container to check it prints.
- [ ] **Step 2:** Push the branch once (the pull request's first push, as a draft), start `sand-card.yml` with `pace`,
  then `clips`; fetch the artifacts (`gh api .../actions/runs/<id>/artifacts`, then the zip). If the network refuses
  the download, read `read_documentation` (environment.network) and tell the coordinator; the artifact keeps 7 days.
- [ ] **Step 3:** Put the pace table in `docs/notes/sand.md` and the clips in
  `/mnt/project-files/ballphysics/sand-mode/clips/`.
- [ ] **Step 4: Commit** — "Sand S1: measuring and clips on the owner's card".

### Task 12: Notes, the review and the hand-over

**Files:**
- Create: `docs/notes/sand.md` (what the engine is, the numbers as built, the passes, the take, the drawing, the pace
  table, what S2 needs), `/mnt/project-files/ballphysics/sand-mode/s1-handover.md`
- Modify: `CLAUDE.md` (one area index line, one crate map line), this plan ("As built and measured" at the end)

- [ ] **Step 1:** `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`; this plan's tests.
- [ ] **Step 2:** One review of the whole branch (superpowers:requesting-code-review). Fix what it finds.
- [ ] **Step 3:** Mark the pull request ready; start "Refresh GPU pictures" on the branch for `golden-sand-draw.txt`;
  check its commit's diff. Merge when every check is green (one merge for the part).
- [ ] **Step 4:** Report to Aedan in plain words: the clips (attached), how fast each size is made on his card in
  one short table, and **the decision point**: if 1 px sand takes far longer to make than Water's final (about 10 s
  of work a scene second), say so with the levers (finest size 1.5 or 2 px, fewer grains, a softer contact) and ask
  him to choose before S2 starts.

## As built and measured

Built as planned in `crates/bpe-sand` (no editor changes); `docs/notes/sand.md` has the engine as built. Where the
build moved from this plan (each with its reason in the executor's ledger, `.superpowers/sdd/s1-engine/progress.md`):

- **Grids**: bins hashed from (level, cell) into one table sized from the grains (`Levels.used` instead of per-level
  bin ranges); cell = 4.5 x the level's smallest reach x 2^L. Indirect workgroup counts in their own small buffer.
- **Sleeping**: held = a contact pointing down more than 0.3 of its length (the sketch's), with a grain or a wall;
  a grain also may not sleep while any awake grain anywhere under it in its column or the next either side is faster
  than its sleep speed (each column keeps its lowest such grain), so an arch over a neck can't freeze in a pause of
  the flow. Touches, sleeping and the still grid run once a whole frame of steps; the still grid is also made before
  the steps when sleepers changed outside the frames (restart points, a bigger table).
- **Rolling resistance** stops at most min(1/2, 1/N) of a pair's roll in a step (N the grain's contacts the step
  before): half each overshoots with four or more contacts and buried grains rattled for ever.
  It also takes away the turn the contact's own push and spring give the pair in the step (found on the owner's
  card: taking only a share of the roll let a round grain on a gentle slope creep at 0.7 to 1 px/s for ever).
- **Walls**: the move pass puts any circle whose middle went inside a solid back on the face and takes away its speed
  into it (a 1 px grain under a falling rock was driven through a 1.5 px wall).
- **Spouts**: a mouth pours at most what its width and speed pack (the sketch's cap); each grain is born as if it
  left the mouth a moment before the frame, at the place and speed that fall gives it (one even stream; born all at
  the frame's start, the stream showed as a ladder of each frame's batch), traced against the solids so it is never
  born past or in a wall its fall meets; a grain with no room keeps its size and shape until it is born (fresh picks
  poured a mixed spout's small grains, about 40 % under its mix). Every candidate goes to the card, which places
  them up to the most grains (a cut on the processor hung on how late the reports came back).
- **Files**: broken moments and restart points are refused, never a panic; a take's restart point past its end is
  refused (the final review's findings).
- **Fills** pack nesting rows at the kind's true sizes, are topped up after settling, and their colour levels are set
  again by each grain's settled height.
- **Takes**: a round grain's turning alone is not a change.
- **Clips and measuring**: `sand-card.yml` also starts from a pull request's label (`sand-card-pace`, `-clips`,
  `-look`, `-finest`, `-long-pour`), as a workflow only Actions can start must be on main first (never for a fork's
  pull request); `look` runs the full-size look check there too.
- **Sizes alike** is checked at the spec's 2, 4 and 10 px (this plan said 4, 8 and 16).

Tests whose numbers moved (old, new, why): heap awake share 2 % → 30 % (a heap of ~1,100 8 px grains has about three
layers in the surface band the spec keeps awake); "still" 1 → 3 px/s (top-layer creep of ~1.3 px/s); heap still
3 / 5 s → 6 / 8 s after the pour stops (its foot's last slide came 5 s after); deep awake grains 0 → 2 % (wedged on
near-level contacts, the sketch's held rule); pour counts 500 → 300 grains and 120 → 300 frames, repeat 1,000 → 500
grains (the mouth cap); still heap change moment 1 % → 2 % of its key (measured 1.4 %); the mixed pour 1.15 for one
seed → a mean over four seeds over 1 (the spec's "more big grains at the foot"; the sketch itself reads 0.99 to 1.16
over six seeds, mean 1.08; here 1.05 on the software card, 1.02 on the owner's), then measured on a heap of 9.2 px
grains (after the rolling fix the 18.4 px heap read 0.96; the 9.2 px heap 1.09); "still" then 3 → 6 px/s, a tenth of
a pixel a frame (a surface grain crept at 3.7 px/s on the owner's card); the column before release 280 → 270 px
(packed rows settle a few percent, 277 px on the owner's card); the sketch's slopes from the hand-over's six-seed
means to fourteen-seed means (the six read a few degrees high: 27.3 → 25.9, 24.2 → 22.6, 30.4 → 29.6).

Measured (Task 10, Beach knobs unless said, four seeds each, against the sketch): Beach 18.4 px 22.4 degrees (the sketch 25.9), Beach 28.4 px 21.5
(22.6), Rocky 28.4 px 30.3 (29.6); Beach knobs at 2, 4 and 10 px 29.8, 28.6 and 27.9 (two seeds a size; four seeds a
size pass within 5 degrees on the owner's card); a mixed heap of 9.2 px grains 1.09 times bigger at the foot. On the
software card; the 28.4 px slopes and the sizes before the rolling fix, the rest after it; the owner's card runs them
all in CI.

Speed on the owner's card (Task 11): the table in `docs/notes/sand.md`. 1 px Beach sand costs about 8 s of work a
scene second in a heap and in the steps, about 18 s in a full hourglass of 214,000 grains; 2 px about 4 to 5 s.
