//! Water mode part 10: a Water scene's clips in a video draw as the scene's own export does, from
//! its final when the final covers them and else from its draft; a video whose final is missing
//! says which scene and can make it first; the editor's still frame and player draw the same
//! pictures; and the Scenes window's posters and preview clips of a Water scene are drawn.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use bpe_cli::arranged::{Making, Player, WaterPlan, arranged_frames, clip_scenes, still_frame, tidied, water_plan};
use bpe_cli::water::{WaterFrames, WaterSource};
use bpe_cli::water_clip::{ClipFrom, WaterStore, final_missing_in};
use bpe_cli::{ExportOptions, find_ffmpeg};
use bpe_core::video::{Clip, ClipId, KeptId, KeptScene, Layout, OnTopClip, Placement, Transition, Video};
use bpe_core::{Scene, SlotId, Stroke, Strokes, ThingId, TrackColour, Value};
use bpe_gfx::yuv::PixelLayout;
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::{LIQUID, POUR, course_of, new_water_scene};
use bpe_kit::video::clip_scene;
use bpe_kit::{Kit, kit};
use glam::Vec2;

const W: u32 = 270;
const H: u32 = 480;
const FPS: u32 = 30;
const NAME: &str = "Splash";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bpe-cli-water-clips-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gpu() -> (bpe_gfx::wgpu::Device, bpe_gfx::wgpu::Queue) {
    bpe_gfx::test_device().expect("these tests draw")
}

fn set(scene: &mut Scene, id: ThingId, slot: SlotId, key: &str, v: Value) {
    scene.things.get_mut(&id).unwrap().slots.get_mut(&slot).unwrap().params.set(key, v);
}

/// A box carved in the rock with a fill at its foot, a quarter second long at Coarse final
/// detail, 270 x 480 at 30 frames a second (as `water_export.rs`).
fn small(kit: &Kit) -> Scene {
    let reg = &kit.registry;
    let mut scene = new_water_scene(reg, "");
    let root = &mut scene.things.get_mut(&ThingId::ROOT).unwrap().params;
    root.set("width", Value::Int(i64::from(W)));
    root.set("height", Value::Int(i64::from(H)));
    root.set("fps", Value::Int(i64::from(FPS)));
    root.set("duration", Value::Number(0.25));
    set(&mut scene, ThingId::ROOT, SlotId::Water, "final_detail", Value::Choice("coarse".into()));
    let course = course_of(&scene).unwrap();
    let hole = Stroke { points: vec![[0.0, 0.0]], size: 200.0, strength: 1.0, square: true, ..Default::default() };
    set(&mut scene, course, SlotId::Form, "carved", Value::Strokes(Strokes { list: vec![hole] }));
    bpe_kit::add_thing(&mut scene, reg, LIQUID, ThingId::ROOT).unwrap();
    let fill = bpe_kit::add_thing(&mut scene, reg, POUR, ThingId::ROOT).unwrap();
    scene.things.get_mut(&fill).unwrap().transform.position = Vec2::new(0.0, 120.0);
    set(&mut scene, fill, SlotId::Main, "kind", Value::Choice("fill_at_the_start".into()));
    set(&mut scene, fill, SlotId::Main, "fill_size", Value::Vec2([160.0, 160.0]));
    scene
}

/// A small Balls scene, 2 s long.
fn balls(kit: &Kit) -> Scene {
    let mut scene = bpe_kit::new_scene(&kit.registry);
    let root = &mut scene.things.get_mut(&ThingId::ROOT).unwrap().params;
    root.set("width", Value::Int(i64::from(W)));
    root.set("height", Value::Int(i64::from(H)));
    root.set("duration", Value::Number(2.0));
    scene
}

/// A video at 270 x 480, 30 fps, keeping `scenes` (the first named [`NAME`]) with `clips`
/// (scene, start, length, offset), tidied.
fn video(kit: &Kit, scenes: Vec<Scene>, clips: &[(u32, f64, f64, f64)]) -> Video {
    let mut v = Video::new();
    (v.settings.width, v.settings.height, v.settings.fps) = (W, H, FPS);
    for (i, scene) in scenes.into_iter().enumerate() {
        let name = if i == 0 { NAME.to_string() } else { format!("Scene {i}") };
        v.scenes.insert(KeptId(i as u32), KeptScene { name, colour: TrackColour::LIME, scene });
    }
    for (i, &(scene, start, length, offset)) in clips.iter().enumerate() {
        v.clips.push(Clip {
            id: ClipId(i as u32),
            scene: KeptId(scene),
            start,
            length,
            offset,
            transition_in: Transition::default(),
            ..Clip::default()
        });
    }
    tidied(&v, kit)
}

