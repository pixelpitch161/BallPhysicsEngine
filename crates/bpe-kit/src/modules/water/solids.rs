//! The cards of a Water scene's solid things: **Material** (the Course's Rock card too),
//! a Piece's **Shape**, a Wall's **Line**, and **Moves**. What a Shape or a Line is as solid is in
//! [`super::pieces`].

use bpe_core::{Choice, Color, Settings, ShapePath};
use glam::Vec2;

/// What a solid is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum MaterialKind {
    #[default]
    Rock,
    Glass,
    Paper,
    Basalt,
    /// One flat colour, with no texture.
    Flat,
}

/// The Material card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MaterialCard {
    #[setting(label = "Material", simple, group = "Material")]
    pub material: MaterialKind,
    #[setting(label = "Colour", simple, keyframe, group = "Material")]
    pub colour: Color,
    /// The colour its texture is mixed with (the veins in rock, the fibres in paper).
    #[setting(label = "Second colour", when = "material!=flat", keyframe, group = "Material")]
    pub second_colour: Color,
    /// How big its texture's grain is.
    #[setting(
        label = "Texture size",
        when = "material!=flat",
        range(1, 1e9),
        span(10, 400),
        unit = "px",
        group = "Material"
    )]
    pub texture_size: f32,
    /// How far its edges round back from the front, which the lamps pick out.
    #[setting(label = "Depth", range(0, 1e9), span(0, 40), unit = "px", group = "Material")]
    pub depth: f32,
    /// 0 is polished and shines, 1 is matt.
    #[setting(label = "Roughness", range(0, 1), span(0, 1), group = "Material")]
    pub roughness: f32,
    /// A drawn line round its edge (0: none).
    #[setting(label = "Outline", range(0, 1e9), span(0, 10), unit = "px", group = "Material")]
    pub outline: f32,
    #[setting(label = "Outline colour", when = "outline", group = "Material")]
    pub outline_colour: Color,
    /// How much it darkens where liquid has touched it.
    #[setting(label = "Wet marks", range(0, 1), span(0, 1), group = "Material")]
    pub wet_marks: f32,
    /// How much the lamps and the light round it light its face past its edge: 0 lights only its edge, 1 its
    /// whole lit side.
    #[setting(label = "Takes light", range(0, 1e9), span(0, 2), keyframe, group = "Material")]
    pub takes_light: f32,
    /// How much liquid clings to it: at 0 it is waxy and water beads up on it and rolls off, at 1
    /// it is soaked and water spreads over it in a film.
    #[setting(label = "Wetting", range(0, 1), span(0, 1), simple, group = "Material")]
    pub wetting: f32,
}

impl Default for MaterialCard {
    fn default() -> Self {
        Self {
            material: MaterialKind::Rock,
            colour: Color::rgb(0x6b, 0x5e, 0x52),
            second_colour: Color::rgb(0x3d, 0x35, 0x2f),
            texture_size: 120.0,
            depth: 12.0,
            roughness: 0.6,
            outline: 0.0,
            outline_colour: Color::rgb(0, 0, 0),
            wet_marks: 0.5,
            takes_light: 1.0,
            wetting: bpe_water::DEFAULT_WETTING,
        }
    }
}

/// The ready-made pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum PieceKind {
    #[default]
    Ramp,
    Funnel,
    Pipe,
    Sieve,
    Basin,
    Step,
    Pillar,
    Wheel,
    Bucket,
    Gate,
    Float,
    /// An outline you draw yourself.
    Custom,
}

