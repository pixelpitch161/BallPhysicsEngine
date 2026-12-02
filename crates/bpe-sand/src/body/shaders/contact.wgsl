// ---- contacts: the push, the sideways spring, rolling, walls -------------------------------------
//
// The sketch's `contact` (dem.js): a spring on the overlap with damping set from Bounce, never a
// pull; a sideways spring kept from step to step that holds until it slips (Grip times the push);
// rolling resistance never more than stops the roll in the step: each contact takes away the turn
// its own push and spring give the pair in the step and stops at most half of the roll so far (the
// sketch's share), or one share among the grain's contacts of the step before when it had more than
// two (half each overshoots with four contacts or more, and buried grains then rattle round for
// ever, never slow enough to sleep); all within Rolling times the push times the pair's radius. Each grain takes its own share on its own side, so
// the pushes stay equal and opposite. Each awake grain gathers the
// forces of all its contacts itself, so every pair is worked out twice, each time as its owner
// sees it (the owner's circle to the other's), and the other grain takes the exact negative. The
// owner is the awake one when one sleeps, else the smaller, ties to the smaller serial; a wall's
// spring is the grain's. A sleeper is frozen and infinitely heavy.

struct PairOut {
    // the force on the other (the owner takes its negative)
    f: vec2<f32>,
    // the torque on the owner and on the other
    ta: f32,
    tb: f32,
    // the sideways spring after the step
    xi: f32,
};

// Pair (owner `ga`, other `gb` or a wall), the owner's circle at `pa` of radius `ra`, the other's
// radius `rb`, `n` from the owner's circle to the other's, overlap `dlt`, the spring before `xi0`.
fn pair(
    ga: Grain,
    ha: vec4<f32>,
    gb: Grain,
    hb: vec4<f32>,
    sb: bool,
    wall: bool,
    pa: vec2<f32>,
    ra: f32,
    rb: f32,
    n: vec2<f32>,
    dlt: f32,
    xi0: f32,
    grip: f32,
    roll: f32,
    share: f32,
    zeta: f32,
) -> PairOut {
    let h = fr.time.x;
    let kn = fr.k.x;
    let kt = fr.k.y;
    let ima = 1.0 / mass_of(ga, ha);
    let iia = 1.0 / inertia_of(ga, ha);
    let pc = pa + n * (ra - 0.5 * dlt);
    let r_a = pc - ga.pose.xy;
    let wa = ga.vel.z;
    let va = ga.vel.xy + vec2<f32>(-wa * r_a.y, wa * r_a.x);
    var imb = 0.0;
    var iib = 0.0;
    var vb = vec2<f32>(0.0);
    var wb = 0.0;
    var r_b = vec2<f32>(0.0);
    if !wall {
        if !sb {
            imb = 1.0 / mass_of(gb, hb);
            iib = 1.0 / inertia_of(gb, hb);
        }
        r_b = pc - gb.pose.xy;
        wb = gb.vel.z;
        vb = gb.vel.xy + vec2<f32>(-wb * r_b.y, wb * r_b.x);
    }
    let rv = vb - va;
    let t = vec2<f32>(-n.y, n.x);
    let vn = dot(rv, n);
    let vt = dot(rv, t);
    let meff = 1.0 / (ima + imb);
    let gn = 2.0 * zeta * sqrt(kn * meff);
    let fn_ = max(kn * dlt - gn * vn, 0.0);
    var xi = xi0 + vt * h;
    let gt = gn * fr.k.z;
    let lim = grip * fn_;
    var ft = -kt * xi - gt * vt;
    if abs(ft) > lim {
        ft = sign(ft) * lim;
        xi = -ft / kt;
    }
    let f = fn_ * n + ft * t;
    var mr = 0.0;
    let ii = iia + iib;
    if roll > 0.0 && ii > 0.0 {
        let wr = wb - wa;
        var reff = ra;
        if !wall {
            reff = ra * rb / (ra + rb);
        }
        let most = roll * reff * fn_;
        // It takes away the turn this contact's push and spring give the pair in the step, as well as
        // its share of the roll so far: stopping only a share of the roll each step left the turn the
        // step adds, so a grain on a slope gentler than its Rolling crept down it for ever.
        let ta_f = -(r_a.x * f.y - r_a.y * f.x);
        let tb_f = r_b.x * f.y - r_b.y * f.x;
        let turn = tb_f * iib - ta_f * iia;
        let stop = (share * wr / h + turn) / ii;
        mr = clamp(stop, -most, most);
    }
    let ta = -(r_a.x * f.y - r_a.y * f.x) + mr;
    let tb = (r_b.x * f.y - r_b.y * f.x) - mr;
    return PairOut(f, ta, tb, xi);
}

// The spring kept under `key1` (key + 1) in grain `g`'s slots last step: (1, its value) or (0, 0).
fn find(g: u32, key1: u32) -> vec2<f32> {
    for (var s = 0u; s < HISTORY; s = s + 1u) {
        let e = hp[g * HISTORY + s];
        if e.x == key1 {
            return vec2<f32>(1.0, bitcast<f32>(e.y));
        }
        if e.x == 0u {
            break;
        }
    }
    return vec2<f32>(0.0);
}

// Whether awake grain `i` owns its pair with `j`.
fn owns(i: u32, gi: Grain, j: u32, gj: Grain, sj: bool) -> bool {
    if sj {
        return true;
    }
    if gi.pose.w != gj.pose.w {
        return gi.pose.w < gj.pose.w;
    }
    return i < j;
}

