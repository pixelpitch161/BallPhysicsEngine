//! A Light scene's things (Light mode part 2, `docs/superpowers/plans/light-mode/part2-light-scenes.md`): a **Light**
//! (a beam, a laser or a lamp: its Source and Spectrum cards), a **Piece** (anything light meets: its Shape and
//! Material) and a **Volume** (a patch of smoke: its Shape and Medium). None has settings of its own: everything is on
//! its cards (`crate::modules::light_table`), and where a thing is and how it is turned are its own place and turn,
//! in pixels of the 1080 x 1920 screen as every Water and Sand thing's. `setup` turns a Light scene into the light
//! engine's table (1 m tall: [`PX_PER_M`] pixels a metre, y up).

use bpe_core::{Registry, Scene, SettingDef, SimKind, SlotId, ThingId, ThingKind, Value};
use glam::Vec2;

use crate::modules::light_table as cards;

pub mod biarc;
pub mod deform;
pub mod loops;
pub mod motion;
pub mod palette;
pub mod rig_tools;
pub mod setup;
pub mod shapes;
pub mod word;

pub use setup::{
    LINE_SEE_THROUGH, LightSetup, NOTHING_TO_DRAW, Overlay, POWER_PER_BRIGHTNESS, outline_of, pose_of, posed_loops,
    posed_px, source_of,
};

/// A source of light.
pub const SOURCE: &str = "light_source";
/// Anything light meets.
pub const PIECE: &str = "light_piece";
/// A patch of smoke.
pub const VOLUME: &str = "light_volume";
/// An empty centre that things can ride on (part 4): the hub of a wheel, a pendulum's pivot.
pub const RIG: &str = "light_rig";

/// Whether a thing of `kind` stands on the table: a Light, a Piece, a Volume or a Rig.
pub fn on_table(kind: &str) -> bool {
    matches!(kind, SOURCE | PIECE | VOLUME | RIG)
}

/// Every Light thing kind's id, in the order the Add menu's families list them.
pub const KINDS: [&str; 4] = [SOURCE, PIECE, VOLUME, RIG];

/// The name a new Light scene has until it is given one.
pub const NEW_NAME: &str = "Light";

/// Pixels of the screen a metre of the table: the table is the screen, 1 m tall.
pub const PX_PER_M: f32 = 1920.0;

/// A point on the screen (pixels, the middle at 0, y down) as a point on the table (metres, y up).
pub fn to_metres(px: Vec2) -> Vec2 {
    Vec2::new(px.x, -px.y) / PX_PER_M
}

/// A point on the table (metres, y up) as a point on the screen (pixels, y down).
pub fn to_px(m: Vec2) -> Vec2 {
    Vec2::new(m.x, -m.y) * PX_PER_M
}

/// One Light thing kind.
pub struct LightThingKind {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    help: &'static str,
    slots: &'static [SlotId],
}

impl ThingKind for LightThingKind {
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
        "Light table"
    }
    fn in_sim(&self, sim: SimKind) -> bool {
        sim == SimKind::Light
    }
}

/// Every Light thing kind, in [`KINDS`]' order.
fn kinds() -> [LightThingKind; 4] {
    [
        LightThingKind {
            id: SOURCE,
            name: "Light",
            icon: "light",
            help: "A source of light: a white beam, a laser, a lamp, a spotlight, a strip, a panel or the sun.",
            slots: &[SlotId::Source, SlotId::Spectrum, SlotId::Switching, SlotId::Moves],
        },
        LightThingKind {
            id: PIECE,
            name: "Piece",
            icon: "shape",
            help: "Anything light meets: glass that bends and splits it, a mirror, a stop or a screen.",
            slots: &[SlotId::Form, SlotId::Material, SlotId::PieceLook, SlotId::Moves],
        },
        LightThingKind {
            id: VOLUME,
            name: "Volume",
            icon: "specks",
            help: "A patch of smoke that light passes through and lights up.",
            slots: &[SlotId::Form, SlotId::Medium, SlotId::PieceLook, SlotId::Moves],
        },
        LightThingKind {
            id: RIG,
            name: "Rig",
            icon: "hub",
            help: "An empty centre other things can ride on: spin it and everything on it turns with it.",
            slots: &[SlotId::Moves],
        },
    ]
}

/// Adds every Light thing kind.
pub fn register(reg: &mut Registry) {
    for k in kinds() {
        reg.add_thing(k);
    }
}

/// A Light scene with nothing on its table: Scene settings with their Table, Air and Engine cards, and a Camera. An
/// empty `name` gives [`NEW_NAME`].
pub fn empty_light_scene(reg: &Registry, name: &str) -> Scene {
    let mut scene = Scene::empty(reg);
    scene.sim = SimKind::Light;
    scene.name = if name.trim().is_empty() { NEW_NAME.into() } else { name.trim().into() };
    crate::ensure_camera(&mut scene, reg);
    for (slot, card) in [(SlotId::Table, cards::TABLE), (SlotId::LightAir, cards::AIR), (SlotId::Engine, cards::ENGINE)]
    {
        scene.add_slot(reg, ThingId::ROOT, slot, card).expect("the kit has the Light scene's cards");
    }
    if let Some(camera) = scene.order.iter().copied().find(|id| scene.things[id].kind == "camera") {
        scene.add_slot(reg, camera, SlotId::Exposure, cards::EXPOSURE).expect("the kit has the Exposure card");
    }
    scene
}

