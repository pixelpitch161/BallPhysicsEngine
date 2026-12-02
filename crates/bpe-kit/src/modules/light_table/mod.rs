//! A Light scene's cards (Light mode part 2, `docs/superpowers/plans/light-mode/part2-light-scenes.md`): their
//! settings as data. The scene's **Table** (its walls), **Air** (the haze) and **Engine** (how far paths go), a Light's
//! **Source** and **Spectrum**, a Piece's and a Volume's **Shape**, a Piece's **Material** and a Volume's **Medium**.
//! `things::light_table::setup` reads them into the `bpe-light` engine's table.
//!
//! Lengths are pixels of the 1080 x 1920 screen, as a thing's place is. No setting here takes keyframes or pulses yet
//! (poses and keyframes come with motion, part 4), and none varies across balls.

use bpe_core::{Choice, ModuleKind, Registry, SettingDef, Settings, SlotId};

use crate::things::light_table as things;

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
/// A Piece's or a Volume's Shape card.
pub const SHAPE: &str = "light.shape";
/// A Piece's Material card.
pub const MATERIAL: &str = "light.material";
/// A Volume's Medium card.
pub const MEDIUM: &str = "light.medium";

/// Every Light card kind's id.
pub const CARDS: [&str; 8] = [TABLE, AIR, ENGINE, SOURCE, SPECTRUM, SHAPE, MATERIAL, MEDIUM];

/// What a side of the room does to light that reaches it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum WallKind {
    /// Light leaves the room.
    Open,
    /// Light is soaked up.
    #[default]
    Black,
    /// Light is scattered back and the wall glows where it lands.
    White,
    /// A silver mirror.
    Mirror,
}

/// The scene's Table card: its four walls.
#[derive(Clone, Debug, Default, PartialEq, Settings)]
pub struct TableCard {
    #[setting(label = "Left wall", simple, group = "Walls")]
    pub left: WallKind,
    #[setting(label = "Right wall", simple, group = "Walls")]
    pub right: WallKind,
    #[setting(label = "Top wall", simple, group = "Walls")]
    pub top: WallKind,
    #[setting(label = "Bottom wall", simple, group = "Walls")]
    pub bottom: WallKind,
}

/// The scene's Air card: the haze that shows the light's paths.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct LightAirCard {
    /// How strongly the haze shows beams.
    #[setting(label = "Haze", range(0, 20), span(0, 4), unit = "/m", simple, group = "Haze")]
    pub haze: f32,
    /// How much of a beam's light the haze takes away over a long way.
    #[setting(label = "Thins beams", range(0, 5), span(0, 1), unit = "/m", group = "Haze")]
    pub thinning: f32,
}

impl Default for LightAirCard {
    fn default() -> Self {
        Self { haze: 1.0, thinning: 0.05 }
    }
}

/// The scene's Engine card: how far the light's paths go.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct EngineCard {
    /// Surfaces a path may meet before it ends.
    #[setting(label = "Bounces", range(1, 512), simple, group = "Paths")]
    pub bounces: u32,
    /// How many times light may be scattered by white surfaces and smoke and go on; 0 means they only glow.
    #[setting(label = "Scatter bounces", range(0, 8), group = "Paths")]
    pub scatter: u32,
    /// How far glass splits white light into colours: 0 not at all, 1 as the real glass does, more for show.
    #[setting(label = "Colour split", range(0, 5), span(0, 3), unit = "×", simple, group = "Paths")]
    pub split: f32,
}

impl Default for EngineCard {
    fn default() -> Self {
        Self { bounces: 64, scatter: 2, split: 1.0 }
    }
}

/// What kind of light a Light is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum SourceKind {
    /// Parallel light, a set width.
    #[default]
    WhiteBeam,
    /// A thin beam.
    Laser,
    /// A point or small disc sending light every way.
    Lamp,
}

/// A Light's Source card. A beam or laser shines along its turn (to the right when not turned).
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SourceCard {
    #[setting(label = "Type", simple, group = "Source")]
    pub kind: SourceKind,
    /// How wide the beam is.
    #[setting(
        label = "Width",
        range(0.5, 4000),
        span(1, 400),
        unit = "px",
        simple,
        group = "Source",
        when = "kind!=lamp"
    )]
    pub width: f32,
    /// How softly the beam's edges fade, as a share of its width.
    #[setting(label = "Soft edges", range(0, 1), group = "Source", when = "kind=white_beam")]
    pub soft: f32,
    /// How big the lamp is across (0: a point).
    #[setting(label = "Size", range(0, 400), span(0, 100), unit = "px", simple, group = "Source", when = "kind=lamp")]
    pub size: f32,
    /// How much light it sends: the haze and the exposure do the rest.
    #[setting(label = "Brightness", range(0, 1000), span(0, 10), simple, group = "Source")]
    pub brightness: f32,
}

/// A new Light's Brightness. The engine's power is this times `setup::POWER_PER_BRIGHTNESS`, chosen so the new Light
/// scene sits well at the stage's exposure of 1 (`the_new_scene_sits_well_at_exposure_one`).
pub const BRIGHTNESS: f32 = 1.0;

impl Default for SourceCard {
    fn default() -> Self {
        Self { kind: SourceKind::WhiteBeam, width: 38.0, soft: 0.05, size: 8.0, brightness: BRIGHTNESS }
    }
}

/// The colours a Light sends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum LightColour {
    /// White daylight, every colour.
    #[default]
    Daylight,
    /// One colour, as a laser sends.
    Line,
    /// The warm light of something hot, such as a bulb's filament.
    Glow,
}

