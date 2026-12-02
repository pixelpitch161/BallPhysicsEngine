// The drawing engines. One thread takes a root: one light, one sample of it (its wavelength offset, moment and lamp
// disc point) and one slice of its spread. Strips (`MODE_STRIPS`) trace the slice's two edges and its middle together
// and fill the strip between them, cutting it in two where the edges part and following both ways at glass; lines
// (`MODE_LINES`) send independent paths across the slice. Both share `path.wgsl`.

const STACK: u32 = 32u;
const MAX_DEPTH: u32 = 14u;
const MID_TOL_PX: f32 = 0.35;
const SPLIT_MIN_PX: f32 = 0.5;
const SUBLINE_PX: f32 = 0.75;
const SPLIT_CHOICES: u32 = 6u;
const BRANCH_LO: f32 = 0.02;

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

// Where a light's path at spread `u` starts, which way it goes and its weight (1 on average over u).
fn emit(l: Light, x: XPose, u: f32, disc: vec2<f32>) -> Emit {
    if (l.kind == 2u) {
        let a = TAU * u;
        let r = l.radius * sqrt(disc.x);
        let b = TAU * disc.y;
        return Emit(to_world(x, vec2<f32>(r * cos(b), r * sin(b))), vec2<f32>(cos(a), sin(a)), 1.0);
    }
    let w = l.width;
    var s = l.softness;
    if (l.kind == 1u) { s = 0.0; }
    let span = w + 2.0 * s;
    let xs = (u - 0.5) * span;
    let edge = abs(xs) - w * 0.5;
    var profile = 0.0;
    if (edge <= 0.0) {
        profile = 1.0;
    } else if (s > 0.0) {
        let t = clamp(1.0 - edge / s, 0.0, 1.0);
        profile = t * t * (3.0 - 2.0 * t);
    }
    let weight = profile * span / max(w + s, 1e-12);
    return Emit(to_world(x, vec2<f32>(0.0, xs / x.scale)), dir_world(x, vec2<f32>(1.0, 0.0)), weight);
}

fn init_path(l: Light, u: f32, smp: Sample, lanes: vec4<f32>, mask: u32, scale: f32, seed: u32) -> Path {
    let x = pose_of(l.pose_first, l.pose_count, smp.moment);
    var uu = u;
    if (l.kind == 2u) { uu = fract(u + smp.rot); }
    let e = emit(l, x, uu, smp.disc);
    let dens = l.power / f32(P.samples) * e.weight * scale;
    var p: Path;
    p.pos = e.pos;
    p.dir = normalize(e.dir);
    p.lanes = lanes;
    p.mask = mask;
    p.energy = vec4<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (((mask >> k) & 1u) == 1u) { p.energy[k] = dens * 0.25; }
    }
    p.fs = 0.5;
    p.time = 0.0;
    p.moment = smp.moment;
    p.medium = medium_at(p.pos, p.moment);
    p.events = 0u;
    p.scatters = 0u;
    p.seed = seed;
    p.start = total(p);
    return p;
}

// A lone path carrying `scale` of `p`'s light density from here on, drawn as lines.
fn lines_from(p: Path, scale: f32, salt: u32) {
    var q = p;
    q.energy = q.energy * scale;
    q.seed = pcg(q.seed ^ pcg(salt));
    q.start = total(q);
    follow(&q);
}

fn lines_from_surface(p: Path, hit: Hit, scale: f32, salt: u32) {
    var q = p;
    q.energy = q.energy * scale;
    q.seed = pcg(q.seed ^ pcg(salt));
    q.start = total(q);
    if (lone_surface(&q, hit)) { follow(&q); }
}

// Fills the strip between two edges' segments with sub-lines no more than `SUBLINE_PX` apart, the light shared
// evenly, so a strip is brighter where it narrows. `wu` is the slice's share of the spread.
fn fill(ta: Trip, tb: Trip, wu: f32) {
    let w = max(length(ta.a - tb.a), length(ta.b - tb.b)) / P.pixel;
    let k = u32(clamp(ceil(w / SUBLINE_PX), 1.0, 4096.0));
    let share = wu / f32(k);
    for (var j = 0u; j < k; j = j + 1u) {
        let f = (f32(j) + 0.5) / f32(k);
        deposit_line(mix(ta.a, tb.a, f), mix(ta.b, tb.b, f), mix(ta.ca, tb.ca, f) * share, mix(ta.cb, tb.cb, f) * share);
    }
}

struct Task { a: f32, b: f32, ch: vec2<u32>, sp: vec2<u32>, n: u32, draw_from: u32, mask: u32, depth: u32 }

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

