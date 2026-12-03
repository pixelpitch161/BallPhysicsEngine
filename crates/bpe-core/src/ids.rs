//! Names for things, plugin kinds and the slots a thing's cards fill.

use serde::{Deserialize, Serialize};

use crate::SimKind;

/// One thing in a scene. Never reused within a scene, even after the thing is removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ThingId(pub u32);

impl ThingId {
    /// The scene settings, the root of every scene's tree.
    pub const ROOT: ThingId = ThingId(0);
}

/// A plugin's id, such as `"balls"` or `"look.plain"`.
pub type KindId = String;

/// A place on a thing that one of its cards fills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SlotId {
    #[default]
    Look,
    /// Kept for the test scenes, which still build old Trail cards and turn them into Look
    /// layers (`cards_to_layers`): no card kind fits this slot.
    Trail,
    Motion,
    Bounce,
    /// Kept for the test scenes, which still build old Particles cards and turn them into Look
    /// layers (`cards_to_layers`): no card kind fits this slot.
    Particles,
    Shader,
    /// The scene's lighting (the Lighting card): only the scene settings have one.
    Lighting,
    /// A thing's sound (the Sound tab), not shown in the inspector's card list.
    Sound,
    /// The scene's mixer (the Mixer panel), not shown in the inspector's card list.
    Mixer,
    /// A thing's health (rules part 4): a ball's, a group's balls', an emitter's balls' or a
    /// shape's. After the others, so no other slot's place in [`SlotId::ALL`] moves.
    Health,
    /// The scene's air (particles part 2, the Air card): only the scene settings have one. Last,
    /// so no other slot's place in [`SlotId::ALL`] moves.
    Air,
    /// The scene's colour grade (the Grade card, edited in Grade mode): only the scene settings
    /// have one, and it is not shown in the inspector's card list. Last, so no other slot's place
    /// in [`SlotId::ALL`] moves.
    Grade,
    /// The slots below are a Water scene's (Water mode part 1). After the others, so no other
    /// slot's place in [`SlotId::ALL`] moves.
    ///
    /// The scene's water (the Water card): detail, gravity, the course's size.
    Water,
    /// The scene's water lighting (the Light card).
    WaterLight,
    /// What shows where the course is carved away (the Back card).
    Back,
    /// A Piece's or a Wall's form (the Shape or Line card).
    Form,
    /// What the Course, a Piece or a Wall is made of.
    Material,
    /// How a Piece or a Wall moves.
    Moves,
    /// How a Liquid flows.
    Feel,
    /// How a Liquid's colours mix.
    Mixing,
    /// A Liquid's heat.
    Heat,
    /// The one card of a Pour, a Drain, a Force or a Lamp.
    Main,
    /// The slots below are an Army scene's (Army mode part B). After the others, so no other
    /// slot's place in [`SlotId::ALL`] moves.
    ///
    /// The scene's battle (the Battle card): Luck, and whether squads can run away.
    Battle,
    /// A Squad's side, kind and size (the Squad card).
    Squad,
    /// The slots below are a Sand scene's (Sand mode S2). After the others, so no other slot's
    /// place in [`SlotId::ALL`] moves. A Sand scene's course uses Water's Form, and its Spouts
    /// and Fills Water's Main.
    ///
    /// The scene's sand (the Sand world card): gravity, slow motion, the draft's grains, colours.
    SandWorld,
    /// A Sand's grains: size, size mix, corners (the Grains card).
    Grains,
    /// How a Sand's grains feel: grip, rolling, bounce (the Feel card).
    SandFeel,
    /// A Sand's colours (the Colour card).
    SandColour,
    /// The slots below are a Light scene's (Light mode part 2). After the others, so no other slot's
    /// place in [`SlotId::ALL`] moves. A Light Piece's and Volume's outline uses Water's Form, and a
    /// Piece's material Water's Material.
    ///
    /// The table's walls (the Table card).
    Table,
    /// The haze in the room (the Air card).
    LightAir,
    /// How far paths go (the Engine card): bounces, scatter bounces, colour split.
    Engine,
    /// A Light's type and size (the Source card).
    Source,
    /// A Light's colours (the Spectrum card).
    Spectrum,
    /// What a Volume is filled with (the Medium card).
    Medium,
    /// How a Light Piece or Volume shows (the Look card: edge catch, glow inside, outline, tint; Light mode part 3).
    /// After the others, so no other slot's place in [`SlotId::ALL`] moves.
    PieceLook,
    /// When a Light shines (the Switching card: steady, blink, off then on; Light mode part 3).
    Switching,
    /// A Light scene Camera's exposure (the Exposure card: the shutter; Light mode part 4). After the others, so no
    /// other slot's place in [`SlotId::ALL`] moves.
    Exposure,
}

