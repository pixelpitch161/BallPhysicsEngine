//! Water mode part 8: Make final. A small Water scene's final made at 8 px into a temporary finals
//! folder: it reads back as the draft plays (with its wet marks), a remake from a restart point
//! equals a make in one go (its wet marks too), a stopped make keeps its whole chunks, slow motion
//! keeps more moments, and a make the disk has no room for is refused; a make by itself is marked,
//! held and paced (Water fixes R1). `water_final_speed` (by hand, and in the card job's timing step)
//! times a one-screen final at 2 px:
//! `cargo test --release -p bpe-kit --test water_final -- --ignored --nocapture water_final_speed`;
//! `water_final_beside_the_draft` times Auto draft detail's cells and the draft beside a make.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bpe_core::{Address, Registry, Scene, SlotId, Stroke, Strokes, ThingId, Value};
use bpe_kit::things::water::draft::{FINAL_MOST, Speeds, WaterSetup};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::{MakeFinal, MakeProgress, this_card};
use bpe_kit::things::water::{LIQUID, PIECE, POUR, course_of, new_water_scene};
use bpe_water::WaterGpu;
use bpe_water::take::{Chunk, FrameCodec, chunk};
use glam::Vec2;

fn card() -> Option<Arc<WaterGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(WaterGpu::new(&device, &queue))
}

fn set(scene: &mut Scene, id: ThingId, slot: SlotId, key: &str, v: Value) {
    scene.things.get_mut(&id).unwrap().slots.get_mut(&slot).unwrap().params.set(key, v);
}

fn add(scene: &mut Scene, reg: &Registry, kind: &str, at: Vec2) -> ThingId {
    let id = bpe_kit::add_thing(scene, reg, kind, ThingId::ROOT).unwrap();
    scene.things.get_mut(&id).unwrap().transform.position = at;
    id
}

/// A 400 px box carved in the rock, a 160 px fill at its foot and a tap (from `starts` s) above it.
fn small(reg: &Registry, starts: f64) -> (Scene, ThingId) {
    let mut scene = new_water_scene(reg, "");
    let course = course_of(&scene).unwrap();
    let hole = Stroke { points: vec![[0.0, 0.0]], size: 200.0, strength: 1.0, square: true, ..Default::default() };
    set(&mut scene, course, SlotId::Form, "carved", Value::Strokes(Strokes { list: vec![hole] }));
    add(&mut scene, reg, LIQUID, Vec2::ZERO);
    let fill = add(&mut scene, reg, POUR, Vec2::new(0.0, 120.0));
    set(&mut scene, fill, SlotId::Main, "kind", Value::Choice("fill_at_the_start".into()));
    set(&mut scene, fill, SlotId::Main, "fill_size", Value::Vec2([160.0, 160.0]));
    let tap = add(&mut scene, reg, POUR, Vec2::new(-60.0, -150.0));
    set(&mut scene, tap, SlotId::Main, "starts", Value::Number(starts));
    (scene, tap)
}

/// `scene`'s final at 8 px, `seconds` long.
fn final_of(scene: &Scene, reg: &Registry, seconds: f64) -> MakeFinal {
    let resolved = bpe_core::resolve(scene, reg);
    let mut make = MakeFinal::of(scene, &resolved, seconds);
    make.setup = Arc::new(WaterSetup::final_of(scene, &resolved).with_cell(8.0));
    make
}

