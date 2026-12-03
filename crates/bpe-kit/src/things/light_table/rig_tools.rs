//! Tools that set Light things moving and make rigs of them (Light mode part 4,
//! `docs/superpowers/plans/light-mode/part4-motion-rigs.md`, decisions 17 to 22): adding a move so nothing jumps,
//! Copy around a Rig, Mirror copy, Copy in a row or a grid, Re-space, and placing a moving thing where the pointer is.
//!
//! Every copy owns its settings: the only tie between things is a move the user can see and take off (Ride on).

use std::collections::BTreeSet;

use bpe_core::maths::Maths;
use bpe_core::{Address, LayerId, Registry, Resolved, Scene, SlotId, Target, ThingId, Value, layered_key, resolve};
use glam::Vec2;

use super::motion::{PosePx, Poser, num, rot};
use super::{RIG, on_table};
use crate::modules::light_table::SHAPE;
use crate::modules::light_table::moves::{self, Direction, MOVES};

/// Said when a move would make a thing follow itself.
pub const FOLLOWS_ITSELF: &str = "A thing can't follow itself.";
/// Said when a move would make two things follow each other round.
pub const WOULD_LOOP: &str = "That would make a loop: the other thing already follows this one.";
/// The fewest things Copy around makes.
pub const AROUND_TOO_FEW: &str = "Copy around needs at least two.";
/// The shortest mirror line, px.
const SHORTEST_MIRROR: f32 = 4.0;
/// The most copies Copy around makes.
pub const MOST_AROUND: usize = 64;

/// What a move goes round, rides on or aims at: a thing or a point on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Around {
    Thing(ThingId),
    Point(Vec2),
}

/// Adds a move of `kind` (one of [`moves::MOVE_KINDS`]) to `id`, adding its Moves card first when it has none.
pub fn add_move(scene: &mut Scene, reg: &Registry, id: ThingId, kind: &str) -> Result<LayerId, String> {
    let thing = scene.things.get(&id).ok_or("That thing is gone.")?;
    if !thing.slots.contains_key(&SlotId::Moves) {
        scene.add_slot(reg, id, SlotId::Moves, MOVES).map_err(|e| e.to_string())?;
    }
    scene.add_layer(reg, id, SlotId::Moves, kind).map_err(|e| e.to_string())
}

/// The things `id`'s moves follow (Orbit, Ride on, Gear link and Aim at naming a thing).
pub fn follows(scene: &Scene, id: ThingId) -> Vec<ThingId> {
    let Some(card) = scene.things.get(&id).and_then(|t| t.slots.get(&SlotId::Moves)) else { return Vec::new() };
    card.layers
        .iter()
        .filter(|l| matches!(&*l.kind, moves::ORBIT | moves::RIDE | moves::GEAR | moves::AIM))
        .filter_map(|l| match card.params.get(&layered_key(l.id, moves::THING_KEY)) {
            Some(Value::Target(Target::Thing(other))) => Some(*other),
            _ => None,
        })
        .collect()
}

/// Why `id` can't follow `other`, or `None` when it can: it would follow itself, or `other` already follows `id`
/// (through any chain).
pub fn cannot_follow(scene: &Scene, id: ThingId, other: ThingId) -> Option<&'static str> {
    if id == other {
        return Some(FOLLOWS_ITSELF);
    }
    let mut seen = BTreeSet::new();
    let mut todo = vec![other];
    while let Some(t) = todo.pop() {
        if t == id {
            return Some(WOULD_LOOP);
        }
        if seen.insert(t) {
            todo.extend(follows(scene, t));
        }
    }
    None
}

/// Where thing `id` shows at `time` (its pose), or `None` when it isn't a Light thing on the table.
pub fn shown_at(scene: &Scene, resolved: &Resolved, id: ThingId, time: f32) -> Option<PosePx> {
    Poser::new(scene, resolved).at(time).poses.get(&id).copied()
}

/// The thing `to` names, when it is one.
fn thing_of(around: Around) -> Target {
    match around {
        Around::Thing(t) => Target::Thing(t),
        Around::Point(_) => Target::Anything,
    }
}

