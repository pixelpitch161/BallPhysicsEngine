//! The course's Pieces and Walls as the water sees them (Water mode part 3): each one's Shape or
//! Line, its place and turn, and its Material's Wetting, laid over the carved rock in the scene's
//! order ([`super::WaterSetup::field_with`]).

use bpe_core::{Scene, SlotId, ThingId, Value};
use bpe_water::parts::SCALE_RANGE;
use bpe_water::{Cup, DrivenSettings, Joint as Held, MoverShape, Part, Pose, Solid, Tip};
use glam::Vec2;

use bpe_core::maths::Maths;

use super::Keyed;
use crate::modules::water::pieces::{corners, outlines, placed};
use crate::modules::water::{Joint, MaterialCard, MovesCard, MovesKind, PieceShape, WallLine};
use crate::things::water::{PIECE, WALL};

/// The lightest and the heaviest a Driven part can be next to water (its Weight).
const MOST_LIGHT: f32 = 0.01;
const MOST_HEAVY: f32 = 1000.0;
/// The most Drag and Spring the water takes (more would need smaller steps than 240 a second).
const MOST_DRAG: f32 = 20.0;
const MOST_SPRING: f32 = 10.0;
/// How far a part that tips rests leaning toward the side it tips to (degrees, part 5c decision 30).
pub const TIP_LEAN: f32 = 10.0;
/// What the stage says about a Driven part with Catches liquid on that has no room to catch it in.
pub const CATCHES_ONLY_BOWLS: &str = "Only a Bucket or a Basin catches liquid: this part lets it run off.";
/// The cells (pixels) a tipping part's body is worked out on for its pin on the stage.
const GUIDE_CELL: f32 = 4.0;

/// One Piece or Wall as the water sees it.
#[derive(Clone, Debug)]
pub struct SolidSetup {
    pub id: ThingId,
    /// [`PIECE`] or [`WALL`].
    pub kind: &'static str,
    /// Its place (pixels) and turn (radians clockwise).
    pub at: Vec2,
    pub turn: f32,
    pub(super) form: Keyed,
    pub(super) material: Keyed,
    pub(super) moves: Keyed,
}

/// What holds a Driven part, as the stage shows it (world pixels, where it starts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointGuide {
    /// The point it turns round.
    Pin(Vec2),
    /// The line it slides along: from `from` to `to`, its Travel's ends with Stops on (`ends`), else
    /// far past the course both ways.
    Slide { from: Vec2, to: Vec2, ends: bool },
}

/// How far a Slide with no Stops is drawn each way from its place (pixels).
const SLIDE_REACH: f32 = 20_000.0;

/// What a solid thing is: a Piece's Shape or a Wall's Line.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Piece(PieceShape),
    Wall(WallLine),
}

impl SolidSetup {
    /// Piece or Wall `id` of `scene`, with its cards as resolved (missing cards are the defaults).
    pub fn of(scene: &Scene, resolved: &bpe_core::Resolved, id: ThingId) -> Option<SolidSetup> {
        let thing = scene.things.get(&id)?;
        let kind = match thing.kind.as_str() {
            PIECE => PIECE,
            WALL => WALL,
            _ => return None,
        };
        let card = |slot| Keyed::of(scene, resolved, id, slot).unwrap_or_default();
        Some(SolidSetup {
            id,
            kind,
            at: thing.transform.position,
            turn: thing.transform.rotation,
            form: card(SlotId::Form),
            material: card(SlotId::Material),
            moves: card(SlotId::Moves),
        })
    }

    /// Its Shape or Line at the start.
    pub fn form(&self) -> Form {
        if self.kind == PIECE { Form::Piece(self.form.card(0.0)) } else { Form::Wall(self.form.card(0.0)) }
    }

    /// Its Material's Wetting.
    pub fn wetting(&self) -> f32 {
        self.material.card::<MaterialCard>(0.0).wetting
    }

    /// Its Material at `time` seconds.
    pub fn material_at(&self, time: f64) -> MaterialCard {
        self.material.card(time)
    }

    /// How its Moves card says it moves.
    pub fn motion(&self) -> MovesKind {
        self.moves.card::<MovesCard>(0.0).moves
    }

