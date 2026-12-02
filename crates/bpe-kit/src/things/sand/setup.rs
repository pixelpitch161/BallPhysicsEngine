//! A Sand scene as the sand engine's inputs (Sand S2, `docs/superpowers/plans/sand-mode/s2-editor.md`):
//! its Sands as the engine's kinds (at the draft's factor: grains that many times bigger), its Spouts'
//! inputs each frame from their keyframes and times, its Fills, its course (Water's carved course and
//! pieces, at the sand's own cell), gravity and slow motion each frame, its look, and a fingerprint of
//! everything the physics reads ([`SandSetup::print`]). At factor 1 the setup is the final's own, so
//! the draft's sand is the final's (decision 11).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use bpe_core::maths::Maths;
use bpe_core::{Resolved, Scene, Settings, SimKind, SlotId, Target, ThingId};
use bpe_sand::numbers::{MOST_KINDS, ROUND_BELOW};
use bpe_sand::{Fill, KindLook, Sand, SandGpu, SandKind, SandLook, Spout};
use bpe_water::{Layout, SolidField};
use glam::Vec2;

use super::neck::MOST_FACTOR;
use super::{FILL, SAND, SPOUT};
use crate::modules::sand::{ColourCard, FeelCard, FillCard, FillShape, GrainsCard, SandWorldCard, SpoutCard};
use crate::modules::water::{CarveMask, SCREEN};
use crate::things::water::draft::{Keyed, WaterSetup};

/// What the stage says about a Spout with no Sand to pour.
pub const NO_SAND: &str = "This spout has no Sand to pour.";
/// What the stage says about a Fill with no Sand to fill with.
pub const NO_FILL_SAND: &str = "This fill has no Sand to fill with.";
/// What the stage says about a Sand past the most the engine tells apart.
pub const TOO_MANY_SANDS: &str = "A scene tells at most 8 Sands apart: this one isn't used.";
/// What the stage says about a Spout inside a solid.
pub const IN_ROCK: &str = "This spout is inside a solid: carve round it, or move it, to pour.";

/// Video frames a second: the timeline's time is the video's.
pub const FPS: f64 = 60.0;

/// One Spout as the engine sees it.
#[derive(Clone, Debug)]
pub struct SpoutSetup {
    pub id: ThingId,
    /// Which of the setup's kinds it pours.
    pub kind: u8,
    /// Its mouth's middle (world pixels).
    pub at: Vec2,
    card: Keyed,
}

