//! How a Water scene looks, read from its cards (Water mode part 6): [`plain_look`] for the plain
//! drawing, and [`look_of`] for the look drawing. Left out of the take's print (the kit's `build.rs`), so a
//! change here never makes a final again.

use bpe_core::maths::Maths;
use bpe_core::{Address, Color, Gradient, Resolved, Scene, Settings, SlotId, Target, ThingId, Value};
use bpe_water::draw::look::{
    self, BackLook, FinishLook, GRADIENT_SAMPLES, Lamp, LightLook, LiquidLook, Look, MaterialLook, Quality, ThingCodes,
};
use bpe_water::draw::{PlainLiquid, PlainLook};
use glam::Vec2;

use super::draft::{Keyed, MOST_LIQUIDS, SolidSetup};
use super::{LAMP, LIQUID, PIECE, WALL, course_of};
use crate::modules::water::look::{
    ColourFrom, GlowFrom, LampCard, LampFalloff, LampKind, LightQuality, WaterLightCard,
};
use crate::modules::water::{BackCard, BackShows, MaterialCard, MaterialKind, WaterLook};
use crate::things::scene::SceneSettings;

/// What the plain drawing is told by the cards at `time`: each Liquid's Colour, Deep colour and
/// Clarity, the Course's Rock colour, each Piece's and Wall's Material Colour (in the order they are
/// laid over the rock), and the Back (darker rock, a colour, a gradient's middle; a Picture shows as
/// darker rock until pictures are drawn).
pub fn plain_look(scene: &Scene, resolved: &Resolved, time: f64) -> PlainLook {
    let rock = course_of(scene)
        .and_then(|id| Keyed::of(scene, resolved, id, SlotId::Material))
        .map_or_else(|| MaterialCard::default().colour, |k| k.card::<MaterialCard>(time).colour);
    let rock = srgb(rock);
    let back: BackCard = Keyed::of(scene, resolved, ThingId::ROOT, SlotId::Back).unwrap_or_default().card(time);
    let darker = rock.map(|c| c * (1.0 - back.darker.clamp(0.0, 1.0)));
    let back = match back.shows {
        BackShows::DarkerRock | BackShows::Picture => darker,
        BackShows::Colour => srgb(back.colour),
        BackShows::Gradient => srgb(Color::from_linear(back.gradient.sample(0.5))),
    };
    let liquids = scene
        .order
        .iter()
        .filter(|id| scene.things[*id].kind == LIQUID && resolved.things.contains_key(*id))
        .take(MOST_LIQUIDS)
        .map(|id| {
            let look: WaterLook = Keyed::of(scene, resolved, *id, SlotId::Look).unwrap_or_default().card(time);
            PlainLiquid { colour: srgb(look.colour), deep: srgb(look.deep), clarity: look.clarity }
        })
        .collect();
    let solids = scene
        .order
        .iter()
        .filter(|id| matches!(scene.things[*id].kind.as_str(), PIECE | WALL) && resolved.things.contains_key(*id))
        .take(bpe_water::draw::MOST_COLOURED)
        .map(|id| {
            let m: MaterialCard = Keyed::of(scene, resolved, *id, SlotId::Material).unwrap_or_default().card(time);
            srgb(m.colour)
        })
        .collect();
    PlainLook { back, rock, liquids, solids }
}