fn options(dir: &Path, source: WaterSource) -> ExportOptions {
    let mut options = ExportOptions::new(dir.join("video.mp4"));
    options.water = source;
    options.finals = Some(dir.join("finals"));
    options.encoder = bpe_cli::Encoder::Cpu;
    options
}

/// Every frame of `video` as `plan` says, RGBA.
fn frames(video: &Video, kit: &Kit, plan: &WaterPlan) -> Vec<Vec<u8>> {
    let (device, queue) = gpu();
    let mut out = Vec::new();
    let done = arranged_frames(&device, &queue, video, kit, 1.0, PixelLayout::Rgba, None, plan, |i, px| {
        assert_eq!(i as usize, out.len());
        out.push(px);
        true
    })
    .unwrap();
    assert!(done);
    out
}

/// The Water scene `scene`'s own export frames from `source` (its final already made).
fn own(scene: &Scene, kit: &Kit, dir: &Path, source: WaterSource) -> Vec<Vec<u8>> {
    let (device, queue) = gpu();
    let options = options(dir, source);
    let mut water = WaterFrames::prepare(&device, &queue, scene, kit, &options, &mut |_| true).unwrap();
    let mut out = Vec::new();
    let mut send = |px: Vec<u8>| {
        out.push(px);
        true
    };
    water.run(&device, &queue, scene, kit, PixelLayout::Rgba, &mut send, &mut |_, _| true).unwrap();
    out
}

/// The scene clip `clip` of `video` plays.
fn played(video: &Video, kit: &Kit, clip: usize) -> Scene {
    clip_scene(video, &video.clips[clip], &kit.registry)
}

fn plan(video: &Video, kit: &Kit, dir: &Path, source: WaterSource) -> anyhow::Result<WaterPlan> {
    let (device, queue) = gpu();
    water_plan(&device, &queue, video, kit, &options(dir, source), &mut |_| true)
}

