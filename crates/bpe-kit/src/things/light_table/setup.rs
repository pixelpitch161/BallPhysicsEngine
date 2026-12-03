//! A Light scene as the light engine wants it (part 2 decision 6, part 3 decision 23): the room from the Scene settings'
//! Table, Air and Engine cards, then every enabled Piece and Volume in the list's order (earlier ones hold the place
//! where see-through pieces overlap) and every enabled Light that shines at the time asked for, all in metres with y
//! up. Things move by their Moves cards and keys (part 4, `motion`): each moving thing gets its poses across the frame's
//! shutter, and everything else is read at the middle of the shutter.
//!
//! What is drawn on top of the light (a piece's Outline and Tint) is listed in [`LightSetup::overlays`]; the engine
//! never sees it.

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bpe_core::maths::Maths;
use bpe_core::scene_fonts::SceneFont;
use bpe_core::{Color, Resolved, Scene, Settings, SimKind, SlotId, ThingId};
use bpe_light::{
    EngineSettings, Filter, Finish, Glass, Haze, Light, LightKind, LightScene, Material, Metal, Motion, Outline, Piece,
    Pose, Seg, Spectrum, Table, Tint, Wall,
};
use glam::Vec2;

use super::motion::{PosePx, Posed, Poser};
use super::{PIECE, PX_PER_M, SOURCE, VOLUME, deform, shapes, to_metres, to_px};
use crate::modules::light_table::{
    self as cards, EngineCard, ExposureCard, Fades, GlassColour, LightAirCard, LightColour, LightMaterial, LookCard,
    MaterialCard, MediumCard, OutlineWidth, ShapeCard, SourceCard, SourceKind, SpectrumCard, SwitchingCard, TableCard,
    WallKind,
};

/// Said of a Line that would let light through: a line has no inside for light to travel in.
pub const LINE_SEE_THROUGH: &str =
    "An open shape can't be glass or smoke: make it a mirror, Black or White, or give it a closed shape.";
/// Said of a pen shape with too few points or a letter that draws nothing.
pub const NOTHING_TO_DRAW: &str = "This shape has nothing to draw: a pen shape needs more points, a letter a glyph.";

/// How much of the light landing on a white wall or screen it scatters back.
const WHITE_ALBEDO: f32 = 0.8;
/// How strongly a white wall or screen glows with the light landing on it.
const WHITE_GLOW: f32 = 1.0;
/// The smallest size a light is given, in metres, so a size of 0 typed in a file can't make a light with no extent.
const LEAST_SIZE: f32 = shapes::LEAST_SIZE;
/// The engine's power for a Brightness of 1: the new Light scene's brightest light then comes out near white at the
/// stage's exposure of 1 (plan decision 11, `the_new_scene_sits_well_at_exposure_one`; measured 0.021 a Brightness of 1
/// at every picture size).
pub const POWER_PER_BRIGHTNESS: f32 = 0.02;
/// The Sun's power for a Brightness of 1, as so many beams' worth: spread across the whole table, it lights it gently
/// (a tenth of a new beam's light a metre of width) and its rays stand out in haze.
pub const SUN_BEAMS: f32 = 5.0;
/// A lamp's fade near distance when it fades Gently, in metres: `D / (D + d)` of its light is left `d` from it.
pub const FADE_GENTLY_M: f32 = 0.25;
/// A lamp's fade near distance when it fades Like a real lamp.
pub const FADE_REAL_M: f32 = 0.05;
/// Points a turn when an arc is drawn as a line through points.
const ARC_POINTS_A_TURN: f32 = 64.0;

/// What is drawn on top of a piece's light: its outline and a tint over its inside (plan decision 20).
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub thing: ThingId,
    /// Its outline's loops where it stands (screen pixels, y down; arcs at 64 points a turn).
    pub loops: Vec<Vec<Vec2>>,
    pub closed: bool,
    /// The outline's width in px of the 1080 x 1920 screen (0: none) and colour.
    pub width: f32,
    pub colour: Color,
    /// How strongly the tint covers its inside (0: none) and its colour. Only a closed shape is tinted.
    pub tint: f32,
    pub tint_colour: Color,
}

/// The light engine's table for one Light scene, and which thing each piece and light came from.
#[derive(Clone, Debug)]
pub struct LightSetup {
    pub scene: LightScene,
    /// `scene.pieces[i]` is `pieces[i]`'s.
    pub pieces: Vec<ThingId>,
    /// `scene.lights[i]` is `lights[i]`'s.
    pub lights: Vec<ThingId>,
    /// Lights switched off at this time (Switching): their markers stay, they send no light.
    pub dark: Vec<ThingId>,
    /// Things left out, and why.
    pub notes: Vec<(ThingId, &'static str)>,
    /// Outlines and tints drawn on top of the light.
    pub overlays: Vec<Overlay>,
    /// Where every Light thing (rigs too) stands at the frame's time, in the scene's order (part 4).
    pub poses: Vec<(ThingId, PosePx)>,
    /// The time the setup was read at, seconds.
    pub time: f32,
    /// A hash of everything the engine is given (every number to the bit): it changes exactly when the picture can.
    pub print: u64,
}

impl LightSetup {
    /// The setup of `scene` (resolved as `resolved`) at time 0, or `None` unless it is a Light scene.
    pub fn of(scene: &Scene, resolved: &Resolved) -> Option<LightSetup> {
        Self::of_at(scene, resolved, 0.0)
    }

    /// The setup of `scene` frozen at `time` seconds (no shutter: every thing has one pose), or `None` unless it is a
    /// Light scene. `resolved` is the scene resolved without its keys: they are applied here.
    pub fn of_at(scene: &Scene, resolved: &Resolved, time: f32) -> Option<LightSetup> {
        Self::build(scene, resolved, time, 0.0)
    }

    /// The setup of the frame at `time` seconds of a video whose frames last `frame_seconds`: the Camera's shutter
    /// opens at `time` and stays open its Shutter share of the frame, and each moving thing gets its poses across it
    /// (plan decision 15).
    pub fn of_frame(scene: &Scene, resolved: &Resolved, time: f32, frame_seconds: f32) -> Option<LightSetup> {
        let camera = scene.order.iter().copied().find(|id| resolved.things.get(id).is_some_and(|t| t.kind == "camera"));
        let shutter =
            camera.map_or(0.5, |c| card_of::<ExposureCard>(resolved, c, SlotId::Exposure, cards::EXPOSURE).shutter);
        Self::build(scene, resolved, time, shutter.clamp(0.0, 1.0) * frame_seconds.max(0.0))
    }

