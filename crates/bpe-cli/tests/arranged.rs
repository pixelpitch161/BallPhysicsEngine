//! Video checks: frames outside transitions are the same bytes as each scene's own, transitions
//! mix the two, scenes of another shape cover the video, gaps are black, and the export has
//! picture and sound and cleans up after itself.

use bpe_cli::arranged::{
    NO_CLIPS, NOT_FOR_VIDEOS, Player, WaterPlan, arranged_frames, clip_scenes, still_frame, tidied,
};
use bpe_cli::water_clip::WaterStore;
use bpe_cli::{Encoder, ExportOptions, FrameMaker, export_arranged, find_ffmpeg};
use bpe_core::video::{
    Clip, ClipId, KeptId, KeptScene, Layout, OnTopClip, Placement, Transition, TransitionKind, Video,
};
use bpe_core::{Scene, SlotId, ThingId, TrackColour, Value, layered_key};
use bpe_gfx::yuv::PixelLayout;
use bpe_gfx::{Readback, Renderer, test_device};
use bpe_kit::video::clip_scene;
use bpe_kit::{Kit, kit, new_scene};
use std::path::PathBuf;

const W: u32 = 270;
const H: u32 = 480;
const FPS: u32 = 30;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bpe-cli-video-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The editor's store for Water clips (these videos have none).
fn store() -> WaterStore {
    WaterStore::keeping(WaterPlan::default().finals)
}

fn gpu() -> (bpe_gfx::wgpu::Device, bpe_gfx::wgpu::Queue) {
    test_device().expect("these tests draw")
}

fn ffmpeg_ready() -> bool {
    let ok = find_ffmpeg().is_some();
    if !ok {
        eprintln!("no ffmpeg available, skipping");
    }
    ok
}

/// A small one-ball scene, `w` × `h`, 2 s long.
fn scene(kit: &Kit, w: u32, h: u32) -> Scene {
    let mut scene = new_scene(&kit.registry);
    let root = &mut scene.things.get_mut(&ThingId::ROOT).unwrap().params;
    root.set("width", Value::Int(i64::from(w)));
    root.set("height", Value::Int(i64::from(h)));
    root.set("duration", Value::Number(2.0));
    scene
}

/// A video at 270 × 480, 30 fps, of `scenes` and `clips` (scene, start, length, offset, look).
fn video(scenes: Vec<Scene>, clips: &[(u32, f64, f64, f64, TransitionKind)]) -> Video {
    let mut v = Video::new();
    (v.settings.width, v.settings.height, v.settings.fps) = (W, H, FPS);
    for (i, scene) in scenes.into_iter().enumerate() {
        v.scenes.insert(KeptId(i as u32), KeptScene { name: format!("Scene {i}"), colour: TrackColour::LIME, scene });
    }
    for (i, &(scene, start, length, offset, kind)) in clips.iter().enumerate() {
        v.clips.push(Clip {
            id: ClipId(i as u32),
            scene: KeptId(scene),
            start,
            length,
            offset,
            transition_in: Transition { kind, ..Transition::default() },
            ..Clip::default()
        });
    }
    v
}

/// Every frame of the video, RGBA.
fn frames(video: &Video, kit: &Kit) -> Vec<Vec<u8>> {
    let (device, queue) = gpu();
    let mut out = Vec::new();
    let done =
        arranged_frames(&device, &queue, video, kit, 1.0, PixelLayout::Rgba, None, &WaterPlan::default(), |i, px| {
            assert_eq!(i as usize, out.len());
            out.push(px);
            true
        })
        .unwrap();
    assert!(done);
    out
}

/// The scene's own frames `0..count` as its export draws them (RGBA readback), at its own size.
fn own_frames(scene: &Scene, kit: &Kit, count: u32) -> Vec<Vec<u8>> {
    let (device, queue) = gpu();
    let s = bpe_kit::video::scene_settings(scene, &kit.registry);
    let mut renderer = Renderer::new(&device, s.width, s.height);
    let mut readback = Readback::new(&device, s.width, s.height, 3);
    let mut maker = FrameMaker::new(scene, kit);
    let mut out = Vec::new();
    for index in 0..count {
        let samples = maker.samples(index as f64 / FPS as f64, FPS, None);
        renderer.render_samples(&device, &queue, &samples);
        out.extend(readback.push(&device, &queue, &renderer).unwrap());
    }
    out.extend(readback.finish(&device).unwrap());
    out
}

