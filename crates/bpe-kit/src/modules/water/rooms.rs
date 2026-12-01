//! The starting rooms (water fixes R2): what the New Water scene page offers beside the look. Each is
//! plain carving, the strokes the Carve tool would make, put on the Course's Carving card when the scene is
//! made (`things::water::start_water_scene_in`); nothing of the choice is kept. They are not built-in
//! scenes: no pours, no lamps of their own.

use bpe_core::{Stroke, Strokes};
use glam::Vec2;

use super::SCREEN;
use super::carve_shapes::{box_stroke, outline_stroke, oval_stroke};

/// A course to start from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StartingRoom {
    #[default]
    AllRock,
    OpenBox,
    TallJar,
    WideBasin,
    FunnelIntoJar,
    SteppedCascade,
    Zigzag,
}

impl StartingRoom {
    pub const ALL: [StartingRoom; 7] = [
        StartingRoom::AllRock,
        StartingRoom::OpenBox,
        StartingRoom::TallJar,
        StartingRoom::WideBasin,
        StartingRoom::FunnelIntoJar,
        StartingRoom::SteppedCascade,
        StartingRoom::Zigzag,
    ];

    pub fn title(self) -> &'static str {
        match self {
            StartingRoom::AllRock => "All rock",
            StartingRoom::OpenBox => "Open box",
            StartingRoom::TallJar => "Tall jar",
            StartingRoom::WideBasin => "Wide basin",
            StartingRoom::FunnelIntoJar => "Funnel into a jar",
            StartingRoom::SteppedCascade => "Stepped cascade",
            StartingRoom::Zigzag => "Zigzag",
        }
    }

    /// One line on what it is.
    pub fn words(self) -> &'static str {
        match self {
            StartingRoom::AllRock => "Solid rock: carve the whole course yourself.",
            StartingRoom::OpenBox => "One big room with rock walls round it.",
            StartingRoom::TallJar => "Open air at the top, a narrow neck into a tall jar.",
            StartingRoom::WideBasin => "A big room whose floor is a wide bowl.",
            StartingRoom::FunnelIntoJar => "A funnel narrows to a spout over a jar.",
            StartingRoom::SteppedCascade => "Steps with lips the water spills down, into a pit.",
            StartingRoom::Zigzag => "Slanted shelves the water runs back and forth on.",
        }
    }

    /// The room's strokes, oldest first, for a course of `size`: made for one screen and scaled evenly
    /// round the middle to fit another size.
    pub fn strokes(self, size: Vec2) -> Strokes {
        let scale = (size.x / SCREEN.x).min(size.y / SCREEN.y);
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let list = self.on_a_screen().into_iter().map(|s| scaled(s, scale)).collect();
        Strokes { list }
    }

    /// The room on one screen (1080 x 1920, the middle at 0, y down).
    fn on_a_screen(self) -> Vec<Stroke> {
        let v = Vec2::new;
        let dig = |a: Vec2, b: Vec2, corner: f32| box_stroke(a, b, corner, false);
        let open_box = || dig(v(-480.0, -900.0), v(480.0, 900.0), 40.0);
        match self {
            StartingRoom::AllRock => Vec::new(),
            StartingRoom::OpenBox => vec![open_box()],
            StartingRoom::TallJar => vec![
                dig(v(-480.0, -900.0), v(480.0, -520.0), 40.0),
                dig(v(-110.0, -560.0), v(110.0, -330.0), 0.0),
                dig(v(-260.0, -380.0), v(260.0, 880.0), 120.0),
            ],
            StartingRoom::WideBasin => vec![
                dig(v(-480.0, -900.0), v(480.0, 0.0), 40.0),
                dig(v(-480.0, -40.0), v(480.0, 560.0), 0.0),
                oval_stroke(v(-480.0, 260.0), v(480.0, 860.0), false),
            ],
            StartingRoom::FunnelIntoJar => vec![
                dig(v(-480.0, -900.0), v(480.0, -600.0), 40.0),
                outline_stroke(&[v(-480.0, -640.0), v(480.0, -640.0), v(60.0, -260.0), v(-60.0, -260.0)], 0.0, false),
                dig(v(-60.0, -300.0), v(60.0, -60.0), 0.0),
                dig(v(-300.0, -100.0), v(300.0, 880.0), 100.0),
            ],
            StartingRoom::SteppedCascade => {
                // Four treads from the left wall, 300 px apart, each with a lip at its front; a pit at the
                // right.
                let mut steps = vec![v(-600.0, -400.0)];
                let (fronts, tops) = ([-295.0, -110.0, 75.0, 260.0], [-400.0, -100.0, 200.0, 500.0]);
                for (k, (front, top)) in fronts.into_iter().zip(tops).enumerate() {
                    if k > 0 {
                        steps.push(v(fronts[k - 1], top));
                    }
                    steps.extend([v(front - 24.0, top), v(front - 24.0, top - 30.0), v(front, top - 30.0)]);
                }
                steps.extend([v(260.0, 1000.0), v(-600.0, 1000.0)]);
                vec![open_box(), outline_stroke(&steps, 4.0, true)]
            }
            StartingRoom::Zigzag => {
                // Shelves from the left and the right wall in turn, each falling 160 px across and stopping
                // 240 px short of the other wall.
                let shelf = |from: Vec2, to: Vec2| Stroke {
                    points: vec![from.to_array(), to.to_array()],
                    size: 20.0,
                    strength: 1.0,
                    erase: true,
                    ..Default::default()
                };
                vec![
                    open_box(),
                    shelf(v(-560.0, -600.0), v(240.0, -440.0)),
                    shelf(v(560.0, -260.0), v(-240.0, -100.0)),
                    shelf(v(-560.0, 80.0), v(240.0, 240.0)),
                    shelf(v(560.0, 420.0), v(-240.0, 580.0)),
                ]
            }
        }
    }
}

