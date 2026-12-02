//! A Sand scene's things (Sand mode S2, `docs/superpowers/plans/sand-mode/s2-editor.md`): a **Sand**
//! (one kind of sand: its Grains, Feel and Colour cards), a **Spout** (where sand pours in) and a
//! **Fill** (sand already there at the start). None has settings of its own: everything is on its
//! cards (`crate::modules::sand`), and where a Spout or a Fill is, is its own place. A Sand scene's
//! course is Water's own Course, Pieces and Walls, with only their Shape cards.

use bpe_core::{Registry, Scene, SettingDef, SimKind, SlotId, ThingId, ThingKind, Value};

use crate::modules::sand::WORLD;
use crate::things::water as course;

pub mod field;
pub mod finals;
pub mod neck;
pub mod setup;

pub use neck::{most_factor, narrowest_neck};
pub use setup::{IN_ROCK, NO_FILL_SAND, NO_SAND, SandSetup, SpoutSetup, TOO_MANY_SANDS};

/// One kind of sand.
pub const SAND: &str = "sand";
/// Where sand pours in.
pub const SPOUT: &str = "sand_spout";
/// Sand already there at the start.
pub const FILL: &str = "sand_fill";

/// Every Sand thing kind's id, in the order the Add menu's families list them.
pub const KINDS: [&str; 3] = [SAND, SPOUT, FILL];

/// The name a new Sand scene has until it is given one.
pub const NEW_NAME: &str = "Sand";
/// A new Sand scene's length (seconds).
pub const NEW_LENGTH: f64 = 10.0;

/// Whether a thing of `kind` sits at a place on the Sand stage (a marker): a Spout and a Fill.
pub fn is_placed(kind: &str) -> bool {
    kind == SPOUT || kind == FILL
}

/// One Sand thing kind.
pub struct SandThingKind {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    help: &'static str,
    family: &'static str,
    slots: &'static [SlotId],
}

impl ThingKind for SandThingKind {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn icon(&self) -> &'static str {
        self.icon
    }
    fn help(&self) -> &'static str {
        self.help
    }
    fn settings(&self) -> &'static [SettingDef] {
        &[]
    }
    fn slots(&self) -> &'static [SlotId] {
        self.slots
    }
    fn default_slots(&self) -> &'static [SlotId] {
        self.slots
    }
    fn can_stick_to_screen(&self) -> bool {
        false
    }
    fn family(&self) -> &'static str {
        self.family
    }
    fn slot_label(&self, slot: SlotId) -> &'static str {
        if slot == SlotId::Main { self.name } else { slot.name() }
    }
    fn in_sim(&self, sim: SimKind) -> bool {
        sim == SimKind::Sand
    }
}

/// Every Sand thing kind, in [`KINDS`]' order.
fn kinds() -> [SandThingKind; 3] {
    [
        SandThingKind {
            id: SAND,
            name: "Sand",
            icon: "sand",
            help: "One kind of sand: how big its grains are, how they feel and their colours. Spouts and fills use it.",
            family: "Sand",
            slots: &[SlotId::Grains, SlotId::SandFeel, SlotId::SandColour],
        },
        SandThingKind {
            id: SPOUT,
            name: "Spout",
            icon: "spout",
            help: "Where sand pours in: a stream from its mouth.",
            family: "Sand",
            slots: &[SlotId::Main],
        },
        SandThingKind {
            id: FILL,
            name: "Fill",
            icon: "fill",
            help: "Sand already there when the video starts, packed in a box or an outline you draw.",
            family: "Sand",
            slots: &[SlotId::Main],
        },
    ]
}

/// Adds every Sand thing kind.
pub fn register(reg: &mut Registry) {
    for k in kinds() {
        reg.add_thing(k);
    }
}

