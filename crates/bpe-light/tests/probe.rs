//! The card follows the same paths as the exact tracer: test rays with the same choice bits meet the same surfaces
//! in the same order, at the same places, with the same light left (spec section 10, "card against the tracer").

use bpe_light::reference::Tracer;
use bpe_light::{EventKind, LightEngine, LightScene, ProbeEvent, ProbeRay, scenes};
use glam::Vec2;

fn rays(from: Vec2, spread: f32, n: usize, nm: f32, moment: f32) -> Vec<ProbeRay> {
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            let a = spread * (t - 0.5);
            ProbeRay {
                pos: from + Vec2::new(0.0, 0.3 * (t - 0.5)),
                dir: Vec2::new(a.cos(), a.sin()),
                wavelength: nm,
                moment,
                choices: (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                seed: 1 + i as u32,
            }
        })
        .collect()
}

fn compare(name: &str, scene: &LightScene, rays: &[ProbeRay], engine: &mut LightEngine) {
    let tracer = Tracer::new(scene);
    let card = engine.probe(scene, rays);
    let mut events = 0;
    for (i, (ray, got)) in rays.iter().zip(&card).enumerate() {
        let mut want: Vec<ProbeEvent> =
            tracer.trace_ray(ray).into_iter().take(bpe_light::engine::PROBE_EVENTS).collect();
        // A path coloured glass soaks up entirely ends on the card; the tracer follows it on with nothing left.
        if let Some(dark) = want.iter().position(|e| e.energy <= 0.0) {
            want.truncate(dark + 1);
        }
        // Single precision drifts with every bounce; compare while the path is still well pinned down.
        let n = want.len().min(got.len()).min(12);
        assert!(!got.is_empty() || want.is_empty(), "{name} ray {i}: card wrote nothing, tracer {want:?}");
        for k in 0..n {
            let (a, b) = (&want[k], &got[k]);
            let msg = || format!("{name} ray {i} event {k}:\n tracer {a:?}\n card   {b:?}");
            assert_eq!((a.kind, a.piece), (b.kind, b.piece), "{}", msg());
            // Single precision drifts further with each event (most where a path grazes a curve).
            assert!((a.pos - b.pos).length() < 2e-4 * (1 + k) as f32, "{}", msg());
            assert!((a.energy - b.energy).abs() < 2e-3 * a.energy.max(1e-3), "{}", msg());
            assert!((a.time_ns - b.time_ns).abs() < 1e-3 * a.time_ns.max(1.0), "{}", msg());
            assert_eq!(a.medium_after, b.medium_after, "{}", msg());
            if a.kind == EventKind::Scatter {
                break; // Scatter turns by a random angle; past it single precision may pick another surface.
            }
        }
        if want.len() < 12 && got.len() < 12 {
            assert_eq!(want.len(), got.len(), "{name} ray {i}: tracer {want:?}\n card {got:?}");
        }
        events += n;
    }
    eprintln!("{name}: {events} events agree over {} rays", rays.len());
    assert!(events > rays.len(), "{name}: too few events compared ({events})");
}

#[test]
fn card_follows_the_exact_tracer() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    let mut engine = LightEngine::new(device, queue);
    let left = Vec2::new(-0.27, 0.0);
    let cases: Vec<(&str, LightScene, Vec<ProbeRay>)> = vec![
        ("prism", scenes::prism(), rays(Vec2::new(-0.25, -0.1), 0.6, 48, 480.0, 0.0)),
        ("ball in air", scenes::ball_in_air(), rays(left, 0.3, 48, 550.0, 0.0)),
        ("ball in water", scenes::ball_in_water(), rays(left, 0.3, 48, 620.0, 0.0)),
        ("touching blocks", scenes::touching_blocks(), rays(left, 0.8, 48, 550.0, 0.0)),
        ("bubble", scenes::bubble_in_block(), rays(left, 0.3, 48, 550.0, 0.0)),
        ("ball on tank wall", scenes::ball_on_tank_wall(), rays(left, 0.4, 48, 550.0, 0.0)),
        ("half out of water", scenes::half_out_of_water(), rays(left, 0.4, 48, 550.0, 0.0)),
        ("lamp in tank", scenes::lamp_in_tank(), rays(Vec2::ZERO, 6.0, 48, 589.3, 0.0)),
        ("mirror room", scenes::mirror_room(20), rays(left, 1.0, 48, 638.0, 0.0)),
        ("lighthouse", scenes::lighthouse(0.3, 0.02), rays(Vec2::new(0.0, 0.0), 6.2, 48, 450.0, 0.5)),
        ("frosted, smoke, white", scenes::frosted_smoke_wall(), rays(left, 0.6, 48, 550.0, 0.0)),
        ("half mirror, colours", scenes::half_mirror_and_colours(), rays(left, 0.3, 48, 620.0, 0.0)),
        ("half mirror, blue", scenes::half_mirror_and_colours(), rays(left, 0.3, 48, 450.0, 0.0)),
        ("quartz block", scenes::spot_strip_panel(), rays(Vec2::new(-0.2, 0.05), 0.5, 48, 500.0, 0.0)),
    ];
    for (name, scene, rays) in cases {
        compare(name, &scene, &rays, &mut engine);
    }
}
