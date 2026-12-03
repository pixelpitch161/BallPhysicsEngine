//! The ready pieces the Light stage's placing tools offer (plan decision 21): each a thing kind, a name and its cards'
//! settings, on one of six shelves (the tools Light, Glass, Mirror, Filter, Screen and Volume). A few wait for a later
//! part and show greyed. Each has a small scene that shows what it does, which the editor draws as its chip's picture.

use bpe_core::maths::Maths;
use bpe_core::{EditError, Registry, Scene, SlotId, ThingId, Value};
use glam::Vec2;

use super::{PIECE, SOURCE, VOLUME, empty_light_scene};

/// The shelf (placing tool) a ready piece is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    Light,
    Glass,
    Mirror,
    Filter,
    Screen,
    Volume,
}

/// How a ready piece's picture is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// A light alone, in the middle (shining right when it shines one way).
    Itself,
    /// A white beam `width` px wide from the left, turned `angle` degrees (up is positive), the piece turned `turn`
    /// degrees clockwise.
    Beam { width: f32, angle: f32, turn: f32 },
    /// A small lamp a little above the piece, the piece turned `turn` degrees.
    Lamp { turn: f32 },
}

/// One ready piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// A name for tests and the remembered pick.
    pub id: &'static str,
    /// The name the chip and the new thing show.
    pub name: &'static str,
    pub shelf: Shelf,
    /// The part it comes with when it isn't here yet ("Coming in part 8"); it shows greyed.
    pub later: Option<&'static str>,
    /// The thing kind it adds.
    pub kind: &'static str,
    /// Its cards' settings: the card's slot, the setting's key and its value.
    pub sets: Vec<(SlotId, &'static str, Value)>,
    /// How its picture is lit.
    pub shown: Shown,
}