    /// The setup with the shutter open from `time` for `open` seconds.
    fn build(scene: &Scene, base: &Resolved, time: f32, open: f32) -> Option<LightSetup> {
        if scene.sim != SimKind::Light {
            return None;
        }
        let poser = Poser::new(scene, base);
        let middle = poser.at(time + open / 2.0);
        let keys = shutter_keys(&poser, time, open, &middle);
        let resolved = &middle.resolved;
        let root = ThingId::ROOT;
        let table: TableCard = card_of(resolved, root, SlotId::Table, cards::TABLE);
        let air: LightAirCard = card_of(resolved, root, SlotId::LightAir, cards::AIR);
        let engine: EngineCard = card_of(resolved, root, SlotId::Engine, cards::ENGINE);
        let size = crate::modules::water::SCREEN / PX_PER_M;
        let mut light = LightScene::new(Table {
            size,
            walls: [wall(table.left), wall(table.right), wall(table.bottom), wall(table.top)],
            haze: Haze { visibility: air.haze.max(0.0), thinning: air.thinning.max(0.0) },
        });
        light.engine = EngineSettings {
            colour_split: engine.split.max(0.0),
            max_events: engine.bounces.clamp(1, bpe_light::scene::MOST_EVENTS),
            scatter_bounces: engine.scatter.min(bpe_light::scene::MOST_SCATTER_BOUNCES),
        };
        let mut out = LightSetup {
            scene: light,
            pieces: Vec::new(),
            lights: Vec::new(),
            dark: Vec::new(),
            notes: Vec::new(),
            overlays: Vec::new(),
            poses: Vec::new(),
            time,
            print: 0,
        };
        out.notes.extend(middle.notes.iter().copied());
        for &id in &scene.order {
            let Some(thing) = resolved.things.get(&id) else { continue };
            let Some(posed) = keys.get(&id) else { continue };
            out.poses.push((id, posed[0]));
            let pose = engine_pose(posed[0]);
            let motion = Motion { keys: posed.iter().map(|p| engine_pose(*p)).collect() };
            match thing.kind.as_str() {
                PIECE | VOLUME => {
                    let shape: ShapeCard = card_of(resolved, id, SlotId::Form, cards::SHAPE);
                    let look: LookCard = card_of(resolved, id, SlotId::PieceLook, cards::LOOK);
                    let Some(outline) = shapes::outline_of(&shape, &scene.fonts) else {
                        out.notes.push((id, NOTHING_TO_DRAW));
                        continue;
                    };
                    let outline = match middle.deforms.get(&id) {
                        Some(changes) => deform::deform(&outline, changes),
                        None => outline,
                    };
                    let piece = if thing.kind == PIECE {
                        let card: MaterialCard = card_of(resolved, id, SlotId::Material, cards::MATERIAL);
                        if !outline.closed && card.kind.see_through() {
                            out.notes.push((id, LINE_SEE_THROUGH));
                            continue;
                        }
                        let mut piece = Piece::new(outline, material_of(&card, &look), pose);
                        piece.edge_catch = look.edge.clamp(0.0, 1.0);
                        if card.kind.glassy() && card.frost > 0.0 {
                            piece.finish = Finish::Frosted { roughness: card.frost.min(1.0) };
                        }
                        piece
                    } else {
                        if !outline.closed {
                            out.notes.push((id, LINE_SEE_THROUGH));
                            continue;
                        }
                        let card: MediumCard = card_of(resolved, id, SlotId::Medium, cards::MEDIUM);
                        let smoke = Material::Smoke { density: card.density.max(0.0), visibility: card.shows.max(0.0) };
                        Piece::new(outline, smoke, pose)
                    };
                    let mut piece = piece;
                    piece.motion = motion;
                    if look.outline != OutlineWidth::Off || look.tint > 0.0 {
                        out.overlays.push(Overlay {
                            thing: id,
                            loops: posed_loops(&piece.outline, pose),
                            closed: piece.outline.closed,
                            width: look.outline.px(),
                            colour: look.outline_colour,
                            tint: if piece.outline.closed { look.tint.clamp(0.0, 1.0) } else { 0.0 },
                            tint_colour: look.tint_colour,
                        });
                    }
                    out.scene.pieces.push(piece);
                    out.pieces.push(id);
                }
                SOURCE => {
                    let switching: SwitchingCard = card_of(resolved, id, SlotId::Switching, cards::SWITCHING);
                    if !switching.shines_at(time + open / 2.0) {
                        out.dark.push(id);
                        continue;
                    }
                    let source: SourceCard = card_of(resolved, id, SlotId::Source, cards::SOURCE);
                    let spectrum: SpectrumCard = card_of(resolved, id, SlotId::Spectrum, cards::SPECTRUM);
                    let size = middle.poses.get(&id).map_or(1.0, |p| p.size);
                    out.scene.lights.push(light_of(&source, &spectrum, posed, size));
                    out.lights.push(id);
                }
                _ => {}
            }
        }
        let mut h = DefaultHasher::new();
        format!("{:?}", out.scene).hash(&mut h);
        out.print = h.finish();
        Some(out)
    }

    /// Why thing `id` was left out, if it was.
    pub fn note_for(&self, id: ThingId) -> Option<&'static str> {
        self.notes.iter().find(|(t, _)| *t == id).map(|(_, n)| *n)
    }

    /// Piece `i`'s outline where it stands, as loops of points on the screen ([`posed_loops`]), and whether it is
    /// closed.
    pub fn outline_px(&self, i: usize) -> (Vec<Vec<Vec2>>, bool) {
        let piece = &self.scene.pieces[i];
        (posed_loops(&piece.outline, piece.motion.keys[0]), piece.outline.closed)
    }
}

