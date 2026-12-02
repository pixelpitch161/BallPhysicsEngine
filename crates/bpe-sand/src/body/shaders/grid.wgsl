// ---- the grids ---------------------------------------------------------------------------------
//
// Two hashed grids: the moving grid (the awake list's grains, made every step) and the still grid
// (the sleepers, made once a frame when any slept or woke). Each: count the bins, their running
// sums in blocks (whole numbers, so the same starts whatever the order of the counts), scatter the
// serials, then put each in its place by bin and within a bin by serial.

// The awake list's length for the coming passes, and their workgroups.
@compute @workgroup_size(1)
fn cs_args() {
    let n = atomicLoad(&atoms[A_NEXT]);
    atomicStore(&atoms[A_N], n);
    args[A_ARGS] = (n + WG - 1u) / WG;
    args[A_ARGS + 1u] = 1u;
    args[A_ARGS + 2u] = 1u;
}

fn bin_here(g: Grain, bins: u32) -> u32 {
    return bin_of(g.info.z, cell_of(g.pose.xy, g.info.z), bins - 1u);
}

// Each grain of the awake list counted in its bin (a sleeper woken last step joins here).
@compute @workgroup_size(64)
fn cs_count_m(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    if t >= atomicLoad(&atoms[A_N]) {
        return;
    }
    let i = list_at(t);
    var g = grains[i];
    if atomicLoad(&atoms[fr.sec.y + i]) != 0u {
        atomicStore(&atoms[fr.sec.y + i], 0u);
        g.info.y = g.info.y & ~(ASLEEP | 0xff00u);
        grains[i].info = g.info;
    }
    if !alive(g) {
        return;
    }
    atomicAdd(&atoms[fr.sec.z + bin_here(g, fr.n.y)], 1u);
}

// Each sleeper counted in its bin of the still grid.
@compute @workgroup_size(64)
fn cs_count_s(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    let g = grains[i];
    if !alive(g) || !asleep(g) {
        return;
    }
    atomicAdd(&atoms[fr.sec.w + bin_here(g, fr.n.z)], 1u);
}

var<workgroup> part: array<u32, 256>;

fn scan_part(t: u32) {
    for (var off = 1u; off < 256u; off = off * 2u) {
        var add = 0u;
        if t >= off {
            add = part[t - off];
        }
        workgroupBarrier();
        part[t] = part[t] + add;
        workgroupBarrier();
    }
}

// The running sums within each block of 512 bins (a workgroup a block, two bins a thread)...
fn sum_a(b: u32, t: u32, counts: u32, starts: u32, blocks: u32, bins: u32) {
    let c = b * BLOCK + 2u * t;
    var a = 0u;
    var n = 0u;
    if c < bins {
        a = atomicLoad(&atoms[counts + c]);
    }
    if c + 1u < bins {
        n = atomicLoad(&atoms[counts + c + 1u]);
    }
    part[t] = a + n;
    workgroupBarrier();
    scan_part(t);
    var before = 0u;
    if t > 0u {
        before = part[t - 1u];
    }
    if c < bins {
        grid[starts + c] = before;
    }
    if c + 1u < bins {
        grid[starts + c + 1u] = before + a;
    }
    if t == 255u {
        grid[blocks + b] = part[255];
    }
}

// ...over the blocks (one workgroup; the total after the last block)...
fn sum_b(t: u32, blocks: u32, nb: u32) {
    let run = (nb + 255u) / 256u;
    let a = min(t * run, nb);
    let b = min(a + run, nb);
    var sum = 0u;
    for (var k = a; k < b; k = k + 1u) {
        sum = sum + grid[blocks + k];
    }
    part[t] = sum;
    workgroupBarrier();
    scan_part(t);
    var base = 0u;
    if t > 0u {
        base = part[t - 1u];
    }
    for (var k = a; k < b; k = k + 1u) {
        let here = grid[blocks + k];
        grid[blocks + k] = base;
        base = base + here;
    }
    if t == 255u {
        grid[blocks + nb] = part[255];
    }
}

// ...and each bin's start (the bin after the last holds the total).
fn sum_c(c: u32, starts: u32, blocks: u32, bins: u32) {
    if c < bins {
        grid[starts + c] = grid[starts + c] + grid[blocks + c / BLOCK];
    } else if c == bins {
        grid[starts + bins] = grid[blocks + bins / BLOCK];
    }
}

@compute @workgroup_size(256)
fn cs_sum_a_m(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    sum_a(wid.x, lid.x, fr.sec.z, fr.gm.x, fr.gm.w, fr.n.y);
}

