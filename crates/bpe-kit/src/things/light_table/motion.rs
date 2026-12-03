//! Where every Light thing is at any moment (Light mode part 4, `docs/superpowers/plans/light-mode/part4-motion-rigs.md`,
//! decisions 9 to 13): its resting place and turn, its Moves card's Shift, Turn and Size (keyed or not), then each of
//! its moves from the top of the list down. Everything is worked out from the time alone, nothing is remembered between
//! moments, so the light engine can pose the table at any moment inside a frame and export can draw frames in any order.
//!
//! Units are the screen's: pixels of the 1080 x 1920 screen with y down, turns in radians clockwise, as a thing's place
//! and turn are. `setup` turns these into the engine's metres.

use std::collections::{BTreeMap, BTreeSet};

use bpe_core::maths::Maths;
use bpe_core::{
    Address, Animation, Inputs, LayerId, Resolved, Scene, Settings, SlotId, Target, ThingId, Value, layered_key,
};
use glam::Vec2;

use super::PX_PER_M;
use crate::modules::light_table::moves::{
    self, AimMove, BreatheMove, BreatheWay, Ends, GearMove, JiggleMove, MovesCard, OrbitMove, RideMove, RippleEdge,
    RippleMove, SlideMove, SpinMove, SwingMove, WobbleMove,
};

/// Said of a thing whose move follows something that follows it back: that move is left out.
pub const FOLLOWS_IN_A_LOOP: &str =
    "This thing follows something that follows it back, so one of its moves is left out. Take one of those moves off.";

/// The pull of gravity on a pendulum, in m/s².
const GRAVITY: f64 = 9.81;
/// Simpson steps on each piece of a keyed or ramped rate's integral.
const SIMPSON_STEPS: usize = 16;
/// Steps a span of a curved slide's path is drawn with.
const CURVE_STEPS: usize = 16;

/// Where a thing is: its place (px, y down), its turn (radians, clockwise) and its size (×).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosePx {
    pub pos: Vec2,
    pub turn: f32,
    pub size: f32,
}

impl PosePx {
    pub const REST: PosePx = PosePx { pos: Vec2::ZERO, turn: 0.0, size: 1.0 };

    /// A point in the thing's own frame (px, unturned) placed on the screen.
    pub fn place(&self, local: Vec2) -> Vec2 {
        self.pos + rot(local, self.turn) * self.size
    }
}

/// `v` turned by `angle` radians, clockwise on the screen.
pub fn rot(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.det_sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// One set of travelling waves on an outline, at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub height: f32,
    pub length: f32,
    /// How far the waves have travelled since the start (px).
    pub travelled: f32,
}

/// A change to a thing's outline at a moment (Ripple, Jiggle, Breathe along a direction), in px in its own frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Deform {
    Ripple {
        edge: RippleEdge,
        waves: Vec<Wave>,
    },
    /// `cycles`: how many jiggles have gone by.
    Jiggle {
        much: f32,
        lobes: u32,
        cycles: f32,
    },
    /// Stretched by `factor` along `direction` (radians, clockwise from across, in its own unturned frame).
    Stretch {
        direction: f32,
        factor: f32,
    },
}

/// Every Light thing posed at one moment.
#[derive(Clone, Debug, Default)]
pub struct Posed {
    /// The scene's settings at that moment (keys applied).
    pub resolved: Resolved,
    pub poses: BTreeMap<ThingId, PosePx>,
    /// Each thing's outline changes, top of its list first.
    pub deforms: BTreeMap<ThingId, Vec<Deform>>,
    /// Things with a move left out, and why.
    pub notes: Vec<(ThingId, &'static str)>,
}

/// Poses a scene at any moment.
pub struct Poser<'a> {
    pub scene: &'a Scene,
    base: &'a Resolved,
    anim: Animation,
    /// The video's length (s): when slowing down ends.
    pub length: f32,
}

/// A Light thing's moves and the settings it rests with, as read at one moment.
struct Mover {
    rest: PosePx,
    card: MovesCard,
    /// Its shown moves, top of the list first.
    moves: Vec<(LayerId, String, bpe_core::Params)>,
}