/// What the look drawing is told by the cards at water time `time` (decision 29): each enabled
/// Liquid's Look (in the scene's order, at most [`MOST_LIQUIDS`]), the Course's Rock and each enabled
/// Piece's and Wall's Material (in the order the solid field numbers them), the Back, the Light card,
/// every enabled Lamp (the drawing lights with the first [`bpe_water::draw::look::MOST_LAMPS`]), and
/// the scene's Bloom and Exposure. Reads no file: a Back picture is the PNG the scene keeps under its
/// name, or else its name as a path.
pub fn look_of(scene: &Scene, resolved: &Resolved, time: f64) -> Look {
    let on = |id: &ThingId| resolved.things.contains_key(id);
    let of_kind = |kinds: &[&str]| -> Vec<ThingId> {
        scene.order.iter().copied().filter(|id| kinds.contains(&scene.things[id].kind.as_str()) && on(id)).collect()
    };
    let card = |id: ThingId, slot: SlotId| Keyed::of(scene, resolved, id, slot).unwrap_or_default();
    let liquids = of_kind(&[LIQUID])
        .into_iter()
        .take(MOST_LIQUIDS)
        .map(|id| liquid_look(&card(id, SlotId::Look).card(time)))
        .collect();
    let rock = course_of(scene).map_or_else(MaterialCard::default, |id| card(id, SlotId::Material).card(time));
    let solids = of_kind(&[PIECE, WALL])
        .into_iter()
        .take(bpe_water::draw::MOST_COLOURED)
        .map(|id| material_look(&card(id, SlotId::Material).card(time)))
        .collect();
    let back: BackCard = card(ThingId::ROOT, SlotId::Back).card(time);
    let light: WaterLightCard = card(ThingId::ROOT, SlotId::WaterLight).card(time);
    let parts = of_kind(&[PIECE, WALL]);
    let lamps = of_kind(&[LAMP])
        .into_iter()
        .map(|id| {
            let c: LampCard = card(id, SlotId::Main).card(time);
            let place = scene.things[&id].transform.position + finite_or_zero(c.offset);
            lamp_look(&c, place, rides_on(scene, &parts, &c.rides), time)
        })
        .collect();
    Look {
        liquids,
        rock: material_look(&rock),
        solids,
        back: back_look(scene, &back),
        light: LightLook {
            ambient: light.ambient,
            ambient_colour: srgb(light.ambient_colour),
            bounce: light.bounce,
            caustics: light.caustics,
            shafts: light.shafts,
            quality: match light.quality {
                LightQuality::Draft => Quality::Draft,
                LightQuality::Good => Quality::Good,
                LightQuality::Best => Quality::Best,
            },
        },
        lamps,
        time: time as f32,
        finish: finish_of(scene, resolved, time),
        sun_from: Some(keyed_shot(scene, resolved, time)),
    }
}

/// The camera's keyed shot at water time `time` (its Position and Zoom then): its world box, lo and
/// hi. The editor's stage and the exports, which know where a following shot has gone, put theirs
/// in its place.
pub fn keyed_shot(scene: &Scene, resolved: &Resolved, time: f64) -> (Vec2, Vec2) {
    let (mut centre, mut zoom) = (Vec2::ZERO, 1.0);
    if let Some(camera) = crate::camera_of(scene) {
        let at = |key: &str| {
            let keyed = scene.tracks.get(&Address::own(camera, key)).and_then(|t| t.value_at(time));
            keyed.or_else(|| resolved.things.get(&camera).and_then(|t| t.params.get(key).cloned()))
        };
        if let Some(Value::Vec2([x, y])) = at("position")
            && x.is_finite()
            && y.is_finite()
        {
            centre = Vec2::new(x, y);
        }
        if let Some(Value::Number(z)) = at("zoom")
            && z > 0.0
            && z.is_finite()
        {
            zoom = z as f32;
        }
    }
    let half = crate::modules::water::SCREEN / zoom / 2.0;
    (centre - half, centre + half)
}

fn finite_or_zero(v: Vec2) -> Vec2 {
    if v.is_finite() { v } else { Vec2::ZERO }
}

/// The owner number (its place among the enabled Pieces and Walls `parts`, in scene order, from 1:
/// the solid field's and the moving parts' numbering) of the part a lamp's Rides on names: a Thing,
/// or the first of `parts` with the Tag or of the Kind. Itself, Anything or nothing found: none.
fn rides_on(scene: &Scene, parts: &[ThingId], rides: &Target) -> Option<u16> {
    let k = parts.iter().position(|id| match rides {
        Target::Thing(t) => t == id,
        Target::Tag(tag) => scene.things[id].tags.contains(tag),
        Target::Kind(kind) => scene.things[id].kind == *kind,
        Target::Me | Target::Anything => false,
    })?;
    u16::try_from(k + 1).ok()
}

/// Lamp `id`'s place at water time `time` (its place and its Position then; where a moving part it
/// rides on has taken it is the drawing's to say), and the owner number of the part it rides on.
pub fn lamp_place(scene: &Scene, resolved: &Resolved, id: ThingId, time: f64) -> Option<(Vec2, Option<u16>)> {
    let thing = scene.things.get(&id).filter(|t| t.kind == LAMP)?;
    let c = lamp_at(scene, resolved, id, time)?;
    let on = |id: &ThingId| resolved.things.contains_key(id);
    let parts: Vec<ThingId> = scene
        .order
        .iter()
        .copied()
        .filter(|id| matches!(scene.things[id].kind.as_str(), PIECE | WALL) && on(id))
        .collect();
    Some((thing.transform.position + finite_or_zero(c.offset), rides_on(scene, &parts, &c.rides)))
}

