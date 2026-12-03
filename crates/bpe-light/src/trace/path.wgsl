// One path and the rules it follows (mirrors `reference`): travel through a medium showing light through its haze,
// the response of every kind of surface, and following a path to its end as lines, every choice at random (or, for a
// test ray, by its choice bits).

const ROULETTE_BELOW: f32 = 0.05;
const GRADED_STEP: f32 = 0.001;
const MOST_STEPS: u32 = 20000u;
const FROST_SPREAD: f32 = 0.5;
const SMOKE_LEAN: f32 = 0.3;
const PROBE_EVENTS: u32 = 32u;
const PROBE_WORDS: u32 = 8u;

const EV_REFRACT: u32 = 0u;
const EV_REFLECT: u32 = 1u;
const EV_ABSORB: u32 = 2u;
const EV_SCATTER: u32 = 3u;
const EV_LEAVE: u32 = 4u;

struct Path {
    pos: vec2<f32>,
    dir: vec2<f32>,
    lanes: vec4<f32>,
    energy: vec4<f32>,
    mask: u32,
    fs: f32,
    time: f32,
    medium: i32,
    events: u32,
    scatters: u32,
    moment: f32,
    seed: u32,
    start: f32,
    // How far the path has travelled from its light, metres (Fades with distance).
    dist: f32,
}

// A fading light's near distance (`Light::fade`; 0 when the root's light doesn't fade): a path's light is times
// `fade / (fade + dist)`.
var<private> g_fade: f32;

// A test ray's state: its slot, its choice bits and how many it has used, how many events it has written.
var<private> g_ray: u32;
var<private> g_choices: vec2<u32>;
var<private> g_used: u32;
var<private> g_written: u32;

fn lane_on(p: Path, l: u32) -> bool { return ((p.mask >> l) & 1u) == 1u; }

fn total(p: Path) -> f32 {
    var s = 0.0;
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(p, l)) { s = s + p.energy[l]; }
    }
    return s;
}

fn hero(p: Path) -> u32 {
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(p, l)) { return l; }
    }
    return 0u;
}

fn xyz_of(p: Path) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(p, l) && p.energy[l] > 0.0) { out = out + p.energy[l] * cie(p.lanes[l]); }
    }
    return out;
}

fn record(p: Path, kind: u32, id: i32) {
    if (P.mode != MODE_PROBE || g_written >= PROBE_EVENTS) { return; }
    let base = (g_ray * PROBE_EVENTS + g_written) * PROBE_WORDS;
    out_words[base] = bitcast<u32>(p.pos.x);
    out_words[base + 1u] = bitcast<u32>(p.pos.y);
    out_words[base + 2u] = kind;
    out_words[base + 3u] = bitcast<u32>(id);
    out_words[base + 4u] = bitcast<u32>(total(p));
    out_words[base + 5u] = bitcast<u32>(p.fs);
    out_words[base + 6u] = bitcast<u32>(p.time);
    out_words[base + 7u] = bitcast<u32>(p.medium);
    g_written = g_written + 1u;
}

// The segment a path just travelled, the light per metre it shows at its start and the share of that left at its end.
struct Trip { a: vec2<f32>, b: vec2<f32>, ca: vec3<f32>, keep: f32 }

// Moves the path `t` along, thinning it by the medium's haze and `extra` (per metre), soaking each lane up by a
// coloured glass's absorption and fading it with distance; returns what it showed.
fn travel(p: ptr<function, Path>, t: f32, extra: f32) -> Trip {
    let vis = medium_vis((*p).medium);
    let before = xyz_of(*p);
    let ca = before * vis;
    var keep = exp(-(medium_thin((*p).medium) + extra) * t);
    if (g_fade > 0.0) {
        keep = keep * (g_fade + (*p).dist) / (g_fade + (*p).dist + t);
    }
    (*p).dist = (*p).dist + t;
    var lane_keep = vec4<f32>(keep);
    var tinted = false;
    for (var l = 0u; l < 4u; l = l + 1u) {
        let ab = absorb_at((*p).medium, (*p).lanes[l]);
        if (ab > 0.0) {
            tinted = true;
            lane_keep[l] = keep * exp(-ab * t);
        }
    }
    (*p).energy = (*p).energy * lane_keep;
    if (tinted) {
        // One colour along a segment: the light shown inside coloured glass keeps its start colour, scaled by how
        // much of its brightness is left at the end.
        keep = select(0.0, xyz_of(*p).y / before.y, before.y > 0.0);
    }
    let a = (*p).pos;
    let b = a + (*p).dir * t;
    let nm = (*p).lanes[hero(*p)];
    (*p).time = (*p).time + t * group_index((*p).medium, nm, a + (*p).dir * (0.5 * t), (*p).moment) / C_M_PER_NS;
    (*p).pos = b;
    return Trip(a, b, ca, keep);
}