/// The working state of one [`Poser::at`].
struct Walk {
    poses: BTreeMap<ThingId, PosePx>,
    deforms: BTreeMap<ThingId, Vec<Deform>>,
    visiting: BTreeSet<ThingId>,
    notes: Vec<(ThingId, &'static str)>,
}

impl<'a> Poser<'a> {
    /// A poser for `scene`, resolved (without keys) as `base`.
    pub fn new(scene: &'a Scene, base: &'a Resolved) -> Self {
        let length = base
            .things
            .get(&ThingId::ROOT)
            .and_then(|r| r.params.get("duration"))
            .and_then(num)
            .map_or(10.0, |d| d as f32)
            .max(0.001);
        Poser { scene, base, anim: Animation::new(scene, base), length }
    }

    /// The scene's settings at `t` (its keys applied).
    pub fn resolved_at(&self, t: f32) -> Resolved {
        let mut r = self.base.clone();
        self.anim.apply(&mut r, f64::from(t), &Inputs::default());
        r
    }

    /// Every Light thing posed at `t` seconds.
    pub fn at(&self, t: f32) -> Posed {
        let resolved = self.resolved_at(t);
        let mut walk =
            Walk { poses: BTreeMap::new(), deforms: BTreeMap::new(), visiting: BTreeSet::new(), notes: Vec::new() };
        for &id in &self.scene.order {
            if resolved.things.get(&id).is_some_and(|r| super::on_table(&r.kind)) {
                self.pose(id, t, &resolved, &mut walk);
            }
        }
        Posed { resolved, poses: walk.poses, deforms: walk.deforms, notes: walk.notes }
    }

    /// Thing `id`'s resting pose: its place and turn, size 1.
    pub fn rest(&self, id: ThingId) -> Option<PosePx> {
        let t = self.scene.things.get(&id)?;
        Some(PosePx { pos: t.transform.position, turn: t.transform.rotation, size: 1.0 })
    }

    fn mover(&self, id: ThingId, resolved: &Resolved) -> Option<Mover> {
        let r = resolved.things.get(&id)?;
        let rest = self.rest(id)?;
        let slot = r.slots.get(&SlotId::Moves).filter(|s| s.kind == moves::MOVES);
        let card = slot.map(|s| MovesCard::from_params(&s.params)).unwrap_or_default();
        let list = slot
            .map(|s| s.layers.iter().map(|l| (l.id, l.kind.to_string(), s.layer_params(l.id))).collect())
            .unwrap_or_default();
        Some(Mover { rest, card, moves: list })
    }

