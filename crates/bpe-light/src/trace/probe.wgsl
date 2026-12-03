// Test rays, laid out in `tables` from `P.ray_offset`, 12 words each: position, direction, wavelength, moment, the
// two words of choice bits, the seed. Each follows its choice bits and writes its events (`PROBE_WORDS` words each).

const RAY_WORDS: u32 = 12u;

@compute @workgroup_size(64)
fn probe_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= P.n_rays) { return; }
    let r = P.ray_offset + gid.x * RAY_WORDS;
    g_ray = gid.x;
    g_used = 0u;
    g_written = 0u;
    g_choices = vec2<u32>(bitcast<u32>(tables[r + 6u]), bitcast<u32>(tables[r + 7u]));
    var p: Path;
    p.pos = vec2<f32>(tables[r], tables[r + 1u]);
    p.dir = normalize(vec2<f32>(tables[r + 2u], tables[r + 3u]));
    p.lanes = vec4<f32>(tables[r + 4u]);
    p.energy = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    p.mask = 1u;
    p.fs = 0.5;
    p.time = 0.0;
    p.moment = tables[r + 5u];
    p.medium = medium_at(p.pos, p.moment);
    p.events = 0u;
    p.scatters = 0u;
    p.seed = bitcast<u32>(tables[r + 8u]);
    p.start = 1.0;
    p.dist = 0.0;
    g_fade = 0.0;
    follow(&p);
}