/// A Piece's Shape card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct PieceShape {
    #[setting(label = "Piece", simple, group = "Shape")]
    pub piece: PieceKind,
    /// How wide and how tall it is.
    #[setting(label = "Size", unit = "px", simple, group = "Shape")]
    pub size: Vec2,
    /// Mirrors it left to right.
    #[setting(label = "Flip", group = "Shape")]
    pub flip: bool,
    /// Cuts its shape out of the course instead of adding to it: a solid piece leaves a hole of its
    /// shape, and a hollow one (a pipe, a basin) opens its inside, with its own walls round it.
    #[setting(label = "Cuts", group = "Shape")]
    pub cuts: bool,
    /// How thick a basin's, funnel's, pipe's or bucket's walls, a wheel's paddles and a sieve's bars
    /// are.
    #[setting(
        label = "Thickness",
        when = "piece=basin or piece=funnel or piece=pipe or piece=sieve or piece=bucket or piece=wheel",
        range(1, 1e9),
        span(2, 80),
        unit = "px",
        group = "Shape"
    )]
    pub thickness: f32,
    /// How wide a funnel's mouth and a sieve's gaps are.
    #[setting(
        label = "Opening",
        when = "piece=funnel or piece=sieve",
        range(0, 1e9),
        span(0, 200),
        unit = "px",
        group = "Shape"
    )]
    pub opening: f32,
    #[setting(label = "Outline", when = "piece=custom", group = "Shape")]
    pub path: ShapePath,
}

impl Default for PieceShape {
    fn default() -> Self {
        Self {
            piece: PieceKind::Ramp,
            size: Vec2::new(300.0, 200.0),
            flip: false,
            cuts: false,
            thickness: 16.0,
            opening: 40.0,
            path: ShapePath::circle(),
        }
    }
}

/// How a wall's line ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum LineEnds {
    #[default]
    Round,
    Square,
}

/// A Wall's Line card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct WallLine {
    /// The line's points, round the wall's place.
    #[setting(label = "Points", group = "Shape")]
    pub points: Vec<[f32; 2]>,
    #[setting(label = "Thickness", range(1, 1e9), span(2, 200), unit = "px", simple, group = "Shape")]
    pub thickness: f32,
    /// Runs a smooth curve through the points instead of straight lines.
    #[setting(label = "Curved", group = "Shape")]
    pub curved: bool,
    #[setting(label = "Ends", group = "Shape")]
    pub ends: LineEnds,
    /// Cuts the line out of the course instead of adding to it: a channel.
    #[setting(label = "Cuts", group = "Shape")]
    pub cuts: bool,
}

impl Default for WallLine {
    fn default() -> Self {
        Self {
            points: vec![[-150.0, 0.0], [150.0, 0.0]],
            thickness: 24.0,
            curved: false,
            ends: LineEnds::Round,
            cuts: false,
        }
    }
}

/// How a Piece or a Wall moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum MovesKind {
    /// It stays where it is, as part of the course.
    #[default]
    Fixed,
    /// It follows its keyframes, and pushes the water as it goes.
    Keyframed,
    /// The water and gravity move it.
    Driven,
}

/// What holds a driven piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum Joint {
    /// Nothing: it floats or sinks.
    #[default]
    Free,
    /// It turns round its place (a wheel, a tipping bucket, a gate).
    Pin,
    /// It slides along a line.
    Slide,
}

