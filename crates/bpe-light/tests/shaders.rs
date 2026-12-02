//! The card programs build on this machine's graphics device and run both ways of drawing.

use bpe_light::{Draw, FrameDesc, scenes};

#[test]
fn programs_build_and_run() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    let mut engine = bpe_light::LightEngine::new(device, queue);
    let scene = scenes::prism();
    let t = std::time::Instant::now();
    engine.draw(&scene, &FrameDesc::new(&scene, 16, 16, 1));
    eprintln!("tracing program built and run in {:.1} s", t.elapsed().as_secs_f64());
    let lines = FrameDesc { draw: Draw::Lines, ..FrameDesc::new(&scene, 16, 16, 1) };
    engine.draw(&scene, &lines);
    assert!(engine.sums().iter().any(|s| s[1] > 0.0), "lines drew nothing");
}