fn rnd(p: Path, salt: u32) -> f32 { return rand3(p.seed, p.events, salt); }

// What a surface is to a path that has reached it.
struct Surf {
    // 0 leave, 1 absorb, 2 mirror, 3 white, 4 pass, 5 clear glass, 6 frosted glass
    what: u32,
    id: i32,
    after: i32,
    facing: vec2<f32>,
    n1: f32,
    n2: f32,
    rs: f32,
    rp: f32,
    r: f32,
    dispersive: u32,
    albedo: f32,
    glow: f32,
    catch_share: f32,
    rough: f32,
    // A mirror's reflectance table; 1 at a half mirror (its share is `r` at every wavelength).
    table: u32,
    half: u32,
}

const S_LEAVE: u32 = 0u;
const S_ABSORB: u32 = 1u;
const S_MIRROR: u32 = 2u;
const S_WHITE: u32 = 3u;
const S_PASS: u32 = 4u;
const S_GLASS: u32 = 5u;
const S_FROSTED: u32 = 6u;

fn surf_prepare(p: Path, hit: Hit) -> Surf {
    var s = Surf(S_ABSORB, hit.id, p.medium, hit.normal, 1.0, 1.0, 0.0, 0.0, 0.0, 0u, 0.0, 0.0, 0.0, 0.0,
                 TABLE_SILVER, 0u);
    if (dot(p.dir, hit.normal) >= 0.0) { s.facing = -hit.normal; }
    if (hit.id < 0) {
        let side = u32(-1 - hit.id);
        let k = P.wall_kind[side];
        if (k == 0u) { s.what = S_LEAVE; }
        else if (k == 1u) { s.what = S_ABSORB; }
        else if (k == 2u) { s.what = S_WHITE; s.albedo = P.wall_albedo[side]; s.glow = P.wall_glow[side]; }
        else { s.what = S_MIRROR; }
        return s;
    }
    let pc = pieces[hit.id];
    s.catch_share = pc.edge_catch;
    if (pc.acting == 1u) {
        let m = materials[pc.material];
        if (m.kind == KIND_HALF) {
            // A beam splitter: clear glass with the same index on both sides and a set share reflected.
            s.what = S_GLASS;
            s.half = 1u;
            let n = index_of(p.medium, p.lanes[hero(p)], p.pos, p.moment);
            s.n1 = n;
            s.n2 = n;
            s.rs = m.albedo;
            s.rp = m.albedo;
            s.r = m.albedo;
            return s;
        }
        if (m.kind == KIND_MIRROR) { s.what = S_MIRROR; s.table = m.reflect; }
        else if (m.kind == KIND_WHITE) { s.what = S_WHITE; s.albedo = m.albedo; s.glow = m.glow; }
        else { s.what = S_ABSORB; }
        return s;
    }
    let after = medium_at(p.pos + p.dir * EPS_QUERY, p.moment);
    s.after = after;
    var rough = 0.0;
    if (after == hit.id || p.medium == hit.id) { rough = pc.rough; }
    s.rough = rough;
    var same = true;
    let h = hero(p);
    for (var l = 0u; l < 4u; l = l + 1u) {
        let a = index_of(p.medium, p.lanes[l], p.pos, p.moment);
        let b = index_of(after, p.lanes[l], p.pos, p.moment);
        if (l == h) { s.n1 = a; s.n2 = b; }
        if (lane_on(p, l) && a != b) { same = false; }
    }
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(p, l)) {
            let a = index_of(p.medium, p.lanes[l], p.pos, p.moment);
            let b = index_of(after, p.lanes[l], p.pos, p.moment);
            if (a != s.n1 || b != s.n2) { s.dispersive = 1u; }
        }
    }
    if (same && rough == 0.0) { s.what = S_PASS; return s; }
    if (rough > 0.0) { s.what = S_FROSTED; return s; }
    s.what = S_GLASS;
    let f = fresnel(s.n1, s.n2, -dot(p.dir, s.facing));
    s.rs = f.x;
    s.rp = f.y;
    s.r = p.fs * f.x + (1.0 - p.fs) * f.y;
    return s;
}

