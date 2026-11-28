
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