/// The course's solids as a lamp sees them at one moment: the carved rock, the Pieces that cut it,
/// and the Pieces and Walls that aren't glass (each where it has been taken to then).
pub struct Solidity {
    mask: std::sync::Arc<crate::modules::water::carve::CarveMask>,
    /// Each part, whether it cuts the rock (else it stops light), and where it starts and is now.
    parts: Vec<(SolidSetup, bool, bpe_water::Pose, bpe_water::Pose)>,
}

impl Solidity {
    /// The scene's solids at water time `time`.
    pub fn of(scene: &Scene, resolved: &Resolved, time: f64) -> Solidity {
        let size = super::camera::course_size_of(scene);
        let mask = crate::modules::water::carve::mask_for(size, &super::carving_of(scene));
        let parts = scene
            .order
            .iter()
            .filter(|id| resolved.things.contains_key(*id))
            .filter_map(|id| SolidSetup::of(scene, resolved, *id))
            .filter(|s| s.cuts() || s.material_at(time).material != MaterialKind::Glass)
            .map(|s| {
                let (from, now) = (s.pose_at(0.0), s.pose_at(time));
                (s.clone(), s.cuts(), from, now)
            })
            .collect();
        Solidity { mask, parts }
    }

    /// How far world point `p` is out in the open (world px, roughly: below 0 inside solid).
    pub fn openness(&self, p: Vec2) -> f32 {
        let mut open = self.mask.at(p);
        let mut blocked = f32::INFINITY;
        for (s, cuts, from, now) in &self.parts {
            // (The point as it is on the part at its start, where its body is.)
            let q = (p - now.at) / now.scale.max(1e-3);
            let (sin, cos) = (from.turn - now.turn).det_sin_cos();
            let d = s.distance(from.at + Vec2::new(cos * q.x - sin * q.y, sin * q.x + cos * q.y) * from.scale);
            if *cuts {
                open = open.max(-d);
            } else {
                blocked = blocked.min(d);
            }
        }
        open.min(blocked)
    }

    /// Whether anything is open at all.
    pub fn any_open(&self) -> bool {
        self.mask.any_open() || self.parts.iter().any(|(_, cuts, ..)| *cuts)
    }

    /// The open place nearest `want` within `reach` world px (looked for on an 8 px grid): first one
    /// at least 24 px from any solid, then 8 px, then any. `None` when nothing in reach is open.
    pub fn nearest_open(&self, want: Vec2, reach: f32) -> Option<Vec2> {
        const STEP: f32 = 8.0;
        const MARGINS: [f32; 3] = [24.0, 8.0, 0.5];
        if !self.any_open() {
            return None;
        }
        // (Each margin's nearest so far, every place's openness taken once.)
        let mut best: [Option<(f32, Vec2)>; 3] = [None; 3];
        let note = |p: Vec2, d: f32, best: &mut [Option<(f32, Vec2)>; 3]| {
            let open = self.openness(p);
            for (m, margin) in MARGINS.iter().enumerate() {
                if open >= *margin && best[m].is_none_or(|(b, _)| d < b) {
                    best[m] = Some((d, p));
                }
            }
        };
        note(want, 0.0, &mut best);
        let rings = (reach.max(0.0) / STEP).ceil().min(4096.0) as i32;
        for r in 1..=rings {
            // (Once the widest margin's is found, rings out to √2 its distance may still hold a
            // nearer one; past them it is the answer.)
            if best[0].is_some_and(|(d, _)| (r - 1) as f32 * STEP > d) {
                break;
            }
            // (The ring's top and bottom rows whole, its sides between them.)
            let rows = (-r..=r).flat_map(|i| [(i, -r), (i, r)]);
            let sides = (1 - r..r).flat_map(|i| [(-r, i), (r, i)]);
            for (dx, dy) in rows.chain(sides) {
                let p = want + Vec2::new(dx as f32, dy as f32) * STEP;
                note(p, p.distance(want), &mut best);
            }
        }
        best.into_iter().flatten().next().map(|(_, p)| p)
    }
}