/// A new Light scene (decision 12): Scene settings with their Table, Air and Engine cards, a Camera, a white beam on
/// the left shining up and to the right into a flint prism in the middle, so the light shows and splits at once. An
/// empty `name` gives [`NEW_NAME`].
pub fn new_light_scene(reg: &Registry, name: &str) -> Scene {
    let mut scene = empty_light_scene(reg, name);
    let root = ThingId::ROOT;
    let beam = crate::add_thing(&mut scene, reg, SOURCE, root).expect("the kit has the Light");
    let thing = scene.things.get_mut(&beam).expect("just added");
    thing.name = "White beam".into();
    thing.transform.position = Vec2::new(-480.0, 192.0);
    thing.transform.rotation = (-20f32).to_radians();
    let prism = crate::add_thing(&mut scene, reg, PIECE, root).expect("the kit has the Piece");
    let thing = scene.things.get_mut(&prism).expect("just added");
    thing.name = "Prism".into();
    let material = thing.slots.get_mut(&SlotId::Material).expect("a Piece's Material");
    material.params.set("kind", Value::Choice("flint_glass".into()));
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::light_table::{LightMaterial, MaterialCard, PieceForm, ShapeCard, SourceCard, SourceKind};
    use bpe_core::{EditError, Settings};

    #[test]
    fn light_kinds_go_only_in_light_scenes() {
        let reg = crate::registry();
        let mut others = [
            Scene::empty(&reg),
            crate::things::water::new_water_scene(&reg, ""),
            crate::things::sand::new_sand_scene(&reg, ""),
        ];
        for kind in KINDS {
            for scene in &mut others {
                let got = crate::add_thing(scene, &reg, kind, ThingId::ROOT);
                assert!(matches!(got, Err(EditError::WrongScene(..))), "{kind}: {got:?}");
            }
        }
        let mut light = new_light_scene(&reg, "");
        let want = [
            (SOURCE, vec![SlotId::Source, SlotId::Spectrum, SlotId::Switching, SlotId::Moves]),
            (PIECE, vec![SlotId::Form, SlotId::Material, SlotId::PieceLook, SlotId::Moves]),
            (VOLUME, vec![SlotId::Form, SlotId::Medium, SlotId::PieceLook, SlotId::Moves]),
            (RIG, vec![SlotId::Moves]),
        ];
        for (kind, slots) in want {
            let id = crate::add_thing(&mut light, &reg, kind, ThingId::ROOT).unwrap();
            let got: Vec<SlotId> = light.things[&id].slots.keys().copied().collect();
            let mut slots = slots;
            slots.sort();
            assert_eq!(got, slots, "{kind}");
        }
        for kind in ["balls", crate::things::water::PIECE, crate::things::sand::SAND, crate::things::sand::SPOUT] {
            let got = crate::add_thing(&mut light, &reg, kind, ThingId::ROOT);
            assert!(matches!(got, Err(EditError::WrongScene(..))), "{kind}: {got:?}");
        }
        assert!(crate::add_thing(&mut light, &reg, "folder", ThingId::ROOT).is_ok());
    }

    #[test]
    fn a_new_light_scene_splits_a_beam() {
        let reg = crate::registry();
        let scene = new_light_scene(&reg, "Rainbow");
        assert_eq!((scene.sim, scene.name.as_str()), (SimKind::Light, "Rainbow"));
        assert_eq!(new_light_scene(&reg, " ").name, NEW_NAME);
        let kinds: Vec<&str> = scene.order.iter().map(|id| scene.things[id].kind.as_str()).collect();
        assert_eq!(kinds, ["scene", "camera", SOURCE, PIECE]);
        let root: Vec<_> = scene.things[&ThingId::ROOT].slots.iter().map(|(s, c)| (*s, c.kind.as_str())).collect();
        assert_eq!(
            root,
            [(SlotId::Table, cards::TABLE), (SlotId::LightAir, cards::AIR), (SlotId::Engine, cards::ENGINE)]
        );
        let beam = &scene.things[&scene.order[2]];
        assert_eq!(beam.name, "White beam");
        assert_eq!(beam.transform.position, Vec2::new(-480.0, 192.0));
        assert!((beam.transform.rotation - (-20f32).to_radians()).abs() < 1e-6);
        let source = SourceCard::from_params(&beam.slots[&SlotId::Source].params);
        assert_eq!((source.kind, source.width), (SourceKind::WhiteBeam, 38.0));
        let prism = &scene.things[&scene.order[3]];
        assert_eq!((prism.name.as_str(), prism.transform.position), ("Prism", Vec2::ZERO));
        let shape = ShapeCard::from_params(&prism.slots[&SlotId::Form].params);
        assert_eq!((shape.form, shape.size), (PieceForm::Prism, 260.0));
        let material = MaterialCard::from_params(&prism.slots[&SlotId::Material].params);
        assert_eq!(material.kind, LightMaterial::FlintGlass);
        let resolved = bpe_core::resolve(&scene, &reg);
        assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
    }

    #[test]
    fn pixels_become_metres_with_y_up() {
        assert_eq!(to_metres(Vec2::new(960.0, -480.0)), Vec2::new(0.5, 0.25));
        assert_eq!(to_px(Vec2::new(0.5, 0.25)), Vec2::new(960.0, -480.0));
    }
}
