// The fill pass: one workgroup to each record the tracing pass wrote (`deposit.wgsl`), its 64 threads sharing each
// sub-line's columns. Every column's rounding dither comes from the record's seed, the sub-line and the column, so
// the sums are the same whichever thread or batch adds them.

// The sums: six words a pixel (X, Y, Z, each a low word then a high word).
@group(0) @binding(9) var<storage, read_write> sums: array<atomic<u32>>;

const FILL_LANES: u32 = 64u;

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

// A Wu line's walk along its major axis: columns `c0..=c1` (none when `c1 < c0`).
struct Walk { pa: vec2<f32>, pb: vec2<f32>, lo: vec2<f32>, hi: f32, major: u32, slope: f32, c0: i32, c1: i32, per: f32 }

fn walk_of(a: vec2<f32>, b: vec2<f32>) -> Walk {
    var w: Walk;
    w.pa = to_px(a);
    w.pb = to_px(b);
    let d = w.pb - w.pa;
    w.major = 0u;
    if (abs(d.y) > abs(d.x)) { w.major = 1u; }
    let minor = 1u - w.major;
    let span = abs(d[w.major]);
    w.c0 = 0;
    w.c1 = -1;
    if (span < 1e-6) { return w; }
    w.lo = w.pa;
    var hi = w.pb;
    if (d[w.major] < 0.0) { w.lo = w.pb; hi = w.pa; }
    w.hi = hi[w.major];
    w.slope = (hi[minor] - w.lo[minor]) / (hi[w.major] - w.lo[w.major]);
    var limit = P.width;
    if (w.major == 1u) { limit = P.height; }
    w.c0 = i32(max(floor(w.lo[w.major]), 0.0));
    w.c1 = min(i32(ceil(hi[w.major])), i32(limit)) - 1;
    w.per = length(b - a) / span / (P.pixel * P.pixel);
    return w;
}

// One column of a Wu line: its share of the line's length to the two pixels nearest the line across it.
fn walk_column(w: Walk, c: i32, ca: vec3<f32>, cb: vec3<f32>) {
    let minor = 1u - w.major;
    let x0 = max(f32(c), w.lo[w.major]);
    let x1 = min(f32(c) + 1.0, w.hi);
    let f = x1 - x0;
    if (f <= 0.0) { return; }
    let xm = 0.5 * (x0 + x1);
    let ym = w.lo[minor] + (xm - w.lo[w.major]) * w.slope;
    let along = clamp((xm - w.pa[w.major]) / (w.pb[w.major] - w.pa[w.major]), 0.0, 1.0);
    let v = mix(ca, cb, along) * (f * w.per);
    let r = ym - 0.5;
    let r0 = floor(r);
    let t = r - r0;
    let y0 = i32(r0);
    if (w.major == 0u) {
        add_px(c, y0, v * (1.0 - t));
        add_px(c, y0 + 1, v * t);
    } else {
        add_px(y0, c, v * (1.0 - t));
        add_px(y0 + 1, c, v * t);
    }
}

fn get_f(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&out_words[i])); }
fn get_v2(i: u32) -> vec2<f32> { return vec2<f32>(get_f(i), get_f(i + 1u)); }
fn get_v3(i: u32) -> vec3<f32> { return vec3<f32>(get_f(i), get_f(i + 1u), get_f(i + 2u)); }

@compute @workgroup_size(64)
fn fill_main(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let rec = wg.x + wg.y * 65535u;
    if (rec >= P.n_records) { return; }
    let b = REC_BASE + rec * REC_WORDS;
    let kind = atomicLoad(&out_words[b]);
    let seed = atomicLoad(&out_words[b + 1u]);
    let a0 = get_v2(b + 8u);
    let ca0 = get_v3(b + 16u);
    if (kind == REC_POINT) {
        if (lane != 0u) { return; }
        g_dither = seed;
        let q = to_px(a0) - vec2<f32>(0.5);
        let fl = floor(q);
        let t = q - fl;
        let x0 = i32(fl.x);
        let y0 = i32(fl.y);
        let k = ca0 / (P.pixel * P.pixel);
        add_px(x0, y0, k * (1.0 - t.x) * (1.0 - t.y));
        add_px(x0 + 1, y0, k * t.x * (1.0 - t.y));
        add_px(x0, y0 + 1, k * (1.0 - t.x) * t.y);
        add_px(x0 + 1, y0 + 1, k * t.x * t.y);
        return;
    }
    let j0 = atomicLoad(&out_words[b + 2u]);
    let j1 = atomicLoad(&out_words[b + 3u]);
    let k = atomicLoad(&out_words[b + 4u]);
    let share = get_f(b + 5u);
    let b0 = get_v2(b + 10u);
    let a1 = get_v2(b + 12u);
    let b1 = get_v2(b + 14u);
    let cb0 = get_v3(b + 19u);
    let ca1 = get_v3(b + 22u);
    let cb1 = get_v3(b + 25u);
    for (var j = j0; j < j1; j = j + 1u) {
        let f = (f32(j) + 0.5) / f32(k);
        let w = walk_of(mix(a0, a1, f), mix(b0, b1, f));
        let ca = mix(ca0, ca1, f) * share;
        let cb = mix(cb0, cb1, f) * share;
        for (var c = w.c0 + i32(lane); c <= w.c1; c = c + i32(FILL_LANES)) {
            g_dither = pcg(seed ^ pcg(j * 2654435761u ^ u32(c)));
            walk_column(w, c, ca, cb);
        }
    }
}