/// The clip's scene as the video plays it.
fn played(video: &Video, kit: &Kit, clip: usize) -> Scene {
    let video = tidied(video, kit);
    clip_scene(&video, &video.clips[clip], &kit.registry)
}

fn same_bytes_case(b_scene: Scene) {
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H), b_scene],
        &[(0, 0.0, 1.5, 0.0, TransitionKind::Cut), (1, 1.0, 1.5, 0.5, TransitionKind::Crossfade)],
    );
    let got = frames(&v, &kit);
    assert_eq!(got.len(), 75);
    let a = own_frames(&played(&v, &kit, 0), &kit, 30);
    let b = own_frames(&played(&v, &kit, 1), &kit, 60);
    for f in 0..30 {
        assert!(got[f] == a[f], "frame {f} is scene A's frame {f}");
    }
    for f in 45..75 {
        assert!(got[f] == b[f - 15], "frame {f} is scene B's frame {}", f - 15);
    }
    assert!(a[0] != a[29], "the ball moves, so the frames say something");
}

#[test]
fn same_bytes_outside_transitions() {
    let kit = kit();
    same_bytes_case(scene(&kit, W, H));
}

#[test]
fn same_bytes_with_an_offset_and_memory() {
    let kit = kit();
    let mut b = scene(&kit, W, H);
    b.add_slot(&kit.registry, ThingId::ROOT, SlotId::Shader, "effects").unwrap();
    let echo = b.add_layer(&kit.registry, ThingId::ROOT, SlotId::Shader, "picture.echo").unwrap();
    b.card_mut(ThingId::ROOT, SlotId::Shader).unwrap().params.set(&layered_key(echo, "fade"), Value::Number(0.9));
    same_bytes_case(b);
}

#[test]
fn a_transition_mixes_the_two() {
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H), scene(&kit, W, H)],
        &[(0, 0.0, 1.5, 0.0, TransitionKind::Cut), (1, 1.0, 1.5, 0.5, TransitionKind::Crossfade)],
    );
    let got = frames(&v, &kit);
    let a = own_frames(&played(&v, &kit, 0), &kit, 45);
    let b = own_frames(&played(&v, &kit, 1), &kit, 60);
    // Frame 37 is halfway through the 15-frame overlap from frame 30: progress 7/15.
    let p = 7.0f32 / 15.0;
    let e = p * p * (3.0 - 2.0 * p);
    let (mix, old, new) = (&got[37], &a[37], &b[37 - 30 + 15]);
    for i in (0..mix.len()).step_by(4 * 97) {
        for c in 0..3 {
            let want = f32::from(old[i + c]) + (f32::from(new[i + c]) - f32::from(old[i + c])) * e;
            assert!((f32::from(mix[i + c]) - want).abs() <= 2.0, "byte {i}: {} vs {want}", mix[i + c]);
        }
    }
}

#[test]
fn a_square_scene_covers_the_video() {
    let kit = kit();
    let v = video(vec![scene(&kit, 480, 480)], &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut)]);
    let got = frames(&v, &kit);
    let own = own_frames(&played(&v, &kit, 0), &kit, 1);
    // The middle 270 columns of the 480 × 480 picture (105 to 375) fill the frame.
    for y in 0..H as usize {
        for x in 0..W as usize {
            let g = &got[0][(y * W as usize + x) * 4..][..3];
            let o = &own[0][(y * 480 + x + 105) * 4..][..3];
            for c in 0..3 {
                assert!((i32::from(g[c]) - i32::from(o[c])).abs() <= 1, "({x}, {y}): {g:?} vs {o:?}");
            }
        }
    }
}

#[test]
fn a_gap_is_black() {
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H)],
        &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut), (0, 1.0, 0.5, 0.0, TransitionKind::Cut)],
    );
    let got = frames(&v, &kit);
    assert_eq!(got.len(), 45);
    for frame in &got[15..30] {
        assert!(frame.chunks(4).all(|px| px == [0, 0, 0, 255]), "the gap is black");
    }
    assert!(got[14].chunks(4).any(|px| px != [0, 0, 0, 255]));
}