fn not_black(px: &[u8]) -> bool {
    px.chunks(4).any(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
}

/// A Water clip alone at the video's size is the scene's own export, byte for byte, from its draft
/// and from its final; one with an offset starts that far in. Without the final, an export from
/// the finals names the scene; making it first tells how far, and the clips then play it.
#[test]
fn a_water_clip_draws_as_its_scenes_own_export() {
    let kit = kit();
    let dir = temp_dir("own");
    let whole = video(&kit, vec![small(&kit)], &[(0, 0.0, 0.25, 0.0)]);
    let offset = video(&kit, vec![small(&kit)], &[(0, 0.0, 0.1, 0.1)]);
    let scene = played(&whole, &kit, 0);

    let refused = plan(&whole, &kit, &dir, WaterSource::Final).unwrap_err();
    assert_eq!(refused.to_string(), final_missing_in(NAME));

    // The draft, where no final is made.
    let drafts = plan(&whole, &kit, &dir, WaterSource::Draft).unwrap();
    assert_eq!(drafts.from.get(&ClipId(0)), Some(&ClipFrom::Draft));
    let own_draft = own(&scene, &kit, &dir, WaterSource::Draft);
    let got = frames(&whole, &kit, &drafts);
    assert!(got.len() >= 7 && got.len() <= own_draft.len(), "{} frames", got.len());
    assert!(not_black(&got[0]));
    for (f, px) in got.iter().enumerate() {
        assert!(*px == own_draft[f], "draft frame {f} is the scene's own");
    }
    let offset_drafts = plan(&offset, &kit, &dir, WaterSource::Draft).unwrap();
    let got = frames(&offset, &kit, &offset_drafts);
    assert_eq!(got.len(), 3);
    for (f, px) in got.iter().enumerate() {
        assert!(*px == own_draft[f + 3], "offset draft frame {f} is the scene's own frame {}", f + 3);
    }

    // Made first: the export is told which scene and how far.
    let (device, queue) = gpu();
    let mut told: Vec<(String, usize, usize, f32)> = Vec::new();
    let mut making = |m: &Making| {
        told.push((m.scene.to_string(), m.index, m.count, m.share));
        true
    };
    let finals =
        water_plan(&device, &queue, &whole, &kit, &options(&dir, WaterSource::MakeFinal), &mut making).unwrap();
    assert_eq!(finals.from.get(&ClipId(0)), Some(&ClipFrom::Final));
    assert!(!told.is_empty() && told.iter().all(|(name, i, n, _)| name == NAME && *i == 0 && *n == 1), "{told:?}");
    // Now every way plays the final.
    assert_eq!(plan(&whole, &kit, &dir, WaterSource::Draft).unwrap().from.get(&ClipId(0)), Some(&ClipFrom::Final));
    let own_final = own(&scene, &kit, &dir, WaterSource::Final);
    let got = frames(&whole, &kit, &finals);
    assert!(got.len() >= 7 && got.len() <= own_final.len());
    for (f, px) in got.iter().enumerate() {
        assert!(*px == own_final[f], "final frame {f} is the scene's own");
    }
    let got = frames(&offset, &kit, &plan(&offset, &kit, &dir, WaterSource::Final).unwrap());
    for (f, px) in got.iter().enumerate() {
        assert!(*px == own_final[f + 3], "offset final frame {f} is the scene's own frame {}", f + 3);
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The editor's still frame and player draw a draft clip as the export does, the still frame
/// going back through the draft run it keeps.
#[test]
fn the_still_frame_and_the_player_draw_water_as_the_export() {
    let kit = kit();
    let dir = temp_dir("still");
    let v = video(&kit, vec![small(&kit)], &[(0, 0.0, 0.25, 0.0)]);
    let own_draft = own(&played(&v, &kit, 0), &kit, &dir, WaterSource::Draft);
    let (device, queue) = gpu();
    let stop = AtomicBool::new(false);
    let mut store = WaterStore::keeping(Finals::at(dir.join("finals")));
    for frame in [5, 2, 6] {
        let (pixels, size) = still_frame(&device, &queue, &v, &kit, frame, 1.0, &stop, &mut store).unwrap();
        assert_eq!(size, (W, H));
        assert!(pixels == own_draft[frame as usize], "still frame {frame} is the export's");
        assert_eq!(store.drafts_kept(), 1, "the draft run is kept for the next picture");
    }
    // A still frame stopped part way (a new one was asked) keeps the run too.
    let stopped = AtomicBool::new(true);
    let err = still_frame(&device, &queue, &v, &kit, 7, 1.0, &stopped, &mut store).unwrap_err();
    assert_eq!(err.to_string(), "stopped");
    assert_eq!(store.drafts_kept(), 1, "a stopped still frame gives its draft run back");
    let scenes = clip_scenes(&v, &kit);
    let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut store);
    for f in 0..player.frame_count() {
        let pixels = player.draw(&device, &queue, f, &stop).unwrap();
        assert!(pixels == own_draft[f as usize], "played frame {f} is the export's");
    }
    drop(player);
    assert_eq!(store.drafts_kept(), 1);
    std::fs::remove_dir_all(&dir).ok();
}

/// A Water clip On top of a Balls clip draws in its place, the Balls picture around it.
#[test]
fn a_water_clip_on_top_of_a_balls_clip() {
    let kit = kit();
    let dir = temp_dir("on-top");
    let under = video(&kit, vec![small(&kit), balls(&kit)], &[(1, 0.0, 0.25, 0.0)]);
    let mut over = under.clone();
    let clip = Clip { id: ClipId(9), scene: KeptId(0), start: 0.0, length: 0.25, ..Clip::default() };
    let place = Placement { corner: 0.0, border: 0.0, ..Placement::default() }.with_layout(Layout::TopHalf, (W, H));
    over.on_top.push(OnTopClip { clip, row: 0, place });
    let over = tidied(&over, &kit);
    let plan = plan(&over, &kit, &dir, WaterSource::Draft).unwrap();
    assert_eq!(plan.from.get(&ClipId(9)), Some(&ClipFrom::Draft));
    let alone = frames(&under, &kit, &WaterPlan::new(Finals::at(dir.join("finals"))));
    let got = frames(&over, &kit, &plan);
    assert_eq!(got.len(), alone.len());
    let row = W as usize * 4;
    let half = H as usize / 2;
    for f in [0, got.len() - 1] {
        assert!(
            got[f][half * row + row..] == alone[f][half * row + row..],
            "frame {f}: below the top half is the Balls clip"
        );
        assert!(got[f][..(half - 1) * row] != alone[f][..(half - 1) * row], "frame {f}: the water is drawn on top");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The Scenes window's poster and preview clip of a Water scene (no final made: its draft).
#[test]
fn preview_clip_and_poster_of_a_water_scene() {
    let kit = kit();
    let scene = small(&kit);
    let (device, queue) = gpu();
    let stop = AtomicBool::new(false);
    let (pixels, size, _) = bpe_cli::poster(&device, &queue, &scene, &kit, 0.2, 0.25, &stop).unwrap();
    assert_eq!(size, (68, 120));
    assert_eq!(pixels.len(), 68 * 120 * 4);
    assert!(not_black(&pixels));
    let mut seen = Vec::new();
    let count = bpe_cli::preview_clip(&device, &queue, &scene, &kit, 0.2, 10, 0.25, &stop, |i, px, size| {
        assert_eq!(size, (68, 120));
        assert_eq!(px.len(), 68 * 120 * 4);
        seen.push(i);
    })
    .unwrap();
    assert_eq!(count, 2);
    assert_eq!(seen, [0, 1]);
}

/// The command line renders a video holding a Water scene, making its final first.
#[test]
fn the_command_line_renders_a_video_with_a_water_scene() {
    if find_ffmpeg().is_none() {
        eprintln!("no ffmpeg available, skipping");
        return;
    }
    let _ = gpu();
    let kit = kit();
    let dir = temp_dir("cli");
    let v = video(&kit, vec![small(&kit), balls(&kit)], &[(1, 0.0, 0.2, 0.0), (0, 0.2, 0.25, 0.0)]);
    let file = dir.join("pour.ballvideo");
    std::fs::write(&file, bpe_core::video_save::save(&v)).unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_bpe-render-next"))
        .arg(&file)
        .args(["--encoder", "cpu", "--finals"])
        .arg(dir.join("finals"))
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(said.contains(&format!("making the final of {NAME} (1 of 1)")), "{said}");
    assert!(dir.join("pour.mp4").exists());
    assert!(dir.join("finals").exists(), "the final is made in the folder asked for");
    std::fs::remove_dir_all(&dir).ok();
}

/// For the full-size look check (`LOOK_OUT`): 1080 x 1920 stills of a crossfade from a Balls clip
/// into a Water clip, and of a Water clip On top of a Balls clip, from the drafts.
#[test]
#[ignore]
fn full_size_water_clip_stills() {
    let out = std::env::var_os("LOOK_OUT")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/full-size-look"), PathBuf::from);
    std::fs::create_dir_all(&out).unwrap();
    let kit = kit();
    let big = |mut s: Scene| {
        let root = &mut s.things.get_mut(&ThingId::ROOT).unwrap().params;
        root.set("width", Value::Int(1080));
        root.set("height", Value::Int(1920));
        root.set("duration", Value::Number(2.0));
        s
    };
    let mut fade = Video::new();
    (fade.settings.width, fade.settings.height, fade.settings.fps) = (1080, 1920, FPS);
    fade.scenes.insert(KeptId(0), KeptScene { name: NAME.into(), colour: TrackColour::LIME, scene: big(small(&kit)) });
    fade.scenes
        .insert(KeptId(1), KeptScene { name: "Balls".into(), colour: TrackColour::LIME, scene: big(balls(&kit)) });
    fade.clips.push(Clip { id: ClipId(0), scene: KeptId(1), start: 0.0, length: 1.5, ..Clip::default() });
    let into = bpe_core::video::TransitionKind::Crossfade;
    let transition_in = Transition { kind: into, ..Transition::default() };
    fade.clips.push(Clip {
        id: ClipId(1),
        scene: KeptId(0),
        start: 1.0,
        length: 1.0,
        transition_in,
        ..Clip::default()
    });
    let fade = tidied(&fade, &kit);
    let mut top = fade.clone();
    top.clips.truncate(1);
    let place = Placement::default().with_layout(Layout::TopHalf, (1080, 1920));
    let clip = Clip { id: ClipId(5), scene: KeptId(0), start: 0.5, length: 1.0, ..Clip::default() };
    top.on_top.push(OnTopClip { clip, row: 0, place });
    let top = tidied(&top, &kit);
    let (device, queue) = gpu();
    let stop = AtomicBool::new(false);
    let mut store = WaterStore::keeping(Finals::at(std::env::temp_dir().join("bpe-water-clip-look-finals")));
    for (name, v, frame) in [("water-clip-crossfade", &fade, 37), ("water-clip-on-top", &top, 40)] {
        let (pixels, (w, h)) = still_frame(&device, &queue, v, &kit, frame, 1.0, &stop, &mut store).unwrap();
        let file = std::fs::File::create(out.join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        eprintln!("wrote {}", out.join(format!("{name}.png")).display());
    }
}
