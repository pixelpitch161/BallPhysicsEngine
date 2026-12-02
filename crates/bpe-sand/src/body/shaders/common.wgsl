// Sand: every grain a hard stone (docs/superpowers/specs/2026-12-02-sand-mode-design.md, section 2;
// the sketch's dem.js). World units: pixels, y down.
//
// One step: the awake list's length is settled (`cs_args`); the awake grains are binned into the
// moving grid (`cs_count_m`, `cs_sum_*_m`, `cs_scatter_m`, `cs_order_m`: by bin, within a bin by
// serial); each awake grain gathers the forces of its contacts in a fixed order (`cs_contact`)
// and moves (`cs_move`). Once a frame: the grains' touches and the columns' tops (`cs_touch`),
// sleeping and waking and the next awake list (`cs_sleep`), the still grid of the sleepers
// (`cs_still_args`, `cs_count_s`, ...), the report. Grains keep their place: a grain's serial is
// its index in `grains`.

struct Grain {
    // x, y, angle, size
    pose: vec4<f32>,
    // vx, vy, spin, 0
    vel: vec4<f32>,
    // kind | shape << 8 | colour level << 16; flags (ALIVE, ASLEEP, slow frames << 8); grid level; spare
    info: vec4<u32>,
};

struct Kind {
    // grip, rolling, rolling of its grains under ROUND_BELOW, damping ratio
    a: vec4<f32>,
};

struct Fr {
    // grains handed to the card (an upper bound of the count), the moving table's bins, the still
    // table's bins, the levels in use (bit L)
    n: vec4<u32>,
    // dt, gravity x, gravity y, the speed cap
    time: vec4<f32>,
    // stiffness, sideways stiffness, the sideways damping's share of the push's, the sleep speed's
    // share of sqrt(size)
    k: vec4<f32>,
    // the layout's origin x and y, its cell, the column width
    lay: vec4<f32>,
    // the layout's columns and rows of nodes, the columns of tops, the most grains
    lsz: vec4<u32>,
    // the smallest reach, the round-below size, the column origin x, 0
    misc: vec4<f32>,
    // each level's cell (levels 0 to 4)
    cell: array<vec4<f32>, 2>,
    // in `grid`: the moving table's starts, its scattered serials, its sorted serials, its blocks
    gm: vec4<u32>,
    // the still table's starts, scattered, sorted, blocks
    gs: vec4<u32>,
    // in `grid`: the awake list; in `atoms`: the wake flags, the moving counts, the still counts
    sec: vec4<u32>,
    // in `atoms`: the columns' tops; the births this frame; 0; 0
    sec2: vec4<u32>,
    kinds: array<Kind, 8>,
};

@group(0) @binding(0) var<uniform> fr: Fr;
@group(0) @binding(1) var<storage, read_write> grains: array<Grain>;
// fx, fy, torque, touch bits (the frame's end)
@group(0) @binding(2) var<storage, read_write> force: array<vec4<f32>>;
// each kind's 33 shapes' heads (area, inertia, reach, first circle | count << 16), then circles (x, y, r, 0)
@group(0) @binding(3) var<storage, read> shapes: array<vec4<f32>>;
// the sideways springs: HISTORY a grain, (key + 1, spring bits); 0 empty. Last step's, and this step's.
@group(0) @binding(4) var<storage, read> hp: array<vec2<u32>>;
@group(0) @binding(5) var<storage, read_write> hn: array<vec2<u32>>;
// the solid field's distances (pixels), row by row
@group(0) @binding(6) var<storage, read> field: array<f32>;
@group(0) @binding(7) var<storage, read_write> grid: array<u32>;
@group(0) @binding(8) var<storage, read_write> atoms: array<atomic<u32>>;
// this frame's birth candidates (info.w: 1 when it may be born)
@group(0) @binding(9) var<storage, read_write> births: array<Grain>;
// the workgroups of the passes the card sizes itself (`A_ARGS`, `A_S*`): bound only where they are
// written, as a dispatch may not read its own workgroups from a buffer it binds
@group(0) @binding(11) var<storage, read_write> args: array<u32>;

const ALIVE: u32 = 1u;
const ASLEEP: u32 = 2u;
const NONE: u32 = 0xffffffffu;
const HISTORY: u32 = 8u;
const KIND_SHAPES: u32 = 33u;
const HEADS: u32 = 264u;
const WALL: u32 = 0xffffffu;

