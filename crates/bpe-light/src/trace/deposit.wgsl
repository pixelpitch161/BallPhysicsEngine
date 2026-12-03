// Adding light to the picture, in two passes. The tracing pass doesn't touch the picture: every piece of light it
// shows (a line of haze, a strip's fill, a glow at a point) is written as a *record*. The fill pass (`fill.wgsl`)
// then adds the records to the 64-bit whole-number sums with a whole workgroup to each record, so a wide strip is
// filled by many threads at once instead of one thread walking all of it (on a graphics card one thread is slow, and
// a fan filled by one thread kept the card busy long enough for Windows to reset it).
//
// Records go wherever a counter puts them, but each carries its own seed (the thread's own sequence, so the same root
// always writes the same records) and the sums are whole numbers, so the order never changes the picture. When a
// batch writes more records than there is room for, the processor sends it again in halves, and a single root that
// still overflows again on one thread with hand-ons off (one thread's work budget keeps its records far below the
// room).

const REC_WORDS: u32 = 20u;
// Sub-lines one record of a strip's fill holds at most when its sub-lines walk different axes.
const REC_SUBLINES: u32 = 16u;
const REC_QUAD: u32 = 0u;
const REC_POINT: u32 = 1u;
const REC_COUNT_MOST: u32 = 0x40000000u;
// A record of a light that fades with distance (bit 31 of the first word): its light along a segment is blended as
// `1 / mix(1, 1 / keep, t)`, exact for a fade of `D / (D + d)` with `d` growing straight along the segment.
const REC_HARMONIC: u32 = 0x80000000u;

// Tracing: the seed sequence of this thread's records. Filling: one pixel's dither.
var<private> g_dither: u32;

fn rec_f(i: u32, v: f32) { out_words[i] = bitcast<u32>(v); }
fn rec_v2(i: u32, v: vec2<f32>) { rec_f(i, v.x); rec_f(i + 1u, v.y); }
fn rec_v3(i: u32, v: vec3<f32>) { rec_f(i, v.x); rec_f(i + 1u, v.y); rec_f(i + 2u, v.z); }

// One thread's work: a step of a path (each of a strip's three paths counts) or a record written. A thread that has
// done `ROOT_WORK_SPLIT` stops splitting and branching (its strips end as lone lines), and one that has done
// `ROOT_WORK_MOST` stops, so no thread keeps the card busy for long (a task handed on starts from the count of the
// thread that handed it on, so the budget counts along each branch of a root's work, not across all of it): the card runs a root on one thread, and Windows
// resets a card whose work runs about two seconds. A ring of prisms can trap a root's light in hundreds of thin
// strips bouncing inside the glass (one Lighthouse root wrote over 200,000 records, 2.4 s on the RX 9070 XT).
const ROOT_WORK_SPLIT: u32 = 24576u;
const ROOT_WORK_MOST: u32 = 49152u;
var<private> g_work: u32;

fn work_left() -> bool { return g_work < ROOT_WORK_MOST; }

// A record: sub-lines `j0..j1` of `k` between edge A (`a0` to `b0`) and edge B (`a1` to `b1`), each carrying `share`
// of the light. Light per metre is `ca0` at A's start and `ca1` at B's start, and `keep0`, `keep1` times that at
// their ends (haze thins a path's light evenly at every wavelength, so the end's colour is the start's scaled).
// Twenty words: kind and k, the seed, j0 and j1, share, the four points, the two colours, the two keeps.
fn put_record(kind: u32, j0: u32, j1: u32, k: u32, share: f32, a0: vec2<f32>, b0: vec2<f32>, a1: vec2<f32>,
              b1: vec2<f32>, ca0: vec3<f32>, ca1: vec3<f32>, keep0: f32, keep1: f32) {
    g_dither = pcg(g_dither);
    g_work = g_work + 1u;
    // The count stops short of wrapping round; the processor sees a count past the room as overflow.
    if (atomicLoad(&counters[C_RECORDS]) >= REC_COUNT_MOST) { return; }
    let slot = atomicAdd(&counters[C_RECORDS], 1u);
    if (slot >= P.record_cap) { return; }
    let b = slot * REC_WORDS;
    out_words[b] = kind | (k << 1u) | select(0u, REC_HARMONIC, g_fade > 0.0);
    out_words[b + 1u] = g_dither;
    out_words[b + 2u] = j0 | (j1 << 16u);
    rec_f(b + 3u, share);
    rec_v2(b + 4u, a0);
    rec_v2(b + 6u, b0);
    rec_v2(b + 8u, a1);
    rec_v2(b + 10u, b1);
    rec_v3(b + 12u, ca0);
    rec_v3(b + 15u, ca1);
    rec_f(b + 18u, keep0);
    rec_f(b + 19u, keep1);
}

// A Wu line from `a` to `b` (table points); `ca` is light per metre at its start (XYZ), `keep` times that at its end.
fn deposit_line(a: vec2<f32>, b: vec2<f32>, ca: vec3<f32>, keep: f32) {
    put_record(REC_QUAD, 0u, 1u, 1u, 1.0, a, b, a, b, ca, ca, keep, keep);
}

// Light `c` (XYZ, a total) at one table point, shared between the four nearest pixels.
fn deposit_point(p: vec2<f32>, c: vec3<f32>) {
    put_record(REC_POINT, 0u, 1u, 1u, 1.0, p, p, p, p, c, c, 1.0, 1.0);
}

// Light `c` (XYZ, a total) spread evenly along a table line; a point when the line is too short to walk.
fn deposit_spread(a: vec2<f32>, b: vec2<f32>, c: vec3<f32>) {
    let l = length(b - a);
    if (l < P.pixel * 0.05) {
        deposit_point(0.5 * (a + b), c);
        return;
    }
    deposit_line(a, b, c / l, 1.0);
}