fn set_layered(scene: &mut Scene, id: ThingId, layer: LayerId, key: &str, v: Value) {
    if let Some(card) = scene.things.get_mut(&id).and_then(|t| t.slots.get_mut(&SlotId::Moves)) {
        card.params.set(&layered_key(layer, key), v);
    }
}

fn layered(scene: &Scene, id: ThingId, layer: LayerId, key: &str) -> Option<Value> {
    scene.things.get(&id)?.slots.get(&SlotId::Moves)?.params.get(&layered_key(layer, key)).cloned()
}

/// Sets the setting at `a` to `v`, or keys it at `time` when it is keyed (as the inspector does).
fn set_or_key(scene: &mut Scene, reg: &Registry, a: &Address, v: Value, time: f32) -> bool {
    if scene.keyed(a) { scene.set_key(reg, a, f64::from(time), v).is_ok() } else { scene.set_at(reg, a, v).is_ok() }
}

/// Starts `id` orbiting round `around` from where it shows at `time`, so nothing jumps: the Radius and Start angle
/// come from its place then.
pub fn orbit(scene: &mut Scene, reg: &Registry, id: ThingId, around: Around, time: f32) -> Result<LayerId, String> {
    if let Around::Thing(other) = around
        && let Some(why) = cannot_follow(scene, id, other)
    {
        return Err(why.into());
    }
    let before = shown_at(scene, &resolve(scene, reg), id, time);
    let layer = add_move(scene, reg, id, moves::ORBIT)?;
    set_layered(scene, id, layer, moves::THING_KEY, Value::Target(thing_of(around)));
    if let Around::Point(p) = around {
        set_layered(scene, id, layer, "centre", Value::Vec2(p.to_array()));
    }
    if let Some(before) = before {
        place_at(scene, reg, id, time, before.pos);
    }
    Ok(layer)
}

/// Sets `id` aiming at `around`, keeping the turn it shows at `time` (the Extra turn makes up the difference).
pub fn aim(scene: &mut Scene, reg: &Registry, id: ThingId, around: Around, time: f32) -> Result<LayerId, String> {
    if let Around::Thing(other) = around
        && let Some(why) = cannot_follow(scene, id, other)
    {
        return Err(why.into());
    }
    let before = shown_at(scene, &resolve(scene, reg), id, time);
    let layer = add_move(scene, reg, id, moves::AIM)?;
    set_layered(scene, id, layer, moves::THING_KEY, Value::Target(thing_of(around)));
    if let Around::Point(p) = around {
        set_layered(scene, id, layer, "point", Value::Vec2(p.to_array()));
    }
    if let (Some(before), Some(after)) = (before, shown_at(scene, &resolve(scene, reg), id, time)) {
        let extra = wrap_degrees((before.turn - after.turn).to_degrees());
        set_layered(scene, id, layer, "extra", Value::Number(f64::from(extra)));
    }
    Ok(layer)
}

/// Sets `id` riding on `carrier`, keeping where it shows at `time`.
pub fn ride(scene: &mut Scene, reg: &Registry, id: ThingId, carrier: ThingId, time: f32) -> Result<LayerId, String> {
    if let Some(why) = cannot_follow(scene, id, carrier) {
        return Err(why.into());
    }
    let before = shown_at(scene, &resolve(scene, reg), id, time);
    let layer = add_move(scene, reg, id, moves::RIDE)?;
    set_layered(scene, id, layer, moves::THING_KEY, Value::Target(Target::Thing(carrier)));
    if let Some(before) = before {
        place_at(scene, reg, id, time, before.pos);
        turn_to(scene, reg, id, time, before.turn);
    }
    Ok(layer)
}

/// `d` degrees brought into -180..180.
fn wrap_degrees(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// The thing's name without a number at the end ("Prism 3" → "Prism").
fn base_name(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((base, n)) if !base.is_empty() && n.parse::<u64>().is_ok() => base,
        _ => name,
    }
}

/// A full copy of `id` (its cards, keys and moves, and anything inside it) right after it, named the next free
/// "<name> N", unlocked. `None` when it can't be copied.
fn copy_of(scene: &mut Scene, reg: &Registry, id: ThingId, after: ThingId, name: &str) -> Option<ThingId> {
    let clip = scene.copy_things(reg, &[id])?;
    let parent = scene.things.get(&id)?.parent.unwrap_or(ThingId::ROOT);
    let pasted = scene.paste_things(reg, &clip, parent, Some(after)).ok()?;
    let copy = *pasted.tops.first()?;
    let name = scene.free_name(name);
    let thing = scene.things.get_mut(&copy)?;
    thing.name = name;
    thing.locked = false;
    Some(copy)
}

