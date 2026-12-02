//! A Sand scene's final (Sand S2, Task 5): made into the finals folder, found, stopped and gone on
//! with from its own take's restart point, held, and never used on another card.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bpe_core::{Address, Scene, SlotId, ThingId, Value};
use bpe_kit::things::sand::finals::SandMake;
use bpe_kit::things::sand::{SAND, new_sand_scene};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::MakeProgress;
use bpe_sand::SandGpu;
use bpe_sand::take::TakeReader;

fn card() -> Arc<SandGpu> {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    SandGpu::new(&device, &queue)
}

fn folder(name: &str) -> Finals {
    let d = std::env::temp_dir().join(format!("bpe-sand-finals-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    Finals::at(d)
}

/// The default Sand scene with 8 px grains, `seconds` long.
fn scene(seconds: f64) -> (Scene, bpe_core::Registry) {
    let reg = bpe_kit::registry();
    let mut scene = new_sand_scene(&reg, "");
    let sand = scene.order.iter().copied().find(|id| scene.things[id].kind == SAND).unwrap();
    scene.set_at(&reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(8.0)).unwrap();
    scene.set_at(&reg, &Address::own(ThingId::ROOT, "duration"), Value::Number(seconds)).unwrap();
    (scene, reg)
}

fn make_of(seconds: f64) -> SandMake {
    let (scene, reg) = scene(seconds);
    SandMake::of(&scene, &bpe_core::resolve(&scene, &reg), seconds).expect("a Sand scene")
}

#[test]
fn a_sand_final_is_made_and_found() {
    let gpu = card();
    let finals = folder("made");
    let make = make_of(3.0);
    assert_eq!(make.frames, 181);
    let card_name = bpe_kit::things::water::make::card_name(gpu.device());
    let before = make.status(&finals, &card_name);
    assert_eq!((before.made, before.needs, before.own), (0, 181, false));
    let book = make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    assert_eq!((book.frames, book.print), (181, make.print()));
    assert_eq!(book.points, [120]);
    let status = make.status(&finals, &card_name);
    assert!(status.complete() && status.own && status.good_at(180) && !status.good_at(181), "{status:?}");
    let mut reader = TakeReader::open(&finals.take_dir(make.print())).unwrap();
    assert_eq!(reader.frames(), 181);
    let last = reader.moment(180).unwrap();
    assert!(last.poses.iter().filter(|p| p[0].is_finite()).count() > 50, "the sand poured");
    assert!(!finals.by_itself(make.print()), "made by hand: kept");
    assert_eq!(make.status(&finals, "another card").made, 0, "a take on another card is not used");
    // Made again: found whole, nothing made.
    let progress = MakeProgress::default();
    make.make(&gpu, &finals, &progress, &AtomicBool::new(false)).unwrap();
    assert_eq!(progress.to.load(Ordering::Relaxed), 0, "it never started");
    std::fs::remove_dir_all(finals.dir()).ok();
}

#[test]
fn a_stopped_make_goes_on_from_its_last_point() {
    let gpu = card();
    let make = make_of(4.0);
    let whole = folder("whole");
    make.make(&gpu, &whole, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();

    let finals = folder("stopped");
    let progress = Arc::new(MakeProgress::default());
    let stop = Arc::new(AtomicBool::new(false));
    let watch = {
        let (progress, stop) = (progress.clone(), stop.clone());
        std::thread::spawn(move || {
            while progress.at.load(Ordering::Relaxed) < 150 && progress.phase.load(Ordering::Acquire) < 2 {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            stop.store(true, Ordering::Release);
        })
    };
    let part = make.make(&gpu, &finals, &progress, &stop).unwrap();
    watch.join().unwrap();
    assert!(part.frames >= 120 && part.frames < 241 && part.frames.is_multiple_of(60), "{}", part.frames);
    let card_name = bpe_kit::things::water::make::card_name(gpu.device());
    let status = make.status(&finals, &card_name);
    assert!(status.own && !status.complete() && status.restart == 120, "{status:?}");
    let again = MakeProgress::default();
    let book = make.make(&gpu, &finals, &again, &AtomicBool::new(false)).unwrap();
    assert_eq!(again.from.load(Ordering::Relaxed), 120, "it went on from its own restart point");
    assert_eq!(book.frames, 241);
    let mut a = TakeReader::open(&whole.take_dir(make.print())).unwrap();
    let mut b = TakeReader::open(&finals.take_dir(make.print())).unwrap();
    for f in [0, 119, 120, 180, 240] {
        let ma = a.moment(f).unwrap().clone();
        let mb = b.moment(f).unwrap();
        let same = ma.poses.len() == mb.poses.len()
            && ma
                .poses
                .iter()
                .zip(&mb.poses)
                .all(|(p, q)| p[0].to_bits() == q[0].to_bits() || p[0].is_nan() && q[0].is_nan());
        assert!(same && ma.looks == mb.looks, "moment {f} differs");
    }
    std::fs::remove_dir_all(whole.dir()).ok();
    std::fs::remove_dir_all(finals.dir()).ok();
}

#[test]
fn a_held_make_waits() {
    let gpu = card();
    let finals = folder("held");
    let make = make_of(2.0);
    let progress = Arc::new(MakeProgress::default());
    progress.hold.store(true, Ordering::Release);
    let stop = Arc::new(AtomicBool::new(false));
    let job = {
        let (make, finals, progress, stop, gpu) =
            (make.clone(), finals.clone(), progress.clone(), stop.clone(), gpu.clone());
        std::thread::spawn(move || make.make(&gpu, &finals, &progress, &stop))
    };
    while progress.phase.load(Ordering::Acquire) == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let at = progress.at.load(Ordering::Relaxed);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(progress.at.load(Ordering::Relaxed), at, "held: no frame made");
    progress.hold.store(false, Ordering::Release);
    let book = job.join().unwrap().unwrap();
    assert_eq!(book.frames, 121);
    std::fs::remove_dir_all(finals.dir()).ok();
}
