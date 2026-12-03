//! The exact tracer's own checks against the textbook (spec section 10): a prism's deviation, a ball lens's focus in
//! air and under water, touching blocks, a bubble, energy kept, the graded medium, a lamp under water.

use bpe_light::optics::{self, D_LINE};
use bpe_light::reference::{self, Tracer};
use bpe_light::{EventKind, Glass, Outline, Piece, Pose, ProbeEvent, ProbeRay, scenes};
use glam::Vec2;

fn ray(pos: Vec2, dir: Vec2, nm: f32) -> ProbeRay {
    ProbeRay { pos, dir: dir.normalize(), wavelength: nm, moment: 0.0, choices: 0, seed: 1 }
}

fn dir_between(a: &ProbeEvent, b: &ProbeEvent) -> [f64; 2] {
    let d = [f64::from(b.pos.x - a.pos.x), f64::from(b.pos.y - a.pos.y)];
    let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
    [d[0] / l, d[1] / l]
}

#[test]
fn prism_deviation_matches_the_formula() {
    let scene = scenes::prism();
    let tracer = Tracer::new(&scene);
    let a20 = 20f64.to_radians();
    let d = [a20.cos(), a20.sin()];
    // Aimed at the middle of the left face (corner up, circumradius 0.08).
    let mid = [-0.08 * 3f64.sqrt() / 4.0, 0.02];
    let start = [mid[0] - 0.2 * d[0], mid[1] - 0.2 * d[1]];
    let normal = [150f64.to_radians().cos(), 150f64.to_radians().sin()];
    let theta_i = (-(d[0] * normal[0] + d[1] * normal[1])).acos();
    for nm in [450.0, 550.0, 650.0] {
        let events = tracer.trace_ray(&ray(
            Vec2::new(start[0] as f32, start[1] as f32),
            Vec2::new(d[0] as f32, d[1] as f32),
            nm,
        ));
        assert!(events.len() >= 3, "{events:?}");
        assert_eq!((events[0].kind, events[1].kind), (EventKind::Refract, EventKind::Refract));
        let out = dir_between(&events[1], &events[2]);
        let got = (d[0] * out[1] - d[1] * out[0]).atan2(d[0] * out[0] + d[1] * out[1]).abs();
        let n = optics::glass_curve(Glass::Crown).index(f64::from(nm), 1.0);
        let a = 60f64.to_radians();
        let want = theta_i + (n * (a - (theta_i.sin() / n).asin()).sin()).asin() - a;
        // The start is in single precision; the deviation is still exact to well under a microradian.
        assert!((got - want).abs() < 1e-6, "{nm} nm: deviation {got} want {want}");
    }
}

fn axis_crossing(events: &[ProbeEvent], from: usize) -> f64 {
    let (a, b) = (events[from].pos, events[from + 1].pos);
    let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
    ax + (bx - ax) * (-ay / (by - ay))
}

#[test]
fn ball_lens_focus_in_air_and_under_water() {
    let r = 0.05;
    let crown = optics::glass_curve(Glass::Crown).index(D_LINE, 1.0);
    let water = optics::glass_curve(Glass::Water).index(D_LINE, 1.0);
    for (scene, outside, first) in [(scenes::ball_in_air(), 1.0, 0usize), (scenes::ball_in_water(), water, 1)] {
        let tracer = Tracer::new(&scene);
        let events = tracer.trace_ray(&ray(Vec2::new(-0.27, (r * 0.01) as f32), Vec2::X, D_LINE as f32));
        // Into the ball and out again (after the tank's wall under water).
        assert_eq!(events[first].piece, 0, "{events:?}");
        assert_eq!(events[first + 1].piece, 0, "{events:?}");
        let x = axis_crossing(&events, first + 1);
        let nr = crown / outside;
        let f = nr * r / (2.0 * (nr - 1.0));
        assert!((x - f).abs() / f < 0.005, "focus {x} want {f} (outside {outside})");
    }
}

