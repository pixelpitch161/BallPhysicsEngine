// ---- trapped air: found under the water each frame and filled with air drops (part 2c) ----------
//
// On a frame's last step, from the deep part's sums (before `cs_deep_across` empties them): a cell
// that is not full (no drop reaches it, or they do not fill it), out of the solids, with full liquid
// over it and full liquid or a solid under it and to each side, within `fr.air.z` cells, is trapped
// air (`cs_air_find`): its lattice spots clear of the solids and of every drop are marked, so the
// air fills the pocket out to its water (air that did not reach the water would have open room
// beside it, and burst), and a pocket part filled is filled the rest of the way on the next frame. The spots' running sums over the cells, in blocks and then over the
// blocks (`cs_air_sum_a`, `cs_air_sum_b`; whole numbers, so every spot takes the same slot on every
// run), give each spot its slot among the `fr.dgrid.w` the host kept after the frame's drops. Once
// the step's drops are finished, each spot is born an air drop in its slot, counted from the head of
// the drops that left (`cs_air_born`), and the kept room past them holds drops that left
// (`cs_air_dead`), let go from the end two frames on.
//
// In tiles (part 9a): the cells are the live tiles' (tiles.wgsl), and the running sums go over them in
// the course's row order (each row of each live tile, `TILE` cells a segment, the segments row by row
// and across each row in tile order), so every spot takes the slot it would on the whole grid.

// Per cell (in its tile's slot): its spots (bits 0 to 3), how many spots the cells before it in its
// block have, and the speed of the liquid round it (x and y, as bits).
@group(0) @binding(27) var<storage, read_write> airc: array<vec4<u32>>;
// Per block of cells (16 segments, 512 cells): its spots, then how many spots the blocks before it
// have; after the blocks, every spot.
@group(0) @binding(28) var<storage, read_write> airb: array<u32>;

fn air_blocks() -> u32 {
    return 2u * tiles_live();
}

