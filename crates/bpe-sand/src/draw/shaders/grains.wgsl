// ---- the sand drawn (the spec's section 4, the sketch's draw()) ----------------------------------
//
// Two passes. `vs_grain`/`fs_grain` draw every grain, in serial order, as a quad round it, summed
// into a float picture: colour times coverage, and coverage. Round grains are discs lit from the
// upper left (the sketch's sprite: a radial gradient from a point up and left of the middle), with
// smoothed edges whose coverage adds up to the disc's area; rocks are their hull in a darker body
// and a lighter face nudged toward the light, their edges smoothed by their distance; a grain under
// 2 px across is a tent two pixels wide holding its area, so it never flickers as it moves by part
// of a pixel. `vs_full`/`fs_show` lay the back, the solids (the field's distance, a 1 px smoothed
// edge) and then the grains over them. Every place is first rounded as a take keeps it (1/16 or 1/8
// px, 1/65,536 of a turn), so a take's moment draws exactly as the body did.

struct U {
    // world x and y at the picture's top left, picture px a world px, the take's quanta a px
    view: vec4<f32>,
    // the field's origin x and y, its cell (world px), and quanta a turn (65,536 / TAU as the
    // processor works it out, so the card rounds an angle exactly as a take does)
    lay: vec4<f32>,
    // the field's nodes across and down, grains to draw, 0
    n: vec4<u32>,
    // the picture's width and height, px
    pic: vec4<f32>,
    // sRGB back colour, sRGB solid colour
    back: vec4<f32>,
    solid: vec4<f32>,
};

struct Grain {
    pose: vec4<f32>,
    vel: vec4<f32>,
    info: vec4<u32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> grains: array<Grain>;
// Per kind: x 0 Natural, 1 a palette; y the palette's first colour in `colours`.
@group(0) @binding(2) var<storage, read> kinds: array<vec4<u32>>;
// sRGB 0 to 255: the sand tones (7), the stone tones (8), then each kind's palette (64 levels).
@group(0) @binding(3) var<storage, read> colours: array<vec4<f32>>;
// Per kind and shape (33 a kind, the round one last): its circles, its hull's first point and
// points; its area and reach (unit size).
struct Head {
    n: vec4<u32>,
    f: vec4<f32>,
};
@group(0) @binding(4) var<storage, read> heads: array<Head>;
// Hull points (unit size, counter-clockwise with y up, so the outside of edge a to b is
// (e.y, -e.x)).
@group(0) @binding(5) var<storage, read> hull: array<vec2<f32>>;
// The solid field: each node's distance from the nearest face (world px, below 0 inside).
@group(0) @binding(6) var<storage, read> field: array<f32>;
// The grains summed (fs_show).
@group(0) @binding(7) var summed: texture_2d<f32>;

const SHAPES_A_KIND: u32 = 33u;
const ROUND: u32 = 32u;
// Grains smaller than this (px) are always the round shape (`numbers::ROUND_BELOW`).
const ROUND_BELOW: f32 = 3.0;
const SAND_TONES: u32 = 7u;
const STONE_TONES: u32 = 8u;
// Natural grains this big (world px) or more take stone tones.
const STONE_FROM: f32 = 10.0;
const LEVELS: u32 = 64u;
const TAU: f32 = 6.28318530717958647692;
const ALIVE: u32 = 1u;

// ---- a grain's pose as a take keeps it ----

struct Pose {
    at: vec2<f32>,
    angle: f32,
    size: f32,
};

fn quantized(g: Grain) -> Pose {
    let per = u.view.w;
    let at = floor(g.pose.xy * per + vec2<f32>(0.5)) / per;
    let turns = i32(floor(g.pose.z * u.lay.w + 0.5)) & 0xffff;
    let signed = select(turns, turns - 65536, turns >= 32768);
    return Pose(at, f32(signed) * (TAU / 65536.0), g.pose.w);
}

fn shape_of(g: Grain) -> u32 {
    let kind = g.info.x & 0xffu;
    var shape = (g.info.x >> 8u) & 0xffu;
    if g.pose.w < ROUND_BELOW || shape > ROUND {
        shape = ROUND;
    }
    return kind * SHAPES_A_KIND + shape;
}

// The grain's colour before its shade (sRGB 0 to 255).
fn colour_of(serial: u32, g: Grain) -> vec3<f32> {
    let kind = kinds[g.info.x & 0xffu];
    if kind.x == 0u {
        let pick = serial * 2654435761u;
        if g.pose.w >= STONE_FROM {
            return colours[SAND_TONES + pick % STONE_TONES].rgb;
        }
        return colours[pick % SAND_TONES].rgb;
    }
    return colours[kind.y + (g.info.x >> 16u) % LEVELS].rgb;
}

fn shade_of(serial: u32) -> f32 {
    switch serial & 3u {
        case 0u: { return 0.84; }
        case 1u: { return 0.93; }
        case 2u: { return 1.0; }
        default: { return 1.08; }
    }
}

// ---- the grains ----

struct GrainOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) serial: u32,
};

