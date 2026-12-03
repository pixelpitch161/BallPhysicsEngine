// The fill pass: one workgroup to each record the tracing pass wrote (`deposit.wgsl`), its 64 threads sharing the
// columns. Every pixel's rounding dither comes from the record's seed and the pixel (the sub-line and the column
// when sub-lines are walked one by one), so the sums are the same whichever thread or batch adds them.

// The sums: six words a pixel (X, Y, Z, each a low word then a high word).
@group(0) @binding(9) var<storage, read_write> sums: array<atomic<u32>>;

const FILL_LANES: u32 = 64u;

// The record being filled blends its light along a segment as a fading light's (`REC_HARMONIC`).
var<private> g_harm: bool;

// The light at `along` of a segment whose light per metre is `ca` at its start and `cb` (`keep` times `ca`) at its
// end.
fn along_light(ca: vec3<f32>, cb: vec3<f32>, keep: f32, along: f32) -> vec3<f32> {
    if (g_harm) { return ca / mix(1.0, 1.0 / max(keep, 1e-6), along); }
    return mix(ca, cb, along);
}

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
fn walk_column(w: Walk, c: i32, ca: vec3<f32>, cb: vec3<f32>, keep: f32) {
    let minor = 1u - w.major;
    let x0 = max(f32(c), w.lo[w.major]);
    let x1 = min(f32(c) + 1.0, w.hi);
    let f = x1 - x0;
    if (f <= 0.0) { return; }
    let xm = 0.5 * (x0 + x1);
    let ym = w.lo[minor] + (xm - w.lo[w.major]) * w.slope;
    let along = clamp((xm - w.pa[w.major]) / (w.pb[w.major] - w.pa[w.major]), 0.0, 1.0);
    let v = along_light(ca, cb, keep, along) * (f * w.per);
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

fn get_f(i: u32) -> f32 { return bitcast<f32>(out_words[i]); }
fn get_v2(i: u32) -> vec2<f32> { return vec2<f32>(get_f(i), get_f(i + 1u)); }
fn get_v3(i: u32) -> vec3<f32> { return vec3<f32>(get_f(i), get_f(i + 1u), get_f(i + 2u)); }

@compute @workgroup_size(64)
fn fill_main(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let rec = wg.x + wg.y * 65535u;
    if (rec >= P.n_records) { return; }
    let b = rec * REC_WORDS;
    let head = out_words[b];
    let kind = head & 1u;
    let seed = out_words[b + 1u];
    let a0 = get_v2(b + 4u);
    let ca0 = get_v3(b + 12u);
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
    let k = (head >> 1u) & 0x3fffffffu;
    g_harm = (head & REC_HARMONIC) != 0u;
    let jw = out_words[b + 2u];
    let j0 = jw & 0xffffu;
    let j1 = jw >> 16u;
    let share = get_f(b + 3u);
    let b0 = get_v2(b + 6u);
    let a1 = get_v2(b + 8u);
    let b1 = get_v2(b + 10u);
    let ca1 = get_v3(b + 15u);
    let keep0 = get_f(b + 18u);
    let keep1 = get_f(b + 19u);
    let cb0 = ca0 * keep0;
    let cb1 = ca1 * keep1;
    let wf = walk_of(mix(a0, a1, (f32(j0) + 0.5) / f32(k)), mix(b0, b1, (f32(j0) + 0.5) / f32(k)));
    let wl = walk_of(mix(a0, a1, (f32(j1) - 0.5) / f32(k)), mix(b0, b1, (f32(j1) - 0.5) / f32(k)));
    let same_way = (wf.pb - wf.pa)[wf.major] * (wl.pb - wl.pa)[wf.major] > 0.0;
    if (wf.major != wl.major || !same_way || j1 - j0 == 1u) {
        // Sub-lines that walk along different axes (or the first and last opposite ways along one, so some between
        // turn onto the other): each its own walk, as lines.
        for (var j = j0; j < j1; j = j + 1u) {
            let f = (f32(j) + 0.5) / f32(k);
            let w = walk_of(mix(a0, a1, f), mix(b0, b1, f));
            let ca = mix(ca0, ca1, f) * share;
            let cb = mix(cb0, cb1, f) * share;
            let kf = mix(keep0, keep1, f);
            for (var c = w.c0 + i32(lane); c <= w.c1; c = c + i32(FILL_LANES)) {
                g_dither = pcg(seed ^ pcg(j * 2654435761u ^ u32(c)));
                walk_column(w, c, ca, cb, kf);
            }
        }
        return;
    }
    // Every sub-line walks the same axis: a thread takes a column and adds up every sub-line's share of each pixel in
    // it before writing, so a pixel is written once a column however many sub-lines cross it.
    let major = wf.major;
    let minor = 1u - major;
    let c_lo = min(wf.c0, wl.c0);
    let c_hi = max(wf.c1, wl.c1);
    // Sub-lines in the order they lie across the column (rows rising), so each row is finished before the next.
    let rising = 0.5 * (wl.pa[minor] + wl.pb[minor]) >= 0.5 * (wf.pa[minor] + wf.pb[minor]);
    let n = j1 - j0;
    for (var c = c_lo + i32(lane); c <= c_hi; c = c + i32(FILL_LANES)) {
        var cur = -2147483647;
        var acc0 = vec3<f32>(0.0);
        var acc1 = vec3<f32>(0.0);
        for (var i = 0u; i < n; i = i + 1u) {
            var j = j0 + i;
            if (!rising) { j = j1 - 1u - i; }
            let f = (f32(j) + 0.5) / f32(k);
            let w = walk_of(mix(a0, a1, f), mix(b0, b1, f));
            if (c < w.c0 || c > w.c1) { continue; }
            let x0 = max(f32(c), w.lo[major]);
            let x1 = min(f32(c) + 1.0, w.hi);
            let len = x1 - x0;
            if (len <= 0.0) { continue; }
            let xm = 0.5 * (x0 + x1);
            let ym = w.lo[minor] + (xm - w.lo[major]) * w.slope;
            let along = clamp((xm - w.pa[major]) / (w.pb[major] - w.pa[major]), 0.0, 1.0);
            let v = along_light(mix(ca0, ca1, f), mix(cb0, cb1, f), mix(keep0, keep1, f), along) * (share * len * w.per);
            let r = ym - 0.5;
            let r0 = floor(r);
            let t = r - r0;
            let y0 = i32(r0);
            if (y0 == cur) {
                acc0 = acc0 + v * (1.0 - t);
                acc1 = acc1 + v * t;
            } else if (y0 == cur + 1) {
                put_row(seed, major, c, cur, acc0);
                acc0 = acc1 + v * (1.0 - t);
                acc1 = v * t;
                cur = y0;
            } else if (y0 == cur - 1) {
                put_row(seed, major, c, cur + 1, acc1);
                acc1 = acc0 + v * t;
                acc0 = v * (1.0 - t);
                cur = y0;
            } else {
                put_row(seed, major, c, cur, acc0);
                put_row(seed, major, c, cur + 1, acc1);
                acc0 = v * (1.0 - t);
                acc1 = v * t;
                cur = y0;
            }
        }
        put_row(seed, major, c, cur, acc0);
        put_row(seed, major, c, cur + 1, acc1);
    }
}

// One pixel of a column's added-up light (`major` 0: column `c` is x, `row` is y), its rounding dither hashed from
// the record's seed and the pixel.
fn put_row(seed: u32, major: u32, c: i32, row: i32, v: vec3<f32>) {
    if (!(v.x > 0.0 || v.y > 0.0 || v.z > 0.0)) { return; }
    g_dither = pcg(seed ^ pcg(u32(c) * 2654435761u ^ pcg(u32(row) + 0x5bd1e995u)));
    if (major == 0u) { add_px(c, row, v); } else { add_px(row, c, v); }
}