/// The editor's still frame of `video` at `frame`, full size.
fn still(video: &Video, kit: &Kit, frame: u32) -> Vec<u8> {
    let (device, queue) = gpu();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (pixels, size) = still_frame(&device, &queue, video, kit, frame, 1.0, &stop, &mut store()).unwrap();
    assert_eq!(size, (W, H));
    pixels
}

#[test]
fn still_frame_matches_the_export_frame_outside_a_transition() {
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H), scene(&kit, W, H)],
        &[(0, 0.0, 1.5, 0.0, TransitionKind::Cut), (1, 1.0, 1.5, 0.5, TransitionKind::Crossfade)],
    );
    let got = frames(&v, &kit);
    // The scene has no Effects that remember, so the quick run-up draws the same picture.
    for f in [0, 20, 50, 74] {
        assert!(still(&v, &kit, f) == got[f as usize], "still frame {f} is the export's");
    }
    // In the transition it mixes the same two pictures the export does.
    let mid = still(&v, &kit, 37);
    let diff = mid.iter().zip(&got[37]).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).max().unwrap();
    assert!(diff <= 1, "the transition's still frame is the export's ({diff} off)");
}

#[test]
fn still_frame_in_a_gap_is_black() {
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H)],
        &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut), (0, 1.0, 0.5, 0.0, TransitionKind::Cut)],
    );
    for f in [20, 200] {
        assert!(still(&v, &kit, f).chunks(4).all(|px| px == [0, 0, 0, 255]), "frame {f} is black");
    }
    assert!(still(&video(vec![], &[]), &kit, 0).chunks(4).all(|px| px == [0, 0, 0, 255]), "an empty video is black");
    let stop = std::sync::atomic::AtomicBool::new(true);
    let (device, queue) = gpu();
    let stopped = still_frame(&device, &queue, &v, &kit, 5, 1.0, &stop, &mut store());
    assert!(stopped.is_err(), "a stopped ask gives up");
}

