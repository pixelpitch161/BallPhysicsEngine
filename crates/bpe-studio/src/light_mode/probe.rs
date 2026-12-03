//! The light probe (plan decision 29): with Select, the pointer resting 0.3 s on the table away from any handle shows
//! a small card by it: the colours of the light passing there as a bar of 40 (each its own colour) and "Light here:
//! 0.42". Worked out on a thread of its own with the exact tracer (`bpe_light::reference::sample_near`); the newest ask
//! wins. It hides while anything is dragged, and the Probe switch on Select's strip turns it off.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bpe_kit::things::light_table::{LightSetup, POWER_PER_BRIGHTNESS, PX_PER_M, to_metres};
use bpe_light::reference::aim::PROBE_BINS;
use bpe_light::reference::{Sampled, sample_near};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Stroke, vec2};
use glam::Vec2;

use crate::style;
use crate::water_mode::course_view::CourseView;

/// How long the pointer rests before the probe looks.
pub const REST: Duration = Duration::from_millis(300);
/// Paths the probe sends.
pub const PATHS: u64 = 20_000;
/// The circle it gathers light in: its radius in px of the screen.
pub const RADIUS_PX: f32 = 6.0;
/// What a still pointer may drift (points) and still be resting.
const DRIFT: f32 = 2.0;
/// What the card says with no light near.
pub const NO_LIGHT: &str = "No light here";
/// A new white beam's width (px), for the light's unit: inside it the probe reads about 1.
const BEAM_PX: f32 = 38.0;
/// The most probe threads at work at once: a newer rest waits for one to finish.
const MOST_AT_WORK: usize = 2;

/// The light near a point in the probe's unit: a new white beam of Brightness 1 reads about 1 inside it.
pub fn light_unit() -> f64 {
    f64::from(POWER_PER_BRIGHTNESS) / f64::from(BEAM_PX / PX_PER_M)
}

/// The light passing near `at` (world px) in `setup`.
pub fn measure(setup: &LightSetup, at: Vec2) -> Sampled {
    let m = to_metres(at);
    sample_near(&setup.scene, [f64::from(m.x), f64::from(m.y)], f64::from(RADIUS_PX / PX_PER_M), PATHS, 1)
}

/// The probe's words for what it found.
pub fn words(found: &Sampled) -> String {
    let light = found.light / light_unit();
    if light < 0.005 { NO_LIGHT.to_owned() } else { format!("Light here: {light:.2}") }
}

/// The probe between frames.
#[derive(Default)]
pub struct ProbeState {
    /// Where the pointer rests (screen), since when, and the print of the light it rests on (an edit starts over).
    rest: Option<(Pos2, Instant, u64)>,
    /// Probe threads still at work.
    at_work: Arc<AtomicUsize>,
    /// Whether this rest has been asked about.
    asked: bool,
    /// Goes up with every new rest: a thread's answer to an older one is dropped.
    generation: Arc<AtomicU64>,
    /// The newest answer: its generation, the world point and what was found.
    found: Arc<Mutex<Option<(u64, Vec2, Sampled)>>>,
}

impl ProbeState {
    /// Follows the pointer: `hover` the screen point resting on the table (`None` off it, while dragging, on a handle or
    /// with the probe off). Asks on a thread once it has rested [`REST`]. Whether to look again soon.
    pub fn follow(&mut self, hover: Option<Pos2>, setup: Option<&Arc<LightSetup>>, view: &CourseView) -> bool {
        let (Some(hover), Some(setup)) = (hover, setup) else {
            self.forget();
            return false;
        };
        let moved = self.rest.is_none_or(|(p, _, print)| p.distance(hover) > DRIFT || print != setup.print);
        if moved {
            self.forget();
            self.rest = Some((hover, Instant::now(), setup.print));
        }
        let Some((at, since, _)) = self.rest else { return false };
        if self.asked {
            return self.shown().is_none();
        }
        if since.elapsed() < REST || self.at_work.load(Ordering::Relaxed) >= MOST_AT_WORK {
            return true;
        }
        self.asked = true;
        let generation = self.generation.load(Ordering::Relaxed);
        let (setup, world) = (setup.clone(), view.to_world(at));
        let (newest, found, at_work) = (self.generation.clone(), self.found.clone(), self.at_work.clone());
        at_work.fetch_add(1, Ordering::Relaxed);
        std::thread::spawn(move || {
            let sampled = measure(&setup, world);
            if newest.load(Ordering::Relaxed) == generation
                && let Ok(mut f) = found.lock()
            {
                *f = Some((generation, world, sampled));
            }
            at_work.fetch_sub(1, Ordering::Relaxed);
        });
        true
    }

