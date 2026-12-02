//! Command-line renderer for the modular studio: `bpe-render-next scene.ron out.mp4`, or a video
//! (`.ballvideo`) of several scenes.

use anyhow::{Context, bail};
use bpe_cli::arranged::Making;
use bpe_cli::water::{self, WaterSource};
use bpe_cli::{Encoder, ExportOptions, export_arranged_making, export_video};
use std::io::Write;
use std::path::PathBuf;

const USAGE: &str = "\
Usage:
  bpe-render-next <scene.ron> [out.mp4] [options]
  bpe-render-next <video.ballvideo> [out.mp4] [options]
  bpe-render-next --new <out.mp4> [options]

Without an output name the video is written next to the scene or video file, with the same name.
A video (several scenes laid out on a song) takes --scale, --frames, --crf, --preset, --ffmpeg,
--encoder, --draft and --finals.
`--new` renders the blank project the editor opens to: Scene settings and a camera.

Options:
  --scale F        render at a fraction of the scene's size, for quick drafts
  --frames N       render only the first N frames
  --crf N          H.264 quality, lower is better (default 18)
  --preset NAME    x264 speed preset (default medium)
  --ffmpeg PATH    ffmpeg executable (default: found automatically)
  --encoder NAME   auto (default), cpu, nvidia, amd or intel. auto uses the graphics card's
                   encoder when ffmpeg can, which is much faster, and the CPU otherwise
  --stems          also save each bus and the master as 32-bit float WAVs beside the video
  --midi           also save the notes the shapes played as a MIDI file beside the video
  --bake           bake the lighting (the cinema render), whatever the Lighting card says
  --live           draw the lighting as the editor does, whatever the Lighting card says

