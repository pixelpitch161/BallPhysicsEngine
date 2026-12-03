//! Loops cleanly (Light mode part 4, `docs/superpowers/plans/light-mode/part4-motion-rigs.md`, decisions 23 to 26):
//! whether the video's last frame runs straight back into its first, what keeps it from doing so, and Nudge to loop,
//! which changes each move's speed to the nearest one that does.
//!
//! The truth is the table itself: the frozen setups at 0 and at the Length, and one frame after each, must show the
//! same things in the same places, as sets, so a wheel of six equal prisms that turned a sixth of a turn counts as
//! back where it started. The moves only explain what is out and say how to fix it.

use std::collections::BTreeSet;

use bpe_core::maths::Maths;
use bpe_core::{Address, LayerId, Registry, Resolved, Scene, Settings, SimKind, SlotId, Target, ThingId, Value};
use bpe_light::{Outline, Seg};
use glam::Vec2;

use super::motion::{Poser, Ramp, num, rot, slide_trip, swing_period};
use super::setup::card_of;
use super::{LightSetup, PX_PER_M, RIG, deform, on_table, shapes};
use crate::modules::light_table::moves::{
    self, BreatheMove, GearMove, JiggleMove, RippleEdge, RippleMove, SlideMove, SpinMove, SwingMove,
};
use crate::modules::light_table::{self as cards, ShapeCard, SwitchMode, SwitchingCard};

/// Two points closer than this (px) are the same place.
const SAME_PX: f32 = 0.5;
/// A count within this of a whole number is whole.
const WHOLE: f64 = 0.005;
/// At most this many things are named in the readout.
const MOST_NAMED: usize = 5;
/// The most ways round a thing can look the same (decision 25).
const MOST_SAMENESS: u32 = 24;

/// What the timeline's Loops cleanly row shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loops {
    /// The last frame runs straight back into the first.
    pub clean: bool,
    /// What is out, one plain sentence each (empty when clean).
    pub out: Vec<String>,
    /// Nudge to loop would change something.
    pub can_nudge: bool,
}

/// One thing on the table as the loop check sees it: what it is and the points it covers (px).
#[derive(Clone, Debug)]
struct Item {
    id: ThingId,
    what: String,
    points: Vec<Vec2>,
}

/// A point of a piece's own frame (metres) where `pose` puts it, in px.
fn placed(pose: &bpe_light::Pose, p: Vec2) -> Vec2 {
    (pose.pos + rot(p * pose.scale, pose.angle)) * PX_PER_M
}

/// Each segment's start, middle and end.
fn outline_points(outline: &Outline) -> Vec<Vec2> {
    let mut out = Vec::new();
    for seg in &outline.segs {
        match *seg {
            Seg::Line { a, b } => out.extend([a, (a + b) / 2.0, b]),
            Seg::Arc { centre, radius, start, sweep } => {
                for k in 0..3 {
                    let (s, c) = (start + sweep * k as f32 / 2.0).det_sin_cos();
                    out.push(centre + Vec2::new(c, s) * radius);
                }
            }
        }
    }
    out
}

/// The table at a setup's moment, as items.
fn items(setup: &LightSetup) -> Vec<Item> {
    let mut out = Vec::new();
    for (piece, &id) in setup.scene.pieces.iter().zip(&setup.pieces) {
        let Some(pose) = piece.motion.keys.first() else { continue };
        let style = setup
            .overlays
            .iter()
            .find(|o| o.thing == id)
            .map(|o| format!("{} {:?} {} {:?}", o.width, o.colour, o.tint, o.tint_colour))
            .unwrap_or_default();
        out.push(Item {
            id,
            what: format!("{:?} {:?} {} {style}", piece.material, piece.finish, piece.edge_catch),
            points: outline_points(&piece.outline).into_iter().map(|p| placed(pose, p)).collect(),
        });
    }
    for (light, &id) in setup.scene.lights.iter().zip(&setup.lights) {
        let Some(pose) = light.motion.keys.first() else { continue };
        let dark = setup.dark.contains(&id);
        out.push(Item {
            id,
            what: format!("{:?} {:?} {} {} {dark}", light.kind, light.spectrum, light.power, light.fade),
            points: vec![placed(pose, Vec2::ZERO), placed(pose, Vec2::X * (10.0 / PX_PER_M))],
        });
    }
    out
}

