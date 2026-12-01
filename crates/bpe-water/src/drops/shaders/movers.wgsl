// ---- moving parts (Water mode part 5) ------------------------------------------------------------
//
// A step in which parts move starts by laying them over the still field at the step's end
// (`cs_movers`, over the nodes the frame's moves can change): each node takes the still field's
// distance and Wetting, and each part's distance (its own grid's, read in its own frame, times its
// scale, less what it is grown by when made small: `mover_grow`) where that is nearer or the node
// is inside it; it is then the part's (its Wetting, its number in the field's third section, for the
// face's speed). The still field's distance goes in the fourth section (`rock_at`: what `keep_off`
// keeps drops out of whatever the parts do). The deep water's solids by cell are worked out again
// over those nodes and two more (`cs_deep_walls_moved`).

// Per layout node: the still field's distance (cells) and then its Wetting, as `solid`'s first two
// sections hold them.
@group(0) @binding(32) var<storage, read_write> still: array<f32>;
// Every moving part's distances (cells), in its own frame, one grid after another.
@group(0) @binding(33) var<storage, read_write> shapes: array<f32>;

// The furthest a field says (cells), as the host keeps it.
const FAR_CELLS: f32 = 64.0;
// The thinnest a wall is to the water (cells), as `drops::LEAST_WALL`.
const LEAST_WALL: f32 = 1.5;

// How much thicker part `m` is laid at `scale` (cells, each side): a part made smaller than its
// thinnest wall can be to the water is grown by what that wall lacks (`Movers::grow`).
fn mover_grow(m: Mover, scale: f32) -> f32 {
    return max(0.5 * (LEAST_WALL - bitcast<f32>(m.h.w) * scale), 0.0);
}

// Part `m`'s distance (cells, in its own frame at scale 1) at `own` (its own frame, cells);
// `FAR_CELLS` off its grid.
fn shape_at(m: Mover, own: vec2<f32>) -> f32 {
    let g = own - m.g.xy;
    let cols = m.h.x;
    let rows = m.h.y;
    if !(g.x >= 0.0 && g.y >= 0.0 && g.x <= f32(cols) - 1.0 && g.y <= f32(rows) - 1.0) {
        return FAR_CELLS;
    }
    let lo = min(vec2<u32>(floor(g)), vec2<u32>(max(cols, 2u) - 2u, max(rows, 2u) - 2u));
    let f = g - vec2<f32>(lo);
    let at = m.h.z + lo.y * cols + lo.x;
    let top = mix(shapes[at], shapes[at + 1u], f.x);
    let bottom = mix(shapes[at + cols], shapes[at + cols + 1u], f.x);
    return mix(top, bottom, f.y);
}

@compute @workgroup_size(16, 16)
fn cs_movers(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = fr.mbox.x + id.x;
    let y = fr.mbox.y + id.y;
    if x > fr.mbox.z || y > fr.mbox.w || x >= fr.grid.x || y >= fr.grid.y {
        return;
    }
    let n = fr.grid.x * fr.grid.y;
    let k = node(i32(x), i32(y));
    var d = still[k];
    var wet = still[n + k];
    var who = 0u;
    let p = vec2<f32>(f32(x), f32(y));
    for (var j = 0u; j < fr.mv.y; j = j + 1u) {
        let m = fr.movers[j];
        let pose = mover_pose(m, st.t.x);
        let scale = max(pose.w, 0.01);
        let r = p - pose.xy;
        let reach = m.g.z * scale + 1.0;
        if dot(r, r) > reach * reach {
            continue;
        }
        let c = cos(pose.z);
        let s = sin(pose.z);
        let own = shape_at(m, vec2<f32>(r.x * c + r.y * s, -r.x * s + r.y * c) / scale);
        if own >= FAR_CELLS {
            continue;
        }
        let here = own * scale - mover_grow(m, scale);
        if here < d || here < 0.0 {
            who = j + 1u;
            wet = m.g.w;
        }
        d = min(d, here);
    }
    solid[k] = clamp(d, -FAR_CELLS, FAR_CELLS);
    solid[n + k] = wet;
    solid[2u * n + k] = f32(who);
    solid[3u * n + k] = still[k];
}

