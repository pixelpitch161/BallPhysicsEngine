//! A video's Water clips (Water mode part 10, `docs/superpowers/plans/water-mode/part10-video-and-scenes-window.md`):
//! a Water scene's pictures at any size and at any of its video's frames, drawn as its own export
//! draws them (the camera's shot in the scene's look, following the water), from its final when the
//! final covers what the clip shows, else from its draft. A [`WaterStore`] keeps what one graphics
//! card needs between pictures: the water and look programs, the finals folder and, in the editor,
//! draft runs with restart copies, so scrubbing a draft clip never plays it all again.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::Context;
use bpe_core::Scene;
use bpe_core::video::{Clip, Video};
use bpe_gfx::{Renderer, wgpu};
use bpe_kit::Kit;
use bpe_kit::things::water::camera::Shots;
use bpe_kit::things::water::draft::{Speeds, WaterSetup};
use bpe_kit::things::water::finals::{Finals, Status};
use bpe_kit::things::water::look::look_of;
use bpe_kit::things::water::make::this_card;
use bpe_water::WaterGpu;
use bpe_water::draw::LookGpu;

use crate::water::{
    DRAFT_TOO_BIG, DraftRun, Drawing, FINAL_MISSING, FRAME_NOT_MADE, Source, TakeReader, WaterVideo, draw_moment,
};

/// The most room a draft run's restart copies take on the card in the editor (the editor's own
/// draft keeps up to 1 GB beside it).
pub const COPIES_MOST: u64 = 512 << 20;
/// The most draft runs the editor keeps between pictures.
pub const DRAFTS_KEPT: usize = 3;

/// What a video's export says when a Water clip's final isn't made and it was asked to export
/// from the finals.
pub fn final_missing_in(name: &str) -> String {
    format!("The final of {name} isn't made for its clip yet: make it first, or export with drafts.")
}

/// Whether `error` came from a Water clip's water: a final or a moment of it not made, or a course
/// too big for the card. The CPU encoder would fail the same way, so a video's export doesn't try it.
pub fn water_trouble(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    [FINAL_MISSING, FRAME_NOT_MADE, DRAFT_TOO_BIG, bpe_water::TOO_BIG_FOR_CARD].iter().any(|w| text.contains(w))
}

/// Where a Water clip's pictures come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipFrom {
    /// The scene's final (it covers the clip).
    Final,
    /// The scene's draft, worked out as it plays (Un-mix left out).
    Draft,
}

/// What one graphics card keeps between pictures of Water clips: the water and look programs (made
/// once), the finals folder, and in the editor the draft runs it played last, by their print.
pub struct WaterStore {
    finals: Finals,
    /// Whether draft runs keep restart copies and are kept between pictures (the editor).
    keeping: bool,
    gpu: Option<Arc<WaterGpu>>,
    look: Option<Arc<LookGpu>>,
    /// The draft runs given back, the most recent last.
    drafts: Vec<DraftRun>,
}

impl WaterStore {
    /// An export's: draft runs play forwards only and nothing is kept.
    pub fn new(finals: Finals) -> WaterStore {
        WaterStore { finals, keeping: false, gpu: None, look: None, drafts: Vec::new() }
    }

    /// The editor's: draft runs keep restart copies, and up to [`DRAFTS_KEPT`] are kept.
    pub fn keeping(finals: Finals) -> WaterStore {
        WaterStore { keeping: true, ..WaterStore::new(finals) }
    }

    pub fn finals(&self) -> &Finals {
        &self.finals
    }

    /// How many draft runs are kept (tests).
    pub fn drafts_kept(&self) -> usize {
        self.drafts.len()
    }

