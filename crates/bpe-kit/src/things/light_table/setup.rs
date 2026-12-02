//! A Light scene as the light engine wants it (plan decision 6): the room from the Scene settings' Table, Air and
//! Engine cards, then every enabled Piece and Volume in the list's order (earlier ones hold the place where see-through
//! pieces overlap) and every enabled Light, all in metres with y up. Nothing moves yet (motion is part 4), so the scene
//! is read once, at time 0.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bpe_core::maths::Maths;
use bpe_core::{Resolved, Scene, Settings, SimKind, SlotId, ThingId};
use bpe_light::{
    EngineSettings, Glass, Haze, Light, LightKind, LightScene, Material, Metal, Motion, Outline, Piece, Pose, Seg,
    Spectrum, Table, Wall,
};
use glam::Vec2;

use super::{PIECE, PX_PER_M, SOURCE, VOLUME, to_metres, to_px};
use crate::modules::light_table::{
    self as cards, EngineCard, LightAirCard, LightColour, LightMaterial, MaterialCard, MediumCard, PieceForm,
    ShapeCard, SourceCard, SourceKind, SpectrumCard, TableCard, WallKind,
};

/// Said of a Line that would let light through: a line has no inside for light to travel in.
pub const LINE_SEE_THROUGH: &str =
    "A line can't be glass or smoke: make it a Mirror, Black or White, or give it another shape.";

/// How much of the light landing on a white wall or screen it scatters back.
const WHITE_ALBEDO: f32 = 0.8;
/// How strongly a white wall or screen glows with the light landing on it.
const WHITE_GLOW: f32 = 1.0;
/// The smallest size an outline or a light is given, in metres, so a size of 0 typed in a file can't make a piece
/// with no extent.
const LEAST_SIZE: f32 = 1e-5;
/// The engine's power for a Brightness of 1: the new Light scene's brightest light then comes out near white at the
/// stage's exposure of 1 (plan decision 11, `the_new_scene_sits_well_at_exposure_one`; measured 0.021 a Brightness of 1
/// at every picture size).
pub const POWER_PER_BRIGHTNESS: f32 = 0.02;
/// Points a turn when an arc is drawn as a line through points.
const ARC_POINTS_A_TURN: f32 = 64.0;

/// The light engine's table for one Light scene, and which thing each piece and light came from.
#[derive(Clone, Debug)]
pub struct LightSetup {
    pub scene: LightScene,
    /// `scene.pieces[i]` is `pieces[i]`'s.
    pub pieces: Vec<ThingId>,
    /// `scene.lights[i]` is `lights[i]`'s.
    pub lights: Vec<ThingId>,
    /// Things left out, and why.
    pub notes: Vec<(ThingId, &'static str)>,
    /// A hash of everything the engine is given (every number to the bit): it changes exactly when the picture can.
    pub print: u64,
}

impl LightSetup {
    /// The setup of `scene` (resolved as `resolved`), or `None` unless it is a Light scene.
    pub fn of(scene: &Scene, resolved: &Resolved) -> Option<LightSetup> {
        if scene.sim != SimKind::Light {
            return None;
        }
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
        let (mut pieces, mut lights, mut notes) = (Vec::new(), Vec::new(), Vec::new());
        for &id in &scene.order {
            let (Some(thing), Some(saved)) = (resolved.things.get(&id), scene.things.get(&id)) else { continue };
            let pose = pose_of(saved.transform.position, saved.transform.rotation);
            match thing.kind.as_str() {
                PIECE | VOLUME => {
                    let shape: ShapeCard = card_of(resolved, id, SlotId::Form, cards::SHAPE);
                    let material = if thing.kind == PIECE {
                        let card: MaterialCard = card_of(resolved, id, SlotId::Material, cards::MATERIAL);
                        if shape.form == PieceForm::Line && card.kind.see_through() {
                            notes.push((id, LINE_SEE_THROUGH));
                            continue;
                        }
                        material_of(&card)
                    } else {
                        if shape.form == PieceForm::Line {
                            notes.push((id, LINE_SEE_THROUGH));
                            continue;
                        }
                        let card: MediumCard = card_of(resolved, id, SlotId::Medium, cards::MEDIUM);
                        Material::Smoke { density: card.density.max(0.0), visibility: card.shows.max(0.0) }
                    };
                    light.pieces.push(Piece::new(outline_of(&shape), material, pose));
                    pieces.push(id);
                }
                SOURCE => {
                    let source: SourceCard = card_of(resolved, id, SlotId::Source, cards::SOURCE);
                    let spectrum: SpectrumCard = card_of(resolved, id, SlotId::Spectrum, cards::SPECTRUM);
                    light.lights.push(source_of(
                        &source,
                        &spectrum,
                        saved.transform.position,
                        saved.transform.rotation,
                    ));
                    lights.push(id);
                }
                _ => {}
            }
        }
        let mut h = DefaultHasher::new();
        format!("{light:?}").hash(&mut h);
        Some(LightSetup { scene: light, pieces, lights, notes, print: h.finish() })
    }