// The deep water's solids by cell again where parts moved (the moved nodes and two more round
// them: a cell reads the nodes a cell past its own).
@compute @workgroup_size(16, 16)
fn cs_deep_walls_moved(@builtin(global_invocation_id) id: vec3<u32>) {
    let x0 = max(fr.mbox.x, 2u) - 2u;
    let y0 = max(fr.mbox.y, 2u) - 2u;
    let x = x0 + id.x;
    let y = y0 + id.y;
    if x > fr.mbox.z + 2u || y > fr.mbox.w + 2u || x >= fr.grid.x || y >= fr.grid.y {
        return;
    }
    // (Only the live tiles keep theirs: the others are worked out when read.)
    let k = cell_at(i32(x), i32(y));
    if k != NONE {
        wallc[k] = walls_of(i32(x), i32(y));
    }
}

// ---- the water's push on driven parts (part 5b) ---------------------------------------------------
//
// Summed over a frame as whole numbers, so the same in any order: 32 lanes (by drop or cell number,
// so threads pushing the same part seldom wait on each other), and in each lane per part `PUSH_WORDS`
// words, eight sums of two words (low and high: 64-bit whole numbers): the push across and down
// (drop masses times cells a second, over `PUSH_SCALE`), its turn about the part's centre of mass
// (that times cells, over `TURN_SCALE`), how many drops lay at its faces at the frame's end, a spare,
// and the liquid in its cup then (`push_caught`, part 5c). Emptied at each frame's start; `cs_report`
// adds the lanes into the report.
@group(0) @binding(34) var<storage, read_write> push: array<atomic<u32>>;

const PUSH_LANES: u32 = 32u;
const PUSH_WORDS: u32 = 16u;
const PUSH_SCALE: f32 = 1024.0;
const TURN_SCALE: f32 = 64.0;

// Adds `v` (rounded to a whole number) to the 64-bit sum at `at`.
fn push_add(at: u32, v: f32) {
    let n = i32(clamp(round(v), -2.0e9, 2.0e9));
    if n == 0 {
        return;
    }
    let lo = bitcast<u32>(n);
    let old = atomicAdd(&push[at], lo);
    var hi = select(0u, 0xffffffffu, n < 0);
    // (The low word carried over.)
    if old + lo < old {
        hi = hi + 1u;
    }
    if hi != 0u {
        atomicAdd(&push[at + 1u], hi);
    }
}

// Driven part `who` (its number plus 1) takes `impulse` (drop masses times cells a second) at `q`
// (grid units), into lane `lane`.
fn push_part(who: u32, lane: u32, q: vec2<f32>, impulse: vec2<f32>) {
    if who == 0u || who > fr.mv.y || !finite2(impulse) {
        return;
    }
    let m = fr.movers[who - 1u];
    let pose = mover_pose(m, st.t.x);
    let scale = max(pose.w, 0.01);
    let c = cos(pose.z);
    let s = sin(pose.z);
    let own = m.c.xy * scale;
    let r = q - (pose.xy + vec2<f32>(own.x * c - own.y * s, own.x * s + own.y * c));
    let at = ((lane % PUSH_LANES) * 64u + (who - 1u)) * PUSH_WORDS;
    push_add(at, impulse.x * PUSH_SCALE);
    push_add(at + 2u, impulse.y * PUSH_SCALE);
    push_add(at + 4u, (r.x * impulse.y - r.y * impulse.x) * TURN_SCALE);
}

// How fast (pixels a second, against its cup) a drop in a driven part's cup may move and still be
// the part's own weight (part 5c), and the least speed change a hit on the cup's face takes to push
// it: a drop falling in or splashing about is not yet held, and pushes the cup as it hits it.
const CAUGHT_SPEED: f32 = 600.0;
const CAUGHT_HIT: f32 = 600.0;

// Drop `i` of `kind` at `q` had its speed changed by `dv` (cells a second) by driven part `who`'s
// face: the part takes the opposite, times the drop's mass. (Not a gentle one in the part's cup: that
// liquid is the part's own weight while it is there, part 5c.)
fn push_drop(i: u32, who: u32, q: vec2<f32>, dv: vec2<f32>, kind: u32) {
    if who == 0u || (in_cup(who, q) && length(dv) * fr.s.x < CAUGHT_HIT) {
        return;
    }
    push_part(who, i, q, -dv / inv_mass(kind));
}