impl SlotId {
    /// Every slot, in the order the inspector shows them. `slot as usize` indexes this list.
    pub const ALL: [SlotId; 37] = [
        SlotId::Look,
        SlotId::Trail,
        SlotId::Motion,
        SlotId::Bounce,
        SlotId::Particles,
        SlotId::Shader,
        SlotId::Lighting,
        SlotId::Sound,
        SlotId::Mixer,
        SlotId::Health,
        SlotId::Air,
        SlotId::Grade,
        SlotId::Water,
        SlotId::WaterLight,
        SlotId::Back,
        SlotId::Form,
        SlotId::Material,
        SlotId::Moves,
        SlotId::Feel,
        SlotId::Mixing,
        SlotId::Heat,
        SlotId::Main,
        SlotId::Battle,
        SlotId::Squad,
        SlotId::SandWorld,
        SlotId::Grains,
        SlotId::SandFeel,
        SlotId::SandColour,
        SlotId::Table,
        SlotId::LightAir,
        SlotId::Engine,
        SlotId::Source,
        SlotId::Spectrum,
        SlotId::Medium,
        SlotId::PieceLook,
        SlotId::Switching,
        SlotId::Exposure,
    ];

    /// A Light scene's slots in the order its cards show, for every kind of thing.
    const LIGHT_ORDER: [SlotId; 12] = [
        SlotId::Table,
        SlotId::LightAir,
        SlotId::Engine,
        SlotId::Exposure,
        SlotId::Source,
        SlotId::Spectrum,
        SlotId::Switching,
        SlotId::Form,
        SlotId::Material,
        SlotId::Medium,
        SlotId::PieceLook,
        SlotId::Moves,
    ];

    /// A Sand scene's slots in the order its cards show, for every kind of thing.
    const SAND_ORDER: [SlotId; 6] =
        [SlotId::SandWorld, SlotId::Form, SlotId::Grains, SlotId::SandFeel, SlotId::SandColour, SlotId::Main];

    /// An Army scene's slots in the order its cards show.
    const ARMY_ORDER: [SlotId; 2] = [SlotId::Battle, SlotId::Squad];

    /// A Water scene's slots in the order its cards show, for every kind of thing.
    const WATER_ORDER: [SlotId; 13] = [
        SlotId::Water,
        SlotId::WaterLight,
        SlotId::Back,
        SlotId::Form,
        SlotId::Feel,
        SlotId::Look,
        SlotId::Mixing,
        SlotId::Heat,
        SlotId::Material,
        SlotId::Moves,
        SlotId::Main,
        SlotId::Shader,
        SlotId::Grade,
    ];

