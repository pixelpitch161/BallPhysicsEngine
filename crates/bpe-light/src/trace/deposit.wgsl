// Adding light to the picture, in two passes. The tracing pass doesn't touch the picture: every piece of light it
// shows (a line of haze, a strip's fill, a glow at a point) is written as a *record*. The fill pass (`fill.wgsl`)
// then adds the records to the 64-bit whole-number sums with a whole workgroup to each record, so a wide strip is
// filled by many threads at once instead of one thread walking all of it (on a graphics card one thread is slow, and
// a fan filled by one thread kept the card busy long enough for Windows to reset it).
//
// Records go wherever a counter puts them, but each carries its own seed (the thread's own sequence, so the same root
// always writes the same records) and the sums are whole numbers, so the order never changes the picture. When a
// batch writes more records than there is room for, the processor sends it again in halves, and a single root with
// more than the room in rounds (`record_skip`).

const REC_BASE: u32 = 4u;
const REC_WORDS: u32 = 28u;
// Sub-lines one record of a strip's fill holds at most.
const REC_SUBLINES: u32 = 16u;
const REC_QUAD: u32 = 0u;
const REC_POINT: u32 = 1u;
const REC_COUNT_MOST: u32 = 0x40000000u;

// Tracing: the seed sequence of this thread's records. Filling: one column's dither.
var<private> g_dither: u32;

fn rec_f(i: u32, v: f32) { atomicStore(&out_words[i], bitcast<u32>(v)); }
fn rec_v2(i: u32, v: vec2<f32>) { rec_f(i, v.x); rec_f(i + 1u, v.y); }
fn rec_v3(i: u32, v: vec3<f32>) { rec_f(i, v.x); rec_f(i + 1u, v.y); rec_f(i + 2u, v.z); }

// Sub-lines `j0..j1` of `k` between edge A (`a0` to `b0`, light per metre `ca0` to `cb0`) and edge B, each carrying
// `share` of the light.
// One root's work: a step of a path (each of a strip's three paths counts) or a record written. A root that has
// done `ROOT_WORK_SPLIT` stops splitting and branching (its strips end as lone lines), and one that has done
// `ROOT_WORK_MOST` stops, so no root keeps the card busy for long: the card runs a root on one thread, and Windows
// resets a card whose work runs about two seconds. A ring of prisms can trap a root's light in hundreds of thin
// strips bouncing inside the glass (one Lighthouse root wrote over 200,000 records, 2.4 s on the RX 9070 XT).
const ROOT_WORK_SPLIT: u32 = 24576u;
const ROOT_WORK_MOST: u32 = 49152u;
var<private> g_work: u32;
var<private> g_dbg: u32;

fn work_left() -> bool { return g_work < ROOT_WORK_MOST; }

fn put_record(kind: u32, j0: u32, j1: u32, k: u32, share: f32, a0: vec2<f32>, b0: vec2<f32>, a1: vec2<f32>,
          b1: vec2<f32>, ca0: vec3<f32>, cb0: vec3<f32>, ca1: vec3<f32>, cb1: vec3<f32>) {
    g_dither = pcg(g_dither);
    g_work = g_work + 1u;
    // A root with more records than the room alone is sent in rounds, each keeping the next `record_cap` of them
    // (one thread writes its records in the same order every time).
    // The count stops short of wrapping round; the processor sees a full count as overflow.
    if (atomicLoad(&out_words[0]) >= REC_COUNT_MOST) { return; }
    var slot = atomicAdd(&out_words[0], 1u);
    if (slot < P.record_skip) { return; }
    slot = slot - P.record_skip;
    if (slot >= P.record_cap) { return; }
    let b = REC_BASE + slot * REC_WORDS;
    atomicStore(&out_words[b], kind);
    atomicStore(&out_words[b + 1u], g_dither);
    atomicStore(&out_words[b + 2u], j0);
    atomicStore(&out_words[b + 3u], j1);
    atomicStore(&out_words[b + 4u], k);
    atomicStore(&out_words[b + 6u], g_dbg);
    rec_f(b + 5u, share);
    rec_v2(b + 8u, a0);
    rec_v2(b + 10u, b0);
    rec_v2(b + 12u, a1);
    rec_v2(b + 14u, b1);
    rec_v3(b + 16u, ca0);
    rec_v3(b + 19u, cb0);
    rec_v3(b + 22u, ca1);
    rec_v3(b + 25u, cb1);
}

// A Wu line from `a` to `b` (table points); `ca`, `cb` are light per metre at its ends (XYZ).
fn deposit_line(a: vec2<f32>, b: vec2<f32>, ca: vec3<f32>, cb: vec3<f32>) {
    put_record(REC_QUAD, 0u, 1u, 1u, 1.0, a, b, a, b, ca, cb, ca, cb);
}

// Light `c` (XYZ, a total) at one table point, shared between the four nearest pixels.
fn deposit_point(p: vec2<f32>, c: vec3<f32>) {
    put_record(REC_POINT, 0u, 1u, 1u, 1.0, p, p, p, p, c, c, c, c);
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