/// `outline` posed at `pose`, as loops of points on the screen (pixels, y down; arcs at 64 points a turn): a new loop
/// starts wherever a segment doesn't begin where the last one ended. A closed loop doesn't repeat its first point.
pub fn posed_loops(outline: &Outline, pose: Pose) -> Vec<Vec<Vec2>> {
    let (sin, cos) = pose.angle.det_sin_cos();
    let place = |p: Vec2| to_px(pose.pos + Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * pose.scale);
    let mut loops: Vec<Vec<Vec2>> = Vec::new();
    let mut last: Option<Vec2> = None;
    for seg in &outline.segs {
        let (from, pts): (Vec2, Vec<Vec2>) = match *seg {
            Seg::Line { a, b } => (a, vec![b]),
            Seg::Arc { centre, radius, start, sweep } => {
                let steps = (sweep.abs() / std::f32::consts::TAU * ARC_POINTS_A_TURN).ceil().max(2.0) as usize;
                let at = |k: usize| {
                    let (s, c) = (start + sweep * k as f32 / steps as f32).det_sin_cos();
                    centre + Vec2::new(c, s) * radius
                };
                (at(0), (1..=steps).map(at).collect())
            }
        };
        if last.is_none_or(|l| l.distance(from) > 1e-6) {
            loops.push(vec![place(from)]);
        }
        let cur = loops.last_mut().expect("a loop was started");
        cur.extend(pts.iter().map(|p| place(*p)));
        last = pts.last().copied();
    }
    if outline.closed {
        for l in &mut loops {
            if l.len() > 1 && l[0].distance(l[l.len() - 1]) < 1e-3 {
                l.pop();
            }
        }
    }
    loops
}

/// `outline` posed at `pose` as one list of points on the screen (its loops one after another) and whether it is
/// closed: the stage's picking and drawing of simple shapes.
pub fn posed_px(outline: &Outline, pose: Pose) -> (Vec<Vec2>, bool) {
    (posed_loops(outline, pose).into_iter().flatten().collect(), outline.closed)
}

/// Where a thing at `place` (screen pixels) turned `rotation` (radians, clockwise on the screen) stands on the table.
pub fn pose_of(place: Vec2, rotation: f32) -> Pose {
    Pose { pos: to_metres(place), angle: -rotation, scale: 1.0 }
}

/// A Shape card's outline in metres (no scene fonts: the built-in and fallback fonts only).
pub fn outline_of(shape: &ShapeCard) -> Option<Outline> {
    shapes::outline_of(shape, &BTreeMap::<String, SceneFont>::new())
}

/// A card of thing `id` in `slot` if it is a `kind` card, else the card's defaults.
pub(super) fn card_of<T: Settings>(resolved: &Resolved, id: ThingId, slot: SlotId, kind: &str) -> T {
    resolved
        .things
        .get(&id)
        .and_then(|t| t.slots.get(&slot))
        .filter(|s| s.kind == kind)
        .map(|s| T::from_params(&s.params))
        .unwrap_or_default()
}

fn wall(kind: WallKind) -> Wall {
    match kind {
        WallKind::Open => Wall::Open,
        WallKind::Black => Wall::Black,
        WallKind::White => Wall::White { albedo: WHITE_ALBEDO, glow: WHITE_GLOW },
        WallKind::Mirror => Wall::Mirror,
    }
}

/// A coloured glass's filter.
pub fn filter_of(colour: GlassColour) -> Option<Filter> {
    Some(match colour {
        GlassColour::Clear => return None,
        GlassColour::Red => Filter::Red,
        GlassColour::Amber => Filter::Amber,
        GlassColour::Yellow => Filter::Yellow,
        GlassColour::Green => Filter::Green,
        GlassColour::Cyan => Filter::Cyan,
        GlassColour::Blue => Filter::Blue,
        GlassColour::Violet => Filter::Violet,
        GlassColour::Magenta => Filter::Magenta,
    })
}

/// The engine's glass for a glass kind (`None` for the rest).
pub fn glass_of(card: &MaterialCard) -> Option<Glass> {
    Some(match card.kind {
        LightMaterial::CrownGlass => Glass::Crown,
        LightMaterial::FlintGlass => Glass::Flint,
        LightMaterial::FusedQuartz => Glass::FusedQuartz,
        LightMaterial::Acrylic => Glass::Acrylic,
        LightMaterial::Water => Glass::Water,
        LightMaterial::Diamond => Glass::Diamond,
        LightMaterial::Air => Glass::Air,
        LightMaterial::CustomGlass => Glass::Custom { index: card.index.max(1.0), abbe: card.abbe.max(1.0) },
        _ => return None,
    })
}

/// A Material card (and the Look card's glow inside) as the engine's material.
pub fn material_of(card: &MaterialCard, look: &LookCard) -> Material {
    if let Some(kind) = glass_of(card) {
        let tint = match filter_of(card.colour) {
            Some(filter) if card.kind.glassy() && card.depth > 0.0 => {
                Some(Tint { filter, depth: card.depth.min(10.0) })
            }
            _ => None,
        };
        let glow_inside = if card.kind == LightMaterial::Air { 0.0 } else { look.glow.max(0.0) };
        return Material::Glass { kind, glow_inside, tint };
    }
    match card.kind {
        LightMaterial::Aluminium => Material::Mirror(Metal::Aluminium),
        LightMaterial::Gold => Material::Mirror(Metal::Gold),
        LightMaterial::HalfMirror => Material::HalfMirror { reflect: card.reflect.clamp(0.0, 1.0) },
        LightMaterial::Black => Material::Black,
        LightMaterial::White => Material::White { albedo: WHITE_ALBEDO, glow: WHITE_GLOW },
        _ => Material::Mirror(Metal::Silver),
    }
}

/// White LED light every 20 nm from 380 to 780: a blue chip's peak and its phosphor's broad yellow glow.
const LED_BULB: [f32; 21] = [
    0.0, 0.02, 0.15, 0.75, 0.85, 0.25, 0.22, 0.38, 0.52, 0.6, 0.62, 0.6, 0.52, 0.4, 0.28, 0.18, 0.11, 0.06, 0.03,
    0.015, 0.0,
];
/// A three-colour tube light: mercury's lines and its phosphors' (nm, share).
const FLUORESCENT: [(f32, f32); 8] =
    [(404.7, 0.3), (435.8, 1.0), (487.7, 0.35), (542.4, 1.6), (546.1, 1.0), (586.0, 0.35), (611.6, 1.6), (631.0, 0.4)];
/// Neon's brightest lines.
const NEON: [(f32, f32); 19] = [
    (540.1, 0.1),
    (585.2, 0.6),
    (588.2, 0.3),
    (594.5, 0.3),
    (603.0, 0.2),
    (607.4, 0.4),
    (609.6, 0.3),
    (614.3, 0.5),
    (616.4, 0.2),
    (621.7, 0.3),
    (626.6, 0.4),
    (633.4, 0.5),
    (638.3, 0.6),
    (640.2, 1.0),
    (650.6, 0.6),
    (659.9, 0.3),
    (667.8, 0.4),
    (692.9, 0.2),
    (703.2, 0.3),
];
/// A mercury lamp's lines.
const MERCURY: [(f32, f32); 5] = [(404.7, 0.4), (435.8, 1.0), (546.1, 1.2), (577.0, 0.45), (579.1, 0.5)];

