//! A Light's cards: its **Source** (what kind of light, how big and bright), its **Spectrum** (its colours) and its
//! **Switching** (when it shines). Light mode parts 2 and 3.

use bpe_core::{Choice, Settings};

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
    /// A lamp that sends its light in a cone along its turn.
    Spotlight,
    /// A glowing tube: light every way from a line.
    Strip,
    /// Sunlight through a window: parallel light across the whole table, along its turn.
    Sun,
    /// A flat glowing panel: light from a line, to one side only.
    Panel,
}

/// How a lamp's or spotlight's light fades away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum Fades {
    /// Only as it spreads out over the table.
    #[default]
    Never,
    /// A little faster: bright near the lamp, gentle far off.
    Gently,
    /// As a real bulb's light does in a room.
    LikeARealLamp,
}

/// A Light's Source card. A beam, laser, sun or spotlight shines along its turn (to the right when not turned); a strip
/// or panel lies across its turn, a panel glowing to the side its turn points.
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
        when = "kind=white_beam|laser",
        keyframe
    )]
    pub width: f32,
    /// How softly the beam's edges (each ray's edges) fade, as a share of its width.
    #[setting(label = "Soft edges", range(0, 1), group = "Source", when = "kind=white_beam|sun", keyframe)]
    pub soft: f32,
    /// How big the lamp is across (0: a point).
    #[setting(
        label = "Size",
        range(0, 400),
        span(0, 100),
        unit = "px",
        simple,
        group = "Source",
        when = "kind=lamp|spotlight",
        keyframe
    )]
    pub size: f32,
    /// How wide the spotlight's cone is, edge to edge.
    #[setting(label = "Cone", range(1, 179), unit = "°", simple, group = "Source", when = "kind=spotlight", keyframe)]
    pub cone: f32,
    /// How softly the cone's edges fade.
    #[setting(label = "Soft cone", range(0, 60), unit = "°", group = "Source", when = "kind=spotlight", keyframe)]
    pub cone_soft: f32,
    /// How long the strip or panel is.
    #[setting(
        label = "Length",
        range(1, 4000),
        span(10, 1000),
        unit = "px",
        simple,
        group = "Source",
        when = "kind=strip|panel",
        keyframe
    )]
    pub length: f32,
    /// How many thin rays the light is cut into, with dark gaps as wide as the rays between them (1: one whole beam).
    #[setting(label = "Rays", range(1, 40), simple, group = "Rays", when = "kind=white_beam|sun")]
    pub rays: u32,
    /// How the light fades away from the lamp.
    #[setting(label = "Fades", simple, group = "Source", when = "kind=lamp|spotlight")]
    pub fades: Fades,
    /// How much light it sends: the haze and the exposure do the rest.
    #[setting(label = "Brightness", range(0, 1000), span(0, 10), simple, group = "Source", keyframe)]
    pub brightness: f32,
}

/// A new Light's Brightness. The engine's power is this times `setup::POWER_PER_BRIGHTNESS`, chosen so the new Light
/// scene sits well at the stage's exposure of 1 (`the_new_scene_sits_well_at_exposure_one`).
pub const BRIGHTNESS: f32 = 1.0;

impl Default for SourceCard {
    fn default() -> Self {
        Self {
            kind: SourceKind::WhiteBeam,
            width: 38.0,
            soft: 0.05,
            size: 8.0,
            cone: 40.0,
            cone_soft: 6.0,
            length: 300.0,
            rays: 1,
            fades: Fades::Never,
            brightness: BRIGHTNESS,
        }
    }
}

/// The colours a Light sends: real lights' spectra, one colour, or the glow of something hot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum LightColour {
    /// White daylight, every colour.
    #[default]
    Daylight,
    /// The sun's light, a touch warmer than daylight.
    Sunlight,
    /// A candle's deep orange.
    Candle,
    /// An old-fashioned bulb.
    WarmBulb,
    /// A halogen lamp.
    Halogen,
    /// A white LED: a blue peak and a broad yellow glow.
    LedBulb,
    /// A tube light: a few bright colours that add up to white.
    FluorescentTube,
    /// A street lamp's single yellow.
    SodiumLamp,
    /// A neon sign's reds.
    Neon,
    /// A mercury lamp's violet, blue, green and yellow lines.
    MercuryLamp,
    /// A red laser pointer (638 nm).
    RedLaser,
    /// A green laser pointer (532 nm).
    GreenLaser,
    /// A blue laser (450 nm).
    BlueLaser,
    /// One colour of your choosing.
    OneColour,
    /// The warm light of something hot, such as a bulb's filament, at a temperature you set.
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
        when = "colour=one_colour",
        keyframe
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
        when = "colour=glow",
        keyframe
    )]
    pub kelvin: f32,
}

impl Default for SpectrumCard {
    fn default() -> Self {
        Self { colour: LightColour::Daylight, nm: 532.0, kelvin: 3200.0 }
    }
}

/// When a Light shines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum SwitchMode {
    /// All the time.
    #[default]
    Steady,
    /// On and off over and over.
    Blink,
    /// Dark until a moment, then on.
    OffThenOn,
}

/// A Light's Switching card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SwitchingCard {
    #[setting(label = "Shines", simple, group = "Switching")]
    pub mode: SwitchMode,
    /// How long each flash lasts.
    #[setting(
        label = "On for",
        range(0.01, 600),
        span(0.05, 5),
        unit = "s",
        simple,
        group = "Switching",
        when = "mode=blink"
    )]
    pub on: f32,
    /// How long it is dark between flashes.
    #[setting(
        label = "Off for",
        range(0.01, 600),
        span(0.05, 5),
        unit = "s",
        simple,
        group = "Switching",
        when = "mode=blink"
    )]
    pub off: f32,
    /// When the first flash starts.
    #[setting(label = "First flash", range(0, 600), span(0, 10), unit = "s", group = "Switching", when = "mode=blink")]
    pub start: f32,
    /// When it comes on.
    #[setting(
        label = "Comes on at",
        range(0, 600),
        span(0, 10),
        unit = "s",
        simple,
        group = "Switching",
        when = "mode=off_then_on"
    )]
    pub at: f32,
}

impl Default for SwitchingCard {
    fn default() -> Self {
        Self { mode: SwitchMode::Steady, on: 0.5, off: 0.5, start: 0.0, at: 1.0 }
    }
}

impl SwitchingCard {
    /// Whether the light shines at `time` seconds.
    pub fn shines_at(&self, time: f32) -> bool {
        match self.mode {
            SwitchMode::Steady => true,
            SwitchMode::OffThenOn => time >= self.at,
            SwitchMode::Blink => {
                let (on, off) = (self.on.max(0.0), self.off.max(0.0));
                let period = on + off;
                if time < self.start || period <= 0.0 {
                    return time >= self.start && on > 0.0;
                }
                (time - self.start).rem_euclid(period) < on
            }
        }
    }
}
