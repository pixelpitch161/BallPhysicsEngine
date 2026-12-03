//! A Light scene's cards (Light mode parts 2 and 3, `docs/superpowers/plans/light-mode/part2-light-scenes.md`,
//! `part3-pieces-materials.md`): their settings as data. The scene's **Table** (its walls), **Air** (the haze) and
//! **Engine** (how far paths go) in `room`; a Light's **Source**, **Spectrum** and **Switching** in `lights`; a Piece's
//! and a Volume's **Shape** and **Look**, a Piece's **Material** and a Volume's **Medium** in `pieces`.
//! `things::light_table::setup` reads them into the `bpe-light` engine's table.
//!
//! A thing's **Moves** card (its pose and its list of moves) is in `moves`, and the Camera's **Exposure** (the shutter)
//! in `room` (part 4).
//!
//! Lengths are pixels of the 1080 x 1920 screen, as a thing's place is. Every number on the Source, Spectrum, Shape,
//! Material, Medium, Look, Air and Moves cards (and on each move) takes keyframes (part 4); none takes pulses, and none
//! varies across balls.

use bpe_core::{ModuleKind, Registry, SettingDef, Settings, SlotId};

use crate::things::light_table as things;

mod lights;
pub mod moves;
mod pieces;
mod room;

pub use lights::{BRIGHTNESS, Fades, LightColour, SourceCard, SourceKind, SpectrumCard, SwitchMode, SwitchingCard};
pub use moves::{MOVES, MovesCard};
pub use pieces::{
    EDGE_CATCH, GLOW_INSIDE, GlassColour, LightMaterial, LookCard, MaterialCard, MediumCard, OutlineWidth, PieceForm,
    ShapeCard,
};
pub use room::{EngineCard, ExposureCard, LightAirCard, TableCard, WallKind};

/// The scene's Table card.
pub const TABLE: &str = "light.table";
/// The scene's Air card.
pub const AIR: &str = "light.air";
/// The scene's Engine card.
pub const ENGINE: &str = "light.engine";
/// A Light's Source card.
pub const SOURCE: &str = "light.source";
/// A Light's Spectrum card.
pub const SPECTRUM: &str = "light.spectrum";
/// A Light's Switching card.
pub const SWITCHING: &str = "light.switching";
/// A Piece's or a Volume's Shape card.
pub const SHAPE: &str = "light.shape";
/// A Piece's Material card.
pub const MATERIAL: &str = "light.material";
/// A Volume's Medium card.
pub const MEDIUM: &str = "light.medium";
/// A Piece's or a Volume's Look card.
pub const LOOK: &str = "light.look";
/// A Light Camera's Exposure card.
pub const EXPOSURE: &str = "light.exposure";

/// Every Light card kind's id.
pub const CARDS: [&str; 12] =
    [TABLE, AIR, ENGINE, SOURCE, SPECTRUM, SWITCHING, SHAPE, MATERIAL, MEDIUM, LOOK, MOVES, EXPOSURE];

/// One Light card kind: an id, a name, the slot it fills, its settings and the kinds of thing it goes on.
pub struct LightCard {
    id: &'static str,
    name: &'static str,
    help: &'static str,
    slot: SlotId,
    defs: fn() -> &'static [SettingDef],
    fits: &'static [&'static str],
}

impl ModuleKind for LightCard {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn help(&self) -> &'static str {
        self.help
    }
    fn slot(&self) -> SlotId {
        self.slot
    }
    fn settings(&self) -> &'static [SettingDef] {
        (self.defs)()
    }
    fn fits(&self, thing_kind: &str) -> bool {
        self.fits.contains(&thing_kind)
    }
}

/// Every Light card kind, in [`CARDS`]' order.
fn cards() -> [LightCard; 12] {
    let card = |id, name, help, slot, defs, fits| LightCard { id, name, help, slot, defs, fits };
    [
        card(
            TABLE,
            "Table",
            "The table's four walls: open, black, white or mirror.",
            SlotId::Table,
            TableCard::defs,
            &["scene"],
        ),
        card(
            AIR,
            "Air",
            "The haze in the room, which shows where the light goes.",
            SlotId::LightAir,
            LightAirCard::defs,
            &["scene"],
        ),
        card(
            ENGINE,
            "Engine",
            "How far the light's paths go: bounces, scattering, and how far glass splits colours.",
            SlotId::Engine,
            EngineCard::defs,
            &["scene"],
        ),
        card(
            SOURCE,
            "Source",
            "What kind of light it is, how big and how bright.",
            SlotId::Source,
            SourceCard::defs,
            &[things::SOURCE],
        ),
        card(
            SPECTRUM,
            "Spectrum",
            "The light's colours: daylight, a real lamp's or laser's, one colour, or a warm glow.",
            SlotId::Spectrum,
            SpectrumCard::defs,
            &[things::SOURCE],
        ),
        card(
            SWITCHING,
            "Switching",
            "When the light shines: all the time, blinking, or coming on at a moment.",
            SlotId::Switching,
            SwitchingCard::defs,
            &[things::SOURCE],
        ),
        card(
            SHAPE,
            "Shape",
            "The piece's outline and size.",
            SlotId::Form,
            ShapeCard::defs,
            &[things::PIECE, things::VOLUME],
        ),
        card(
            MATERIAL,
            "Material",
            "What the piece is made of: glass, water, diamond, a mirror, a half mirror, a stop or a screen.",
            SlotId::Material,
            MaterialCard::defs,
            &[things::PIECE],
        ),
        card(
            MEDIUM,
            "Medium",
            "The smoke that fills the volume: how thick, and how strongly it shows light.",
            SlotId::Medium,
            MediumCard::defs,
            &[things::VOLUME],
        ),
        card(
            LOOK,
            "Look",
            "How the piece shows besides the light it bends: its edges, a glow inside, an outline and a tint.",
            SlotId::PieceLook,
            LookCard::defs,
            &[things::PIECE, things::VOLUME],
        ),
        card(
            MOVES,
            "Moves",
            "How it moves: its pose, keyed to move it, and a list of moves worked out from the time alone.",
            SlotId::Moves,
            MovesCard::defs,
            &[things::SOURCE, things::PIECE, things::VOLUME, things::RIG],
        ),
        card(
            EXPOSURE,
            "Exposure",
            "How the camera takes each frame: how long its shutter stays open.",
            SlotId::Exposure,
            ExposureCard::defs,
            &["camera"],
        ),
    ]
}

