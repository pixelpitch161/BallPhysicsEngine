//! Takes on disk (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 8).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bpe_sand::scenes::{self, Running, SKETCH_RATE};
use bpe_sand::take::{TakeReader, TakeWriter, per_px, quantize};
use bpe_sand::{Preset, Sand, SandGpu, SandKind};

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn kinds() -> Vec<SandKind> {
    vec![SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }]
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bpe-sand-take-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    dir
}

/// The body's quantized poses now, as a take keeps them (NaN where gone; the angle NaN for a round
/// grain, whose turning alone a take doesn't keep).
fn quantized(sand: &Sand) -> Vec<[f32; 3]> {
    let l = sand.layout();
    let per = per_px((l.cols - 1) as f32 * l.cell, (l.rows - 1) as f32 * l.cell);
    let unit = std::f32::consts::TAU / 65_536.0;
    let shapes = sand.shapes().to_vec();
    sand.read()
        .iter()
        .map(|g| {
            if !g.alive {
                return [f32::NAN; 3];
            }
            let q = quantize(g.at, g.angle, per);
            let round = shapes[g.kind as usize].get(g.shape, g.size).circles.len() == 1;
            let angle = if round { f32::NAN } else { f32::from(q[2] as u16 as i16) * unit };
            [q[0] as f32 / per, q[1] as f32 / per, angle]
        })
        .collect()
}

/// Two moments' poses alike: places to the bit, angles where both sides keep one.
fn same(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(p, q)| {
            let alike = |x: f32, y: f32| x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan());
            alike(p[0], q[0]) && alike(p[1], q[1]) && (p[2].is_nan() || q[2].is_nan() || alike(p[2], q[2]))
        })
}

/// Beach sand and gravel (round grains, and grains with corners whose angle a take keeps).
fn mixed() -> Vec<SandKind> {
    vec![SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }, SandKind::preset(Preset::Gravel)]
}

/// Makes a take of `run` for `frames` frames, keeping what the body held at each.
fn make(run: &mut Running, dir: &Path, frames: u32) -> Vec<Vec<[f32; 3]>> {
    let mut writer = TakeWriter::new(dir).unwrap();
    let mut seen = Vec::new();
    writer.push(&run.sand).unwrap();
    seen.push(quantized(&run.sand));
    for _ in 0..frames {
        run.frame();
        writer.push(&run.sand).unwrap();
        seen.push(quantized(&run.sand));
    }
    let bytes = writer.moment_bytes.clone();
    let info = writer.finish().unwrap();
    eprintln!(
        "take of {} frames: {} bytes, {:.0} KB a scene second",
        info.frames,
        info.bytes,
        info.bytes as f64 / 1024.0 / (f64::from(info.frames) / 60.0)
    );
    eprintln!("moment bytes: key {} then {:?}", bytes[0], &bytes[1..6.min(bytes.len())]);
    seen
}