// The workgroups' words in `args`.
const A_ARGS: u32 = 0u;
// The atoms' head.
const A_N: u32 = 3u;
const A_NEXT: u32 = 4u;
const A_COUNT: u32 = 5u;
const A_LEFT: u32 = 6u;
const A_DROPPED: u32 = 7u;
const A_OVERFLOW: u32 = 8u;
const A_FASTEST: u32 = 9u;
const A_FULL: u32 = 10u;
const A_CHANGED: u32 = 11u;
const A_AWAKE: u32 = 12u;
const A_ALIVE: u32 = 13u;
const A_BORN: u32 = 14u;
const A_SARGS: u32 = 16u;
const A_SBLK: u32 = 20u;
const A_SONE: u32 = 24u;
const A_SBINS: u32 = 28u;

// Touch bits (force.w at the frame's end): held from below by a wall or a sleeper; resting on an
// awake grain; resting on an awake grain that isn't slow.
const HELD: u32 = 1u;
const ON_AWAKE: u32 = 2u;
const ON_FAST: u32 = 4u;

const WG: u32 = 64u;
const BLOCK: u32 = 512u;

fn alive(g: Grain) -> bool {
    return (g.info.y & ALIVE) != 0u;
}

fn asleep(g: Grain) -> bool {
    return (g.info.y & ASLEEP) != 0u;
}

fn kind_of(g: Grain) -> u32 {
    return g.info.x & 7u;
}

// A grain's shape's head: area, inertia, reach (unit size), first circle | count << 16.
fn head_of(g: Grain) -> vec4<f32> {
    var s = (g.info.x >> 8u) & 255u;
    if g.pose.w < fr.misc.y || s >= KIND_SHAPES {
        s = 32u;
    }
    return shapes[kind_of(g) * KIND_SHAPES + s];
}

fn circles_of(h: vec4<f32>) -> vec2<u32> {
    let b = bitcast<u32>(h.w);
    return vec2<u32>(b & 0xffffu, b >> 16u);
}

fn mass_of(g: Grain, h: vec4<f32>) -> f32 {
    return h.x * g.pose.w * g.pose.w;
}

fn inertia_of(g: Grain, h: vec4<f32>) -> f32 {
    let s2 = g.pose.w * g.pose.w;
    return h.y * s2 * s2;
}

fn reach_of(g: Grain, h: vec4<f32>) -> f32 {
    return h.z * g.pose.w;
}

// Circle `k` of grain `g` (shape head `h`): its middle in the world and its radius.
fn circle_at(g: Grain, h: vec4<f32>, k: u32) -> vec3<f32> {
    let c = shapes[HEADS + circles_of(h).x + k];
    let s = g.pose.w;
    if c.x == 0.0 && c.y == 0.0 {
        return vec3<f32>(g.pose.xy, c.z * s);
    }
    let cs = cos(g.pose.z);
    let sn = sin(g.pose.z);
    let l = c.xy * s;
    return vec3<f32>(g.pose.x + cs * l.x - sn * l.y, g.pose.y + sn * l.x + cs * l.y, c.z * s);
}

// A grain's rolling resistance (its kind's, or its kind's for small round grains).
fn rolling_of(g: Grain) -> f32 {
    let k = fr.kinds[kind_of(g)].a;
    return select(k.y, k.z, g.pose.w < fr.misc.y);
}

fn sleep_speed(size: f32) -> f32 {
    return fr.k.w * sqrt(max(size, 0.0));
}

fn level_cell(l: u32) -> f32 {
    return fr.cell[l / 4u][l % 4u];
}

fn cell_of(p: vec2<f32>, l: u32) -> vec2<i32> {
    return vec2<i32>(floor((p - fr.lay.xy) / level_cell(l)));
}

fn bin_of(l: u32, c: vec2<i32>, mask: u32) -> u32 {
    var h = (bitcast<u32>(c.x) * 73856093u) ^ (bitcast<u32>(c.y) * 19349663u) ^ ((l + 1u) * 83492791u);
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return h & mask;
}

// ---- the solid field -------------------------------------------------------------------------

fn node(x: u32, y: u32) -> f32 {
    return field[y * fr.lsz.x + x];
}

// The distance (pixels) at world point `p`, between the nodes round it (as `SolidField::at`).
fn field_at(p: vec2<f32>) -> f32 {
    let top = vec2<f32>(f32(fr.lsz.x) - 1.001, f32(fr.lsz.y) - 1.001);
    let g = clamp((p - fr.lay.xy) / fr.lay.z, vec2<f32>(0.0), top);
    let x = u32(floor(g.x));
    let y = u32(floor(g.y));
    let f = g - vec2<f32>(f32(x), f32(y));
    let a = node(x, y) + (node(x + 1u, y) - node(x, y)) * f.x;
    let b = node(x, y + 1u) + (node(x + 1u, y + 1u) - node(x, y + 1u)) * f.x;
    return a + (b - a) * f.y;
}

