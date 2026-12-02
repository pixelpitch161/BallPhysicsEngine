//! TEMPORARY: what one Lighthouse sample writes.
mod common;
use bpe_light::{Draw, FrameDesc, scenes};

#[test]
#[ignore = "probe"]
fn speed_probe() {
    let mut engine = common::engine();
    let (w, h): (u32, u32) = std::env::var("SP_SIZE").ok().map_or((1080, 1920), |s| {
        let mut it = s.split('x').map(|v| v.parse().unwrap());
        (it.next().unwrap(), it.next().unwrap())
    });
    let samples: u32 = std::env::var("SP_SAMPLES").ok().map_or(1, |s| s.parse().unwrap());
    let scene = scenes::lighthouse(0.03, 0.0);
    let mut f = FrameDesc::new(&scene, w, h, samples);
    f.draw = Draw::Strips;
    f.scatter_samples = 8;
    let t = std::time::Instant::now();
    let st = engine.draw(&scene, &f);
    eprintln!("draw {:?} in {:.0} ms", st, t.elapsed().as_secs_f64() * 1e3);
}