@vertex
fn vs_grain(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> GrainOut {
    var out: GrainOut;
    out.serial = i;
    out.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    if i >= u.n.z {
        return out;
    }
    let g = grains[i];
    if (g.info.y & ALIVE) == 0u || !(g.pose.w > 0.0) {
        return out;
    }
    let p = quantized(g);
    let head = heads[shape_of(g)];
    // Half the quad's width, picture px: the grain's furthest reach and a pixel and a half.
    let half = max(head.f.y, 0.5) * p.size * u.view.z + 1.5;
    let corner = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    )[v];
    let centre = (p.at - u.view.xy) * u.view.z;
    let px = centre + corner * half;
    out.pos = vec4<f32>(px.x / u.pic.x * 2.0 - 1.0, 1.0 - px.y / u.pic.y * 2.0, 0.0, 1.0);
    return out;
}

// The distance (unit size) from `q` to the hull starting at `first` with `count` points: the
// furthest of its edges' outward distances (exact inside, near enough a pixel outside).
fn hull_distance(q: vec2<f32>, first: u32, count: u32) -> f32 {
    var d = -1.0e9;
    for (var k = 0u; k < count; k = k + 1u) {
        let a = hull[first + k];
        let b = hull[first + (k + 1u) % count];
        let e = b - a;
        let l = length(e);
        if l > 1e-9 {
            let n = vec2<f32>(e.y, -e.x) / l;
            d = max(d, dot(q - a, n));
        }
    }
    return d;
}

// The sketch's lit disc at `q` (unit radius, y down): its radial gradient from the circle of
// radius 0.05 at (-0.28, -0.4) to the whole disc, stops 0, 0.6 and 1.
fn lit(q: vec2<f32>, rgb: vec3<f32>, shade: f32) -> vec3<f32> {
    let c0 = vec2<f32>(-0.28, -0.4);
    let r0 = 0.05;
    let dc = -c0;
    let dr = 1.0 - r0;
    let a = dot(dc, dc) - dr * dr;
    let qq = q - c0;
    let b = dot(qq, dc) + r0 * dr;
    let c = dot(qq, qq) - r0 * r0;
    let t = clamp((b - sqrt(max(b * b - a * c, 0.0))) / a, 0.0, 1.0);
    let s0 = clamp(rgb * shade * 1.02 + vec3<f32>(16.0), vec3<f32>(0.0), vec3<f32>(255.0));
    let s1 = clamp(rgb * shade, vec3<f32>(0.0), vec3<f32>(255.0));
    let s2 = clamp(rgb * shade * 0.76, vec3<f32>(0.0), vec3<f32>(255.0));
    var col = mix(s1, s2, (t - 0.6) / 0.4);
    if t < 0.6 {
        col = mix(s0, s1, t / 0.6);
    }
    return col / 255.0;
}

