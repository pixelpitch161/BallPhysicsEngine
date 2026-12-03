// The drawing engines. One thread takes a root: one light, one sample of it (its wavelength offset, moment and lamp
// disc point) and one slice of its spread. Strips (`MODE_STRIPS`) trace the slice's two edges and its middle together
// and fill the strip between them, cutting it in two where the edges part and following both ways at glass; lines
// (`MODE_LINES`) send independent paths across the slice. Both share `path.wgsl`.

const STACK: u32 = 32u;
const MAX_DEPTH: u32 = 14u;
const MID_TOL_PX: f32 = 0.35;
const SPLIT_MIN_PX: f32 = 0.5;
const SUBLINE_PX: f32 = 0.75;
// Glass events (counted along the strip's middle) at which a strip may branch into two whole strips.
const SPLIT_EVENTS: u32 = 8u;
const BRANCH_LO: f32 = 0.02;
// Tasks one root may run for each wavelength lane at most; past it strips stop splitting and branching and finish
// as lone lines, so no root keeps the card busy for long (Windows resets a card whose work runs about two seconds).
// Counted per lane so the lane a strip keeps at a colour split can't use up its split-off lanes' share.
const LANE_BUDGET: u32 = 256u;
// Lone lines a strip that can't be split further is spread into, evenly across it.
const SPREAD_LINES: u32 = 8u;

var<private> g_lane_tasks: vec4<u32>;
// The medium a lamp's paths start in, once known (`NONE` before).
var<private> g_lamp_medium: i32;

// The most tasks any lane of `mask` has run, plus `extra`, within the budget.
fn budget_room(mask: u32, extra: u32) -> bool {
    var most = 0u;
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (((mask >> l) & 1u) == 1u) { most = max(most, g_lane_tasks[l]); }
    }
    return most + extra <= LANE_BUDGET && g_work < ROOT_WORK_SPLIT;
}

struct Sample { offset: f32, moment: f32, disc: vec2<f32>, rot: f32 }

struct Emit { pos: vec2<f32>, dir: vec2<f32>, weight: f32 }

fn sample_of(li: u32, s: u32) -> Sample {
    let fs = f32(s);
    let key = li * 7919u + s;
    return Sample(
        fract(fs * 0.7548776662 + rand3(P.pass_seed, li, 11u)),
        fract(fs * 0.5698402910 + rand3(P.pass_seed, li, 12u)),
        vec2<f32>(fract(fs * 0.6180339887 + rand3(P.pass_seed, li, 13u)), rand3(P.pass_seed, key, 14u)),
        rand3(P.pass_seed, key, 15u),
    );
}

// A soft edge's profile: 1 inside, falling smoothly to 0 over `soft` beyond `edge` (the distance past the hard edge).
fn soft_profile(edge: f32, soft: f32) -> f32 {
    if (edge <= 0.0) { return 1.0; }
    if (soft <= 0.0) { return 0.0; }
    let t = clamp(1.0 - edge / soft, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Whether a light's paths of one sample all start at one point (its disc or line point): lamps, spotlights, strips
// and panels.
fn from_a_point(l: Light) -> bool { return l.kind >= LIGHT_LAMP; }

// Where a light's path at spread `u` starts, which way it goes and its weight (1 on average over u).
fn emit(l: Light, x: XPose, u: f32, disc: vec2<f32>) -> Emit {
    if (l.kind == LIGHT_LAMP || l.kind == LIGHT_SPOT) {
        let r = l.radius * sqrt(disc.x);
        let b = TAU * disc.y;
        let at = to_world(x, vec2<f32>(r * cos(b), r * sin(b)));
        if (l.kind == LIGHT_LAMP) {
            let a = TAU * u;
            return Emit(at, vec2<f32>(cos(a), sin(a)), 1.0);
        }
        // A cone either side of the light's +x, its edge fading over `softness` radians.
        let span = 2.0 * (l.angle + l.softness);
        let a = (u - 0.5) * span;
        let weight = soft_profile(abs(a) - l.angle, l.softness) * span / max(2.0 * l.angle + l.softness, 1e-12);
        return Emit(at, dir_world(x, vec2<f32>(cos(a), sin(a))), weight);
    }
    if (l.kind == LIGHT_STRIP || l.kind == LIGHT_PANEL) {
        let at = to_world(x, vec2<f32>(0.0, (disc.x - 0.5) * l.width / x.scale));
        if (l.kind == LIGHT_STRIP) {
            let a = TAU * u;
            return Emit(at, vec2<f32>(cos(a), sin(a)), 1.0);
        }
        // A matt glow to the +x side: the sine of the angle even, so the light falls as its cosine.
        let sn = clamp(2.0 * u - 1.0, -1.0, 1.0);
        return Emit(at, dir_world(x, vec2<f32>(sqrt(max(1.0 - sn * sn, 0.0)), sn)), 1.0);
    }
    let w = l.width;
    var s = l.softness;
    if (l.kind == LIGHT_LASER) { s = 0.0; }
    if (l.kind == LIGHT_BEAM && l.rays > 1u) {
        // Rays: the width cut into 2N - 1 equal cells, the even ones lit, each ray's edges fading over the beam's
        // softness. The spread covers the rays only, an equal share each, so slices (a whole number to each ray)
        // never straddle a gap.
        let n = f32(l.rays);
        let cells = 2.0 * n - 1.0;
        let at = clamp(u * n, 0.0, n - 1e-6);
        let ray = floor(at);
        let f = at - ray;
        let xs = ((2.0 * ray + f) / cells - 0.5) * w;
        let e = clamp(s * cells / max(w, 1e-12), 0.0, 0.5);
        let inner = min(f, 1.0 - f);
        var profile = 1.0;
        if (e > 0.0 && inner < e) {
            let t = inner / e;
            profile = t * t * (3.0 - 2.0 * t);
        }
        return Emit(to_world(x, vec2<f32>(0.0, xs / x.scale)), dir_world(x, vec2<f32>(1.0, 0.0)), profile / (1.0 - e));
    }
    let span = w + 2.0 * s;
    let xs = (u - 0.5) * span;
    let edge = abs(xs) - w * 0.5;
    let weight = soft_profile(edge, s) * span / max(w + s, 1e-12);
    return Emit(to_world(x, vec2<f32>(0.0, xs / x.scale)), dir_world(x, vec2<f32>(1.0, 0.0)), weight);
}

// A path that starts outside the room moved along its way to where it enters it; `false` when it never does.
fn enter_room(pos: ptr<function, vec2<f32>>, dir: vec2<f32>) -> bool {
    let p = *pos;
    if (abs(p.x) <= P.half_w && abs(p.y) <= P.half_h) { return true; }
    let inv = vec2<f32>(safe_inv(dir.x), safe_inv(dir.y));
    let lo = vec2<f32>(-P.half_w, -P.half_h);
    let hi = vec2<f32>(P.half_w, P.half_h);
    let ta = (lo - p) * inv;
    let tb = (hi - p) * inv;
    let t0 = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), 0.0);
    let t1 = min(max(ta.x, tb.x), max(ta.y, tb.y));
    if (t0 > t1) { return false; }
    *pos = clamp(p + dir * t0, lo, hi);
    return true;
}