/// Whether a lamp at world point `p` (at water time `time`) is inside solid that its light can't
/// leave: the course's rock (where it isn't carved, or cut by a Piece that cuts), or a Piece or Wall
/// that isn't glass. (Its light is blocked at once: it lights nothing while its Shadows are on.)
pub fn in_rock(scene: &Scene, resolved: &Resolved, p: Vec2, time: f64) -> bool {
    Solidity::of(scene, resolved, time).openness(p) <= 0.0
}

/// Where lamp `id` is at water time `time`: its place, taken on by the part it rides on as that part
/// has moved since its start (as the drawing carries it).
pub fn lamp_carried(scene: &Scene, resolved: &Resolved, id: ThingId, time: f64) -> Option<Vec2> {
    let (place, rides) = lamp_place(scene, resolved, id, time)?;
    let Some(k) = rides else { return Some(place) };
    let on = |id: &ThingId| resolved.things.contains_key(id);
    let part = scene
        .order
        .iter()
        .filter(|id| matches!(scene.things[*id].kind.as_str(), PIECE | WALL) && on(id))
        .nth(usize::from(k) - 1)?;
    let Some(s) = SolidSetup::of(scene, resolved, *part) else { return Some(place) };
    let (from, now) = (s.pose_at(0.0).sane(), s.pose_at(time).sane());
    let carried = now.to_world(from.to_own(place));
    Some(if carried.is_finite() { carried } else { place })
}

/// Whether lamp `id` lights nothing at water time `time` because it is inside rock (its Shadows on,
/// not a Sun): its inspector says so, and the stage marks it. (A lamp riding on a part is judged
/// where the part has taken it.)
pub fn lamp_in_rock(scene: &Scene, resolved: &Resolved, id: ThingId, time: f64) -> bool {
    let Some(c) = lamp_at(scene, resolved, id, time) else { return false };
    let Some(place) = lamp_carried(scene, resolved, id, time) else { return false };
    c.kind != LampKind::Sun && c.shadows && in_rock(scene, resolved, place, time)
}

fn srgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0)
}

/// A gradient's [`GRADIENT_SAMPLES`] linear samples.
fn samples(g: &Gradient) -> Vec<[f32; 3]> {
    (0..GRADIENT_SAMPLES)
        .map(|i| {
            let [r, g2, b, _] = g.sample(i as f32 / (GRADIENT_SAMPLES - 1) as f32);
            [r, g2, b]
        })
        .collect()
}

fn liquid_look(l: &WaterLook) -> LiquidLook {
    LiquidLook {
        colour: srgb(l.colour),
        colour_from: match l.colour_from {
            ColourFrom::ItsOwn => look::ColourFrom::ItsOwn,
            ColourFrom::Speed => look::ColourFrom::Speed,
            ColourFrom::Depth => look::ColourFrom::Depth,
        },
        // (Read only when the colour is from it.)
        gradient: if l.colour_from == ColourFrom::ItsOwn { Vec::new() } else { samples(&l.colour_gradient) },
        clarity: l.clarity,
        deep: srgb(l.deep),
        solid: l.solid,
        bend: l.bend,
        split: l.split,
        smoothing: l.smoothing,
        streaks: l.streaks,
        shine: l.shine,
        shine_size: l.shine_size,
        edge_sheen: l.edge_sheen,
        ripples: l.ripples,
        thin_film: l.thin_film,
        glow: l.glow,
        glow_colour: srgb(l.glow_colour),
        glow_from: match l.glow_from {
            GlowFrom::Always => look::GlowFrom::Always,
            GlowFrom::Speed => look::GlowFrom::Speed,
        },
        outline: l.outline,
        outline_colour: srgb(l.outline_colour),
        bands: l.bands,
        band_softness: l.band_softness,
        foam: l.foam,
        foam_size: l.foam_size,
        foam_colour: srgb(l.foam_colour),
        bubbles: l.bubbles,
        bubble_size: l.bubbles_size,
        bubble_colour: srgb(l.bubbles_colour),
        bubbles_life: l.bubbles_life,
        mist: l.mist,
        mist_size: l.mist_size,
        mist_colour: srgb(l.mist_colour),
        sparks: l.sparks,
        spark_size: l.sparks_size,
        spark_colour: srgb(l.sparks_colour),
        sparks_life: l.sparks_life,
    }
}