/// A Spectrum card's colours as the engine's spectrum.
pub fn spectrum_of(card: &SpectrumCard) -> Spectrum {
    match card.colour {
        LightColour::Daylight => Spectrum::Daylight,
        LightColour::Sunlight => Spectrum::Blackbody(5800.0),
        LightColour::Candle => Spectrum::Blackbody(1900.0),
        LightColour::WarmBulb => Spectrum::Blackbody(2700.0),
        LightColour::Halogen => Spectrum::Blackbody(3200.0),
        LightColour::LedBulb => Spectrum::Sampled(LED_BULB.to_vec()),
        LightColour::FluorescentTube => Spectrum::Weighted(FLUORESCENT.to_vec()),
        LightColour::SodiumLamp => Spectrum::Weighted(vec![(589.0, 2.0), (589.6, 1.0)]),
        LightColour::Neon => Spectrum::Weighted(NEON.to_vec()),
        LightColour::MercuryLamp => Spectrum::Weighted(MERCURY.to_vec()),
        LightColour::RedLaser => Spectrum::Lines(vec![638.0]),
        LightColour::GreenLaser => Spectrum::Lines(vec![532.0]),
        LightColour::BlueLaser => Spectrum::Lines(vec![450.0]),
        LightColour::OneColour => Spectrum::Lines(vec![card.nm.clamp(380.0, 780.0)]),
        LightColour::Glow => Spectrum::Blackbody(card.kelvin.clamp(1000.0, 15000.0)),
    }
}

/// A Light's cards as the engine's light, standing at `place` (screen pixels) turned `rotation` (radians, clockwise
/// on the screen): a beam, laser, spotlight or sun shines along its turn, a strip or panel lies across it.
pub fn source_of(card: &SourceCard, spectrum: &SpectrumCard, place: Vec2, rotation: f32) -> Light {
    light_of(card, spectrum, &[PosePx { pos: place, turn: rotation, size: 1.0 }], 1.0)
}

/// A Light's cards as the engine's light at the poses `keys` across the shutter (the first at its opening), its width
/// and length times `size` (its Moves card's Size and Breathe; never its brightness).
pub fn light_of(card: &SourceCard, spectrum: &SpectrumCard, keys: &[PosePx], size: f32) -> Light {
    let size = size.max(0.01);
    let width = (card.width * size / PX_PER_M).max(LEAST_SIZE);
    let radius = (card.size * size / PX_PER_M).max(0.0) / 2.0;
    let length = (card.length * size / PX_PER_M).max(LEAST_SIZE);
    let rays = card.rays.clamp(1, 40);
    // Each ray's edges fade over the soft share of the ray's width.
    let soft = |w: f32| w / (2 * rays - 1) as f32 * card.soft.clamp(0.0, 1.0);
    let first = keys.first().copied().unwrap_or(PosePx::REST);
    // (A light's size is in its width and length: its poses keep a scale of 1.)
    let unscaled = |p: PosePx| engine_pose(PosePx { size: 1.0, ..p });
    let mut keys: Vec<Pose> =
        if keys.is_empty() { vec![unscaled(first)] } else { keys.iter().map(|p| unscaled(*p)).collect() };
    let mut power = card.brightness.max(0.0) * POWER_PER_BRIGHTNESS;
    let kind = match card.kind {
        SourceKind::WhiteBeam => LightKind::Beam { width, softness: soft(width), rays, enter: false },
        SourceKind::Laser => LightKind::Laser { width },
        SourceKind::Lamp => LightKind::Lamp { radius },
        SourceKind::Spotlight => LightKind::Spot {
            radius,
            half_angle: (card.cone.clamp(1.0, 179.0) / 2.0).to_radians(),
            softness: card.cone_soft.clamp(0.0, 60.0).to_radians(),
        },
        SourceKind::Strip => LightKind::Strip { length },
        SourceKind::Panel => LightKind::Panel { length },
        SourceKind::Sun => {
            // Across the whole table along its turn: as wide as the table's diagonal, started half a diagonal back
            // from the middle so every path starts outside the room and is moved to where it comes in.
            let table = crate::modules::water::SCREEN / PX_PER_M;
            let diagonal = table.length();
            for pose in &mut keys {
                let (s, c) = pose.angle.det_sin_cos();
                pose.pos = -Vec2::new(c, s) * diagonal / 2.0;
            }
            power *= SUN_BEAMS;
            LightKind::Beam { width: diagonal, softness: soft(diagonal), rays, enter: true }
        }
    };
    let fade = match (card.kind, card.fades) {
        (SourceKind::Lamp | SourceKind::Spotlight, Fades::Gently) => FADE_GENTLY_M,
        (SourceKind::Lamp | SourceKind::Spotlight, Fades::LikeARealLamp) => FADE_REAL_M,
        _ => 0.0,
    };
    Light { kind, spectrum: spectrum_of(spectrum), power, fade, motion: Motion { keys } }
}

/// A pose in the screen's pixels as the engine's, in metres with y up.
pub fn engine_pose(p: PosePx) -> Pose {
    Pose { pos: to_metres(p.pos), angle: -p.turn, scale: p.size.max(0.01) }
}

/// The most a thing may stray from the engine's straight blend between two shutter keys: half a pixel and half a
/// degree (plan decision 15).
const KEY_SLACK_PX: f32 = 0.5;
const KEY_SLACK_TURN: f32 = 0.5 * std::f32::consts::PI / 180.0;
/// The shutter is cut into at most this many pieces (17 keys).
const MOST_KEY_STEPS: usize = 16;