    fn gpus(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> (Arc<WaterGpu>, Arc<LookGpu>) {
        let gpu = self.gpu.get_or_insert_with(|| WaterGpu::new(device, queue)).clone();
        let look = self.look.get_or_insert_with(|| LookGpu::new(device, queue)).clone();
        (gpu, look)
    }

    /// The draft run of `print`, taken out of the store (it is given back with [`WaterClip::give_back`]).
    fn take_draft(&mut self, print: u64) -> Option<DraftRun> {
        let at = self.drafts.iter().position(|r| r.print() == print)?;
        Some(self.drafts.remove(at))
    }

    fn give_draft(&mut self, run: DraftRun) {
        if !self.keeping {
            return;
        }
        self.drafts.retain(|r| r.print() != run.print());
        self.drafts.push(run);
        while self.drafts.len() > DRAFTS_KEPT {
            self.drafts.remove(0);
        }
    }
}

/// A Water scene's final as a clip finds it, and its clock.
pub struct KeptFinal {
    pub status: Status,
    pub speeds: Speeds,
    /// The water seconds it plays.
    pub length: f64,
}

/// The final of Water scene `scene` in `finals` (on this card), with its clock.
pub fn kept_final(scene: &Scene, kit: &Kit, finals: &Finals) -> anyhow::Result<KeptFinal> {
    let video = WaterVideo::of(scene, kit)?;
    let status = video.final_of(scene).status(finals, this_card());
    Ok(KeptFinal { status, length: video.length(), speeds: video.speeds })
}

/// Whether a final with `status` covers the video frames `first..first + frames` at `fps` of a
/// scene whose clock is `speeds`: whether it is good for the latest water frame they show.
pub fn covers(status: &Status, speeds: &Speeds, fps: u32, first: u32, frames: u32) -> bool {
    // With Un-mix, the frames before `first` that a clip's Effects remember (its run-up, at most
    // `MAX_MEMORY` seconds) can show later water than the clip does, so they count too.
    let (first, frames) = if speeds.unmix().is_some() {
        let back = (f64::from(bpe_gfx::effects::MAX_MEMORY) * f64::from(fps.max(1))).ceil() as u32;
        let from = first.saturating_sub(back);
        (from, frames + (first - from))
    } else {
        (first, frames)
    };
    status.good_at((speeds.reach(fps, first, frames) * 60.0).floor() as u32)
}

/// Where clip `clip` of `video` (tidied), playing Water scene `scene`, takes its pictures from:
/// its final when the final covers it, else its draft.
pub fn clip_from(video: &Video, clip: &Clip, scene: &Scene, kit: &Kit, finals: &Finals) -> ClipFrom {
    let first = video.frames(clip.offset).max(0) as u32;
    let frames = video.frames(clip.length).max(1) as u32;
    match kept_final(scene, kit, finals) {
        Ok(f) if covers(&f.status, &f.speeds, video.settings.fps, first, frames) => ClipFrom::Final,
        _ => ClipFrom::Draft,
    }
}

/// A Water clip's pictures at one size: its scene's moment at each of its video's frames, from its
/// final or its draft, drawn into the look drawing (whose renderer the video composes or reads).
pub struct WaterClip<'a> {
    scene: &'a Scene,
    kit: &'a Kit,
    video: WaterVideo,
    fps: u32,
    size: (u32, u32),
    from: ClipFrom,
    source: Source,
    drawing: Drawing,
}