fn init_path(l: Light, u: f32, smp: Sample, lanes: vec4<f32>, mask: u32, scale: f32, seed: u32) -> Path {
    let x = pose_of(l.pose_first, l.pose_count, smp.moment);
    var uu = u;
    if (l.kind == LIGHT_LAMP || l.kind == LIGHT_STRIP) { uu = fract(u + smp.rot); }
    let e = emit(l, x, uu, smp.disc);
    var dens = l.power / f32(P.samples) * e.weight * scale;
    var p: Path;
    p.pos = e.pos;
    p.dir = normalize(e.dir);
    if (l.enter == 1u) {
        var at = p.pos;
        if (!enter_room(&at, p.dir)) { dens = 0.0; }
        p.pos = at;
    }
    p.dist = 0.0;
    p.lanes = lanes;
    p.mask = mask;
    p.energy = vec4<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (((mask >> k) & 1u) == 1u) { p.energy[k] = dens * 0.25; }
    }
    p.fs = 0.5;
    p.time = 0.0;
    p.moment = smp.moment;
    // A lamp's (spotlight's, strip's, panel's) paths of one sample all start at the same point, so in the same
    // medium: worked out once a thread.
    if (from_a_point(l) && g_lamp_medium != NONE) {
        p.medium = g_lamp_medium;
    } else {
        p.medium = medium_at(p.pos, p.moment);
        if (from_a_point(l)) { g_lamp_medium = p.medium; }
    }
    p.events = 0u;
    p.scatters = 0u;
    p.seed = seed;
    // The light the path started with, as its lanes' count times one lane's (exact, so a strip that keeps one lane
    // of four has exactly the start a one-lane strip traced from the light has).
    p.start = dens * 0.25 * f32(countOneBits(mask));
    return p;
}

// Lone paths waiting to be followed. They are followed in one place (`trace_main`), so the card's program holds a
// single copy of `follow`: every copy is inlined in full, and six of them made the program take minutes to build.
const JOB_LINE_SURF: u32 = 1u;
const JOB_FROSTED: u32 = 2u;
const JOB_WHITE: u32 = 3u;
const JOB_SMOKE: u32 = 4u;
const JOB_ROOT_LINES: u32 = 5u;
const JOB_SPREAD: u32 = 6u;
const JOBS: u32 = 4u;

// A job is 18 vectors in one flat private array (plain vectors rather than nested structs, for the cards' compilers):
// 0 kind, count and the two hits' ranks; 1-6 and 7-12 the paths at the strip's two edges; 13, 14 the hits; 15 the
// facings; 16, 17 the kind's numbers (line: scale, salt; frosted and white: share, root seed, albedo; smoke: share,
// root seed, density, then the lengths along the two edges).
const JOB_VECS: u32 = 18u;

var<private> g_job_words: array<vec4<f32>, 72>;
var<private> g_job_count: u32;

fn put_path(at: u32, p: Path) {
    g_job_words[at] = vec4<f32>(p.pos, p.dir);
    g_job_words[at + 1u] = p.lanes;
    g_job_words[at + 2u] = p.energy;
    g_job_words[at + 3u] = vec4<f32>(bitcast<f32>(p.mask), p.fs, p.time, bitcast<f32>(p.medium));
    g_job_words[at + 4u] = vec4<f32>(bitcast<f32>(p.events), bitcast<f32>(p.scatters), p.moment, bitcast<f32>(p.seed));
    g_job_words[at + 5u] = vec4<f32>(p.start, p.dist, 0.0, 0.0);
}

fn get_path(at: u32) -> Path {
    let v0 = g_job_words[at];
    let v3 = g_job_words[at + 3u];
    let v4 = g_job_words[at + 4u];
    var p: Path;
    p.pos = v0.xy;
    p.dir = v0.zw;
    p.lanes = g_job_words[at + 1u];
    p.energy = g_job_words[at + 2u];
    p.mask = bitcast<u32>(v3.x);
    p.fs = v3.y;
    p.time = v3.z;
    p.medium = bitcast<i32>(v3.w);
    p.events = bitcast<u32>(v4.x);
    p.scatters = bitcast<u32>(v4.y);
    p.moment = v4.z;
    p.seed = bitcast<u32>(v4.w);
    p.start = g_job_words[at + 5u].x;
    p.dist = g_job_words[at + 5u].y;
    return p;
}

fn get_hit(at: u32, rank: u32) -> Hit {
    let v = g_job_words[at];
    return Hit(v.x, bitcast<i32>(v.y), v.zw, rank);
}

fn add_job(kind: u32, n: u32, a: Path, b: Path, ha: Hit, hb: Hit, fa: vec2<f32>, fb: vec2<f32>, x: vec4<f32>,
           y: vec4<f32>) {
    if (g_job_count >= JOBS) { return; }
    let at = g_job_count * JOB_VECS;
    g_job_words[at] = vec4<f32>(bitcast<f32>(kind), bitcast<f32>(n), bitcast<f32>(ha.rank), bitcast<f32>(hb.rank));
    put_path(at + 1u, a);
    put_path(at + 7u, b);
    g_job_words[at + 13u] = vec4<f32>(ha.t, bitcast<f32>(ha.id), ha.normal);
    g_job_words[at + 14u] = vec4<f32>(hb.t, bitcast<f32>(hb.id), hb.normal);
    g_job_words[at + 15u] = vec4<f32>(fa, fb);
    g_job_words[at + 16u] = x;
    g_job_words[at + 17u] = y;
    g_job_count = g_job_count + 1u;
}