    /// Thing `id`'s pose at `t`, working out what it follows first. `None` when it isn't there.
    fn pose(&self, id: ThingId, t: f32, resolved: &Resolved, walk: &mut Walk) -> Option<PosePx> {
        if let Some(p) = walk.poses.get(&id) {
            return Some(*p);
        }
        let mover = self.mover(id, resolved)?;
        walk.visiting.insert(id);
        let mut pose = PosePx {
            pos: mover.rest.pos + mover.card.shift,
            turn: mover.rest.turn + mover.card.turn.to_radians(),
            size: mover.card.size.max(0.01),
        };
        let mut deforms = Vec::new();
        for (layer, kind, params) in &mover.moves {
            let layer = *layer;
            // The thing a move follows, posed first; `None` when it names nothing, or closes a loop (noted).
            let follow = |walk: &mut Walk, to: &Target| -> Option<PosePx> {
                let Target::Thing(other) = *to else { return None };
                if other == id {
                    return None;
                }
                if walk.visiting.contains(&other) {
                    if !walk.notes.contains(&(id, FOLLOWS_IN_A_LOOP)) {
                        walk.notes.push((id, FOLLOWS_IN_A_LOOP));
                    }
                    return None;
                }
                self.pose(other, t, resolved, walk)
            };
            match kind.as_str() {
                moves::SPIN => {
                    let m = SpinMove::from_params(params);
                    let ramp = Ramp { up: m.speed_up, down: m.slow_down, length: self.length };
                    let turns = self.integral(id, layer, "rate", m.rate, t, ramp) / 60.0;
                    pose.turn += m.direction.sign() * (turns * std::f64::consts::TAU) as f32;
                }
                moves::ORBIT => {
                    let m = OrbitMove::from_params(params);
                    let centre = follow(walk, &m.to).map_or(m.centre, |p| p.pos);
                    let turns = self.integral(id, layer, "rate", m.rate, t, Ramp::NONE) / 60.0;
                    let swept = m.direction.sign() * (turns * std::f64::consts::TAU) as f32;
                    let a = m.start.to_radians() + swept;
                    let (s, c) = a.det_sin_cos();
                    pose.pos = centre + Vec2::new(m.radius * c, m.radius * m.oval.max(0.01) * s);
                    if m.facing {
                        pose.turn += swept;
                    }
                }
                moves::SWING => {
                    let m = SwingMove::from_params(params);
                    let angle = swing_angle(&m, t);
                    pose.pos = m.pivot + Vec2::new(-angle.det_sin(), angle.det_cos()) * m.length.max(1.0);
                    pose.turn += angle;
                }
                moves::SLIDE => {
                    let m = SlideMove::from_params(params);
                    let travelled = self.integral(id, layer, "speed", m.speed, t, Ramp::NONE) as f32;
                    if let Some((at, way)) = slide_at(&m, travelled) {
                        pose.pos += at;
                        if m.face {
                            pose.turn += way.y.det_atan2(way.x);
                        }
                    }
                }
                moves::WOBBLE => {
                    let m = WobbleMove::from_params(params);
                    let cycles = self.integral(id, layer, "rate", m.rate, t, Ramp::NONE) as f32;
                    let w = |k: u32| wander(id, layer, k, cycles);
                    pose.pos += Vec2::new(w(0), w(1)) * m.far;
                    pose.turn += w(2) * m.turn.to_radians();
                }
                moves::RIDE => {
                    let m = RideMove::from_params(params);
                    let Target::Thing(other) = m.to else { continue };
                    if let (Some(posed), Some(rest)) = (follow(walk, &m.to), self.rest(other)) {
                        let turned = posed.turn - rest.turn;
                        pose = PosePx {
                            pos: posed.pos + rot(pose.pos - rest.pos, turned) * posed.size,
                            turn: pose.turn + turned,
                            size: pose.size * posed.size,
                        };
                    }
                }
                moves::GEAR => {
                    let m = GearMove::from_params(params);
                    let Target::Thing(other) = m.to else { continue };
                    if let (Some(posed), Some(rest)) = (follow(walk, &m.to), self.rest(other)) {
                        let ratio = m.turns / m.per.max(0.01) * if m.same { 1.0 } else { -1.0 };
                        pose.turn += ratio * (posed.turn - rest.turn);
                    }
                }
                moves::AIM => {
                    let m = AimMove::from_params(params);
                    let at = follow(walk, &m.to).map_or(m.point, |p| p.pos);
                    let d = at - pose.pos;
                    if d.length_squared() > 1e-6 {
                        pose.turn = d.y.det_atan2(d.x) + m.extra.to_radians();
                    }
                }
                moves::RIPPLE => {
                    let m = RippleMove::from_params(params);
                    let keys = ["speed", "speed2", "speed3"];
                    let waves = m
                        .sets()
                        .iter()
                        .zip(keys)
                        .filter(|((h, ..), _)| *h > 0.0)
                        .map(|(&(height, length, speed), key)| Wave {
                            height,
                            length: length.max(2.0),
                            travelled: self.integral(id, layer, key, speed, t, Ramp::NONE) as f32,
                        })
                        .collect::<Vec<_>>();
                    if !waves.is_empty() {
                        deforms.push(Deform::Ripple { edge: m.edge, waves });
                    }
                }
                moves::JIGGLE => {
                    let m = JiggleMove::from_params(params);
                    let cycles = self.integral(id, layer, "rate", m.rate, t, Ramp::NONE) as f32;
                    if m.much > 0.0 {
                        deforms.push(Deform::Jiggle { much: m.much, lobes: m.lobes.clamp(2, 8), cycles });
                    }
                }
                moves::BREATHE => {
                    let m = BreatheMove::from_params(params);
                    let cycles = self.integral(id, layer, "rate", m.rate, t, Ramp::NONE) as f32;
                    let factor = 1.0 + m.far.clamp(0.0, 99.0) / 100.0 * (cycles * std::f32::consts::TAU).det_sin();
                    match m.way {
                        BreatheWay::AllRound => pose.size *= factor,
                        BreatheWay::AlongADirection => {
                            deforms.push(Deform::Stretch { direction: m.direction.to_radians(), factor })
                        }
                    }
                }
                _ => {}
            }
        }
        walk.visiting.remove(&id);
        walk.poses.insert(id, pose);
        if !deforms.is_empty() {
            walk.deforms.insert(id, deforms);
        }
        Some(pose)
    }

