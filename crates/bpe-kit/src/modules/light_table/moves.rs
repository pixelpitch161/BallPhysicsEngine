//! A Light thing's **Moves** card (Light mode part 4, `docs/superpowers/plans/light-mode/part4-motion-rigs.md`,
//! decisions 3 and 4): its own Shift, Turn and Size, keyed to pose it, then a list of moves applied in order from the
//! top: Spin, Orbit, Swing, Slide along a path, Wobble, Ride on, Gear link, Aim at, Ripple, Jiggle and Breathe. Each
//! move is a layer of the card (`LayerSection::Force`, as Particles' forces); `things::light_table::motion` works out
//! where everything is at any moment from them, from the time alone.
//!
//! Angles are degrees, clockwise on the screen; lengths are pixels of the 1080 x 1920 screen; every number takes keys.

use bpe_core::{Choice, LayerSection, SettingDef, Settings, Target};
use glam::Vec2;

use crate::modules::look::layers::{Kind, no_more};

/// The card kind.
pub const MOVES: &str = "light.moves";

pub const SPIN: &str = "light.move.spin";
pub const ORBIT: &str = "light.move.orbit";
pub const SWING: &str = "light.move.swing";
pub const SLIDE: &str = "light.move.slide";
pub const WOBBLE: &str = "light.move.wobble";
pub const RIDE: &str = "light.move.ride";
pub const GEAR: &str = "light.move.gear";
pub const AIM: &str = "light.move.aim";
pub const RIPPLE: &str = "light.move.ripple";
pub const JIGGLE: &str = "light.move.jiggle";
pub const BREATHE: &str = "light.move.breathe";

/// Every move kind, in the add menu's order.
pub const MOVE_KINDS: [&str; 11] = [SPIN, ORBIT, SWING, SLIDE, WOBBLE, RIDE, GEAR, AIM, RIPPLE, JIGGLE, BREATHE];

/// The key of the setting that names another thing, on the moves that have one.
pub const THING_KEY: &str = "to";

/// The Moves card's own settings: the pose, keyed to move a thing by keyframes.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MovesCard {
    /// How far it is from its place.
    #[setting(label = "Shift", unit = "px", simple, keyframe, group = "Pose")]
    pub shift: Vec2,
    /// How far it is turned past its own turn (clockwise).
    #[setting(label = "Turn", span(-360, 360), unit = "°", simple, keyframe, group = "Pose")]
    pub turn: f32,
    /// How big it is: its outline, or a light's width and length (never its brightness).
    #[setting(label = "Size", range(0.01, 100), span(0.1, 4), unit = "×", simple, keyframe, group = "Pose")]
    pub size: f32,
}

impl Default for MovesCard {
    fn default() -> Self {
        Self { shift: Vec2::ZERO, turn: 0.0, size: 1.0 }
    }
}

/// Which way a thing turns or goes round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Choice)]
pub enum Direction {
    #[default]
    Clockwise,
    Anticlockwise,
}

impl Direction {
    /// +1 clockwise (the screen's own way), -1 anticlockwise.
    pub fn sign(self) -> f32 {
        match self {
            Direction::Clockwise => 1.0,
            Direction::Anticlockwise => -1.0,
        }
    }

    /// The other way.
    pub fn other(self) -> Self {
        match self {
            Direction::Clockwise => Direction::Anticlockwise,
            Direction::Anticlockwise => Direction::Clockwise,
        }
    }
}

/// Spin: turns round its own place.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SpinMove {
    #[setting(label = "Turns a minute", range(-10000, 10000), span(0, 60), simple, keyframe)]
    pub rate: f32,
    #[setting(label = "Direction", simple)]
    pub direction: Direction,
    /// How long it takes to reach its speed from standing still at the start of the video (0: at once).
    #[setting(label = "Speeds up over", range(0, 600), span(0, 10), unit = "s")]
    pub speed_up: f32,
    /// How long before the video's end it starts slowing to a stop (0: it doesn't).
    #[setting(label = "Slows down over", range(0, 600), span(0, 10), unit = "s")]
    pub slow_down: f32,
}

