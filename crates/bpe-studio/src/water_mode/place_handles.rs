//! The picked Pour's, Drain's or Force's handles on the Water stage (Water review fixes R5), as
//! R3's `lamp_handles` are a Lamp's: a Pour's arrow tip (drag to aim it; its length is the Speed)
//! and its mouth's ends (Width), a Burst's ring (Burst size) and a Fill at the start's corners
//! (Fill size); a Drain's ring (Radius); a Magnet's or Whirlpool's ring (Reach) and a Wind's arrow
//! tip (Aim). Each writes its setting as the inspector does: a key at the playhead when the setting
//! has keys, else its value. Shift turns an aim in 15 degree steps; Alt frees a speed or a fill's
//! size from their steps. A Sand scene's Spout has a Pour's tip and mouth, and a box Fill its corners
//! (Sand S2).
//!
//! A grab keeps how far the press was from where its handle truly is (a handle is drawn at a least
//! size, so a narrow mouth or a small ring can still be taken), so nothing jumps on the first move.

use super::course_view::CourseView;
use super::stage::MARKER_R;
use crate::app::Studio;
use crate::style;
use bpe_core::{Address, SlotId, ThingId, Value};
use bpe_kit::modules::sand::{FillCard, FillShape, SpoutCard};
use bpe_kit::modules::water::{DrainCard, DrainKind, ForceCard, ForceKind, PourCard, PourKind};
use bpe_kit::things::{sand, water};
use eframe::egui::{self, Pos2, Rect, Stroke, Ui, vec2};
use glam::Vec2;

/// A handle's dot's radius, and how close a press must land to take it (screen points), as a lamp's.
const DOT: f32 = 4.5;
const REACH: f32 = 7.0;
/// How close to a ring a press must land to take it (screen points).
const RING_REACH: f32 = 5.0;
/// The step Shift turns an aim in (degrees).
const TURN_STEP: f32 = 15.0;
/// How much Speed a screen point of a Pour's arrow is (px/s): the old default 300 px/s draws the
/// 40 point arrow it always had.
pub(crate) const SPEED_PER_PT: f32 = 7.5;
/// The shortest a Pour's arrow is drawn past its marker (screen points), so its tip can be taken.
pub(super) const LEAST_ARROW: f32 = 12.0;
/// The steps a Speed is dragged in without Alt (px/s).
const SPEED_STEP: f32 = 10.0;
/// How far past its marker a Pour's mouth is drawn (screen points).
pub(crate) const MOUTH_OFF: f32 = MARKER_R + 3.0;
/// The least half width a mouth's dots are drawn apart at (screen points).
const LEAST_MOUTH: f32 = 6.0;
/// The smallest a Fill at the start's box is made (px a side).
const LEAST_FILL: f32 = 4.0;
/// The least a Fill at the start's corners are drawn from its marker along each side (screen
/// points), so a small box's corners can still be taken.
const LEAST_CORNER: f32 = MARKER_R + 4.0;
/// How far past its marker a Wind's middle arrow ends (screen points).
pub(super) const WIND_TIP: f32 = MARKER_R + 40.0;
/// The least a Drain's and a Force's ring are drawn at, past their marker (screen points).
pub(super) const DRAIN_LEAST: f32 = MARKER_R + 3.0;
pub(super) const FORCE_LEAST: f32 = MARKER_R + 6.0;

/// Which of a placed thing's handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceHandle {
    /// A Pour's arrow tip: Aim and Speed.
    PourTip,
    /// One end of a Tap's or Rain's mouth: Width.
    Mouth,
    /// A Burst's ring: Burst size.
    BurstRing,
    /// A corner of a Fill at the start's box: Fill size.
    FillCorner,
    /// A Drain's ring: Radius.
    DrainRing,
    /// A Magnet's or Whirlpool's ring: Reach.
    ForceRing,
    /// A Wind's arrow tip: Aim.
    WindTip,
}

/// The handle being dragged, on which thing, where the press was, how far it was from the
/// handle's true place (a dot's offset, or a ring's radius less the press's distance), and whether
/// the pointer has moved off the press yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceGrab {
    pub id: ThingId,
    pub handle: PlaceHandle,
    from: Pos2,
    offset: egui::Vec2,
    radial: f32,
    moved: bool,
}

/// One of the picked thing's handles on the screen: a dot (where it is drawn and where it truly is)
/// or a ring (its radius drawn and true).
#[derive(Clone, Copy, Debug)]
enum Shape {
    Dot { drawn: Pos2, truly: Pos2 },
    Ring { drawn: f32, truly: f32 },
}