/// A new Sand scene (decision 19): Scene settings with their Sand world card, a Camera, the Course
/// carved open from above the screen down to a floor between side walls, one Sand of beach sand and
/// one Spout pouring it. Ten seconds long. An empty `name` gives [`NEW_NAME`].
pub fn new_sand_scene(reg: &Registry, name: &str) -> Scene {
    use crate::modules::water::carve_shapes::box_stroke;
    let mut scene = Scene::empty(reg);
    scene.sim = SimKind::Sand;
    scene.name = if name.trim().is_empty() { NEW_NAME.into() } else { name.trim().into() };
    crate::ensure_camera(&mut scene, reg);
    let root = ThingId::ROOT;
    scene.add_slot(reg, root, SlotId::SandWorld, WORLD).expect("the kit has the Sand world card");
    let length = bpe_core::Address::own(root, "duration");
    scene.set_at(reg, &length, Value::Number(NEW_LENGTH)).expect("the scene has a Length");
    let id = crate::add_thing(&mut scene, reg, course::COURSE, root).expect("the kit has the Course");
    let v = glam::Vec2::new;
    let open = box_stroke(v(-480.0, -1000.0), v(480.0, 900.0), 0.0, false);
    let card = scene.things.get_mut(&id).and_then(|t| t.slots.get_mut(&SlotId::Form)).expect("the Course's Carving");
    card.params.set("carved", Value::Strokes(bpe_core::Strokes { list: vec![open] }));
    let sand = crate::add_thing(&mut scene, reg, SAND, root).expect("the kit has the Sand");
    scene.things.get_mut(&sand).expect("just added").name = "Beach sand".into();
    let spout = crate::add_thing(&mut scene, reg, SPOUT, root).expect("the kit has the Spout");
    scene.things.get_mut(&spout).expect("just added").transform.position = v(0.0, -700.0);
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::sand as cards;
    use crate::things::water as course;
    use bpe_core::EditError;

    #[test]
    fn sand_kinds_go_only_in_sand_scenes_and_the_course_in_both() {
        let reg = crate::registry();
        let mut water = course::new_water_scene(&reg, "");
        let mut balls = Scene::empty(&reg);
        for kind in KINDS {
            for scene in [&mut water, &mut balls] {
                let got = crate::add_thing(scene, &reg, kind, ThingId::ROOT);
                assert!(matches!(got, Err(EditError::WrongScene { .. })), "{kind}: {got:?}");
            }
        }
        let mut sand = new_sand_scene(&reg, "");
        for kind in [course::PIECE, course::WALL] {
            let id = crate::add_thing(&mut sand, &reg, kind, ThingId::ROOT).unwrap();
            let slots: Vec<SlotId> = sand.things[&id].slots.keys().copied().collect();
            assert_eq!(slots, [SlotId::Form], "{kind}: its shape only, fixed and plain rock");
        }
        for kind in [course::LIQUID, course::POUR, course::DRAIN, course::FORCE, course::LAMP, "balls"] {
            let got = crate::add_thing(&mut sand, &reg, kind, ThingId::ROOT);
            assert!(matches!(got, Err(EditError::WrongScene { .. })), "{kind}: {got:?}");
        }
        assert!(is_placed(SPOUT) && is_placed(FILL) && !is_placed(SAND) && !is_placed(course::PIECE));
    }

    #[test]
    fn a_new_sand_scene_pours_beach_sand() {
        let reg = crate::registry();
        let scene = new_sand_scene(&reg, "Dunes");
        assert_eq!((scene.sim, scene.name.as_str()), (SimKind::Sand, "Dunes"));
        assert_eq!(new_sand_scene(&reg, "  ").name, NEW_NAME);
        let kinds: Vec<&str> = scene.order.iter().map(|id| scene.things[id].kind.as_str()).collect();
        assert_eq!(kinds, ["scene", "camera", course::COURSE, SAND, SPOUT]);
        let root: Vec<_> = scene.things[&ThingId::ROOT].slots.iter().map(|(s, c)| (*s, c.kind.as_str())).collect();
        assert_eq!(root, [(SlotId::SandWorld, cards::WORLD)]);
        let course = course::course_of(&scene).unwrap();
        let slots: Vec<SlotId> = scene.things[&course].slots.keys().copied().collect();
        assert_eq!(slots, [SlotId::Form]);
        assert_eq!(course::carving_of(&scene).list.len(), 1, "carved open at the top");
        let sand = scene.order[3];
        assert_eq!(scene.things[&sand].name, "Beach sand");
        let cards_of = |id: ThingId| -> Vec<(SlotId, String)> {
            scene.things[&id].slots.iter().map(|(s, c)| (*s, c.kind.clone())).collect()
        };
        assert_eq!(
            cards_of(sand),
            [
                (SlotId::Grains, cards::GRAINS.to_string()),
                (SlotId::SandFeel, cards::FEEL.to_string()),
                (SlotId::SandColour, cards::COLOUR.to_string())
            ]
        );
        let spout = scene.order[4];
        assert_eq!(cards_of(spout), [(SlotId::Main, cards::SPOUT.to_string())]);
        assert_eq!(scene.things[&spout].transform.position, glam::Vec2::new(0.0, -700.0));
        let resolved = bpe_core::resolve(&scene, &reg);
        assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
        let length = scene.value_at_time(&reg, &bpe_core::Address::own(ThingId::ROOT, "duration"), 0.0);
        assert_eq!(length, Some(bpe_core::Value::Number(NEW_LENGTH)));
        // The course is open from above the screen down to its floor, with side walls.
        let mask = crate::modules::water::CarveMask::build(crate::modules::water::SCREEN, &course::carving_of(&scene));
        let v = glam::Vec2::new;
        assert!(mask.at(v(0.0, -950.0)) > 0.0 && mask.at(v(0.0, 880.0)) > 0.0, "open inside");
        assert!(mask.at(v(0.0, 930.0)) < 0.0, "the floor");
        assert!(mask.at(v(-520.0, 0.0)) < 0.0 && mask.at(v(520.0, 0.0)) < 0.0, "the side walls");
    }
}