/// A Sand scene's sand at one draft factor.
#[derive(Clone, Debug)]
pub struct SandSetup {
    /// How many times bigger the grains are than the true ones (1: the final's own).
    pub factor: u32,
    /// The engine's kinds: the Sands' at this factor, in the scene's order (at most 8).
    pub kinds: Vec<SandKind>,
    /// The same at true size.
    pub true_kinds: Vec<SandKind>,
    /// The Sand each kind is.
    pub sands: Vec<ThingId>,
    pub spouts: Vec<SpoutSetup>,
    pub fills: Vec<Fill>,
    /// The course: Water's carving, pieces and walls, at the sand's own cell.
    pub course: Arc<WaterSetup>,
    pub look: SandLook,
    /// What the stage says about a Sand, a Spout or a Fill that can't be used.
    pub notes: Vec<(ThingId, &'static str)>,
    /// The scene's Length (seconds).
    pub length: f64,
    /// Changes exactly when what the physics reads changes.
    pub print: u64,
    /// Each kind's colour drift (levels a second; none on Natural).
    drifts: Vec<f32>,
    world: Keyed,
}

/// The Sands as the engine tells them apart.
struct Sands {
    kinds: Vec<SandKind>,
    ids: Vec<ThingId>,
    colours: Vec<ColourCard>,
    notes: Vec<(ThingId, &'static str)>,
}

/// The Sands' kinds as they are at true size, in the scene's order (at most 8), with the Sands they
/// are and the notes for the rest.
fn sands_of(scene: &Scene, resolved: &Resolved) -> Sands {
    let mut kinds = Vec::new();
    let mut ids = Vec::new();
    let mut colours = Vec::new();
    let mut notes = Vec::new();
    for id in scene.order.iter().copied() {
        if scene.things[&id].kind != SAND || !resolved.things.contains_key(&id) {
            continue;
        }
        if kinds.len() >= MOST_KINDS {
            notes.push((id, TOO_MANY_SANDS));
            continue;
        }
        let card = |slot| Keyed::of(scene, resolved, id, slot).unwrap_or_default();
        let grains: GrainsCard = card(SlotId::Grains).card(0.0);
        let feel: FeelCard = card(SlotId::SandFeel).card(0.0);
        kinds.push(grains.kind(&feel));
        colours.push(card(SlotId::SandColour).card::<ColourCard>(0.0));
        ids.push(id);
    }
    Sands { kinds, ids, colours, notes }
}

/// Which of `sands` a Spout's or Fill's Sand setting points at.
fn sand_index(scene: &Scene, sands: &[ThingId], target: &Target) -> Option<usize> {
    match target {
        Target::Thing(id) => sands.iter().position(|s| s == id),
        Target::Kind(kind) if kind.as_str() == SAND => (!sands.is_empty()).then_some(0),
        Target::Anything => (!sands.is_empty()).then_some(0),
        Target::Tag(tag) => sands.iter().position(|s| scene.things[s].tags.contains(tag)),
        _ => None,
    }
}

/// A kind `factor` times bigger, for a draft: a Sand whose true grains are all drawn round (under
/// [`ROUND_BELOW`]) keeps them round, its corners as rolling (decision 8).
fn draft_kind(k: &SandKind, factor: u32) -> SandKind {
    if factor <= 1 {
        return *k;
    }
    let mut d = SandKind { size: k.size * factor as f32, ..*k };
    if k.largest() < ROUND_BELOW {
        d.corners = 0.0;
        d.rolling = k.rolling_small();
    }
    d.mended()
}

fn srgb(c: bpe_core::Color) -> [f32; 3] {
    [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0)
}

impl SandSetup {
    /// The sand of `scene` with grains `factor` (1 to 4) times bigger; `None` unless it is a Sand scene.
    pub fn of(scene: &Scene, resolved: &Resolved, factor: u32) -> Option<SandSetup> {
        if scene.sim != SimKind::Sand {
            return None;
        }
        let factor = factor.clamp(1, MOST_FACTOR);
        let world = Keyed::of(scene, resolved, ThingId::ROOT, SlotId::SandWorld).unwrap_or_default();
        let Sands { kinds: true_kinds, ids: sands, colours, mut notes } = sands_of(scene, resolved);
        let kinds: Vec<SandKind> = true_kinds.iter().map(|k| draft_kind(k, factor)).collect();
        let on = |id: &ThingId| resolved.things.contains_key(id);
        let of_kind = |kind: &str| -> Vec<ThingId> {
            scene.order.iter().copied().filter(|id| scene.things[id].kind == kind && on(id)).collect()
        };
        let mut spouts = Vec::new();
        for id in of_kind(SPOUT) {
            let Some(card) = Keyed::of(scene, resolved, id, SlotId::Main) else { continue };
            let c: SpoutCard = card.card(0.0);
            match sand_index(scene, &sands, &c.sand) {
                Some(k) => {
                    spouts.push(SpoutSetup { id, kind: k as u8, at: scene.things[&id].transform.position, card })
                }
                None => notes.push((id, NO_SAND)),
            }
        }
        let mut fills = Vec::new();
        let mut fill_keys = Vec::new();
        for id in of_kind(FILL) {
            let Some(card) = Keyed::of(scene, resolved, id, SlotId::Main) else { continue };
            let c: FillCard = card.card(0.0);
            let Some(k) = sand_index(scene, &sands, &c.sand) else {
                notes.push((id, NO_FILL_SAND));
                continue;
            };
            let at = scene.things[&id].transform.position;
            let outline: Vec<Vec2> = match c.shape {
                FillShape::Box => {
                    let h = c.fill_size.abs() / 2.0;
                    vec![at - h, at + Vec2::new(h.x, -h.y), at + h, at + Vec2::new(-h.x, h.y)]
                }
                FillShape::Drawn => c.area.iter().map(|p| at + Vec2::from(*p)).collect(),
            };
            if outline.len() < 3 || outline.iter().any(|p| !p.is_finite()) {
                continue;
            }
            let fullness = if c.fullness.is_finite() { c.fullness.clamp(0.0, 1.0) } else { 1.0 };
            fills.push(Fill { kind: k as u8, outline, fullness, level: 0.0, bands: colours[k].drift_used() });
            fill_keys.push((id, card));
        }
        let length = {
            let root = resolved.things.get(&ThingId::ROOT);
            root.map_or(0.0, |r| f64::from(<crate::SceneSettings as Settings>::from_params(&r.params).duration))
        };
        let cell = Sand::field_layout(&kinds, -SCREEN / 2.0, SCREEN / 2.0).cell;
        let course = Arc::new(WaterSetup::of(scene, resolved).with_cell(cell));
        let w: SandWorldCard = world.card(0.0);
        let look = SandLook {
            back: srgb(w.back),
            solid: srgb(w.rock),
            kinds: colours.iter().map(|c| KindLook { palette: c.colours.palette() }).collect(),
        };
        let mut h = DefaultHasher::new();
        "sand".hash(&mut h);
        factor.hash(&mut h);
        for (k, (id, c)) in kinds.iter().zip(sands.iter().zip(&colours)) {
            id.hash(&mut h);
            [k.size, k.mix, k.corners, k.grip, k.rolling, k.bounce, c.drift_used()].map(f32::to_bits).hash(&mut h);
            k.seed.hash(&mut h);
        }
        course.print.hash(&mut h);
        for s in &spouts {
            (s.id, s.kind, s.at.x.to_bits(), s.at.y.to_bits()).hash(&mut h);
            s.card.hash_into(None, &mut h);
        }
        for ((id, card), f) in fill_keys.iter().zip(&fills) {
            (id, f.kind).hash(&mut h);
            for p in &f.outline {
                (p.x.to_bits(), p.y.to_bits()).hash(&mut h);
            }
            card.hash_into(None, &mut h);
        }
        world.hash_into(Some(&["gravity", "speed"]), &mut h);
        let print = h.finish();
        Some(SandSetup {
            factor,
            kinds,
            true_kinds,
            sands,
            spouts,
            fills,
            course,
            look,
            notes,
            length,
            print,
            drifts: colours.iter().map(ColourCard::drift_used).collect(),
            world,
        })
    }