fn job_kind(job: u32) -> u32 { return bitcast<u32>(g_job_words[job * JOB_VECS].x); }
fn job_count(job: u32) -> u32 { return bitcast<u32>(g_job_words[job * JOB_VECS].y); }

fn e_none() -> Path {
    var p: Path;
    return p;
}

fn no_hit() -> Hit { return Hit(0.0, NONE, vec2<f32>(0.0), 0u); }

// `SPREAD_LINES` lone paths spread evenly across a strip from where its edges `a` and `b` are now, carrying its
// light (`wu`) on from there: the fallback when a strip can't be split any further.
fn spread_lines(a: Path, b: Path, wu: f32, root_seed: u32) {
    add_job(JOB_SPREAD, SPREAD_LINES, a, b, no_hit(), no_hit(), vec2<f32>(0.0), vec2<f32>(0.0),
            vec4<f32>(wu, bitcast<f32>(root_seed), 0.0, 0.0), vec4<f32>(0.0));
}

// The same, from a surface it has reached.
fn lines_from_surface(p: Path, hit: Hit, scale: f32, salt: u32) {
    add_job(JOB_LINE_SURF, 1u, p, p, hit, hit, vec2<f32>(0.0), vec2<f32>(0.0), vec4<f32>(scale, f32(salt), 0.0, 0.0),
            vec4<f32>(0.0));
}

// `count` lone paths from across a strip's segment end: through frosted glass (each its own tilt and choice) or
// scattered off a white surface.
fn spawn_at_surface(a: Path, b: Path, ha: Hit, hb: Hit, sa: Surf, sb: Surf, wu: f32, root_seed: u32, white: bool) {
    if (white && a.scatters >= P.scatter_budget) { return; }
    let kind = select(JOB_FROSTED, JOB_WHITE, white);
    add_job(kind, max(P.scatter_samples, 1u), a, b, ha, hb, sa.facing, sb.facing,
            vec4<f32>(wu, bitcast<f32>(root_seed), sa.albedo, 0.0), vec4<f32>(0.0));
}

// The light a strip loses to smoke along its next segments (lengths `la`, `lb`), sent on as lone scattered paths.
fn spawn_smoke(a: Path, b: Path, la: f32, lb: f32, density: f32, wu: f32, root_seed: u32) {
    add_job(JOB_SMOKE, max(P.scatter_samples, 1u), a, b, no_hit(), no_hit(), vec2<f32>(0.0), vec2<f32>(0.0),
            vec4<f32>(wu, bitcast<f32>(root_seed), density, 0.0), vec4<f32>(la, lb, 0.0, 0.0));
}

// Lone path `i` of job `j`; false when it carries nothing.
fn job_path(job: u32, i: u32, l: Light, smp: Sample, lanes: vec4<f32>, a0: f32, b0: f32, root_seed: u32,
            q: ptr<function, Path>) -> bool {
    let at = job * JOB_VECS;
    let head = g_job_words[at];
    let kind = bitcast<u32>(head.x);
    let n = bitcast<u32>(head.y);
    let x = g_job_words[at + 16u];
    let y = g_job_words[at + 17u];
    let ha = get_hit(at + 13u, bitcast<u32>(head.z));
    let hb = get_hit(at + 14u, bitcast<u32>(head.w));
    if (kind == JOB_ROOT_LINES) {
        let u = a0 + (b0 - a0) * (f32(i) + rand3(root_seed, i, 21u)) / f32(n);
        *q = init_path(l, u, smp, lanes, 15u, (b0 - a0) / f32(n), pcg(root_seed ^ pcg(i + 1u)));
        return true;
    }
    let a = get_path(at + 1u);
    if (kind == JOB_LINE_SURF) {
        *q = a;
        (*q).energy = (*q).energy * x.x;
        (*q).seed = pcg((*q).seed ^ pcg(u32(x.y)));
        (*q).start = total(*q);
        return lone_surface(q, ha);
    }
    let b = get_path(at + 7u);
    let faces = g_job_words[at + 15u];
    let wu = x.x;
    let seed = bitcast<u32>(x.y);
    let f = (f32(i) + rand3(seed, a.events * 131u + i, SALT_SPAWN_AT)) / f32(n);
    *q = a;
    if (kind == JOB_SMOKE) {
        let density = x.z;
        let len = mix(y.x, y.y, f);
        let lost = 1.0 - exp(-density * len);
        if (lost <= 0.0) { return false; }
        (*q).seed = pcg(seed ^ pcg(i + 7717u * (a.events + 1u)));
        let v = rnd(*q, SALT_FLIGHT);
        let s = -log(1.0 - v * lost) / density;
        let dir = normalize(mix(a.dir, b.dir, f));
        (*q).pos = mix(a.pos, b.pos, f) + dir * s;
        (*q).dir = smoke_turn(dir, rnd(*q, SALT_SCATTER_DIR));
        (*q).energy = mix(a.energy, b.energy, f) * (wu * lost / f32(n));
        (*q).scatters = 1u;
        (*q).events = a.events + 1u;
        (*q).start = total(*q);
        return true;
    }
    (*q).pos = mix(a.pos, b.pos, f);
    (*q).dir = normalize(mix(a.dir, b.dir, f));
    (*q).energy = mix(a.energy, b.energy, f) * (wu / f32(n));
    (*q).seed = pcg(seed ^ pcg(i + 40503u * (a.events + 1u)));
    if (kind == JOB_SPREAD) {
        (*q).start = total(*q);
        return true;
    }
    if (kind == JOB_WHITE) {
        let facing = normalize(mix(faces.xy, faces.zw, f));
        (*q).energy = (*q).energy * x.z;
        (*q).dir = white_dir(facing, rnd(*q, SALT_SCATTER_DIR));
        (*q).scatters = a.scatters + 1u;
        (*q).events = a.events + 1u;
        (*q).start = total(*q);
        return true;
    }
    (*q).start = total(*q);
    let hit = Hit(0.0, ha.id, normalize(mix(ha.normal, hb.normal, f)), ha.rank);
    return lone_surface(q, hit);
}