/// Copy around (decision 18): a Rig named "Wheel" at `centre`, just before `id` in the list, and `id` as the first of
/// `count` things evenly round the centre at its distance, each a full copy turned by its share of the turn, each
/// riding on the Rig. Returns the Rig.
pub fn copy_around(
    scene: &mut Scene,
    reg: &Registry,
    id: ThingId,
    centre: Vec2,
    count: usize,
) -> Result<ThingId, String> {
    if count < 2 {
        return Err(AROUND_TOO_FEW.into());
    }
    let count = count.min(MOST_AROUND);
    let thing = scene.things.get(&id).ok_or("That thing is gone.")?;
    if !on_table(&thing.kind) || thing.kind == RIG {
        return Err("Copy around works on a light, a piece or smoke.".into());
    }
    let parent = thing.parent.unwrap_or(ThingId::ROOT);
    let (place, turn) = (thing.transform.position, thing.transform.rotation);
    let base = base_name(&thing.name).to_owned();
    let rig = crate::add_thing(scene, reg, RIG, parent).map_err(|e| e.to_string())?;
    let name = scene.free_name("Wheel");
    let r = scene.things.get_mut(&rig).expect("just added");
    r.name = name;
    r.transform.position = centre;
    scene.move_before(rig, id).map_err(|e| e.to_string())?;
    let mut all = vec![id];
    let mut last = id;
    for k in 1..count {
        let Some(copy) = copy_of(scene, reg, id, last, &base) else { break };
        let share = std::f32::consts::TAU * k as f32 / count as f32;
        let t = scene.things.get_mut(&copy).expect("just pasted");
        t.transform.position = centre + rot(place - centre, share);
        t.transform.rotation = turn + share;
        all.push(copy);
        last = copy;
    }
    for t in all {
        let layer = add_move(scene, reg, t, moves::RIDE)?;
        set_layered(scene, t, layer, moves::THING_KEY, Value::Target(Target::Thing(rig)));
    }
    Ok(rig)
}

/// `p` reflected across the line through `a` along the unit direction `u`.
fn reflect_point(p: Vec2, a: Vec2, u: Vec2) -> Vec2 {
    a + reflect_dir(p - a, u)
}

/// The direction `v` reflected across a line along the unit direction `u`.
fn reflect_dir(v: Vec2, u: Vec2) -> Vec2 {
    2.0 * v.dot(u) * u - v
}