// Spreads `count` lone paths from across a strip's segment end, each starting at the surface `hit` (frosted glass:
// its own tilt and choice) or scattered off a white surface.
fn spawn_at_surface(a: Path, b: Path, ha: Hit, hb: Hit, sa: Surf, sb: Surf, wu: f32, root_seed: u32, white: bool) {
    let n = max(P.scatter_samples, 1u);
    for (var i = 0u; i < n; i = i + 1u) {
        let f = (f32(i) + rand3(root_seed, a.events * 131u + i, SALT_SPAWN_AT)) / f32(n);
        var q = a;
        q.pos = mix(a.pos, b.pos, f);
        q.dir = normalize(mix(a.dir, b.dir, f));
        q.energy = mix(a.energy, b.energy, f) * (wu / f32(n));
        q.seed = pcg(root_seed ^ pcg(i + 40503u * (a.events + 1u)));
        if (white) {
            if (a.scatters >= P.scatter_budget) { return; }
            let facing = normalize(mix(sa.facing, sb.facing, f));
            q.energy = q.energy * sa.albedo;
            q.dir = white_dir(facing, rnd(q, SALT_SCATTER_DIR));
            q.scatters = a.scatters + 1u;
            q.events = a.events + 1u;
            q.start = total(q);
            follow(&q);
        } else {
            q.start = total(q);
            let hit = Hit(0.0, ha.id, normalize(mix(ha.normal, hb.normal, f)), ha.rank);
            if (lone_surface(&q, hit)) { follow(&q); }
        }
    }
}

// The light a strip loses to smoke along its next segments (lengths `la`, `lb`), sent on as lone scattered paths.
fn spawn_smoke(a: Path, b: Path, la: f32, lb: f32, density: f32, wu: f32, root_seed: u32) {
    let n = max(P.scatter_samples, 1u);
    for (var i = 0u; i < n; i = i + 1u) {
        let f = (f32(i) + rand3(root_seed, a.events * 131u + i, SALT_SPAWN_AT)) / f32(n);
        let len = mix(la, lb, f);
        let lost = 1.0 - exp(-density * len);
        if (lost <= 0.0) { continue; }
        var q = a;
        q.seed = pcg(root_seed ^ pcg(i + 7717u * (a.events + 1u)));
        let v = rnd(q, SALT_FLIGHT);
        let s = -log(1.0 - v * lost) / density;
        let dir = normalize(mix(a.dir, b.dir, f));
        q.pos = mix(a.pos, b.pos, f) + dir * s;
        q.dir = smoke_turn(dir, rnd(q, SALT_SCATTER_DIR));
        q.energy = mix(a.energy, b.energy, f) * (wu * lost / f32(n));
        q.scatters = 1u;
        q.events = a.events + 1u;
        q.start = total(q);
        follow(&q);
    }
}

// The choice a strip makes as one: from its task's bits while they last, then fresh.
fn strip_roulette(a: ptr<function, Path>, b: ptr<function, Path>, m: ptr<function, Path>, ch: ptr<function, vec2<u32>>,
                  used: ptr<function, u32>, known: u32, root_seed: u32) -> bool {
    let e = total(*a) + total(*b) + total(*m);
    let floor_e = ROULETTE_BELOW * ((*a).start + (*b).start + (*m).start);
    if (e >= floor_e || e <= 0.0) { return e > 0.0; }
    let q = e / floor_e;
    let i = *used;
    *used = i + 1u;
    var survive = false;
    if (i < known) {
        survive = bit_of(*ch, i);
    } else {
        survive = rand3(root_seed, (*m).events, SALT_ROULETTE) < q;
        if (survive) { *ch = with_bit(*ch, i); }
    }
    if (!survive) { return false; }
    (*a).energy = (*a).energy / q;
    (*b).energy = (*b).energy / q;
    (*m).energy = (*m).energy / q;
    return true;
}

fn push(stack: ptr<function, array<Task, 32>>, top: ptr<function, u32>, t: Task) {
    if (*top < STACK) {
        (*stack)[*top] = t;
        *top = *top + 1u;
    }
}

fn set_mask(p: ptr<function, Path>, mask: u32) {
    (*p).mask = mask;
    for (var k = 0u; k < 4u; k = k + 1u) {
        if (((mask >> k) & 1u) == 0u) { (*p).energy[k] = 0.0; }
    }
}