fn material_look(m: &MaterialCard) -> MaterialLook {
    MaterialLook {
        kind: match m.material {
            MaterialKind::Rock => look::MaterialKind::Rock,
            MaterialKind::Glass => look::MaterialKind::Glass,
            MaterialKind::Paper => look::MaterialKind::Paper,
            MaterialKind::Basalt => look::MaterialKind::Basalt,
            MaterialKind::Flat => look::MaterialKind::Flat,
        },
        colour: srgb(m.colour),
        second: srgb(m.second_colour),
        texture: m.texture_size,
        depth: m.depth,
        roughness: m.roughness,
        outline: m.outline,
        outline_colour: srgb(m.outline_colour),
        wet_marks: m.wet_marks,
        takes_light: m.takes_light,
    }
}

fn back_look(scene: &Scene, b: &BackCard) -> BackLook {
    match b.shows {
        BackShows::DarkerRock => BackLook::DarkerRock(b.darker),
        BackShows::Colour => BackLook::Colour(srgb(b.colour)),
        BackShows::Gradient => BackLook::Gradient { samples: samples(&b.gradient), angle: b.angle },
        BackShows::Picture => BackLook::Picture(look::BackPicture {
            name: b.picture.clone(),
            kept: scene.pictures.get(&b.picture).map(|p| p.bytes.clone()),
        }),
    }
}

/// Lamp `id`'s card at water time `time` (with its keyframes), for the stage's markers.
pub fn lamp_at(scene: &Scene, resolved: &Resolved, id: ThingId, time: f64) -> Option<LampCard> {
    Keyed::of(scene, resolved, id, SlotId::Main).map(|k| k.card(time))
}

fn lamp_look(l: &LampCard, place: Vec2, rides: Option<u16>, time: f64) -> Lamp {
    let flicker = crate::things::light::draw::flicker(
        time,
        l.flicker.clamp(0.0, 1.0),
        l.flicker_speed,
        crate::things::light::FlickerStyle::Candle,
        l.flicker_seed,
    );
    Lamp {
        kind: match l.kind {
            LampKind::Spot => look::LampKind::Spot,
            LampKind::Strip => look::LampKind::Strip,
            LampKind::Sun => look::LampKind::Sun,
            LampKind::Point => look::LampKind::Point,
        },
        place,
        aim: l.aim,
        colour: srgb(l.colour),
        brightness: l.brightness * flicker,
        spread: l.spread,
        length: l.length,
        softness: l.softness,
        shadows: l.shadows,
        reach: l.reach,
        falloff: match l.falloff {
            LampFalloff::Gentle => look::LampFalloff::Gentle,
            LampFalloff::Real => look::LampFalloff::Real,
            LampFalloff::Soft => look::LampFalloff::Soft,
            LampFalloff::Linear => look::LampFalloff::Linear,
            LampFalloff::None => look::LampFalloff::None,
        },
        cone_edge: l.cone_edge,
        shadow_colour: srgb(l.shadow_colour),
        shadow_strength: l.shadow_strength,
        rides,
    }
}

/// The scene's Bloom and Exposure (its Picture settings) at `time`, its Effects over the picture
/// and its Grade (decision 42).
fn finish_of(scene: &Scene, resolved: &Resolved, time: f64) -> FinishLook {
    let Some(root) = resolved.things.get(&ThingId::ROOT) else { return FinishLook::default() };
    let mut params = root.params.clone();
    for key in ["bloom", "exposure"] {
        if let Some(v) = scene.tracks.get(&Address::own(ThingId::ROOT, key)).and_then(|t| t.value_at(time)) {
            params.set(key, v);
        }
    }
    let s = SceneSettings::from_params(&params);
    // (Each card with its keyframes at `time`.)
    let at_time = |slot: SlotId| {
        let mut card = root.slots.get(&slot)?.clone();
        for (a, track) in scene.tracks.iter().filter(|(a, _)| a.thing == ThingId::ROOT && a.slot == Some(slot)) {
            if let Some(v) = track.value_at(time) {
                card.params.set(&a.key, v);
            }
        }
        Some(card)
    };
    let effects = at_time(SlotId::Shader)
        .filter(|c| c.kind == crate::modules::effects::EFFECTS)
        .map(|c| crate::modules::effects::draw::calls(&c, ThingId::ROOT, SlotId::Shader))
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.stage == bpe_gfx::Stage::Picture)
        .collect();
    let grade = crate::modules::grade::stack_in(at_time(SlotId::Grade).as_ref(), None, Some(scene));
    FinishLook {
        bloom: s.bloom,
        exposure: s.exposure,
        effects,
        grade,
        video: (s.width.max(1), s.height.max(1)),
        things: things_of(scene, resolved),
    }
}

