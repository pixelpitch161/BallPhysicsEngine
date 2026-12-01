
// ---- what the host reads back, two frames later ---------------------------------------------

// The fastest drop's speed in pixels a second (the bits of a float above nothing compare as whole
// numbers do, so the largest is the same however the card schedules the threads), how many drops
// are in the course after the frame's last sort and the air born after it, how many cells were
// deep, how many spots of trapped air were found, how many of the drops in the course at the
// frame's end are liquid (a whole-number count, the same in any order), and each pour's fullness
// at its spout.
struct Report {
    fastest: atomic<u32>,
    live: u32,
    // the cells deep at the frame's last step (deep.wgsl)
    deep: u32,
    // the spots of trapped air found at the frame's last step (air.wgsl), born or not
    air: u32,
    // the liquid's drops in the course at the frame's end (air left out)
    liquid: atomic<u32>,
    spout: array<f32, 64>,
    // each drain's liquid taken in the frame (`cs_drained`)
    drained: array<atomic<u32>, 32>,
    // the water's push on each driven part over the frame (part 5b): `PUSH_WORDS` words a part, the
    // lanes of `push` added (movers.wgsl)
    movers: array<u32, 1024>,
    // which tiles of 32 x 32 cells hold drops at the frame's end (a bit a tile, part 9a: tiles.rs)
    tiles: array<atomic<u32>, 512>,
    // what a Water scene's camera follows (part 9c, follow.rs): for each block of 64 world pixels
    // (`fr.follow`: blocks across, down), its liquid's drops, their speeds' sum (pixels a second, each
    // at most 65535), and the sums of their places across and down in the block (1/16 pixel)
    follow: array<atomic<u32>>,
};

@group(0) @binding(18) var<storage, read_write> report: Report;

// How full a drop born at `q` would be (1 is full), the solids counted by their share. (Counting
// the new drop itself: the point between drops of a full pool has less than a drop there has.)
fn fullness_at(q: vec2<f32>) -> f32 {
    let h = fr.k.x;
    let c = cell_of(q);
    var rho = weight(0.0);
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
            let r = q - xv[j].xy;
            let r2 = dot(r, r);
            if r2 < h * h {
                rho = rho + weight(sqrt(r2));
            }
        }
    }
    return (rho + wall_density(q).z) / fr.k.y;
}

@compute @workgroup_size(256)
fn cs_report(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    // (The driven parts' pushes: a thread for each of a part's eight sums, adding up its lanes as
    // 64-bit whole numbers; at least two workgroups run while the water drives a part.)
    if fr.mv.z != 0u && i < 64u * (PUSH_WORDS / 2u) {
        let at = (i / (PUSH_WORDS / 2u)) * PUSH_WORDS + 2u * (i % (PUSH_WORDS / 2u));
        var lo = 0u;
        var hi = 0u;
        for (var lane = 0u; lane < PUSH_LANES; lane = lane + 1u) {
            let k = lane * 64u * PUSH_WORDS + at;
            let a = atomicLoad(&push[k]);
            let sum = lo + a;
            hi = hi + atomicLoad(&push[k + 1u]) + select(0u, 1u, sum < lo);
            lo = sum;
        }
        report.movers[at] = lo;
        report.movers[at + 1u] = hi;
    }
    if i == 0u {
        let found = airb[air_blocks()];
        report.live = starts[fr.cells.z] + min(found, fr.dgrid.w);
        report.deep = atomicLoad(&deep_count[0]);
        report.air = found;
    }
    if i < fr.grid.z {
        let both = fr.spouts[i / 2u];
        let at = select(both.xy, both.zw, (i & 1u) == 1u);
        if finite2(at) {
            // (A spout whose room lies outside the course is judged at the course's edge.)
            let q = clamp(at, vec2<f32>(0.0), vec2<f32>(fr.grid.xy) - vec2<f32>(1.0));
            report.spout[i] = fullness_at(q);
        }
    }
    if i >= st.n.x {
        return;
    }
    follow_add(i);
    let p = xv[i];
    if !alive(p.xy) {
        return;
    }
    if !is_air(id_nxt[i].x) {
        atomicAdd(&report.liquid, 1u);
    }
    let speed = length(p.zw) * fr.s.x;
    if speed > 0.0 && speed < 1e30 {
        atomicMax(&report.fastest, bitcast<u32>(speed));
    }
    // Its tile (once for a run of drops in one tile: the drops are sorted by place).
    let t = tile_of_place(p.xy);
    var mark = true;
    if i > 0u {
        let q = xv[i - 1u].xy;
        mark = !alive(q) || tile_of_place(q) != t;
    }
    if mark {
        atomicOr(&report.tiles[t >> 5u], 1u << (t & 31u));
    }
}

// The tile of 32 x 32 cells a drop at `q` (in the course) is in.
fn tile_of_place(q: vec2<f32>) -> u32 {
    let c = clamp(vec2<i32>(floor(q)), vec2<i32>(0), vec2<i32>(i32(fr.grid.x) - 1, i32(fr.grid.y) - 1));
    return (u32(c.y) >> 5u) * ((fr.grid.x + 31u) >> 5u) + (u32(c.x) >> 5u);
}

// The follow block of drop `j` (`NONE` for a dead drop and for air).
fn follow_block(j: u32) -> u32 {
    let p = xv[j];
    if !alive(p.xy) || is_air(id_nxt[j].x) {
        return NONE;
    }
    let w = p.xy * fr.s.x * (1.0 / 64.0);
    let b = clamp(vec2<i32>(floor(w)), vec2<i32>(0), vec2<i32>(fr.follow.xy) - vec2<i32>(1));
    return u32(b.y) * fr.follow.x + u32(b.x);
}

// Adds drop `i`'s run to the follow map: the first drop of each run of drops in one block (the drops
// are sorted by place) adds up the run within its workgroup's drops, so a block takes a few adds a
// workgroup rather than one a drop. (Whole numbers: the same in any order.)
fn follow_add(i: u32) {
    let b = follow_block(i);
    let first = i - i % 256u;
    if b == NONE || (i > first && follow_block(i - 1u) == b) {
        return;
    }
    let end = min(first + 256u, st.n.x);
    var n = 0u;
    var speed = 0u;
    var x = 0u;
    var y = 0u;
    for (var j = i; j < end; j = j + 1u) {
        if j > i && follow_block(j) != b {
            break;
        }
        let p = xv[j];
        let w = p.xy * fr.s.x * (1.0 / 64.0);
        let local = clamp((w - floor(w)) * 1024.0, vec2<f32>(0.0), vec2<f32>(1023.0));
        n = n + 1u;
        let v = length(p.zw) * fr.s.x;
        speed = speed + select(0u, u32(min(v, 65535.0)), v > 0.0);
        x = x + u32(local.x);
        y = y + u32(local.y);
    }
    let at = 4u * b;
    atomicAdd(&report.follow[at], n);
    atomicAdd(&report.follow[at + 1u], speed);
    atomicAdd(&report.follow[at + 2u], x);
    atomicAdd(&report.follow[at + 3u], y);
}

// Each drain's liquid taken in the frame: the dead drops at its place for this frame (`finish_at`).
// After the frame's last step and before trapped air is born over the drops that left.
@compute @workgroup_size(256)
fn cs_drained(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= st.n.x || fr.dmeta.x == 0u {
        return;
    }
    let p = xv[i].xy;
    let k = -2e6 - p.x;
    if p.y == drained_y() && k > -0.5 && k < 31.5 {
        atomicAdd(&report.drained[u32(k + 0.5)], 1u);
    }
}