    /// The integral from 0 to `t` of thing `id`'s move `layer`'s setting `key` (plain value `base`), times `ramp`:
    /// exact for a rate that isn't keyed or ramped, else Simpson's rule on each piece between the keys and the ramps'
    /// ends.
    pub fn integral(&self, id: ThingId, layer: LayerId, key: &str, base: f32, t: f32, ramp: Ramp) -> f64 {
        let a = Address::on(id, SlotId::Moves, &layered_key(layer, key));
        let track = self.scene.tracks.get(&a).filter(|tr| !tr.keys.is_empty());
        let t = f64::from(t.max(0.0));
        if track.is_none() && ramp.is_none() {
            return f64::from(base) * t;
        }
        let value = |tau: f64| -> f64 {
            let v = track.and_then(|tr| tr.value_at(tau)).and_then(|v| num(&v)).unwrap_or(f64::from(base));
            v * ramp.at(tau)
        };
        let mut cuts = vec![0.0, t];
        if let Some(tr) = track {
            cuts.extend(tr.keys.iter().map(|k| k.time));
        }
        cuts.extend(ramp.cuts());
        cuts.retain(|c| (0.0..=t).contains(c));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts.windows(2).map(|w| simpson(&value, w[0], w[1])).sum()
    }
}

/// Speeding up from the start of the video and slowing down to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    /// Seconds to reach full speed from 0 s (0: at once).
    pub up: f32,
    /// Seconds before `length` it starts slowing to a stop (0: it doesn't).
    pub down: f32,
    pub length: f32,
}

impl Ramp {
    pub const NONE: Ramp = Ramp { up: 0.0, down: 0.0, length: 0.0 };

    fn is_none(&self) -> bool {
        self.up <= 0.0 && self.down <= 0.0
    }

    /// How much of its speed it has at `tau` (0 to 1), easing smoothly in and out.
    pub fn at(&self, tau: f64) -> f64 {
        let ease = |x: f64| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let up = if self.up > 0.0 { ease(tau / f64::from(self.up)) } else { 1.0 };
        let down = if self.down > 0.0 { ease((f64::from(self.length) - tau) / f64::from(self.down)) } else { 1.0 };
        up * down
    }

    fn cuts(&self) -> Vec<f64> {
        let mut out = Vec::new();
        if self.up > 0.0 {
            out.push(f64::from(self.up));
        }
        if self.down > 0.0 {
            out.push(f64::from(self.length - self.down));
            out.push(f64::from(self.length));
        }
        out
    }
}

/// Simpson's rule for `f` from `a` to `b`.
fn simpson(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    if b <= a {
        return 0.0;
    }
    let n = SIMPSON_STEPS;
    let h = (b - a) / n as f64;
    let mut sum = f(a) + f(b);
    for i in 1..n {
        sum += f(a + h * i as f64) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    sum * h / 3.0
}

/// The arithmetic-geometric mean of `a` and `b`.
fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..32 {
        let (na, nb) = ((a + b) / 2.0, (a * b).sqrt());
        if (na - nb).abs() < 1e-15 * na {
            return na;
        }
        (a, b) = (na, nb);
    }
    a
}

/// A pendulum's time for one whole swing there and back (s): exact for any starting angle.
pub fn swing_period(m: &SwingMove) -> f64 {
    let metres = f64::from(m.length.max(1.0)) / f64::from(PX_PER_M);
    let amp = f64::from(m.angle.to_radians().abs()).min(3.1);
    std::f64::consts::TAU * (metres / GRAVITY).sqrt() / agm(1.0, (amp / 2.0).det_cos())
}