/// The codes the grade's Things parts name the drawing's liquids and solids by, in the drawing's
/// order (the liquids by kind as the draft gives them out, the solids by owner as its field does).
fn things_of(scene: &Scene, resolved: &Resolved) -> ThingCodes {
    let on = |id: &ThingId| resolved.things.contains_key(id);
    let of_kind = |kinds: &[&str]| -> Vec<u32> {
        scene
            .order
            .iter()
            .copied()
            .filter(|id| kinds.contains(&scene.things[id].kind.as_str()) && on(id))
            .map(|id| bpe_gfx::thing_code(id) as u32)
            .collect()
    };
    ThingCodes {
        liquids: of_kind(&[LIQUID]).into_iter().take(MOST_LIQUIDS).collect(),
        rock: course_of(scene).filter(on).map(|id| bpe_gfx::thing_code(id) as u32),
        solids: of_kind(&[PIECE, WALL]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::water::{course_of, new_water_scene};
    use bpe_core::{Registry, Stroke, Strokes};

    fn add(scene: &mut Scene, reg: &Registry, kind: &str, at: Vec2) -> ThingId {
        let id = crate::add_thing(scene, reg, kind, ThingId::ROOT).unwrap();
        scene.things.get_mut(&id).unwrap().transform.position = at;
        id
    }

    fn set(scene: &mut Scene, id: ThingId, slot: SlotId, key: &str, v: Value) {
        scene.things.get_mut(&id).unwrap().slots.get_mut(&slot).unwrap().params.set(key, v);
    }

    /// A scene carved open round the middle (half-width `half`).
    fn carved(reg: &Registry, half: f32) -> Scene {
        let mut scene = new_water_scene(reg, "");
        let course = course_of(&scene).unwrap();
        let hole = Stroke { points: vec![[0.0, 0.0]], size: half, strength: 1.0, square: true, ..Default::default() };
        set(&mut scene, course, SlotId::Form, "carved", Value::Strokes(Strokes { list: vec![hole] }));
        scene
    }

    fn look_at(scene: &Scene, reg: &Registry, t: f64) -> Look {
        look_of(scene, &bpe_core::resolve(scene, reg), t)
    }

    /// Every new Lamp and Light setting reaches the look drawing, the defaults as the drawing's own,
    /// and the Sun's box is the camera's shot.
    #[test]
    fn the_lamps_essentials_reach_the_look() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 400.0);
        let lamp = add(&mut scene, &reg, LAMP, Vec2::new(10.0, 20.0));
        let got = look_at(&scene, &reg, 0.0);
        assert_eq!(got.lamps, [Lamp { place: Vec2::new(10.0, 20.0), ..Lamp::default() }]);
        assert_eq!(got.light.ambient_colour, [1.0; 3]);
        assert_eq!(got.sun_from, Some((Vec2::new(-540.0, -960.0), Vec2::new(540.0, 960.0))), "one screen");
        let main = |key: &str, v: Value, scene: &mut Scene| set(scene, lamp, SlotId::Main, key, v);
        main("kind", Value::Choice("point".into()), &mut scene);
        main("reach", Value::Number(250.0), &mut scene);
        main("falloff", Value::Choice("linear".into()), &mut scene);
        main("cone_edge", Value::Number(20.0), &mut scene);
        main("shadow_colour", Value::Color(Color::rgb(255, 0, 0)), &mut scene);
        main("shadow_strength", Value::Number(0.5), &mut scene);
        set(&mut scene, ThingId::ROOT, SlotId::WaterLight, "ambient_colour", Value::Color(Color::rgb(0, 0, 255)));
        let l = &look_at(&scene, &reg, 0.0).lamps[0];
        assert_eq!(
            (l.kind, l.reach, l.falloff, l.cone_edge),
            (look::LampKind::Point, 250.0, look::LampFalloff::Linear, 20.0)
        );
        assert_eq!((l.shadow_colour, l.shadow_strength), ([1.0, 0.0, 0.0], 0.5));
        assert_eq!(look_at(&scene, &reg, 0.0).light.ambient_colour, [0.0, 0.0, 1.0]);
        // Position takes keyframes: the lamp is at its place plus its Position then.
        let at = Address::on(lamp, SlotId::Main, "offset");
        scene.set_key(&reg, &at, 0.0, Value::Vec2([0.0, 0.0])).unwrap();
        scene.set_key(&reg, &at, 2.0, Value::Vec2([100.0, -50.0])).unwrap();
        assert_eq!(look_at(&scene, &reg, 1.0).lamps[0].place, Vec2::new(60.0, -5.0));
        let resolved = bpe_core::resolve(&scene, &reg);
        assert_eq!(lamp_place(&scene, &resolved, lamp, 2.0), Some((Vec2::new(110.0, -30.0), None)));
        // The camera's keyed shot is the Sun's box.
        let camera = crate::camera_of(&scene).unwrap();
        scene.things.get_mut(&camera).unwrap().params.set("zoom", Value::Number(2.0));
        let (lo, hi) = look_at(&scene, &reg, 0.0).sun_from.unwrap();
        assert_eq!((lo, hi), (Vec2::new(-270.0, -480.0), Vec2::new(270.0, 480.0)));
    }

    /// The Material's Takes light (R6) reaches the look, the Rock's and a Piece's, keyed in time; 1 by default.
    #[test]
    fn a_materials_takes_light_reaches_the_look() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 400.0);
        let piece = add(&mut scene, &reg, crate::things::water::PIECE, Vec2::ZERO);
        let got = look_at(&scene, &reg, 0.0);
        assert_eq!((got.rock.takes_light, got.solids[0].takes_light), (1.0, 1.0));
        let course = course_of(&scene).unwrap();
        set(&mut scene, course, SlotId::Material, "takes_light", Value::Number(0.0));
        let at = Address::on(piece, SlotId::Material, "takes_light");
        scene.set_key(&reg, &at, 0.0, Value::Number(0.0)).unwrap();
        scene.set_key(&reg, &at, 2.0, Value::Number(4.0)).unwrap();
        let got = look_at(&scene, &reg, 1.0);
        assert_eq!((got.rock.takes_light, got.solids[0].takes_light), (0.0, 2.0));
    }

    /// Flicker changes the Brightness with time, the same every time it is asked; Amount 0 leaves it.
    #[test]
    fn flicker_is_pure_in_time() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 400.0);
        let lamp = add(&mut scene, &reg, LAMP, Vec2::ZERO);
        let bright = |scene: &Scene, t: f64| look_at(scene, &reg, t).lamps[0].brightness;
        assert!((0..20).all(|k| bright(&scene, f64::from(k) * 0.07) == 1.0), "no flicker: steady");
        set(&mut scene, lamp, SlotId::Main, "flicker", Value::Number(0.8));
        let a: Vec<f32> = (0..20).map(|k| bright(&scene, f64::from(k) * 0.07)).collect();
        let b: Vec<f32> = (0..20).map(|k| bright(&scene, f64::from(k) * 0.07)).collect();
        assert_eq!(a, b, "the same each time");
        assert!(a.iter().any(|&v| v < 0.9) && a.iter().all(|&v| (0.0..=1.0).contains(&v)), "{a:?}");
        set(&mut scene, lamp, SlotId::Main, "flicker_seed", Value::Int(7));
        let c: Vec<f32> = (0..20).map(|k| bright(&scene, f64::from(k) * 0.07)).collect();
        assert_ne!(a, c, "another seed, another flicker");
    }

    /// Rides on names the moving part's owner number: its place among the enabled Pieces and Walls.
    #[test]
    fn a_lamp_rides_on_the_part_it_names() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 400.0);
        let lamp = add(&mut scene, &reg, LAMP, Vec2::ZERO);
        let first = add(&mut scene, &reg, PIECE, Vec2::new(-100.0, 0.0));
        let wall = add(&mut scene, &reg, WALL, Vec2::new(100.0, 0.0));
        let rides = |scene: &Scene| look_at(scene, &reg, 0.0).lamps[0].rides;
        assert_eq!(rides(&scene), None, "Itself: it stays");
        set(&mut scene, lamp, SlotId::Main, "rides", Value::Target(Target::Thing(wall)));
        assert_eq!(rides(&scene), Some(2));
        scene.things.get_mut(&first).unwrap().enabled = false;
        assert_eq!(rides(&scene), Some(1), "the field numbers only what is on");
        set(&mut scene, lamp, SlotId::Main, "rides", Value::Target(Target::Kind(PIECE.into())));
        assert_eq!(rides(&scene), None, "no Piece on");
    }

    /// Fix F1: a lamp is in rock where the course isn't carved, inside a Piece that isn't glass, and
    /// not inside glass or a Piece that cuts; a Sun or a lamp with Shadows off never is.
    #[test]
    fn a_lamp_in_rock_is_found() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 300.0);
        let lamp = add(&mut scene, &reg, LAMP, Vec2::ZERO);
        let piece = add(&mut scene, &reg, PIECE, Vec2::new(150.0, 0.0));
        set(&mut scene, piece, SlotId::Form, "piece", Value::Choice("pillar".into()));
        set(&mut scene, piece, SlotId::Form, "size", Value::Vec2([80.0, 80.0]));
        let in_rock_at = |scene: &mut Scene, at: Vec2| {
            scene.things.get_mut(&lamp).unwrap().transform.position = at;
            lamp_in_rock(scene, &bpe_core::resolve(scene, &reg), lamp, 0.0)
        };
        assert!(!in_rock_at(&mut scene, Vec2::ZERO), "in the room");
        assert!(in_rock_at(&mut scene, Vec2::new(0.0, -500.0)), "past the carving");
        assert!(in_rock_at(&mut scene, Vec2::new(150.0, 0.0)), "inside the piece");
        set(&mut scene, piece, SlotId::Material, "material", Value::Choice("glass".into()));
        assert!(!in_rock_at(&mut scene, Vec2::new(150.0, 0.0)), "glass lets it through");
        set(&mut scene, lamp, SlotId::Main, "shadows", Value::Bool(false));
        assert!(!in_rock_at(&mut scene, Vec2::new(0.0, -500.0)), "with Shadows off it lights through");
        set(&mut scene, lamp, SlotId::Main, "shadows", Value::Bool(true));
        set(&mut scene, lamp, SlotId::Main, "kind", Value::Choice("sun".into()));
        assert!(!in_rock_at(&mut scene, Vec2::new(0.0, -500.0)), "a Sun has no place");
    }

    /// A lamp riding on a Keyframed piece is judged where the piece has taken it: carried out of the
    /// room into rock, it is in rock then and not before.
    #[test]
    fn a_riding_lamp_is_judged_where_it_was_carried() {
        let reg = crate::registry();
        let mut scene = carved(&reg, 300.0);
        let lamp = add(&mut scene, &reg, LAMP, Vec2::new(0.0, -100.0));
        let piece = add(&mut scene, &reg, PIECE, Vec2::ZERO);
        set(&mut scene, piece, SlotId::Moves, "moves", Value::Choice("keyframed".into()));
        for (t, x) in [(0.0, 0.0), (1.0, 600.0)] {
            let a = Address { thing: piece, slot: Some(SlotId::Moves), key: "offset".into() };
            scene.set_key(&reg, &a, t, Value::Vec2([x, 0.0])).unwrap();
        }
        let a = Address { thing: piece, slot: Some(SlotId::Moves), key: "turn".into() };
        scene.set_key(&reg, &a, 0.0, Value::Number(0.0)).unwrap();
        scene.set_key(&reg, &a, 1.0, Value::Number(90.0)).unwrap();
        set(&mut scene, lamp, SlotId::Main, "rides", Value::Target(Target::Thing(piece)));
        let resolved = bpe_core::resolve(&scene, &reg);
        let carried = lamp_carried(&scene, &resolved, lamp, 1.0).unwrap();
        assert!(carried.distance(Vec2::new(700.0, 0.0)) < 1.0, "taken along and turned: {carried}");
        assert!(!lamp_in_rock(&scene, &resolved, lamp, 0.0), "in the room at the start");
        assert!(lamp_in_rock(&scene, &resolved, lamp, 1.0), "carried into rock");
    }
}
