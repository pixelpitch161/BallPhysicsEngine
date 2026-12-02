//! The picked Lamp's handles on the Water stage (Water review fixes R3, decision 18): a Spot's
//! tip (drag to aim) and the ends of its cone's sides (drag for Spread), a Strip's ends (drag for
//! Length) and its tick (drag to aim), a Sun's arrow (drag to aim), and the Reach ring of a Spot,
//! a Strip and a Point (drag for Reach). Each writes its setting as the inspector does: a key at the
//! playhead when the setting has keys, else its value. Shift turns an aim or a spread in 15 degree
//! steps.
//!
//! Also dragging a lamp itself (decision 19), and the lamps a look put in a course with no room yet,
//! moved into the first room carved (decision 15).

use super::course_view::CourseView;
use super::stage::{CONE_LONG, MARKER_R, lamp_now};
use crate::app::Studio;
use crate::style;
use bpe_core::{Address, SlotId, ThingId, Value};
use bpe_kit::modules::water::LampKind;
use bpe_kit::things::water;
use eframe::egui::{self, Pos2, Rect, Stroke, Ui, vec2};
use glam::Vec2;

/// A handle's dot's radius, and how close a press must land to take it (screen points).
const DOT: f32 = 4.5;
const REACH: f32 = 7.0;
/// How close to the Reach ring a press must land to take it (screen points).
const RING_REACH: f32 = 5.0;
/// The step Shift turns an aim or a spread in (degrees).
const TURN_STEP: f32 = 15.0;
/// How far a Sun's aim handle sits from its marker (screen points).
const SUN_ARROW: f32 = 44.0;
/// How far a Strip's aim tick reaches from its marker (screen points).
const STRIP_TICK: f32 = 14.0;

/// Which of a lamp's handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampHandle {
    Aim,
    Spread,
    Length,
    Reach,
}

/// The handle being dragged, on which lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampGrab {
    pub id: ThingId,
    pub handle: LampHandle,
}

/// The picked lamp's handles on the screen.
struct Handles {
    id: ThingId,
    at: Pos2,
    dots: Vec<(LampHandle, Pos2)>,
    /// The Reach ring's radius (screen points).
    ring: Option<f32>,
}

fn way(degrees: f32) -> egui::Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(cos, sin)
}

/// The picked Lamp's handles, if one Lamp is picked.
fn handles(studio: &Studio, view: &CourseView) -> Option<Handles> {
    let id = studio.selection.primary?;
    studio.scene.things.get(&id).filter(|t| t.kind == water::LAMP)?;
    let (lamp, place, _) = lamp_now(studio, id)?;
    let at = view.to_screen(place);
    let mut dots = Vec::new();
    match lamp.kind {
        LampKind::Spot => {
            dots.push((LampHandle::Aim, at + way(lamp.aim) * CONE_LONG));
            let half = lamp.spread.clamp(1.0, 360.0) / 2.0;
            // (All round, the cone has no sides to hold.)
            if half < 180.0 - 1e-3 {
                for side in [-half, half] {
                    dots.push((LampHandle::Spread, at + way(lamp.aim + side) * CONE_LONG));
                }
            }
        }
        LampKind::Strip => {
            let across = way(lamp.aim).rot90();
            let half = (lamp.length.max(0.0) * view.scale() / 2.0).max(MARKER_R);
            dots.push((LampHandle::Length, at - across * half));
            dots.push((LampHandle::Length, at + across * half));
            dots.push((LampHandle::Aim, at + way(lamp.aim) * (MARKER_R + STRIP_TICK)));
        }
        LampKind::Sun => dots.push((LampHandle::Aim, at + way(lamp.aim) * SUN_ARROW)),
        LampKind::Point => {}
    }
    let ring = (lamp.kind != LampKind::Sun).then(|| (lamp.reach.max(0.0) * view.scale()).max(MARKER_R + 6.0));
    Some(Handles { id, at, dots, ring })
}

/// The picked lamp's handle dot under screen point `at` (the nearest within reach).
pub fn dot_at(studio: &Studio, view: &CourseView, at: Pos2) -> Option<LampGrab> {
    let h = handles(studio, view)?;
    let near = h.dots.iter().map(|(which, p)| (*which, p.distance(at))).filter(|(_, d)| *d <= REACH);
    let dot = near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(which, _)| which);
    dot.map(|handle| LampGrab { id: h.id, handle })
}

/// The picked lamp's Reach ring under screen point `at`. (It is taken last: a press on a dot, a
/// marker or a body inside the ring's band goes to them.)
pub fn ring_at(studio: &Studio, view: &CourseView, at: Pos2) -> Option<LampGrab> {
    let h = handles(studio, view)?;
    let r = h.ring?;
    ((h.at.distance(at) - r).abs() <= RING_REACH).then_some(LampGrab { id: h.id, handle: LampHandle::Reach })
}