// The cell `o` (0 to 31) of segment `s` (a live tile's row of cells, in the course's row order): where
// it sits in the per-cell buffers, or NONE past the segments or off the grid.
fn segment_cell(s: u32, o: u32) -> u32 {
    if s >= TILE * tiles_live() {
        return NONE;
    }
    // (The last row of tiles whose first segment is at or before `s`.)
    var lo = 0u;
    var hi = tile_list.head.y;
    while hi - lo > 1u {
        let mid = (lo + hi) / 2u;
        if TILE * row_first(mid) <= s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let first = row_first(lo);
    let len = row_first(lo + 1u) - first;
    if len == 0u {
        return NONE;
    }
    let r = s - TILE * first;
    let ly = r / len;
    let t = entry_tile(first + r % len);
    let x = (t % tile_list.head.x) * TILE + o;
    let y = lo * TILE + ly;
    let slot = slot_of_tile(t);
    if x >= fr.grid.x || y >= fr.grid.y || slot == NONE {
        return NONE;
    }
    return slot * TILE_CELLS + ly * TILE + o;
}

// The segment of live tile `entry`'s row `ly`.
fn segment_of(entry: u32, ly: u32) -> u32 {
    let ty = entry_tile(entry) / tile_list.head.x;
    let first = row_first(ty);
    let len = row_first(ty + 1u) - first;
    return TILE * first + ly * len + (entry - first);
}

// Whether (x, y) is a cell (the last column and row of nodes are none).
fn is_cell(x: i32, y: i32) -> bool {
    return x >= 0 && y >= 0 && x < i32(fr.grid.x) - 1 && y < i32(fr.grid.y) - 1;
}

// What the cell at (x, y) is to air beside it: 2 full of liquid (the deep part's test: the drops in
// it full, and they and the solids covering at least half of it), 1 a solid (at least half solid, or
// past the course's edge when that is shut), 0 neither (empty or part full).
fn air_side(x: i32, y: i32) -> u32 {
    if !is_cell(x, y) {
        return select(0u, 1u, edges_shut());
    }
    let k = cell_at(x, y);
    let q = vec2<f32>(f32(x) + 0.5, f32(y) + 0.5);
    let solid = wallc_of(x, y).z;
    let edge = edge_share(q);
    if solid >= 0.5 || edge >= 0.5 {
        return 1u;
    }
    let liquid = f32(sum_word(k, 4u)) / S_M;
    if liquid <= 1e-4 {
        return 0u;
    }
    let dense = f32(sum_word(k, 5u)) / S_M / liquid;
    let rho = liquid + 1.0 - (1.0 - solid) * (1.0 - edge);
    return select(0u, 2u, dense >= fr.deep.z && rho >= 0.5);
}

// Whether, looking from (x, y) along (dx, dy) past cells that are neither, full liquid comes first
// within the reach (or, unless `liquid_only`, a solid).
fn air_shut(x: i32, y: i32, dx: i32, dy: i32, liquid_only: bool) -> bool {
    let reach = i32(fr.air.z);
    for (var d = 1; d <= reach; d = d + 1) {
        // (Past a cell in no live tile no liquid is within the reach: the tiles reach further round
        // the drops than the air looks. Only a solid can shut the way there.)
        if liquid_only && is_cell(x + dx * d, y + dy * d) && cell_at(x + dx * d, y + dy * d) == NONE {
            return false;
        }
        let s = air_side(x + dx * d, y + dy * d);
        if s == 2u {
            return true;
        }
        if s == 1u {
            return !liquid_only;
        }
    }
    return false;
}

// How near a drop (any, air too) may be to a spot for air to be born there, in cells: a little
// under a spacing, so the air reaches the water round it as the water's own lattice would.
const AIR_CLEAR: f32 = 0.4;

// Whether (x, y) is a cell neither full nor solid with full liquid over it and full liquid or a
// solid under it and to each side within the reach. (Water over it, not a solid: air under a ledge
// or a lid is the course's, not trapped.)
fn air_trapped(x: i32, y: i32) -> bool {
    if !is_cell(x, y) || air_side(x, y) != 0u {
        return false;
    }
    return air_shut(x, y, 0, -1, true) && air_shut(x, y, 0, 1, false) && air_shut(x, y, -1, 0, false)
        && air_shut(x, y, 1, 0, false);
}

// ---- room closed in by water (part R4) ----------------------------------------------------------
//
// `air_trapped` looks only `fr.air.z` cells round a cell, so a hole wider or taller than twice that
// got no air and stayed a hole (a big pour's pool kept them for seconds). So on the same frames the
// cells that are neither full nor solid are also joined into pieces, each with the one to its right
// and the one under it (`cs_air_open_join`: a union of pieces by their lowest slot, the same pieces
// whatever order the threads run in), and a piece that reaches the open air is marked
// (`cs_air_open_seed`): one with a cell beside a cell in no live tile or past the course's open edge
// that is neither, or under a solid (air under rock is the course's, as `air_trapped` holds), or one
// that spans more than `fr.air2.y` cells across or down (`Numbers::air_enclosed_most`, the same
// pixels at every detail: room that big under water, as under a slab that spans a chamber, is the
// world's open room, as air goes round water there). Every cell of a piece that is not marked is
// closed in by water and solids: trapped air.
//
// (A cell in no live tile is open: the tiles reach round the drops further than the air's own look
// does. A piece reaches one only when it holds a tile and the tiles' ring round it with no drop in
// them, at least about two tiles of room (128 px at 2 px in still water): such a piece is open with
// sparse tiles and closed in with every tile live, the one way the tiles change the water.)

// Per cell (in its tile's slot): NONE when it is full or solid, else the cell its piece hangs from
// (itself at a root); after the flattening every cell's root, and a root's `OPEN` bit when its piece
// reaches the open air.
@group(0) @binding(37) var<storage, read_write> links: array<atomic<u32>>;
const OPEN: u32 = 0x80000000u;
// Per cell (in its tile's slot), four numbers: at a piece's root after the flattening, the lowest
// column, the lowest row, the highest column and the highest row of its cells. A piece wider or
// taller than `fr.air2.y` cells is open room (`Numbers::air_enclosed_most`).
@group(0) @binding(38) var<storage, read_write> boxes: array<atomic<u32>>;

// The root of the piece cell `k` (one that is neither) is in.
fn link_root(k: u32) -> u32 {
    var x = k;
    loop {
        let p = atomicLoad(&links[x]) & ~OPEN;
        if p == x {
            return x;
        }
        x = p;
    }
    return x;
}

// Joins the pieces of cells `a` and `b`: the higher root hangs from the lower, and when another
// thread hung it first, what it hung from is joined in turn.
fn link_join(a0: u32, b0: u32) {
    var a = a0;
    var b = b0;
    loop {
        a = link_root(a);
        b = link_root(b);
        if a == b {
            return;
        }
        if a < b {
            let t = a;
            a = b;
            b = t;
        }
        let old = atomicMin(&links[a], b);
        if old == a {
            return;
        }
        a = old;
    }
}

// Whether (x, y), next to a cell of a piece, is open air: no live tile holds it (or it is past the
// course's open edge) and it is neither full nor solid.
fn open_beyond(x: i32, y: i32) -> bool {
    return (!is_cell(x, y) || cell_at(x, y) == NONE) && air_side(x, y) == 0u;
}

@compute @workgroup_size(256)
fn cs_air_open_init(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok {
        return;
    }
    let room = is_cell(h.x, h.y) && air_side(h.x, h.y) == 0u;
    atomicStore(&links[h.at], select(NONE, h.at, room));
    if room {
        atomicStore(&boxes[4u * h.at], u32(h.x));
        atomicStore(&boxes[4u * h.at + 1u], u32(h.y));
        atomicStore(&boxes[4u * h.at + 2u], u32(h.x));
        atomicStore(&boxes[4u * h.at + 3u], u32(h.y));
    }
}

@compute @workgroup_size(256)
fn cs_air_open_join(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok || atomicLoad(&links[h.at]) == NONE {
        return;
    }
    for (var side = 0; side < 2; side = side + 1) {
        let x = h.x + select(0, 1, side == 0);
        let y = h.y + select(0, 1, side == 1);
        if !is_cell(x, y) {
            continue;
        }
        let n = cell_at(x, y);
        if n == NONE || atomicLoad(&links[n]) == NONE {
            continue;
        }
        link_join(h.at, n);
    }
}

// Each cell hung from the one its own hangs from (a pass halves every way to a root: a row of cells
// joined at once hangs in one chain as long as the row, and the flattening would walk it from every
// cell). A cell only ever hangs from a lower one, so it stays in its piece. (Not done as the way is
// walked: a write in that loop takes down the software card's compiler.)
@compute @workgroup_size(256)
fn cs_air_open_jump(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok {
        return;
    }
    let p = atomicLoad(&links[h.at]);
    if p == NONE {
        return;
    }
    let up = atomicLoad(&links[p]);
    if up != p {
        atomicStore(&links[h.at], up);
    }
}

@compute @workgroup_size(256)
fn cs_air_open_flat(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok || atomicLoad(&links[h.at]) == NONE {
        return;
    }
    let r = link_root(h.at);
    atomicStore(&links[h.at], r);
    // (The root's own box starts at its own cell.)
    if r != h.at {
        atomicMin(&boxes[4u * r], u32(h.x));
        atomicMin(&boxes[4u * r + 1u], u32(h.y));
        atomicMax(&boxes[4u * r + 2u], u32(h.x));
        atomicMax(&boxes[4u * r + 3u], u32(h.y));
    }
}

@compute @workgroup_size(256)
fn cs_air_open_seed(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok {
        return;
    }
    let r = atomicLoad(&links[h.at]);
    if r == NONE {
        return;
    }
    let x = h.x;
    let y = h.y;
    var open = open_beyond(x - 1, y) || open_beyond(x + 1, y) || open_beyond(x, y - 1) || open_beyond(x, y + 1)
        || air_side(x, y - 1) == 1u;
    // (A piece too big to be closed in, looked at once, at its root.)
    if (r & ~OPEN) == h.at {
        let across = atomicLoad(&boxes[4u * h.at + 2u]) - atomicLoad(&boxes[4u * h.at]) + 1u;
        let down = atomicLoad(&boxes[4u * h.at + 3u]) - atomicLoad(&boxes[4u * h.at + 1u]) + 1u;
        open = open || across > fr.air2.y || down > fr.air2.y;
    }
    if open {
        atomicOr(&links[r & ~OPEN], OPEN);
    }
}

// Whether cell (x, y) (at `k`) is in a piece of room that reaches no open air (after the seeding).
fn air_closed_in(k: u32) -> bool {
    if fr.air2.x == 0u {
        return false;
    }
    let r = atomicLoad(&links[k]);
    if r == NONE {
        return false;
    }
    return (atomicLoad(&links[r & ~OPEN]) & OPEN) == 0u;
}

// Whether no drop is within `AIR_CLEAR` of `q` (where the step's drops would fall to).
fn air_clear(q: vec2<f32>) -> bool {
    let c = cell_of(q);
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        let y = c.y + dy;
        if y < 0 || y >= i32(fr.cells.y) {
            continue;
        }
        let x0 = u32(max(c.x - 1, 0));
        let x1 = u32(min(c.x + 1, i32(fr.cells.x) - 1));
        let first_j = starts[u32(y) * fr.cells.x + x0];
        let last_j = starts[u32(y) * fr.cells.x + x1 + 1u];
        for (var j = first_j; j < last_j; j = j + 1u) {
            let r = q - y_in[j].xy;
            if dot(r, r) < AIR_CLEAR * AIR_CLEAR {
                return false;
            }
        }
    }
    return true;
}