/// Every moment of a take holds the body's quantized poses at that frame.
#[test]
fn a_take_plays_back_what_was_made() {
    let Some(gpu) = card() else { return };
    let dir = folder("back");
    let mut run = scenes::steps(&mixed(), 0.5 * SKETCH_RATE).start(&gpu);
    let seen = make(&mut run, &dir, 180);
    let mut reader = TakeReader::open(&dir).unwrap();
    assert_eq!(reader.frames(), 181);
    for (f, want) in seen.iter().enumerate() {
        let m = reader.moment(f as u32).unwrap();
        assert!(same(&m.poses, want), "moment {f} differs");
        assert_eq!(m.looks.len(), want.len());
    }
    let grains = run.sand.read();
    let m = reader.moment(180).unwrap();
    for (g, look) in grains.iter().zip(&m.looks) {
        assert_eq!((look.size, look.kind, look.shape, look.level), (g.size, g.kind, g.shape, g.level));
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Any moment can be read first.
#[test]
fn any_moment_can_be_read_first() {
    let Some(gpu) = card() else { return };
    let dir = folder("first");
    let mut run = scenes::steps(&mixed(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut run, &dir, 160);
    let mut in_order = TakeReader::open(&dir).unwrap();
    for f in 0..150 {
        in_order.moment(f).unwrap();
    }
    let a = in_order.moment(150).unwrap().clone();
    let mut fresh = TakeReader::open(&dir).unwrap();
    let b = fresh.moment(150).unwrap();
    assert!(same(&a.poses, &b.poses) && a.looks == b.looks);
    // And back again.
    let c = fresh.moment(61).unwrap().clone();
    assert!(same(&c.poses, &in_order.moment(61).unwrap().poses));
    std::fs::remove_dir_all(&dir).ok();
}

/// The moment just read, asked for again (the editor's stage asks each time it repaints), is the one
/// already read: nothing is decoded or built again.
#[test]
fn the_same_moment_again_is_not_read_again() {
    let Some(gpu) = card() else { return };
    let dir = folder("again");
    let mut run = scenes::steps(&mixed(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut run, &dir, 70);
    let mut reader = TakeReader::open(&dir).unwrap();
    let first = reader.moment(65).unwrap().clone();
    let (poses, looks) = (reader.moment(65).unwrap().poses.as_ptr(), reader.moment(65).unwrap().looks.as_ptr());
    let again = reader.moment(65).unwrap();
    assert_eq!((again.poses.as_ptr(), again.looks.as_ptr()), (poses, looks), "the same lists, not built again");
    assert!(same(&again.poses, &first.poses) && again.looks == first.looks);
    // Another frame is read as before.
    assert_eq!(reader.moment(66).unwrap().frame, 66);
    assert!(same(&reader.moment(65).unwrap().poses, &first.poses), "and back");
    std::fs::remove_dir_all(&dir).ok();
}

/// A still heap's moments cost almost nothing.
#[test]
fn a_still_heap_costs_almost_nothing() {
    let Some(gpu) = card() else { return };
    let dir = folder("still");
    let mut run = scenes::heap(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    run.run_to(4.0);
    run.stop_pouring();
    run.run_to(9.0);
    // The take starts at the still heap: its frames counted from here.
    let state = run.sand.state();
    let mut state0 = state.clone();
    state0.frames = 0;
    state0.steps_done = 0;
    let mut sand = Sand::from_state(gpu.clone(), &state0);
    let mut writer = TakeWriter::new(&dir).unwrap();
    for _ in 0..61 {
        writer.push(&sand).unwrap();
        sand.frame();
    }
    let bytes = writer.moment_bytes.clone();
    writer.finish().unwrap();
    let change = bytes[1..60].iter().max().copied().unwrap();
    eprintln!("still heap of {} grains: key {} bytes, changes at most {change}", state.grains.len(), bytes[0]);
    // (A quarter of a heap this small is its awake surface, where about ten grains a frame creep past a
    // sixteenth of a pixel.)
    assert!(change * 50 < bytes[0], "a change moment is {change} bytes, the key {}", bytes[0]);
    std::fs::remove_dir_all(&dir).ok();
}

/// A restart point from the take plays on as the take did.
#[test]
fn a_restart_point_from_the_take_plays_on_the_same() {
    let Some(gpu) = card() else { return };
    let dir = folder("point");
    let mut run = scenes::steps(&mixed(), 0.5 * SKETCH_RATE).start(&gpu);
    let seen = make(&mut run, &dir, 180);
    let reader = TakeReader::open(&dir).unwrap();
    let point = reader.point(120).unwrap();
    let mut sand = Sand::from_state(gpu.clone(), &point);
    assert_eq!(sand.frames(), 120);
    while sand.frames() < 180 {
        sand.frame();
    }
    assert!(same(&quantized(&sand), &seen[180]));
    // A shorter take made again in the same folder has no restart point at 120, though the old
    // one's file is still there.
    let mut again = scenes::steps(&mixed(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut again, &dir, 60);
    let reader = TakeReader::open(&dir).unwrap();
    assert!(reader.point(120).is_err(), "a restart point past the take's end");
    std::fs::remove_dir_all(&dir).ok();
}

/// A take made by another engine is refused.
#[test]
fn a_take_of_another_engine_is_refused() {
    let Some(gpu) = card() else { return };
    let dir = folder("print");
    let mut run = scenes::heap(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut run, &dir, 5);
    assert!(TakeReader::open(&dir).is_ok());
    let head = dir.join("take.bin");
    let mut bytes = std::fs::read(&head).unwrap();
    bytes[12] ^= 1;
    std::fs::write(&head, &bytes).unwrap();
    let err = TakeReader::open(&dir).err().expect("refused");
    assert!(err.to_string().contains("another engine"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

/// Pushes the body's moment and keeps its poses.
fn push(writer: &mut TakeWriter, sand: &Sand, seen: &mut Vec<Vec<[f32; 3]>>) {
    writer.push(sand).unwrap();
    seen.push(quantized(sand));
}

/// A take whose make stopped part-way (never finished) reads to its last whole second.
#[test]
fn a_part_made_take_reads_to_its_last_whole_second() {
    let Some(gpu) = card() else { return };
    let dir = folder("part");
    let mut run = scenes::steps(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    let mut writer = TakeWriter::new(&dir).unwrap();
    let mut seen = Vec::new();
    push(&mut writer, &run.sand, &mut seen);
    for _ in 0..130 {
        run.frame();
        push(&mut writer, &run.sand, &mut seen);
    }
    drop(writer);
    let mut reader = TakeReader::open(&dir).unwrap();
    assert_eq!(reader.frames(), 120, "the whole seconds written");
    for f in [0u32, 59, 60, 119] {
        assert!(same(&reader.moment(f).unwrap().poses, &seen[f as usize]), "moment {f} differs");
    }
    assert!(reader.moment(120).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

/// A make that stopped and went on from a restart point of its own take makes the take a make in
/// one go makes.
#[test]
fn a_resumed_take_is_the_take_made_in_one_go() {
    let Some(gpu) = card() else { return };
    let whole = folder("whole");
    let mut run = scenes::steps(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut run, &whole, 300);

    let dir = folder("resumed");
    let mut run = scenes::steps(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    let mut writer = TakeWriter::new(&dir).unwrap();
    writer.push(&run.sand).unwrap();
    for _ in 0..250 {
        run.frame();
        writer.push(&run.sand).unwrap();
    }
    drop(writer);
    let (mut writer, state) = TakeWriter::resume(&dir, 240).unwrap();
    assert_eq!(TakeReader::open(&dir).unwrap().frames(), 240, "the head says only what is whole");
    let mut sand = Sand::from_state(gpu.clone(), &state);
    assert_eq!(sand.frames(), 240);
    writer.push(&sand).unwrap();
    while sand.frames() < 300 {
        sand.frame();
        writer.push(&sand).unwrap();
    }
    assert_eq!(writer.finish().unwrap().frames, 301);

    let mut a = TakeReader::open(&whole).unwrap();
    let mut b = TakeReader::open(&dir).unwrap();
    assert_eq!(b.frames(), 301);
    for f in 0..301 {
        let ma = a.moment(f).unwrap().clone();
        let mb = b.moment(f).unwrap();
        assert!(same(&ma.poses, &mb.poses) && ma.looks == mb.looks, "moment {f} differs");
    }
    assert_eq!(a.point(240).unwrap(), b.point(240).unwrap());
    std::fs::remove_dir_all(&whole).ok();
    std::fs::remove_dir_all(&dir).ok();
}

/// A make goes on only from one of its restart points that the take has whole.
#[test]
fn resume_refuses_a_frame_off_a_point() {
    let Some(gpu) = card() else { return };
    let dir = folder("off-point");
    let mut run = scenes::steps(&kinds(), 0.5 * SKETCH_RATE).start(&gpu);
    make(&mut run, &dir, 130);
    for from in [0, 60, 100, 240] {
        assert!(TakeWriter::resume(&dir, from).is_err(), "from {from}");
    }
    assert!(TakeWriter::resume(&dir, 120).is_ok());
    assert!(TakeWriter::resume(&folder("none"), 120).is_err(), "no take at all");
    std::fs::remove_dir_all(&dir).ok();
}
