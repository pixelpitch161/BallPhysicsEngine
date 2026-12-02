//! The sand on the Sand stage (Sand S2, Task 8): the draft's grains drawn as small lit stones
//! (`bpe_sand::SandDraw`) straight from the card, at the course's size on screen, into a texture egui
//! shows (as Water's `StagePicture`); where the final is made, its take's moment instead (Task 10),
//! drawn by the same drawing.

use std::time::{Duration, Instant};

use bpe_gfx::wgpu;
use bpe_sand::SandLook;
use bpe_sand::take::TakeMoment;
use eframe::egui::{self, Painter, Rect, pos2};

use super::draft::SandDraftJob;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::picture::{Rock, picture_view, place_of};

/// How long the stage goes without the draft's body before it waits for the frame the draft is on.
const LONGEST_WAIT: Duration = Duration::from_millis(100);

/// What a drawn picture showed.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    generation: u64,
    frame: u32,
    size: (u32, u32),
    place: [u32; 3],
    look: SandLook,
    rock: u64,
    /// The final's take and moment drawn, when it was the final's.
    moment: Option<(u64, u32)>,
}

/// The stage's picture of the sand.
#[derive(Default)]
pub struct SandPicture {
    /// egui's texture, and the body and size it was made for.
    texture: Option<(egui::TextureId, u64, (u32, u32))>,
    drawn: Option<Drawn>,
    last: Option<Instant>,
    /// The body and rock version the drawing's field was last set for, and whether it shows the
    /// course as it will be.
    rock: Option<(u64, u64)>,
    previewing: bool,
}

impl SandPicture {
    /// Draws the draft's sand in `look` (or `moment`, the final's take `print`'s moment, where the final
    /// is made) if anything it shows changed, and shows it over the course's rect, with the `rock`
    /// asked for. Returns whether a picture is on the stage.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        painter: &Painter,
        render: &egui_wgpu::RenderState,
        job: &SandDraftJob,
        look: &SandLook,
        view: &CourseView,
        rock: Rock,
        moment: Option<(u64, &TakeMoment)>,
    ) -> bool {
        let v = picture_view(view, painter.ctx().pixels_per_point());
        let waited_long = self.last.is_none_or(|t| t.elapsed() > LONGEST_WAIT);
        if let Some(mut guard) = job.body(waited_long)
            && let Some(live) = guard.as_mut()
        {
            self.set_rock(live, &rock);
            let want = Drawn {
                generation: live.generation,
                frame: live.sand.frames(),
                size: (v.width, v.height),
                place: place_of(&v),
                look: look.clone(),
                rock: rock.version,
                moment: moment.map(|(print, m)| (print, m.frame)),
            };
            if self.drawn.as_ref() != Some(&want) {
                match moment {
                    Some((_, m)) => live.draw.draw_moment(m, &v, look),
                    None => live.draw.draw(&live.sand.buffers(), &v, look),
                }
                self.drawn = Some(want);
            }
            self.last = Some(Instant::now());
            let made_for = (live.generation, (v.width, v.height));
            if self.texture.is_none_or(|t| (t.1, t.2) != made_for)
                && let Some(output) = live.draw.output()
            {
                let output = output.create_view(&wgpu::TextureViewDescriptor::default());
                let mut renderer = render.renderer.write();
                let id = match self.texture {
                    Some((id, ..)) => {
                        renderer.update_egui_texture_from_wgpu_texture(
                            &render.device,
                            &output,
                            wgpu::FilterMode::Linear,
                            id,
                        );
                        id
                    }
                    None => renderer.register_native_texture(&render.device, &output, wgpu::FilterMode::Linear),
                };
                self.texture = Some((id, made_for.0, made_for.1));
            }
        }
        let Some((id, ..)) = self.texture else { return false };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(id, view.seen_rect(), uv, style::UNTINTED);
        true
    }

    /// Gives the drawing the field of `rock` if it hasn't it yet: the course as it will be while a
    /// stroke is painted or a piece moved (at the body's own cell), or the body's own again.
    fn set_rock(&mut self, live: &mut super::draft::SandLive, rock: &Rock) {
        let now = (live.generation, rock.version);
        if self.rock == Some(now) {
            return;
        }
        if self.rock.is_none_or(|(generation, _)| generation != live.generation) {
            // (A new body's drawing shows its own field.)
            self.previewing = false;
        }
        match rock.preview {
            Some(field) if field.layout == live.field.layout => {
                live.draw.set_field(field);
                self.previewing = true;
            }
            Some(_) => {}
            None if self.previewing => {
                live.draw.set_field(&live.field);
                self.previewing = false;
            }
            None => {}
        }
        self.rock = Some(now);
    }

    /// The look the picture was last drawn in.
    pub fn last_look(&self) -> Option<&SandLook> {
        self.drawn.as_ref().map(|d| &d.look)
    }

    /// Lets the texture go (the scene is no Sand scene any more).
    pub fn free(&mut self, render: Option<&egui_wgpu::RenderState>) {
        if let (Some((id, ..)), Some(render)) = (self.texture.take(), render) {
            render.renderer.write().free_texture(&id);
        }
        *self = SandPicture::default();
    }
}