// Fills the strip between two edges' segments with sub-lines no more than `SUBLINE_PX` apart, the light shared
// evenly, so a strip is brighter where it narrows. `wu` is the slice's share of the spread. Written as records of
// `REC_SUBLINES` sub-lines each, for the fill pass to share out.
fn fill(ta: Trip, tb: Trip, wu: f32) {
    let w = max(length(ta.a - tb.a), length(ta.b - tb.b)) / P.pixel;
    let k = u32(clamp(ceil(w / SUBLINE_PX), 1.0, 4096.0));
    let share = wu / f32(k);
    // When the first and last sub-lines walk the same axis the same way, every sub-line between does (each is a blend
    // of the two), and the fill pass takes them all as one record. Edges that run opposite ways along that axis (a
    // wide beam closing to a focus) turn the middle sub-lines onto the other axis.
    let f0 = 0.5 / f32(k);
    let f1 = 1.0 - f0;
    let d0 = mix(ta.b, tb.b, f0) - mix(ta.a, tb.a, f0);
    let d1 = mix(ta.b, tb.b, f1) - mix(ta.a, tb.a, f1);
    let m = select(0u, 1u, abs(d0.y) > abs(d0.x));
    if (m == select(0u, 1u, abs(d1.y) > abs(d1.x)) && d0[m] * d1[m] > 0.0) {
        put_record(REC_QUAD, 0u, k, k, share, ta.a, ta.b, tb.a, tb.b, ta.ca, tb.ca, ta.keep, tb.keep);
        return;
    }
    for (var j = 0u; j < k; j = j + REC_SUBLINES) {
        put_record(REC_QUAD, j, min(j + REC_SUBLINES, k), k, share, ta.a, ta.b, tb.a, tb.b, ta.ca, tb.ca, ta.keep, tb.keep);
    }
}

// The share of each lane's light a clear glass surface reflects (`s` prepared for the path's first lane).
fn lane_reflectance(p: Path, s: Surf) -> vec4<f32> {
    var out = vec4<f32>(0.0);
    let cos_i = -dot(p.dir, s.facing);
    if (s.half == 1u) {
        for (var l = 0u; l < 4u; l = l + 1u) { if (lane_on(p, l)) { out[l] = s.r; } }
        return out;
    }
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(p, l)) {
            let f = fresnel(index_of(p.medium, p.lanes[l], p.pos, p.moment), index_of(s.after, p.lanes[l], p.pos, p.moment), cos_i);
            out[l] = p.fs * f.x + (1.0 - p.fs) * f.y;
        }
    }
    return out;
}

// A strip to follow. `sp` marks the glass events (by number) where the strip branched and `ch` which way this one
// went there; events before `n` replay the parent (no new branches there). `draw_from` counts half-steps: step `k`'s
// segment is drawn when `2k >= draw_from` and its surface when `2k + 1 >= draw_from`.
struct Task { a: f32, b: f32, ch: vec2<u32>, sp: vec2<u32>, n: u32, draw_from: u32, mask: u32, depth: u32, slot: u32 }

// Saved strips. A reflected strip that branched off at glass would otherwise be traced again from the light to the
// glass (four in ten of a Lighthouse root's work); instead its three paths, already reflected, are saved here when it
// is made and it goes on from them. They are the same numbers the trace from the light would reach, so the picture is
// the same either way. A strip made while every slot is taken is traced from the light as before.
const CP_SLOTS: u32 = 8u;
// Three float vectors a path (position and direction; light; fs, time, start) and one of whole numbers (medium,
// events, scatters), three paths, and the step the strip had reached. Whole numbers are kept apart from floats: a
// whole number carried as a float's bits can be flushed to zero on the way.
const CP_VECS: u32 = 9u;
const NO_SLOT: u32 = 0xffffffffu;
var<private> g_cp: array<vec4<f32>, 72>;
var<private> g_cpu: array<vec4<u32>, 32>;
var<private> g_cp_free: u32;

fn cp_take() -> u32 {
    if (g_cp_free == 0u || (P.options & OPT_NO_SAVED) != 0u) { return NO_SLOT; }
    let s = firstTrailingBit(g_cp_free);
    g_cp_free = g_cp_free & ~(1u << s);
    return s;
}

fn cp_free(slot: u32) {
    if (slot != NO_SLOT) { g_cp_free = g_cp_free | (1u << slot); }
}

fn cp_put(slot: u32, j: u32, p: Path) {
    let at = slot * CP_VECS + 3u * j;
    g_cp[at] = vec4<f32>(p.pos, p.dir);
    g_cp[at + 1u] = p.energy;
    g_cp[at + 2u] = vec4<f32>(p.fs, p.time, p.start, p.dist);
    let v = g_cpu[slot * 4u + j];
    g_cpu[slot * 4u + j] = vec4<u32>(bitcast<u32>(p.medium), p.events, p.scatters, v.w);
}

fn cp_get(slot: u32, j: u32, lanes: vec4<f32>, mask: u32, moment: f32, seed: u32) -> Path {
    let at = slot * CP_VECS + 3u * j;
    var p: Path;
    let v0 = g_cp[at];
    let v2 = g_cp[at + 2u];
    let w = g_cpu[slot * 4u + j];
    p.pos = v0.xy;
    p.dir = v0.zw;
    p.energy = g_cp[at + 1u];
    p.lanes = lanes;
    p.mask = mask;
    p.fs = v2.x;
    p.time = v2.y;
    p.start = v2.z;
    p.dist = v2.w;
    p.medium = bitcast<i32>(w.x);
    p.events = w.y;
    p.scatters = w.z;
    p.moment = moment;
    p.seed = seed;
    return p;
}

