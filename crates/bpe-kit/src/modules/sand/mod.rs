//! A Sand scene's cards (Sand mode S2, `docs/superpowers/plans/sand-mode/s2-editor.md`): their
//! settings as data. The scene's **Sand world** (gravity, slow motion, the draft's grains, the back
//! and the rock), a Sand's **Grains**, **Feel** and **Colour**, a Spout's and a Fill's one card.
//! `things::sand::setup` reads them into the `bpe-sand` engine's inputs.
//!
//! No setting here pulses (a Sand scene has nothing to follow) and none varies across balls; only a
//! Spout's Width, Rate, Speed and Aim and the world's Gravity and Speed take keyframes (a Fill is
//! packed once, before the first frame).

use bpe_core::{Choice, Color, ModuleKind, Registry, SettingDef, Settings, SlotId, Target};
use bpe_sand::{Palette, Preset, SandKind};
use glam::Vec2;

use crate::things::sand as things;

/// The scene's Sand world card.
pub const WORLD: &str = "sand.world";
/// A Sand's Grains card.
pub const GRAINS: &str = "sand.grains";
/// A Sand's Feel card.
pub const FEEL: &str = "sand.feel";
/// A Sand's Colour card.
pub const COLOUR: &str = "sand.colour";
/// A Spout's card.
pub const SPOUT: &str = "sand.spout";
/// A Fill's card.
pub const FILL: &str = "sand.fill";

/// Every Sand card kind's id.
pub const CARDS: [&str; 6] = [WORLD, GRAINS, FEEL, COLOUR, SPOUT, FILL];

/// How big the draft's grains are against the true ones (Sand world's Draft grains).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum DraftGrains {
    /// The editor picks the size that plays live (never so big that it chokes an opening).
    #[default]
    Auto,
    /// The final's own grains: the draft is the final.
    TrueSize,
    TwiceTheSize,
    ThreeTimesTheSize,
    FourTimesTheSize,
}

impl DraftGrains {
    /// The fixed factor the choice asks for (none for Auto).
    pub fn fixed(self) -> Option<u32> {
        match self {
            DraftGrains::Auto => None,
            DraftGrains::TrueSize => Some(1),
            DraftGrains::TwiceTheSize => Some(2),
            DraftGrains::ThreeTimesTheSize => Some(3),
            DraftGrains::FourTimesTheSize => Some(4),
        }
    }
}

/// The scene's Sand world card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SandWorldCard {
    /// Which way, and how hard, the sand falls.
    #[setting(label = "Gravity", unit = "px/s²", simple, keyframe, group = "Sand")]
    pub gravity: Vec2,
    /// Slow motion: 1 is real time, 0.5 half speed.
    #[setting(label = "Speed", range(0.125, 1), span(0.125, 1), unit = "×", simple, keyframe, group = "Slow motion")]
    pub speed: f32,
    /// How big the draft's grains are: Auto picks a size that plays live.
    #[setting(label = "Draft grains", simple, group = "Draft")]
    pub draft: DraftGrains,
    /// What shows behind the sand.
    #[setting(label = "Back", group = "Back and rock")]
    pub back: Color,
    /// The course's colour.
    #[setting(label = "Rock", group = "Back and rock")]
    pub rock: Color,
}

impl Default for SandWorldCard {
    fn default() -> Self {
        Self {
            gravity: bpe_sand::numbers::GRAVITY,
            speed: 1.0,
            draft: DraftGrains::Auto,
            back: Color::rgb(0x14, 0x12, 0x16),
            rock: Color::rgb(0x4b, 0x48, 0x50),
        }
    }
}

/// A Sand's Grains card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct GrainsCard {
    /// The middle of the grains' sizes, from extremely fine sand (1 px) to rocks.
    #[setting(label = "Grain size", range(1, 100), unit = "px", simple, group = "Grains")]
    pub size: f32,
    /// How mixed the sizes are: the largest grain over the smallest.
    #[setting(label = "Size mix", range(1, 10), unit = "×", simple, group = "Grains")]
    pub mix: f32,
    /// 0 round, up to 1 jagged.
    #[setting(label = "Corners", range(0, 1), simple, group = "Grains")]
    pub corners: f32,
}

/// A Sand's Feel card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct FeelCard {
    /// How much the grains grip each other and the walls (sliding friction).
    #[setting(label = "Grip", range(0.1, 1), simple, group = "Feel")]
    pub grip: f32,
    /// How much they resist rolling.
    #[setting(label = "Rolling", range(0, 0.6), simple, group = "Feel")]
    pub rolling: f32,
    /// How much they bounce (restitution).
    #[setting(label = "Bounce", range(0.02, 0.85), simple, group = "Feel")]
    pub bounce: f32,
}