impl<'a> WaterClip<'a> {
    /// Water scene `scene`'s pictures at `size`, its video at `fps`, from `from`. A draft is taken
    /// from `store` when it holds one of this scene (else made). Refused when the final can't be
    /// read, or a draft's course is too big for the card.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &'a Scene,
        kit: &'a Kit,
        size: (u32, u32),
        fps: u32,
        from: ClipFrom,
        store: &mut WaterStore,
    ) -> anyhow::Result<WaterClip<'a>> {
        let mut video = WaterVideo::of(scene, kit)?;
        let (gpu, look) = store.gpus(device, queue);
        let (source, drawing) = match from {
            ClipFrom::Final => {
                let fin = video.final_of(scene);
                let status = fin.status(&store.finals, this_card());
                let reader = TakeReader::open(&store.finals, &status).context(crate::water::FINAL_MISSING)?;
                if let Some(take) = &status.take {
                    store.finals.touch(take.print);
                }
                let parts = fin.setup.mover_things();
                let drawing = Drawing::new(device, queue, look, &fin.setup);
                (Source::Final { reader, shots: Shots::new(), parts }, drawing)
            }
            ClipFrom::Draft => {
                // (The draft plays forwards only: a draft clip leaves Un-mix out, as an exported draft does.)
                video.speeds = video.speeds.without_unmix();
                let setup = Arc::new(WaterSetup::of(scene, &video.resolved));
                let run = match store.take_draft(setup.print) {
                    Some(run) => run,
                    None => DraftRun::new(gpu, setup.clone(), store.keeping.then_some(COPIES_MOST))?,
                };
                let parts = setup.mover_things();
                let drawing = Drawing::new(device, queue, look, &setup);
                (Source::Draft { run: Box::new(run), shots: Shots::new(), parts }, drawing)
            }
        };
        Ok(WaterClip { scene, kit, video, fps: fps.max(1), size, from, source, drawing })
    }

    /// Where its pictures come from.
    pub fn from(&self) -> ClipFrom {
        self.from
    }

    /// The water time its video's frame `n` shows (a draft's held at the water's end).
    pub fn water_time(&self, n: u32) -> f64 {
        let tau = self.video.speeds.water_time(f64::from(n) / f64::from(self.fps));
        match self.from {
            ClipFrom::Draft => tau.min(self.video.length()),
            ClipFrom::Final => tau,
        }
    }

    /// Draws its video's frame `n`. A draft gives up with "stopped" once `stop` is set.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        n: u32,
        stop: Option<&AtomicBool>,
    ) -> anyhow::Result<()> {
        let tau = self.water_time(n);
        let resolved = &self.video.resolved;
        let (source, drawing) = (&mut self.source, &mut self.drawing);
        draw_moment(device, queue, self.scene, self.kit, resolved, source, drawing, tau, self.size, stop)
    }

    /// Runs the water to its video's frame `n` without drawing it (a draft's physics; a final is
    /// read at any moment, so nothing).
    pub fn advance(&mut self, n: u32, stop: Option<&AtomicBool>) -> anyhow::Result<()> {
        self.advance_until(n, stop, None).map(|_| ())
    }

    /// [`WaterClip::advance`] until `until`: false when the time ran out first (a later call
    /// carries on from where it got to).
    pub fn advance_until(
        &mut self,
        n: u32,
        stop: Option<&AtomicBool>,
        until: Option<std::time::Instant>,
    ) -> anyhow::Result<bool> {
        let k = (self.water_time(n).max(0.0) * 60.0).round() as u32;
        match &mut self.source {
            Source::Draft { run, .. } => run.toward(k, stop, until),
            Source::Final { .. } => Ok(true),
        }
    }

    /// The first frame a run-up to frame `first` draws: the frames before it that its look's
    /// Effects remember (the quick run-up's rule, at most [`bpe_gfx::effects::MAX_MEMORY`] seconds
    /// back, read at the earliest frame it could need), else `first` itself.
    pub fn run_up_from(&self, first: u32) -> u32 {
        let fps = f64::from(self.fps);
        let time = f64::from(first) / fps;
        let earliest = ((time - f64::from(bpe_gfx::effects::MAX_MEMORY)).max(0.0) * fps).ceil() as u32;
        let earliest = earliest.min(first);
        let look = look_of(self.scene, &self.video.resolved, self.water_time(earliest));
        let memory = f64::from(bpe_gfx::Frame { effects: look.finish.effects, ..Default::default() }.memory());
        if memory > 0.0 { (((time - memory).max(0.0) * fps).ceil() as u32).max(earliest) } else { first }
    }

    /// The renderer that finished the last picture (none before the first is drawn).
    pub fn renderer(&self) -> Option<&Renderer> {
        self.drawing.look.renderer()
    }

    /// The last picture, read back (RGBA, rows packed; empty before the first).
    pub fn read(&self) -> Vec<u8> {
        self.drawing.look.read()
    }

    /// Lets the clip go, giving its draft run back to `store` for the next picture of the scene.
    pub fn give_back(self, store: &mut WaterStore) {
        if let Some(run) = self.source.into_run() {
            store.give_draft(*run);
        }
    }
}

/// A Water scene's picture at video time `time` (seconds of its video), at `scale` of its size: its
/// final's moment when the final covers it, else its draft's (the Scenes window's poster, part 10).
/// Its RGBA pixels, size and how long it took.
#[allow(clippy::too_many_arguments)]
pub fn still(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &Scene,
    kit: &Kit,
    time: f64,
    scale: f32,
    store: &mut WaterStore,
    stop: &AtomicBool,
) -> anyhow::Result<(Vec<u8>, (u32, u32), f32)> {
    let started = std::time::Instant::now();
    let video = WaterVideo::of(scene, kit)?;
    let fps = video.settings.fps.max(1);
    let size = crate::output_size(video.settings.width, video.settings.height, scale);
    let n = (time.max(0.0) * f64::from(fps)).round() as u32;
    let fin = kept_final(scene, kit, &store.finals)?;
    let from = if covers(&fin.status, &fin.speeds, fps, n, 1) { ClipFrom::Final } else { ClipFrom::Draft };
    let mut clip = WaterClip::new(device, queue, scene, kit, size, fps, from, store)?;
    for k in clip.run_up_from(n)..=n {
        clip.draw(device, queue, k, Some(stop))?;
    }
    let pixels = clip.read();
    clip.give_back(store);
    Ok((pixels, size, started.elapsed().as_secs_f32()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_water_clip_s_trouble_is_not_tried_again_on_the_cpu() {
        for words in [FINAL_MISSING, FRAME_NOT_MADE, DRAFT_TOO_BIG, bpe_water::TOO_BIG_FOR_CARD] {
            assert!(water_trouble(&anyhow::anyhow!(words).context("frame 12")), "{words}");
        }
        assert!(!water_trouble(&anyhow::anyhow!("the encoder stopped")));
    }
}
