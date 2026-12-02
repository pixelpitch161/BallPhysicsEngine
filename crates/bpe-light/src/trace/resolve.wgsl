// The sums turned into a picture: XYZ to linear Rec.709 (white balanced to this engine's D65), exposure, a gamut
// map that keeps hue (towards the grey of the same luminance), highlights rolling towards white, an extended
// Reinhard curve per channel; written as linear Rgba16Float and as dithered sRGB8.

struct R {
    width: u32, height: u32, inv: f32, exposure: f32,
    wb_r: f32, wb_g: f32, wb_b: f32, white: f32,
}

@group(0) @binding(0) var<uniform> Rp: R;
@group(0) @binding(1) var<storage, read> sums: array<u32>;
@group(0) @binding(2) var<storage, read_write> out8: array<u32>;
@group(0) @binding(3) var picture: texture_storage_2d<rgba16float, write>;

fn pcg(x: u32) -> u32 {
    let state = x * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn wide(i: u32) -> f32 {
    return f32(sums[i + 1u]) * 4294967296.0 + f32(sums[i]);
}

fn srgb(v: f32) -> f32 {
    if (v <= 0.0031308) { return 12.92 * v; }
    return 1.055 * pow(v, 1.0 / 2.4) - 0.055;
}

@compute @workgroup_size(8, 8)
fn resolve_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= Rp.width || gid.y >= Rp.height) { return; }
    let px = gid.y * Rp.width + gid.x;
    let base = px * 6u;
    let xyz = vec3<f32>(wide(base), wide(base + 2u), wide(base + 4u)) * Rp.inv;
    var rgb = vec3<f32>(
        3.2404542 * xyz.x - 1.5371385 * xyz.y - 0.4985314 * xyz.z,
        -0.9692660 * xyz.x + 1.8760108 * xyz.y + 0.0415560 * xyz.z,
        0.0556434 * xyz.x - 0.2040259 * xyz.y + 1.0572252 * xyz.z,
    ) * vec3<f32>(Rp.wb_r, Rp.wb_g, Rp.wb_b) * Rp.exposure;
    let lo = min(min(rgb.r, rgb.g), rgb.b);
    if (lo < 0.0) {
        let y = max(dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
        if (y <= 0.0) {
            rgb = vec3<f32>(0.0);
        } else {
            let t = y / (y - lo);
            rgb = vec3<f32>(y) + (rgb - vec3<f32>(y)) * t;
        }
    }
    let hi = max(max(rgb.r, rgb.g), rgb.b);
    if (hi > 1.0) {
        let w = clamp((hi - 1.0) / (Rp.white - 1.0), 0.0, 1.0);
        rgb = mix(rgb, vec3<f32>(hi), w * w);
    }
    let wp2 = Rp.white * Rp.white;
    let mapped = rgb * (vec3<f32>(1.0) + rgb / wp2) / (vec3<f32>(1.0) + rgb);
    let c = clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0));
    textureStore(picture, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(c, 1.0));
    let h = pcg(px * 3u + 101u);
    let d = vec3<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u)) / 256.0 - vec3<f32>(0.5);
    let s = clamp(floor(vec3<f32>(srgb(c.r), srgb(c.g), srgb(c.b)) * 255.0 + 0.5 + d), vec3<f32>(0.0), vec3<f32>(255.0));
    out8[px] = u32(s.r) | (u32(s.g) << 8u) | (u32(s.b) << 16u) | (255u << 24u);
}