// Whether a drop at `q` is clear of the solids and (when they stop it) the course's edges.
fn air_room(q: vec2<f32>) -> bool {
    if solid_at(q).z < fr.w.y {
        return false;
    }
    if edges_shut() {
        let lo = vec2<f32>(EDGE + 0.05);
        let hi = vec2<f32>(f32(fr.grid.x) - 1.0 - EDGE - 0.05, f32(fr.grid.y) - 1.0 - EDGE - 0.05);
        return all(q >= lo) && all(q <= hi);
    }
    return true;
}

@compute @workgroup_size(256)
fn cs_air_find(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok {
        return;
    }
    let k = h.at;
    let x = h.x;
    let y = h.y;
    var spots = 0u;
    var v = vec2<f32>(0.0);
    if air_trapped(x, y) || air_closed_in(k) {
        for (var b = 0u; b < 4u; b = b + 1u) {
            let q = vec2<f32>(f32(x) + 0.25 + 0.5 * f32(b & 1u), f32(y) + 0.25 + 0.5 * f32(b >> 1u));
            if air_room(q) && air_clear(q) {
                spots = spots | (1u << b);
            }
        }
        // The liquid's speed round it: its faces' momentum over their mass, over the 3 x 3 cells
        // round it.
        var m = vec2<f32>(0.0);
        var p = vec2<f32>(0.0);
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                if !is_cell(x + dx, y + dy) {
                    continue;
                }
                let at = cell_at(x + dx, y + dy);
                m = m + vec2<f32>(f32(sum_word(at, 0u)), f32(sum_word(at, 2u))) / S_M;
                p = p + vec2<f32>(f32(sum_word(at, 1u)), f32(sum_word(at, 3u))) / S_P;
            }
        }
        v = select(vec2<f32>(0.0), p / max(m, vec2<f32>(1e-6)), m > vec2<f32>(fr.mg2.y));
        if !finite2(v) {
            v = vec2<f32>(0.0);
        }
    }
    airc[k] = vec4<u32>(spots, 0u, bitcast<u32>(v.x), bitcast<u32>(v.y));
}