// The field's slope at `p` (central differences half a cell apart): it points away from the solid.
fn field_slope(p: vec2<f32>) -> vec2<f32> {
    let h = 0.5 * fr.lay.z;
    let gx = field_at(p + vec2<f32>(h, 0.0)) - field_at(p - vec2<f32>(h, 0.0));
    let gy = field_at(p + vec2<f32>(0.0, h)) - field_at(p - vec2<f32>(0.0, h));
    return vec2<f32>(gx, gy) / (2.0 * h);
}

// ---- walking a grain's neighbours ----------------------------------------------------------------
//
// In a fixed order: levels 0 to 4 (those in use), the still grid then the moving grid, cells in
// rows, within a cell by serial. For the grain's own level and coarser ones the 3 x 3 cells round
// it; for finer ones every cell within its reach and half a cell. Bins are hashed, so an entry is
// taken only when its level and cell are the ones visited.

struct Walk {
    me: u32,
    p: vec2<f32>,
    reach: f32,
    own: u32,
    lvl: u32,
    g: u32,
    lo: vec2<i32>,
    hi: vec2<i32>,
    c: vec2<i32>,
    t: u32,
    e: u32,
    on: bool,
};

fn walk_start(me: u32, p: vec2<f32>, reach: f32, own: u32) -> Walk {
    return Walk(me, p, reach, own, 0u, 0u, vec2<i32>(0), vec2<i32>(0), vec2<i32>(0), 0u, 0u, false);
}

fn grid_bins(g: u32) -> u32 {
    return select(fr.n.y, fr.n.z, g == 0u);
}

fn grid_start(g: u32, b: u32) -> u32 {
    if g == 0u {
        return grid[fr.gs.x + b];
    }
    return grid[fr.gm.x + b];
}

fn grid_sorted(g: u32, t: u32) -> u32 {
    if g == 0u {
        return grid[fr.gs.z + t];
    }
    return grid[fr.gm.z + t];
}

fn walk_cell(w: ptr<function, Walk>) {
    let b = bin_of((*w).lvl, (*w).c, grid_bins((*w).g) - 1u);
    (*w).t = grid_start((*w).g, b);
    (*w).e = grid_start((*w).g, b + 1u);
}

fn walk_level(w: ptr<function, Walk>) -> bool {
    loop {
        if (*w).lvl >= 5u {
            return false;
        }
        if (fr.n.w & (1u << (*w).lvl)) != 0u {
            break;
        }
        (*w).lvl = (*w).lvl + 1u;
    }
    let cell = level_cell((*w).lvl);
    if (*w).lvl >= (*w).own {
        let c = cell_of((*w).p, (*w).lvl);
        (*w).lo = c - vec2<i32>(1);
        (*w).hi = c + vec2<i32>(1);
    } else {
        let r = (*w).reach + 0.5 * cell;
        (*w).lo = vec2<i32>(floor(((*w).p - vec2<f32>(r) - fr.lay.xy) / cell));
        (*w).hi = vec2<i32>(floor(((*w).p + vec2<f32>(r) - fr.lay.xy) / cell));
    }
    (*w).g = 0u;
    (*w).c = (*w).lo;
    (*w).on = true;
    walk_cell(w);
    return true;
}

fn walk_advance(w: ptr<function, Walk>) -> bool {
    if (*w).on {
        (*w).c.x = (*w).c.x + 1;
        if (*w).c.x > (*w).hi.x {
            (*w).c.x = (*w).lo.x;
            (*w).c.y = (*w).c.y + 1;
        }
        if (*w).c.y <= (*w).hi.y {
            walk_cell(w);
            return true;
        }
        if (*w).g == 0u {
            (*w).g = 1u;
            (*w).c = (*w).lo;
            walk_cell(w);
            return true;
        }
        (*w).lvl = (*w).lvl + 1u;
        (*w).on = false;
    }
    return walk_level(w);
}

// The next neighbour's serial, or NONE when every one has been seen.
fn walk_next(w: ptr<function, Walk>) -> u32 {
    loop {
        if (*w).on && (*w).t < (*w).e {
            let j = grid_sorted((*w).g, (*w).t);
            (*w).t = (*w).t + 1u;
            if j == (*w).me {
                continue;
            }
            let gj = grains[j];
            if !alive(gj) || gj.info.z != (*w).lvl {
                continue;
            }
            // (A sleeper woken since the still grid was made is in the moving grid now.)
            if (*w).g == 0u && !asleep(gj) {
                continue;
            }
            if any(cell_of(gj.pose.xy, (*w).lvl) != (*w).c) {
                continue;
            }
            return j;
        }
        if !walk_advance(w) {
            return NONE;
        }
    }
    return NONE;
}

fn list_at(t: u32) -> u32 {
    return grid[fr.sec.x + t];
}

fn append(i: u32) {
    let s = atomicAdd(&atoms[A_NEXT], 1u);
    grid[fr.sec.x + s] = i;
}