fn probe(path: &std::path::Path) -> String {
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "stream=codec_type,width,height:format=duration", "-of", "csv"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn duration(text: &str) -> f64 {
    text.lines()
        .find_map(|l| l.strip_prefix("format,"))
        .and_then(|d| d.trim().parse().ok())
        .unwrap_or_else(|| panic!("no duration in {text}"))
}

/// A scene whose ball makes a sound on every hit.
fn sounding(kit: &Kit) -> Scene {
    let mut s = scene(kit, W, H);
    let shape = s.order.iter().copied().find(|id| s.things[id].kind == "shape").unwrap();
    s.things.get_mut(&shape).unwrap().tags.insert("test-tone-decay=30".into());
    s
}

#[test]
fn exports_a_two_clip_video_with_sound() {
    if !ffmpeg_ready() {
        return;
    }
    let (device, queue) = gpu();
    let kit = bpe_sound::kit();
    let v = video(
        vec![sounding(&kit), sounding(&kit)],
        &[(0, 0.0, 1.0, 0.0, TransitionKind::Cut), (1, 0.8, 0.6, 0.3, TransitionKind::Crossfade)],
    );
    assert!(bpe_sound::video_has_sound(&v, &kit));
    let dir = temp_dir("two");
    let out = dir.join("two.mp4");
    let mut options = ExportOptions::new(&out);
    options.encoder = Encoder::Cpu;
    let mut last = 0;
    let used = export_arranged(&device, &queue, &v, &kit, &options, |done, total| {
        assert!(done >= last && done <= total && total == 42, "{done} of {total}");
        last = done;
        true
    })
    .unwrap();
    assert_eq!((used, last), (Encoder::Cpu, 42));
    let text = probe(&out);
    assert!(text.lines().any(|l| l.contains("video") && l.contains("270") && l.contains("480")), "{text}");
    assert!(text.lines().any(|l| l.contains("audio")), "{text}");
    assert!((duration(&text) - tidied(&v, &kit).end()).abs() < 0.1, "{text}");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "only the video is left: {left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_silent_video_has_a_silent_track() {
    if !ffmpeg_ready() {
        return;
    }
    let (device, queue) = gpu();
    let kit = kit();
    let v = video(vec![scene(&kit, W, H)], &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut)]);
    assert!(!bpe_sound::video_has_sound(&v, &kit));
    let dir = temp_dir("silent");
    let out = dir.join("silent.mp4");
    let mut options = ExportOptions::new(&out);
    options.encoder = Encoder::Cpu;
    export_arranged(&device, &queue, &v, &kit, &options, |_, _| true).unwrap();
    let text = probe(&out);
    assert!(text.lines().any(|l| l.contains("audio")), "{text}");
    assert!((duration(&text) - 0.5).abs() < 0.1, "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_empty_video_says_so() {
    let (device, queue) = gpu();
    let kit = kit();
    let dir = temp_dir("empty");
    let out = dir.join("empty.mp4");
    let options = ExportOptions::new(&out);
    let error = export_arranged(&device, &queue, &Video::new(), &kit, &options, |_, _| true).unwrap_err();
    assert_eq!(error.to_string(), NO_CLIPS);
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stems_are_refused_for_a_video() {
    let (device, queue) = gpu();
    let kit = kit();
    let v = video(vec![scene(&kit, W, H)], &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut)]);
    let dir = temp_dir("stems");
    let out = dir.join("stems.mp4");
    let sets: [fn(&mut ExportOptions); 3] = [|o| o.stems = true, |o| o.midi = true, |o| o.bake = Some(true)];
    for set in sets {
        let mut options = ExportOptions::new(&out);
        set(&mut options);
        let error = export_arranged(&device, &queue, &v, &kit, &options, |_, _| true).unwrap_err();
        assert_eq!(error.to_string(), NOT_FOR_VIDEOS);
    }
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none(), "no file left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cancelled_video_export_leaves_no_file() {
    if !ffmpeg_ready() {
        return;
    }
    let (device, queue) = gpu();
    let kit = bpe_sound::kit();
    let v = video(
        vec![sounding(&kit), sounding(&kit)],
        &[(0, 0.0, 1.0, 0.0, TransitionKind::Cut), (1, 0.8, 1.0, 0.0, TransitionKind::ZoomThrough)],
    );
    let dir = temp_dir("cancel");
    let mut options = ExportOptions::new(dir.join("out.mp4"));
    options.encoder = Encoder::Cpu;
    let error = export_arranged(&device, &queue, &v, &kit, &options, |done, _| done < 20).unwrap_err();
    assert!(error.to_string().contains("export cancelled"), "{error:#}");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    assert!(left.is_empty(), "files left behind: {left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_command_line_renders_a_video_file() {
    if !ffmpeg_ready() {
        return;
    }
    let _ = gpu();
    let kit = kit();
    let v = video(
        vec![scene(&kit, W, H), scene(&kit, 480, 480)],
        &[(0, 0.0, 0.5, 0.0, TransitionKind::Cut), (1, 0.4, 0.5, 0.0, TransitionKind::WIPE)],
    );
    let dir = temp_dir("cli");
    let file = dir.join("drop tape.ballvideo");
    std::fs::write(&file, bpe_core::video_save::save(&v)).unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_bpe-render-next"))
        .arg(&file)
        .args(["--encoder", "cpu"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = probe(&dir.join("drop tape.mp4"));
    assert!(text.lines().any(|l| l.contains("video") && l.contains("270")), "{text}");
    assert!((duration(&text) - 0.9).abs() < 0.1, "{text}");
    let refused =
        std::process::Command::new(env!("CARGO_BIN_EXE_bpe-render-next")).arg(&file).arg("--stems").output().unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains(NOT_FOR_VIDEOS));
    let _ = std::fs::remove_dir_all(&dir);
}

fn most_off(a: &[u8], b: &[u8]) -> i32 {
    a.iter().zip(b).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).max().unwrap()
}

/// Two scenes with a crossfade: A 0 to 1.5 s, B from 1 s (0.5 s into it) for 1.5 s.
fn two_clips(kit: &Kit) -> Video {
    tidied(
        &video(
            vec![scene(kit, W, H), scene(kit, W, H)],
            &[(0, 0.0, 1.5, 0.0, TransitionKind::Cut), (1, 1.0, 1.5, 0.5, TransitionKind::Crossfade)],
        ),
        kit,
    )
}

