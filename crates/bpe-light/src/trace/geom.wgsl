// Outlines in single precision: posing a thing at a moment, where a path meets a segment, the nearest surface
// (touching surfaces as one event) and which see-through piece holds a point. Mirrors `geom.rs` and `reference`.

const EPS_MIN: f32 = 1e-6;
const EPS_SAME: f32 = 2e-6;
const EPS_QUERY: f32 = 4e-6;
const WALL_SLACK: f32 = 1e-5;
const QUERY_DIR: vec2<f32> = vec2<f32>(0.9379067, 0.3468904);
const BIG: f32 = 1e30;
// The id of "no surface" and of "outside the room".
const NONE: i32 = -10;
const OUTSIDE: i32 = -20;

struct XPose { pos: vec2<f32>, c: f32, s: f32, scale: f32 }

// Pose key `i` (position, angle, scale), from the tables.
fn pose_key(i: u32) -> vec4<f32> {
    let b = P.pose_base + 4u * i;
    return vec4<f32>(tables[b], tables[b + 1u], tables[b + 2u], tables[b + 3u]);
}

fn pose_of(first: u32, count: u32, moment: f32) -> XPose {
    var k = pose_key(first);
    if (count > 1u) {
        let f = clamp(moment, 0.0, 1.0) * f32(count - 1u);
        if (P.nearest == 1u) {
            k = pose_key(first + min(u32(round(f)), count - 1u));
        } else {
            let i = min(u32(floor(f)), count - 2u);
            let t = f - f32(i);
            k = mix(pose_key(first + i), pose_key(first + i + 1u), t);
        }
    }
    return XPose(k.xy, cos(k.z), sin(k.z), k.w);
}

fn dir_local(x: XPose, d: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(x.c * d.x + x.s * d.y, -x.s * d.x + x.c * d.y);
}
fn dir_world(x: XPose, d: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(x.c * d.x - x.s * d.y, x.s * d.x + x.c * d.y);
}
fn to_local(x: XPose, p: vec2<f32>) -> vec2<f32> {
    return dir_local(x, p - x.pos) / x.scale;
}
fn to_world(x: XPose, p: vec2<f32>) -> vec2<f32> {
    return x.pos + dir_world(x, p) * x.scale;
}
fn piece_pose(i: u32, moment: f32) -> XPose {
    let pc = pieces[i];
    return pose_of(pc.pose_first, pc.pose_count, moment);
}

fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 { return a.x * b.y - a.y * b.x; }

struct Hit { t: f32, id: i32, normal: vec2<f32>, rank: u32 }

// Touching surfaces are one event: an acting one first (rank 1, walls rank 0), then the one highest in the list.
fn consider(best: ptr<function, Hit>, t: f32, id: i32, n: vec2<f32>, rank: u32) {
    if (t < (*best).t - EPS_SAME) {
        *best = Hit(t, id, n, rank);
    } else if (t <= (*best).t + EPS_SAME) {
        let tmin = min(t, (*best).t);
        if (rank < (*best).rank || (rank == (*best).rank && id < (*best).id)) {
            *best = Hit(tmin, id, n, rank);
        } else {
            (*best).t = tmin;
        }
    }
}

fn on_arc(p: vec2<f32>, start: f32, sweep: f32) -> bool {
    if (abs(sweep) >= TAU) { return true; }
    let ang = atan2(p.y, p.x);
    var lo = start;
    var span = sweep;
    if (sweep < 0.0) { lo = start + sweep; span = -sweep; }
    var rel = ang - lo;
    rel = rel - TAU * floor(rel / TAU);
    return rel <= span;
}

// Up to two crossings of a path (own frame) with a segment, further than `t_min`: `vec4(t0, t1, ...)` packed with
// normals in `n0`, `n1`; a missing one has t = BIG.
struct SegHits { t0: f32, t1: f32, n0: vec2<f32>, n1: vec2<f32> }

fn seg_hits(s: Seg, o: vec2<f32>, d: vec2<f32>, t_min: f32) -> SegHits {
    var out = SegHits(BIG, BIG, vec2<f32>(0.0), vec2<f32>(0.0));
    if (s.kind == 0u) {
        let a = vec2<f32>(s.p0, s.p1);
        let e = vec2<f32>(s.p2, s.p3) - a;
        let den = cross2(d, e);
        if (den == 0.0) { return out; }
        let ao = a - o;
        let t = cross2(ao, e) / den;
        let u = cross2(ao, d) / den;
        if (t > t_min && u >= 0.0 && u <= 1.0) {
            out.t0 = t;
            out.n0 = normalize(vec2<f32>(e.y, -e.x));
        }
        return out;
    }
    let c = vec2<f32>(s.p0, s.p1);
    let r = s.p2;
    let oc = o - c;
    let b = dot(oc, d);
    let cc = dot(oc, oc) - r * r;
    let disc = b * b - cc;
    if (disc < 0.0) { return out; }
    let sq = sqrt(disc);
    var sign = 1.0;
    if (s.p4 < 0.0) { sign = -1.0; }
    let ta = -b - sq;
    let tb = -b + sq;
    if (ta > t_min) {
        let p = oc + d * ta;
        if (on_arc(p, s.p3, s.p4)) { out.t0 = ta; out.n0 = p / r * sign; }
    }
    if (tb > t_min) {
        let p = oc + d * tb;
        if (on_arc(p, s.p3, s.p4)) {
            if (out.t0 >= BIG) { out.t0 = tb; out.n0 = p / r * sign; } else { out.t1 = tb; out.n1 = p / r * sign; }
        }
    }
    return out;
}