/// Whether every point of `a` has one of `b`'s near it and the other way round.
fn same_points(a: &[Vec2], b: &[Vec2]) -> bool {
    let near = |p: &Vec2, set: &[Vec2]| set.iter().any(|q| p.distance(*q) <= SAME_PX);
    a.len() == b.len() && a.iter().all(|p| near(p, b)) && b.iter().all(|p| near(p, a))
}

/// The things of `end` that match nothing left unmatched in `start` (each matched at most once).
fn unmatched(start: &[Item], end: &[Item]) -> Vec<ThingId> {
    let mut used = vec![false; start.len()];
    let mut out = Vec::new();
    for e in end {
        let found = start
            .iter()
            .enumerate()
            .position(|(i, s)| !used[i] && s.what == e.what && same_points(&s.points, &e.points));
        match found {
            Some(i) => used[i] = true,
            None => out.push(e.id),
        }
    }
    out
}

/// The Length (s) and a frame's time (s).
fn length_and_frame(resolved: &Resolved) -> (f32, f32) {
    let root = resolved.things.get(&ThingId::ROOT);
    let get = |k: &str| root.and_then(|r| r.params.get(k)).and_then(num);
    let length = get("duration").map_or(10.0, |d| d as f32).max(0.001);
    let fps = get("fps").map_or(60.0, |f| f as f32).max(1.0);
    (length, 1.0 / fps)
}

/// The things riding on `id` (through any chain), and `id`.
fn with_riders(scene: &Scene, id: ThingId) -> BTreeSet<ThingId> {
    let mut group = BTreeSet::from([id]);
    loop {
        let more: Vec<ThingId> = scene
            .order
            .iter()
            .copied()
            .filter(|t| !group.contains(t))
            .filter(|&t| {
                let Some(card) = scene.things.get(&t).and_then(|x| x.slots.get(&SlotId::Moves)) else { return false };
                card.layers.iter().any(|l| {
                    &*l.kind == moves::RIDE
                        && matches!(card.params.get(&bpe_core::layered_key(l.id, moves::THING_KEY)),
                            Some(Value::Target(Target::Thing(c))) if group.contains(c))
                })
            })
            .collect();
        if more.is_empty() {
            return group;
        }
        group.extend(more);
    }
}

/// Sameness (decision 25): the most ways round (1 to 24) `id` and everything riding on it look the same at 0 s.
fn sameness(scene: &Scene, start: &LightSetup, start_items: &[Item], id: ThingId) -> u32 {
    let group = with_riders(scene, id);
    let set: Vec<Item> = start_items.iter().filter(|i| group.contains(&i.id)).cloned().collect();
    if set.is_empty() {
        return 1;
    }
    let Some(centre) = start.poses.iter().find(|(t, _)| *t == id).map(|(_, p)| Vec2::new(p.pos.x, -p.pos.y)) else {
        return 1;
    };
    (2..=MOST_SAMENESS)
        .rev()
        .find(|&n| {
            let turn = std::f32::consts::TAU / n as f32;
            let turned: Vec<Item> = set
                .iter()
                .map(|i| Item {
                    points: i.points.iter().map(|&p| centre + rot(p - centre, turn)).collect(),
                    ..i.clone()
                })
                .collect();
            unmatched(&set, &turned).is_empty()
        })
        .unwrap_or(1)
}