impl Default for SpinMove {
    fn default() -> Self {
        Self { rate: 10.0, direction: Direction::Clockwise, speed_up: 0.0, slow_down: 0.0 }
    }
}

/// Orbit: goes round a thing or a point.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct OrbitMove {
    /// The thing it goes round; none for the point below.
    #[setting(label = "Around", simple)]
    pub to: Target,
    /// The point it goes round, when it goes round no thing.
    #[setting(label = "Centre", unit = "px", simple, keyframe)]
    pub centre: Vec2,
    #[setting(label = "Radius", range(0, 10000), span(0, 1000), unit = "px", simple, keyframe)]
    pub radius: f32,
    #[setting(label = "Turns a minute", range(-10000, 10000), span(0, 60), simple, keyframe)]
    pub rate: f32,
    #[setting(label = "Direction", simple)]
    pub direction: Direction,
    /// Where on its ring it starts (0: to the right of the centre, then clockwise).
    #[setting(label = "Start angle", span(-180, 180), unit = "°", keyframe)]
    pub start: f32,
    /// How round the ring is: 1 a circle; less squashes it top to bottom.
    #[setting(label = "Oval", range(0.01, 10), span(0.1, 1), keyframe)]
    pub oval: f32,
    /// It turns as it goes round, so the same side always faces the centre.
    #[setting(label = "Keeps facing the centre")]
    pub facing: bool,
}

impl Default for OrbitMove {
    fn default() -> Self {
        Self {
            to: Target::Anything,
            centre: Vec2::ZERO,
            radius: 200.0,
            rate: 6.0,
            direction: Direction::Clockwise,
            start: 0.0,
            oval: 1.0,
            facing: false,
        }
    }
}

/// Swing: a real pendulum hanging from a pivot.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SwingMove {
    #[setting(label = "Pivot", unit = "px", simple, keyframe)]
    pub pivot: Vec2,
    /// How long its string is: a longer pendulum swings more slowly.
    #[setting(label = "Length", range(1, 10000), span(10, 1500), unit = "px", simple, keyframe)]
    pub length: f32,
    /// How far from hanging straight down it starts (it swings as far the other way).
    #[setting(label = "Starting angle", range(-179, 179), unit = "°", simple, keyframe)]
    pub angle: f32,
    /// How quickly its swing dies down (0: it swings for ever).
    #[setting(label = "Dies down", range(0, 100), span(0, 1), unit = "a second", keyframe)]
    pub damping: f32,
}

impl Default for SwingMove {
    fn default() -> Self {
        Self { pivot: Vec2::new(0.0, -300.0), length: 300.0, angle: 30.0, damping: 0.0 }
    }
}

/// What a slide does at the end of its path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Choice)]
pub enum Ends {
    /// It goes on round, from the last point back to the first.
    #[default]
    Loop,
    /// It turns back and goes the other way.
    ThereAndBack,
}

/// Slide along a path.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SlideMove {
    /// The path's points, in px from the thing's place.
    #[setting(label = "Path")]
    pub path: Vec<[f32; 2]>,
    #[setting(label = "Speed", range(-100000, 100000), span(0, 1000), unit = "px/s", simple, keyframe)]
    pub speed: f32,
    #[setting(label = "Ends", simple)]
    pub ends: Ends,
    /// The path runs smoothly through its points instead of in straight lines.
    #[setting(label = "Curved")]
    pub curved: bool,
    /// It turns to face the way it goes.
    #[setting(label = "Faces the way it goes")]
    pub face: bool,
}

impl Default for SlideMove {
    fn default() -> Self {
        Self {
            path: vec![[0.0, 0.0], [300.0, 0.0]],
            speed: 100.0,
            ends: Ends::ThereAndBack,
            curved: false,
            face: false,
        }
    }
}