// How fast point `q` (grid units) of moving part `who` moves (grid units a second), as `solid_speed`.
fn part_speed(who: u32, q: vec2<f32>) -> vec2<f32> {
    let m = fr.movers[who - 1u];
    let pose = mover_pose(m, st.t.x);
    let r = q - pose.xy;
    let scale = max(pose.w, 0.01);
    return m.e.xy + m.e.z * vec2<f32>(-r.y, r.x) + (m.e.w / scale) * r;
}

// Whether a drop at `q` moving at `v` (grid units a second) is held in driven part `who`'s cup: in it
// and slow against it ([`CAUGHT_SPEED`]).
fn held_in_cup(who: u32, q: vec2<f32>, v: vec2<f32>) -> bool {
    return in_cup(who, q) && length(v - part_speed(who, q)) * fr.s.x < CAUGHT_SPEED;
}

// Which driven part's cup holds a drop at `q` moving at `v` (its number plus 1; 0 for none): the
// part nearest it if that one's cup holds it, else the first that does, so water in a cup still
// counts where a ledge, a spout or another part is nearer to it than the cup's own walls.
fn cup_holding(q: vec2<f32>, v: vec2<f32>) -> u32 {
    let near = driven_at(q);
    if held_in_cup(near, q, v) {
        return near;
    }
    for (var k = 1u; k <= fr.mv.y; k = k + 1u) {
        let m = fr.movers[k - 1u];
        if k != near && m.c.z >= 0.5 && m.c.w >= 0.5 && held_in_cup(k, q, v) {
            return k;
        }
    }
    return 0u;
}

// A drop at a driven part's face at the frame's end (how wet the part is to the water).
fn push_touch(who: u32, lane: u32) {
    if who == 0u || who > fr.mv.y {
        return;
    }
    push_add(((lane % PUSH_LANES) * 64u + (who - 1u)) * PUSH_WORDS + 6u, 1.0);
}

// Point `q` (grid units) in moving part `who`'s own frame (cells, at scale 1) at the step's end.
fn own_point(who: u32, q: vec2<f32>) -> vec2<f32> {
    let m = fr.movers[who - 1u];
    let pose = mover_pose(m, st.t.x);
    let scale = max(pose.w, 0.01);
    let c = cos(pose.z);
    let s = sin(pose.z);
    let d = q - pose.xy;
    return vec2<f32>(d.x * c + d.y * s, -d.x * s + d.y * c) / scale;
}

// Whether `q` (grid units) is in driven part `who`'s cup (part 5c; on its edge counts): never for a
// part that catches nothing.
fn in_cup(who: u32, q: vec2<f32>) -> bool {
    return in_cup_by(who, q, 0.0);
}

// Whether `q` (grid units) lies within `margin` cells of driven part `who`'s cup.
fn in_cup_by(who: u32, q: vec2<f32>, margin: f32) -> bool {
    if who == 0u || who > fr.mv.y || fr.movers[who - 1u].c.w < 0.5 {
        return false;
    }
    let m = fr.movers[who - 1u];
    let p = own_point(who, q);
    var corners = array<vec2<f32>, 4>(m.u.xy, m.u.zw, m.v.xy, m.v.zw);
    // (Which way round its corners go: the sign of its area.)
    var turning = 0.0;
    for (var k = 0u; k < 4u; k = k + 1u) {
        let a = corners[k];
        let b = corners[(k + 1u) % 4u];
        turning = turning + a.x * b.y - a.y * b.x;
    }
    let way = select(-1.0, 1.0, turning > 0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let a = corners[k];
        let b = corners[(k + 1u) % 4u];
        let e = b - a;
        let side = way * (e.x * (p.y - a.y) - e.y * (p.x - a.x)) / max(length(e), 1e-6);
        if side < -margin {
            return false;
        }
    }
    return true;
}

// A drop of `kind` at `q` in driven part `who`'s cup at the frame's end (part 5c): the part counts
// its weight, its place in the part's own frame and its distance squared from the frame's middle
// (words 8, 10, 12 and 14, times 64).
fn push_caught(who: u32, lane: u32, q: vec2<f32>, kind: u32) {
    let p = own_point(who, q);
    let m = 64.0 / inv_mass(kind);
    if !finite2(p) || !(m < 1e30) {
        return;
    }
    let at = ((lane % PUSH_LANES) * 64u + (who - 1u)) * PUSH_WORDS;
    push_add(at + 8u, m);
    push_add(at + 10u, m * p.x);
    push_add(at + 12u, m * p.y);
    push_add(at + 14u, m * dot(p, p));
}

