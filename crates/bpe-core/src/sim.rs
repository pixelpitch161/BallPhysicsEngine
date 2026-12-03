//! What a scene simulates: bouncing balls, water running through a course, an army's squads
//! fighting on a field, sand pouring through a course, or light crossing a table of glass. Each kind of scene has its own things,
//! cards, editor and physics; no two share a scene.

use serde::{Deserialize, Serialize};

/// The kind of scene. A scene file that doesn't say is a Balls scene, so every file from before
/// Water scenes existed opens as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SimKind {
    #[default]
    Balls,
    Water,
    /// Squads of fighters on a grass field that fight on their own (Army mode).
    Army,
    /// Real grains of sand, from extremely fine sand to rocks, poured through a course (Sand mode).
    Sand,
    /// Light through glass on a table: beams, lasers and lamps bending, splitting and bouncing (Light mode).
    Light,
}

impl SimKind {
    pub const ALL: [SimKind; 5] = [SimKind::Balls, SimKind::Water, SimKind::Army, SimKind::Sand, SimKind::Light];

    /// The name shown in the editor ("Water").
    pub fn name(self) -> &'static str {
        match self {
            SimKind::Balls => "Balls",
            SimKind::Water => "Water",
            SimKind::Army => "Army",
            SimKind::Sand => "Sand",
            SimKind::Light => "Light",
        }
    }

    /// The scene named in a sentence, with its article: "a Water scene", "an Army scene".
    pub fn a_scene(self) -> &'static str {
        match self {
            SimKind::Balls => "a Balls scene",
            SimKind::Water => "a Water scene",
            SimKind::Army => "an Army scene",
            SimKind::Sand => "a Sand scene",
            SimKind::Light => "a Light scene",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_is_balls_unless_it_says_water() {
        assert_eq!(SimKind::default(), SimKind::Balls);
        assert_eq!(SimKind::ALL.map(SimKind::name), ["Balls", "Water", "Army", "Sand", "Light"]);
        assert_eq!(
            SimKind::ALL.map(SimKind::a_scene),
            ["a Balls scene", "a Water scene", "an Army scene", "a Sand scene", "a Light scene"]
        );
    }
}
