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
    for _ in 0..2 {
        let t = std::time::Instant::now();
        let st = engine.draw(&scene, &f);
        eprintln!("draw {:?} in {:.0} ms", st, t.elapsed().as_secs_f64() * 1e3);
    }
}

#[test]
#[ignore = "probe"]
fn grain_probe() {
    let mut engine = common::engine();
    let (w, h): (u32, u32) = std::env::var("SP_SIZE").ok().map_or((540, 960), |s| {
        let mut it = s.split('x').map(|v| v.parse().unwrap());
        (it.next().unwrap(), it.next().unwrap())
    });
    let samples: u32 = std::env::var("SP_SAMPLES").ok().map_or(16, |s| s.parse().unwrap());
    let scene = scenes::lighthouse(0.03, 0.0);
    let mut f = FrameDesc::new(&scene, w, h, samples);
    f.scatter_samples = 8;
    let t = std::time::Instant::now();
    engine.draw(&scene, &f);
    let a = engine.picture_srgb8();
    engine.draw(&scene, &FrameDesc { frame: 1, ..f });
    let b = engine.picture_srgb8();
    let g = bpe_light::measure::grain(&a, &b);
    eprintln!(
        "GRAIN {w}x{h} {samples} samples: rms {:.2} p99.9 {:.1} ({:.1} s)",
        g.rms,
        g.p999,
        t.elapsed().as_secs_f64()
    );
    if let Ok(out) = std::env::var("SP_OUT") {
        common::save_png(std::path::Path::new(&format!("{out}-a.png")), w, h, &a);
        let d: Vec<u8> = a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .flat_map(|(p, q)| {
                let m = (0..3).map(|c| (i32::from(p[c]) - i32::from(q[c])).unsigned_abs()).max().unwrap();
                let v = (m * 16).min(255) as u8;
                [v, v, v, 255]
            })
            .collect();
        common::save_png(std::path::Path::new(&format!("{out}-diff.png")), w, h, &d);
    }
}
