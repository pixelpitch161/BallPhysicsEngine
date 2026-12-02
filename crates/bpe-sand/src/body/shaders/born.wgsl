// ---- births ----------------------------------------------------------------------------------
//
// The processor makes each frame's candidates (never overlapping among themselves); here each is
// checked against the grains and the solids, and those that overlap either by more than 2 % of
// the smaller size are dropped, so a blocked spout pours less, never into its own pile. The rest
// are given the next serials in candidate order (one workgroup's running count: the same every
// run) and join the awake list.

@compute @workgroup_size(64)
fn cs_born_check(@builtin(global_invocation_id) gid: vec3<u32>) {
    let c = gid.x;
    if c >= fr.sec2.y {
        return;
    }
    let g = births[c];
    let h = head_of(g);
    let n = circles_of(h).y;
    let reach = reach_of(g, h);
    var ok = 1u;
    var w = walk_start(NONE, g.pose.xy, reach, g.info.z);
    loop {
        let j = walk_next(&w);
        if j == NONE || ok == 0u {
            break;
        }
        let gj = grains[j];
        let hj = head_of(gj);
        let dd = gj.pose.xy - g.pose.xy;
        let rr = reach + reach_of(gj, hj);
        if dot(dd, dd) >= rr * rr {
            continue;
        }
        let slack = 0.02 * min(g.pose.w, gj.pose.w);
        let nj = circles_of(hj).y;
        for (var a = 0u; a < n; a = a + 1u) {
            let ca = circle_at(g, h, a);
            for (var b = 0u; b < nj; b = b + 1u) {
                let cb = circle_at(gj, hj, b);
                let dv = cb.xy - ca.xy;
                let rs = ca.z + cb.z - slack;
                if dot(dv, dv) < rs * rs {
                    ok = 0u;
                }
            }
        }
    }
    for (var a = 0u; a < n; a = a + 1u) {
        let ca = circle_at(g, h, a);
        if field_at(ca.xy) < ca.z - 0.02 * g.pose.w {
            ok = 0u;
        }
    }
    births[c].info.w = ok;
}

var<workgroup> born_part: array<u32, 256>;

@compute @workgroup_size(256)
fn cs_born_place(@builtin(local_invocation_id) lid: vec3<u32>) {
    let t = lid.x;
    let m = fr.sec2.y;
    let base = atomicLoad(&atoms[A_COUNT]);
    let most = fr.lsz.w;
    var placed = 0u;
    let chunks = (m + 255u) / 256u;
    for (var k = 0u; k < chunks; k = k + 1u) {
        let c = k * 256u + t;
        var ok = 0u;
        if c < m {
            ok = births[c].info.w;
        }
        born_part[t] = ok;
        workgroupBarrier();
        for (var off = 1u; off < 256u; off = off * 2u) {
            var add = 0u;
            if t >= off {
                add = born_part[t - off];
            }
            workgroupBarrier();
            born_part[t] = born_part[t] + add;
            workgroupBarrier();
        }
        let serial = base + placed + born_part[t] - ok;
        let total = born_part[255];
        if ok == 1u && serial < most {
            var g = births[c];
            g.info.y = ALIVE;
            g.info.w = 0u;
            grains[serial] = g;
            force[serial] = vec4<f32>(0.0);
            append(serial);
        } else if c < m {
            atomicAdd(&atoms[A_DROPPED], 1u);
        }
        placed = placed + total;
        workgroupBarrier();
    }
    if t == 0u {
        let count = min(base + placed, max(most, base));
        atomicStore(&atoms[A_COUNT], count);
        atomicAdd(&atoms[A_BORN], count - base);
    }
}

// (Tests: each grain's neighbours in walking order, `Sand::candidates`.)
@group(0) @binding(10) var<storage, read_write> cands: array<u32>;

const MOST_CANDS: u32 = 255u;

@compute @workgroup_size(64)
fn cs_cands(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    let g = grains[i];
    let base = i * (MOST_CANDS + 1u);
    var k = 0u;
    if alive(g) {
        var w = walk_start(i, g.pose.xy, reach_of(g, head_of(g)), g.info.z);
        loop {
            let j = walk_next(&w);
            if j == NONE {
                break;
            }
            if k < MOST_CANDS {
                cands[base + 1u + k] = j;
            }
            k = k + 1u;
        }
    }
    cands[base] = k;
}