/// Mirror copy (decision 19): for each of `ids`, a copy reflected across the line from `a` to `b`, named "<name>
/// mirrored". Returns the copies.
pub fn mirror_copy(
    scene: &mut Scene,
    reg: &Registry,
    ids: &[ThingId],
    a: Vec2,
    b: Vec2,
) -> Result<Vec<ThingId>, String> {
    if a.distance(b) < SHORTEST_MIRROR {
        return Err("Draw a longer mirror line.".into());
    }
    let u = (b - a).normalize();
    let alpha = u.y.det_atan2(u.x);
    let mut out = Vec::new();
    for &id in ids {
        let Some(thing) = scene.things.get(&id).filter(|t| on_table(&t.kind)) else { continue };
        let name = format!("{} mirrored", thing.name);
        let Some(copy) = copy_of(scene, reg, id, id, &name) else { continue };
        let t = scene.things.get_mut(&copy).expect("just pasted");
        t.transform.position = reflect_point(t.transform.position, a, u);
        t.transform.rotation = 2.0 * alpha - t.transform.rotation;
        if let Some(shape) = t.slots.get_mut(&SlotId::Form).filter(|s| s.kind == SHAPE) {
            let flip = matches!(shape.params.get("flip"), Some(Value::Bool(true)));
            shape.params.set("flip", Value::Bool(!flip));
        }
        if let Some(card) = t.slots.get_mut(&SlotId::Moves) {
            if let Some(Value::Vec2(s)) = card.params.get("shift").cloned() {
                card.params.set("shift", Value::Vec2(reflect_dir(Vec2::from(s), u).to_array()));
            }
            if let Some(turn) = card.params.get("turn").and_then(num) {
                card.params.set("turn", Value::Number(-turn));
            }
            let layers: Vec<(LayerId, String)> = card.layers.iter().map(|l| (l.id, l.kind.to_string())).collect();
            for (layer, kind) in layers {
                let key = |k: &str| layered_key(layer, k);
                let point = |card: &mut bpe_core::Slot, k: &str| {
                    if let Some(Value::Vec2(p)) = card.params.get(&key(k)).cloned() {
                        card.params.set(&key(k), Value::Vec2(reflect_point(Vec2::from(p), a, u).to_array()));
                    }
                };
                let negate = |card: &mut bpe_core::Slot, k: &str| {
                    if let Some(v) = card.params.get(&key(k)).and_then(num) {
                        card.params.set(&key(k), Value::Number(-v));
                    }
                };
                let other_way = |card: &mut bpe_core::Slot| {
                    let now = match card.params.get(&key("direction")) {
                        Some(Value::Choice(c)) if c == "anticlockwise" => Direction::Anticlockwise,
                        _ => Direction::Clockwise,
                    };
                    let choice = match now.other() {
                        Direction::Clockwise => "clockwise",
                        Direction::Anticlockwise => "anticlockwise",
                    };
                    card.params.set(&key("direction"), Value::Choice(choice.into()));
                };
                match kind.as_str() {
                    moves::SPIN => other_way(card),
                    moves::ORBIT => {
                        other_way(card);
                        point(card, "centre");
                        let start = card.params.get(&key("start")).and_then(num).unwrap_or(0.0);
                        let mirrored = 2.0 * f64::from(alpha.to_degrees()) - start;
                        card.params.set(&key("start"), Value::Number(f64::from(wrap_degrees(mirrored as f32))));
                    }
                    moves::SWING => {
                        point(card, "pivot");
                        negate(card, "angle");
                    }
                    moves::AIM => {
                        point(card, "point");
                        negate(card, "extra");
                    }
                    moves::SLIDE => {
                        if let Some(Value::Points(path)) = card.params.get(&key("path")).cloned() {
                            let mirrored = path
                                .iter()
                                .map(|&p| reflect_dir(Vec2::from(p), u).to_array())
                                .collect::<Vec<[f32; 2]>>();
                            card.params.set(&key("path"), Value::Points(mirrored));
                        }
                    }
                    _ => {}
                }
            }
        }
        out.push(copy);
    }
    Ok(out)
}

/// Copy in a row (decision 20): `count` − 1 copies of `ids` at `k × step`. Returns the copies.
pub fn copy_row(scene: &mut Scene, reg: &Registry, ids: &[ThingId], step: Vec2, count: usize) -> Vec<ThingId> {
    let places: Vec<Vec2> = (1..count.min(MOST_AROUND)).map(|k| step * k as f32).collect();
    copies_at(scene, reg, ids, &places)
}

/// Copy in a grid (decision 20): copies of `ids` at `i × across + j × down` for `columns` × `rows` places, the picked
/// things the top left. Returns the copies.
pub fn copy_grid(
    scene: &mut Scene,
    reg: &Registry,
    ids: &[ThingId],
    across: Vec2,
    down: Vec2,
    columns: usize,
    rows: usize,
) -> Vec<ThingId> {
    let mut places = Vec::new();
    for j in 0..rows.clamp(1, 16) {
        for i in 0..columns.clamp(1, 16) {
            if i + j > 0 {
                places.push(across * i as f32 + down * j as f32);
            }
        }
    }
    copies_at(scene, reg, ids, &places)
}

fn copies_at(scene: &mut Scene, reg: &Registry, ids: &[ThingId], offsets: &[Vec2]) -> Vec<ThingId> {
    let mut out = Vec::new();
    for &id in ids {
        let Some(thing) = scene.things.get(&id).filter(|t| on_table(&t.kind)) else { continue };
        let base = base_name(&thing.name).to_owned();
        let mut last = id;
        for &offset in offsets {
            let Some(copy) = copy_of(scene, reg, id, last, &base) else { continue };
            scene.things.get_mut(&copy).expect("just pasted").transform.position += offset;
            out.push(copy);
            last = copy;
        }
    }
    out
}

