// ---- moving ------------------------------------------------------------------------------------

// Each awake grain moves (semi-implicit Euler: its speed from the step's force and gravity, then
// its place from its speed), its speed capped. A grain whose middle leaves the course is gone.
@compute @workgroup_size(64)
fn cs_move(@builtin(global_invocation_id) gid: vec3<u32>) {
    let t = gid.x;
    if t >= atomicLoad(&atoms[A_N]) {
        return;
    }
    let i = list_at(t);
    var g = grains[i];
    if !alive(g) {
        return;
    }
    let h = head_of(g);
    let fo = force[i];
    let dt = fr.time.x;
    var v = g.vel.xy + (fo.xy / mass_of(g, h) + fr.time.yz) * dt;
    var w = g.vel.z + fo.z / inertia_of(g, h) * dt;
    let sp = length(v);
    if sp > fr.time.w {
        v = v * (fr.time.w / sp);
    }
    if !(abs(v.x) < 1e30 && abs(v.y) < 1e30) {
        v = vec2<f32>(0.0);
    }
    if !(abs(w) < 1e30) {
        w = 0.0;
    }
    var p = g.pose.xy + v * dt;
    var a = g.pose.z + w * dt;
    let pi = 3.14159265358979;
    if a > pi {
        a = a - 2.0 * pi;
    } else if a < -pi {
        a = a + 2.0 * pi;
    }
    // No circle's middle goes inside a solid: one driven in (a rock's hard landing through fine sand
    // on a thin wall) is put back on the face and loses its speed into it. A fine grain's step is
    // under half the thinnest wall, so the face is always the one it came from, and a wall's slope
    // never turns round under a circle to push it on through.
    var moved = g;
    moved.pose = vec4<f32>(p, a, g.pose.w);
    var worst = 0.0;
    var out = vec2<f32>(0.0);
    for (var k = 0u; k < circles_of(h).y; k = k + 1u) {
        let c = circle_at(moved, h, k);
        let d = field_at(c.xy);
        if d < worst {
            let s = field_slope(c.xy);
            let l = length(s);
            if l > 1e-6 {
                worst = d;
                out = s / l;
            }
        }
    }
    if worst < 0.0 {
        p = p - worst * out;
        v = v - min(dot(v, out), 0.0) * out;
    }
    let margin = 3.0 * fr.lay.z;
    let lo = fr.lay.xy + vec2<f32>(margin);
    let hi = fr.lay.xy + vec2<f32>(f32(fr.lsz.x - 1u), f32(fr.lsz.y - 1u)) * fr.lay.z - vec2<f32>(margin);
    if !(p.x > lo.x && p.x < hi.x && p.y > lo.y && p.y < hi.y) {
        g.info.y = g.info.y & ~ALIVE;
        grains[i].info = g.info;
        atomicAdd(&atoms[A_LEFT], 1u);
    }
    atomicMax(&atoms[A_FASTEST], bitcast<u32>(length(v)));
    grains[i].pose = vec4<f32>(p, a, g.pose.w);
    grains[i].vel = vec4<f32>(v, w, 0.0);
    // The contacts of this step (cs_contact), for the next step's share of stopping a roll.
    grains[i].info.w = bitcast<u32>(fo.w);
}