    /// The grid the sand's solids are on: cells half the smallest grain, over the screen.
    pub fn layout(&self) -> Layout {
        Sand::field_layout(&self.kinds, -SCREEN / 2.0, SCREEN / 2.0)
    }

    /// The course's solid field the sand feels: the carving and the pieces at the sand's cell, with true
    /// distances away from the faces (`field::true_distances`).
    pub fn field(&self) -> SolidField {
        super::field::true_distances(&self.course.field())
    }

    /// The same with the rock carved as `mask` says (the Carve tool's stroke being painted).
    pub fn field_with(&self, mask: &CarveMask) -> SolidField {
        super::field::true_distances(&self.course.field_with(mask))
    }

    /// The video's time at `frame`.
    fn time(frame: u32) -> f64 {
        f64::from(frame) / FPS
    }

    /// The spouts' inputs for the frame after `frame`, in the setup's order (decision 7): one off then
    /// pours nothing but keeps its place.
    pub fn spouts_at(&self, frame: u32) -> Vec<Spout> {
        let t = Self::time(frame);
        self.spouts
            .iter()
            .map(|s| {
                let c: SpoutCard = s.card.card(t);
                let on = f64::from(c.starts) <= t && !(c.stops && t >= f64::from(c.stop_at));
                let a = c.aim.to_radians();
                Spout {
                    kind: s.kind,
                    at: s.at,
                    aim: Vec2::new(a.det_cos(), a.det_sin()),
                    width: c.width,
                    rate: if on && c.rate.is_finite() { c.rate.max(0.0) } else { 0.0 },
                    speed: c.speed,
                    start: 0.0,
                    stop: f32::INFINITY,
                    level: 0.0,
                    drift: self.drift_of(s.kind),
                }
            })
            .collect()
    }