#[test]
fn touching_blocks_bend_nothing() {
    let scene = scenes::touching_blocks();
    let mut one = scene.clone();
    one.pieces = vec![Piece::glass(Outline::rect(0.2, 0.3), Glass::Crown, Pose::at(0.0, 0.0))];
    let r = ray(Vec2::new(-0.27, -0.12), Vec2::new(30f32.to_radians().cos(), 30f32.to_radians().sin()), 550.0);
    let two = Tracer::new(&scene).trace_ray(&r);
    let single = Tracer::new(&one).trace_ray(&r);
    assert_eq!(two.len(), single.len(), "{two:?}\n{single:?}");
    for (a, b) in two.iter().zip(&single) {
        assert_eq!(a.kind, b.kind);
        assert!((a.pos - b.pos).length() < 1e-6, "{a:?} {b:?}");
    }
    assert!(two.iter().all(|e| e.pos.x.abs() > 0.01), "an event at the join: {two:?}");
}

#[test]
fn bubble_in_block_spreads_light() {
    let scene = scenes::bubble_in_block();
    let tracer = Tracer::new(&scene);
    let up = tracer.trace_ray(&ray(Vec2::new(-0.27, 0.015), Vec2::X, 550.0));
    let down = tracer.trace_ray(&ray(Vec2::new(-0.27, -0.015), Vec2::X, 550.0));
    let last = |e: &[ProbeEvent]| dir_between(&e[e.len() - 2], &e[e.len() - 1]);
    assert!(last(&up)[1] > 0.05 && last(&down)[1] < -0.05, "{up:?}\n{down:?}");
    assert!(up.iter().any(|e| e.piece == 0), "the bubble was not met: {up:?}");
}

#[test]
fn energy_is_kept() {
    for scene in [
        scenes::prism(),
        scenes::mirror_room(20),
        scenes::frosted_smoke_wall(),
        scenes::lighthouse(0.0, 0.01),
        scenes::half_mirror_and_colours(),
        scenes::spot_strip_panel(),
        scenes::sun_rays(),
        scenes::fading_lamps(),
    ] {
        let pic = reference::render(&scene, 54, 96, scene.whole_table(), 3000, 7, false);
        let l = pic.ledger;
        let out = l.left + l.absorbed + l.thinned + l.caught;
        assert!(l.emitted > 0.0);
        assert!((out - l.emitted).abs() <= 1e-9 * l.emitted, "{l:?}");
    }
}

#[test]
fn graded_medium_keeps_its_snell_invariant() {
    let scene = scenes::graded_arc();
    let tracer = Tracer::new(&scene).with_steps();
    let events = tracer.trace_ray(&ray(Vec2::new(-0.27, -0.1), Vec2::X, 550.0));
    let steps: Vec<&ProbeEvent> = events.iter().filter(|e| e.kind == EventKind::Step).collect();
    assert!(steps.len() > 300, "{} steps", steps.len());
    let start = 1.4 + 0.6 * -0.1;
    let mut rose = false;
    for w in steps.windows(2) {
        let (a, b) = (w[0].pos, w[1].pos);
        let d = (b - a).normalize();
        let y = f64::from(0.5 * (a.y + b.y));
        let invariant = (1.4 + 0.6 * y) * f64::from(d.x);
        assert!((invariant - start).abs() < 1e-4, "invariant {invariant} at y {y}");
        rose |= d.y > 0.05;
    }
    assert!(rose, "the path did not curve towards the higher index");
}

#[test]
fn lamp_inside_a_tank_starts_in_water() {
    let scene = scenes::lamp_in_tank();
    let events = Tracer::new(&scene).trace_ray(&ray(Vec2::ZERO, Vec2::X, D_LINE as f32));
    let first = events[0];
    assert_eq!((first.kind, first.piece, first.medium_after), (EventKind::Refract, 0, -1), "{events:?}");
    assert!((first.pos.x - 0.15).abs() < 1e-6);
    let n = optics::glass_curve(Glass::Water).index(D_LINE, 1.0);
    let r = ((n - 1.0) / (n + 1.0)).powi(2);
    assert!((f64::from(first.energy) - (1.0 - r)).abs() < 1e-6);
}

