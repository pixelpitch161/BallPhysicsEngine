// The grains a take's moment keeps: each grain's pose quantized (place in 1/scale px, angle in
// 1/65,536 of a turn) and compared with the last one kept; the changed ones (and the newly gone)
// packed in serial order by a running count over workgroups, and kept. A round grain (one circle:
// its kind's shapes are, or it is the small grains' round shape) is drawn the same at any angle,
// so its turning alone isn't a change: a still heap's awake surface turns by a fraction of a
// quantum each frame, and would otherwise be kept again every frame.

struct Grain {
    pose: vec4<f32>,
    vel: vec4<f32>,
    info: vec4<u32>,
};

struct Params {
    // grains, 1 for a key moment (every living grain kept), blocks of 256, the round kinds (a bit
    // each)
    n: vec4<u32>,
    // quanta a pixel, quanta of angle a radian, 0, 0
    q: vec4<f32>,
};

@group(0) @binding(0) var<uniform> pm: Params;
@group(0) @binding(1) var<storage, read> grains: array<Grain>;
// qx, qy, qa, state: 0 never kept, 1 kept alive, 2 kept gone
@group(0) @binding(2) var<storage, read_write> kept: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read_write> sums: array<u32>;
// [0].x the count kept; then (serial, qx, qy, qa | gone << 16)
@group(0) @binding(4) var<storage, read_write> out: array<vec4<u32>>;

// The small grains' round shape (`numbers::SHAPES`).
const ROUND: u32 = 32u;

var<workgroup> part: array<u32, 256>;

fn quantized(g: Grain) -> vec3<u32> {
    let x = i32(floor(g.pose.x * pm.q.x + 0.5));
    let y = i32(floor(g.pose.y * pm.q.x + 0.5));
    let a = i32(floor(g.pose.z * pm.q.y + 0.5));
    return vec3<u32>(bitcast<u32>(x), bitcast<u32>(y), bitcast<u32>(a) & 0xffffu);
}

// Whether grain `i` goes out, and as what (x, y, angle | gone << 16).
fn changed(i: u32) -> vec4<u32> {
    if i >= pm.n.x {
        return vec4<u32>(0u);
    }
    let g = grains[i];
    let k = kept[i];
    if (g.info.y & 1u) == 0u {
        return vec4<u32>(select(0u, 1u, k.w != 2u), 0u, 0u, 1u << 16u);
    }
    let q = quantized(g);
    let shape = (g.info.x >> 8u) & 255u;
    let round = shape == ROUND || ((pm.n.w >> (g.info.x & 31u)) & 1u) == 1u;
    let moved = pm.n.y == 1u || k.w != 1u || any(q.xy != k.xy) || (!round && q.z != k.z);
    return vec4<u32>(select(0u, 1u, moved), q.x, q.y, q.z);
}

fn scan(t: u32) {
    for (var off = 1u; off < 256u; off = off * 2u) {
        var add = 0u;
        if t >= off {
            add = part[t - off];
        }
        workgroupBarrier();
        part[t] = part[t] + add;
        workgroupBarrier();
    }
}

@compute @workgroup_size(256)
fn cs_count(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let i = wid.x * 256u + lid.x;
    part[lid.x] = changed(i).x;
    workgroupBarrier();
    scan(lid.x);
    if lid.x == 255u {
        sums[wid.x] = part[255];
    }
}

// The blocks' starts (one workgroup).
@compute @workgroup_size(256)
fn cs_starts(@builtin(local_invocation_id) lid: vec3<u32>) {
    let t = lid.x;
    let nb = pm.n.z;
    let run = (nb + 255u) / 256u;
    let a = min(t * run, nb);
    let b = min(a + run, nb);
    var sum = 0u;
    for (var k = a; k < b; k = k + 1u) {
        sum = sum + sums[k];
    }
    part[t] = sum;
    workgroupBarrier();
    scan(t);
    var base = 0u;
    if t > 0u {
        base = part[t - 1u];
    }
    for (var k = a; k < b; k = k + 1u) {
        let here = sums[k];
        sums[k] = base;
        base = base + here;
    }
    if t == 255u {
        out[0] = vec4<u32>(part[255], 0u, 0u, 0u);
    }
}

@compute @workgroup_size(256)
fn cs_pack(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let i = wid.x * 256u + lid.x;
    let c = changed(i);
    part[lid.x] = c.x;
    workgroupBarrier();
    scan(lid.x);
    if c.x == 1u {
        let at = sums[wid.x] + part[lid.x] - 1u;
        let gone = (c.w >> 16u) & 1u;
        out[1u + at] = vec4<u32>(i, c.y, c.z, (c.w & 0xffffu) | (gone << 16u));
        kept[i] = vec4<u32>(c.y, c.z, c.w & 0xffffu, select(1u, 2u, gone == 1u));
    }
}