    /// Why thing `id` was left out, if it was.
    pub fn note_for(&self, id: ThingId) -> Option<&'static str> {
        self.notes.iter().find(|(t, _)| *t == id).map(|(_, n)| *n)
    }

    /// Piece `i`'s outline where it stands, as points on the screen ([`posed_px`]).
    pub fn outline_px(&self, i: usize) -> (Vec<Vec2>, bool) {
        let piece = &self.scene.pieces[i];
        posed_px(&piece.outline, piece.motion.keys[0])
    }
}

/// `outline` posed at `pose`, as points on the screen (pixels, y down; arcs at 64 points a turn), and whether it is
/// closed (the last point then joins the first).
pub fn posed_px(outline: &Outline, pose: Pose) -> (Vec<Vec2>, bool) {
    let (sin, cos) = pose.angle.det_sin_cos();
    let place = |p: Vec2| to_px(pose.pos + Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) * pose.scale);
    let mut points = Vec::new();
    for seg in &outline.segs {
        match *seg {
            Seg::Line { a, b } => {
                if points.is_empty() {
                    points.push(place(a));
                }
                points.push(place(b));
            }
            Seg::Arc { centre, radius, start, sweep } => {
                let steps = (sweep.abs() / std::f32::consts::TAU * ARC_POINTS_A_TURN).ceil().max(2.0) as usize;
                let first = if points.is_empty() { 0 } else { 1 };
                for k in first..=steps {
                    let (s, c) = (start + sweep * k as f32 / steps as f32).det_sin_cos();
                    points.push(place(centre + Vec2::new(c, s) * radius));
                }
            }
        }
    }
    let closed = outline.closed;
    if closed && points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-3 {
        points.pop();
    }
    (points, closed)
}

/// Where a thing at `place` (screen pixels) turned `rotation` (radians, clockwise on the screen) stands on the table.
pub fn pose_of(place: Vec2, rotation: f32) -> Pose {
    Pose { pos: to_metres(place), angle: -rotation, scale: 1.0 }
}

