// ---- once a frame: touches, tops, sleeping and waking, the report ----------------------------
//
// A grain may sleep when it has been slow for SLEEP_FRAMES frames, is buried (SLEEP_DEPTH sizes
// under the lowest surface of the columns two either side), and is held only by sleepers or walls
// (a contact below its middle with a wall or a sleeper, and none below with an awake grain): sleep
// grows up from the floor and never under a flowing region. A sleeper wakes when an awake grain
// hits it (cs_contact), when it is dug out, when nothing holds it from below, or when a grain
// below it is awake and not slow.

const MAX_TOP: u32 = 0xffffffffu;

// The columns' tops emptied; the next awake list and the frame's counts started.
@compute @workgroup_size(256)
fn cs_tops_clear(@builtin(global_invocation_id) gid: vec3<u32>) {
    let c = gid.x;
    if c == 0u {
        atomicStore(&atoms[A_NEXT], 0u);
        atomicStore(&atoms[A_AWAKE], 0u);
        atomicStore(&atoms[A_ALIVE], 0u);
    }
    if c < fr.lsz.z {
        atomicStore(&atoms[fr.sec2.x + c], MAX_TOP);
    }
}

fn column_of(x: f32) -> u32 {
    let c = floor((x - fr.misc.z) / fr.lay.w);
    return u32(clamp(c, 0.0, f32(fr.lsz.z - 1u)));
}

// Each grain's touches (force.w: HELD, ON_AWAKE, ON_FAST), and each column's top: the highest top
// of a slow or sleeping grain in it (1/16 px from the layout's top).
@compute @workgroup_size(64)
fn cs_touch(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    let g = grains[i];
    if !alive(g) {
        return;
    }
    let h = head_of(g);
    let n = circles_of(h).y;
    let reach = reach_of(g, h);
    var bits = 0u;
    var w = walk_start(i, g.pose.xy, reach, g.info.z);
    loop {
        let j = walk_next(&w);
        if j == NONE {
            break;
        }
        let gj = grains[j];
        let hj = head_of(gj);
        let reach_j = reach_of(gj, hj);
        let dd = gj.pose.xy - g.pose.xy;
        let rr = reach * 1.08 + reach_j;
        if dot(dd, dd) >= rr * rr {
            continue;
        }
        let sj = asleep(gj);
        let nj = circles_of(hj).y;
        var below = false;
        for (var a = 0u; a < n; a = a + 1u) {
            let ca = circle_at(g, h, a);
            for (var b = 0u; b < nj; b = b + 1u) {
                let cb = circle_at(gj, hj, b);
                let dv = cb.xy - ca.xy;
                let d2 = dot(dv, dv);
                let rs = ca.z + cb.z + 0.08 * ca.z;
                if d2 < rs * rs && dv.y > 0.3 * sqrt(d2) {
                    below = true;
                }
            }
        }
        if below {
            if sj {
                bits = bits | HELD;
            } else {
                bits = bits | ON_AWAKE;
                let s = sleep_speed(gj.pose.w);
                let sp = dot(gj.vel.xy, gj.vel.xy) + gj.vel.z * gj.vel.z * reach_j * reach_j;
                if sp > s * s {
                    bits = bits | ON_FAST;
                }
            }
        }
    }
    for (var a = 0u; a < n; a = a + 1u) {
        let ca = circle_at(g, h, a);
        let d = field_at(ca.xy);
        if d < ca.z * 1.08 {
            let s = field_slope(ca.xy);
            let l = length(s);
            if l > 1e-6 && -s.y / l > 0.3 {
                bits = bits | HELD;
            }
        }
    }
    force[i].w = bitcast<f32>(bits);
    let slow = (g.info.y >> 8u) & 255u;
    if asleep(g) || slow >= 6u {
        let top = max((g.pose.y - 0.5 * g.pose.w - fr.lay.y) * 16.0, 0.0);
        atomicMin(&atoms[fr.sec2.x + column_of(g.pose.x)], u32(top));
    }
}

// Sleeping and waking, and the next awake list.
@compute @workgroup_size(64)
fn cs_sleep(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= atomicLoad(&atoms[A_COUNT]) {
        return;
    }
    var g = grains[i];
    if !alive(g) {
        return;
    }
    atomicAdd(&atoms[A_ALIVE], 1u);
    let bits = bitcast<u32>(force[i].w);
    // The lowest surface of the columns two either side (columns with no sand don't count).
    let c = i32(column_of(g.pose.x));
    var low = 0u;
    var any = false;
    for (var k = c - 2; k <= c + 2; k = k + 1) {
        if k < 0 || k >= i32(fr.lsz.z) {
            continue;
        }
        let tv = atomicLoad(&atoms[fr.sec2.x + u32(k)]);
        if tv != MAX_TOP {
            low = max(low, tv);
            any = true;
        }
    }
    var depth = -1.0e9;
    if any {
        depth = g.pose.y - (f32(low) / 16.0 + fr.lay.y);
    }
    let size = g.pose.w;
    if asleep(g) {
        let dug = depth < 0.6 * 1.8 * size;
        let loose = (bits & (HELD | ON_AWAKE)) == 0u;
        if dug || loose || (bits & ON_FAST) != 0u {
            g.info.y = g.info.y & ~(ASLEEP | 0xff00u);
            grains[i].info = g.info;
            atomicStore(&atoms[A_CHANGED], 1u);
            atomicAdd(&atoms[A_AWAKE], 1u);
            append(i);
        }
        return;
    }
    let h = head_of(g);
    let reach = reach_of(g, h);
    let sp = dot(g.vel.xy, g.vel.xy) + g.vel.z * g.vel.z * reach * reach;
    let ss = sleep_speed(size);
    var slow = (g.info.y >> 8u) & 255u;
    if sp < ss * ss {
        slow = min(slow + 1u, 255u);
    } else {
        slow = 0u;
    }
    g.info.y = (g.info.y & ~0xff00u) | (slow << 8u);
    let held = (bits & HELD) != 0u && (bits & ON_AWAKE) == 0u;
    if slow > 15u && depth > 1.8 * size && held {
        g.info.y = g.info.y | ASLEEP;
        grains[i].info = g.info;
        grains[i].vel = vec4<f32>(0.0);
        atomicStore(&atoms[A_CHANGED], 1u);
        return;
    }
    grains[i].info = g.info;
    atomicAdd(&atoms[A_AWAKE], 1u);
    append(i);
}

// The report's last word: whether the body is full.
@compute @workgroup_size(1)
fn cs_report() {
    atomicStore(&atoms[A_FULL], select(0u, 1u, atomicLoad(&atoms[A_COUNT]) >= fr.lsz.w));
}