/// `stroke` scaled by `k` round the world's middle.
fn scaled(stroke: Stroke, k: f32) -> Stroke {
    if k == 1.0 {
        return stroke;
    }
    let points = stroke.points.iter().map(|p| [p[0] * k, p[1] * k]).collect();
    Stroke { points, size: stroke.size * k, ..stroke }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::water::CarveMask;

    #[test]
    fn every_room_but_all_rock_is_one_open_room_with_air_at_the_top() {
        assert!(StartingRoom::AllRock.strokes(SCREEN).list.is_empty());
        for room in StartingRoom::ALL.into_iter().skip(1) {
            let strokes = room.strokes(SCREEN);
            assert!(strokes.is_finite(), "{room:?}");
            let mask = CarveMask::build(SCREEN, &strokes);
            assert!(mask.any_open(), "{room:?}");
            // A pour at the top has room.
            assert!(mask.at(Vec2::new(0.0, -800.0)) > 40.0, "{room:?}");
            assert!(mask.at(Vec2::new(-400.0, -800.0)) > 40.0, "{room:?}");
            // Every open sample is in the one room joined to the top.
            let top = mask.region_at(Vec2::new(0.0, -800.0)).unwrap();
            let filled = {
                let mut m = mask.clone();
                m.apply(&top.flipped());
                m
            };
            assert!(!filled.any_open(), "{room:?}: open room apart from the top's");
            assert_eq!(room.strokes(SCREEN), strokes, "{room:?} is the same every time");
            assert!(!room.title().is_empty() && !room.words().is_empty());
        }
    }

    #[test]
    fn the_rooms_hold_what_their_names_say() {
        let at =
            |room: StartingRoom, x: f32, y: f32| CarveMask::build(SCREEN, &room.strokes(SCREEN)).at(Vec2::new(x, y));
        // The jar's neck is narrow and its body wide.
        assert!(at(StartingRoom::TallJar, 0.0, -450.0) > 0.0 && at(StartingRoom::TallJar, 200.0, -450.0) < 0.0);
        assert!(at(StartingRoom::TallJar, 200.0, 400.0) > 0.0 && at(StartingRoom::TallJar, 400.0, 400.0) < 0.0);
        // The basin's floor dips in the middle.
        assert!(at(StartingRoom::WideBasin, 0.0, 840.0) > 0.0 && at(StartingRoom::WideBasin, 420.0, 840.0) < 0.0);
        // The funnel narrows to its spout, which falls into the jar.
        assert!(at(StartingRoom::FunnelIntoJar, 0.0, -200.0) > 0.0);
        assert!(at(StartingRoom::FunnelIntoJar, 200.0, -200.0) < 0.0);
        assert!(at(StartingRoom::FunnelIntoJar, 250.0, 600.0) > 0.0);
        // Each step's tread is rock under open air, with a lip at its front.
        for (x, y) in [(-400.0, -400.0), (-200.0, -100.0), (0.0, 200.0), (180.0, 500.0)] {
            assert!(at(StartingRoom::SteppedCascade, x, y + 20.0) < 0.0, "tread at {x} {y}");
            assert!(at(StartingRoom::SteppedCascade, x, y - 20.0) > 0.0, "air over {x} {y}");
        }
        assert!(at(StartingRoom::SteppedCascade, 370.0, 800.0) > 0.0, "the pit");
        // The shelves run from alternate walls.
        assert!(at(StartingRoom::Zigzag, -300.0, -548.0) < 0.0 && at(StartingRoom::Zigzag, 400.0, -470.0) > 0.0);
        assert!(at(StartingRoom::Zigzag, 300.0, -208.0) < 0.0 && at(StartingRoom::Zigzag, -400.0, -110.0) > 0.0);
    }

    #[test]
    fn a_room_scales_to_another_course_evenly() {
        let two = Vec2::new(2160.0, 3840.0);
        let a = StartingRoom::TallJar.strokes(SCREEN);
        let b = StartingRoom::TallJar.strokes(two);
        assert_eq!(a.list.len(), b.list.len());
        assert_eq!(b.list[2].size, 2.0 * a.list[2].size);
        assert_eq!(b.list[0].points[0], [2.0 * a.list[0].points[0][0], 2.0 * a.list[0].points[0][1]]);
    }
}