/// A card of thing `id` in `slot` if it is a `kind` card, else the card's defaults.
fn card_of<T: Settings>(resolved: &Resolved, id: ThingId, slot: SlotId, kind: &str) -> T {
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

fn material_of(card: &MaterialCard) -> Material {
    let glass = |kind| Material::Glass { kind, glow_inside: 0.0 };
    match card.kind {
        LightMaterial::CrownGlass => glass(Glass::Crown),
        LightMaterial::FlintGlass => glass(Glass::Flint),
        LightMaterial::Water => glass(Glass::Water),
        LightMaterial::Air => glass(Glass::Air),
        LightMaterial::CustomGlass => glass(Glass::Custom { index: card.index.max(1.0), abbe: card.abbe.max(1.0) }),
        LightMaterial::Mirror => Material::Mirror(Metal::Silver),
        LightMaterial::Black => Material::Black,
        LightMaterial::White => Material::White { albedo: WHITE_ALBEDO, glow: WHITE_GLOW },
    }
}

/// A Shape card's outline in metres in the piece's own frame (y up, closed ones anticlockwise, the middle at 0).
pub fn outline_of(shape: &ShapeCard) -> Outline {
    let m = |px: f32| (px / PX_PER_M).max(LEAST_SIZE);
    match shape.form {
        PieceForm::Prism => Outline::regular(3, m(shape.size) / 3f32.sqrt(), std::f32::consts::FRAC_PI_2),
        PieceForm::Block => Outline::rect(m(shape.width), m(shape.height)),
        PieceForm::Ball => Outline::circle(m(shape.size) / 2.0),
        PieceForm::Lens => {
            let across = m(shape.size);
            Outline::biconvex(across, m(shape.thickness).min(0.9 * across))
        }
        PieceForm::Line => {
            let half = m(shape.size) / 2.0;
            Outline::line(Vec2::new(-half, 0.0), Vec2::new(half, 0.0))
        }
    }
}

/// A Light's cards as the engine's light, standing at `place` (screen pixels) turned `rotation` (radians, clockwise
/// on the screen): a beam or laser shines along its turn.
pub fn source_of(card: &SourceCard, spectrum: &SpectrumCard, place: Vec2, rotation: f32) -> Light {
    let width = (card.width / PX_PER_M).max(LEAST_SIZE);
    let kind = match card.kind {
        SourceKind::WhiteBeam => LightKind::Beam { width, softness: width * card.soft.clamp(0.0, 1.0) },
        SourceKind::Laser => LightKind::Laser { width },
        SourceKind::Lamp => LightKind::Lamp { radius: (card.size / PX_PER_M).max(0.0) / 2.0 },
    };
    let spectrum = match spectrum.colour {
        LightColour::Daylight => Spectrum::Daylight,
        LightColour::Line => Spectrum::Lines(vec![spectrum.nm.clamp(380.0, 780.0)]),
        LightColour::Glow => Spectrum::Blackbody(spectrum.kelvin.clamp(1000.0, 15000.0)),
    };
    Light {
        kind,
        spectrum,
        power: card.brightness.max(0.0) * POWER_PER_BRIGHTNESS,
        motion: Motion::still(pose_of(place, rotation)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let shape = |form, size, width, height, thickness| ShapeCard { form, size, width, height, thickness };
        let prism = outline_of(&shape(PieceForm::Prism, 192.0, 0.0, 0.0, 0.0));
        assert_eq!(prism, Outline::regular(3, 0.1 / 3f32.sqrt(), std::f32::consts::FRAC_PI_2));
        assert_eq!(outline_of(&shape(PieceForm::Block, 0.0, 384.0, 192.0, 0.0)), Outline::rect(0.2, 0.1));
        assert_eq!(outline_of(&shape(PieceForm::Ball, 192.0, 0.0, 0.0, 0.0)), Outline::circle(0.05));
        assert_eq!(outline_of(&shape(PieceForm::Lens, 192.0, 0.0, 0.0, 300.0)), Outline::biconvex(0.1, 0.9 * 0.1));
        let line = outline_of(&shape(PieceForm::Line, 192.0, 0.0, 0.0, 0.0));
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
            let o = outline_of(&shape(form, 192.0, 384.0, 192.0, 60.0));
            assert!(o.closed && area(&o) > 0.0, "{form:?} runs anticlockwise");
        }
        let flat = outline_of(&shape(PieceForm::Ball, 0.0, 0.0, 0.0, 0.0));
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

        let want = [
            ("crown_glass", Material::Glass { kind: Glass::Crown, glow_inside: 0.0 }),
            ("flint_glass", Material::Glass { kind: Glass::Flint, glow_inside: 0.0 }),
            ("water", Material::Glass { kind: Glass::Water, glow_inside: 0.0 }),
            ("air", Material::Glass { kind: Glass::Air, glow_inside: 0.0 }),
            ("custom_glass", Material::Glass { kind: Glass::Custom { index: 1.7, abbe: 30.0 }, glow_inside: 0.0 }),
            ("mirror", Material::Mirror(Metal::Silver)),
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
            ("line", Spectrum::Lines(vec![450.0])),
            ("glow", Spectrum::Blackbody(5000.0)),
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
        assert_eq!(l.kind, LightKind::Beam { width: 0.05, softness: 0.05 * 0.25 });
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
        set(&mut scene, mirror, SlotId::Material, "kind", Value::Choice("mirror".into()));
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
        let (points, closed) = setup(&scene, &reg).outline_px(0);
        assert!(closed);
        assert_eq!(points.len(), 4);
        // Turned a quarter clockwise on the screen, the 200 wide block stands 200 tall.
        let (lo, hi) = points.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        assert!(lo.distance(Vec2::new(250.0, -500.0)) < 0.01 && hi.distance(Vec2::new(350.0, -300.0)) < 0.01);

        set(&mut scene, prism, SlotId::Form, "form", Value::Choice("ball".into()));
        let (points, closed) = setup(&scene, &reg).outline_px(0);
        assert!(closed && points.len() == 64, "{}", points.len());
        assert!(points.iter().all(|p| (p.distance(Vec2::new(300.0, -400.0)) - 130.0).abs() < 0.01));
    }
}
