//! The scene's room cards: the **Table** (its walls), the **Air** (the haze) and the **Engine** (how far paths go).

use bpe_core::{Choice, Settings};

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
    #[setting(label = "Haze", range(0, 20), span(0, 4), unit = "/m", simple, group = "Haze", keyframe)]
    pub haze: f32,
    /// How much of a beam's light the haze takes away over a long way.
    #[setting(label = "Thins beams", range(0, 5), span(0, 1), unit = "/m", group = "Haze", keyframe)]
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

/// A Light scene Camera's Exposure card (part 4: the shutter; part 5 adds exposure, long exposure, film glow and tone).
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct ExposureCard {
    /// How much of each frame the shutter is open: 0 freezes each frame, 0.5 blurs moving pieces as film does.
    #[setting(label = "Shutter", range(0, 1), unit = "of a frame", simple, group = "Shutter")]
    pub shutter: f32,
}

impl Default for ExposureCard {
    fn default() -> Self {
        Self { shutter: 0.5 }
    }
}