/// The picked thing's handles.
struct Handles {
    id: ThingId,
    at: Pos2,
    list: Vec<(PlaceHandle, Shape)>,
}

fn way(degrees: f32) -> egui::Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(cos, sin)
}

/// A Pour's arrow's length past its marker for `speed` (screen points), truly and as drawn.
pub(crate) fn arrow(speed: f32) -> (f32, f32) {
    let truly = speed.max(0.0) / SPEED_PER_PT;
    (truly, truly.max(LEAST_ARROW))
}

/// The width a Pour's stream comes out at (world px), and the setting's share of it: a Tap's Width
/// times its Rate, a Rain's Width. `None` for a pour with no mouth.
pub(super) fn stream(pour: &PourCard) -> Option<(f32, f32)> {
    let rate = if pour.rate.abs() >= 1e-3 { pour.rate } else { 1.0 };
    match pour.kind {
        PourKind::Tap => Some((pour.rate * pour.width, rate)),
        PourKind::Rain => Some((pour.width, 1.0)),
        _ => None,
    }
}

/// The picked Pour's, Drain's or Force's handles, if one of them is picked.
fn handles(studio: &Studio, view: &CourseView) -> Option<Handles> {
    let id = studio.selection.primary?;
    let thing = studio.scene.things.get(&id)?;
    let (scene, resolved, time) = (&studio.scene, &studio.resolved, studio.time);
    let at = view.to_screen(thing.transform.position);
    let scale = view.scale();
    let mut list = Vec::new();
    let dot = |p: Pos2| Shape::Dot { drawn: p, truly: p };
    match thing.kind.as_str() {
        water::POUR => {
            let pour: PourCard = water::draft::card_at(scene, resolved, id, time)?;
            if pour.kind == PourKind::FillAtTheStart {
                let half = pour.fill_size.max(Vec2::ZERO) * scale / 2.0;
                let least = vec2(half.x.max(LEAST_CORNER), half.y.max(LEAST_CORNER));
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let (drawn, truly) = (at + vec2(sx * least.x, sy * least.y), at + vec2(sx * half.x, sy * half.y));
                    list.push((PlaceHandle::FillCorner, Shape::Dot { drawn, truly }));
                }
                return Some(Handles { id, at, list });
            }
            let w = way(pour.aim);
            let (truly, drawn) = arrow(pour.speed);
            let tip = |len: f32| at + w * (MARKER_R + len);
            list.push((PlaceHandle::PourTip, Shape::Dot { drawn: tip(drawn), truly: tip(truly) }));
            if let Some((width, _)) = stream(&pour) {
                let half = width.max(0.0) * scale / 2.0;
                let mouth = at + w * MOUTH_OFF;
                for side in [-1.0, 1.0] {
                    let across = w.rot90() * side;
                    let (drawn, truly) = (mouth + across * half.max(LEAST_MOUTH), mouth + across * half);
                    list.push((PlaceHandle::Mouth, Shape::Dot { drawn, truly }));
                }
            }
            if pour.kind == PourKind::Burst {
                let r = pour.burst_size.max(0.0) * scale / 2.0;
                list.push((PlaceHandle::BurstRing, Shape::Ring { drawn: r.max(DRAIN_LEAST), truly: r }));
            }
        }
        sand::SPOUT => {
            let spout: SpoutCard = water::draft::card_at(scene, resolved, id, time)?;
            let w = way(spout.aim);
            let (truly, drawn) = arrow(spout.speed);
            let tip = |len: f32| at + w * (MARKER_R + len);
            list.push((PlaceHandle::PourTip, Shape::Dot { drawn: tip(drawn), truly: tip(truly) }));
            let half = spout.width.max(0.0) * scale / 2.0;
            let mouth = at + w * MOUTH_OFF;
            for side in [-1.0, 1.0] {
                let across = w.rot90() * side;
                let (drawn, truly) = (mouth + across * half.max(LEAST_MOUTH), mouth + across * half);
                list.push((PlaceHandle::Mouth, Shape::Dot { drawn, truly }));
            }
        }
        sand::FILL => {
            let fill: FillCard = water::draft::card_at(scene, resolved, id, time)?;
            if fill.shape == FillShape::Box {
                let half = fill.fill_size.max(Vec2::ZERO) * scale / 2.0;
                let least = vec2(half.x.max(LEAST_CORNER), half.y.max(LEAST_CORNER));
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let (drawn, truly) = (at + vec2(sx * least.x, sy * least.y), at + vec2(sx * half.x, sy * half.y));
                    list.push((PlaceHandle::FillCorner, Shape::Dot { drawn, truly }));
                }
            }
        }
        water::DRAIN => {
            let drain: DrainCard = water::draft::card_at(scene, resolved, id, time)?;
            if drain.kind != DrainKind::EdgeOfTheCourse {
                let r = drain.radius.max(0.0) * scale;
                list.push((PlaceHandle::DrainRing, Shape::Ring { drawn: r.max(DRAIN_LEAST), truly: r }));
            }
        }
        water::FORCE => {
            let force: ForceCard = water::draft::force_card_at(scene, resolved, id, time)?;
            match force.kind {
                ForceKind::Magnet | ForceKind::Whirlpool => {
                    let r = force.reach.max(0.0) * scale;
                    list.push((PlaceHandle::ForceRing, Shape::Ring { drawn: r.max(FORCE_LEAST), truly: r }));
                }
                ForceKind::Wind => list.push((PlaceHandle::WindTip, dot(at + wind_way(&force) * WIND_TIP))),
                ForceKind::Heater | ForceKind::Cooler => {}
            }
        }
        _ => return None,
    }
    Some(Handles { id, at, list })
}

