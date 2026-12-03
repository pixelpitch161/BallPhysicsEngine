// The frame's tables (matching `pack.rs` field for field).

struct Params {
    width: u32, height: u32, view_x: f32, view_y: f32,
    pixel: f32, half_w: f32, half_h: f32, haze_vis: f32,
    haze_thin: f32, n_pieces: u32, n_lights: u32, n_nodes: u32,
    max_events: u32, scatter_budget: u32, colour_split: f32, k_scale: f32,
    wall_kind: vec4<u32>,
    wall_albedo: vec4<f32>,
    wall_glow: vec4<f32>,
    mode: u32, nearest: u32, samples: u32, slices: u32,
    paths_per_root: u32, scatter_samples: u32, pass_seed: u32, root_offset: u32,
    total_roots: u32, n_rays: u32, ray_offset: u32, n_records: u32,
    record_cap: u32, spill_cap: u32, batch_roots: u32, pose_base: u32,
    options: u32, pad4: u32, pad5: u32, pad6: u32,
}

struct Piece {
    seg_first: u32, seg_count: u32, pose_first: u32, pose_count: u32,
    material: u32, closed: u32, acting: u32, see_through: u32,
    rough: f32, edge_catch: f32, pad0: u32, pad1: u32,
}

struct Seg { kind: u32, p0: f32, p1: f32, p2: f32, p3: f32, p4: f32, pad0: u32, pad1: u32 }

struct Node { lo: vec2<f32>, hi: vec2<f32>, left: i32, right: i32, pad0: u32, pad1: u32 }

struct Material {
    kind: u32, index_kind: u32, nd: f32, visibility: f32,
    b: vec4<f32>,
    c: vec4<f32>,
    density: f32, albedo: f32, glow: f32, n0: f32,
    // Where the material's tint absorption (coloured glass, every 4 nm) and its mirror reflectance (every nm) start in
    // the tables; `absorb` 0 is clear.
    gx: f32, gy: f32, absorb: u32, reflect: u32,
}

// `kind`: 0 beam, 1 laser, 2 lamp, 3 spotlight, 4 strip, 5 panel. A strip's or panel's length is its `width`; a
// spotlight's cone is `angle` either side, its edge fading over `softness` radians.
struct Light {
    kind: u32, width: f32, softness: f32, radius: f32,
    power: f32, pose_first: u32, pose_count: u32, spectrum: u32,
    discrete: u32, root_first: u32, roots: u32, slices: u32,
    rays: u32, angle: f32, fade: f32, enter: u32,
}

const MODE_STRIPS: u32 = 0u;
const MODE_LINES: u32 = 1u;
const MODE_PROBE: u32 = 2u;

const KIND_GLASS: u32 = 0u;
const KIND_GRADED: u32 = 1u;
const KIND_MIRROR: u32 = 2u;
const KIND_BLACK: u32 = 3u;
const KIND_WHITE: u32 = 4u;
const KIND_SMOKE: u32 = 5u;
const KIND_HALF: u32 = 6u;

const LIGHT_BEAM: u32 = 0u;
const LIGHT_LASER: u32 = 1u;
const LIGHT_LAMP: u32 = 2u;
const LIGHT_SPOT: u32 = 3u;
const LIGHT_STRIP: u32 = 4u;
const LIGHT_PANEL: u32 = 5u;

const TABLE_CIE: u32 = 0u;
const TABLE_SILVER: u32 = 1203u;

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> pieces: array<Piece>;
@group(0) @binding(2) var<storage, read> segs: array<Seg>;
@group(0) @binding(4) var<storage, read> nodes: array<Node>;
@group(0) @binding(5) var<storage, read> materials: array<Material>;
@group(0) @binding(6) var<storage, read> lights: array<Light>;
@group(0) @binding(7) var<storage, read> tables: array<f32>;
// The tracing pass's output: the records of light to add (`deposit.wgsl`) and after them the tasks handed on
// (`strips.wgsl`), or a test ray's events.
@group(0) @binding(8) var<storage, read_write> out_words: array<u32>;
// The tracing passes' counters (`C_*`). The relay's three dispatch numbers sit among them, so the processor can start
// each relay pass without reading anything back.
@group(0) @binding(10) var<storage, read_write> counters: array<atomic<u32>>;
// Records written.
const C_RECORDS: u32 = 0u;
// The most work one thread did in a pass (for the processor's batch sizes and the tests).
const C_MOST: u32 = 1u;
// Tasks handed on; the relay pass's window of them (first, past the last); the relay pass's number (0: the roots).
const C_SPILLS: u32 = 4u;
const C_FROM: u32 = 5u;
const C_TO: u32 = 6u;
const C_PASS: u32 = 7u;
// The next relay pass's workgroups (x, y, z), read by the card itself.
const C_GROUPS: u32 = 8u;

// `Params::options`, for the tests that compare the engine with and without a speed-up: saved strips off (every
// reflected strip is traced again from the light), handing on off (every root finishes on its own thread).
const OPT_NO_SAVED: u32 = 1u;
const OPT_NO_HAND_ON: u32 = 2u;