fn air_count(k: u32) -> u32 {
    if k == NONE {
        return 0u;
    }
    return countOneBits(airc[k].x);
}

// The running sums within each block of 512 cells (16 segments: a workgroup a block, each thread two
// cells of a segment)...
@compute @workgroup_size(256)
fn cs_air_sum_a(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let t = lid.x;
    let seg = b * (BLOCK / TILE) + t / (TILE / 2u);
    let o = 2u * (t % (TILE / 2u));
    let ca = segment_cell(seg, o);
    let cb = segment_cell(seg, o + 1u);
    let a = air_count(ca);
    let n = air_count(cb);
    part[t] = a + n;
    workgroupBarrier();
    for (var off = 1u; off < 256u; off = off * 2u) {
        var add = 0u;
        if t >= off {
            add = part[t - off];
        }
        workgroupBarrier();
        part[t] = part[t] + add;
        workgroupBarrier();
    }
    var before = 0u;
    if t > 0u {
        before = part[t - 1u];
    }
    if ca != NONE {
        airc[ca].y = before;
    }
    if cb != NONE {
        airc[cb].y = before + a;
    }
    if t == 255u && b < air_blocks() {
        airb[b] = part[255];
    }
}

// ...and over the blocks (one workgroup), with every spot after the blocks.
@compute @workgroup_size(256)
fn cs_air_sum_b(@builtin(local_invocation_id) lid: vec3<u32>) {
    let t = lid.x;
    let all = air_blocks();
    let run = (all + 255u) / 256u;
    let a = min(t * run, all);
    let b = min(a + run, all);
    var sum = 0u;
    for (var k = a; k < b; k = k + 1u) {
        sum = sum + airb[k];
    }
    part[t] = sum;
    workgroupBarrier();
    for (var off = 1u; off < 256u; off = off * 2u) {
        var add = 0u;
        if t >= off {
            add = part[t - off];
        }
        workgroupBarrier();
        part[t] = part[t] + add;
        workgroupBarrier();
    }
    var base = 0u;
    if t > 0u {
        base = part[t - 1u];
    }
    for (var k = a; k < b; k = k + 1u) {
        let here = airb[k];
        airb[k] = base;
        base = base + here;
    }
    if t == 255u {
        airb[all] = part[255];
    }
}