    /// Whether it cuts the course (its Shape's or Line's Cuts).
    pub fn cuts(&self) -> bool {
        match self.form() {
            Form::Piece(shape) => shape.cuts,
            Form::Wall(line) => line.cuts,
        }
    }

    /// Where a Keyframed part is at water time `time` (seconds): its place plus its Position, its
    /// turn plus its Turn, and its Scale (decision 5 of the part 5 plan). Any other part is at its
    /// place (a Driven one starts there, a tipping one leaning at its rest; the water moves it from
    /// there).
    pub fn pose_at(&self, time: f64) -> Pose {
        if self.motion() != MovesKind::Keyframed {
            return Pose::new(self.place(), self.turn() + self.rest_lean(), 1.0);
        }
        let c: MovesCard = self.moves.card(time);
        let offset = if c.offset.is_finite() { c.offset } else { Vec2::ZERO };
        let turn = if c.turn.is_finite() { c.turn.to_radians() } else { 0.0 };
        Pose::new(self.place() + offset, self.turn() + turn, c.scale).sane()
    }

    /// What it is as a moving part, in its own frame (its place at the middle, not turned, Scale 1):
    /// a Piece's walls or its filled shape, a Wall's line, its Cuts left out (a moving part never cuts).
    /// `None` when it has nothing to it.
    pub fn moving_part(&self) -> Option<Vec<Solid>> {
        let solids = match self.form() {
            Form::Piece(shape) => shape.parts(),
            Form::Wall(line) => line.solid().into_iter().collect(),
        };
        let solids: Vec<Solid> = solids.into_iter().filter(Solid::is_sound).collect();
        (!solids.is_empty()).then_some(solids)
    }

    /// The smallest Scale its Moves card takes, its base value's and every key's, at most 1 (a part
    /// keyed small has its thin walls taken as thicker in its own frame, so they stay thick enough).
    pub fn least_scale(&self) -> f32 {
        if self.motion() != MovesKind::Keyframed {
            return 1.0;
        }
        let base = self.moves.card::<MovesCard>(0.0).scale;
        let keys = self.moves.tracks.iter().filter(|(k, _)| k == "scale").flat_map(|(_, t)| &t.keys);
        let keyed = keys.filter_map(|k| match k.value {
            Value::Number(v) => Some(v as f32),
            _ => None,
        });
        std::iter::once(base).chain(keyed).filter(|v| v.is_finite()).fold(1.0f32, f32::min).clamp(SCALE_RANGE.0, 1.0)
    }

    /// The room it catches liquid in (part 5c): a Driven Bucket's or Basin's with Catches liquid on,
    /// in its own frame. `None` for any other part.
    pub fn cup(&self) -> Option<Cup> {
        let c: MovesCard = self.moves.card(0.0);
        if self.motion() != MovesKind::Driven || !c.catches {
            return None;
        }
        match self.form() {
            Form::Piece(shape) => Cup::new(shape.room()?),
            Form::Wall(_) => None,
        }
    }

    /// Whether it is Driven on a Pin with Catches liquid on and room to catch it: it tips.
    fn tips(&self) -> bool {
        self.moves.card::<MovesCard>(0.0).joint == Joint::Pin && self.cup().is_some()
    }

    /// Which way a tipping part tips: 1 to the right, -1 to the left (Flipped).
    fn tip_way(&self) -> f32 {
        match self.form() {
            Form::Piece(shape) if shape.flip => -1.0,
            _ => 1.0,
        }
    }

    /// How far it leans from its turn as it rests (radians): [`TIP_LEAN`] toward the side a tipping
    /// part tips to; nothing for any other part.
    fn rest_lean(&self) -> f32 {
        if self.tips() { self.tip_way() * TIP_LEAN.to_radians() } else { 0.0 }
    }