/// `v` as a short number: at most two decimals, no trailing zeros.
fn short(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// How far `count` is from the nearest whole number, as a share (0 to 0.5).
fn off_whole(count: f64) -> f64 {
    (count - count.round()).abs()
}

/// A speed change Nudge to loop would make: scale thing `id`'s move `layer`'s setting `key` by `factor`.
#[derive(Clone, Debug, PartialEq)]
struct Change {
    id: ThingId,
    layer: LayerId,
    kind: String,
    key: &'static str,
    factor: f64,
}

/// One thing that is out: what to say and what Nudge would change.
struct Reason {
    text: String,
    change: Option<Change>,
}

/// The factor that brings `count` to the nearest whole number (at least one when it moved at all).
fn whole_factor(count: f64) -> Option<f64> {
    if count.abs() < 1e-6 || off_whole(count) <= WHOLE {
        return None;
    }
    let target = if count.round() == 0.0 { count.signum() } else { count.round() };
    Some(target / count)
}

/// What keeps thing `id` from looping, from its moves, keys and switching.
fn reasons(
    scene: &Scene,
    reg: &Registry,
    poser: &Poser,
    start: &LightSetup,
    start_items: &[Item],
    id: ThingId,
    length: f32,
) -> Vec<Reason> {
    let mut out = Vec::new();
    let Some(thing) = scene.things.get(&id) else { return out };
    let resolved = poser.resolved_at(0.0);
    let name = thing.name.clone();
    let mut same: Option<u32> = None;
    let sameness_of = |same: &mut Option<u32>| *same.get_or_insert_with(|| sameness(scene, start, start_items, id));
    let card = resolved.things.get(&id).and_then(|t| t.slots.get(&SlotId::Moves)).filter(|s| s.kind == moves::MOVES);
    for layer in card.map(|c| c.layers.as_slice()).unwrap_or_default() {
        let params = card.map(|c| c.layer_params(layer.id)).unwrap_or_default();
        let count = |key: &str, base: f32, ramp: Ramp| poser.integral(id, layer.id, key, base, length, ramp);
        // Counts of whole repeats each move needs: what a repeat is called, the count, the setting Nudge changes.
        let mut counts: Vec<(&str, f64, &'static str)> = Vec::new();
        let mut say = |what: &'static str, count: f64, key: &'static str| counts.push((what, count, key));
        match &*layer.kind {
            moves::SPIN => {
                let m = SpinMove::from_params(&params);
                let ramp = Ramp { up: m.speed_up, down: m.slow_down, length };
                let n = sameness_of(&mut same);
                let steps = count("rate", m.rate, ramp) / 60.0 * f64::from(n);
                say(if n > 1 { "step" } else { "turn" }, steps, "rate");
            }
            moves::ORBIT => {
                let m = moves::OrbitMove::from_params(&params);
                say("lap", count("rate", m.rate, Ramp::NONE) / 60.0, "rate");
            }
            moves::SLIDE => {
                let m = SlideMove::from_params(&params);
                let trip = f64::from(slide_trip(&m));
                if trip > 1e-3 {
                    say("trip", count("speed", m.speed, Ramp::NONE) / trip, "speed");
                }
            }
            moves::WOBBLE => {
                let m = moves::WobbleMove::from_params(&params);
                say("wobble", count("rate", m.rate, Ramp::NONE) / 2.0, "rate");
            }
            moves::JIGGLE => {
                let m = JiggleMove::from_params(&params);
                say("jiggle", count("rate", m.rate, Ramp::NONE) / 2.0, "rate");
            }
            moves::BREATHE => {
                let m = BreatheMove::from_params(&params);
                say("breath", count("rate", m.rate, Ramp::NONE), "rate");
            }
            moves::RIPPLE => {
                let m = RippleMove::from_params(&params);
                let outline = ripple_outline(&resolved, scene, id);
                for (&(height, wave, speed), key) in m.sets().iter().zip(["speed", "speed2", "speed3"]) {
                    if height <= 0.0 {
                        continue;
                    }
                    let wave = match (&outline, m.edge) {
                        (Some(o), RippleEdge::WholeOutline) => deform::fitted_length(o, wave),
                        _ => wave.max(2.0),
                    };
                    say("wave", count(key, speed, Ramp::NONE) / f64::from(wave), key);
                }
            }
            moves::SWING => {
                let m = SwingMove::from_params(&params);
                if m.damping > 0.0 && m.angle != 0.0 {
                    out.push(Reason { text: format!("{name} dies down, so it can't loop"), change: None });
                } else if m.angle != 0.0 {
                    say("swing", f64::from(length) / swing_period(&m), "length");
                }
            }
            moves::GEAR => {
                let m = GearMove::from_params(&params);
                let Target::Thing(leader) = m.to else { continue };
                let (Some(rest), Some(end)) = (poser.rest(leader), poser.at(length).poses.get(&leader).copied()) else {
                    continue;
                };
                let ratio = f64::from(m.turns / m.per.max(0.01));
                let turns = ratio * f64::from(end.turn - rest.turn) / std::f64::consts::TAU;
                let steps = turns * f64::from(sameness_of(&mut same));
                if off_whole(steps) > WHOLE {
                    let text = format!("{name} ends {} of a turn out: change its ratio", short(off_whole(steps)));
                    out.push(Reason { text, change: None });
                }
            }
            _ => {}
        }
        for (what, count, key) in counts {
            if off_whole(count) > WHOLE {
                let text = format!("{name} ends {} of a {what} out", short(off_whole(count)));
                let change = whole_factor(count).map(|factor| Change {
                    id,
                    layer: layer.id,
                    kind: layer.kind.clone(),
                    key,
                    factor,
                });
                out.push(Reason { text, change });
            }
        }
    }
    // Keyed settings that end somewhere else than they start.
    for (a, track) in &scene.tracks {
        if a.thing != id || track.keys.is_empty() {
            continue;
        }
        let (Some(first), Some(last)) = (track.value_at(0.0), track.value_at(f64::from(length))) else { continue };
        let differs = match (num(&first), num(&last)) {
            (Some(x), Some(y)) => (x - y).abs() > 1e-6,
            _ => first != last,
        };
        if differs {
            let label = scene.def_at(reg, a).map_or(a.key.as_str(), |d| d.label);
            out.push(Reason { text: format!("{name}: {label} ends at another value"), change: None });
        }
    }
    // Switching.
    if let Some(sw) = resolved
        .things
        .get(&id)
        .and_then(|t| t.slots.get(&SlotId::Switching))
        .filter(|s| s.kind == cards::SWITCHING)
        .map(|s| SwitchingCard::from_params(&s.params))
    {
        match sw.mode {
            SwitchMode::Steady => {}
            SwitchMode::OffThenOn if sw.at > 0.0 => {
                out.push(Reason { text: format!("{name} switches on part way, so it can't loop"), change: None });
            }
            SwitchMode::OffThenOn => {}
            SwitchMode::Blink => {
                let period = f64::from(sw.on.max(0.0) + sw.off.max(0.0));
                let whole = |x: f64| off_whole(x) <= WHOLE;
                if period <= 0.0 || !whole(f64::from(length) / period) || !whole(f64::from(sw.start) / period) {
                    out.push(Reason { text: format!("{name} blinks out of step with the Length"), change: None });
                }
            }
        }
    }
    out
}

/// The outline a Ripple runs round on thing `id` (before any change), for its fitted wave length.
fn ripple_outline(resolved: &Resolved, scene: &Scene, id: ThingId) -> Option<Outline> {
    let shape: ShapeCard = card_of(resolved, id, SlotId::Form, cards::SHAPE);
    shapes::outline_of(&shape, &scene.fonts)
}

/// Everything the check works out: the readout and the changes Nudge would make.
fn work_out(scene: &Scene, reg: &Registry, resolved: &Resolved) -> (Loops, Vec<Change>) {
    if scene.sim != SimKind::Light {
        return (Loops { clean: true, ..Loops::default() }, Vec::new());
    }
    let (length, frame) = length_and_frame(resolved);
    let at = |t: f32| LightSetup::of_at(scene, resolved, t);
    let (Some(s0), Some(s_end), Some(s1), Some(s_end1)) = (at(0.0), at(length), at(frame), at(length + frame)) else {
        return (Loops { clean: true, ..Loops::default() }, Vec::new());
    };
    let start_items = items(&s0);
    let mut stray = unmatched(&start_items, &items(&s_end));
    for id in unmatched(&items(&s1), &items(&s_end1)) {
        if !stray.contains(&id) {
            stray.push(id);
        }
    }
    if stray.is_empty() {
        return (Loops { clean: true, ..Loops::default() }, Vec::new());
    }
    let poser = Poser::new(scene, resolved);
    let mut out = Vec::new();
    let mut changes = Vec::new();
    let mut named = 0;
    for &id in &scene.order {
        if !scene.things.get(&id).is_some_and(|t| on_table(&t.kind) || t.kind == RIG) {
            continue;
        }
        let rs = reasons(scene, reg, &poser, &s0, &start_items, id, length);
        if rs.is_empty() {
            continue;
        }
        for r in rs {
            if named < MOST_NAMED {
                out.push(r.text);
            }
            changes.extend(r.change);
        }
        named += 1;
    }
    if out.is_empty() {
        for id in stray.iter().take(MOST_NAMED) {
            let name = scene.things.get(id).map_or("Something", |t| t.name.as_str());
            out.push(format!("{name} isn't where it started"));
        }
    }
    let can_nudge = !changes.is_empty();
    (Loops { clean: false, out, can_nudge }, changes)
}

/// The Loops cleanly readout (decisions 23 and 24) of `scene` (resolved without keys as `resolved`).
pub fn check(scene: &Scene, reg: &Registry, resolved: &Resolved) -> Loops {
    work_out(scene, reg, resolved).0
}

/// Nudge to loop (decision 26): changes every move that isn't whole to the nearest speed that is, and says what
/// changed ("Wheel: Spin 13 → 12.5 turns a minute"). Nothing changes when everything loops already.
pub fn nudge(scene: &mut Scene, reg: &Registry) -> Vec<String> {
    let resolved = &bpe_core::resolve(scene, reg);
    let (_, changes) = work_out(scene, reg, resolved);
    let mut said = Vec::new();
    for c in changes {
        let key = bpe_core::layered_key(c.layer, c.key);
        let a = Address::on(c.id, SlotId::Moves, &key);
        let was = resolved
            .things
            .get(&c.id)
            .and_then(|t| t.slots.get(&SlotId::Moves))
            .and_then(|s| s.params.get(&key))
            .and_then(num)
            .unwrap_or(0.0);
        // A Swing's period goes with the square root of its length.
        let factor = if c.key == "length" { 1.0 / (c.factor * c.factor) } else { c.factor };
        // Kept to six decimals, so the number reads cleanly (12.5, not 12.499999999999998); the loop is out by far
        // less than the check's half a pixel.
        let now = (was * factor * 1e6).round() / 1e6;
        // Its unit, or its name when it has none ("turns a minute").
        let unit = scene
            .def_at(reg, &a)
            .map_or(String::new(), |d| if d.unit.is_empty() { d.label.to_lowercase() } else { d.unit.to_owned() });
        let Some(thing) = scene.things.get_mut(&c.id) else { continue };
        let name = thing.name.clone();
        if let Some(card) = thing.slots.get_mut(&SlotId::Moves) {
            card.params.set(&key, Value::Number(now));
        }
        if let Some(track) = scene.tracks.get_mut(&a) {
            for k in &mut track.keys {
                if let Some(v) = num(&k.value) {
                    k.value = Value::Number(v * factor);
                }
            }
        }
        let what = moves::move_name(&c.kind);
        let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
        said.push(format!("{name}: {what} {} → {}{unit}", short(was), short(now)));
    }
    said
}

#[cfg(test)]
mod tests;