/// Every Light thing's poses across a shutter open from `time` for `open` seconds: one for a thing that doesn't move
/// in it, otherwise 2, 3, 5, 9 or 17 evenly spread, the fewest for which every moving thing's pose half way between two
/// keys lies within half a pixel and half a degree of the engine's straight blend.
fn shutter_keys(poser: &Poser, time: f32, open: f32, middle: &Posed) -> BTreeMap<ThingId, Vec<PosePx>> {
    let mut at: BTreeMap<usize, BTreeMap<ThingId, PosePx>> = BTreeMap::new();
    if open <= 0.0 {
        return middle.poses.iter().map(|(id, p)| (*id, vec![*p])).collect();
    }
    let mut pose_at = |k: usize| -> BTreeMap<ThingId, PosePx> {
        at.entry(k)
            .or_insert_with(|| {
                if k * 2 == MOST_KEY_STEPS {
                    middle.poses.clone()
                } else {
                    poser.at(time + open * k as f32 / MOST_KEY_STEPS as f32).poses
                }
            })
            .clone()
    };
    let first = pose_at(0);
    let mut steps = 1;
    while steps < MOST_KEY_STEPS {
        let stride = MOST_KEY_STEPS / steps;
        let mut fits = true;
        for k in (0..MOST_KEY_STEPS).step_by(stride) {
            let (a, mid, b) = (pose_at(k), pose_at(k + stride / 2), pose_at(k + stride));
            fits &= mid.iter().all(|(id, m)| match (a.get(id), b.get(id)) {
                (Some(a), Some(b)) => {
                    m.pos.distance((a.pos + b.pos) / 2.0) <= KEY_SLACK_PX
                        && (m.turn - (a.turn + b.turn) / 2.0).abs() <= KEY_SLACK_TURN
                        && (m.size - (a.size + b.size) / 2.0).abs() <= 1e-3 * m.size.abs().max(1.0)
                }
                _ => true,
            });
            if !fits {
                break;
            }
        }
        if fits {
            break;
        }
        steps *= 2;
    }
    let stride = MOST_KEY_STEPS / steps;
    let frames: Vec<BTreeMap<ThingId, PosePx>> = (0..=MOST_KEY_STEPS).step_by(stride).map(&mut pose_at).collect();
    first
        .iter()
        .map(|(id, first)| {
            let moves = frames.iter().any(|f| f.get(id).is_some_and(|p| p != first));
            let keys = if moves {
                frames.iter().map(|f| f.get(id).copied().unwrap_or(*first)).collect()
            } else {
                vec![*first]
            };
            (*id, keys)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::light_table::PieceForm;
    use crate::things::light_table::new_light_scene;
    use bpe_core::{Registry, Value};

    fn setup(scene: &Scene, reg: &Registry) -> LightSetup {
        LightSetup::of(scene, &bpe_core::resolve(scene, reg)).expect("a Light scene")
    }

    fn add(scene: &mut Scene, reg: &Registry, kind: &str, name: &str) -> ThingId {
        let id = crate::add_thing(scene, reg, kind, ThingId::ROOT).unwrap();
        scene.things.get_mut(&id).unwrap().name = name.into();
        id
    }

    fn set(scene: &mut Scene, id: ThingId, slot: SlotId, key: &str, v: Value) {
        scene.things.get_mut(&id).unwrap().slots.get_mut(&slot).unwrap().params.set(key, v);
    }

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-5
    }

    /// The prism of a new Light scene spinning at `rate` turns a minute.
    fn spinning(reg: &Registry, rate: f64) -> (Scene, ThingId) {
        let mut scene = new_light_scene(reg, "");
        let prism = scene.order.iter().copied().find(|id| scene.things[id].name == "Prism").unwrap();
        let layer = crate::things::light_table::rig_tools::add_move(
            &mut scene,
            reg,
            prism,
            crate::modules::light_table::moves::SPIN,
        )
        .unwrap();
        set(&mut scene, prism, SlotId::Moves, &bpe_core::layered_key(layer, "rate"), Value::Number(rate));
        (scene, prism)
    }

    #[test]
    fn a_moving_thing_gets_poses_across_the_shutter() {
        let reg = crate::registry();
        let (scene, prism) = spinning(&reg, 60.0);
        let resolved = bpe_core::resolve(&scene, &reg);
        let frame = LightSetup::of_frame(&scene, &resolved, 1.25, 1.0 / 60.0).unwrap();
        let at = frame.pieces.iter().position(|&p| p == prism).unwrap();
        let keys = &frame.scene.pieces[at].motion.keys;
        assert!(keys.len() > 1, "{keys:?}");
        // The first key is the frame's moment; the last half a frame on (Shutter 0.5) at a turn a second.
        let turned = |t: f32| -(t * std::f32::consts::TAU);
        let wrap = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        assert!(wrap(keys[0].angle - turned(1.25)).abs() < 1e-4, "{keys:?}");
        assert!(wrap(keys.last().unwrap().angle - turned(1.25 + 0.5 / 60.0)).abs() < 1e-4);
        // The beam stands still: one key. The poses list has the frame's moment.
        assert_eq!(frame.scene.lights[0].motion.keys.len(), 1);
        assert!(frame.poses.iter().any(|(id, p)| *id == prism && (p.turn - 1.25 * std::f32::consts::TAU).abs() < 1e-3));
        // Shutter 0: one key.
        let mut closed = scene.clone();
        let camera = closed.order.iter().copied().find(|id| closed.things[id].kind == "camera").unwrap();
        set(&mut closed, camera, SlotId::Exposure, "shutter", Value::Number(0.0));
        let r = bpe_core::resolve(&closed, &reg);
        let frame = LightSetup::of_frame(&closed, &r, 1.25, 1.0 / 60.0).unwrap();
        assert_eq!(frame.scene.pieces[at].motion.keys.len(), 1);
        // A frozen moment (the probe's) has one key too, and a still scene's prints match at any time.
        assert_eq!(LightSetup::of_at(&scene, &resolved, 1.25).unwrap().scene.pieces[at].motion.keys.len(), 1);
        let still = new_light_scene(&reg, "");
        let r = bpe_core::resolve(&still, &reg);
        assert_eq!(
            LightSetup::of_at(&still, &r, 0.0).unwrap().print,
            LightSetup::of_at(&still, &r, 3.0).unwrap().print
        );
    }

    #[test]
    fn a_keyed_shape_number_reaches_the_engine_mid_shutter() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order.iter().copied().find(|id| scene.things[id].name == "Prism").unwrap();
        let a = bpe_core::Address::on(prism, SlotId::Form, "size");
        scene.set_key(&reg, &a, 0.0, Value::Number(192.0)).unwrap();
        scene.set_key(&reg, &a, 1.0, Value::Number(384.0)).unwrap();
        // A straight key: the shutter's middle at 0.25 + 0.5 frame of a 1 s frame is 0.5 s: size 288.
        let mut straight = scene.tracks[&a].clone();
        for k in &mut straight.keys {
            k.ease = bpe_core::Ease::Linear;
        }
        scene.tracks.insert(a, straight);
        let resolved = bpe_core::resolve(&scene, &reg);
        let frame = LightSetup::of_frame(&scene, &resolved, 0.25, 1.0).unwrap();
        let at = frame.pieces.iter().position(|&p| p == prism).unwrap();
        let want = outline_of(&ShapeCard { size: 288.0, ..Default::default() }).unwrap();
        assert_eq!(frame.scene.pieces[at].outline, want);
    }

    #[test]
    fn only_a_light_scene_has_a_setup() {
        let reg = crate::registry();
        let water = crate::things::water::new_water_scene(&reg, "");
        assert!(LightSetup::of(&water, &bpe_core::resolve(&water, &reg)).is_none());
    }

    #[test]
    fn a_light_is_placed_in_metres_and_turned_the_engines_way() {
        let reg = crate::registry();
        let setup = setup(&new_light_scene(&reg, ""), &reg);
        assert_eq!(setup.scene.lights.len(), 1);
        let pose = setup.scene.lights[0].motion.keys[0];
        assert!(close(pose.pos, Vec2::new(-0.25, -0.1)), "{pose:?}");
        assert!((pose.angle - 20f32.to_radians()).abs() < 1e-6, "{pose:?}");
        assert!(close(setup.scene.table.size, Vec2::new(0.5625, 1.0)));
    }

    #[test]
    fn outlines_are_the_cards_shapes() {
        let shape = |form, size, width, height, thickness| {
            outline_of(&ShapeCard { form, size, width, height, thickness, ..Default::default() }).unwrap()
        };
        let prism = shape(PieceForm::Prism, 192.0, 0.0, 0.0, 0.0);
        let want = Outline::regular(3, 0.1 / 3f32.sqrt(), std::f32::consts::FRAC_PI_2);
        let corners = |o: &Outline| -> Vec<Vec2> {
            o.segs.iter().map(|s| if let Seg::Line { a, .. } = s { *a } else { Vec2::NAN }).collect()
        };
        for (a, b) in corners(&prism).iter().zip(corners(&want)) {
            assert!(close(*a, b), "{prism:?}");
        }
        assert_eq!(shape(PieceForm::Block, 0.0, 384.0, 192.0, 0.0), Outline::rect(0.2, 0.1));
        assert_eq!(shape(PieceForm::Ball, 192.0, 0.0, 0.0, 0.0), Outline::circle(0.05));
        assert_eq!(shape(PieceForm::Lens, 192.0, 0.0, 0.0, 300.0), Outline::biconvex(0.1, 0.9 * 0.1));
        let line = shape(PieceForm::Line, 192.0, 0.0, 0.0, 0.0);
        assert_eq!(line, Outline::line(Vec2::new(-0.05, 0.0), Vec2::new(0.05, 0.0)));
        assert!(!line.closed);
        let area = |o: &Outline| {
            let pts: Vec<Vec2> = o
                .segs
                .iter()
                .flat_map(|s| match *s {
                    Seg::Line { a, .. } => vec![a],
                    Seg::Arc { centre, radius, start, sweep } => (0..64)
                        .map(|k| {
                            let (s, c) = (start + sweep * k as f32 / 64.0).det_sin_cos();
                            centre + Vec2::new(c, s) * radius
                        })
                        .collect(),
                })
                .collect();
            (0..pts.len()).map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()])).sum::<f32>() / 2.0
        };
        for form in [PieceForm::Prism, PieceForm::Block, PieceForm::Ball, PieceForm::Lens] {
            let o = shape(form, 192.0, 384.0, 192.0, 60.0);
            assert!(o.closed && area(&o) > 0.0, "{form:?} runs anticlockwise");
        }
        let flat = shape(PieceForm::Ball, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(flat, Outline::circle(LEAST_SIZE / 2.0), "a size of 0 still has an extent");
    }

    #[test]
    fn cards_become_the_engines_numbers() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let root = ThingId::ROOT;
        set(&mut scene, root, SlotId::Table, "left", Value::Choice("open".into()));
        set(&mut scene, root, SlotId::Table, "right", Value::Choice("white".into()));
        set(&mut scene, root, SlotId::Table, "top", Value::Choice("mirror".into()));
        set(&mut scene, root, SlotId::LightAir, "haze", Value::Number(2.5));
        set(&mut scene, root, SlotId::LightAir, "thinning", Value::Number(0.3));
        set(&mut scene, root, SlotId::Engine, "bounces", Value::Int(600));
        set(&mut scene, root, SlotId::Engine, "scatter", Value::Int(5));
        set(&mut scene, root, SlotId::Engine, "split", Value::Number(2.0));
        let s = setup(&scene, &reg).scene;
        assert_eq!(s.table.walls, [Wall::Open, Wall::White { albedo: 0.8, glow: 1.0 }, Wall::Black, Wall::Mirror]);
        assert_eq!(s.table.haze, Haze { visibility: 2.5, thinning: 0.3 });
        assert_eq!(s.engine, EngineSettings { colour_split: 2.0, max_events: 512, scatter_bounces: 5 });

        let glass = |kind| Material::Glass { kind, glow_inside: 0.0, tint: None };
        let want = [
            ("crown_glass", glass(Glass::Crown)),
            ("flint_glass", glass(Glass::Flint)),
            ("fused_quartz", glass(Glass::FusedQuartz)),
            ("acrylic", glass(Glass::Acrylic)),
            ("water", glass(Glass::Water)),
            ("diamond", glass(Glass::Diamond)),
            ("air", glass(Glass::Air)),
            ("custom_glass", glass(Glass::Custom { index: 1.7, abbe: 30.0 })),
            ("silver", Material::Mirror(Metal::Silver)),
            ("aluminium", Material::Mirror(Metal::Aluminium)),
            ("gold", Material::Mirror(Metal::Gold)),
            ("half_mirror", Material::HalfMirror { reflect: 0.5 }),
            ("black", Material::Black),
            ("white", Material::White { albedo: 0.8, glow: 1.0 }),
        ];
        let prism = scene.order[3];
        set(&mut scene, prism, SlotId::Material, "index", Value::Number(1.7));
        set(&mut scene, prism, SlotId::Material, "abbe", Value::Number(30.0));
        for (choice, material) in want {
            set(&mut scene, prism, SlotId::Material, "kind", Value::Choice(choice.into()));
            assert_eq!(setup(&scene, &reg).scene.pieces[0].material, material, "{choice}");
        }

        let beam = scene.order[2];
        let spectra = [
            ("daylight", Spectrum::Daylight),
            ("one_colour", Spectrum::Lines(vec![450.0])),
            ("glow", Spectrum::Blackbody(5000.0)),
            ("candle", Spectrum::Blackbody(1900.0)),
            ("green_laser", Spectrum::Lines(vec![532.0])),
            ("sodium_lamp", Spectrum::Weighted(vec![(589.0, 2.0), (589.6, 1.0)])),
            ("led_bulb", Spectrum::Sampled(LED_BULB.to_vec())),
        ];
        set(&mut scene, beam, SlotId::Spectrum, "nm", Value::Number(450.0));
        set(&mut scene, beam, SlotId::Spectrum, "kelvin", Value::Number(5000.0));
        for (choice, spectrum) in spectra {
            set(&mut scene, beam, SlotId::Spectrum, "colour", Value::Choice(choice.into()));
            assert_eq!(setup(&scene, &reg).scene.lights[0].spectrum, spectrum, "{choice}");
        }

        set(&mut scene, beam, SlotId::Source, "width", Value::Number(96.0));
        set(&mut scene, beam, SlotId::Source, "soft", Value::Number(0.25));
        set(&mut scene, beam, SlotId::Source, "brightness", Value::Number(3.0));
        let l = &setup(&scene, &reg).scene.lights[0];
        assert_eq!(l.kind, LightKind::Beam { width: 0.05, softness: 0.05 * 0.25, rays: 1, enter: false });
        assert_eq!(l.power, 3.0 * POWER_PER_BRIGHTNESS);
        set(&mut scene, beam, SlotId::Source, "kind", Value::Choice("laser".into()));
        assert_eq!(setup(&scene, &reg).scene.lights[0].kind, LightKind::Laser { width: 0.05 });
        set(&mut scene, beam, SlotId::Source, "kind", Value::Choice("lamp".into()));
        set(&mut scene, beam, SlotId::Source, "size", Value::Number(48.0));
        assert_eq!(setup(&scene, &reg).scene.lights[0].kind, LightKind::Lamp { radius: 0.0125 });

        let smoke = add(&mut scene, &reg, VOLUME, "Smoke");
        set(&mut scene, smoke, SlotId::Medium, "density", Value::Number(12.0));
        set(&mut scene, smoke, SlotId::Medium, "shows", Value::Number(4.0));
        let s = setup(&scene, &reg).scene;
        assert_eq!(s.pieces[1].material, Material::Smoke { density: 12.0, visibility: 4.0 });
    }

    #[test]
    fn the_list_order_is_kept() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order[3];
        scene.things.get_mut(&prism).unwrap().enabled = false;
        let tank = add(&mut scene, &reg, PIECE, "Tank");
        let ball = add(&mut scene, &reg, PIECE, "Ball");
        set(&mut scene, ball, SlotId::Form, "form", Value::Choice("ball".into()));
        // The ball moved above the tank in the list.
        let at = scene.order.iter().position(|&t| t == ball).unwrap();
        scene.order.remove(at);
        let tank_at = scene.order.iter().position(|&t| t == tank).unwrap();
        scene.order.insert(tank_at, ball);
        let setup = setup(&scene, &reg);
        assert_eq!(setup.pieces, [ball, tank], "the switched-off prism is left out");
        assert_eq!(setup.scene.pieces[0].outline, Outline::circle(260.0 / PX_PER_M / 2.0));
    }

    #[test]
    fn a_see_through_line_is_left_out_and_says_why() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let glass = add(&mut scene, &reg, PIECE, "Glass line");
        set(&mut scene, glass, SlotId::Form, "form", Value::Choice("line".into()));
        let smoke = add(&mut scene, &reg, VOLUME, "Smoke line");
        set(&mut scene, smoke, SlotId::Form, "form", Value::Choice("line".into()));
        let mirror = add(&mut scene, &reg, PIECE, "Mirror");
        set(&mut scene, mirror, SlotId::Form, "form", Value::Choice("line".into()));
        set(&mut scene, mirror, SlotId::Material, "kind", Value::Choice("silver".into()));
        let setup = setup(&scene, &reg);
        assert_eq!(setup.pieces, [scene.order[3], mirror]);
        assert_eq!(setup.note_for(glass), Some(LINE_SEE_THROUGH));
        assert_eq!(setup.note_for(smoke), Some(LINE_SEE_THROUGH));
        assert_eq!(setup.note_for(mirror), None);
    }

    #[test]
    fn an_outline_is_drawn_where_its_piece_stands() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order[3];
        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("block".into()));
        set(&mut scene, prism, SlotId::Form, "width", Value::Number(200.0));
        set(&mut scene, prism, SlotId::Form, "height", Value::Number(100.0));
        let t = &mut scene.things.get_mut(&prism).unwrap().transform;
        t.position = Vec2::new(300.0, -400.0);
        t.rotation = std::f32::consts::FRAC_PI_2;
        let (loops, closed) = setup(&scene, &reg).outline_px(0);
        assert!(closed && loops.len() == 1);
        let points = &loops[0];
        assert_eq!(points.len(), 4);
        // Turned a quarter clockwise on the screen, the 200 wide block stands 200 tall.
        let (lo, hi) = points.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        assert!(lo.distance(Vec2::new(250.0, -500.0)) < 0.01 && hi.distance(Vec2::new(350.0, -300.0)) < 0.01);

        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("ball".into()));
        let (loops, closed) = setup(&scene, &reg).outline_px(0);
        let points = &loops[0];
        assert!(closed && points.len() == 64, "{}", points.len());
        assert!(points.iter().all(|p| (p.distance(Vec2::new(300.0, -400.0)) - 130.0).abs() < 0.01));
    }

    #[test]
    fn the_new_lights_become_the_engines() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let beam = scene.order[2];
        let set_kind = |scene: &mut Scene, k: &str| set(scene, beam, SlotId::Source, "kind", Value::Choice(k.into()));
        set(&mut scene, beam, SlotId::Source, "size", Value::Number(48.0));
        set(&mut scene, beam, SlotId::Source, "cone", Value::Number(30.0));
        set(&mut scene, beam, SlotId::Source, "cone_soft", Value::Number(10.0));
        set(&mut scene, beam, SlotId::Source, "length", Value::Number(192.0));
        set_kind(&mut scene, "spotlight");
        let l = setup(&scene, &reg).scene.lights[0].clone();
        let LightKind::Spot { radius, half_angle, softness } = l.kind else { panic!("{l:?}") };
        assert!((radius - 0.0125).abs() < 1e-7 && (half_angle - 15f32.to_radians()).abs() < 1e-6);
        assert!((softness - 10f32.to_radians()).abs() < 1e-6 && l.fade == 0.0);
        set(&mut scene, beam, SlotId::Source, "fades", Value::Choice("like_a_real_lamp".into()));
        assert_eq!(setup(&scene, &reg).scene.lights[0].fade, FADE_REAL_M);
        set_kind(&mut scene, "strip");
        let l = setup(&scene, &reg).scene.lights[0].clone();
        assert_eq!((l.kind, l.fade), (LightKind::Strip { length: 0.1 }, 0.0), "only lamps and spotlights fade");
        set_kind(&mut scene, "panel");
        assert_eq!(setup(&scene, &reg).scene.lights[0].kind, LightKind::Panel { length: 0.1 });
        // Rays: each ray's edges fade over its own width's soft share.
        set_kind(&mut scene, "white_beam");
        set(&mut scene, beam, SlotId::Source, "rays", Value::Int(3));
        set(&mut scene, beam, SlotId::Source, "width", Value::Number(96.0));
        set(&mut scene, beam, SlotId::Source, "soft", Value::Number(0.1));
        let l = setup(&scene, &reg).scene.lights[0].clone();
        assert_eq!(l.kind, LightKind::Beam { width: 0.05, softness: 0.05 / 5.0 * 0.1, rays: 3, enter: false });
        // The sun: across the whole table along its turn, from outside the room.
        set_kind(&mut scene, "sun");
        let l = setup(&scene, &reg).scene.lights[0].clone();
        let diagonal = Vec2::new(0.5625, 1.0).length();
        let LightKind::Beam { width, rays: 3, enter: true, .. } = l.kind else { panic!("{l:?}") };
        assert!((width - diagonal).abs() < 1e-6);
        let pose = l.motion.keys[0];
        let along = Vec2::new(pose.angle.det_cos(), pose.angle.det_sin());
        assert!(close(pose.pos, -along * diagonal / 2.0), "{pose:?}");
        assert!((l.power - SUN_BEAMS * POWER_PER_BRIGHTNESS).abs() < 1e-7);
    }

    #[test]
    fn switching_leaves_a_dark_light_out() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let beam = scene.order[2];
        set(&mut scene, beam, SlotId::Switching, "mode", Value::Choice("off_then_on".into()));
        set(&mut scene, beam, SlotId::Switching, "at", Value::Number(2.0));
        let resolved = bpe_core::resolve(&scene, &reg);
        let early = LightSetup::of_at(&scene, &resolved, 1.0).unwrap();
        assert!(early.scene.lights.is_empty() && early.dark == [beam]);
        let late = LightSetup::of_at(&scene, &resolved, 2.5).unwrap();
        assert_eq!((late.lights.as_slice(), late.dark.len()), ([beam].as_slice(), 0));
        assert_ne!(early.print, late.print);
        assert_eq!(late.time, 2.5);
    }

    #[test]
    fn colour_frost_and_the_look_reach_the_engine() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order[3];
        set(&mut scene, prism, SlotId::Material, "colour", Value::Choice("green".into()));
        set(&mut scene, prism, SlotId::Material, "depth", Value::Number(2.0));
        set(&mut scene, prism, SlotId::Material, "frost", Value::Number(0.3));
        set(&mut scene, prism, SlotId::PieceLook, "edge", Value::Number(0.4));
        set(&mut scene, prism, SlotId::PieceLook, "glow", Value::Number(3.0));
        let p = setup(&scene, &reg).scene.pieces[0].clone();
        let tint = Some(Tint { filter: Filter::Green, depth: 2.0 });
        assert_eq!(p.material, Material::Glass { kind: Glass::Flint, glow_inside: 3.0, tint });
        assert_eq!((p.finish, p.edge_catch), (Finish::Frosted { roughness: 0.3 }, 0.4));
        // Mirrors can't be coloured or frosted.
        set(&mut scene, prism, SlotId::Material, "kind", Value::Choice("gold".into()));
        let p = setup(&scene, &reg).scene.pieces[0].clone();
        assert_eq!((p.material, p.finish), (Material::Mirror(Metal::Gold), Finish::Smooth));
    }

    #[test]
    fn outlines_and_tints_are_drawn_on_top_not_lit() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order[3];
        let plain = setup(&scene, &reg);
        assert!(plain.overlays.is_empty());
        set(&mut scene, prism, SlotId::PieceLook, "outline", Value::Choice("thick".into()));
        set(&mut scene, prism, SlotId::PieceLook, "tint", Value::Number(0.3));
        let s = setup(&scene, &reg);
        assert_eq!(s.print, plain.print, "the engine's scene is the same");
        let o = &s.overlays[0];
        assert_eq!((o.thing, o.width, o.tint, o.closed), (prism, 5.0, 0.3, true));
        assert_eq!(o.loops, s.outline_px(0).0);
        // A ring has two loops: its outside and its hole.
        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("ring".into()));
        assert_eq!(setup(&scene, &reg).overlays[0].loops.len(), 2);
        // An open mirror has an outline and no tint.
        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("curved_line".into()));
        set(&mut scene, prism, SlotId::Material, "kind", Value::Choice("silver".into()));
        let o = setup(&scene, &reg).overlays[0].clone();
        assert!(!o.closed && o.tint == 0.0 && o.width == 5.0);
    }

    #[test]
    fn a_shape_with_nothing_to_draw_is_left_out() {
        let reg = crate::registry();
        let mut scene = new_light_scene(&reg, "");
        let prism = scene.order[3];
        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("pen".into()));
        let s = setup(&scene, &reg);
        assert!(s.pieces.is_empty() && s.note_for(prism) == Some(NOTHING_TO_DRAW));
        set(&mut scene, prism, SlotId::Form, "points", Value::Points(vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]]));
        assert_eq!(setup(&scene, &reg).pieces, [prism]);
        set(&mut scene, prism, SlotId::Form, "closed", Value::Bool(false));
        let s = setup(&scene, &reg);
        assert_eq!(s.note_for(prism), Some(LINE_SEE_THROUGH), "an open glass pen shape");
    }
}