#[test]
fn hard_places_end_cleanly() {
    for scene in [scenes::ball_on_tank_wall(), scenes::half_out_of_water()] {
        let tracer = Tracer::new(&scene);
        for i in 0..50 {
            let y = -0.25 + 0.5 * i as f32 / 49.0;
            let events = tracer.trace_ray(&ProbeRay { choices: 0x5555, ..ray(Vec2::new(-0.27, y), Vec2::X, 550.0) });
            assert!(events.iter().all(|e| e.pos.is_finite() && e.energy.is_finite()));
            assert!(events.len() < 64, "{events:?}");
        }
    }
}

#[test]
fn a_half_mirror_sends_half_each_way() {
    let scene = scenes::half_mirror_and_colours();
    let tracer = Tracer::new(&scene);
    let through = tracer.trace_ray(&ray(Vec2::new(-0.27, 0.0), Vec2::X, 650.0));
    let back = tracer.trace_ray(&ProbeRay { choices: 1, ..ray(Vec2::new(-0.27, 0.0), Vec2::X, 650.0) });
    assert_eq!((through[0].kind, through[0].piece), (EventKind::Refract, 0), "{through:?}");
    assert_eq!((back[0].kind, back[0].piece), (EventKind::Reflect, 0), "{back:?}");
    // Half each way (the haze on the way takes a little).
    assert!((through[0].energy - back[0].energy).abs() < 1e-6);
    assert!((through[0].energy - 0.5).abs() < 0.01, "{through:?}");
    // No bending: the path through goes on straight to the red glass.
    assert_eq!(through[1].piece, 2);
    assert!(through[1].pos.y.abs() < 1e-6, "{through:?}");
    // The reflected half goes straight up to the gold mirror, which keeps most of red.
    assert_eq!((back[1].kind, back[1].piece), (EventKind::Reflect, 1), "{back:?}");
    assert!((back[1].pos.x + 0.12).abs() < 1e-5);
    let gold = optics::metal_reflectance(bpe_light::Metal::Gold, 650.0);
    let kept = f64::from(back[1].energy / back[0].energy);
    assert!((kept - gold).abs() < 0.02, "kept {kept}, gold {gold}");
}

#[test]
fn coloured_glass_soaks_up_other_colours() {
    let scene = scenes::half_mirror_and_colours();
    let tracer = Tracer::new(&scene);
    let left = |nm: f32| {
        let e = tracer.trace_ray(&ray(Vec2::new(-0.27, 0.0), Vec2::X, nm));
        // Leaving the red block (piece 2) by its far face.
        let out = e.iter().filter(|e| e.piece == 2).nth(1).copied().unwrap_or_else(|| panic!("{e:?}"));
        f64::from(out.energy)
    };
    // 6 cm of glass at depth 1 is thirty filters' worth: red keeps most, green is gone.
    assert!(left(650.0) > 0.2, "red {}", left(650.0));
    assert!(left(530.0) < 1e-6, "green {}", left(530.0));
}

#[test]
fn a_fading_lamp_fades_as_one_over_distance() {
    use bpe_light::reference::light_fade;
    let scene = scenes::fading_lamps();
    assert!((light_fade(&scene.lights[0]) - 0.1).abs() < 1e-7);
    // Thin haze takes light by the metre; the fade is on top: D / (D + d).
    let mut clear = scene.clone();
    clear.table.haze.thinning = 0.0;
    clear.pieces.clear();
    clear.lights.truncate(1);
    clear.table.walls = [bpe_light::Wall::Open; 4];
    let pic = reference::render(&clear, 54, 96, clear.whole_table(), 2000, 3, false);
    let l = pic.ledger;
    // Every path leaves through the open walls with what the fade left; the rest the fade soaked up.
    assert!(l.thinned == 0.0 && l.absorbed > 0.0);
    // The lamp sits 0.25 m up a 1 m table: its paths meet a wall 0.28 to 0.85 m away, so they keep 0.1 to 0.26.
    let kept = l.left / l.emitted;
    assert!((0.1..0.3).contains(&kept), "kept {kept}");
}