/// A pendulum's angle from hanging straight down at `t` (radians, clockwise).
pub fn swing_angle(m: &SwingMove, t: f32) -> f32 {
    let period = swing_period(m);
    let t = f64::from(t);
    let amp = f64::from(m.angle.to_radians()) * (-f64::from(m.damping.max(0.0)) * t).det_exp();
    (amp * (std::f64::consts::TAU * t / period).det_cos()) as f32
}

/// A slide's path drawn out as points (px from the thing's place): its points, or a smooth curve through them when
/// Curved, back to the first when it Loops.
pub fn slide_line(m: &SlideMove) -> Vec<Vec2> {
    let pts: Vec<Vec2> = m.path.iter().map(|&[x, y]| Vec2::new(x, y)).collect();
    if pts.len() < 2 {
        return pts;
    }
    let looped = m.ends == Ends::Loop;
    let n = pts.len();
    let at = |i: isize| -> Vec2 {
        if looped { pts[i.rem_euclid(n as isize) as usize] } else { pts[i.clamp(0, n as isize - 1) as usize] }
    };
    let spans = if looped { n } else { n - 1 };
    let mut out = vec![pts[0]];
    for i in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        if !m.curved {
            out.push(p2);
            continue;
        }
        for k in 1..=CURVE_STEPS {
            let u = k as f32 / CURVE_STEPS as f32;
            let (u2, u3) = (u * u, u * u * u);
            out.push(
                0.5 * (2.0 * p1
                    + (p2 - p0) * u
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2
                    + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u3),
            );
        }
    }
    out
}

/// How long a slide's drawn path is (px): once round when it Loops, there and back otherwise.
pub fn slide_trip(m: &SlideMove) -> f32 {
    let line = slide_line(m);
    let len: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    if m.ends == Ends::Loop { len } else { 2.0 * len }
}

/// Where a slide is after travelling `travelled` px along its path, and the way it is going.
pub fn slide_at(m: &SlideMove, travelled: f32) -> Option<(Vec2, Vec2)> {
    let line = slide_line(m);
    if line.len() < 2 {
        return line.first().map(|p| (*p, Vec2::X));
    }
    let len: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    if len <= 1e-6 {
        return Some((line[0], Vec2::X));
    }
    let (mut u, mut back) = (travelled.rem_euclid(len), false);
    if m.ends == Ends::ThereAndBack {
        let r = travelled.rem_euclid(2.0 * len);
        (u, back) = if r <= len { (r, false) } else { (2.0 * len - r, true) };
    }
    for w in line.windows(2) {
        let d = w[0].distance(w[1]);
        if u <= d || d <= 1e-9 && u <= 0.0 {
            let way = (w[1] - w[0]).normalize_or(Vec2::X);
            let at = w[0] + (w[1] - w[0]) * if d > 0.0 { u / d } else { 0.0 };
            return Some((at, if back { -way } else { way }));
        }
        u -= d;
    }
    let n = line.len();
    let way = (line[n - 1] - line[n - 2]).normalize_or(Vec2::X);
    Some((line[n - 1], if back { -way } else { way }))
}

/// A number setting's value.
pub fn num(v: &Value) -> Option<f64> {
    match *v {
        Value::Number(n) => Some(n),
        Value::Int(i) => Some(i as f64),
        _ => None,
    }
}

/// A whole number from a thing, a layer and a component, mixed so neighbours differ.
fn mix(id: ThingId, layer: LayerId, k: u32) -> u32 {
    let mut h = id.0.wrapping_mul(0x9E37_79B1) ^ layer.0.wrapping_mul(0x85EB_CA6B) ^ k.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// A smooth wandering value, about -1 to 1, after `cycles` wobbles: three sines at 1, 1.5 and 2.5 times the speed, so
/// it repeats every two wobbles.
pub fn wander(id: ThingId, layer: LayerId, k: u32, cycles: f32) -> f32 {
    let phase = |j: u32| (mix(id, layer, k * 3 + j) as f32 / u32::MAX as f32) * std::f32::consts::TAU;
    let tau = std::f32::consts::TAU * cycles;
    ((tau + phase(0)).det_sin() + 0.6 * (1.5 * tau + phase(1)).det_sin() + 0.4 * (2.5 * tau + phase(2)).det_sin()) / 1.4
}

#[cfg(test)]
mod tests;