    fn drift_of(&self, kind: u8) -> f32 {
        self.drifts.get(kind as usize).copied().unwrap_or(0.0)
    }

    /// Gravity for the frame after `frame`.
    pub fn gravity_at(&self, frame: u32) -> Vec2 {
        let g = self.world.card::<SandWorldCard>(Self::time(frame)).gravity;
        if g.is_finite() { g } else { bpe_sand::numbers::GRAVITY }
    }

    /// Slow motion for the frame after `frame`: 0.125 to 1 of a frame of sand.
    pub fn speed_at(&self, frame: u32) -> f32 {
        let s = self.world.card::<SandWorldCard>(Self::time(frame)).speed;
        if s.is_finite() { s.clamp(0.125, 1.0) } else { 1.0 }
    }

    /// A body of this sand at its first frame on `field`: its fills packed and settled.
    pub fn start(&self, gpu: Arc<SandGpu>, field: &SolidField) -> Sand {
        let mut sand = Sand::new(gpu, field, self.gravity_at(0), &self.kinds);
        if !self.fills.is_empty() {
            sand.fill(&self.fills);
        }
        sand
    }

    /// Plays `sand`'s next frame with this setup's inputs for it.
    pub fn play_frame(&self, sand: &mut Sand) {
        let frame = sand.frames();
        sand.set_spouts(&self.spouts_at(frame));
        sand.set_gravity(self.gravity_at(frame));
        sand.frame_scaled(self.speed_at(frame));
    }

    /// Where sand comes in: the spouts' mouths and the fills' middles.
    pub fn sources(&self) -> Vec<Vec2> {
        let fills = self.fills.iter().map(|f| f.outline.iter().copied().sum::<Vec2>() / f.outline.len() as f32);
        self.spouts.iter().map(|s| s.at).chain(fills).collect()
    }

    /// The largest Sand's true middle size (pixels; 0 with none).
    pub fn largest_size(&self) -> f32 {
        self.true_kinds.iter().map(|k| k.size).fold(0.0, f32::max)
    }

    /// The smallest Sand's true middle size (pixels; 3 with none).
    pub fn smallest_size(&self) -> f32 {
        let s = self.true_kinds.iter().map(|k| k.size).fold(f32::INFINITY, f32::min);
        if s.is_finite() { s } else { 3.0 }
    }

    /// What the stage says about thing `id`, if anything.
    pub fn note_for(&self, id: ThingId) -> Option<&'static str> {
        self.notes.iter().find(|(t, _)| *t == id).map(|(_, n)| *n)
    }