#[test]
fn player_draws_what_the_still_frame_draws() {
    let kit = kit();
    let v = two_clips(&kit);
    let scenes = clip_scenes(&v, &kit);
    let (device, queue) = gpu();
    let stop = std::sync::atomic::AtomicBool::new(false);
    // From the start through the transition, and from partway (a run-up to B's offset).
    for from in [0, 40] {
        let mut water = store();
        let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut water);
        assert_eq!(player.size(), (W, H));
        for f in from..from + 34 {
            let got = player.draw(&device, &queue, f, &stop).unwrap();
            if f % 6 == 0 || f == 37 {
                let want = still(&v, &kit, f);
                assert!(most_off(&got, &want) <= 2, "frame {f} (from {from}) is the still frame's");
            }
        }
    }
}

#[test]
fn player_skips_and_still_draws_the_right_frame() {
    let kit = kit();
    let v = two_clips(&kit);
    let scenes = clip_scenes(&v, &kit);
    let (device, queue) = gpu();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut water = store();
    let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut water);
    player.draw(&device, &queue, 0, &stop).unwrap();
    for f in 1..20 {
        player.skip(f);
    }
    let got = player.draw(&device, &queue, 20, &stop).unwrap();
    assert!(most_off(&got, &still(&v, &kit, 20)) <= 2, "the frame after skipping is the right one");
    // Skipping into the transition: clip B comes on unready and is run up at once.
    for f in 21..40 {
        player.skip(f);
    }
    let got = player.draw(&device, &queue, 40, &stop).unwrap();
    assert!(most_off(&got, &still(&v, &kit, 40)) <= 2, "the transition after skipping is the right one");
}

#[test]
fn player_makes_the_next_clip_ahead() {
    let kit = kit();
    let v = two_clips(&kit);
    let scenes = clip_scenes(&v, &kit);
    let (device, queue) = gpu();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut water = store();
    let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut water);
    player.draw(&device, &queue, 0, &stop).unwrap();
    let later = std::time::Instant::now() + std::time::Duration::from_secs(60);
    player.warm_ahead(&device, &queue, later, &stop).unwrap();
    assert!(player.all_warm(), "the next clip is made and run up");
    // A deadline already past makes the clip but runs nothing.
    let mut water = store();
    let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut water);
    player.draw(&device, &queue, 0, &stop).unwrap();
    player.warm_ahead(&device, &queue, std::time::Instant::now(), &stop).unwrap();
    assert!(!player.all_warm(), "a clip partway in waits to be run up");
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(player.draw(&device, &queue, 1, &stop).is_ok(), "a clip already run up draws even when stopped");
}

/// Adds an On top clip of kept scene `scene` (start, length, offset) placed by `place`.
fn with_top(mut v: Video, scene: u32, at: (f64, f64, f64), place: Placement) -> Video {
    let clip =
        Clip { id: v.next_clip_id(), scene: KeptId(scene), start: at.0, length: at.1, offset: at.2, ..Clip::default() };
    v.on_top.push(OnTopClip { clip, row: 0, place });
    v
}

/// The top half, no corner or border.
fn top_half() -> Placement {
    Placement { corner: 0.0, border: 0.0, ..Placement::default() }.with_layout(Layout::TopHalf, (W, H))
}

/// The On top clip's scene as the video plays it.
fn played_top(video: &Video, kit: &Kit) -> Scene {
    let video = tidied(video, kit);
    clip_scene(&video, &video.on_top[0].clip, &kit.registry)
}

fn px(frame: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = (y * W as usize + x) * 4;
    [frame[i], frame[i + 1], frame[i + 2]]
}

fn near_px(a: [u8; 3], b: [f32; 3], tol: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (f32::from(*a) - b).abs() <= tol)
}

/// A main clip of scene A for 1.5 s and, from 0.5 s, scene B (0.4 s into it) on top in the top
/// half for 0.5 s.
fn on_top_video(kit: &Kit, place: Placement) -> Video {
    let v = video(vec![scene(kit, W, H), scene(kit, W, H)], &[(0, 0.0, 1.5, 0.0, TransitionKind::Cut)]);
    with_top(v, 1, (0.5, 0.5, 0.4), place)
}