/// The things riding on `rig` with no Orbit, Swing or Slide of their own, in the scene's order.
pub fn riders(scene: &Scene, rig: ThingId) -> Vec<ThingId> {
    scene
        .order
        .iter()
        .copied()
        .filter(|&id| {
            let Some(card) = scene.things.get(&id).and_then(|t| t.slots.get(&SlotId::Moves)) else { return false };
            let rides = card.layers.iter().any(|l| {
                &*l.kind == moves::RIDE
                    && card.params.get(&layered_key(l.id, moves::THING_KEY)) == Some(&Value::Target(Target::Thing(rig)))
            });
            let own_place = card.layers.iter().any(|l| matches!(&*l.kind, moves::ORBIT | moves::SWING | moves::SLIDE));
            rides && !own_place
        })
        .collect()
}

/// Re-space (decision 21): lays the Rig's riders evenly round its place at their mean distance, in the order they go
/// round, the first staying where it is, each turned by how far it moved round. False when fewer than two ride on it.
pub fn respace(scene: &mut Scene, rig: ThingId) -> bool {
    let Some(centre) = scene.things.get(&rig).map(|t| t.transform.position) else { return false };
    let riders = riders(scene, rig);
    if riders.len() < 2 {
        return false;
    }
    let angle = |p: Vec2| (p - centre).y.det_atan2((p - centre).x);
    let places: Vec<(ThingId, Vec2)> = riders.iter().map(|&id| (id, scene.things[&id].transform.position)).collect();
    let mean = places.iter().map(|(_, p)| p.distance(centre)).sum::<f32>() / places.len() as f32;
    let first = angle(places[0].1);
    let tau = std::f32::consts::TAU;
    let mut round: Vec<(f32, ThingId, Vec2)> =
        places.iter().map(|&(id, p)| ((angle(p) - first).rem_euclid(tau), id, p)).collect();
    round.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = round.len() as f32;
    for (k, (was, id, _)) in round.into_iter().enumerate() {
        let now = tau * k as f32 / n;
        let a = first + now;
        let (s, c) = a.det_sin_cos();
        let t = scene.things.get_mut(&id).expect("listed");
        t.transform.position = centre + Vec2::new(c, s) * mean;
        t.transform.rotation += now - was;
    }
    true
}

/// The last move in `id`'s list that sets its place outright (Orbit or Swing), with its kind.
fn placing_move(scene: &Scene, id: ThingId) -> Option<(LayerId, String)> {
    let card = scene.things.get(&id)?.slots.get(&SlotId::Moves)?;
    card.layers
        .iter()
        .rev()
        .find(|l| matches!(&*l.kind, moves::ORBIT | moves::SWING))
        .map(|l| (l.id, l.kind.to_string()))
}