@compute @workgroup_size(256)
fn cs_sum_b_m(@builtin(local_invocation_id) lid: vec3<u32>) {
    sum_b(lid.x, fr.gm.w, fr.n.y / BLOCK);
}

@compute @workgroup_size(256)
fn cs_sum_c_m(@builtin(global_invocation_id) gid: vec3<u32>) {
    sum_c(gid.x, fr.gm.x, fr.gm.w, fr.n.y);
}

@compute @workgroup_size(256)
fn cs_sum_a_s(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    sum_a(wid.x, lid.x, fr.sec.w, fr.gs.x, fr.gs.w, fr.n.z);
}

@compute @workgroup_size(256)
fn cs_sum_b_s(@builtin(local_invocation_id) lid: vec3<u32>) {
    sum_b(lid.x, fr.gs.w, fr.n.z / BLOCK);
}

@compute @workgroup_size(256)
fn cs_sum_c_s(@builtin(global_invocation_id) gid: vec3<u32>) {
    sum_c(gid.x, fr.gs.x, fr.gs.w, fr.n.z);
}

// Each grain to a place in its bin (the counts go back to nothing).
@compute @workgroup_size(64)
fn cs_scatter_m(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    if t >= atomicLoad(&atoms[A_N]) {
        return;
    }
    let i = list_at(t);
    let g = grains[i];
    if !alive(g) {
        return;
    }
    let b = bin_here(g, fr.n.y);
    let s = grid[fr.gm.x + b] + atomicSub(&atoms[fr.sec.z + b], 1u) - 1u;
    grid[fr.gm.y + s] = i;
}

@compute @workgroup_size(64)
fn cs_scatter_s(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    let g = grains[i];
    if !alive(g) || !asleep(g) {
        return;
    }
    let b = bin_here(g, fr.n.z);
    let s = grid[fr.gs.x + b] + atomicSub(&atoms[fr.sec.w + b], 1u) - 1u;
    grid[fr.gs.y + s] = i;
}

// Each to its sorted place: by bin, and within a bin by serial, so every sum over neighbours adds
// in the same order on every run.
fn order(s: u32, bins: u32, starts: u32, scattered: u32, sorted: u32) {
    if s >= grid[starts + bins] {
        return;
    }
    let i = grid[scattered + s];
    let b = bin_here(grains[i], bins);
    let a = grid[starts + b];
    let e = grid[starts + b + 1u];
    var rank = 0u;
    for (var t = a; t < e; t = t + 1u) {
        if grid[scattered + t] < i {
            rank = rank + 1u;
        }
    }
    grid[sorted + a + rank] = i;
}

@compute @workgroup_size(64)
fn cs_order_m(@builtin(global_invocation_id) gid: vec3<u32>) {
    order(gid.x, fr.n.y, fr.gm.x, fr.gm.y, fr.gm.z);
}

@compute @workgroup_size(64)
fn cs_order_s(@builtin(global_invocation_id) gid: vec3<u32>) {
    order(gid.x, fr.n.z, fr.gs.x, fr.gs.y, fr.gs.z);
}

// The still grid's workgroups: none unless a grain slept or woke since it was made.
@compute @workgroup_size(1)
fn cs_still_args() {
    let changed = atomicLoad(&atoms[A_CHANGED]) != 0u;
    let n = atomicLoad(&atoms[A_COUNT]);
    let bins = fr.n.z;
    args[A_SARGS] = select(0u, (n + WG - 1u) / WG, changed);
    args[A_SBLK] = select(0u, bins / BLOCK, changed);
    args[A_SONE] = select(0u, 1u, changed);
    args[A_SBINS] = select(0u, (bins + 256u) / 256u, changed);
    for (var k = 1u; k < 3u; k = k + 1u) {
        args[A_SARGS + k] = 1u;
        args[A_SBLK + k] = 1u;
        args[A_SONE + k] = 1u;
        args[A_SBINS + k] = 1u;
    }
    atomicStore(&atoms[A_CHANGED], 0u);
}

// ---- the awake list made again from the grains' flags (after grains were added, a restart, or a
// new course) ----

@compute @workgroup_size(1)
fn cs_list_reset() {
    atomicStore(&atoms[A_NEXT], 0u);
    atomicStore(&atoms[A_CHANGED], 1u);
}

// Every grain awake (a new course).
@compute @workgroup_size(64)
fn cs_wake_all(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    grains[i].info.y = grains[i].info.y & ~(ASLEEP | 0xff00u);
}

@compute @workgroup_size(64)
fn cs_relist(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    let g = grains[i];
    if alive(g) && !asleep(g) {
        append(i);
    }
}