fn run_task(t: Task, l: Light, smp: Sample, lanes: vec4<f32>, root_seed: u32, stack: ptr<function, array<Task, 32>>,
            top: ptr<function, u32>) {
    let um = 0.5 * (t.a + t.b);
    let wu = t.b - t.a;
    var a = init_path(l, t.a, smp, lanes, t.mask, 1.0, root_seed);
    var b = init_path(l, t.b, smp, lanes, t.mask, 1.0, root_seed);
    var m = init_path(l, um, smp, lanes, t.mask, 1.0, root_seed);
    var ch = t.ch;
    var sp = t.sp;
    var used = 0u;
    var mask = t.mask;
    var k = 0u;
    let guard = 4u * P.max_events + 64u;
    loop {
        if (k > guard || a.events >= P.max_events) { break; }
        if (total(a) <= 0.0 && total(b) <= 0.0 && total(m) <= 0.0) { break; }
        let drawing = k >= t.draw_from;
        let known = max(t.n, used);
        if (is_graded(a.medium) || is_graded(b.medium)) {
            if (drawing) {
                lines_from(a, wu * 0.5, 1u);
                lines_from(b, wu * 0.5, 2u);
            }
            break;
        }
        let ha = next_hit(a.pos, a.dir, a.moment, BIG);
        let hb = next_hit(b.pos, b.dir, b.moment, BIG);
        let hm = next_hit(m.pos, m.dir, m.moment, BIG);
        if (ha.id < -4 || hb.id < -4 || hm.id < -4) { break; }
        let ea = a.pos + a.dir * ha.t;
        let eb = b.pos + b.dir * hb.t;
        let em = m.pos + m.dir * hm.t;
        let width_px = max(length(a.pos - b.pos), length(ea - eb)) / P.pixel;
        let splittable = width_px > SPLIT_MIN_PX && t.depth < MAX_DEPTH && *top + 2u <= STACK;
        let from_here = select(t.draw_from, k, drawing);
        var matched = ha.id == hb.id && ha.id == hm.id && length(em - 0.5 * (ea + eb)) / P.pixel <= MID_TOL_PX;
        let ta = total(a);
        let tb = total(b);
        if (matched && abs(total(m) - 0.5 * (ta + tb)) > 0.02 * max(max(ta, tb), 1e-30)) { matched = false; }
        if (!matched) {
            if (splittable) {
                push(stack, top, Task(t.a, um, ch, sp, known, from_here, mask, t.depth + 1u));
                push(stack, top, Task(um, t.b, ch, sp, known, from_here, mask, t.depth + 1u));
            } else if (drawing) {
                lines_from(a, wu * 0.5, 1u);
                lines_from(b, wu * 0.5, 2u);
            }
            break;
        }
        let density = medium_density(a.medium);
        if (density > 0.0 && drawing && P.scatter_budget > 0u) {
            spawn_smoke(a, b, ha.t, hb.t, density, wu, root_seed);
        }
        let ta_trip = travel(&a, ha.t, density);
        let tb_trip = travel(&b, hb.t, density);
        let tm_trip = travel(&m, hm.t, density);
        if (drawing) { fill(ta_trip, tb_trip, wu); }
        let sa = surf_prepare(a, ha);
        let sb = surf_prepare(b, hb);
        var sm = surf_prepare(m, hm);
        let next_from = select(t.draw_from, k + 1u, drawing);
        if (sa.what != sb.what || sa.what != sm.what) {
            if (splittable) {
                push(stack, top, Task(t.a, um, ch, sp, known, next_from, mask, t.depth + 1u));
                push(stack, top, Task(um, t.b, ch, sp, known, next_from, mask, t.depth + 1u));
            } else if (drawing) {
                lines_from_surface(a, ha, wu * 0.5, 1u);
                lines_from_surface(b, hb, wu * 0.5, 2u);
            }
            break;
        }
        if (sa.what == S_FROSTED) {
            if (drawing) { spawn_at_surface(a, b, ha, hb, sa, sb, wu, root_seed, false); }
            break;
        }
        if (sa.catch_share > 0.0) {
            if (drawing) { deposit_spread(ea, eb, (xyz_of(a) + xyz_of(b)) * (0.5 * wu * sa.catch_share)); }
            let keep = 1.0 - sa.catch_share;
            a.energy = a.energy * keep;
            b.energy = b.energy * keep;
            m.energy = m.energy * keep;
        }
        if (sa.what == S_LEAVE || sa.what == S_ABSORB) { break; }
        if (sa.what == S_PASS) {
            a.medium = sa.after;
            b.medium = sb.after;
            m.medium = sm.after;
            k = k + 1u;
            continue;
        }
        if (sa.what == S_WHITE) {
            if (drawing) {
                deposit_spread(ea, eb, (xyz_of(a) + xyz_of(b)) * (0.5 * wu * sa.glow));
                spawn_at_surface(a, b, ha, hb, sa, sb, wu, root_seed, true);
            }
            break;
        }
        if (sa.what == S_MIRROR) {
            mirror_apply(&a, sa);
            mirror_apply(&b, sb);
            mirror_apply(&m, sm);
            a.events = a.events + 1u;
            b.events = b.events + 1u;
            m.events = m.events + 1u;
            if (!strip_roulette(&a, &b, &m, &ch, &used, t.n, root_seed)) { break; }
            k = k + 1u;
            continue;
        }
        // Clear glass. Lanes that bend apart become tasks of their own; this one keeps the first.
        var sa2 = sa;
        var sb2 = sb;
        if (sm.dispersive == 1u && countOneBits(mask) > 1u) {
            let h = hero(m);
            for (var l2 = 0u; l2 < 4u; l2 = l2 + 1u) {
                if (l2 != h && ((mask >> l2) & 1u) == 1u) {
                    push(stack, top, Task(t.a, t.b, ch, sp, max(t.n, used), next_from, 1u << l2, t.depth));
                }
            }
            mask = 1u << h;
            set_mask(&a, mask);
            set_mask(&b, mask);
            set_mask(&m, mask);
            sa2 = surf_prepare(a, ha);
            sb2 = surf_prepare(b, hb);
            sm = surf_prepare(m, hm);
        }
        let p = sm.r;
        var reflect = false;
        var split = false;
        if (p >= 1.0) {
            reflect = true;
        } else if (p > 0.0) {
            let i = used;
            used = used + 1u;
            if (i < t.n) {
                reflect = bit_of(ch, i);
                split = bit_of(sp, i);
            } else if (i < SPLIT_CHOICES && p >= BRANCH_LO && p <= 1.0 - BRANCH_LO && *top < STACK) {
                split = true;
                sp = with_bit(sp, i);
                push(stack, top, Task(t.a, t.b, with_bit(ch, i), sp, i + 1u, next_from, mask, t.depth));
            } else {
                reflect = rand3(root_seed, m.events, SALT_CHOICE) < p;
                if (reflect) { ch = with_bit(ch, i); }
            }
            if (split) {
                a.energy = a.energy * select(1.0 - sa2.r, sa2.r, reflect);
                b.energy = b.energy * select(1.0 - sb2.r, sb2.r, reflect);
                m.energy = m.energy * select(1.0 - sm.r, sm.r, reflect);
            } else {
                a.energy = a.energy * select((1.0 - sa2.r) / (1.0 - p), sa2.r / p, reflect);
                b.energy = b.energy * select((1.0 - sb2.r) / (1.0 - p), sb2.r / p, reflect);
                m.energy = m.energy * select((1.0 - sm.r) / (1.0 - p), sm.r / p, reflect);
            }
        }
        glass_apply(&a, sa2, sa2.facing, sa2.rs, sa2.r, reflect);
        glass_apply(&b, sb2, sb2.facing, sb2.rs, sb2.r, reflect);
        glass_apply(&m, sm, sm.facing, sm.rs, sm.r, reflect);
        a.events = a.events + 1u;
        b.events = b.events + 1u;
        m.events = m.events + 1u;
        if (!strip_roulette(&a, &b, &m, &ch, &used, t.n, root_seed)) { break; }
        k = k + 1u;
    }
}