/// Drags `grab` to world point `world` (`shift`: aims and spreads in 15 degree steps).
pub fn apply(studio: &mut Studio, grab: LampGrab, world: Vec2, shift: bool) {
    let Some((lamp, place, turn)) = lamp_now(studio, grab.id) else { return };
    let d = world - place;
    if d.length() < 1e-3 {
        return;
    }
    let snap = |deg: f32| if shift { (deg / TURN_STEP).round() * TURN_STEP } else { deg };
    let pointed = d.y.atan2(d.x).to_degrees();
    let (key, value) = match grab.handle {
        // (The card's aim is before the part it rides on turned it.)
        LampHandle::Aim => ("aim", wrapped(snap(pointed) - turn)),
        LampHandle::Spread => ("spread", snap(2.0 * wrapped(pointed - lamp.aim).abs()).clamp(1.0, 360.0)),
        LampHandle::Length => {
            let (sin, cos) = lamp.aim.to_radians().sin_cos();
            ("length", (2.0 * d.dot(Vec2::new(-sin, cos)).abs()).max(1.0))
        }
        LampHandle::Reach => ("reach", d.length().max(1.0)),
    };
    let a = Address::on(grab.id, SlotId::Main, key);
    let mut keyed = false;
    crate::inspector::set_or_key(
        &mut studio.scene,
        &studio.kit.registry,
        &a,
        Value::Number(value.into()),
        studio.time,
        &mut keyed,
    );
}

/// An angle in degrees as -180 to 180.
fn wrapped(deg: f32) -> f32 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// Lamp `id` dragged so that it shows at world point `to` at the playhead: its place moves (or,
/// with its Position keyed, its Position gets a key at the playhead), taken back first from where
/// the part it rides on has carried it. A lamp moved by hand no longer waits for room.
pub fn drag_lamp(studio: &mut Studio, id: ThingId, to: Vec2) {
    let Some((lamp, ..)) = lamp_now(studio, id) else { return };
    let Some((_, rides)) = water::look::lamp_place(&studio.scene, &studio.resolved, id, studio.time) else { return };
    // (Where the part has taken it back to where it would be with the part at its start.)
    let base = match rides.and_then(|o| studio.water_draft.picture.carrying().iter().find(|(k, _)| *k == o)) {
        Some(&(_, [a, b, tx, ty])) => Vec2::new(a * to.x - b * to.y + tx, b * to.x + a * to.y + ty),
        None => to,
    };
    let reg = &studio.kit.registry;
    let offset = Address::on(id, SlotId::Main, "offset");
    let Some(thing) = studio.scene.things.get(&id) else { return };
    if studio.scene.keyed(&offset) {
        let key = base - thing.transform.position;
        let mut keyed = false;
        crate::inspector::set_or_key(
            &mut studio.scene,
            reg,
            &offset,
            Value::Vec2(key.to_array()),
            studio.time,
            &mut keyed,
        );
    } else if let Some(thing) = studio.scene.things.get_mut(&id) {
        let place = base - lamp.offset;
        if place.is_finite() && thing.transform.position != place {
            thing.transform.position = place;
        }
    }
    let waits = Address::on(id, SlotId::Main, "waits_for_room");
    if studio.scene.value_at_time(reg, &waits, studio.time) == Some(Value::Bool(true)) {
        let _ = studio.scene.set_at(reg, &waits, Value::Bool(false));
    }
}

/// Moves the lamps a look put in a course that had no room into the first room carved, once.
pub fn settle(studio: &mut Studio) {
    if bpe_kit::modules::water::looks::lamps_waiting(&studio.scene) {
        bpe_kit::modules::water::looks::settle_lamps(&mut studio.scene, &studio.kit.registry);
    }
}

/// Draws the picked lamp's handles (with Select in hand) inside the stage's `room`.
pub fn paint(ui: &Ui, studio: &Studio, view: &CourseView, room: Rect) {
    let Some(h) = handles(studio, view) else { return };
    let painter = ui.painter_at(if view.shot.is_some() { room.intersect(view.seen_rect()) } else { room });
    if let Some(r) = h.ring {
        painter.circle_stroke(h.at, r, Stroke::new(3.0, style::OUTLINE));
        painter.circle_stroke(h.at, r, Stroke::new(1.0, style::TEXT_STRONG));
    }
    for (_, p) in &h.dots {
        painter.circle(*p, DOT, style::TEXT_STRONG, Stroke::new(1.0, style::OUTLINE));
    }
}
