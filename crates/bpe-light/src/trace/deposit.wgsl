// Adding light to the picture in whole numbers: 64-bit sums from 32-bit atomic adds (the carry goes to the high
// word), each deposit rounded fairly by a hashed dither that follows the thread's own deposits in order, so the same
// frame always adds the same numbers.

var<private> g_dither: u32;

fn add_px(x: i32, y: i32, v: vec3<f32>) {
    if (x < 0 || y < 0 || x >= i32(P.width) || y >= i32(P.height)) { return; }
    let base = (u32(y) * P.width + u32(x)) * 6u;
    for (var c = 0u; c < 3u; c = c + 1u) {
        let val = v[c] * P.k_scale;
        if (!(val > 0.0)) { continue; }
        g_dither = pcg(g_dither);
        let q = u32(min(floor(val + f32(g_dither >> 8u) * (1.0 / 16777216.0)), 4294967040.0));
        if (q == 0u) { continue; }
        let old = atomicAdd(&sums[base + 2u * c], q);
        if (old + q < old) { atomicAdd(&sums[base + 2u * c + 1u], 1u); }
    }
}

// A table point in pixels (x right, y down; pixel centres at i + 0.5).
fn to_px(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>((p.x - P.view_x) / P.pixel + f32(P.width) * 0.5, (P.view_y - p.y) / P.pixel + f32(P.height) * 0.5);
}

// A Wu line from `a` to `b` (table points); `ca`, `cb` are light per metre at its ends (XYZ).
fn deposit_line(a: vec2<f32>, b: vec2<f32>, ca: vec3<f32>, cb: vec3<f32>) {
    let area = P.pixel * P.pixel;
    let pa = to_px(a);
    let pb = to_px(b);
    let d = pb - pa;
    var major = 0u;
    if (abs(d.y) > abs(d.x)) { major = 1u; }
    let minor = 1u - major;
    let span = abs(d[major]);
    if (span < 1e-6) { return; }
    let metres = length(b - a);
    var lo = pa;
    var hi = pb;
    if (d[major] < 0.0) { lo = pb; hi = pa; }
    let slope = (hi[minor] - lo[minor]) / (hi[major] - lo[major]);
    var limit = P.width;
    if (major == 1u) { limit = P.height; }
    let c0 = i32(max(floor(lo[major]), 0.0));
    let c1 = min(i32(ceil(hi[major])), i32(limit)) - 1;
    let per = metres / span / area;
    for (var c = c0; c <= c1; c = c + 1) {
        let x0 = max(f32(c), lo[major]);
        let x1 = min(f32(c) + 1.0, hi[major]);
        let f = x1 - x0;
        if (f <= 0.0) { continue; }
        let xm = 0.5 * (x0 + x1);
        let ym = lo[minor] + (xm - lo[major]) * slope;
        let along = clamp((xm - pa[major]) / (pb[major] - pa[major]), 0.0, 1.0);
        let v = mix(ca, cb, along) * (f * per);
        let r = ym - 0.5;
        let r0 = floor(r);
        let t = r - r0;
        let y0 = i32(r0);
        if (major == 0u) {
            add_px(c, y0, v * (1.0 - t));
            add_px(c, y0 + 1, v * t);
        } else {
            add_px(y0, c, v * (1.0 - t));
            add_px(y0 + 1, c, v * t);
        }
    }
}

// Light `c` (XYZ, a total) at one table point, shared between the four nearest pixels.
fn deposit_point(p: vec2<f32>, c: vec3<f32>) {
    let area = P.pixel * P.pixel;
    let q = to_px(p) - vec2<f32>(0.5);
    let f = floor(q);
    let t = q - f;
    let x0 = i32(f.x);
    let y0 = i32(f.y);
    let k = c / area;
    add_px(x0, y0, k * (1.0 - t.x) * (1.0 - t.y));
    add_px(x0 + 1, y0, k * t.x * (1.0 - t.y));
    add_px(x0, y0 + 1, k * (1.0 - t.x) * t.y);
    add_px(x0 + 1, y0 + 1, k * t.x * t.y);
}

// Light `c` (XYZ, a total) spread evenly along a table line; a point when the line is too short to walk.
fn deposit_spread(a: vec2<f32>, b: vec2<f32>, c: vec3<f32>) {
    let l = length(b - a);
    if (l < P.pixel * 0.05) {
        deposit_point(0.5 * (a + b), c);
        return;
    }
    deposit_line(a, b, c / l, c / l);
}