// Saves the strip `e` reflected at clear glass (`sf` prepared for it; `every_lane`: each lane keeps its own share)
// for a reflected branch made at step `k`; the slot, or `NO_SLOT` when none is free.
fn save_reflected(e: ptr<function, array<Path, 3>>, sf: ptr<function, array<Surf, 3>>, every_lane: bool, k: u32) -> u32 {
    let slot = cp_take();
    if (slot == NO_SLOT) { return slot; }
    for (var j = 0u; j < 3u; j = j + 1u) {
        var pe = (*e)[j];
        let s = (*sf)[j];
        if (every_lane) { pe.energy = pe.energy * lane_reflectance(pe, s); } else { pe.energy = pe.energy * s.r; }
        glass_apply(&pe, s, s.facing, s.rs, s.r, true);
        pe.events = pe.events + 1u;
        cp_put(slot, j, pe);
    }
    g_cpu[slot * 4u + 3u] = vec4<u32>(k, 0u, 0u, 0u);
    return slot;
}

fn bit_of(v: vec2<u32>, i: u32) -> bool {
    let j = min(i, 63u);
    return ((v[j / 32u] >> (j % 32u)) & 1u) == 1u;
}

fn with_bit(v: vec2<u32>, i: u32) -> vec2<u32> {
    let j = min(i, 63u);
    var o = v;
    o[j / 32u] = o[j / 32u] | (1u << (j % 32u));
    return o;
}

// Russian roulette for the strip as one, below 5% of its starting light. The draw is hashed from the root and the
// event number, so a strip re-traced from the light makes the same draw at the same event, and it never takes a
// choice bit (a re-traced half whose light sits on the other side of the floor would shift every later bit).
fn strip_roulette(e: ptr<function, array<Path, 3>>, root_seed: u32) -> bool {
    var now = 0.0;
    var start = 0.0;
    for (var i = 0u; i < 3u; i = i + 1u) {
        now = now + total((*e)[i]);
        start = start + (*e)[i].start;
    }
    let floor_e = ROULETTE_BELOW * start;
    if (now >= floor_e || now <= 0.0) { return now > 0.0; }
    let q = now / floor_e;
    if (rand3(root_seed, (*e)[2].events, SALT_ROULETTE) >= q) { return false; }
    for (var k = 0u; k < 3u; k = k + 1u) { (*e)[k].energy = (*e)[k].energy / q; }
    return true;
}

fn push(stack: ptr<function, array<Task, 32>>, top: ptr<function, u32>, t: Task) {
    if (*top < STACK) {
        (*stack)[*top] = t;
        *top = *top + 1u;
    } else {
        cp_free(t.slot);
    }
}

fn set_mask(p: ptr<function, Path>, mask: u32) {
    // The light it started with, for the lanes it keeps (so its roulette floor is that of a strip of those lanes).
    (*p).start = (*p).start * f32(countOneBits(mask)) / f32(max(countOneBits((*p).mask), 1u));
    (*p).mask = mask;
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (((mask >> k) & 1u) == 0u) { (*p).energy[k] = 0.0; }
    }
}