/// Placing a moving thing (decision 22): changes the setting that holds where `id` shows so it shows at `want` at
/// `time`. An Orbit round a point moves its Centre, one round a thing its Radius and Start angle; a Swing moves its
/// Pivot; otherwise its place (or Shift when Shift is keyed: a key at `time`), through whatever it rides on. False
/// when it isn't on the table.
pub fn place_at(scene: &mut Scene, reg: &Registry, id: ThingId, time: f32, want: Vec2) -> bool {
    let resolved = resolve(scene, reg);
    let Some(now) = shown_at(scene, &resolved, id, time) else { return false };
    let delta = want - now.pos;
    if delta.length_squared() < 1e-8 {
        return true;
    }
    if let Some((layer, kind)) = placing_move(scene, id) {
        let follows_thing =
            matches!(layered(scene, id, layer, moves::THING_KEY), Some(Value::Target(Target::Thing(_))));
        match kind.as_str() {
            moves::ORBIT if follows_thing => {
                // Round a thing: Radius and Start from where `want` is round the thing's place now.
                let poser = Poser::new(scene, &resolved);
                let posed = poser.at(time);
                let Some(Value::Target(Target::Thing(other))) = layered(scene, id, layer, moves::THING_KEY) else {
                    return false;
                };
                let Some(centre) = posed.poses.get(&other).map(|p| p.pos) else { return false };
                let oval = layered(scene, id, layer, "oval").and_then(|v| num(&v)).unwrap_or(1.0).max(0.01) as f32;
                let d = want - centre;
                let (x, y) = (d.x, d.y / oval);
                let radius = x.hypot(y).max(1.0);
                let at = y.det_atan2(x);
                // How far it has gone round by `time`: its angle now less its Start.
                let start = layered(scene, id, layer, "start").and_then(|v| num(&v)).unwrap_or(0.0) as f32;
                let dn = now.pos - centre;
                let was = (dn.y / oval).det_atan2(dn.x);
                let swept = was - start.to_radians();
                let start = wrap_degrees((at - swept).to_degrees());
                let addr = |k: &str| Address::on(id, SlotId::Moves, &layered_key(layer, k));
                set_or_key(scene, reg, &addr("radius"), Value::Number(f64::from(radius)), time);
                set_or_key(scene, reg, &addr("start"), Value::Number(f64::from(start)), time);
            }
            _ => {
                let key = if kind == moves::ORBIT { "centre" } else { "pivot" };
                let addr = Address::on(id, SlotId::Moves, &layered_key(layer, key));
                let was = scene
                    .value_at_time(reg, &addr, f64::from(time))
                    .and_then(|v| if let Value::Vec2(p) = v { Some(Vec2::from(p)) } else { None })
                    .unwrap_or(Vec2::ZERO);
                set_or_key(scene, reg, &addr, Value::Vec2((was + delta).to_array()), time);
            }
        }
        return true;
    }
    // Otherwise the resting place (or Shift), worked back through whatever turns or sizes it on the way: what it
    // shows at is a straight-line map of its resting place, so two small tries give the map and one step lands it.
    let shown = |scene: &Scene, offset: Vec2| -> Option<Vec2> {
        let mut s = scene.clone();
        s.things.get_mut(&id)?.transform.position += offset;
        shown_at(&s, &resolved, id, time).map(|p| p.pos)
    };
    let (Some(ex), Some(ey)) = (shown(scene, Vec2::X), shown(scene, Vec2::Y)) else { return false };
    let (cx, cy) = (ex - now.pos, ey - now.pos);
    let det = cx.x * cy.y - cy.x * cx.y;
    let step = if det.abs() > 1e-6 {
        Vec2::new((delta.x * cy.y - cy.x * delta.y) / det, (cx.x * delta.y - delta.x * cx.y) / det)
    } else {
        delta
    };
    let shift = Address::on(id, SlotId::Moves, "shift");
    if scene.keyed(&shift) {
        let was = scene
            .value_at_time(reg, &shift, f64::from(time))
            .and_then(|v| if let Value::Vec2(p) = v { Some(Vec2::from(p)) } else { None })
            .unwrap_or(Vec2::ZERO);
        set_or_key(scene, reg, &shift, Value::Vec2((was + step).to_array()), time);
    } else if let Some(t) = scene.things.get_mut(&id) {
        t.transform.position += step;
    }
    true
}

/// Turns `id` so it shows turned `want` (radians, clockwise) at `time`: its Turn when Turn is keyed (a key at
/// `time`), else its resting turn. False when it isn't on the table.
pub fn turn_to(scene: &mut Scene, reg: &Registry, id: ThingId, time: f32, want: f32) -> bool {
    let resolved = resolve(scene, reg);
    let Some(now) = shown_at(scene, &resolved, id, time) else { return false };
    let delta = want - now.turn;
    let turn = Address::on(id, SlotId::Moves, "turn");
    if scene.keyed(&turn) {
        let was = scene.value_at_time(reg, &turn, f64::from(time)).and_then(|v| num(&v)).unwrap_or(0.0) as f32;
        set_or_key(scene, reg, &turn, Value::Number(f64::from(was + delta.to_degrees())), time)
    } else if let Some(t) = scene.things.get_mut(&id) {
        t.transform.rotation += delta;
        true
    } else {
        false
    }
}

/// Whether `id` Aims (so its turn is the aim's and the turn dot is hidden).
pub fn aims(scene: &Scene, id: ThingId) -> bool {
    scene
        .things
        .get(&id)
        .and_then(|t| t.slots.get(&SlotId::Moves))
        .is_some_and(|c| c.layers.iter().any(|l| &*l.kind == moves::AIM))
}

#[cfg(test)]
mod tests;