    /// Lets the rest and its answer go.
    fn forget(&mut self) {
        if self.rest.is_some() || self.asked {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
        self.rest = None;
        self.asked = false;
        if let Ok(mut f) = self.found.lock() {
            *f = None;
        }
    }

    /// The answer for the pointer's rest now, if it has come: the world point and what was found.
    pub fn shown(&self) -> Option<(Vec2, Sampled)> {
        let now = self.generation.load(Ordering::Relaxed);
        let found = self.found.lock().ok()?;
        found.as_ref().filter(|(g, ..)| *g == now).map(|(_, at, s)| (*at, s.clone()))
    }
}

/// Draws the probe's card by the world point `at`: the spectrum bar and its words.
pub fn paint(ui: &egui::Ui, painter: &Painter, view: &CourseView, at: Vec2, found: &Sampled) {
    let small = egui::TextStyle::Small.resolve(ui.style());
    let anchor = view.to_screen(at);
    let size = vec2(PROBE_BINS as f32 * 4.0 + 16.0, 64.0);
    let mut card = Rect::from_min_size(anchor + vec2(16.0, 16.0), size);
    let clip = painter.clip_rect();
    if card.right() > clip.right() {
        card = card.translate(vec2(-(size.x + 32.0), 0.0));
    }
    if card.bottom() > clip.bottom() {
        card = card.translate(vec2(0.0, -(size.y + 32.0)));
    }
    painter.circle_stroke(anchor, RADIUS_PX * view.scale(), Stroke::new(1.0, style::TEXT_STRONG));
    painter.rect_filled(card, 4.0, style::PANEL);
    painter.rect_stroke(card, 4.0, Stroke::new(1.0, style::LINE), egui::StrokeKind::Inside);
    let bar = Rect::from_min_size(card.min + vec2(8.0, 8.0), vec2(PROBE_BINS as f32 * 4.0, 30.0));
    painter.rect_filled(bar, 0.0, style::chooser::LIGHT_TABLE);
    let top = found.spectrum.iter().copied().fold(0.0, f64::max);
    if top > 0.0 {
        for (i, v) in found.spectrum.iter().enumerate() {
            let h = (v / top) as f32 * bar.height();
            let nm = 380.0 + (i as f32 + 0.5) * 10.0;
            let x = bar.left() + i as f32 * 4.0;
            let column = Rect::from_min_max(egui::pos2(x, bar.bottom() - h), egui::pos2(x + 4.0, bar.bottom()));
            painter.rect_filled(column, 0.0, style::light::wavelength(nm));
        }
    }
    let text = card.left_bottom() + vec2(8.0, -8.0);
    painter.text(text, Align2::LEFT_BOTTOM, words(found), small, style::TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_kit::things::light_table::new_light_scene;

    #[test]
    fn the_probe_reads_about_one_in_a_new_beam_and_nothing_off_it() {
        let reg = bpe_kit::registry();
        let scene = new_light_scene(&reg, "");
        let setup = LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap();
        // The new scene's beam starts at (-480, 192) shining right, a little up: just after it starts it is whole.
        let beam = scene.order.iter().find(|id| scene.things[id].kind == bpe_kit::things::light_table::SOURCE);
        let t = &scene.things[beam.unwrap()].transform;
        let (s, c) = t.rotation.sin_cos();
        let inside = t.position + Vec2::new(c, s) * 60.0;
        let found = measure(&setup, inside);
        let light = found.light / light_unit();
        assert!((0.4..2.5).contains(&light), "inside the beam: {light}");
        assert!(words(&found).starts_with("Light here: "), "{}", words(&found));
        let away = measure(&setup, Vec2::new(-480.0, -800.0));
        assert!(away.light / light_unit() < 0.2, "{}", away.light / light_unit());
    }
}