/// A Light's Spectrum card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SpectrumCard {
    #[setting(label = "Colour", simple, group = "Light colour")]
    pub colour: LightColour,
    /// The colour's wavelength: 380 is violet, 532 green, 638 red.
    #[setting(
        label = "Wavelength",
        range(380, 780),
        unit = "nm",
        simple,
        group = "Light colour",
        when = "colour=line"
    )]
    pub nm: f32,
    /// How hot: 1900 is a candle, 3200 a halogen bulb, 6500 daylight.
    #[setting(
        label = "Temperature",
        range(1000, 15000),
        span(1000, 12000),
        unit = "K",
        simple,
        group = "Light colour",
        when = "colour=glow"
    )]
    pub kelvin: f32,
}

impl Default for SpectrumCard {
    fn default() -> Self {
        Self { colour: LightColour::Daylight, nm: 532.0, kelvin: 3200.0 }
    }
}

/// A Piece's or a Volume's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum PieceForm {
    /// An equilateral triangle, a corner up.
    #[default]
    Prism,
    /// A rectangle.
    Block,
    /// A circle.
    Ball,
    /// Two equal curved faces.
    Lens,
    /// A straight line (a mirror, a screen, a stop).
    Line,
}

/// A Piece's or a Volume's Shape card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct ShapeCard {
    #[setting(label = "Shape", simple, group = "Outline")]
    pub form: PieceForm,
    /// A prism's side, a ball's width, a lens's height, a line's length.
    #[setting(
        label = "Size",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form!=block"
    )]
    pub size: f32,
    #[setting(
        label = "Width",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=block"
    )]
    pub width: f32,
    #[setting(
        label = "Height",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=block"
    )]
    pub height: f32,
    /// How thick the lens is at its middle (at most nine tenths of its height).
    #[setting(
        label = "Thickness",
        range(1, 2000),
        span(1, 400),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=lens"
    )]
    pub thickness: f32,
}

impl Default for ShapeCard {
    fn default() -> Self {
        Self { form: PieceForm::Prism, size: 260.0, width: 300.0, height: 200.0, thickness: 60.0 }
    }
}

/// What a Piece is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum LightMaterial {
    /// Ordinary clear glass: splits colours a little.
    #[default]
    CrownGlass,
    /// Heavy glass: splits colours strongly.
    FlintGlass,
    Water,
    /// A hole: a piece of air inside another piece.
    Air,
    /// Clear glass that bends and splits as much as you set.
    CustomGlass,
    /// A silver mirror.
    Mirror,
    /// Soaks up all the light (a stop).
    Black,
    /// Scatters the light that lands on it and glows (a screen).
    White,
}

impl LightMaterial {
    /// Whether light goes through it (glass, water and air): a line can't be made of it.
    pub fn see_through(self) -> bool {
        !matches!(self, LightMaterial::Mirror | LightMaterial::Black | LightMaterial::White)
    }
}

/// A Piece's Material card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MaterialCard {
    #[setting(label = "Material", simple, group = "Made of")]
    pub kind: LightMaterial,
    /// How strongly it bends light (its index, at yellow light): water is 1.33, glass about 1.5, diamond 2.42.
    #[setting(label = "Bends", range(1, 4), span(1, 3), simple, group = "Made of", when = "kind=custom_glass")]
    pub index: f32,
    /// How little it splits colours (its Abbe number): lower splits more; heavy flint is about 25, crown 64.
    #[setting(label = "Abbe number", range(5, 100), group = "Made of", when = "kind=custom_glass")]
    pub abbe: f32,
}

impl Default for MaterialCard {
    fn default() -> Self {
        Self { kind: LightMaterial::CrownGlass, index: 1.5, abbe: 40.0 }
    }
}

/// A Volume's Medium card: smoke.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MediumCard {
    /// How often light is scattered inside it.
    #[setting(label = "Thickness", range(0, 200), span(0, 40), unit = "/m", simple, group = "Smoke patch")]
    pub density: f32,
    /// How strongly it shows light passing through.
    #[setting(label = "Shows light", range(0, 50), span(0, 10), unit = "/m", simple, group = "Smoke patch")]
    pub shows: f32,
}

impl Default for MediumCard {
    fn default() -> Self {
        Self { density: 8.0, shows: 3.0 }
    }
}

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
fn cards() -> [LightCard; 8] {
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
            "The light's colours: white daylight, one colour, or a warm glow.",
            SlotId::Spectrum,
            SpectrumCard::defs,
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
            "What the piece is made of: glass, water, a mirror, a stop or a screen.",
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
    ]
}

/// Adds every Light card kind.
pub fn register(reg: &mut Registry) {
    for c in cards() {
        reg.add_module(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_core::SimKind;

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
        let fits = |id: &str, kind: &str| reg.module(id).unwrap().fits(kind);
        assert!(fits(SOURCE, things::SOURCE) && fits(SPECTRUM, things::SOURCE));
        assert!(fits(SHAPE, things::PIECE) && fits(SHAPE, things::VOLUME));
        assert!(fits(MATERIAL, things::PIECE) && !fits(MATERIAL, things::VOLUME));
        assert!(fits(MEDIUM, things::VOLUME) && !fits(MEDIUM, things::PIECE));
    }

    #[test]
    fn light_settings_take_no_keys_or_pulses() {
        let reg = crate::registry();
        for id in CARDS {
            let kind = reg.module(id).unwrap();
            for d in kind.settings() {
                assert!(!d.flags.pulse && !d.flags.keyframe, "{id} {}", d.key);
                assert!(kind.vary(d.key).is_none(), "{id} {}", d.key);
            }
        }
        assert!(!LightMaterial::Mirror.see_through() && LightMaterial::Air.see_through());
        assert_eq!(<SourceKind as Choice>::from_name("white_beam"), Some(SourceKind::WhiteBeam));
    }
}