impl Default for GrainsCard {
    fn default() -> Self {
        preset_cards(Preset::BeachSand).0
    }
}

impl Default for FeelCard {
    fn default() -> Self {
        preset_cards(Preset::BeachSand).1
    }
}

impl GrainsCard {
    /// The engine's kind of sand these grains and `feel` make (the sketch's seed; every knob in range).
    pub fn kind(&self, feel: &FeelCard) -> SandKind {
        SandKind {
            size: self.size,
            mix: self.mix,
            corners: self.corners,
            grip: feel.grip,
            rolling: feel.rolling,
            bounce: feel.bounce,
            seed: SandKind::preset(Preset::BeachSand).seed,
        }
        .mended()
    }
}

/// A preset's Grains and Feel cards.
pub fn preset_cards(p: Preset) -> (GrainsCard, FeelCard) {
    let k = SandKind::preset(p);
    (
        GrainsCard { size: k.size, mix: k.mix, corners: k.corners },
        FeelCard { grip: k.grip, rolling: k.rolling, bounce: k.bounce },
    )
}

/// The presets a Sand can start from, with their titles, in the Start from row's order.
pub const PRESETS: [(Preset, &str); 7] = [
    (Preset::ExtremelyFine, "Extremely fine"),
    (Preset::FineSand, "Fine sand"),
    (Preset::BeachSand, "Beach sand"),
    (Preset::CoarseSand, "Coarse sand"),
    (Preset::Gravel, "Gravel"),
    (Preset::Rocky, "Rocky"),
    (Preset::SandWithPebbles, "Sand with pebbles"),
];

/// The preset these cards are exactly (within a hair), if any.
pub fn preset_of(grains: &GrainsCard, feel: &FeelCard) -> Option<Preset> {
    let near = |a: f32, b: f32| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
    PRESETS.into_iter().map(|(p, _)| p).find(|&p| {
        let (g, f) = preset_cards(p);
        near(grains.size, g.size)
            && near(grains.mix, g.mix)
            && near(grains.corners, g.corners)
            && near(feel.grip, f.grip)
            && near(feel.rolling, f.rolling)
            && near(feel.bounce, f.bounce)
    })
}

/// What grains of `px` middle size are called (the design's size names, on the 1080 px wide screen).
pub fn size_name(px: f32) -> &'static str {
    match px {
        p if p < 1.5 => "Extremely fine",
        p if p < 2.5 => "Fine sand",
        p if p < 4.0 => "Sand",
        p if p < 7.0 => "Coarse sand",
        p if p < 12.0 => "Grit",
        p if p < 30.0 => "Gravel",
        _ => "Rocky",
    }
}

/// A Sand's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum SandColours {
    /// Sand tones, and stone tones for grains of 10 px and up.
    #[default]
    Natural,
    DesertDusk,
    Rainbow,
    Ocean,
    Candy,
    Earth,
}

impl SandColours {
    pub const ALL: [SandColours; 6] = [
        SandColours::Natural,
        SandColours::DesertDusk,
        SandColours::Rainbow,
        SandColours::Ocean,
        SandColours::Candy,
        SandColours::Earth,
    ];

    /// The engine's palette.
    pub fn palette(self) -> Palette {
        match self {
            SandColours::Natural => Palette::Natural,
            SandColours::DesertDusk => Palette::DesertDusk,
            SandColours::Rainbow => Palette::Rainbow,
            SandColours::Ocean => Palette::Ocean,
            SandColours::Candy => Palette::Candy,
            SandColours::Earth => Palette::Earth,
        }
    }
}

/// A Sand's Colour card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct ColourCard {
    #[setting(label = "Colours", simple, group = "Sand colours")]
    pub colours: SandColours,
    /// How fast the pour's colour moves along the palette (levels a second; 64 go round it once), so a
    /// pile builds up in bands. A Fill's bands are this many levels each 100 px up.
    #[setting(
        label = "Drift",
        when = "colours!=natural",
        range(0, 1000),
        span(0, 30),
        unit = "/s",
        simple,
        group = "Sand colours"
    )]
    pub drift: f32,
}

impl Default for ColourCard {
    fn default() -> Self {
        Self { colours: SandColours::Natural, drift: 4.0 }
    }
}

impl ColourCard {
    /// The drift the engine is given, whatever the colours: the take keeps every grain's level, so
    /// changing Colours (even from Natural, whose tones don't follow levels) only changes the look.
    pub fn drift_used(&self) -> f32 {
        if self.drift.is_finite() { self.drift.max(0.0) } else { 0.0 }
    }
}