    /// How the water drives it, when its Moves card says Driven (part 5b): its Joint (a Pin at its
    /// Pin at), Weight, Drag and Spring, its Stops (a Pin's in radians from its start turn, a
    /// Slide's Travel in pixels) and its Motor strength, each kept to what the water can take. With
    /// Catches liquid on (part 5c), its cup; and on a Pin, how it tips: it rests leaning
    /// [`TIP_LEAN`] (where it starts), stops there and at its Tips to, and turns round the point
    /// where `liquid` (the first liquid's Weight) tips it Tips when full.
    pub fn driven(&self, liquid: f32) -> DrivenSettings {
        let c: MovesCard = self.moves.card(0.0);
        let or = |v: f32, d: f32| if v.is_finite() { v } else { d };
        let joint = match c.joint {
            Joint::Free => Held::Free,
            Joint::Pin => Held::Pin(if c.pin_at.is_finite() { c.pin_at } else { Vec2::ZERO }),
            Joint::Slide => Held::Slide,
        };
        let pair = |a: f32, b: f32| (a.min(b), a.max(b));
        let stops = match c.joint {
            _ if !c.stops => None,
            Joint::Free => None,
            Joint::Pin => Some(pair(or(c.stop_low, 0.0).to_radians(), or(c.stop_high, 0.0).to_radians())),
            Joint::Slide => Some(pair(or(c.travel_from, 0.0), or(c.travel_to, 0.0))),
        };
        let settings = DrivenSettings {
            joint,
            weight: or(c.weight, 1.0).clamp(MOST_LIGHT, MOST_HEAVY),
            drag: or(c.drag, 0.0).clamp(0.0, MOST_DRAG),
            spring: or(c.spring, 0.0).clamp(0.0, MOST_SPRING),
            stops,
            motor_strength: or(c.motor_strength, 0.0).clamp(0.0, 1.0),
            cup: self.cup(),
            tip: None,
        };
        if !self.tips() {
            return settings;
        }
        // (Its stops from its rest, where it starts: there, and on to its Tips to from upright.)
        let way = self.tip_way();
        let lean = TIP_LEAN.to_radians();
        let far = or(c.tips_to, 120.0).clamp(TIP_LEAN + 10.0, 180.0).to_radians();
        let liquid = if liquid.is_finite() && liquid > 0.0 { liquid } else { 1.0 };
        let when = or(c.tips_when, 0.8).clamp(0.0, 1.0);
        DrivenSettings {
            stops: Some(pair(0.0, way * (far - lean))),
            tip: Some(Tip { when, lean: self.turn() + way * lean, liquid }),
            ..settings
        }
    }

    /// Where a tipping part turns round (its own frame), as the water works it out for its body on
    /// `cell`-pixel cells with `liquid` in it ([`bpe_water::tipping_pin`]); `None` for any other part.
    pub fn tip_pin(&self, cell: f32, liquid: f32) -> Option<Vec2> {
        let d = self.driven(liquid);
        let (Some(cup), Some(tip)) = (d.cup, d.tip) else { return None };
        let least = bpe_water::drops::LEAST_WALL * cell;
        let shape = MoverShape::of(&self.moving_part()?, cell, least, Vec2::ZERO)?;
        let body = bpe_water::parts::Body::of(&shape);
        let pin = bpe_water::tipping_pin(&body, d.weight, &cup, tip.when, tip.liquid, tip.lean);
        pin.is_finite().then_some(pin)
    }

    /// Where its Pin or Slide is, when it is Driven by one (a tipping part's pin where it tips with
    /// `liquid` in it, the first liquid's Weight).
    pub fn joint_guide(&self, liquid: f32) -> Option<JointGuide> {
        if self.motion() != MovesKind::Driven {
            return None;
        }
        let d = self.driven(liquid);
        if let Some(pin) = self.tip_pin(GUIDE_CELL, liquid) {
            return Some(JointGuide::Pin(self.pose_at(0.0).to_world(pin)));
        }
        match d.joint {
            Held::Free => None,
            Held::Pin(at) => Some(JointGuide::Pin(self.to_world(at))),
            Held::Slide => {
                let (lo, hi) = d.stops.unwrap_or((-SLIDE_REACH, SLIDE_REACH));
                let (from, to) = (self.to_world(Vec2::new(0.0, lo)), self.to_world(Vec2::new(0.0, hi)));
                Some(JointGuide::Slide { from, to, ends: d.stops.is_some() })
            }
        }
    }

    /// Its Motor's speed at water time `time` (seconds), as the water takes it: a Pin's turns a
    /// second as radians, a Slide's pixels a second; 0 for any other part.
    pub fn motor_at(&self, time: f64) -> f32 {
        if self.motion() != MovesKind::Driven {
            return 0.0;
        }
        let c: MovesCard = self.moves.card(time);
        let v = match c.joint {
            Joint::Free => 0.0,
            Joint::Pin => c.motor * std::f32::consts::TAU,
            Joint::Slide => c.motor_speed,
        };
        if v.is_finite() { v } else { 0.0 }
    }

