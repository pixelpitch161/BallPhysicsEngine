//! A Sand final's take keeps reading as it did (Sand S2): a take kept in `tests/data/sand-take/` (120 frames of
//! about 200 8 px grains of beach sand poured into a small box, made once on the cloud's software card by the
//! ignored `make_the_stored_sand_take`, `BLESS_SAND_TAKE=1`) is read back with `TakeReader::open_stored` (its
//! format checked, not the engine that made it), and frames 0, 59, 60 and 119's poses and looks must hash as
//! `tests/golden-sand-take.txt` says, on any computer. A change to how takes are kept or read shows here; a change
//! to the engine doesn't. Bless the text with `BLESS_GOLDEN=1` only when the take or its reading is meant to change.
//! (How a moment is drawn is pinned by bpe-sand's `golden-sand-draw.txt`.)

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use bpe_core::{Address, SlotId, Value};
use bpe_kit::modules::water::carve_shapes::box_stroke;
use bpe_kit::things::sand::finals::{SAND_BOOK, SandMake};
use bpe_kit::things::sand::{SAND, SPOUT, new_sand_scene};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::MakeProgress;
use bpe_sand::take::TakeReader;

const FRAMES: [u32; 4] = [0, 59, 60, 119];

fn stored() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/sand-take")
}

/// FNV-1a over little-endian words: the same on every computer.
fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= u64::from(*b);
        *h = h.wrapping_mul(0x0100_0000_01b3);
    }
}

#[test]
fn the_stored_take_reads_as_pinned() {
    let mut reader = TakeReader::open_stored(&stored()).expect("the stored take (made by make_the_stored_sand_take)");
    assert_eq!(reader.frames(), 120);
    let mut lines = String::from("# frame\tgrains\tposes and looks\n");
    for f in FRAMES {
        let m = reader.moment(f).unwrap();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        fnv(&mut h, &f.to_le_bytes());
        for p in &m.poses {
            for v in p {
                fnv(&mut h, &v.to_bits().to_le_bytes());
            }
        }
        for l in &m.looks {
            fnv(&mut h, &l.size.to_bits().to_le_bytes());
            fnv(&mut h, &[l.kind, l.shape]);
            fnv(&mut h, &l.level.to_le_bytes());
        }
        let grains = m.poses.iter().filter(|p| p[0].is_finite()).count();
        lines += &format!("{f}\t{grains}\t{h:016x}\n");
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden-sand-take.txt");
    if std::env::var_os("BLESS_GOLDEN").is_some() {
        std::fs::write(&path, &lines).unwrap();
        return;
    }
    let expected =
        std::fs::read_to_string(&path).expect("the golden (bless with BLESS_GOLDEN=1)").replace("\r\n", "\n");
    assert_eq!(lines, expected, "the stored take reads differently");
}

/// Makes the stored take: the new Sand scene's course made a small box, its spout pouring 8 px beach sand for
/// 1.2 s, 120 frames.
#[test]
#[ignore = "makes tests/data/sand-take; run with BLESS_SAND_TAKE=1 --ignored"]
fn make_the_stored_sand_take() {
    assert!(std::env::var_os("BLESS_SAND_TAKE").is_some(), "set BLESS_SAND_TAKE=1 to make the stored take");
    let reg = bpe_kit::registry();
    let mut scene = new_sand_scene(&reg, "");
    let find = |scene: &bpe_core::Scene, kind: &str| {
        scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
    };
    let course = find(&scene, bpe_kit::things::water::COURSE);
    let v = glam::Vec2::new;
    let small = box_stroke(v(-120.0, -200.0), v(120.0, 200.0), 0.0, false);
    let carving = scene.things.get_mut(&course).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    carving.params.set("carved", Value::Strokes(bpe_core::Strokes { list: vec![small] }));
    let (sand, spout) = (find(&scene, SAND), find(&scene, SPOUT));
    scene.set_at(&reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(8.0)).unwrap();
    scene.things.get_mut(&spout).unwrap().transform.position = v(0.0, -150.0);
    let at = |key: &str| Address::on(spout, SlotId::Main, key);
    scene.set_at(&reg, &at("rate"), Value::Number(12_500.0)).unwrap();
    scene.set_at(&reg, &at("stops"), Value::Bool(true)).unwrap();
    scene.set_at(&reg, &at("stop_at"), Value::Number(1.2)).unwrap();
    let make = SandMake::of(&scene, &bpe_core::resolve(&scene, &reg), 119.0 / 60.0).unwrap();
    assert_eq!(make.frames, 120);
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    let gpu = bpe_sand::SandGpu::new(&device, &queue);
    let finals = Finals::at(std::env::temp_dir().join(format!("bpe-sand-take-{}", std::process::id())));
    let book = make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    assert_eq!(book.frames, 120);
    assert!((200..=400).contains(&book.grains), "about 200 grains: {}", book.grains);
    let out = stored();
    std::fs::remove_dir_all(&out).ok();
    std::fs::create_dir_all(&out).unwrap();
    for e in std::fs::read_dir(finals.take_dir(make.print())).unwrap().flatten() {
        let name = e.file_name();
        let kept = name != SAND_BOOK && name != "make.lock" && name != bpe_kit::things::water::finals::BY_ITSELF;
        if kept && e.path().is_file() {
            std::fs::copy(e.path(), out.join(&name)).unwrap();
        }
    }
    std::fs::remove_dir_all(finals.dir()).ok();
    eprintln!("{} grains; the take is in {}", book.grains, out.display());
}