/// Settings on a new thing's cards.
pub type Sets = Vec<(SlotId, &'static str, Value)>;

fn choice(slot: SlotId, key: &'static str, name: &str) -> (SlotId, &'static str, Value) {
    (slot, key, Value::Choice(name.into()))
}

fn number(slot: SlotId, key: &'static str, x: f64) -> (SlotId, &'static str, Value) {
    (slot, key, Value::Number(x))
}

fn form(name: &str) -> (SlotId, &'static str, Value) {
    choice(SlotId::Form, "form", name)
}

fn made_of(name: &str) -> (SlotId, &'static str, Value) {
    choice(SlotId::Material, "kind", name)
}

fn size(px: f64) -> (SlotId, &'static str, Value) {
    number(SlotId::Form, "size", px)
}

/// A beam from the left for a piece's picture.
const BEAM: Shown = Shown::Beam { width: 60.0, angle: 0.0, turn: 0.0 };
/// A beam from the left onto a piece turned 45° (a flat mirror sends it up).
const BEAM_AT_45: Shown = Shown::Beam { width: 30.0, angle: 0.0, turn: -45.0 };
/// A beam rising into a prism, as the new Light scene's.
const BEAM_UP: Shown = Shown::Beam { width: 30.0, angle: 20.0, turn: 0.0 };
/// A beam from the left onto a line stood upright.
const BEAM_ON_UPRIGHT: Shown = Shown::Beam { width: 60.0, angle: 0.0, turn: 90.0 };

/// Every ready piece, shelf by shelf.
pub fn all() -> Vec<Ready> {
    let ready = |id, name, shelf, kind, sets: Sets, shown| Ready { id, name, shelf, later: None, kind, sets, shown };
    let later = |id, name, shelf, kind| Ready {
        id,
        name,
        shelf,
        later: Some("Coming in part 8"),
        kind,
        sets: Vec::new(),
        shown: BEAM,
    };
    let src = |k: &str| choice(SlotId::Source, "kind", k);
    let colour = |c: &str| choice(SlotId::Spectrum, "colour", c);
    let laser = |c: &str| vec![src("laser"), number(SlotId::Source, "width", 2.0), colour(c)];
    let filter = |id, name, c: &str| {
        let sets = vec![
            form("block"),
            number(SlotId::Form, "width", 30.0),
            number(SlotId::Form, "height", 220.0),
            made_of("acrylic"),
            choice(SlotId::Material, "colour", c),
        ];
        ready(id, name, Shelf::Filter, PIECE, sets, BEAM)
    };
    use Shelf::*;
    vec![
        // Lights.
        ready("white_beam", "White beam", Light, SOURCE, Vec::new(), Shown::Itself),
        ready("red_laser", "Red laser", Light, SOURCE, laser("red_laser"), Shown::Itself),
        ready("green_laser", "Green laser", Light, SOURCE, laser("green_laser"), Shown::Itself),
        ready("blue_laser", "Blue laser", Light, SOURCE, laser("blue_laser"), Shown::Itself),
        ready("lamp", "Lamp", Light, SOURCE, vec![src("lamp")], Shown::Itself),
        ready(
            "candle",
            "Candle",
            Light,
            SOURCE,
            vec![src("lamp"), colour("candle"), choice(SlotId::Source, "fades", "like_a_real_lamp")],
            Shown::Itself,
        ),
        ready("spotlight", "Spotlight", Light, SOURCE, vec![src("spotlight"), colour("halogen")], Shown::Itself),
        ready(
            "strip_light",
            "Strip light",
            Light,
            SOURCE,
            vec![src("strip"), colour("fluorescent_tube")],
            Shown::Itself,
        ),
        ready("panel_light", "Panel light", Light, SOURCE, vec![src("panel"), colour("led_bulb")], Shown::Itself),
        ready(
            "sun",
            "Sun through a window",
            Light,
            SOURCE,
            vec![src("sun"), colour("sunlight"), (SlotId::Source, "rays", Value::Int(6))],
            Shown::Itself,
        ),
        ready(
            "beam_of_rays",
            "Beam of rays",
            Light,
            SOURCE,
            vec![number(SlotId::Source, "width", 200.0), (SlotId::Source, "rays", Value::Int(5))],
            Shown::Itself,
        ),
        ready("neon", "Neon tube", Light, SOURCE, vec![src("strip"), colour("neon")], Shown::Itself),
        ready("sodium", "Street lamp", Light, SOURCE, vec![src("lamp"), colour("sodium_lamp")], Shown::Itself),
        // Glass.
        ready("prism", "Prism", Glass, PIECE, vec![form("prism"), made_of("flint_glass")], BEAM_UP),
        ready("right_prism", "Right prism", Glass, PIECE, vec![form("right_prism"), size(200.0)], BEAM),
        ready("block", "Block", Glass, PIECE, vec![form("block")], BEAM_UP),
        ready("ball", "Ball", Glass, PIECE, vec![form("ball")], BEAM),
        ready("half_ball", "Half ball", Glass, PIECE, vec![form("half_ball")], BEAM),
        ready("lens", "Lens", Glass, PIECE, vec![form("lens")], BEAM),
        ready(
            "concave_lens",
            "Concave lens",
            Glass,
            PIECE,
            vec![form("concave_lens"), number(SlotId::Form, "thickness", 20.0)],
            BEAM,
        ),
        ready("flat_lens", "Flat lens", Glass, PIECE, vec![form("flat_lens")], BEAM),
        ready("meniscus", "Meniscus", Glass, PIECE, vec![form("meniscus")], BEAM),
        ready(
            "fresnel",
            "Fresnel lens",
            Glass,
            PIECE,
            vec![form("fresnel_lens"), size(300.0), number(SlotId::Form, "thickness", 16.0)],
            BEAM,
        ),
        ready(
            "light_pipe",
            "Light pipe",
            Glass,
            PIECE,
            vec![
                form("rod"),
                number(SlotId::Form, "width", 500.0),
                number(SlotId::Form, "height", 50.0),
                made_of("acrylic"),
            ],
            Shown::Beam { width: 20.0, angle: 8.0, turn: 0.0 },
        ),
        ready("bent_rod", "Bent rod", Glass, PIECE, vec![form("bent_rod"), size(300.0), made_of("acrylic")], BEAM),
        ready("diamond", "Diamond", Glass, PIECE, vec![form("gem"), size(220.0), made_of("diamond")], BEAM),
        ready("ring", "Ring", Glass, PIECE, vec![form("ring"), number(SlotId::Form, "thickness", 40.0)], BEAM),
        ready("oval", "Oval", Glass, PIECE, vec![form("oval")], BEAM),
        ready("drum", "Drum", Glass, PIECE, vec![form("drum")], BEAM),
        ready(
            "water_tank",
            "Water tank",
            Glass,
            PIECE,
            vec![
                form("block"),
                number(SlotId::Form, "width", 600.0),
                number(SlotId::Form, "height", 500.0),
                made_of("water"),
            ],
            Shown::Beam { width: 30.0, angle: -30.0, turn: 0.0 },
        ),
        // Mirrors.
        ready(
            "flat_mirror",
            "Flat mirror",
            Mirror,
            PIECE,
            vec![form("line"), size(200.0), made_of("silver")],
            BEAM_AT_45,
        ),
        ready(
            "curved_mirror",
            "Curved mirror",
            Mirror,
            PIECE,
            vec![form("curved_line"), size(300.0), number(SlotId::Form, "bend", 60.0), made_of("silver")],
            Shown::Beam { width: 160.0, angle: 0.0, turn: 0.0 },
        ),
        ready(
            "dish",
            "Dish",
            Mirror,
            PIECE,
            vec![form("parabola"), size(300.0), made_of("silver")],
            Shown::Beam { width: 160.0, angle: 0.0, turn: 0.0 },
        ),
        ready(
            "half_mirror",
            "Half mirror",
            Mirror,
            PIECE,
            vec![form("line"), size(200.0), made_of("half_mirror")],
            BEAM_AT_45,
        ),
        ready(
            "gold_mirror",
            "Gold mirror",
            Mirror,
            PIECE,
            vec![form("line"), size(200.0), made_of("gold")],
            BEAM_AT_45,
        ),
        ready(
            "aluminium_mirror",
            "Aluminium mirror",
            Mirror,
            PIECE,
            vec![form("line"), size(200.0), made_of("aluminium")],
            BEAM_AT_45,
        ),
        ready("mirror_ball", "Mirror ball", Mirror, PIECE, vec![form("ball"), size(160.0), made_of("silver")], BEAM),
        ready("blades", "Corner", Mirror, PIECE, vec![form("blades"), size(160.0), made_of("silver")], BEAM),
        later("grating", "Grating", Mirror, PIECE),
        later("cd", "CD", Mirror, PIECE),
        later("soap_film", "Soap film", Mirror, PIECE),
        later("corner_reflector", "Corner reflector", Mirror, PIECE),
        // Filters.
        filter("red_filter", "Red", "red"),
        filter("amber_filter", "Amber", "amber"),
        filter("yellow_filter", "Yellow", "yellow"),
        filter("green_filter", "Green", "green"),
        filter("cyan_filter", "Cyan", "cyan"),
        filter("blue_filter", "Blue", "blue"),
        filter("violet_filter", "Violet", "violet"),
        filter("magenta_filter", "Magenta", "magenta"),
        ready(
            "frosted",
            "Frosted glass",
            Filter,
            PIECE,
            vec![
                form("block"),
                number(SlotId::Form, "width", 30.0),
                number(SlotId::Form, "height", 220.0),
                number(SlotId::Material, "frost", 0.4),
            ],
            BEAM,
        ),
        // Screens.
        ready(
            "white_card",
            "White card",
            Screen,
            PIECE,
            vec![form("line"), size(300.0), made_of("white")],
            BEAM_ON_UPRIGHT,
        ),
        ready(
            "black_stop",
            "Black stop",
            Screen,
            PIECE,
            vec![form("line"), size(150.0), made_of("black")],
            BEAM_ON_UPRIGHT,
        ),
        ready(
            "slit",
            "Slit",
            Screen,
            PIECE,
            vec![form("slit"), size(300.0), number(SlotId::Form, "gap", 16.0), made_of("black")],
            BEAM,
        ),
        ready(
            "velvet",
            "Black velvet",
            Screen,
            PIECE,
            vec![
                form("block"),
                number(SlotId::Form, "width", 300.0),
                number(SlotId::Form, "height", 200.0),
                made_of("black"),
            ],
            BEAM,
        ),
        // Volumes.
        ready("smoke", "Smoke patch", Volume, VOLUME, vec![form("ball"), size(300.0)], BEAM),
        ready(
            "smoke_column",
            "Smoke column",
            Volume,
            VOLUME,
            vec![form("oval"), number(SlotId::Form, "width", 160.0), number(SlotId::Form, "height", 600.0)],
            BEAM,
        ),
        later("milky_tank", "Tank of milky water", Volume, VOLUME),
    ]
}

/// The ready pieces on `shelf`.
pub fn shelf(shelf: Shelf) -> Vec<Ready> {
    all().into_iter().filter(|r| r.shelf == shelf).collect()
}

/// The ready piece called `id`.
pub fn find(id: &str) -> Option<Ready> {
    all().into_iter().find(|r| r.id == id)
}

/// Adds `ready` under `parent` at `at` (screen pixels) turned `rotation` (radians, clockwise), named after it.
pub fn add_ready(
    scene: &mut Scene,
    reg: &Registry,
    ready: &Ready,
    at: Vec2,
    rotation: f32,
    parent: ThingId,
) -> Result<ThingId, EditError> {
    let id = crate::add_thing(scene, reg, ready.kind, parent)?;
    if let Some(thing) = scene.things.get_mut(&id) {
        thing.name = ready.name.into();
        thing.transform.position = at;
        thing.transform.rotation = rotation;
        for (slot, key, value) in &ready.sets {
            if let Some(card) = thing.slots.get_mut(slot) {
                card.params.set(key, value.clone());
            }
        }
    }
    Ok(id)
}

/// The part of the table a chip's picture shows: a square `PICTURE_PX` across round the middle.
pub const PICTURE_PX: f32 = 720.0;

/// A small Light scene that shows what `ready` does, the piece (or light) in the middle of the table; the chip's
/// picture is the middle [`PICTURE_PX`] square of it.
pub fn picture_scene(reg: &Registry, ready: &Ready) -> Scene {
    let mut scene = empty_light_scene(reg, ready.name);
    // Thin haze so the beams show; the room open, so nothing comes back from the walls.
    if let Some(air) = scene.things.get_mut(&ThingId::ROOT).and_then(|t| t.slots.get_mut(&SlotId::LightAir)) {
        air.params.set("haze", Value::Number(2.0));
    }
    if let Some(table) = scene.things.get_mut(&ThingId::ROOT).and_then(|t| t.slots.get_mut(&SlotId::Table)) {
        for wall in ["left", "right", "top", "bottom"] {
            table.params.set(wall, Value::Choice("open".into()));
        }
    }
    if ready.later.is_some() {
        return scene;
    }
    let edge = PICTURE_PX / 2.0;
    match ready.shown {
        Shown::Itself => {
            let at = match ready.kind {
                SOURCE if shines_one_way(ready) => Vec2::new(-edge * 0.8, 0.0),
                _ => Vec2::ZERO,
            };
            let _ = add_ready(&mut scene, reg, ready, at, 0.0, ThingId::ROOT);
        }
        Shown::Beam { width, angle, turn } => {
            let _ = add_ready(&mut scene, reg, ready, Vec2::ZERO, turn.to_radians(), ThingId::ROOT);
            let rise = -angle.to_radians();
            // From the picture's left edge, aimed at the middle.
            let from = Vec2::new(-edge, edge * angle.to_radians().det_tan());
            if let Ok(beam) = crate::add_thing(&mut scene, reg, SOURCE, ThingId::ROOT)
                && let Some(thing) = scene.things.get_mut(&beam)
            {
                thing.transform.position = from;
                thing.transform.rotation = rise;
                if let Some(card) = thing.slots.get_mut(&SlotId::Source) {
                    card.params.set("width", Value::Number(f64::from(width)));
                }
            }
        }
        Shown::Lamp { turn } => {
            let _ = add_ready(&mut scene, reg, ready, Vec2::ZERO, turn.to_radians(), ThingId::ROOT);
            if let Ok(lamp) = crate::add_thing(&mut scene, reg, SOURCE, ThingId::ROOT)
                && let Some(thing) = scene.things.get_mut(&lamp)
            {
                thing.transform.position = Vec2::new(0.0, -edge * 0.6);
                if let Some(card) = thing.slots.get_mut(&SlotId::Source) {
                    card.params.set("kind", Value::Choice("lamp".into()));
                }
            }
        }
    }
    scene
}

/// Whether a ready light shines one way (a beam, laser, spotlight or panel) rather than every way.
fn shines_one_way(ready: &Ready) -> bool {
    let kind = ready.sets.iter().find(|(s, k, _)| *s == SlotId::Source && *k == "kind").map(|(_, _, v)| v);
    !matches!(kind, Some(Value::Choice(k)) if k == "lamp" || k == "strip" || k == "sun")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::light_table::LightSetup;
    use std::collections::HashSet;

    #[test]
    fn every_ready_piece_is_made_whole() {
        let reg = crate::registry();
        let all = all();
        let ids: HashSet<&str> = all.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), all.len(), "ids are unique");
        for shelf in [Shelf::Light, Shelf::Glass, Shelf::Mirror, Shelf::Filter, Shelf::Screen, Shelf::Volume] {
            assert!(!super::shelf(shelf).is_empty(), "{shelf:?}");
        }
        for ready in all.iter().filter(|r| r.later.is_none()) {
            let mut scene = empty_light_scene(&reg, "");
            let id = add_ready(&mut scene, &reg, ready, Vec2::new(10.0, 20.0), 0.0, ThingId::ROOT).unwrap();
            let resolved = bpe_core::resolve(&scene, &reg);
            assert!(resolved.problems.is_empty(), "{}: {:?}", ready.id, resolved.problems);
            // Every setting it sets is one its cards have, and it reaches the engine.
            for (slot, key, _) in &ready.sets {
                let card = &scene.things[&id].slots[slot];
                let kind = reg.module(&card.kind).unwrap();
                assert!(kind.settings().iter().any(|d| d.key == *key), "{}: {slot:?} {key}", ready.id);
            }
            let setup = LightSetup::of(&scene, &resolved).unwrap();
            assert!(setup.notes.is_empty(), "{}: {:?}", ready.id, setup.notes);
            let reached = setup.pieces.contains(&id) || setup.lights.contains(&id);
            assert!(reached, "{} reaches the engine", ready.id);
        }
    }

    #[test]
    fn every_picture_scene_has_light() {
        let reg = crate::registry();
        for ready in all() {
            let scene = picture_scene(&reg, &ready);
            let setup = LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap();
            assert_eq!(setup.scene.lights.is_empty(), ready.later.is_some(), "{}", ready.id);
            assert!(setup.notes.is_empty(), "{}: {:?}", ready.id, setup.notes);
        }
    }
}