    /// The Spouts whose mouths are inside a solid of `field`.
    pub fn spouts_in_rock(&self, field: &SolidField) -> Vec<ThingId> {
        self.spouts.iter().filter(|s| field.at(s.at) <= 0.0).map(|s| s.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::sand::{ColourCard, FillCard, SandColours};
    use crate::things::sand::{FILL, SAND, SPOUT, new_sand_scene};
    use bpe_core::{Address, Registry, Scene, Value};

    fn first(scene: &Scene, kind: &str) -> ThingId {
        scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
    }

    fn setup(scene: &Scene, reg: &Registry, factor: u32) -> SandSetup {
        SandSetup::of(scene, &bpe_core::resolve(scene, reg), factor).expect("a Sand scene")
    }

    #[test]
    fn only_a_sand_scene_has_sand() {
        let reg = crate::registry();
        let water = crate::things::water::new_water_scene(&reg, "");
        assert!(SandSetup::of(&water, &bpe_core::resolve(&water, &reg), 1).is_none());
        let scene = new_sand_scene(&reg, "");
        let s = setup(&scene, &reg, 1);
        assert_eq!((s.kinds.len(), s.spouts.len(), s.fills.len()), (1, 1, 0));
        assert_eq!(s.length, 10.0);
        assert!(s.notes.is_empty(), "{:?}", s.notes);
        assert_eq!(s.layout().cell, bpe_sand::numbers::field_cell(3.0));
        let field = s.field();
        assert_eq!(field.layout, s.layout(), "the course at the sand's own cell");
        assert!(field.at(Vec2::ZERO) > 400.0, "true distances, not the carving's band: {}", field.at(Vec2::ZERO));
    }

    #[test]
    fn the_draft_at_factor_one_is_the_final() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let one = setup(&scene, &reg, 1);
        let three = setup(&scene, &reg, 3);
        assert_ne!(one.print, three.print);
        let draft = Address::on(ThingId::ROOT, SlotId::SandWorld, "draft");
        for choice in ["true_size", "twice_the_size", "four_times_the_size"] {
            scene.set_at(&reg, &draft, Value::Choice(choice.into())).unwrap();
            assert_eq!(setup(&scene, &reg, 1).print, one.print, "Draft grains {choice} isn't the physics");
        }
        assert_eq!(three.factor, 3);
        assert_eq!(three.true_kinds, one.kinds);
        let (t, d) = (one.kinds[0], three.kinds[0]);
        assert_eq!(d.size, 3.0 * t.size);
        assert_eq!((d.mix, d.grip, d.rolling, d.bounce, d.seed), (t.mix, t.grip, t.rolling, t.bounce, t.seed));
        assert!(three.layout().cell > one.layout().cell, "bigger grains, a coarser field");
        assert_eq!(three.largest_size(), 3.0, "the true size");
    }

    #[test]
    fn fine_sand_draft_grains_stay_round() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let sand = first(&scene, SAND);
        scene.set_at(&reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(1.0)).unwrap();
        scene.set_at(&reg, &Address::on(sand, SlotId::Grains, "corners"), Value::Number(0.5)).unwrap();
        let s = setup(&scene, &reg, 4);
        let t = s.true_kinds[0];
        assert_eq!((s.kinds[0].size, s.kinds[0].corners), (4.0, 0.0));
        assert_eq!(s.kinds[0].rolling, t.rolling_small());
        // Grains that keep their corners in the final keep them in the draft.
        scene.set_at(&reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(8.0)).unwrap();
        let s = setup(&scene, &reg, 2);
        assert_eq!((s.kinds[0].corners, s.kinds[0].rolling), (0.5, s.true_kinds[0].rolling));
    }

    #[test]
    fn spouts_follow_their_keys_and_times() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let spout = first(&scene, SPOUT);
        let at = |k: &str| Address::on(spout, SlotId::Main, k);
        scene.set_key(&reg, &at("rate"), 0.0, Value::Number(0.0)).unwrap();
        scene.set_key(&reg, &at("rate"), 1.0, Value::Number(10_000.0)).unwrap();
        let s = setup(&scene, &reg, 1);
        let rate = |s: &SandSetup, f: u32| s.spouts_at(f)[0].rate;
        assert!((rate(&s, 30) - 5000.0).abs() < 1.0, "{}", rate(&s, 30));
        let one = s.spouts_at(0)[0];
        assert!((one.aim - Vec2::Y).length() < 1e-6, "aim 90 is down: {:?}", one.aim);
        assert_eq!((one.at, one.start, one.stop, one.kind), (Vec2::new(0.0, -700.0), 0.0, f32::INFINITY, 0));
        scene.set_at(&reg, &at("starts"), Value::Number(2.0)).unwrap();
        let s = setup(&scene, &reg, 1);
        assert_eq!(rate(&s, 119), 0.0);
        assert_eq!(rate(&s, 120), 10_000.0);
        scene.set_at(&reg, &at("stops"), Value::Bool(true)).unwrap();
        scene.set_at(&reg, &at("stop_at"), Value::Number(3.0)).unwrap();
        let s = setup(&scene, &reg, 1);
        assert_eq!((rate(&s, 179), rate(&s, 180), rate(&s, 600)), (10_000.0, 0.0, 0.0));
        assert_eq!(s.spouts_at(180).len(), 1, "an off spout keeps its place in the list");
    }