fn wake(j: u32) {
    if atomicExchange(&atoms[fr.sec.y + j], 1u) == 0u {
        append(j);
        atomicStore(&atoms[A_CHANGED], 1u);
    }
}

@compute @workgroup_size(64)
fn cs_contact(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    if t >= atomicLoad(&atoms[A_N]) {
        return;
    }
    let i = list_at(t);
    let gi = grains[i];
    if !alive(gi) {
        force[i] = vec4<f32>(0.0);
        return;
    }
    let hi = head_of(gi);
    let ni = circles_of(hi).y;
    let reach_i = reach_of(gi, hi);
    let ki = fr.kinds[kind_of(gi)].a;
    let roll_i = rolling_of(gi);
    // This grain's share of stopping a roll: half, or one among its contacts of the step before.
    let share = min(0.5, 1.0 / max(f32(gi.info.w), 1.0));
    var touching = 0u;
    var f = vec2<f32>(0.0);
    var tq = 0.0;
    var slot = 0u;
    var w = walk_start(i, gi.pose.xy, reach_i, gi.info.z);
    loop {
        let j = walk_next(&w);
        if j == NONE {
            break;
        }
        let gj = grains[j];
        let hj = head_of(gj);
        let reach_j = reach_of(gj, hj);
        let dd = gj.pose.xy - gi.pose.xy;
        let rr = reach_i + reach_j;
        if dot(dd, dd) >= rr * rr {
            continue;
        }
        let sj = asleep(gj);
        let mine = owns(i, gi, j, gj, sj);
        let kj = fr.kinds[kind_of(gj)].a;
        let grip = 0.5 * (ki.x + kj.x);
        let roll = 0.5 * (roll_i + rolling_of(gj));
        let zeta = 0.5 * (ki.w + kj.w);
        let nj = circles_of(hj).y;
        for (var a = 0u; a < ni; a = a + 1u) {
            let ca = circle_at(gi, hi, a);
            for (var b = 0u; b < nj; b = b + 1u) {
                let cb = circle_at(gj, hj, b);
                let dv = cb.xy - ca.xy;
                let d2 = dot(dv, dv);
                let rs = ca.z + cb.z;
                if d2 >= rs * rs || d2 == 0.0 {
                    continue;
                }
                let d = sqrt(d2);
                let n = dv / d;
                let dlt = rs - d;
                touching = touching + 1u;
                if sj {
                    let pc = ca.xy + n * (ca.z - 0.5 * dlt);
                    let ra = pc - gi.pose.xy;
                    let va = gi.vel.xy + vec2<f32>(-gi.vel.z * ra.y, gi.vel.z * ra.x);
                    let wv = fr.k.w * 1.5 * sqrt(gj.pose.w);
                    if dot(va, va) > wv * wv || dlt > 0.12 * min(ca.z, cb.z) {
                        wake(j);
                    }
                }
                // As its owner sees it.
                var go = gi;
                var ho = hi;
                var gq = gj;
                var hq = hj;
                var po = ca.xy;
                var ro = ca.z;
                var rq = cb.z;
                var no = n;
                var sq = sj;
                var so = i;
                var sr = j;
                var co = a;
                var cq = b;
                if !mine {
                    go = gj;
                    ho = hj;
                    gq = gi;
                    hq = hi;
                    po = cb.xy;
                    ro = cb.z;
                    rq = ca.z;
                    no = -n;
                    sq = false;
                    so = j;
                    sr = i;
                    co = b;
                    cq = a;
                }
                let key = (sr << 8u) | (co << 4u) | cq;
                var prev = find(so, key + 1u);
                if prev.x == 0.0 {
                    prev = find(sr, ((so << 8u) | (cq << 4u) | co) + 1u);
                }
                let out = pair(go, ho, gq, hq, sq, false, po, ro, rq, no, dlt, prev.y, grip, roll, share, zeta);
                if mine {
                    f = f - out.f;
                    tq = tq + out.ta;
                    if slot < HISTORY {
                        hn[i * HISTORY + slot] = vec2<u32>(key + 1u, bitcast<u32>(out.xi));
                        slot = slot + 1u;
                    } else {
                        atomicAdd(&atoms[A_OVERFLOW], 1u);
                    }
                } else {
                    f = f + out.f;
                    tq = tq + out.tb;
                }
            }
        }
    }
    // The walls: each circle against the solid field.
    for (var a = 0u; a < ni; a = a + 1u) {
        let ca = circle_at(gi, hi, a);
        let d = field_at(ca.xy);
        if d >= ca.z {
            continue;
        }
        let s = field_slope(ca.xy);
        let l = length(s);
        if !(l > 1e-6) {
            continue;
        }
        let n = -s / l;
        touching = touching + 1u;
        let key = (WALL << 8u) | (a << 4u);
        let prev = find(i, key + 1u);
        let out = pair(gi, hi, gi, hi, false, true, ca.xy, ca.z, 0.0, n, ca.z - d, prev.y, ki.x, roll_i, share, ki.w);
        f = f - out.f;
        tq = tq + out.ta;
        if slot < HISTORY {
            hn[i * HISTORY + slot] = vec2<u32>(key + 1u, bitcast<u32>(out.xi));
            slot = slot + 1u;
        } else {
            atomicAdd(&atoms[A_OVERFLOW], 1u);
        }
    }
    for (var s = slot; s < HISTORY; s = s + 1u) {
        hn[i * HISTORY + s] = vec2<u32>(0u);
    }
    // The contacts counted, for the move pass to keep with the grain (its next step's share).
    force[i] = vec4<f32>(f, tq, bitcast<f32>(touching));
}