// Keeps one lane at random with all the light (the lines way; strips split lanes into tasks instead).
fn keep_one_lane(p: ptr<function, Path>) {
    var alive = 0u;
    for (var l = 0u; l < 4u; l = l + 1u) { if (lane_on(*p, l)) { alive = alive + 1u; } }
    if (alive <= 1u) { return; }
    let pick = min(u32(rnd(*p, SALT_LANE) * f32(alive)), alive - 1u);
    let tot = total(*p);
    var n = 0u;
    for (var l = 0u; l < 4u; l = l + 1u) {
        if (lane_on(*p, l)) {
            if (n == pick) {
                (*p).mask = 1u << l;
                (*p).energy = vec4<f32>(0.0);
                (*p).energy[l] = tot;
                return;
            }
            n = n + 1u;
        }
    }
}

// Light passes or reflects at clear glass along `normal` (facing the light), with reflectances `rs`, `rp`, `r`.
fn glass_apply(p: ptr<function, Path>, s: Surf, normal: vec2<f32>, rs: f32, r: f32, reflect: bool) {
    if (reflect) {
        if (r > 0.0) { (*p).fs = (*p).fs * rs / r; }
        (*p).dir = reflect_dir((*p).dir, normal);
    } else {
        (*p).fs = (*p).fs * (1.0 - rs) / max(1.0 - r, 1e-30);
        (*p).dir = refract_dir((*p).dir, normal, s.n1, s.n2);
        (*p).medium = s.after;
    }
}

fn mirror_apply(p: ptr<function, Path>, s: Surf) {
    for (var l = 0u; l < 4u; l = l + 1u) { (*p).energy[l] = (*p).energy[l] * metal(s.table, (*p).lanes[l]); }
    (*p).dir = reflect_dir((*p).dir, s.facing);
}

// A Lambert scatter off a white surface, with random number `u`.
fn white_dir(facing: vec2<f32>, u: f32) -> vec2<f32> {
    return normalize(rot2(facing, asin(clamp(2.0 * u - 1.0, -1.0, 1.0))));
}

fn smoke_turn(dir: vec2<f32>, v: f32) -> vec2<f32> {
    let g = SMOKE_LEAN;
    let theta = 2.0 * atan(((1.0 - g) / (1.0 + g)) * tan(PI * (v - 0.5)));
    return normalize(rot2(dir, theta));
}

// The binary choice of a lone path: a test ray's bit (its light scaled by the share taken), or at random.
fn lone_choice(p: ptr<function, Path>, r: f32) -> bool {
    if (r >= 1.0) { return true; }
    if (r <= 0.0) { return false; }
    if (P.mode == MODE_PROBE) {
        let i = min(g_used, 63u);
        let bit = ((g_choices[i / 32u] >> (i % 32u)) & 1u) == 1u;
        g_used = g_used + 1u;
        if (bit) { (*p).energy = (*p).energy * r; } else { (*p).energy = (*p).energy * (1.0 - r); }
        return bit;
    }
    return rnd(*p, SALT_CHOICE) < r;
}

fn lone_roulette(p: ptr<function, Path>) -> bool {
    if (P.mode == MODE_PROBE) { return total(*p) > 0.0; }
    let e = total(*p);
    let floor_e = ROULETTE_BELOW * (*p).start;
    if (e >= floor_e || e <= 0.0) { return e > 0.0; }
    let q = e / floor_e;
    if (rnd(*p, SALT_ROULETTE) < q) {
        (*p).energy = (*p).energy / q;
        return true;
    }
    (*p).mask = 0u;
    return false;
}