/// Adds every Light card kind.
pub fn register(reg: &mut Registry) {
    for c in cards() {
        reg.add_module(c);
    }
    for k in moves::kinds() {
        reg.add_layer(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_core::{Choice, SimKind};

    #[test]
    fn every_light_card_is_registered_once_under_its_id() {
        let reg = crate::registry();
        let ids: Vec<&str> = cards().iter().map(|c| c.id).collect();
        assert_eq!(ids, CARDS);
        for id in CARDS {
            let kind = reg.module(id).unwrap_or_else(|| panic!("{id} is not registered"));
            assert!(kind.slot().in_sim(SimKind::Light), "{id}");
            assert!(!kind.settings().is_empty(), "{id}");
            for other in ["balls", "water_piece", "water_course", "sand"] {
                assert!(!kind.fits(other), "{id} is a Light scene's, not {other}'s");
            }
        }
        for id in [TABLE, AIR, ENGINE] {
            assert!(reg.module(id).unwrap().fits("scene"), "{id}");
        }
        assert!(reg.module(EXPOSURE).unwrap().fits("camera"));
        for kind in [things::SOURCE, things::PIECE, things::VOLUME, things::RIG] {
            assert!(reg.module(MOVES).unwrap().fits(kind), "{kind}");
        }
        let moves: Vec<&str> = reg.layers().filter(|k| k.card() == MOVES).map(|k| k.id()).collect();
        assert_eq!(moves, moves::MOVE_KINDS);
        let fits = |id: &str, kind: &str| reg.module(id).unwrap().fits(kind);
        assert!(fits(SOURCE, things::SOURCE) && fits(SPECTRUM, things::SOURCE));
        assert!(fits(SHAPE, things::PIECE) && fits(SHAPE, things::VOLUME));
        assert!(fits(MATERIAL, things::PIECE) && !fits(MATERIAL, things::VOLUME));
        assert!(fits(MEDIUM, things::VOLUME) && !fits(MEDIUM, things::PIECE));
        assert!(fits(SWITCHING, things::SOURCE) && fits(LOOK, things::PIECE) && fits(LOOK, things::VOLUME));
    }

    #[test]
    fn light_numbers_take_keys_but_no_pulses() {
        let reg = crate::registry();
        // The walls, the engine's depth and the switching times are not numbers to animate (plan decision 6).
        let unkeyed = [TABLE, ENGINE, SWITCHING, EXPOSURE];
        for id in CARDS {
            let kind = reg.module(id).unwrap();
            for d in kind.settings() {
                assert!(!d.flags.pulse, "{id} {}", d.key);
                assert!(kind.vary(d.key).is_none(), "{id} {}", d.key);
                let number = d.ty == bpe_core::ValueType::Number || d.ty == bpe_core::ValueType::Vec2;
                assert_eq!(d.flags.keyframe, number && !unkeyed.contains(&id), "{id} {}", d.key);
            }
        }
        for kind in reg.layers().filter(|k| k.card() == MOVES) {
            for d in kind.settings() {
                assert!(!d.flags.pulse, "{} {}", kind.id(), d.key);
                // A spin's speeding up and slowing down are lengths of time at the video's ends, not numbers to
                // animate.
                let number = d.ty == bpe_core::ValueType::Number || d.ty == bpe_core::ValueType::Vec2;
                let ramp = ["speed_up", "slow_down"].contains(&d.key);
                assert_eq!(d.flags.keyframe, number && !ramp, "{} {}", kind.id(), d.key);
            }
        }
        assert!(!LightMaterial::Silver.see_through() && LightMaterial::Air.see_through());
        assert!(!LightMaterial::HalfMirror.see_through() && !LightMaterial::Air.glassy());
        assert_eq!(<SourceKind as Choice>::from_name("white_beam"), Some(SourceKind::WhiteBeam));
    }
}

#[cfg(test)]
mod switching_tests {
    use super::*;

    #[test]
    fn switching_says_when_a_light_shines() {
        let steady = SwitchingCard::default();
        assert!(steady.shines_at(0.0) && steady.shines_at(100.0));
        let late = SwitchingCard { mode: SwitchMode::OffThenOn, at: 2.0, ..Default::default() };
        assert!(!late.shines_at(1.99) && late.shines_at(2.0));
        let blink = SwitchingCard { mode: SwitchMode::Blink, on: 0.25, off: 0.75, start: 1.0, ..Default::default() };
        let at = |t: f32| blink.shines_at(t);
        assert!(!at(0.5) && at(1.0) && at(1.2) && !at(1.3) && !at(1.99) && at(2.0) && at(5.1));
        let never_off = SwitchingCard { mode: SwitchMode::Blink, on: 1.0, off: 0.0, ..Default::default() };
        assert!(never_off.shines_at(0.0) && never_off.shines_at(7.5));
    }
}