#[test]
fn an_on_top_clip_draws_over_the_main_picture() {
    let kit = kit();
    let v = on_top_video(&kit, top_half());
    let got = frames(&v, &kit);
    assert_eq!(got.len(), 45);
    let a = own_frames(&played(&v, &kit, 0), &kit, 45);
    let b = own_frames(&played_top(&v, &kit), &kit, 40);
    for f in [0, 14, 30, 44] {
        assert!(got[f] == a[f], "frame {f}, with nothing on top, is scene A's own");
    }
    // Frame 20 shows B's frame 12 + 5 = 17: its middle half in the top half of the screen.
    let (frame, bf) = (&got[20], &b[17]);
    let mut differs = false;
    for y in (0..H as usize).step_by(7) {
        for x in (0..W as usize).step_by(5) {
            let want = if y < 240 { px(bf, x, y + 120) } else { px(&a[20], x, y) };
            assert!(
                near_px(px(frame, x, y), want.map(f32::from), 1.0),
                "({x}, {y}): {:?} vs {want:?}",
                px(frame, x, y)
            );
            differs |= y < 240 && px(bf, x, y + 120) != px(&a[20], x, y);
        }
    }
    assert!(differs, "the two scenes' pictures differ there, so the check says something");
}

#[test]
fn an_on_top_clip_has_its_border_and_opacity() {
    let kit = kit();
    let place = Placement { border: 6.0, border_colour: [0, 255, 0], ..top_half() };
    let got = frames(&on_top_video(&kit, place), &kit);
    for (x, y) in [(100, 2), (2, 100), (267, 120), (100, 237)] {
        assert_eq!(px(&got[20], x, y), [0, 255, 0], "({x}, {y}) is on the border");
    }
    let v = on_top_video(&kit, Placement { opacity: 0.5, ..top_half() });
    let half = frames(&v, &kit);
    let a = own_frames(&played(&v, &kit, 0), &kit, 21);
    let b = own_frames(&played_top(&v, &kit), &kit, 18);
    for y in (0..240).step_by(9) {
        for x in (0..W as usize).step_by(7) {
            let (o, n) = (px(&a[20], x, y), px(&b[17], x, y + 120));
            let want: [f32; 3] = std::array::from_fn(|c| (f32::from(o[c]) + f32::from(n[c])) / 2.0);
            assert!(near_px(px(&half[20], x, y), want, 2.0), "({x}, {y}): {:?} vs {want:?}", px(&half[20], x, y));
        }
    }
}

#[test]
fn the_still_frame_and_the_player_draw_on_top_clips_as_the_export_does() {
    let kit = kit();
    let place = Placement { corner: 20.0, ..Placement::default() }
        .with_layout(Layout::Quarter(bpe_core::video::Corner::BottomRight), (W, H));
    let v = tidied(&on_top_video(&kit, place), &kit);
    let got = frames(&v, &kit);
    for f in [10, 20, 29] {
        assert!(most_off(&still(&v, &kit, f), &got[f as usize]) <= 2, "still frame {f}");
    }
    let scenes = clip_scenes(&v, &kit);
    let (device, queue) = gpu();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut water = store();
    let mut player = Player::new(&device, &v, &scenes, &kit, 1.0, &mut water);
    player.draw(&device, &queue, 0, &stop).unwrap();
    let later = std::time::Instant::now() + std::time::Duration::from_secs(60);
    player.warm_ahead(&device, &queue, later, &stop).unwrap();
    assert!(player.all_warm(), "the On top clip coming next is made and run up");
    for f in 1..35 {
        let frame = player.draw(&device, &queue, f, &stop).unwrap();
        if f % 5 == 0 || f == 29 {
            assert!(most_off(&frame, &got[f as usize]) <= 2, "player frame {f}");
        }
    }
}

#[test]
fn a_video_with_only_an_on_top_clip_exports() {
    let kit = kit();
    let v = with_top(video(vec![scene(&kit, W, H)], &[]), 0, (0.0, 0.5, 0.0), top_half());
    let got = frames(&v, &kit);
    assert_eq!(got.len(), 15);
    assert!(got[5][(300 * W as usize + 10) * 4..][..3] == [0, 0, 0], "below the frame is black");
}