/// A Spout's card. Where it is, is the Spout's own place.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SpoutCard {
    /// Which Sand it pours.
    #[setting(label = "Sand", group = "Spout")]
    pub sand: Target,
    /// Its mouth's width.
    #[setting(label = "Width", range(1, 1e4), span(1, 400), unit = "px", simple, keyframe, group = "Spout")]
    pub width: f32,
    /// How much sand comes out: square pixels of sand a second.
    #[setting(label = "Rate", range(0, 1e7), span(0, 100000), unit = "px²/s", simple, keyframe, group = "Spout")]
    pub rate: f32,
    /// How fast the stream leaves the mouth.
    #[setting(label = "Speed", range(0, 1e5), span(0, 2000), unit = "px/s", keyframe, group = "Spout")]
    pub speed: f32,
    /// Which way it pours: 90 is straight down.
    #[setting(label = "Aim", span(-180, 180), unit = "°", keyframe, group = "Spout")]
    pub aim: f32,
    #[setting(label = "Starts at", range(0, 600), unit = "s", group = "Spout")]
    pub starts: f32,
    /// Off: it pours to the end of the scene, however long that is.
    #[setting(label = "Stops", group = "Spout")]
    pub stops: bool,
    #[setting(label = "Stops at", when = "stops", range(0, 600), unit = "s", group = "Spout")]
    pub stop_at: f32,
}

impl Default for SpoutCard {
    fn default() -> Self {
        let s = bpe_sand::Spout::default();
        Self {
            sand: Target::Kind(things::SAND.into()),
            width: s.width,
            rate: s.rate,
            speed: s.speed,
            aim: 90.0,
            starts: 0.0,
            stops: false,
            stop_at: 5.0,
        }
    }
}

/// A Fill's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum FillShape {
    /// A box of its Size round its place.
    #[default]
    Box,
    /// An outline drawn with the Fill tool.
    Drawn,
}

/// A Fill's card: sand already there when the video starts. Where it is, is the Fill's own place.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct FillCard {
    /// Which Sand it is.
    #[setting(label = "Sand", group = "Fill")]
    pub sand: Target,
    #[setting(label = "Shape", simple, group = "Fill")]
    pub shape: FillShape,
    /// The box's width and height.
    #[setting(label = "Size", when = "shape=box", unit = "px", simple, group = "Fill")]
    pub fill_size: Vec2,
    /// The drawn outline's points, round the Fill's place.
    #[setting(label = "Area", when = "shape=drawn", group = "Fill")]
    pub area: Vec<[f32; 2]>,
    /// How full: 0 to 1 of the outline's height, from its bottom up.
    #[setting(label = "How full", range(0, 1), simple, group = "Fill")]
    pub fullness: f32,
}

impl Default for FillCard {
    fn default() -> Self {
        Self {
            sand: Target::Kind(things::SAND.into()),
            shape: FillShape::Box,
            fill_size: Vec2::new(600.0, 400.0),
            area: Vec::new(),
            fullness: 1.0,
        }
    }
}

/// One Sand card kind: an id, a name, the slot it fills, its settings and the kinds of thing it goes on.
pub struct SandCard {
    id: &'static str,
    name: &'static str,
    help: &'static str,
    slot: SlotId,
    defs: fn() -> &'static [SettingDef],
    fits: &'static [&'static str],
}

impl ModuleKind for SandCard {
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

/// Every Sand card kind, in [`CARDS`]' order.
fn cards() -> [SandCard; 6] {
    let card = |id, name, help, slot, defs, fits| SandCard { id, name, help, slot, defs, fits };
    [
        card(
            WORLD,
            "Sand world",
            "The sand's world: which way it falls, slow motion, how big the draft's grains are, and the back and rock colours.",
            SlotId::SandWorld,
            SandWorldCard::defs,
            &["scene"],
        ),
        card(
            GRAINS,
            "Grains",
            "How big the grains are, how mixed their sizes, and how round or jagged.",
            SlotId::Grains,
            GrainsCard::defs,
            &[things::SAND],
        ),
        card(
            FEEL,
            "Feel",
            "How the grains feel: how much they grip, roll and bounce.",
            SlotId::SandFeel,
            FeelCard::defs,
            &[things::SAND],
        ),
        card(
            COLOUR,
            "Colour",
            "The sand's colours, and how fast a pour's colour drifts, so piles build up in bands.",
            SlotId::SandColour,
            ColourCard::defs,
            &[things::SAND],
        ),
        card(
            SPOUT,
            "Spout",
            "Where sand pours in: how wide, how much, how fast, which way, and when.",
            SlotId::Main,
            SpoutCard::defs,
            &[things::SPOUT],
        ),
        card(
            FILL,
            "Fill",
            "Sand already there when the video starts: a box or an outline you draw, and how full.",
            SlotId::Main,
            FillCard::defs,
            &[things::FILL],
        ),
    ]
}

/// Adds every Sand card kind.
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
    fn every_sand_card_is_registered_once_under_its_id() {
        let reg = crate::registry();
        let ids: Vec<&str> = cards().iter().map(|c| c.id).collect();
        assert_eq!(ids, CARDS);
        for id in CARDS {
            let kind = reg.module(id).unwrap_or_else(|| panic!("{id} is not registered"));
            assert!(kind.slot().in_sim(SimKind::Sand), "{id}");
            assert!(!kind.slot().in_sim(SimKind::Balls) && !kind.slot().in_sim(SimKind::Army), "{id}");
            assert!(!kind.settings().is_empty(), "{id}");
            for other in ["balls", "water_liquid", "water_pour", "water_course"] {
                assert!(!kind.fits(other), "{id} is a Sand scene's, not {other}'s");
            }
        }
        assert_eq!(reg.module(WORLD).unwrap().slot(), SlotId::SandWorld);
        assert!(reg.module(SPOUT).unwrap().fits(things::SPOUT) && reg.module(FILL).unwrap().fits(things::FILL));
        for id in [GRAINS, FEEL, COLOUR] {
            assert!(reg.module(id).unwrap().fits(things::SAND), "{id}");
        }
    }