fn safe_inv(v: f32) -> f32 {
    if (abs(v) < 1e-20) { return select(-1e20, 1e20, v >= 0.0); }
    return 1.0 / v;
}

// The nearest surface from `pos` along `dir` within `t_max`; `id == NONE` when there is none that near, `OUTSIDE`
// when the path is outside the room.
fn next_hit(pos: vec2<f32>, dir: vec2<f32>, moment: f32, t_max: f32) -> Hit {
    // A hair of room: a path that has just met a wall can sit a rounding step beyond it.
    if (abs(pos.x) > P.half_w + WALL_SLACK || abs(pos.y) > P.half_h + WALL_SLACK) {
        return Hit(BIG, OUTSIDE, vec2<f32>(0.0), 9u);
    }
    var best = Hit(BIG, NONE, vec2<f32>(0.0), 9u);
    // Walls: left -1, right -2, bottom -3, top -4.
    if (dir.x != 0.0) {
        if (dir.x < 0.0) {
            consider(&best, max((-P.half_w - pos.x) / dir.x, 0.0), -1, vec2<f32>(1.0, 0.0), 0u);
        } else {
            consider(&best, max((P.half_w - pos.x) / dir.x, 0.0), -2, vec2<f32>(-1.0, 0.0), 0u);
        }
    }
    if (dir.y != 0.0) {
        if (dir.y < 0.0) {
            consider(&best, max((-P.half_h - pos.y) / dir.y, 0.0), -3, vec2<f32>(0.0, 1.0), 0u);
        } else {
            consider(&best, max((P.half_h - pos.y) / dir.y, 0.0), -4, vec2<f32>(0.0, -1.0), 0u);
        }
    }
    if (P.n_nodes > 0u) {
        let inv = vec2<f32>(safe_inv(dir.x), safe_inv(dir.y));
        var stack: array<u32, 32>;
        var top = 1u;
        stack[0] = 0u;
        loop {
            if (top == 0u) { break; }
            top = top - 1u;
            let node = nodes[stack[top]];
            let ta = (node.lo - pos) * inv;
            let tb = (node.hi - pos) * inv;
            let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), 0.0);
            let t1 = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), min(best.t + EPS_SAME, t_max));
            if (t0 > t1) { continue; }
            if (node.left >= 0) {
                if (top < 31u) {
                    stack[top] = u32(node.left);
                    stack[top + 1u] = u32(node.right);
                    top = top + 2u;
                }
                continue;
            }
            let i = u32(-node.left - 1);
            let pc = pieces[i];
            let x = pose_of(pc.pose_first, pc.pose_count, moment);
            let o = to_local(x, pos);
            let d = dir_local(x, dir);
            let rank = select(2u, 1u, pc.acting == 1u);
            for (var k = 0u; k < pc.seg_count; k = k + 1u) {
                let h = seg_hits(segs[pc.seg_first + k], o, d, EPS_MIN / x.scale);
                if (h.t0 < BIG) { consider(&best, h.t0 * x.scale, i32(i), dir_world(x, h.n0), rank); }
                if (h.t1 < BIG) { consider(&best, h.t1 * x.scale, i32(i), dir_world(x, h.n1), rank); }
            }
        }
    }
    if (best.t > t_max) {
        return Hit(BIG, NONE, vec2<f32>(0.0), 9u);
    }
    return best;
}

// Whether piece `i`'s closed outline holds the table point `p`.
fn piece_holds(i: u32, p: vec2<f32>, moment: f32) -> bool {
    let pc = pieces[i];
    let x = pose_of(pc.pose_first, pc.pose_count, moment);
    let o = to_local(x, p);
    var n = 0u;
    for (var k = 0u; k < pc.seg_count; k = k + 1u) {
        let h = seg_hits(segs[pc.seg_first + k], o, QUERY_DIR, 0.0);
        if (h.t0 < BIG) { n = n + 1u; }
        if (h.t1 < BIG) { n = n + 1u; }
    }
    return (n & 1u) == 1u;
}

// The see-through piece highest in the list holding `p`, or -1 for the room's air.
fn medium_at(p: vec2<f32>, moment: f32) -> i32 {
    var found = -1;
    if (P.n_nodes == 0u) { return found; }
    var stack: array<u32, 32>;
    var top = 1u;
    stack[0] = 0u;
    loop {
        if (top == 0u) { break; }
        top = top - 1u;
        let node = nodes[stack[top]];
        if (any(p < node.lo) || any(p > node.hi)) { continue; }
        if (node.left >= 0) {
            if (top < 31u) {
                stack[top] = u32(node.left);
                stack[top + 1u] = u32(node.right);
                top = top + 2u;
            }
            continue;
        }
        let i = -node.left - 1;
        if (pieces[i].see_through == 1u && (found < 0 || i < found) && piece_holds(u32(i), p, moment)) {
            found = i;
        }
    }
    return found;
}