A Water scene is drawn from its final, made first where it is missing or out of date (in a
video, each Water scene's final is made for its clips first):
  --draft          draw the draft instead (quick, coarse water); in a video, the clips whose
                   finals are made still play them
  --finals DIR     the finals folder (default: the editor's)";

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let kit = bpe_sound::kit();
    let mut scene_path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut new_scene = false;
    let mut scale = 1.0f32;
    let mut frames = None;
    let mut crf = 18u8;
    let mut preset = String::from("medium");
    let mut ffmpeg = None;
    let mut encoder = Encoder::Auto;
    let mut stems = false;
    let mut midi = false;
    let mut bake = None;
    let mut draft = false;
    let mut finals = None;

    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> anyhow::Result<String> {
        *i += 1;
        args.get(*i).cloned().with_context(|| format!("{flag} needs a value\n\n{USAGE}"))
    };
    while i < args.len() {
        match args[i].as_str() {
            "--new" => new_scene = true,
            "--stems" => stems = true,
            "--midi" => midi = true,
            "--bake" => bake = Some(true),
            "--live" => bake = Some(false),
            "--draft" => draft = true,
            "--finals" => finals = Some(PathBuf::from(value(&mut i, "--finals")?)),
            "--scale" => scale = value(&mut i, "--scale")?.parse().context("--scale needs a number")?,
            "--frames" => frames = Some(value(&mut i, "--frames")?.parse().context("--frames needs a whole number")?),
            "--crf" => crf = value(&mut i, "--crf")?.parse().context("--crf needs a number from 0 to 51")?,
            "--preset" => preset = value(&mut i, "--preset")?,
            "--ffmpeg" => ffmpeg = Some(PathBuf::from(value(&mut i, "--ffmpeg")?)),
            "--encoder" => {
                let name = value(&mut i, "--encoder")?;
                encoder = Encoder::from_name(&name)
                    .with_context(|| format!("unknown encoder {name}: use auto, cpu, nvidia, amd or intel"))?;
            }
            flag if flag.starts_with("--") => bail!("unknown option {flag}\n\n{USAGE}"),
            path => {
                if !new_scene && scene_path.is_none() {
                    scene_path = Some(path.into());
                } else if output.is_none() {
                    output = Some(path.into());
                } else {
                    bail!("too many arguments\n\n{USAGE}");
                }
            }
        }
        i += 1;
    }

    let is_video = !new_scene
        && scene_path.as_ref().is_some_and(|p| {
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case(bpe_core::video_save::VIDEO_EXTENSION))
        });
    if is_video {
        let path = scene_path.as_ref().expect("checked above");
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let video =
            bpe_kit::video::open_video(&text, &kit.registry).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        let output = output.unwrap_or_else(|| path.with_extension("mp4"));
        let mut options = ExportOptions::new(output.clone());
        options.scale = scale;
        options.max_frames = frames;
        options.crf = crf;
        options.preset = preset;
        options.encoder = encoder;
        options.stems = stems;
        options.midi = midi;
        options.bake = bake;
        if let Some(ffmpeg) = ffmpeg {
            options.ffmpeg = ffmpeg;
        }
        options.water = if draft { WaterSource::Draft } else { WaterSource::MakeFinal };
        options.finals = finals;
        let (device, queue) = bpe_gfx::headless_device().context("no graphics device for rendering")?;
        let started = std::time::Instant::now();
        let mut said = None;
        let mut making = |m: &Making| {
            let percent = (m.share * 100.0).floor() as i32;
            if said != Some((m.index, percent)) {
                said = Some((m.index, percent));
                print!("\rmaking the final of {} ({} of {}): {percent} %", m.scene, m.index + 1, m.count);
                let _ = std::io::stdout().flush();
            }
            true
        };
        let encoder = export_arranged_making(&device, &queue, &video, &kit, &options, &mut making, show_progress)?;
        println!(
            "\nwrote {} with the {} in {:.1} s",
            output.display(),
            encoder.name(),
            started.elapsed().as_secs_f32()
        );
        return Ok(());
    }

    let scene = if new_scene {
        bpe_kit::new_studio_scene(&kit.registry)
    } else {
        let path = scene_path.as_ref().with_context(|| format!("no scene file given\n\n{USAGE}"))?;
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        bpe_core::load(&text, &kit.registry).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?
    };
    let output = match (output, &scene_path) {
        (Some(o), _) => o,
        (None, Some(path)) => path.with_extension("mp4"),
        (None, None) => bail!("--new needs an output file\n\n{USAGE}"),
    };

    let mut options = ExportOptions::new(output.clone());
    options.scale = scale;
    options.max_frames = frames;
    options.crf = crf;
    options.preset = preset;
    options.encoder = encoder;
    options.stems = stems;
    options.midi = midi;
    options.bake = bake;
    if let Some(ffmpeg) = ffmpeg {
        options.ffmpeg = ffmpeg;
    }
    options.water = if draft { WaterSource::Draft } else { WaterSource::MakeFinal };
    options.finals = finals;

    bpe_cli::check_exportable(&scene)?;
    let (device, queue) = bpe_gfx::headless_device().context("no graphics device for rendering")?;
    let started = std::time::Instant::now();
    let encoder = if bpe_cli::is_water(&scene) {
        let mut said = -1i32;
        let mut making = |share: f32| {
            let percent = (share * 100.0).floor() as i32;
            if percent != said {
                said = percent;
                print!("\rmaking the final: {percent} %");
                let _ = std::io::stdout().flush();
            }
            true
        };
        water::export(&device, &queue, &scene, &kit, &options, &mut making, &mut show_progress)?
    } else {
        export_video(&device, &queue, &scene, &kit, &options, show_progress)?
    };
    println!("\nwrote {} with the {} in {:.1} s", output.display(), encoder.name(), started.elapsed().as_secs_f32());
    Ok(())
}

/// Prints how far the export is, every 60 frames.
fn show_progress(done: u32, total: u32) -> bool {
    if done.is_multiple_of(60) || done == total {
        print!("\r{done}/{total} frames");
        let _ = std::io::stdout().flush();
    }
    true
}