// Follows one task: a strip between spreads `t.a` and `t.b`, its edges and middle held as `e[0]`, `e[1]`, `e[2]` so
// each step's tracing code appears once in the program. Draws from half-step `t.draw_from` on (earlier steps replay
// the parent's path: its branches by the task's bits, every other choice by the same hashed draw).
fn run_task(t: Task, l: Light, smp: Sample, lanes: vec4<f32>, root_seed: u32, stack: ptr<function, array<Task, 32>>,
            top: ptr<function, u32>) {
    if (P.mode == MODE_LINES) {
        add_job(JOB_ROOT_LINES, max(P.paths_per_root, 1u), e_none(), e_none(), no_hit(), no_hit(), vec2<f32>(0.0),
                vec2<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
        return;
    }
    let um = 0.5 * (t.a + t.b);
    let wu = t.b - t.a;
    var e: array<Path, 3>;
    var hit: array<Hit, 3>;
    var trip: array<Trip, 3>;
    var sf: array<Surf, 3>;
    var end: array<vec2<f32>, 3>;
    var us = vec3<f32>(t.a, t.b, um);
    var k = 0u;
    if (t.slot != NO_SLOT) {
        // A reflected strip saved when it branched off: go on from just past the glass.
        for (var i = 0u; i < 3u; i = i + 1u) { e[i] = cp_get(t.slot, i, lanes, t.mask, smp.moment, root_seed); }
        k = g_cpu[t.slot * 4u + 3u].x + 1u;
        cp_free(t.slot);
        if (!strip_roulette(&e, root_seed)) { return; }
    } else {
        for (var i = 0u; i < 3u; i = i + 1u) { e[i] = init_path(l, us[i], smp, lanes, t.mask, 1.0, root_seed); }
    }
    var ch = t.ch;
    var sp = t.sp;
    var mask = t.mask;
    let guard = 4u * P.max_events + 64u;
    loop {
        if (k > guard || e[0].events >= P.max_events || !work_left()) { break; }
        g_work = g_work + 3u;
        if (total(e[0]) <= 0.0 && total(e[1]) <= 0.0 && total(e[2]) <= 0.0) { break; }
        let drawing = 2u * k >= t.draw_from;
        let drawing_surf = 2u * k + 1u >= t.draw_from;
        // Events before this one are known to the strip's children.
        let known = max(t.n, e[2].events);
        if (is_graded(e[0].medium) || is_graded(e[1].medium)) {
            if (drawing) { spread_lines(e[0], e[1], wu, root_seed); }
            break;
        }
        var lost = false;
        for (var i = 0u; i < 3u; i = i + 1u) {
            hit[i] = next_hit(e[i].pos, e[i].dir, e[i].moment, BIG);
            if (hit[i].id < -4) { lost = true; }
            end[i] = e[i].pos + e[i].dir * hit[i].t;
        }
        if (lost) { break; }
        let width_px = max(length(e[0].pos - e[1].pos), length(end[0] - end[1])) / P.pixel;
        let room = budget_room(mask, *top + 2u);
        let splittable = width_px > SPLIT_MIN_PX && t.depth < MAX_DEPTH && *top + 2u <= STACK && room;
        // Children that draw this step's segment on; this step's surface on; the next step on.
        let from_here = select(t.draw_from, 2u * k, drawing);
        let from_surf = select(t.draw_from, 2u * k + 1u, drawing_surf);
        var matched = hit[0].id == hit[1].id && hit[0].id == hit[2].id
            && length(end[2] - 0.5 * (end[0] + end[1])) / P.pixel <= MID_TOL_PX;
        let ta = total(e[0]);
        let tb = total(e[1]);
        if (matched && abs(total(e[2]) - 0.5 * (ta + tb)) > 0.02 * max(max(ta, tb), 1e-30)) { matched = false; }
        // While replaying, the parent matched here: a half that parts from it only shows once it draws.
        if (!matched && drawing) {
            if (splittable) {
                push(stack, top, Task(t.a, um, ch, sp, known, from_here, mask, t.depth + 1u, NO_SLOT));
                push(stack, top, Task(um, t.b, ch, sp, known, from_here, mask, t.depth + 1u, NO_SLOT));
            } else if (drawing) {
                spread_lines(e[0], e[1], wu, root_seed);
            }
            break;
        }
        let density = medium_density(e[0].medium);
        if (density > 0.0 && drawing && P.scatter_budget > 0u) {
            if (g_job_count + 3u > JOBS && *top < STACK) {
                // The lone paths waiting fill the queue: go on later as a task that draws from this segment.
                push(stack, top, Task(t.a, t.b, ch, sp, known, 2u * k, mask, t.depth, NO_SLOT));
                break;
            }
            spawn_smoke(e[0], e[1], hit[0].t, hit[1].t, density, wu, root_seed);
        }
        for (var i = 0u; i < 3u; i = i + 1u) {
            // A copy: naga's SPIR-V writer can't pass a pointer into a local array by a varying index.
            var pe = e[i];
            trip[i] = travel(&pe, hit[i].t, density);
            e[i] = pe;
            sf[i] = surf_prepare(e[i], hit[i]);
        }
        if (drawing) { fill(trip[0], trip[1], wu); }
        let next_from = select(t.draw_from, 2u * k + 2u, drawing_surf);
        let what = sf[0].what;
        if (what != sf[1].what || what != sf[2].what) {
            if (splittable) {
                // The halves draw this surface (its glow, its scattered light) but not the segment drawn above.
                push(stack, top, Task(t.a, um, ch, sp, known, from_surf, mask, t.depth + 1u, NO_SLOT));
                push(stack, top, Task(um, t.b, ch, sp, known, from_surf, mask, t.depth + 1u, NO_SLOT));
            } else if (drawing_surf) {
                lines_from_surface(e[0], hit[0], wu * 0.5, 1u);
                lines_from_surface(e[1], hit[1], wu * 0.5, 2u);
            }
            break;
        }
        if (what == S_FROSTED) {
            if (drawing_surf) { spawn_at_surface(e[0], e[1], hit[0], hit[1], sf[0], sf[1], wu, root_seed, false); }
            break;
        }
        if (sf[0].catch_share > 0.0) {
            if (drawing_surf) {
                deposit_spread(end[0], end[1], (xyz_of(e[0]) + xyz_of(e[1])) * (0.5 * wu * sf[0].catch_share));
            }
            let keep = 1.0 - sf[0].catch_share;
            for (var i = 0u; i < 3u; i = i + 1u) { e[i].energy = e[i].energy * keep; }
        }
        if (what == S_LEAVE || what == S_ABSORB) { break; }
        if (what == S_PASS) {
            for (var i = 0u; i < 3u; i = i + 1u) { e[i].medium = sf[i].after; }
            k = k + 1u;
            continue;
        }
        if (what == S_WHITE) {
            if (drawing_surf) {
                deposit_spread(end[0], end[1], (xyz_of(e[0]) + xyz_of(e[1])) * (0.5 * wu * sf[0].glow));
                spawn_at_surface(e[0], e[1], hit[0], hit[1], sf[0], sf[1], wu, root_seed, true);
            }
            break;
        }
        if (what == S_MIRROR) {
            for (var i = 0u; i < 3u; i = i + 1u) {
                var pe = e[i];
                mirror_apply(&pe, sf[i]);
                e[i] = pe;
                e[i].events = e[i].events + 1u;
            }
            if (!strip_roulette(&e, root_seed)) { break; }
            k = k + 1u;
            continue;
        }
        // Clear glass. Light that passes bends each lane its own way, so lanes that bend apart become tasks of their
        // own (this one keeps the first); light that reflects goes the same way at every wavelength, so a reflected
        // strip keeps all its lanes.
        let ev = e[2].events;
        let replay = ev < t.n && ev < SPLIT_EVENTS && bit_of(sp, ev);
        var reflect = false;
        var split = false;
        var every_lane = false;
        if (sf[2].dispersive == 1u && countOneBits(mask) > 1u) {
            let p0 = sf[2].r;
            let lanes_extra = countOneBits(mask) - 1u;
            let branch_here = !replay && ev >= t.n && ev < SPLIT_EVENTS && p0 >= BRANCH_LO && p0 <= 1.0 - BRANCH_LO
                && *top + lanes_extra + 1u <= STACK && budget_room(mask, *top + lanes_extra + 1u);
            if (replay && bit_of(ch, ev)) {
                // The reflected strip of a strip that branched here: every lane reflects together.
                split = true;
                reflect = true;
                every_lane = true;
            } else {
                if (*top + lanes_extra > STACK || !budget_room(mask, *top + lanes_extra)) {
                    // No room for the lanes' own tasks: each edge goes on as lone lines, every lane its own way.
                    if (drawing_surf) {
                        lines_from_surface(e[0], hit[0], wu * 0.5, 1u);
                        lines_from_surface(e[1], hit[1], wu * 0.5, 2u);
                    }
                    break;
                }
                // Lanes that bend apart decide for themselves where this strip made no choice; where it branched,
                // they replay its choice (they pass).
                var lane_n = known;
                if (branch_here) {
                    sp = with_bit(sp, ev);
                    let slot = save_reflected(&e, &sf, true, k);
                    push(stack, top, Task(t.a, t.b, with_bit(ch, ev), sp, ev + 1u, next_from, mask, t.depth, slot));
                }
                if (branch_here || replay) {
                    split = true;
                    lane_n = ev + 1u;
                }
                let h = hero(e[2]);
                for (var l2 = 0u; l2 < 4u; l2 = l2 + 1u) {
                    if (l2 != h && ((mask >> l2) & 1u) == 1u) {
                        push(stack, top, Task(t.a, t.b, ch, sp, lane_n, next_from, 1u << l2, t.depth, NO_SLOT));
                    }
                }
                mask = 1u << h;
                for (var i = 0u; i < 3u; i = i + 1u) {
                    var pe = e[i];
                    set_mask(&pe, mask);
                    e[i] = pe;
                    sf[i] = surf_prepare(e[i], hit[i]);
                }
            }
        }
        let p = sf[2].r;
        if (every_lane) {
            // Each lane keeps its own share of the reflected light.
            for (var j = 0u; j < 3u; j = j + 1u) { e[j].energy = e[j].energy * lane_reflectance(e[j], sf[j]); }
        } else if (split) {
            for (var j = 0u; j < 3u; j = j + 1u) { e[j].energy = e[j].energy * (1.0 - sf[j].r); }
        } else if (p >= 1.0) {
            reflect = true;
        } else if (p > 0.0) {
            if (replay) {
                // The parent branched here: go the way this task was given.
                split = true;
                reflect = bit_of(ch, ev);
            } else if (ev >= t.n && ev < SPLIT_EVENTS && p >= BRANCH_LO && p <= 1.0 - BRANCH_LO && *top < STACK && room) {
                split = true;
                sp = with_bit(sp, ev);
                let slot = save_reflected(&e, &sf, false, k);
                push(stack, top, Task(t.a, t.b, with_bit(ch, ev), sp, ev + 1u, next_from, mask, t.depth, slot));
            } else {
                reflect = rand3(root_seed, ev, SALT_CHOICE) < p;
            }
            for (var j = 0u; j < 3u; j = j + 1u) {
                let r = sf[j].r;
                if (split) {
                    e[j].energy = e[j].energy * select(1.0 - r, r, reflect);
                } else {
                    e[j].energy = e[j].energy * select((1.0 - r) / (1.0 - p), r / p, reflect);
                }
            }
        }
        for (var i = 0u; i < 3u; i = i + 1u) {
            var pe = e[i];
            glass_apply(&pe, sf[i], sf[i].facing, sf[i].rs, sf[i].r, reflect);
            e[i] = pe;
            e[i].events = e[i].events + 1u;
        }
        if (!strip_roulette(&e, root_seed)) { break; }
        k = k + 1u;
    }
}

// Handing work on. A root runs on one thread, and a thread alone is slow, so a root with much more work than most
// would keep the whole batch waiting. A thread that has done `HAND_ON` work and has two or more tasks waiting writes
// them all out (after the records, `SPILL_WORDS` words each) and stops; the next relay pass runs each on a thread of
// its own, and so on until none are left. A task handed on carries everything its root's thread would have had: the
// root (which gives the light, the sample and the seeds), the work and task counts so far, its own record seed
// sequence, and its saved strip. Each task handed on goes on from its thread's counts, so the work budgets
// (`ROOT_WORK_SPLIT`, `ROOT_WORK_MOST`) count along each branch: a root that stays under them does the same work as
// on one thread, and one that reaches them may do more (its later branches split and go on where one thread would
// have stopped: more light, never less). The total is bounded by the record and hand-on room (the processor sends a
// lone root that overflows it again with hand-ons off). The picture is the one thread's, but for that, strips the
// full stack of one thread could not split (a fresh thread has room) and saved strips a full set of slots sent back
// to the light (the same numbers but for rounding).
const HAND_ON: u32 = 64u;
// Hand-ons one root's work passes through at most; past it a task finishes on its thread. Each hand-on needs a relay
// pass, so this stays below the processor's `RELAY_MOST` (64, `engine.rs`) and no task is left waiting.
const HAND_ON_DEPTH: u32 = 48u;
// root, task (a, b, ch, sp, n, draw_from, mask, depth, slot or not), seed sequence, work, lane tasks, hand-ons, the
// saved strip's step, three paths of three float vectors and three whole numbers each.
const SPILL_WORDS: u32 = 68u;
const SPILL_CP: u32 = 20u;
const SPILL_CPU: u32 = 56u;

var<private> g_hand_ons: u32;

fn spill_at(e: u32) -> u32 { return P.record_cap * REC_WORDS + e * SPILL_WORDS; }

fn spill_task(root: u32, t: Task, dither: u32) {
    let e = atomicAdd(&counters[C_SPILLS], 1u);
    if (e >= P.spill_cap) { cp_free(t.slot); return; }
    let b = spill_at(e);
    out_words[b] = root;
    out_words[b + 1u] = bitcast<u32>(t.a);
    out_words[b + 2u] = bitcast<u32>(t.b);
    out_words[b + 3u] = t.ch.x;
    out_words[b + 4u] = t.ch.y;
    out_words[b + 5u] = t.sp.x;
    out_words[b + 6u] = t.sp.y;
    out_words[b + 7u] = t.n;
    out_words[b + 8u] = t.draw_from;
    out_words[b + 9u] = t.mask;
    out_words[b + 10u] = t.depth;
    out_words[b + 11u] = select(0u, 1u, t.slot != NO_SLOT);
    out_words[b + 12u] = dither;
    out_words[b + 13u] = g_work;
    for (var l = 0u; l < 4u; l = l + 1u) { out_words[b + 14u + l] = g_lane_tasks[l]; }
    out_words[b + 18u] = g_hand_ons + 1u;
    if (t.slot != NO_SLOT) {
        out_words[b + 19u] = g_cpu[t.slot * 4u + 3u].x;
        for (var v = 0u; v < CP_VECS; v = v + 1u) {
            let f = g_cp[t.slot * CP_VECS + v];
            for (var c = 0u; c < 4u; c = c + 1u) { out_words[b + SPILL_CP + 4u * v + c] = bitcast<u32>(f[c]); }
        }
        for (var j = 0u; j < 3u; j = j + 1u) {
            let w = g_cpu[t.slot * 4u + j];
            for (var c = 0u; c < 3u; c = c + 1u) { out_words[b + SPILL_CPU + 3u * j + c] = w[c]; }
        }
        cp_free(t.slot);
    }
}

// Takes handed-on task `e` back: its root, and the task with its saved strip (if any) in slot 0.
fn take_spilled(e: u32, t: ptr<function, Task>) -> u32 {
    let b = spill_at(e);
    let root = out_words[b];
    var slot = NO_SLOT;
    if (out_words[b + 11u] == 1u) {
        slot = cp_take();
        g_cpu[slot * 4u + 3u] = vec4<u32>(out_words[b + 19u], 0u, 0u, 0u);
        for (var v = 0u; v < CP_VECS; v = v + 1u) {
            var f = vec4<f32>(0.0);
            for (var c = 0u; c < 4u; c = c + 1u) { f[c] = bitcast<f32>(out_words[b + SPILL_CP + 4u * v + c]); }
            g_cp[slot * CP_VECS + v] = f;
        }
        for (var j = 0u; j < 3u; j = j + 1u) {
            var w = vec4<u32>(0u);
            for (var c = 0u; c < 3u; c = c + 1u) { w[c] = out_words[b + SPILL_CPU + 3u * j + c]; }
            g_cpu[slot * 4u + j] = w;
        }
    }
    *t = Task(bitcast<f32>(out_words[b + 1u]), bitcast<f32>(out_words[b + 2u]),
              vec2<u32>(out_words[b + 3u], out_words[b + 4u]), vec2<u32>(out_words[b + 5u], out_words[b + 6u]),
              out_words[b + 7u], out_words[b + 8u], out_words[b + 9u], out_words[b + 10u], slot);
    g_dither = out_words[b + 12u];
    g_work = out_words[b + 13u];
    for (var l = 0u; l < 4u; l = l + 1u) { g_lane_tasks[l] = out_words[b + 14u + l]; }
    g_hand_ons = out_words[b + 18u];
    return root;
}

// The tracing pass: the batch's roots (relay pass 0), then the tasks handed on by the pass before.
@compute @workgroup_size(64)
fn trace_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let relay = atomicLoad(&counters[C_PASS]);
    g_cp_free = (1u << CP_SLOTS) - 1u;
    g_lane_tasks = vec4<u32>(0u);
    g_job_count = 0u;
    g_work = 0u;
    g_hand_ons = 0u;
    g_lamp_medium = NONE;
    var first: Task;
    var root = 0u;
    if (relay == 0u) {
        root = P.root_offset + gid.x;
        if (gid.x >= P.batch_roots || root >= P.total_roots) { return; }
    } else {
        let e = atomicLoad(&counters[C_FROM]) + gid.x;
        if (e >= atomicLoad(&counters[C_TO])) { return; }
        root = take_spilled(e, &first);
    }
    var li = 0u;
    for (var i = 0u; i < P.n_lights; i = i + 1u) {
        let l = lights[i];
        if (root >= l.root_first && root < l.root_first + l.roots) { li = i; }
    }
    let l = lights[li];
    g_fade = l.fade;
    let local = root - l.root_first;
    let s = local / l.slices;
    let j = local % l.slices;
    let smp = sample_of(li, s);
    let lanes = vec4<f32>(
        spectrum_at(l, (0.0 + smp.offset) * 0.25),
        spectrum_at(l, (1.0 + smp.offset) * 0.25),
        spectrum_at(l, (2.0 + smp.offset) * 0.25),
        spectrum_at(l, (3.0 + smp.offset) * 0.25),
    );
    let root_seed = pcg(P.pass_seed ^ pcg(root * 2654435769u + 17u));
    let a0 = f32(j) / f32(l.slices);
    let b0 = f32(j + 1u) / f32(l.slices);
    if (relay == 0u) {
        g_dither = pcg(root_seed ^ 1540483477u);
        first = Task(a0, b0, vec2<u32>(0u), vec2<u32>(0u), 0u, 0u, 15u, 0u, NO_SLOT);
    }
    let work_from = g_work;
    var stack: array<Task, 32>;
    var top = 0u;
    // Lines: the root's one task only queues its paths (they are followed below, like a strip's lone paths). Queued
    // here instead, before the loop, the software card's compiler made a program that crashed.
    push(&stack, &top, first);
    // Lone paths first, then the next task; the one place lone paths are followed.
    loop {
        for (var job = 0u; job < g_job_count; job = job + 1u) {
            let n = job_count(job);
            for (var i = 0u; i < n; i = i + 1u) {
                var q: Path;
                if (job_path(job, i, l, smp, lanes, a0, b0, root_seed, &q)) { follow(&q); }
            }
        }
        g_job_count = 0u;
        if (top == 0u || !work_left()) { break; }
        if (top >= 2u && g_work - work_from >= HAND_ON && g_hand_ons < HAND_ON_DEPTH
            && (P.options & OPT_NO_HAND_ON) == 0u) {
            // Each task its own seed sequence, from this thread's.
            for (var i = 0u; i < top; i = i + 1u) { spill_task(root, stack[i], pcg(g_dither ^ pcg(i + 0x2545f491u))); }
            top = 0u;
            break;
        }
        top = top - 1u;
        let t = stack[top];
        for (var k = 0u; k < 4u; k = k + 1u) {
            if (((t.mask >> k) & 1u) == 1u) { g_lane_tasks[k] = g_lane_tasks[k] + 1u; }
        }
        run_task(t, l, smp, lanes, root_seed, &stack, &top);
    }
    atomicMax(&counters[C_MOST], g_work - work_from);
}

// Sets up the next relay pass: its window is the tasks handed on since the last window, and its workgroups cover it.
@compute @workgroup_size(1)
fn relay_main() {
    let first = atomicLoad(&counters[C_TO]);
    let past = max(min(atomicLoad(&counters[C_SPILLS]), P.spill_cap), first);
    atomicStore(&counters[C_FROM], first);
    atomicStore(&counters[C_TO], past);
    atomicStore(&counters[C_GROUPS], (past - first + 63u) / 64u);
    atomicStore(&counters[C_GROUPS + 1u], 1u);
    atomicStore(&counters[C_GROUPS + 2u], 1u);
    atomicAdd(&counters[C_PASS], 1u);
}
