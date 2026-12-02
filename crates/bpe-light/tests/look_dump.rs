//! A quick look at every test scene on this machine's device: `LIGHT_OUT=<folder> cargo test -p bpe-light --test
//! look_dump -- --ignored`.

mod common;

use bpe_light::{Draw, FrameDesc, reference, scenes};

#[test]
#[ignore = "writes pictures for looking"]
fn dump() {
    let out = std::path::PathBuf::from(std::env::var("LIGHT_OUT").expect("LIGHT_OUT"));
    let only = std::env::var("LIGHT_ONLY").ok();
    let mut engine = common::engine();
    let (w, h) = (270, 480);
    for (name, scene) in scenes::all() {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|n| n == name)) {
            continue;
        }
        // The exact tracer first: its picture sets the exposure all three share.
        let pic = reference::render(&scene, w, h, scene.whole_table(), 200_000, 3, true);
        let exposure = bpe_light::measure::exposure_for(&pic.sums);
        common::save_png(
            &out.join(format!("{name}-reference.png")),
            w,
            h,
            &bpe_light::measure::resolve_srgb8(&pic.sums, exposure),
        );
        for draw in [Draw::Strips, Draw::Lines] {
            let mut f = FrameDesc::new(&scene, w, h, 64);
            f.draw = draw;
            f.exposure = exposure;
            let t = std::time::Instant::now();
            let stats = engine.draw(&scene, &f);
            let rgba = engine.picture_srgb8();
            eprintln!(
                "{name} {draw:?}: {} roots, {:.0} ms ({:.0} ms total)",
                stats.roots,
                stats.gpu_ms,
                t.elapsed().as_secs_f64() * 1e3
            );
            common::save_png(&out.join(format!("{name}-{draw:?}.png")), w, h, &rgba);
        }
    }
}
