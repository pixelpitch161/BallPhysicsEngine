//! What a scene simulates: bouncing balls, water running through a course, or an army's squads
//! fighting on a field. Each kind of scene has its own things, cards, editor and physics; no two
//! share a scene.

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
}

impl SimKind {
    pub const ALL: [SimKind; 3] = [SimKind::Balls, SimKind::Water, SimKind::Army];

    /// The name shown in the editor ("Water").
    pub fn name(self) -> &'static str {
        match self {
            SimKind::Balls => "Balls",
            SimKind::Water => "Water",
            SimKind::Army => "Army",
        }
    }

    /// The scene named in a sentence, with its article: "a Water scene", "an Army scene".
    pub fn a_scene(self) -> &'static str {
        match self {
            SimKind::Balls => "a Balls scene",
            SimKind::Water => "a Water scene",
            SimKind::Army => "an Army scene",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_is_balls_unless_it_says_water() {
        assert_eq!(SimKind::default(), SimKind::Balls);
        assert_eq!(SimKind::ALL.map(SimKind::name), ["Balls", "Water", "Army"]);
        assert_eq!(SimKind::ALL.map(SimKind::a_scene), ["a Balls scene", "a Water scene", "an Army scene"]);
    }
}