/// Wobble: wanders smoothly about its place.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct WobbleMove {
    #[setting(label = "How far", range(0, 10000), span(0, 200), unit = "px", simple, keyframe)]
    pub far: f32,
    #[setting(label = "How far it turns", range(0, 360), span(0, 45), unit = "°", simple, keyframe)]
    pub turn: f32,
    #[setting(label = "How fast", range(0, 100), span(0, 4), unit = "a second", simple, keyframe)]
    pub rate: f32,
}

impl Default for WobbleMove {
    fn default() -> Self {
        Self { far: 20.0, turn: 5.0, rate: 0.5 }
    }
}

/// Ride on: carried by another thing, taking every move it has.
#[derive(Clone, Debug, Default, PartialEq, Settings)]
pub struct RideMove {
    #[setting(label = "On", simple)]
    pub to: Target,
}

/// Gear link: turns at a set ratio of another thing's turning.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct GearMove {
    #[setting(label = "To", simple)]
    pub to: Target,
    #[setting(label = "Turns", range(0, 1000), span(0, 12), simple, keyframe)]
    pub turns: f32,
    #[setting(label = "For each of its turns", range(0.01, 1000), span(1, 12), simple, keyframe)]
    pub per: f32,
    /// Turn the same way as it (meshed gears turn opposite ways).
    #[setting(label = "Same way")]
    pub same: bool,
}

impl Default for GearMove {
    fn default() -> Self {
        Self { to: Target::Anything, turns: 1.0, per: 1.0, same: false }
    }
}

/// Aim at: keeps pointing at a thing or a point.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct AimMove {
    /// The thing it points at; none for the point below.
    #[setting(label = "At", simple)]
    pub to: Target,
    #[setting(label = "Point", unit = "px", simple, keyframe)]
    pub point: Vec2,
    /// A turn on top of pointing straight at it.
    #[setting(label = "Extra turn", span(-180, 180), unit = "°", keyframe)]
    pub extra: f32,
}

impl Default for AimMove {
    fn default() -> Self {
        Self { to: Target::Anything, point: Vec2::ZERO, extra: 0.0 }
    }
}

/// Which part of an outline ripples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Choice)]
pub enum RippleEdge {
    #[default]
    WholeOutline,
    Top,
    Bottom,
    Left,
    Right,
}

/// Ripple: waves travelling along an edge or round the whole outline, up to three sets laid over each other.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct RippleMove {
    #[setting(label = "Edge", simple)]
    pub edge: RippleEdge,
    #[setting(label = "Height", range(0, 1000), span(0, 60), unit = "px", simple, keyframe, group = "First waves")]
    pub height: f32,
    #[setting(label = "Length", range(2, 10000), span(10, 600), unit = "px", simple, keyframe, group = "First waves")]
    pub length: f32,
    #[setting(label = "Speed", range(-10000, 10000), span(-300, 300), unit = "px/s", simple, keyframe, group = "First waves")]
    pub speed: f32,
    #[setting(label = "Height", range(0, 1000), span(0, 60), unit = "px", keyframe, group = "Second waves")]
    pub height2: f32,
    #[setting(label = "Length", range(2, 10000), span(10, 600), unit = "px", keyframe, group = "Second waves")]
    pub length2: f32,
    #[setting(label = "Speed", range(-10000, 10000), span(-300, 300), unit = "px/s", keyframe, group = "Second waves")]
    pub speed2: f32,
    #[setting(label = "Height", range(0, 1000), span(0, 60), unit = "px", keyframe, group = "Third waves")]
    pub height3: f32,
    #[setting(label = "Length", range(2, 10000), span(10, 600), unit = "px", keyframe, group = "Third waves")]
    pub length3: f32,
    #[setting(label = "Speed", range(-10000, 10000), span(-300, 300), unit = "px/s", keyframe, group = "Third waves")]
    pub speed3: f32,
}

impl Default for RippleMove {
    fn default() -> Self {
        Self {
            edge: RippleEdge::WholeOutline,
            height: 8.0,
            length: 120.0,
            speed: 60.0,
            height2: 0.0,
            length2: 70.0,
            speed2: -40.0,
            height3: 0.0,
            length3: 45.0,
            speed3: 90.0,
        }
    }
}