// How far out of a cup (cells) a face of its part still counts as the cup's, its deep water's push
// left out as the liquid there is the part's own weight: the cells the cup's walls cut hold the cup's
// water too, and its pressure reaches their faces. (No wall is thinner than LEAST_WALL, a cell and a
// half; a cup whose walls are that thin feels no deep push on their outsides either, only its drops'.)
const CUP_FACES: f32 = 1.5;

// The deep water's pressure on the driven parts' faces: for each cell round them, the closed share of
// its left face and of its top face pushed by the pressure either side (times the liquid's weight and
// the cells' depth shares, as the drops take it), at the face's middle.
@compute @workgroup_size(16, 16)
fn cs_push_faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = fr.dbox.x + id.x;
    let y = fr.dbox.y + id.y;
    if x > fr.dbox.z || y > fr.dbox.w || x >= fr.grid.x - 1u || y >= fr.grid.y - 1u || x == 0u || y == 0u {
        return;
    }
    let xi = i32(x);
    let yi = i32(y);
    // (Where neither the cell nor the cells left of it and over it are in a live tile, the pressure is
    // 0 on all its faces: nothing to push.)
    if cell_at(xi, yi) == NONE && cell_at(xi - 1, yi) == NONE && cell_at(xi, yi - 1) == NONE {
        return;
    }
    let k = node(xi, yi);
    let walls = wallc_of(xi, yi);
    let here = face_pressure(xi, yi);
    // (The left face: from node (x, y) to (x, y + 1); its solid's part is the nearer node's.)
    let left = 1.0 - walls.x;
    let fx = f32(x);
    let fy = f32(y);
    if left > 0.0 {
        let who = face_driven(node(i32(x), i32(y)), node(i32(x), i32(y + 1u)));
        // (Not a face of a part's cup: the liquid there is its own weight, part 5c.)
        let inside = in_cup_by(who, vec2<f32>(fx, fy + 0.5), CUP_FACES);
        if who != 0u && !inside {
            let f = (face_pressure(xi - 1, yi) - here) * left * 4.0;
            push_part(who, k, vec2<f32>(f32(x), f32(y) + 0.5), vec2<f32>(f, 0.0));
        }
    }
    let top = 1.0 - walls.y;
    if top > 0.0 {
        let who = face_driven(node(i32(x), i32(y)), node(i32(x + 1u), i32(y)));
        let inside = in_cup_by(who, vec2<f32>(fx + 0.5, fy), CUP_FACES);
        if who != 0u && !inside {
            let f = (face_pressure(xi, yi - 1) - here) * top * 4.0;
            push_part(who, k, vec2<f32>(f32(x) + 0.5, f32(y)), vec2<f32>(0.0, f));
        }
    }
}

// Cell (x, y)'s pressure as its drops feel it: its pressure times dt per unit weight (deep.wgsl's
// `cellp`), times its depth share and the liquid's weight there (cells squared a second).
fn face_pressure(x: i32, y: i32) -> f32 {
    let w = clamp(depth_share_at(x, y), 0.0, 1.0);
    if !(w > 0.0) {
        return 0.0;
    }
    var weight = 1.0 / fr.feels[0].c.x;
    if weighted() {
        let m = mass_of(x, y);
        if m.y > 1e-6 {
            weight = m.x / m.y;
        }
    }
    let p = pressure_of(0u, x, y).x * w * weight;
    return select(0.0, p, p == p && abs(p) < 1e30);
}

// The driven part a face from node `a` to node `b` belongs to: the one of the nearer node (0 when
// that is the rock's or a part the water doesn't drive).
fn face_driven(a: u32, b: u32) -> u32 {
    let k = select(b, a, solid[a] <= solid[b]);
    let who = u32(solid[2u * fr.grid.x * fr.grid.y + k]);
    if who == 0u || who > fr.mv.y || fr.movers[who - 1u].c.z < 0.5 {
        return 0u;
    }
    return who;
}