    #[test]
    fn sand_settings_follow_nothing_and_vary_nothing() {
        let reg = crate::registry();
        let mut keyed = Vec::new();
        for id in CARDS {
            let kind = reg.module(id).unwrap();
            for d in kind.settings() {
                assert!(!d.flags.pulse, "{id} {}: a Sand scene has nothing to follow", d.key);
                assert!(kind.vary(d.key).is_none(), "{id} {}", d.key);
                if d.flags.keyframe {
                    keyed.push(format!("{id} {}", d.key));
                }
            }
        }
        assert_eq!(
            keyed,
            [
                "sand.world gravity",
                "sand.world speed",
                "sand.spout width",
                "sand.spout rate",
                "sand.spout speed",
                "sand.spout aim"
            ]
        );
        let w = SandWorldCard::default();
        assert_eq!((w.gravity, w.speed, w.draft), (Vec2::new(0.0, 4200.0), 1.0, DraftGrains::Auto));
    }

    #[test]
    fn the_presets_are_the_sketchs() {
        let (grains, feel) = preset_cards(Preset::BeachSand);
        assert_eq!((grains.size, grains.corners), (3.0, 0.0));
        assert_eq!(grains.mix, SandKind::preset(Preset::BeachSand).mix);
        assert_eq!((feel.grip, feel.rolling, feel.bounce), (0.6, 0.45, 0.2));
        assert_eq!(
            (GrainsCard::default(), FeelCard::default()),
            (grains.clone(), feel.clone()),
            "a new Sand is beach sand"
        );
        for (p, title) in PRESETS {
            let (g, f) = preset_cards(p);
            assert_eq!(g.kind(&f), SandKind::preset(p), "{title}");
        }
        assert_eq!(
            PRESETS.map(|(_, t)| t),
            ["Extremely fine", "Fine sand", "Beach sand", "Coarse sand", "Gravel", "Rocky", "Sand with pebbles"]
        );
        assert_eq!(preset_of(&grains, &feel), Some(Preset::BeachSand));
        assert_eq!(preset_of(&GrainsCard { size: 3.5, ..grains }, &feel), None);
    }

    #[test]
    fn size_names_mean_the_real_size() {
        let names = [1.0, 2.0, 3.0, 5.0, 10.0, 18.0, 45.0].map(size_name);
        assert_eq!(names, ["Extremely fine", "Fine sand", "Sand", "Coarse sand", "Grit", "Gravel", "Rocky"]);
        assert_eq!([1.49, 1.5, 2.49, 2.5, 3.99, 4.0, 29.9, 30.0].map(size_name)[1], "Fine sand");
        assert_eq!(size_name(30.0), "Rocky");
        assert_eq!(size_name(29.9), "Gravel");
    }

    #[test]
    fn colours_are_the_engines_palettes() {
        assert_eq!(SandColours::ALL.map(SandColours::palette), bpe_sand::Palette::ALL);
        assert_eq!(<SandColours as bpe_core::Choice>::from_name("desert_dusk"), Some(SandColours::DesertDusk));
        assert_eq!(DraftGrains::Auto.fixed(), None);
        assert_eq!(
            [DraftGrains::TrueSize, DraftGrains::TwiceTheSize, DraftGrains::ThreeTimesTheSize].map(DraftGrains::fixed),
            [Some(1), Some(2), Some(3)]
        );
        assert_eq!(DraftGrains::FourTimesTheSize.fixed(), Some(4));
    }
}