/// The way a Wind's arrows point on the screen: along its Aim, or against it when its Strength is
/// below 0.
pub(super) fn wind_way(force: &ForceCard) -> egui::Vec2 {
    way(force.aim) * if force.strength < 0.0 { -1.0 } else { 1.0 }
}

/// The picked thing's handle dot under screen point `at` (the nearest within reach), taken as a
/// press there. A press on the thing's own marker is the marker's.
pub fn dot_at(studio: &Studio, view: &CourseView, at: Pos2) -> Option<PlaceGrab> {
    let h = handles(studio, view)?;
    if h.at.distance(at) <= MARKER_R + 1.0 {
        return None;
    }
    let near = h.list.iter().filter_map(|(which, shape)| match *shape {
        Shape::Dot { drawn, truly } => Some((*which, drawn.distance(at), truly)),
        Shape::Ring { .. } => None,
    });
    let (handle, _, truly) = near.filter(|(_, d, _)| *d <= REACH).min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(PlaceGrab { id: h.id, handle, from: at, offset: truly - at, radial: 0.0, moved: false })
}

/// The picked thing's ring under screen point `at`, taken as a press there. (It is taken last: a
/// press on a dot, a marker or a body inside the ring's band goes to them.)
pub fn ring_at(studio: &Studio, view: &CourseView, at: Pos2) -> Option<PlaceGrab> {
    let h = handles(studio, view)?;
    let d = h.at.distance(at);
    h.list.iter().find_map(|(which, shape)| match *shape {
        Shape::Ring { drawn, truly } if (d - drawn).abs() <= RING_REACH => {
            let offset = egui::Vec2::ZERO;
            Some(PlaceGrab { id: h.id, handle: *which, from: at, offset, radial: truly - d, moved: false })
        }
        _ => None,
    })
}

/// The press that takes a handle: what it drags is one undo step of its own.
pub fn take(studio: &mut Studio, grab: PlaceGrab) {
    studio.history.end_merging();
    studio.water_stage.place_grab = Some(grab);
}

/// An angle in degrees as -180 to 180.
fn wrapped(deg: f32) -> f32 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// The angle that points as `deg` does, to write over an aim of `now`: with keys, the one nearest
/// `now` (so the aim turns the short way between its keys, not round the long way); else as -180
/// to 180.
fn turned(deg: f32, now: f32, keyed: bool) -> f32 {
    if keyed { now + wrapped(deg - now) } else { wrapped(deg) }
}