fn folder(name: &str) -> Finals {
    let d = std::env::temp_dir().join(format!("bpe-final-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    Finals::at(d)
}

fn chunk_bytes(dir: &Path, second: u32) -> Vec<u8> {
    std::fs::read(chunk::chunk_path(dir, second)).unwrap()
}

fn wet_bytes(dir: &Path, second: u32) -> Vec<u8> {
    std::fs::read(chunk::wet_path(dir, second)).unwrap()
}

/// A final made reads back moment by moment, in order, and its frame 60 is the draft's.
#[test]
fn a_final_is_made_and_reads_back() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (scene, _) = small(&reg, 0.5);
    let make = final_of(&scene, &reg, 2.0);
    let finals = folder("made");
    let progress = MakeProgress::default();
    let head = make.make(&gpu, &finals, &progress, &AtomicBool::new(false)).unwrap();
    assert_eq!(head.frames, 120);
    assert_eq!(head.chunks.len(), 3, "seconds 0, 1 and the last frame's end");
    assert_eq!(head.points, vec![], "no restart point before 2 s");
    assert!(make.status(&finals, this_card()).complete());
    assert!((progress.share() - 1.0).abs() < 1e-6);
    let dir = finals.take_dir(head.print);
    // (Its first moment, kept before any frame is played, holds the fill's drops too.)
    let first = FrameCodec::new().decode(&Chunk::open(&dir, 0).unwrap().bytes(0).unwrap(), &head.layout()).unwrap();
    assert!(first.len() > 1000, "the first moment holds the fill: {}", first.len());
    let mut c = Chunk::open(&dir, 1).unwrap();
    let times: Vec<f64> = c.moments().map(|m| m.time()).collect();
    assert_eq!(times.len(), 60);
    assert!(times.windows(2).all(|w| w[0] < w[1]));
    // (The draft at 8 px is the same physics.)
    let field = make.setup.field();
    let mut body = make.setup.start(gpu.clone(), &field, FINAL_MOST);
    while body.frames() < 60 {
        make.setup.set_inputs(&mut body, &field, FINAL_MOST);
        body.frame();
    }
    let frame = FrameCodec::new().decode(&c.bytes(0).unwrap(), &head.layout()).unwrap();
    let drops = body.read();
    assert_eq!(frame.len(), drops.len(), "every drop of frame 60");
    assert!(drops.len() > 1000);
    // Each chunk has its wet marks: the nodes wet by a frame are wet in every later chunk's too.
    let nodes = head.layout().nodes();
    let marks: Vec<Vec<u32>> = (0..3).map(|s| chunk::read_wet(&dir, s, nodes).unwrap()).collect();
    let wet_by = |m: &[u32], frame: u32| m.iter().filter(|&&f| f <= frame).count();
    assert!(wet_by(&marks[0], 0) > 100, "the fill wets its nodes at the start");
    assert!(wet_by(&marks[1], 119) > wet_by(&marks[0], 59), "the tap wets more");
    assert!(marks[0].iter().zip(&marks[1]).all(|(a, b)| *a > 60 || a == b), "a mark never moves");
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// A physics edit after the first restart point remakes only from it, and the chunks it remakes
/// are, byte for byte, those of the changed scene's final made from the start.
#[test]
fn a_final_remade_from_a_restart_point_equals_one_made_in_one_go() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (mut scene, tap) = small(&reg, 2.5);
    let finals = folder("remade");
    let stop = AtomicBool::new(false);
    let first = final_of(&scene, &reg, 4.0).make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(first.points, vec![120]);
    set(&mut scene, tap, SlotId::Main, "rate", Value::Number(2.0));
    let changed = final_of(&scene, &reg, 4.0);
    let status = changed.status(&finals, this_card());
    assert!(!status.own && status.restart == 120, "{status:?}");
    let progress = MakeProgress::default();
    let second = changed.make(&gpu, &finals, &progress, &stop).unwrap();
    assert_eq!(progress.from.load(Ordering::Relaxed), 120, "made from the point at 2 s");
    let fresh = folder("fresh");
    let whole = changed.make(&gpu, &fresh, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(second.print, whole.print);
    let (a, b) = (finals.take_dir(second.print), fresh.take_dir(whole.print));
    for s in 0..=4 {
        assert!(chunk_bytes(&a, s) == chunk_bytes(&b, s), "chunk {s} is the same");
        assert!(wet_bytes(&a, s) == wet_bytes(&b, s), "chunk {s}'s wet marks are the same");
    }
    assert!(chunk_bytes(&a, 0) == chunk_bytes(&finals.take_dir(first.print), 0), "the first chunks are shared");
    assert!(chunk_bytes(&a, 3) != chunk_bytes(&finals.take_dir(first.print), 3), "the tail is remade");
    std::fs::remove_dir_all(finals.dir()).ok();
    std::fs::remove_dir_all(fresh.dir()).ok();
}

/// A final with a Keyframed paddle: a key moved after the restart point remakes only from it, the
/// remade chunks (their moments keep where the paddle is) byte for byte those made in one go.
#[test]
fn a_final_with_a_moving_paddle_remakes_from_the_key_before() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (mut scene, _) = small(&reg, 9.0);
    let paddle = add(&mut scene, &reg, PIECE, Vec2::new(-120.0, 120.0));
    set(&mut scene, paddle, SlotId::Form, "piece", Value::Choice("pillar".into()));
    set(&mut scene, paddle, SlotId::Form, "size", Value::Vec2([20.0, 140.0]));
    set(&mut scene, paddle, SlotId::Moves, "moves", Value::Choice("keyframed".into()));
    let offset = Address { thing: paddle, slot: Some(SlotId::Moves), key: "offset".into() };
    for (t, x) in [(0.0, 0.0), (1.0, 200.0), (2.5, 60.0), (3.5, 160.0)] {
        scene.set_key(&reg, &offset, t, Value::Vec2([x, 0.0])).unwrap();
    }
    let finals = folder("paddle");
    let stop = AtomicBool::new(false);
    let first = final_of(&scene, &reg, 4.0).make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(first.points, vec![120]);
    scene.set_key(&reg, &offset, 3.5, Value::Vec2([100.0, 0.0])).unwrap();
    let changed = final_of(&scene, &reg, 4.0);
    let status = changed.status(&finals, this_card());
    assert!(!status.own && status.restart == 120, "{status:?}");
    let second = changed.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    let fresh = folder("paddle-fresh");
    let whole = changed.make(&gpu, &fresh, &MakeProgress::default(), &stop).unwrap();
    let (a, b) = (finals.take_dir(second.print), fresh.take_dir(whole.print));
    for s in 0..=4 {
        assert!(chunk_bytes(&a, s) == chunk_bytes(&b, s), "chunk {s} is the same");
    }
    let mut c = Chunk::open(&b, 3).unwrap();
    let frame = FrameCodec::new().decode(&c.bytes(30).unwrap(), &whole.layout()).unwrap();
    let want = changed.setup.poses_at(c.moments().nth(30).unwrap().time());
    assert_eq!(frame.poses.len(), 1);
    assert!((frame.poses[0].0.at - want[0].at).length() < 1e-3, "{:?} is not {want:?}", frame.poses);
    std::fs::remove_dir_all(finals.dir()).ok();
    std::fs::remove_dir_all(fresh.dir()).ok();
}

/// A final with a Driven wheel (its Motor keyed) and a Driven float in its pool: the wheel turns and
/// the float moves, a moved Motor key remakes from the key before it, and the remade final is the
/// same byte for byte as one made in one go (the restart point kept how the driven parts moved).
#[test]
fn a_final_with_driven_parts_remakes_from_the_motor_key_before() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (mut scene, _) = small(&reg, 9.0);
    let wheel = add(&mut scene, &reg, PIECE, Vec2::new(0.0, 110.0));
    set(&mut scene, wheel, SlotId::Form, "piece", Value::Choice("pillar".into()));
    set(&mut scene, wheel, SlotId::Form, "size", Value::Vec2([20.0, 120.0]));
    set(&mut scene, wheel, SlotId::Moves, "moves", Value::Choice("driven".into()));
    set(&mut scene, wheel, SlotId::Moves, "joint", Value::Choice("pin".into()));
    let motor = Address { thing: wheel, slot: Some(SlotId::Moves), key: "motor".into() };
    for (t, v) in [(0.0, 0.0), (1.0, 0.5), (2.5, 1.0), (3.5, 0.25)] {
        scene.set_key(&reg, &motor, t, Value::Number(v)).unwrap();
    }
    let float = add(&mut scene, &reg, PIECE, Vec2::new(-50.0, 0.0));
    set(&mut scene, float, SlotId::Form, "piece", Value::Choice("pillar".into()));
    set(&mut scene, float, SlotId::Form, "size", Value::Vec2([40.0, 24.0]));
    set(&mut scene, float, SlotId::Moves, "moves", Value::Choice("driven".into()));
    set(&mut scene, float, SlotId::Moves, "weight", Value::Number(0.5));
    let finals = folder("driven");
    let stop = AtomicBool::new(false);
    let first = final_of(&scene, &reg, 4.0).make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(first.points, vec![120]);
    let dir = finals.take_dir(first.print);
    let mut c = Chunk::open(&dir, 1).unwrap();
    let frame = FrameCodec::new().decode(&c.bytes(30).unwrap(), &first.layout()).unwrap();
    assert_eq!(frame.poses.len(), 2);
    let (w, f) = (frame.poses[0].0, frame.poses[1].0);
    assert!(w.turn.abs() > 0.2 && frame.poses[0].1.turn > 0.5, "the wheel turns by its motor: {w:?}");
    assert!((w.at - Vec2::new(0.0, 110.0)).length() < 1e-3, "round its place: {w:?}");
    assert!(f.at.y > 10.0, "the float fell into the pool: {f:?}");
    scene.set_key(&reg, &motor, 3.5, Value::Number(-0.5)).unwrap();
    let changed = final_of(&scene, &reg, 4.0);
    let status = changed.status(&finals, this_card());
    assert!(!status.own && status.restart == 120, "{status:?}");
    let second = changed.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    let fresh = folder("driven-fresh");
    let whole = changed.make(&gpu, &fresh, &MakeProgress::default(), &stop).unwrap();
    let (a, b) = (finals.take_dir(second.print), fresh.take_dir(whole.print));
    for s in 0..=4 {
        assert!(chunk_bytes(&a, s) == chunk_bytes(&b, s), "chunk {s} is the same");
    }
    std::fs::remove_dir_all(finals.dir()).ok();
    std::fs::remove_dir_all(fresh.dir()).ok();
}