impl RippleMove {
    /// Its three sets of waves: (height, length, speed).
    pub fn sets(&self) -> [(f32, f32, f32); 3] {
        [
            (self.height, self.length, self.speed),
            (self.height2, self.length2, self.speed2),
            (self.height3, self.length3, self.speed3),
        ]
    }
}

/// Jiggle: the outline wobbles like a drop of water.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct JiggleMove {
    #[setting(label = "How much", range(0, 1000), span(0, 60), unit = "px", simple, keyframe)]
    pub much: f32,
    #[setting(label = "How fast", range(0, 100), span(0, 6), unit = "a second", simple, keyframe)]
    pub rate: f32,
    #[setting(label = "Lobes", range(2, 8), simple)]
    pub lobes: u32,
}

impl Default for JiggleMove {
    fn default() -> Self {
        Self { much: 10.0, rate: 1.5, lobes: 3 }
    }
}

/// How a thing breathes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Choice)]
pub enum BreatheWay {
    /// It grows and shrinks.
    #[default]
    AllRound,
    /// It fattens and thins along one direction (a lens changing strength).
    AlongADirection,
}

/// Breathe: grows and shrinks, or fattens and thins along a direction.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct BreatheMove {
    #[setting(label = "Way", simple)]
    pub way: BreatheWay,
    /// The direction it fattens along, as it stands unturned (0: across).
    #[setting(label = "Direction", span(-180, 180), unit = "°", when = "way=along_a_direction", keyframe)]
    pub direction: f32,
    #[setting(label = "How far", range(0, 99), span(0, 50), unit = "%", simple, keyframe)]
    pub far: f32,
    #[setting(label = "How fast", range(0, 100), span(0, 4), unit = "a second", simple, keyframe)]
    pub rate: f32,
}

impl Default for BreatheMove {
    fn default() -> Self {
        Self { way: BreatheWay::AllRound, direction: 0.0, far: 10.0, rate: 0.5 }
    }
}

/// Every move kind, in [`MOVE_KINDS`]' order.
pub fn kinds() -> Vec<Kind> {
    let kind = |id, name, help, settings: fn() -> &'static [SettingDef]| Kind {
        id,
        name,
        help,
        section: LayerSection::Force,
        repeats: true,
        base: false,
        card: MOVES,
        takes_subs: false,
        settings,
        dynamic: no_more,
    };
    vec![
        kind(SPIN, "Spin", "Turns round its own place, speeding up and slowing down if you like.", SpinMove::defs),
        kind(ORBIT, "Orbit", "Goes round a thing or a point, on a circle or an oval.", OrbitMove::defs),
        kind(SWING, "Swing", "Swings like a real pendulum from a pivot, dying down if you like.", SwingMove::defs),
        kind(
            SLIDE,
            "Slide along a path",
            "Travels along a path of points, round and round or there and back.",
            SlideMove::defs,
        ),
        kind(WOBBLE, "Wobble", "Wanders smoothly about its place and turns a little.", WobbleMove::defs),
        kind(RIDE, "Ride on", "Is carried by another thing, taking every move it has.", RideMove::defs),
        kind(GEAR, "Gear link", "Turns at a set ratio of another thing's turning, like meshed gears.", GearMove::defs),
        kind(AIM, "Aim at", "Keeps pointing at a thing or a point.", AimMove::defs),
        kind(RIPPLE, "Ripple", "Waves travel along one edge or round the whole outline.", RippleMove::defs),
        kind(JIGGLE, "Jiggle", "The outline wobbles like a drop of water.", JiggleMove::defs),
        kind(BREATHE, "Breathe", "Grows and shrinks, or fattens and thins along one direction.", BreatheMove::defs),
    ]
}

/// The name of move kind `id` ("Spin"), or `id` itself.
pub fn move_name(id: &str) -> &str {
    kinds().into_iter().find(|k| k.id == id).map_or(id, |k| k.name)
}