@fragment
fn fs_grain(in: GrainOut) -> @location(0) vec4<f32> {
    let i = in.serial;
    let g = grains[i];
    let p = quantized(g);
    let s = u.view.z;
    // This pixel's middle, world px.
    let w = u.view.xy + in.pos.xy / s;
    let rgb = colour_of(i, g);
    let shade = shade_of(i);
    let head = heads[shape_of(g)];
    let r_px = 0.5 * p.size * s;
    if r_px < 1.0 {
        // A tent two pixels wide holding the grain's area: the same total wherever it sits.
        let d = abs(w - p.at) * s;
        let tent = max(1.0 - d.x, 0.0) * max(1.0 - d.y, 0.0);
        let cover = tent * head.f.x * p.size * p.size * s * s;
        return vec4<f32>(clamp(rgb * shade, vec3<f32>(0.0), vec3<f32>(255.0)) / 255.0 * cover, cover);
    }
    if head.n.x < 2u {
        // A disc: a ramp a pixel wide at its edge, scaled so the coverage adds up to its area.
        let d = distance(w, p.at) * s;
        let cover = clamp(r_px + 0.5 - d, 0.0, 1.0) * (12.0 * r_px * r_px / (12.0 * r_px * r_px + 1.0));
        let q = (w - p.at) / (0.5 * p.size);
        return vec4<f32>(lit(q, rgb, shade) * cover, cover);
    }
    // A rock: its hull in a darker body, the hull shrunk to 0.8 and moved toward the light in a
    // lighter face.
    let cs = cos(p.angle);
    let sn = sin(p.angle);
    let first = head.n.y;
    let count = head.n.z;
    let rel = (w - p.at) / p.size;
    let local = vec2<f32>(cs * rel.x + sn * rel.y, -sn * rel.x + cs * rel.y);
    let body = clamp(0.5 - hull_distance(local, first, count) * p.size * s, 0.0, 1.0);
    let big = 0.5 * p.size;
    let face_at = p.at + vec2<f32>(-0.07 * big, -0.09 * big);
    let rel_f = (w - face_at) / (0.8 * p.size);
    let local_f = vec2<f32>(cs * rel_f.x + sn * rel_f.y, -sn * rel_f.x + cs * rel_f.y);
    let face = clamp(0.5 - hull_distance(local_f, first, count) * 0.8 * p.size * s, 0.0, 1.0);
    let dark = clamp(rgb * shade * 0.62, vec3<f32>(0.0), vec3<f32>(255.0));
    let light = clamp(rgb * shade, vec3<f32>(0.0), vec3<f32>(255.0));
    let col = mix(dark, light, face) / 255.0;
    return vec4<f32>(col * body, body);
}

// ---- the picture ----

struct FullOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) v: u32) -> FullOut {
    let xy = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0))[v];
    var out: FullOut;
    out.pos = vec4<f32>(xy, 0.0, 1.0);
    return out;
}

fn node(x: u32, y: u32) -> f32 {
    return field[min(y, u.n.y - 1u) * u.n.x + min(x, u.n.x - 1u)];
}

// The solid field at world point `p` (between the nodes round it), world px.
fn field_at(p: vec2<f32>) -> f32 {
    if u.n.x < 2u || u.n.y < 2u {
        return 1.0e9;
    }
    let top = vec2<f32>(f32(u.n.x) - 1.001, f32(u.n.y) - 1.001);
    let g = clamp((p - u.lay.xy) / u.lay.z, vec2<f32>(0.0), top);
    let x = u32(floor(g.x));
    let y = u32(floor(g.y));
    let f = g - vec2<f32>(f32(x), f32(y));
    let a = mix(node(x, y), node(x + 1u, y), f.x);
    let b = mix(node(x, y + 1u), node(x + 1u, y + 1u), f.x);
    return mix(a, b, f.y);
}

@fragment
fn fs_show(in: FullOut) -> @location(0) vec4<f32> {
    let w = u.view.xy + in.pos.xy / u.view.z;
    let rock = clamp(0.5 - field_at(w) * u.view.z, 0.0, 1.0);
    let base = mix(u.back.rgb, u.solid.rgb, rock);
    let sum = textureLoad(summed, vec2<i32>(in.pos.xy), 0);
    let cover = sum.a;
    let col = base * (1.0 - min(cover, 1.0)) + sum.rgb / max(cover, 1.0);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