/// A make stopped part way keeps every whole chunk, and the next make goes on from there.
#[test]
fn a_stopped_make_keeps_its_whole_chunks() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (scene, _) = small(&reg, 0.0);
    let make = final_of(&scene, &reg, 3.0);
    let finals = folder("stopped");
    let progress = MakeProgress::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            while progress.at.load(Ordering::Relaxed) < 150 && progress.phase.load(Ordering::Relaxed) < 2 {
                std::thread::yield_now();
            }
            stop.store(true, Ordering::Release);
        });
        make.make(&gpu, &finals, &progress, &stop).unwrap();
    });
    let status = make.status(&finals, this_card());
    assert!(status.own && !status.complete());
    assert!(status.made >= 120 && status.made < 180, "{status:?}");
    assert_eq!(status.restart, 120);
    let again = make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    assert!(make.status(&finals, this_card()).complete(), "{again:?}");
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// Slow motion keeps four moments a frame at a quarter speed, and asks for no physics again: a
/// final made at real time is remade only to keep more moments.
#[test]
fn slow_motion_keeps_more_moments_there() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (mut scene, _) = small(&reg, 0.0);
    let finals = folder("slow");
    let stop = AtomicBool::new(false);
    let real = final_of(&scene, &reg, 1.0).make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(real.chunks[0].keep, vec![1u8; 60]);
    let speed = Address { thing: ThingId::ROOT, slot: Some(SlotId::Water), key: "speed".into() };
    scene.set_key(&reg, &speed, 0.0, Value::Number(0.25)).unwrap();
    let slow = final_of(&scene, &reg, 1.0);
    assert_eq!(slow.print(), final_of(&scene, &reg, 1.0).print());
    assert_eq!(slow.print(), real.print, "Speed is no physics");
    assert!(!slow.status(&finals, this_card()).complete(), "too few moments for a quarter speed");
    let head = slow.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(head.chunks[0].keep, vec![4u8; 60]);
    assert_eq!(head.chunks[1].keep[0], 1);
    let speeds = Speeds::of(&scene, &bpe_core::resolve(&scene, &reg), 1.0);
    assert!((speeds.video_length(1.0) - 4.0).abs() < 1e-6);
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// A make that needs more room than the disk has is refused, in plain words.
#[test]
fn a_make_the_disk_has_no_room_for_is_refused() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (scene, _) = small(&reg, 0.0);
    let mut make = final_of(&scene, &reg, 1.0);
    make.free_room = Some(1 << 20);
    let finals = folder("room");
    let err = make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap_err();
    assert!(err.to_string().contains("disk has"), "{err}");
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// A final made by itself is marked so (Water fixes R1), and an owner's make of it keeps it for
/// good, even when there is nothing left to make.
#[test]
fn a_make_by_itself_is_marked_and_make_final_keeps_it() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (scene, _) = small(&reg, 0.0);
    let finals = folder("by-itself");
    let mut make = final_of(&scene, &reg, 0.5);
    make.by_itself = true;
    let stop = AtomicBool::new(false);
    let head = make.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert!(finals.by_itself(head.print), "made by itself");
    make.by_itself = false;
    let again = make.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert_eq!(again.print, head.print);
    assert!(!finals.by_itself(head.print), "Make final keeps it");
    // (A make by itself never marks a kept take again.)
    make.by_itself = true;
    make.make(&gpu, &finals, &MakeProgress::default(), &stop).unwrap();
    assert!(!finals.by_itself(head.print));
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// A held make waits before its next frame and goes on when let go; a paced one (a frame on the
/// card at a time) makes the same take to the byte.
#[test]
fn a_held_make_waits_and_a_paced_make_makes_the_same_take() {
    let Some(gpu) = card() else { return };
    let reg = bpe_kit::registry();
    let (scene, _) = small(&reg, 0.0);
    let make = final_of(&scene, &reg, 1.0);
    let plain = folder("unpaced");
    let head = make.make(&gpu, &plain, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    let paced = folder("paced");
    let progress = Arc::new(MakeProgress::default());
    progress.paced.store(true, Ordering::Release);
    progress.hold.store(true, Ordering::Release);
    let stop = Arc::new(AtomicBool::new(false));
    let job = {
        let (gpu, paced, progress, stop, make) =
            (gpu.clone(), paced.clone(), progress.clone(), stop.clone(), make.clone());
        std::thread::spawn(move || make.make(&gpu, &paced, &progress, &stop).unwrap())
    };
    let started = std::time::Instant::now();
    while progress.phase.load(Ordering::Acquire) < 1 {
        assert!(started.elapsed().as_secs() < 120, "the make lays out its course");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(progress.at.load(Ordering::Acquire), 0, "held: no frame made");
    progress.hold.store(false, Ordering::Release);
    let made = job.join().unwrap();
    assert_eq!(made.print, head.print);
    assert_eq!(made.chunks.len(), head.chunks.len());
    for c in &head.chunks {
        let (a, b) = (plain.take_dir(head.print), paced.take_dir(head.print));
        assert_eq!(chunk_bytes(&a, c.second), chunk_bytes(&b, c.second), "second {}", c.second);
    }
    std::fs::remove_dir_all(plain.dir()).ok();
    std::fs::remove_dir_all(paced.dir()).ok();
}

/// One screen carved as a chamber two thirds full, with a tap pouring in from the top (the draft's
/// `draft_pace` course), its final at `detail`.
fn screen_chamber(reg: &Registry, detail: &str) -> Scene {
    let mut scene = new_water_scene(reg, "");
    set(&mut scene, ThingId::ROOT, SlotId::Water, "final_detail", Value::Choice(detail.into()));
    let course = course_of(&scene).unwrap();
    let r = 540.0 - 24.0;
    let chamber = Stroke {
        points: vec![[0.0, -960.0 + 24.0 + r], [0.0, 960.0 - 24.0 - r]],
        size: r,
        strength: 1.0,
        square: true,
        ..Default::default()
    };
    set(&mut scene, course, SlotId::Form, "carved", Value::Strokes(Strokes { list: vec![chamber] }));
    add(&mut scene, reg, LIQUID, Vec2::ZERO);
    let top = -936.0 + 1872.0 / 3.0;
    let fill = add(&mut scene, reg, POUR, Vec2::new(0.0, 0.5 * (top + 936.0)));
    set(&mut scene, fill, SlotId::Main, "kind", Value::Choice("fill_at_the_start".into()));
    set(&mut scene, fill, SlotId::Main, "fill_size", Value::Vec2([2.0 * r, 936.0 - top]));
    add(&mut scene, reg, POUR, Vec2::new(0.0, -800.0));
    scene
}

/// Times a one-screen final (by hand, and in the card job's timing step): made at Normal final
/// detail (2 px) for `WATER_SECONDS` (10) seconds into a temporary finals folder, then a frame of
/// it read, unpacked and drawn at 1080 x 1920. Prints the wall seconds a scene second, the room a
/// scene second and a drop takes, a restart point's size and the course's layout time, and the look
/// drawing's time a frame under two Spots at each light Quality; the take is removed after.
/// (`WATER_FINAL_DETAIL` picks another detail.)
#[test]
#[ignore]
fn water_final_speed() {
    use bpe_kit::things::water::LAMP;
    use bpe_water::draw::look::Quality;
    use bpe_water::draw::{LookDraw, LookGpu, StoredDrops};
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    let info = device.adapter_info();
    println!("# card\t{}\t{:?}\t{}", info.name, info.backend, info.driver_info);
    let seconds: f64 = std::env::var("WATER_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let detail = std::env::var("WATER_FINAL_DETAIL").unwrap_or_else(|_| "normal".into());
    let reg = bpe_kit::registry();
    let mut scene = screen_chamber(&reg, &detail);
    // (Two lamps: they light the look drawing and never touch the physics.)
    for x in [-300.0, 300.0] {
        add(&mut scene, &reg, LAMP, Vec2::new(x, -700.0));
    }
    let resolved = bpe_core::resolve(&scene, &reg);
    let make = MakeFinal::of(&scene, &resolved, seconds);
    let finals = folder("speed");
    // (The take is removed however the test ends: a 10 s final at 2 px is gigabytes.)
    struct Removed(std::path::PathBuf);
    impl Drop for Removed {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }
    let _removed = Removed(finals.dir().to_path_buf());
    let gpu = WaterGpu::new(&device, &queue);
    let progress = MakeProgress::default();
    let started = std::time::Instant::now();
    let head = make.make(&gpu, &finals, &progress, &AtomicBool::new(false)).unwrap();
    let wall = started.elapsed().as_secs_f64();
    let field_ms = progress.field_ms.load(Ordering::Acquire);
    let dir = finals.take_dir(head.print);
    let point = head.points.iter().copied().find(|p| *p > 0).unwrap_or(0);
    let point_bytes = std::fs::metadata(chunk::point_path(&dir, point)).map_or(0, |m| m.len());
    let per_second = head.bytes() as f64 / seconds;
    println!(
        "# scene\tone screen two thirds full and a tap, {detail} final detail ({} px), {seconds} s",
        make.setup.cell
    );
    println!("water final: drops\t{}", head.drops);
    println!("water final: wall seconds a scene second\t{:.1}", wall / seconds);
    println!("water final: wall seconds in all\t{wall:.1}");
    println!("water final: course laid out (ms)\t{field_ms}");
    println!("water final: MB a scene second\t{:.0}", per_second / 1e6);
    println!("water final: GB in all\t{:.2}", head.bytes() as f64 / 1e9);
    println!("water final: bytes a drop a moment\t{:.2}", head.bytes_a_drop().unwrap_or(0.0));
    println!("water final: restart point MB\t{:.1}", point_bytes as f64 / 1e6);
    // A frame read, unpacked and drawn at 1080 x 1920, as the export does.
    let read = std::time::Instant::now();
    let mut chunk = Chunk::open(&dir, (seconds as u32 / 2).max(1)).unwrap();
    let bytes = chunk.bytes(0).unwrap();
    let frame = FrameCodec::new().decode(&bytes, &head.layout()).unwrap();
    let read_ms = read.elapsed().as_secs_f64() * 1000.0;
    let field = make.setup.field();
    let mut drawing = LookDraw::new(LookGpu::new(&device, &queue), &field, make.setup.numbers().wall_off);
    let mut look = bpe_kit::things::water::look::look_of(&scene, &resolved, seconds / 2.0);
    let draw = std::time::Instant::now();
    let mut stored = StoredDrops::new(&device, &queue, &[]);
    stored.set(&device, &queue, &frame.xv, &frame.kinds, &frame.mixes);
    let screen = bpe_water::draw::View::screen(1.0);
    drawing.draw_at(&stored.buffers(), &screen, &look, 0.0);
    let _ = drawing.read();
    let draw_ms = draw.elapsed().as_secs_f64() * 1000.0;
    println!("water final: a frame read and unpacked (ms)\t{read_ms:.1}");
    println!("water final: a frame drawn at 1080 x 1920 and read back (ms)\t{draw_ms:.1}");
    let mut ms = Vec::new();
    for quality in [Quality::Good, Quality::Draft, Quality::Best] {
        look.light.quality = quality;
        ms.push(1000.0 * drawing.draw_many(&stored.buffers(), &screen, &look, 20).as_secs_f64());
    }
    println!(
        "water final: look {:.1} ms a frame at 1080 x 1920, {} drops, two Spots (Draft {:.1} ms, Best {:.1} ms)",
        ms[0],
        frame.xv.len(),
        ms[1],
        ms[2]
    );
}

/// Times moving parts (by hand, and in the card job's timing step): the one-screen chamber of
/// [`water_final_speed`] with a paddle 40 x 600 standing in its pool, made at Normal final detail
/// (2 px) for `WATER_SECONDS` (3) seconds three times, the paddle Fixed, then Keyframed across the
/// pool and back, then Driven (pinned at its middle, its Motor half a turn a second), and the extra
/// the moving paddle costs a scene second (the card laying it over the course each step, the deep
/// water's solids where it moved, and the finer steps it asks for; driven, the water's push on it too).
#[test]
#[ignore]
fn water_moving_speed() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    let seconds: f64 = std::env::var("WATER_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let detail = std::env::var("WATER_FINAL_DETAIL").unwrap_or_else(|_| "normal".into());
    let reg = bpe_kit::registry();
    let gpu = WaterGpu::new(&device, &queue);
    let mut walls = Vec::new();
    // (Still, Keyframed across the chamber and back, and Driven: pinned at its middle and turned by
    // its Motor half a turn a second, part 5b.)
    for moves in ["fixed", "keyframed", "driven"] {
        let mut scene = screen_chamber(&reg, &detail);
        let paddle = add(&mut scene, &reg, PIECE, Vec2::new(-300.0, 600.0));
        set(&mut scene, paddle, SlotId::Form, "piece", Value::Choice("pillar".into()));
        set(&mut scene, paddle, SlotId::Form, "size", Value::Vec2([40.0, 600.0]));
        set(&mut scene, paddle, SlotId::Moves, "moves", Value::Choice(moves.into()));
        if moves == "keyframed" {
            let offset = Address { thing: paddle, slot: Some(SlotId::Moves), key: "offset".into() };
            for (t, x) in [(0.0, 0.0), (0.5 * seconds, 600.0), (seconds, 0.0)] {
                scene.set_key(&reg, &offset, t, Value::Vec2([x, 0.0])).unwrap();
            }
        }
        if moves == "driven" {
            set(&mut scene, paddle, SlotId::Moves, "joint", Value::Choice("pin".into()));
            set(&mut scene, paddle, SlotId::Moves, "motor", Value::Number(0.5));
            set(&mut scene, paddle, SlotId::Moves, "motor_strength", Value::Number(1.0));
        }
        let resolved = bpe_core::resolve(&scene, &reg);
        let make = MakeFinal::of(&scene, &resolved, seconds);
        let finals = folder(&format!("{moves}-speed"));
        let started = std::time::Instant::now();
        let head = make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
        walls.push(started.elapsed().as_secs_f64() / seconds);
        std::fs::remove_dir_all(finals.dir()).ok();
        if moves == "keyframed" {
            println!(
                "# scene\tone screen two thirds full and a tap, a paddle across it and back, {detail} final detail ({} px), {seconds} s, {} drops",
                make.setup.cell, head.drops
            );
        }
    }
    println!("water final: wall seconds a scene second, the paddle still\t{:.1}", walls[0]);
    println!("water final: wall seconds a scene second, the paddle moving\t{:.1}", walls[1]);
    println!("water final: the moving paddle's share\t{:.0}%", 100.0 * (walls[1] - walls[0]) / walls[1].max(1e-9));
    println!("water final: wall seconds a scene second, the paddle driven round\t{:.1}", walls[2]);
    println!("water final: the driven paddle's share\t{:.0}%", 100.0 * (walls[2] - walls[0]) / walls[2].max(1e-9));
}

/// The 50th and 95th percentiles and the most of `ms`.
fn spread(ms: &mut [f64]) -> (f64, f64, f64) {
    ms.sort_by(f64::total_cmp);
    let at = |q: f64| ms.get(((ms.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);
    (at(0.5), at(0.95), ms.last().copied().unwrap_or(0.0))
}

/// Times Auto draft detail and the final made by itself (Water fixes R1; by hand, and in the card
/// job's timing step) on the one-screen chamber of [`water_final_speed`]:
/// - the draft's frames played back to back at each of Auto's cells, 12 px to the Final cell
///   (`WATER_DRAFT_FRAMES`, 300; the first 10 left out): the slowest second's mean ms a frame (what
///   Auto goes by), the 95th percentile, and the drops and steps then;
/// - the editor's draft at 6 px played live (a frame each 1/60 s, timed from its start to the card
///   finishing it) for 4 s alone, then beside a make on a second device as Make final makes it,
///   paced as a make by itself is, and held: each frame's 50th and 95th percentile and most ms;
/// - the wall seconds of a make of `WATER_SECONDS` (5) seconds of water, unpaced and paced.
#[test]
#[ignore]
fn water_final_beside_the_draft() {
    use std::time::{Duration, Instant};
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    let info = device.adapter_info();
    println!("# card\t{}\t{:?}\t{}", info.name, info.backend, info.driver_info);
    let env = |name: &str, or: f64| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
    let frames = env("WATER_DRAFT_FRAMES", 300.0) as u32;
    let seconds = env("WATER_SECONDS", 5.0);
    let detail = std::env::var("WATER_FINAL_DETAIL").unwrap_or_else(|_| "normal".into());
    let reg = bpe_kit::registry();
    let scene = screen_chamber(&reg, &detail);
    let resolved = bpe_core::resolve(&scene, &reg);
    let gpu = WaterGpu::new(&device, &queue);
    let final_cell = MakeFinal::of(&scene, &resolved, 1.0).setup.cell;
    println!("# scene\tone screen two thirds full and a tap, {detail} final detail ({final_cell} px)");
    // The draft at each of Auto's cells, back to back.
    let ladder = bpe_kit::modules::water::auto_ladder(
        bpe_kit::things::water::draft::water_world(&scene, &resolved).final_detail,
    );
    for cell in ladder {
        let setup = WaterSetup::draft_at(&scene, &resolved, cell);
        let field = setup.field();
        let mut water = setup.start(gpu.clone(), &field, setup.most);
        let mut ms = Vec::new();
        let (mut drops, mut steps) = (Vec::new(), Vec::new());
        let mut last = Instant::now();
        for _ in 0..frames {
            setup.set_inputs(&mut water, &field, setup.most);
            water.frame();
            let now = Instant::now();
            ms.push(now.duration_since(last).as_secs_f64() * 1000.0);
            last = now;
            drops.push(water.liquid());
            steps.push(water.steps_last_frame());
        }
        water.wait();
        let timed = &ms[10.min(ms.len())..];
        let (mut worst, mut at) = (0.0, 0);
        for (k, second) in timed.chunks(60).enumerate().filter(|(_, s)| s.len() == 60) {
            let mean = second.iter().sum::<f64>() / 60.0;
            if mean > worst {
                (worst, at) = (mean, 10 + k * 60 + 30);
            }
        }
        let (_, p95, _) = spread(&mut timed.to_vec());
        let at = at.min(drops.len().saturating_sub(1));
        println!(
            "water final: draft {cell} px\tslowest second {worst:.2} ms a frame\tp95 {p95:.2} ms\t{} drops\t{} steps",
            drops.get(at).copied().unwrap_or(0),
            steps.get(at).copied().unwrap_or(0)
        );
    }
    // The editor's draft at 6 px played live, alone and beside a make on a second device.
    let finals = folder("beside");
    struct Removed(std::path::PathBuf);
    impl Drop for Removed {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }
    let _removed = Removed(finals.dir().to_path_buf());
    let live = |gpu: &Arc<WaterGpu>| -> Vec<f64> {
        let setup = WaterSetup::draft_at(&scene, &resolved, 6.0);
        let field = setup.field();
        let mut water = setup.start(gpu.clone(), &field, setup.most);
        let tick = Duration::from_secs_f64(1.0 / 60.0);
        let mut next = Instant::now();
        let mut ms = Vec::new();
        for k in 0..250 {
            next += tick;
            let started = Instant::now();
            setup.set_inputs(&mut water, &field, setup.most);
            water.frame();
            let index = gpu.queue().submit(std::iter::empty());
            let _ = gpu.device().poll(bpe_gfx::wgpu::PollType::Wait { submission_index: Some(index), timeout: None });
            if k >= 10 {
                ms.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        ms
    };
    let (p50, p95, most) = spread(&mut live(&gpu));
    println!("water final: draft 6 px live, alone\tp50 {p50:.2} ms\tp95 {p95:.2} ms\tmost {most:.2} ms");
    for (name, paced, hold) in [("as Make final makes", false, false), ("paced", true, false), ("held", true, true)] {
        let (other, other_queue) = bpe_gfx::test_device().unwrap();
        let other = WaterGpu::new(&other, &other_queue);
        let progress = Arc::new(MakeProgress::default());
        progress.paced.store(paced, Ordering::Release);
        progress.hold.store(hold, Ordering::Release);
        let stop = Arc::new(AtomicBool::new(false));
        let mut make = MakeFinal::of(&scene, &resolved, 60.0);
        make.by_itself = paced;
        let job = {
            let (progress, stop, finals) = (progress.clone(), stop.clone(), finals.clone());
            std::thread::spawn(move || make.make(&other, &finals, &progress, &stop))
        };
        let started = Instant::now();
        while progress.phase.load(Ordering::Acquire) < 1 && started.elapsed() < Duration::from_secs(600) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let (p50, p95, most) = spread(&mut live(&gpu));
        stop.store(true, Ordering::Release);
        let _ = job.join();
        println!(
            "water final: draft 6 px live, beside a make {name}\tp50 {p50:.2} ms\tp95 {p95:.2} ms\tmost {most:.2} ms"
        );
        std::fs::remove_dir_all(finals.dir()).ok();
    }
    // A make's wall time, unpaced and paced.
    for paced in [false, true] {
        let progress = MakeProgress::default();
        progress.paced.store(paced, Ordering::Release);
        let make = MakeFinal::of(&scene, &resolved, seconds);
        let started = Instant::now();
        make.make(&gpu, &finals, &progress, &AtomicBool::new(false)).unwrap();
        let wall = started.elapsed().as_secs_f64();
        let how = if paced { "paced" } else { "unpaced" };
        println!(
            "water final: make of {seconds} s, {how}\t{wall:.1} wall seconds\t{:.1} a scene second",
            wall / seconds
        );
        std::fs::remove_dir_all(finals.dir()).ok();
    }
}