@compute @workgroup_size(64)
fn trace_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let root = P.root_offset + gid.x;
    if (root >= P.total_roots) { return; }
    var li = 0u;
    for (var i = 0u; i < P.n_lights; i = i + 1u) {
        let l = lights[i];
        if (root >= l.root_first && root < l.root_first + l.roots) { li = i; }
    }
    let l = lights[li];
    let local = root - l.root_first;
    let s = local / P.slices;
    let j = local % P.slices;
    let smp = sample_of(li, s);
    let lanes = vec4<f32>(
        spectrum_at(l, (0.0 + smp.offset) * 0.25),
        spectrum_at(l, (1.0 + smp.offset) * 0.25),
        spectrum_at(l, (2.0 + smp.offset) * 0.25),
        spectrum_at(l, (3.0 + smp.offset) * 0.25),
    );
    let root_seed = pcg(P.pass_seed ^ pcg(root * 2654435769u + 17u));
    g_dither = pcg(root_seed ^ 1540483477u);
    let a0 = f32(j) / f32(P.slices);
    let b0 = f32(j + 1u) / f32(P.slices);
    if (P.mode == MODE_LINES) {
        let n = max(P.paths_per_root, 1u);
        for (var i = 0u; i < n; i = i + 1u) {
            let u = a0 + (b0 - a0) * (f32(i) + rand3(root_seed, i, 21u)) / f32(n);
            var p = init_path(l, u, smp, lanes, 15u, (b0 - a0) / f32(n), pcg(root_seed ^ pcg(i + 1u)));
            follow(&p);
        }
        return;
    }
    var stack: array<Task, 32>;
    var top = 0u;
    push(&stack, &top, Task(a0, b0, vec2<u32>(0u), vec2<u32>(0u), 0u, 0u, 15u, 0u));
    loop {
        if (top == 0u) { break; }
        top = top - 1u;
        run_task(stack[top], l, smp, lanes, root_seed, &stack, &top);
    }
}
