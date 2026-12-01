
// ---- falling, and sorting ---------------------------------------------------------------------

// Drop `i`, born this step: it is already where it is at the step's end, and was a step's travel
// back (so the speed the step finds is its own).
fn born_at(i: u32) {
    let b = births[st.n.z + (i - st.n.y)];
    xv[i] = b.xv;
    nf[i] = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    id_cur[i] = b.id;
    let x = b.xv.xy;
    xp[i] = vec4<f32>(x, x - b.xv.zw * fr.time.x);
    atomicAdd(&counts[bin_of(x)], 1u);
}

@compute @workgroup_size(256)
fn cs_predict(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= st.n.x {
        return;
    }
    if i >= st.n.y {
        born_at(i);
        return;
    }
    let kind = id_cur[i].x;
    let fell = fall(i, xv[i], kind);
    // (A driven part takes the opposite of the move its faces gave the drop, part 5b.)
    if fell.who != 0u {
        push_drop(i, fell.who, xp[i].xy, fell.by / fr.time.x, kind);
    }
}

// What a driven part's faces did to a falling drop: how much further it put it (cells; the place
// put out, and its speed's change carried on to the step's end), and which part (its number plus 1;
// 0 for none).
struct Fell {
    by: vec2<f32>,
    who: u32,
};

// The step's births alone (after `cs_finish_predict`).
@compute @workgroup_size(256)
fn cs_born(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = st.n.y + gid.x;
    if i >= st.n.x {
        return;
    }
    born_at(i);
}

// Drop `i` at `p` (place and speed), of `kind`, falls and is moved to where it would be.
fn fall(i: u32, p: vec4<f32>, kind: u32) -> Fell {
    if !alive(p.xy) {
        xp[i] = vec4<f32>(p.xy, p.xy);
        atomicAdd(&counts[fr.cells.z], 1u);
        return Fell(vec2<f32>(0.0), 0u);
    }
    let feel = fr.feels[kind & 15u];
    let dt = fr.time.x;
    // (Air falls upward, by the course's gravity alone.)
    let pull = select(feel.a.x, -fr.air.x, is_air(kind));
    var v = p.zw + vec2<f32>(fr.time.y, fr.time.z) * pull * dt;
    v = v * exp(-feel.b.x * dt);
    if fr.forces_n.x > 0u && !is_air(kind) {
        v = forced(i, p.xy, v, kind, dt);
    }
    let speed = length(v);
    if speed > fr.time.w {
        v = v * (fr.time.w / speed);
    }
    if !finite2(v) {
        v = vec2<f32>(0.0);
    }
    // Moved in short sub-moves, kept off the solids at each: a fast drop cannot jump a thin wall.
    let stops = stops_at_edge(kind);
    let moves = clamp(u32(ceil(length(v) * dt / max(fr.w.z, 0.05))), 1u, 24u);
    let h = dt / f32(moves);
    var x = p.xy;
    var by = vec2<f32>(0.0);
    var who = 0u;
    for (var m = 0u; m < moves; m = m + 1u) {
        let kept = keep_off(x + v * h, v, stops);
        x = kept.x;
        v = kept.v;
        if kept.who != 0u {
            who = kept.who;
            by = by + kept.px + kept.pv * (dt - f32(m + 1u) * h);
        }
    }
    xp[i] = vec4<f32>(x, p.xy);
    atomicAdd(&counts[bin_of(x)], 1u);
    return Fell(by, who);
}

var<workgroup> part: array<u32, 256>;

// The running sums of the bins' counts, in blocks: within each block (a workgroup a block, each
// thread two bins, the pairs' sums summed across the workgroup; whole numbers, so the same starts
// as a walk along the block)...
@compute @workgroup_size(256)
fn cs_sum_a(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let t = lid.x;
    let c = b * BLOCK + 2u * t;
    var a = 0u;
    var n = 0u;
    if c <= fr.cells.z {
        a = atomicLoad(&counts[c]);
    }
    if c + 1u <= fr.cells.z {
        n = atomicLoad(&counts[c + 1u]);
    }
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
    if c <= fr.cells.z {
        starts[c] = before;
    }
    if c + 1u <= fr.cells.z {
        starts[c + 1u] = before + a;
    }
    if t == 255u && b < fr.cells.w {
        blocks[b] = part[255];
    }
}

// ...over the blocks (one workgroup: each thread sums a run of blocks, the runs' sums are summed
// across the workgroup, then each run's blocks get their starts)...
@compute @workgroup_size(256)
fn cs_sum_b(@builtin(local_invocation_id) lid: vec3<u32>) {
    let t = lid.x;
    let all = fr.cells.w;
    let run = (all + 255u) / 256u;
    let a = min(t * run, all);
    let b = min(a + run, all);
    var sum = 0u;
    for (var k = a; k < b; k = k + 1u) {
        sum = sum + blocks[k];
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
        let here = blocks[k];
        blocks[k] = base;
        base = base + here;
    }
}

// ...and each bin's start. The counts are emptied for the scatter.
@compute @workgroup_size(256)
fn cs_sum_c(@builtin(global_invocation_id) gid: vec3<u32>) {
    let c = gid.x;
    if c > fr.cells.z {
        return;
    }
    starts[c] = starts[c] + blocks[c / BLOCK];
    atomicStore(&counts[c], 0u);
    if c == fr.cells.z {
        starts[c + 1u] = st.n.x;
    }
}

@compute @workgroup_size(256)
fn cs_scatter(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= st.n.x {
        return;
    }
    let c = bin_of(xp[i].xy);
    let s = starts[c] + atomicAdd(&counts[c], 1u);
    idx[s] = i;
}

// Each drop to its sorted place: by bin, and within a bin by serial (with no cap on how many a bin
// holds), so every sum over neighbours adds in the same order on every run. Drops that left the
// course keep the place the scatter gave them: they take no part, so their order needn't repeat
// (and ranking them pair by pair would cost the square of how many there are).
@compute @workgroup_size(256)
fn cs_order(@builtin(global_invocation_id) gid: vec3<u32>) {
    let s = gid.x;
    if s >= st.n.x {
        return;
    }
    let i = idx[s];
    let q = xp[i];
    let c = bin_of(q.xy);
    let me = id_cur[i];
    var dest = s;
    if c < fr.cells.z {
        let a = starts[c];
        let b = starts[c + 1u];
        var rank = 0u;
        for (var t = a; t < b; t = t + 1u) {
            let j = idx[t];
            if j != i {
                let other = id_cur[j].y;
                if other < me.y || (other == me.y && j < i) {
                    rank = rank + 1u;
                }
            }
        }
        dest = a + rank;
    }
    let n = nf[i];
    id_nxt[dest] = me;
    y_in[dest] = vec4<f32>(q.xy, n.xy);
    // (Its last: how full it was at the step before's last sweep, for the deep water's cells.)
    velb[dest] = vec4<f32>(q.zw, f32(me.x & 511u), n.z);
}