// Where the air born after the frame's drops goes: at the head of the drops that left (the last
// sort put them after the drops in the course, `starts[fr.cells.z]` of them), so the body ends in
// drops that left, as every boundary lets go from the end.
fn air_first() -> u32 {
    return starts[fr.cells.z];
}

// The kept room past the step's drops (`st.n.x` of them, then `fr.dgrid.w` slots) that the air born
// does not cover: drops that left.
@compute @workgroup_size(256)
fn cs_air_dead(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    let slots = fr.dgrid.w;
    let born = min(airb[air_blocks()], slots);
    let i = st.n.x + t;
    if t >= slots || i < air_first() + born {
        return;
    }
    xv[i] = vec4<f32>(-1e6, -1e6, 0.0, 0.0);
    nf[i] = vec4<f32>(0.0);
    id_nxt[i] = vec4<u32>(AIR | STOPS, fr.dgrid.z + t, 0u, 0u);
}

// Each trapped cell's spots born as air drops in their slots, at the liquid's speed round it.
@compute @workgroup_size(256)
fn cs_air_born(@builtin(global_invocation_id) gid: vec3<u32>) {
    let h = here_of(gid.x, 0u);
    if !h.ok {
        return;
    }
    let c = airc[h.at];
    if c.x == 0u {
        return;
    }
    let x = f32(h.x);
    let y = f32(h.y);
    let v = vec2<f32>(bitcast<f32>(c.z), bitcast<f32>(c.w));
    var slot = airb[segment_of(h.entry, u32(h.y) & 31u) / (BLOCK / TILE)] + c.y;
    for (var b = 0u; b < 4u; b = b + 1u) {
        if (c.x & (1u << b)) == 0u {
            continue;
        }
        if slot >= fr.dgrid.w {
            return;
        }
        let i = air_first() + slot;
        xv[i] = vec4<f32>(x + 0.25 + 0.5 * f32(b & 1u), y + 0.25 + 0.5 * f32(b >> 1u), v);
        nf[i] = vec4<f32>(0.0, 0.0, 1.0, 0.0);
        id_nxt[i] = vec4<u32>(AIR | STOPS, fr.dgrid.z + slot, 0u, 0u);
        slot = slot + 1u;
    }
}