    /// What it adds and what it cuts, in its own frame: `(solids, cut)`.
    fn own(&self) -> (Vec<Solid>, Vec<Solid>) {
        match self.form() {
            Form::Piece(shape) if shape.cuts => {
                (if shape.is_hollow() { shape.parts() } else { Vec::new() }, shape.cut())
            }
            Form::Piece(shape) => (shape.parts(), Vec::new()),
            Form::Wall(line) => {
                let solid: Vec<Solid> = line.solid().into_iter().collect();
                if line.cuts { (Vec::new(), solid) } else { (solid, Vec::new()) }
            }
        }
    }

    fn world(&self, solids: Vec<Solid>) -> Vec<Solid> {
        let (at, turn) = (self.place(), self.turn());
        solids.iter().map(|s| placed(s, at, turn)).collect()
    }

    fn place(&self) -> Vec2 {
        if self.at.is_finite() { self.at } else { Vec2::ZERO }
    }

    fn turn(&self) -> f32 {
        if self.turn.is_finite() { self.turn } else { 0.0 }
    }

    /// It as a part of the course, in world pixels (`None` when it has nothing to it).
    pub fn part(&self) -> Option<Part> {
        let (solids, cut) = self.own();
        let part = Part { solids: self.world(solids), cut: self.world(cut), wetting: self.wetting() };
        (!part.solids.is_empty() || !part.cut.is_empty()).then_some(part)
    }

    /// Its body in world pixels: what it adds, or with Cuts on what it takes away.
    fn body(&self) -> Vec<Solid> {
        let (solids, cut) = self.own();
        self.world(if solids.is_empty() { cut } else { solids.into_iter().chain(cut).collect() })
    }

    /// How far world point `p` is from its body (below 0 inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        self.body().iter().filter(|s| s.is_sound()).map(|s| s.distance(p, 0.0)).fold(f32::INFINITY, f32::min)
    }

    /// Its outlines to draw on the stage, in world pixels ([`outlines`]).
    pub fn outline(&self) -> Vec<Vec<Vec2>> {
        outlines(&self.body())
    }

    /// The same where it is at water time `time`: a Keyframed part with something to it where its
    /// keys put it then, a tipping one leaning at its rest, anything else at its place.
    pub fn outline_at(&self, time: f64) -> Vec<Vec<Vec2>> {
        match self.moving_part() {
            Some(own) if self.motion() == MovesKind::Keyframed || self.tips() => {
                let pose = self.pose_at(time);
                outlines(&own).into_iter().map(|line| line.into_iter().map(|p| pose.to_world(p)).collect()).collect()
            }
            _ => self.outline(),
        }
    }

    /// Where its Position keys put it (world pixels: its place plus each key's Position), in the
    /// keys' order.
    pub fn position_keys(&self) -> Vec<Vec2> {
        let keys = self.moves.tracks.iter().filter(|(k, _)| k == "offset").flat_map(|(_, t)| &t.keys);
        keys.filter_map(|k| match k.value {
            Value::Vec2(v) => Some(self.place() + Vec2::from(v)),
            _ => None,
        })
        .filter(|p| p.is_finite())
        .collect()
    }

    /// Where other solids and pen points snap to it (world pixels): a piece's hull's corners (a
    /// wheel's top, bottom and sides), a wall's own points.
    pub fn corners(&self) -> Vec<Vec2> {
        match self.form() {
            Form::Piece(shape) => corners(&self.world(shape.hull())),
            Form::Wall(line) => {
                line.points.iter().map(|p| Vec2::from(*p)).filter(|p| p.is_finite()).map(|p| self.to_world(p)).collect()
            }
        }
    }

    /// World point `p` in its own frame (its place at the middle, not turned).
    pub fn to_frame(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.turn().det_sin_cos();
        let d = p - self.place();
        Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c)
    }

    /// A point of its own frame in the world.
    pub fn to_world(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.turn().det_sin_cos();
        self.place() + Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
    }

    /// Its thinnest part (pixels).
    pub fn thinnest(&self) -> f32 {
        match self.form() {
            Form::Piece(shape) => shape.thinnest(),
            Form::Wall(line) => line.thinnest(),
        }
    }
}