    /// The name shown in the inspector.
    pub fn name(self) -> &'static str {
        match self {
            SlotId::Look => "Look",
            SlotId::Trail => "Trail",
            SlotId::Motion => "Motion",
            SlotId::Bounce => "Bounce",
            SlotId::Particles => "Particles",
            SlotId::Shader => "Shader",
            SlotId::Lighting => "Lighting",
            SlotId::Sound => "Sound",
            SlotId::Mixer => "Mixer",
            SlotId::Health => "Health",
            SlotId::Air => "Air",
            SlotId::Grade => "Grade",
            SlotId::Water => "Water",
            SlotId::WaterLight => "Light",
            SlotId::Back => "Back",
            SlotId::Form => "Shape",
            SlotId::Material => "Material",
            SlotId::Moves => "Moves",
            SlotId::Feel => "Feel",
            SlotId::Mixing => "Mixing",
            SlotId::Heat => "Heat",
            SlotId::Main => "Settings",
            SlotId::Battle => "Battle",
            SlotId::Squad => "Squad",
            SlotId::SandWorld => "Sand world",
            SlotId::Grains => "Grains",
            SlotId::SandFeel => "Feel",
            SlotId::SandColour => "Colour",
            SlotId::Table => "Table",
            SlotId::LightAir => "Air",
            SlotId::Engine => "Engine",
            SlotId::Source => "Source",
            SlotId::Spectrum => "Spectrum",
            SlotId::Medium => "Medium",
            SlotId::PieceLook => "Look",
            SlotId::Switching => "Switching",
            SlotId::Exposure => "Exposure",
        }
    }

    /// Whether a scene of kind `sim` can have a card in this slot. A thing's Look, its effects
    /// and the scene's grade are in Balls and Water scenes (Army and Sand scenes have none yet);
    /// a course's Shape and a place's one card are in Water and Sand scenes; every other slot
    /// belongs to one kind of scene.
    pub fn in_sim(self, sim: SimKind) -> bool {
        match self {
            SlotId::Look | SlotId::Shader | SlotId::Grade => matches!(sim, SimKind::Balls | SimKind::Water),
            SlotId::Form => matches!(sim, SimKind::Water | SimKind::Sand | SimKind::Light),
            SlotId::Main => matches!(sim, SimKind::Water | SimKind::Sand),
            SlotId::Material | SlotId::Moves => matches!(sim, SimKind::Water | SimKind::Light),
            SlotId::Trail
            | SlotId::Motion
            | SlotId::Bounce
            | SlotId::Particles
            | SlotId::Lighting
            | SlotId::Sound
            | SlotId::Mixer
            | SlotId::Health
            | SlotId::Air => sim == SimKind::Balls,
            SlotId::Water | SlotId::WaterLight | SlotId::Back | SlotId::Feel | SlotId::Mixing | SlotId::Heat => {
                sim == SimKind::Water
            }
            SlotId::Battle | SlotId::Squad => sim == SimKind::Army,
            SlotId::SandWorld | SlotId::Grains | SlotId::SandFeel | SlotId::SandColour => sim == SimKind::Sand,
            SlotId::Table
            | SlotId::LightAir
            | SlotId::Engine
            | SlotId::Source
            | SlotId::Spectrum
            | SlotId::Medium
            | SlotId::PieceLook
            | SlotId::Switching
            | SlotId::Exposure => sim == SimKind::Light,
        }
    }

    /// The slots a scene of kind `sim` can have cards in, in the order the inspector shows them.
    pub fn shown_in(sim: SimKind) -> &'static [SlotId] {
        match sim {
            SimKind::Balls => &SlotId::ALL[..12],
            SimKind::Water => &SlotId::WATER_ORDER,
            SimKind::Army => &SlotId::ARMY_ORDER,
            SimKind::Sand => &SlotId::SAND_ORDER,
            SimKind::Light => &SlotId::LIGHT_ORDER,
        }
    }

    /// Whether the inspector lists this slot's card with the others. The sound, the mixer and the
    /// grade have panels of their own; Trail and Particles are kept only for the test scenes' old
    /// cards; a Water Liquid's Heat card does nothing until heat is built (Water review fixes R5), so
    /// it isn't offered, and one a saved scene has is kept but not shown.
    pub fn in_card_list(self) -> bool {
        !matches!(
            self,
            SlotId::Sound | SlotId::Mixer | SlotId::Grade | SlotId::Trail | SlotId::Particles | SlotId::Heat
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_and_mixer_slots_are_last_and_hidden() {
        assert_eq!(SlotId::ALL.len(), 37);
        assert_eq!(SlotId::ALL[36], SlotId::Exposure, "the Camera's Exposure card comes last");
        assert_eq!(
            SlotId::ALL[28..36],
            [
                SlotId::Table,
                SlotId::LightAir,
                SlotId::Engine,
                SlotId::Source,
                SlotId::Spectrum,
                SlotId::Medium,
                SlotId::PieceLook,
                SlotId::Switching
            ],
            "a Light scene's slots come after every other"
        );
        assert_eq!(
            SlotId::ALL[24..28],
            [SlotId::SandWorld, SlotId::Grains, SlotId::SandFeel, SlotId::SandColour],
            "a Sand scene's slots come after every other"
        );
        assert_eq!(SlotId::ALL[12], SlotId::Water);
        assert_eq!(SlotId::ALL[21], SlotId::Main);
        assert_eq!(SlotId::ALL[22], SlotId::Battle);
        assert_eq!(SlotId::ALL[23], SlotId::Squad);
        assert_eq!(SlotId::ALL[9], SlotId::Health);
        assert_eq!(SlotId::ALL[10], SlotId::Air);
        assert_eq!(SlotId::ALL[11], SlotId::Grade);
        assert!(!SlotId::Grade.in_card_list(), "the grade has Grade mode of its own");
        assert!(SlotId::Air.in_card_list());
        assert!(SlotId::Health.in_card_list());
        assert_eq!(SlotId::ALL[7], SlotId::Sound);
        assert_eq!(SlotId::ALL[8], SlotId::Mixer);
        for (i, s) in SlotId::ALL.into_iter().enumerate() {
            assert_eq!(s as usize, i);
        }
        assert!(!SlotId::Sound.in_card_list());
        assert!(!SlotId::Mixer.in_card_list());
        assert!(SlotId::Look.in_card_list());
        assert!(!SlotId::Trail.in_card_list() && !SlotId::Particles.in_card_list(), "old cards, now Look layers");
    }

    #[test]
    fn army_slots_are_army_only() {
        for s in [SlotId::Battle, SlotId::Squad] {
            assert!(s.in_sim(SimKind::Army) && !s.in_sim(SimKind::Balls) && !s.in_sim(SimKind::Water), "{s:?}");
            assert!(s.in_card_list(), "{s:?}");
        }
        for s in [SlotId::Look, SlotId::Shader, SlotId::Grade] {
            assert!(!s.in_sim(SimKind::Army) && s.in_sim(SimKind::Balls) && s.in_sim(SimKind::Water), "{s:?}");
        }
        assert_eq!(SlotId::shown_in(SimKind::Army), &[SlotId::Battle, SlotId::Squad]);
        assert_eq!((SlotId::Battle.name(), SlotId::Squad.name()), ("Battle", "Squad"));
    }

    #[test]
    fn sand_slots_are_sand_only() {
        let sand = [SlotId::SandWorld, SlotId::Grains, SlotId::SandFeel, SlotId::SandColour];
        for s in sand {
            assert!(s.in_sim(SimKind::Sand), "{s:?}");
            for other in [SimKind::Balls, SimKind::Water, SimKind::Army] {
                assert!(!s.in_sim(other), "{s:?} in {other:?}");
            }
            assert!(s.in_card_list(), "{s:?}");
        }
        for s in [SlotId::Form, SlotId::Main] {
            assert!(s.in_sim(SimKind::Water) && s.in_sim(SimKind::Sand), "the course and the places are shared: {s:?}");
        }
        for s in [SlotId::Material, SlotId::Moves, SlotId::Look, SlotId::Shader, SlotId::Grade, SlotId::Feel] {
            assert!(!s.in_sim(SimKind::Sand), "{s:?}");
        }
        assert_eq!(
            SlotId::shown_in(SimKind::Sand),
            &[SlotId::SandWorld, SlotId::Form, SlotId::Grains, SlotId::SandFeel, SlotId::SandColour, SlotId::Main]
        );
        assert_eq!(sand.map(SlotId::name), ["Sand world", "Grains", "Feel", "Colour"]);
    }

    #[test]
    fn light_slots_are_light_only() {
        let light = [
            SlotId::Table,
            SlotId::LightAir,
            SlotId::Engine,
            SlotId::Source,
            SlotId::Spectrum,
            SlotId::Switching,
            SlotId::Medium,
            SlotId::PieceLook,
            SlotId::Exposure,
        ];
        for s in light {
            assert!(s.in_sim(SimKind::Light), "{s:?}");
            for other in [SimKind::Balls, SimKind::Water, SimKind::Army, SimKind::Sand] {
                assert!(!s.in_sim(other), "{s:?} in {other:?}");
            }
            assert!(s.in_card_list(), "{s:?}");
        }
        assert!([SimKind::Water, SimKind::Sand, SimKind::Light].iter().all(|k| SlotId::Form.in_sim(*k)));
        assert!(SlotId::Material.in_sim(SimKind::Water) && SlotId::Material.in_sim(SimKind::Light));
        assert!(!SlotId::Material.in_sim(SimKind::Sand));
        assert!(SlotId::Moves.in_sim(SimKind::Water) && SlotId::Moves.in_sim(SimKind::Light), "Moves is shared");
        for s in [SlotId::Look, SlotId::Shader, SlotId::Grade, SlotId::Main] {
            assert!(!s.in_sim(SimKind::Light), "{s:?}");
        }
        assert_eq!(
            SlotId::shown_in(SimKind::Light),
            &[
                SlotId::Table,
                SlotId::LightAir,
                SlotId::Engine,
                SlotId::Exposure,
                SlotId::Source,
                SlotId::Spectrum,
                SlotId::Switching,
                SlotId::Form,
                SlotId::Material,
                SlotId::Medium,
                SlotId::PieceLook,
                SlotId::Moves
            ]
        );
        assert_eq!(
            light.map(SlotId::name),
            ["Table", "Air", "Engine", "Source", "Spectrum", "Switching", "Medium", "Look", "Exposure"]
        );
    }

    #[test]
    fn every_slot_belongs_to_a_scene_kind_and_shows_once() {
        for s in SlotId::ALL {
            assert!(SimKind::ALL.iter().any(|k| s.in_sim(*k)), "{s:?}");
        }
        for sim in SimKind::ALL {
            let want: Vec<SlotId> = SlotId::ALL.into_iter().filter(|s| s.in_sim(sim)).collect();
            let mut sorted = SlotId::shown_in(sim).to_vec();
            sorted.sort();
            assert_eq!(sorted, want, "{sim:?} shows each of its slots once");
        }
        assert_eq!(SlotId::shown_in(SimKind::Balls), &SlotId::ALL[..12]);
        assert!(SlotId::Look.in_sim(SimKind::Water) && !SlotId::Mixer.in_sim(SimKind::Water));
        assert!(!SlotId::Feel.in_sim(SimKind::Balls));
        // (Heat waits for heat to exist before it is offered, Water review fixes R5.)
        for s in SlotId::ALL.into_iter().skip(12).filter(|s| *s != SlotId::Heat) {
            assert!(s.in_card_list(), "{s:?}");
        }
        assert!(!SlotId::Heat.in_card_list());
    }
}