// What a surface does to a lone path at it. `false` ends the path. Draws its glows as points.
fn lone_surface(p: ptr<function, Path>, hit: Hit) -> bool {
    var s = surf_prepare(*p, hit);
    if (s.catch_share > 0.0) {
        if (P.mode != MODE_PROBE) { deposit_point((*p).pos, xyz_of(*p) * s.catch_share); }
        (*p).energy = (*p).energy * (1.0 - s.catch_share);
    }
    switch s.what {
        case 0u: { record(*p, EV_LEAVE, hit.id); return false; }
        case 1u: { (*p).mask = 0u; record(*p, EV_ABSORB, hit.id); return false; }
        case 2u: {
            mirror_apply(p, s);
            record(*p, EV_REFLECT, hit.id);
            (*p).events = (*p).events + 1u;
            return lone_roulette(p);
        }
        case 3u: {
            if (P.mode != MODE_PROBE) { deposit_point((*p).pos, xyz_of(*p) * s.glow); }
            if ((*p).scatters >= P.scatter_budget) {
                (*p).mask = 0u;
                record(*p, EV_ABSORB, hit.id);
                return false;
            }
            (*p).energy = (*p).energy * s.albedo;
            (*p).dir = white_dir(s.facing, rnd(*p, SALT_SCATTER_DIR));
            (*p).scatters = (*p).scatters + 1u;
            record(*p, EV_SCATTER, hit.id);
            (*p).events = (*p).events + 1u;
            return true;
        }
        case 4u: { (*p).medium = s.after; return true; }
        default: {}
    }
    if (s.dispersive == 1u) {
        keep_one_lane(p);
        s.n1 = index_of((*p).medium, (*p).lanes[hero(*p)], (*p).pos, (*p).moment);
        s.n2 = index_of(s.after, (*p).lanes[hero(*p)], (*p).pos, (*p).moment);
    }
    var normal = s.facing;
    if (s.what == S_FROSTED) {
        for (var attempt = 0u; attempt < 4u; attempt = attempt + 1u) {
            let a = max(rnd(*p, SALT_TILT_A + attempt * 16u), 1e-12);
            let b = rnd(*p, SALT_TILT_B + attempt * 16u);
            let gauss = sqrt(-2.0 * log(a)) * cos(TAU * b);
            let tilted = rot2(s.facing, gauss * FROST_SPREAD * s.rough);
            if (dot((*p).dir, tilted) < 0.0) { normal = tilted; break; }
        }
    }
    var f = fresnel(s.n1, s.n2, -dot((*p).dir, normal));
    if (s.half == 1u) { f = vec2<f32>(s.r, s.r); }
    let r = (*p).fs * f.x + (1.0 - (*p).fs) * f.y;
    let reflect = lone_choice(p, r);
    glass_apply(p, s, normal, f.x, r, reflect);
    record(*p, select(EV_REFRACT, EV_REFLECT, reflect), hit.id);
    (*p).events = (*p).events + 1u;
    return lone_roulette(p);
}

// Follows a lone path to its end, drawing it as lines (or writing a test ray's events).
fn follow(p: ptr<function, Path>) {
    var guard = 0u;
    loop {
        guard = guard + 1u;
        if (guard > MOST_STEPS || total(*p) <= 0.0 || !work_left()) { break; }
        g_work = g_work + 1u;
        if ((*p).events >= P.max_events) {
            (*p).mask = 0u;
            record(*p, EV_ABSORB, NONE);
            break;
        }
        if (is_graded((*p).medium)) {
            let m = materials[pieces[(*p).medium].material];
            let x = piece_pose(u32((*p).medium), (*p).moment);
            let g = dir_world(x, vec2<f32>(m.gx, m.gy)) / x.scale;
            let n = index_of((*p).medium, (*p).lanes[hero(*p)], (*p).pos, (*p).moment);
            let tv = (*p).dir * n;
            let d_mid = normalize(tv + g * (GRADED_STEP * 0.5));
            let hit = next_hit((*p).pos, d_mid, (*p).moment, GRADED_STEP);
            if (hit.id == OUTSIDE) { break; }
            (*p).dir = d_mid;
            if (hit.id != NONE) {
                let trip = travel(p, hit.t, 0.0);
                if (P.mode != MODE_PROBE) { deposit_line(trip.a, trip.b, trip.ca, trip.keep); }
                if (!lone_surface(p, hit)) { break; }
            } else {
                let trip = travel(p, GRADED_STEP, 0.0);
                if (P.mode != MODE_PROBE) { deposit_line(trip.a, trip.b, trip.ca, trip.keep); }
                (*p).dir = normalize(tv + g * GRADED_STEP);
            }
            continue;
        }
        let hit = next_hit((*p).pos, (*p).dir, (*p).moment, BIG);
        if (hit.id == OUTSIDE || hit.id == NONE) { break; }
        let density = medium_density((*p).medium);
        if (density > 0.0) {
            if ((*p).scatters < P.scatter_budget) {
                let u = rnd(*p, SALT_FLIGHT);
                let d = -log(1.0 - u) / density;
                if (d < hit.t) {
                    let trip = travel(p, d, 0.0);
                    if (P.mode != MODE_PROBE) { deposit_line(trip.a, trip.b, trip.ca, trip.keep); }
                    (*p).dir = smoke_turn((*p).dir, rnd(*p, SALT_SCATTER_DIR));
                    (*p).scatters = (*p).scatters + 1u;
                    record(*p, EV_SCATTER, (*p).medium);
                    (*p).events = (*p).events + 1u;
                    continue;
                }
            } else {
                let trip = travel(p, hit.t, density);
                if (P.mode != MODE_PROBE) { deposit_line(trip.a, trip.b, trip.ca, trip.keep); }
                if (!lone_surface(p, hit)) { break; }
                continue;
            }
        }
        let trip = travel(p, hit.t, 0.0);
        if (P.mode != MODE_PROBE) { deposit_line(trip.a, trip.b, trip.ca, trip.keep); }
        if (!lone_surface(p, hit)) { break; }
    }
}