    #[test]
    fn gravity_and_speed_follow_their_keys() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let at = |k: &str| Address::on(ThingId::ROOT, SlotId::SandWorld, k);
        scene.set_key(&reg, &at("speed"), 0.0, Value::Number(1.0)).unwrap();
        scene.set_key(&reg, &at("speed"), 2.0, Value::Number(0.25)).unwrap();
        scene.set_key(&reg, &at("gravity"), 0.0, Value::Vec2([0.0, 4200.0])).unwrap();
        scene.set_key(&reg, &at("gravity"), 1.0, Value::Vec2([4200.0, 0.0])).unwrap();
        let s = setup(&scene, &reg, 1);
        assert_eq!((s.speed_at(0), s.speed_at(120)), (1.0, 0.25));
        assert_eq!((s.gravity_at(0), s.gravity_at(60)), (Vec2::new(0.0, 4200.0), Vec2::new(4200.0, 0.0)));
        // Out of range in a file: slow motion only, never stopped.
        let mut card = scene.things[&ThingId::ROOT].slots[&SlotId::SandWorld].clone();
        scene.tracks.clear();
        card.params.set("speed", Value::Number(2.0));
        scene.things.get_mut(&ThingId::ROOT).unwrap().slots.insert(SlotId::SandWorld, card.clone());
        assert_eq!(setup(&scene, &reg, 1).speed_at(0), 1.0);
        card.params.set("speed", Value::Number(0.05));
        scene.things.get_mut(&ThingId::ROOT).unwrap().slots.insert(SlotId::SandWorld, card);
        assert_eq!(setup(&scene, &reg, 1).speed_at(0), 0.125);
    }

    #[test]
    fn a_spout_with_no_sand_or_in_rock_says_so() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let spout = first(&scene, SPOUT);
        let sand = first(&scene, SAND);
        scene
            .set_at(
                &reg,
                &Address::on(spout, SlotId::Main, "sand"),
                Value::Target(bpe_core::Target::Thing(ThingId(999))),
            )
            .unwrap();
        let s = setup(&scene, &reg, 1);
        assert!(s.spouts.is_empty());
        assert_eq!(s.note_for(spout), Some(NO_SAND));
        for _ in 0..8 {
            crate::add_thing(&mut scene, &reg, SAND, ThingId::ROOT).unwrap();
        }
        let ninth = *scene.order.iter().filter(|id| scene.things[*id].kind == SAND).nth(8).unwrap();
        let s = setup(&scene, &reg, 1);
        assert_eq!(s.kinds.len(), 8);
        assert_eq!(s.note_for(ninth), Some(TOO_MANY_SANDS));
        assert_eq!(s.note_for(sand), None);
        // A spout inside the rock.
        let mut scene = new_sand_scene(&reg, "");
        let spout = first(&scene, SPOUT);
        scene.things.get_mut(&spout).unwrap().transform.position = Vec2::new(0.0, 940.0);
        let s = setup(&scene, &reg, 1);
        assert_eq!(s.spouts_in_rock(&s.field()), vec![spout]);
        assert!(setup(&new_sand_scene(&reg, ""), &reg, 1).spouts_in_rock(&s.field()).is_empty());
    }

    #[test]
    fn fills_are_boxes_or_drawn_areas() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let fill = crate::add_thing(&mut scene, &reg, FILL, ThingId::ROOT).unwrap();
        scene.things.get_mut(&fill).unwrap().transform.position = Vec2::new(100.0, 200.0);
        let at = |k: &str| Address::on(fill, SlotId::Main, k);
        scene.set_at(&reg, &at("fill_size"), Value::Vec2([60.0, 40.0])).unwrap();
        scene.set_at(&reg, &at("fullness"), Value::Number(0.5)).unwrap();
        let s = setup(&scene, &reg, 1);
        let f = &s.fills[0];
        let v = Vec2::new;
        assert_eq!(f.outline, [v(70.0, 180.0), v(130.0, 180.0), v(130.0, 220.0), v(70.0, 220.0)]);
        assert_eq!((f.fullness, f.kind, f.bands, f.level), (0.5, 0, ColourCard::default().drift, 0.0));
        scene.set_at(&reg, &at("shape"), Value::Choice("drawn".into())).unwrap();
        scene.set_at(&reg, &at("area"), Value::Points(vec![[0.0, 0.0], [50.0, 0.0], [0.0, 50.0]])).unwrap();
        let sand = first(&scene, SAND);
        scene.set_at(&reg, &Address::on(sand, SlotId::SandColour, "colours"), Value::Choice("rainbow".into())).unwrap();
        let s = setup(&scene, &reg, 1);
        assert_eq!(s.fills[0].outline, [v(100.0, 200.0), v(150.0, 200.0), v(100.0, 250.0)]);
        assert_eq!(s.fills[0].bands, ColourCard::default().drift);
        // A drawn area of fewer than three points fills nothing.
        scene.set_at(&reg, &at("area"), Value::Points(vec![[0.0, 0.0], [50.0, 0.0]])).unwrap();
        assert!(setup(&scene, &reg, 1).fills.is_empty());
        let _ = FillCard::default();
    }

    #[test]
    fn the_print_moves_only_with_the_physics() {
        let reg = crate::registry();
        let mut scene = new_sand_scene(&reg, "");
        let print = |s: &Scene| setup(s, &reg, 1).print;
        let p0 = print(&scene);
        let sand = first(&scene, SAND);
        let colour = |k: &str| Address::on(sand, SlotId::SandColour, k);
        let world = |k: &str| Address::on(ThingId::ROOT, SlotId::SandWorld, k);
        scene.set_at(&reg, &world("back"), Value::Color(bpe_core::Color::rgb(1, 2, 3))).unwrap();
        scene.set_at(&reg, &world("rock"), Value::Color(bpe_core::Color::rgb(1, 2, 3))).unwrap();
        scene.set_at(&reg, &colour("colours"), Value::Choice("ocean".into())).unwrap();
        assert_eq!(print(&scene), p0, "looks aren't the physics");
        let ocean = setup(&scene, &reg, 1);
        assert_eq!(ocean.look.kinds[0].palette, SandColours::Ocean.palette());
        assert_eq!(ocean.look.back, [1.0 / 255.0, 2.0 / 255.0, 3.0 / 255.0]);
        scene.set_at(&reg, &colour("drift"), Value::Number(9.0)).unwrap();
        assert_ne!(print(&scene), p0, "the drift sets the levels the take keeps");
        assert_eq!(setup(&scene, &reg, 1).spouts_at(0)[0].drift, 9.0);
        let grip = Address::on(sand, SlotId::SandFeel, "grip");
        let mut other = new_sand_scene(&reg, "");
        other.set_at(&reg, &grip, Value::Number(0.3)).unwrap();
        assert_ne!(print(&other), p0);
        let spout = first(&other, SPOUT);
        let mut moved = new_sand_scene(&reg, "");
        moved.things.get_mut(&spout).unwrap().transform.position.x += 1.0;
        assert_ne!(print(&moved), p0, "a spout's place");
    }
}
