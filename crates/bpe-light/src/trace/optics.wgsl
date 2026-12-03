// Optics in single precision: index curves, group index, Fresnel, Snell; colour tables. Mirrors `optics/`.

const C_M_PER_NS: f32 = 0.299792458;
const D_LINE: f32 = 587.56;

fn raw_index(m: Material, nm: f32) -> f32 {
    let um = nm / 1000.0;
    let l2 = um * um;
    if (m.index_kind == 1u) {
        return m.b.x + m.b.y / l2;
    }
    var n2 = 1.0;
    for (var i = 0; i < 4; i = i + 1) {
        if (m.b[i] != 0.0) { n2 = n2 + m.b[i] * l2 / (l2 - m.c[i]); }
    }
    return sqrt(n2);
}

// The index of medium `med` (a piece, or -1 for air) at `nm`, at table point `p` (graded media change across).
fn index_of(med: i32, nm: f32, p: vec2<f32>, moment: f32) -> f32 {
    if (med < 0) { return 1.0; }
    let m = materials[pieces[med].material];
    if (m.kind == KIND_GLASS || m.kind == KIND_SMOKE) {
        return m.nd + P.colour_split * (raw_index(m, nm) - m.nd);
    }
    if (m.kind == KIND_GRADED) {
        let local = to_local(piece_pose(u32(med), moment), p);
        return m.n0 + m.gx * local.x + m.gy * local.y;
    }
    return 1.0;
}

fn group_index(med: i32, nm: f32, p: vec2<f32>, moment: f32) -> f32 {
    if (med < 0) { return 1.0; }
    let m = materials[pieces[med].material];
    if (m.kind == KIND_GLASS) {
        let h = 1.0;
        let dn = (index_of(med, nm + h, p, moment) - index_of(med, nm - h, p, moment)) / (2.0 * h);
        return index_of(med, nm, p, moment) - nm * dn;
    }
    return index_of(med, nm, p, moment);
}

fn is_graded(med: i32) -> bool {
    return med >= 0 && materials[pieces[med].material].kind == KIND_GRADED;
}

fn medium_vis(med: i32) -> f32 {
    if (med < 0) { return P.haze_vis; }
    let m = materials[pieces[med].material];
    if (m.kind == KIND_GLASS || m.kind == KIND_SMOKE) { return m.visibility; }
    return 0.0;
}

fn medium_thin(med: i32) -> f32 {
    if (med < 0) { return P.haze_thin; }
    return 0.0;
}

fn medium_density(med: i32) -> f32 {
    if (med < 0) { return 0.0; }
    let m = materials[pieces[med].material];
    if (m.kind == KIND_SMOKE) { return m.density; }
    return 0.0;
}

// (Rs, Rp) from n1 into n2 at cos_i; total internal reflection gives (1, 1).
fn fresnel(n1: f32, n2: f32, cos_i_in: f32) -> vec2<f32> {
    let cos_i = min(abs(cos_i_in), 1.0);
    let eta = n1 / n2;
    let sin2_t = eta * eta * max(1.0 - cos_i * cos_i, 0.0);
    if (sin2_t > 1.0) { return vec2<f32>(1.0, 1.0); }
    let cos_t = sqrt(1.0 - sin2_t);
    let rs = (n1 * cos_i - n2 * cos_t) / (n1 * cos_i + n2 * cos_t);
    let rp = (n2 * cos_i - n1 * cos_t) / (n2 * cos_i + n1 * cos_t);
    return vec2<f32>(rs * rs, rp * rp);
}

// The passed direction (normal facing the light), or the incoming one when nothing passes.
fn refract_dir(d: vec2<f32>, n: vec2<f32>, n1: f32, n2: f32) -> vec2<f32> {
    let cos_i = -dot(d, n);
    let eta = n1 / n2;
    let sin2_t = eta * eta * max(1.0 - cos_i * cos_i, 0.0);
    if (sin2_t > 1.0) { return d; }
    let cos_t = sqrt(1.0 - sin2_t);
    return normalize(eta * d + (eta * cos_i - cos_t) * n);
}

fn reflect_dir(d: vec2<f32>, n: vec2<f32>) -> vec2<f32> {
    return normalize(d - 2.0 * dot(d, n) * n);
}

fn rot2(v: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * v.x - s * v.y, s * v.x + c * v.y);
}

// The eye's curves times the luminance scale at `nm`.
fn cie(nm: f32) -> vec3<f32> {
    let f = clamp(nm - 380.0, 0.0, 400.0);
    let i = min(u32(floor(f)), 399u);
    let t = f - f32(i);
    let a = vec3<f32>(tables[TABLE_CIE + 3u * i], tables[TABLE_CIE + 3u * i + 1u], tables[TABLE_CIE + 3u * i + 2u]);
    let j = i + 1u;
    let b = vec3<f32>(tables[TABLE_CIE + 3u * j], tables[TABLE_CIE + 3u * j + 1u], tables[TABLE_CIE + 3u * j + 2u]);
    return mix(a, b, t);
}

// A mirror's reflectance at `nm` from its table (`TABLE_SILVER` for the walls), every nanometre.
fn metal(table: u32, nm: f32) -> f32 {
    let f = clamp(nm - 380.0, 0.0, 400.0);
    let i = min(u32(floor(f)), 399u);
    let t = f - f32(i);
    return mix(tables[table + i], tables[table + i + 1u], t);
}

// How strongly medium `med` soaks up light at `nm`, per metre (coloured glass; 0 for anything else).
fn absorb_at(med: i32, nm: f32) -> f32 {
    if (med < 0) { return 0.0; }
    let m = materials[pieces[med].material];
    if (m.absorb == 0u) { return 0.0; }
    let f = clamp((nm - 380.0) * 0.25, 0.0, 100.0);
    let i = min(u32(floor(f)), 99u);
    let t = f - f32(i);
    return mix(tables[m.absorb + i], tables[m.absorb + i + 1u], t);
}

// A light's wavelength at cumulative share `u`.
fn spectrum_at(l: Light, u_in: f32) -> f32 {
    let u = clamp(u_in, 0.0, 1.0);
    if (l.discrete == 1u) {
        return tables[l.spectrum + min(u32(u * 256.0), 255u)];
    }
    let f = u * 255.0;
    let k = min(u32(f), 254u);
    let t = f - f32(k);
    return mix(tables[l.spectrum + k], tables[l.spectrum + k + 1u], t);
}