/// The Moves card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MovesCard {
    #[setting(label = "Moves", simple, group = "Motion")]
    pub moves: MovesKind,
    /// How far it is from its place.
    #[setting(label = "Position", when = "moves=keyframed", unit = "px", keyframe, group = "Motion")]
    pub offset: Vec2,
    #[setting(label = "Turn", when = "moves=keyframed", span(-360, 360), unit = "°", keyframe, group = "Motion")]
    pub turn: f32,
    #[setting(
        label = "Scale",
        when = "moves=keyframed",
        range(0.01, 100),
        span(0.1, 4),
        unit = "×",
        keyframe,
        group = "Motion"
    )]
    pub scale: f32,
    #[setting(label = "Joint", when = "moves=driven", simple, group = "Joint")]
    pub joint: Joint,
    /// How heavy it is next to water: under 1 floats, over 1 sinks.
    #[setting(label = "Weight", when = "moves=driven", range(0.01, 1e9), span(0.1, 10), simple, group = "Joint")]
    pub weight: f32,
    /// How quickly it loses its speed.
    #[setting(label = "Drag", when = "moves=driven", range(0, 1e9), span(0, 1), group = "Joint")]
    pub drag: f32,
    /// How strongly it is pulled back to where it started (0: not at all).
    #[setting(label = "Spring", when = "moves=driven", range(0, 1e9), span(0, 1), group = "Joint")]
    pub spring: f32,
    /// Where it turns round, from its place (its own way up, as it was turned).
    #[setting(label = "Pin at", when = "moves=driven and joint=pin and !catches", unit = "px", group = "Joint")]
    pub pin_at: Vec2,
    /// Stops it going past two limits.
    #[setting(
        label = "Stops",
        when = "moves=driven and joint=slide or moves=driven and joint=pin and !catches",
        group = "Joint"
    )]
    pub stops: bool,
    /// How far it turns each way from how it starts.
    #[setting(
        label = "Stop from",
        when = "moves=driven and joint=pin and stops and !catches",
        span(-360, 360),
        unit = "°",
        group = "Joint"
    )]
    pub stop_low: f32,
    #[setting(label = "Stop to", when = "moves=driven and joint=pin and stops and !catches", span(-360, 360), unit = "°", group = "Joint")]
    pub stop_high: f32,
    /// How far it slides each way from where it starts, along its own up and down (down is more).
    #[setting(
        label = "Travel from",
        when = "moves=driven and joint=slide and stops",
        span(-1000, 1000),
        unit = "px",
        group = "Joint"
    )]
    pub travel_from: f32,
    #[setting(
        label = "Travel to",
        when = "moves=driven and joint=slide and stops",
        span(-1000, 1000),
        unit = "px",
        group = "Joint"
    )]
    pub travel_to: f32,
    /// Turns it by itself (0: no motor): clockwise is more.
    #[setting(
        label = "Motor",
        when = "moves=driven and joint=pin",
        span(-4, 4),
        unit = "turns/s",
        keyframe,
        group = "Joint"
    )]
    pub motor: f32,
    /// Slides it by itself (0: no motor): down its own way is more.
    #[setting(
        label = "Motor speed",
        when = "moves=driven and joint=slide",
        span(-1000, 1000),
        unit = "px/s",
        keyframe,
        group = "Joint"
    )]
    pub motor_speed: f32,
    /// How hard its motor drives it toward its speed (against the water and its weight).
    #[setting(
        label = "Motor strength",
        when = "moves=driven and joint!=free",
        range(0, 1),
        span(0, 1),
        group = "Joint"
    )]
    pub motor_strength: f32,
    /// It holds the liquid that falls into it as its own weight, like a bucket (a Bucket or a Basin;
    /// on a Pin it tips when full, round the point that makes it).
    #[setting(label = "Catches liquid", when = "moves=driven", group = "Joint")]
    pub catches: bool,
    /// How full it gets before it tips, of all it holds as it rests: 1 is to the brim.
    #[setting(
        label = "Tips when",
        when = "moves=driven and joint=pin and catches",
        range(0, 1),
        span(0, 1),
        group = "Joint"
    )]
    pub tips_when: f32,
    /// How far it can tip from upright (it rests leaning a little that way: Flip tips it the other).
    #[setting(
        label = "Tips to",
        when = "moves=driven and joint=pin and catches",
        range(20, 180),
        span(20, 180),
        unit = "°",
        group = "Joint"
    )]
    pub tips_to: f32,
}

impl Default for MovesCard {
    fn default() -> Self {
        Self {
            moves: MovesKind::Fixed,
            offset: Vec2::ZERO,
            turn: 0.0,
            scale: 1.0,
            joint: Joint::Free,
            weight: 1.0,
            drag: 0.1,
            spring: 0.0,
            pin_at: Vec2::ZERO,
            stops: false,
            stop_low: -90.0,
            stop_high: 90.0,
            travel_from: -100.0,
            travel_to: 100.0,
            motor: 0.0,
            motor_speed: 0.0,
            motor_strength: 0.5,
            catches: false,
            tips_when: 0.8,
            tips_to: 120.0,
        }
    }
}
