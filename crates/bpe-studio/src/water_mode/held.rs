//! The light's quality while a press is held (Water review fixes R3, F5). A held press (a slider,
//! a drag on the stage) draws the stage's light at Draft so the stage keeps up with what the press
//! changes. But dragging a Lamp's or the Light card's setting, a lamp or its handles changes only
//! the light, and a Draft light then is the very thing being judged wrongly: so the light keeps its
//! quality until the press changes anything else (the rest of the look, the course, or the
//! playhead while paused), and from then on to the press's end it is Draft as before.

use crate::app::Studio;
use bpe_kit::things::water;
use bpe_water::draw::look::{LightLook, Look};

/// What the stage noted as the press now held began, and whether it has changed more than the light
/// since.
#[derive(Clone, Debug)]
pub struct Held {
    /// The look then without its lamps, its Light card's settings and its time.
    rest: Look,
    /// The course as the stage showed it (its preview's count) and the playhead then.
    course: u64,
    time: f64,
    /// Whether the press has changed anything but the light: its light is Draft to its end.
    pub changed: bool,
}

/// The look without what only lights it.
fn rest_of(mut look: Look) -> Look {
    look.lamps.clear();
    look.light = LightLook::default();
    look.time = 0.0;
    look.sun_from = None;
    look
}

/// Notes the press as it begins, and once it changes anything but the light (called once a frame
/// before the stage's look is made). No press: no note.
pub fn update(studio: &mut Studio) {
    if !studio.hold_runs {
        studio.water_stage.held = None;
        return;
    }
    let rest = rest_of(water::look::look_of(&studio.scene, &studio.resolved, studio.time));
    let stage = &studio.water_stage;
    let (course, time) = (stage.preview_version, studio.time);
    // (A piece or wall moved or moulded, or a stroke carved: the course changes.)
    let shaping = stage.moulding || stage.painting.is_some();
    match &mut studio.water_stage.held {
        None => studio.water_stage.held = Some(Held { rest, course, time, changed: shaping }),
        // (Playing, the look moves with the playhead on its own: only the course is compared.)
        Some(held) if studio.playing => {
            held.changed |= shaping || held.course != course;
            (held.rest, held.time) = (rest, time);
        }
        Some(held) => {
            held.changed |= shaping || held.rest != rest || held.course != course || held.time != time;
        }
    }
}