/// Drags `grab` to screen point `at` (`shift`: aims in 15 degree steps; `alt`: a speed or a size
/// off its steps).
pub fn apply(studio: &mut Studio, view: &CourseView, grab: PlaceGrab, at: Pos2, shift: bool, alt: bool) {
    // (Not before the pointer has moved: the first frame would only round what is there.)
    if !grab.moved {
        if at.distance(grab.from) < 0.5 {
            return;
        }
        studio.water_stage.place_grab = Some(PlaceGrab { moved: true, ..grab });
    }
    let Some(thing) = studio.scene.things.get(&grab.id) else { return };
    let centre = view.to_screen(thing.transform.position);
    let scale = view.scale().max(1e-6);
    let p = at + grab.offset;
    let d = p - centre;
    let radius = (at.distance(centre) + grab.radial).max(0.0) / scale;
    let pointed = wrapped(d.y.atan2(d.x).to_degrees());
    let aim = if shift { wrapped((pointed / TURN_STEP).round() * TURN_STEP) } else { pointed };
    let (scene, resolved, time) = (&studio.scene, &studio.resolved, studio.time);
    let keyed_aim = scene.keyed(&Address::on(grab.id, SlotId::Main, "aim"));
    // (A Spout's tip and mouth are a Pour's, its stream all its Width.)
    let spout = (thing.kind == sand::SPOUT)
        .then(|| water::draft::card_at::<SpoutCard>(scene, resolved, grab.id, time))
        .flatten()
        .map(|s| (s.aim, 1.0));
    let pour_aim = || match spout {
        Some((aim, _)) => Some(aim),
        None => water::draft::card_at::<PourCard>(scene, resolved, grab.id, time).map(|p| p.aim),
    };
    let mut set: Vec<(&str, Value)> = Vec::new();
    let number = |n: f32| Value::Number(f64::from(n));
    match grab.handle {
        PlaceHandle::PourTip => {
            if d.length() < 1e-3 {
                return;
            }
            let speed = (d.length() - MARKER_R).max(0.0) * SPEED_PER_PT;
            let speed = if alt { speed } else { (speed / SPEED_STEP).round() * SPEED_STEP };
            let Some(now) = pour_aim() else { return };
            set.push(("aim", number(turned(aim, now, keyed_aim))));
            set.push(("speed", number(speed)));
        }
        PlaceHandle::Mouth => {
            let pour = || water::draft::card_at::<PourCard>(scene, resolved, grab.id, time);
            let Some((aim, share)) = spout.or_else(|| pour().and_then(|p| Some((p.aim, stream(&p)?.1)))) else {
                return;
            };
            let mouth = centre + way(aim) * MOUTH_OFF;
            let across = (p - mouth).dot(way(aim).rot90()).abs();
            let width = (2.0 * across / scale / share).round().max(1.0);
            set.push(("width", number(width)));
        }
        PlaceHandle::BurstRing => set.push(("burst_size", number((2.0 * radius).round().max(1.0)))),
        PlaceHandle::FillCorner => {
            let step = studio.grid.step(alt);
            let half = Vec2::new(d.x.abs(), d.y.abs()) / scale;
            let side = |h: f32| crate::grid::snap_length(2.0 * h, step).max(LEAST_FILL);
            set.push(("fill_size", Value::Vec2([side(half.x), side(half.y)])));
        }
        PlaceHandle::DrainRing => set.push(("radius", number(radius.round().max(1.0)))),
        PlaceHandle::ForceRing => set.push(("reach", number(radius.round().max(1.0)))),
        PlaceHandle::WindTip => {
            if d.length() < 1e-3 {
                return;
            }
            let Some(force) = water::draft::force_card_at(scene, resolved, grab.id, time) else { return };
            // (A Wind blowing backwards is drawn pointing the other way.)
            let aim = if force.strength < 0.0 { aim + 180.0 } else { aim };
            set.push(("aim", number(turned(aim, force.aim, keyed_aim))));
        }
    }
    let reg = &studio.kit.registry;
    for (key, value) in set {
        let a = Address::on(grab.id, SlotId::Main, key);
        if studio.scene.value_at_time(reg, &a, time).as_ref() == Some(&value) {
            continue;
        }
        let mut keyed = false;
        crate::inspector::set_or_key(&mut studio.scene, reg, &a, value, time, &mut keyed);
    }
}

/// Draws the picked thing's handles (with Select in hand) inside the stage's `room`.
pub fn paint(ui: &Ui, studio: &Studio, view: &CourseView, room: Rect) {
    let Some(h) = handles(studio, view) else { return };
    let painter = ui.painter_at(if view.shot.is_some() { room.intersect(view.seen_rect()) } else { room });
    for (_, shape) in &h.list {
        match *shape {
            Shape::Ring { drawn, .. } => {
                painter.circle_stroke(h.at, drawn, Stroke::new(3.0, style::OUTLINE));
                painter.circle_stroke(h.at, drawn, Stroke::new(1.0, style::TEXT_STRONG));
            }
            Shape::Dot { drawn, .. } => {
                painter.circle(drawn, DOT, style::TEXT_STRONG, Stroke::new(1.0, style::OUTLINE));
            }
        }
    }
}
