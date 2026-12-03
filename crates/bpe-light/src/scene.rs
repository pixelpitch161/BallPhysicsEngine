//! A light table frozen at one frame: the table and its room, the pieces light meets, the lights, and how each piece
//! moves across the frame's shutter. Everything is in metres, the table's centre at the origin and y up.
//!
//! The list order of [`LightScene::pieces`] is the priority: where see-through pieces overlap, the one earlier in the
//! list holds the place (spec section 2, "Pieces inside pieces").

use glam::Vec2;

/// One table at one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct LightScene {
    pub table: Table,
    /// Earlier pieces win where see-through pieces overlap.
    pub pieces: Vec<Piece>,
    pub lights: Vec<Light>,
    pub engine: EngineSettings,
}

/// The table and the room around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Width and height in metres; the table spans `-size/2 ..= size/2`.
    pub size: Vec2,
    /// Left, right, bottom, top.
    pub walls: [Wall; 4],
    pub haze: Haze,
}

/// What a side of the room does to light that reaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wall {
    /// Light leaves the room.
    Open,
    /// Light is soaked up.
    Black,
    /// Light is scattered back (`albedo` of it) and the wall glows with `glow` of what lands on it.
    White { albedo: f32, glow: f32 },
    /// A silver mirror.
    Mirror,
}

/// The room's air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    /// How strongly the haze shows a path to the camera, per metre of path.
    pub visibility: f32,
    /// How much of a path's light the haze takes away, per metre (light left after `d` is `exp(-thinning d)`).
    pub thinning: f32,
}

/// Anything light meets.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub outline: Outline,
    pub material: Material,
    pub finish: Finish,
    pub motion: Motion,
    /// The share of the light meeting a surface that the surface sends to the camera (spec section 3, Look card).
    pub edge_catch: f32,
}

/// A piece's outline in its own frame (before its pose).
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub segs: Vec<Seg>,
    /// A closed outline has an inside and runs anticlockwise; an open one is a line (a flat mirror, a screen).
    pub closed: bool,
}

/// One exact piece of outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Line {
        a: Vec2,
        b: Vec2,
    },
    /// From `start` radians, turning `sweep` radians (positive = anticlockwise) round `centre`.
    Arc {
        centre: Vec2,
        radius: f32,
        start: f32,
        sweep: f32,
    },
}

/// Where a thing is: its own frame moved to `pos`, turned by `angle` radians anticlockwise, scaled by `scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: Vec2,
    pub angle: f32,
    pub scale: f32,
}

/// A thing's poses spread evenly across the frame's shutter (the first at its opening, the last at its closing). One
/// key means it stands still.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub keys: Vec<Pose>,
}

/// What a piece is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    /// Clear glass or liquid. `glow_inside` is how much the material shows light passing through it, per metre;
    /// `tint` colours it (coloured glass soaks up light by wavelength as it travels through).
    Glass {
        kind: Glass,
        glow_inside: f32,
        tint: Option<Tint>,
    },
    /// A test medium whose index changes along a direction: `n0 + gradient · p` in the piece's own frame (the room for
    /// curved paths, spec section 2). No colour split.
    Graded {
        n0: f32,
        gradient: Vec2,
    },
    Mirror(Metal),
    /// A beam splitter: reflects `reflect` of the light at every wavelength and passes the rest straight on.
    HalfMirror {
        reflect: f32,
    },
    /// Soaks up everything.
    Black,
    /// Scatters what lands on it (`albedo` of it) and glows with `glow` of it.
    White {
        albedo: f32,
        glow: f32,
    },
    /// A patch of smoke: `density` is how often light scatters inside, per metre; `visibility` how strongly it shows
    /// light passing, per metre.
    Smoke {
        density: f32,
        visibility: f32,
    },
}

/// Named clear materials with real index curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glass {
    /// N-BK7.
    Crown,
    /// N-SF11.
    Flint,
    /// Fused silica (Malitson 1965).
    FusedQuartz,
    /// PMMA (Sultanova 2009).
    Acrylic,
    /// Diamond (Peter 1923).
    Diamond,
    Water,
    /// Index 1: a piece of Air inside another piece is a hole in it.
    Air,
    /// Index at 587.56 nm and Abbe number set by hand.
    Custom {
        index: f32,
        abbe: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metal {
    Silver,
    Aluminium,
    Gold,
}

/// How coloured glass is coloured: a filter glass's curve and how deep (1: the catalogue glass's colour at 2 mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub filter: Filter,
    pub depth: f32,
}

/// The colour filter glasses (`optics::filter_transmission`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Red,
    Amber,
    Yellow,
    Green,
    Cyan,
    Blue,
    Violet,
    Magenta,
}

/// The surface of a see-through piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    Smooth,
    /// Rough: light passing or reflecting is spread, from 0 (smooth) to 1 (milky).
    Frosted {
        roughness: f32,
    },
}

/// A source of light.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub kind: LightKind,
    pub spectrum: Spectrum,
    /// Light sent per second, in the engine's own unit (exposure does the rest).
    pub power: f32,
    /// Fades with distance like a real lamp (Lamp and Spot): a path's light is times `fade / (fade + d)` after `d`
    /// metres; 0 is the flat table's own falloff.
    pub fade: f32,
    /// A beam or laser points along its pose's +x; a lamp sends everywhere from its pose.
    pub motion: Motion,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    /// Parallel light `width` metres wide, its edges fading over `softness` metres either side, cut into `rays` thin
    /// beams with equal dark gaps between them (1: one solid beam). With `enter`, paths that start outside the room
    /// begin where they enter it (a Sun: a beam as wide as the table from beyond its walls).
    Beam { width: f32, softness: f32, rays: u32, enter: bool },
    /// A thin beam.
    Laser { width: f32 },
    /// A point (`radius` 0) or small disc sending everywhere.
    Lamp { radius: f32 },
    /// A lamp sending only inside a cone `half_angle` radians either side of its +x, the edge fading over `softness`
    /// radians.
    Spot { radius: f32, half_angle: f32, softness: f32 },
    /// A line of light `length` metres long along its pose's y, every point sending every way.
    Strip { length: f32 },
    /// A line `length` metres long along its pose's y sending to its +x side, spread as a matt surface glows.
    Panel { length: f32 },
}

/// The colours a light sends.
#[derive(Clone, Debug, PartialEq)]
pub enum Spectrum {
    /// CIE D65.
    Daylight,
    /// Laser lines, nanometres, equal shares.
    Lines(Vec<f32>),
    /// Lines with their own shares: (nanometres, share).
    Weighted(Vec<(f32, f32)>),
    /// A continuous spectrum: the light every nanometre from 380 to 780 (401 numbers; any scale).
    Sampled(Vec<f32>),
    /// A hot body at this many kelvin.
    Blackbody(f32),
}

/// The Engine card's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineSettings {
    /// 0: no colour splitting; 1: the real materials; more for show.
    pub colour_split: f32,
    /// Surface events a path may have (64 by default, up to 512).
    pub max_events: u32,
    /// How many times one path may be scattered (0 to 8, default 2); 0 means scattering surfaces only glow.
    pub scatter_bounces: u32,
}

/// The part of the table the picture shows: its centre and height in metres (the width follows the picture).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub centre: Vec2,
    pub height: f32,
}

/// The most surface events a path may be given.
pub const MOST_EVENTS: u32 = 512;
/// The most scatter bounces.
pub const MOST_SCATTER_BOUNCES: u32 = 8;

impl Default for EngineSettings {
    fn default() -> Self {
        Self { colour_split: 1.0, max_events: 64, scatter_bounces: 2 }
    }
}

impl Default for Haze {
    fn default() -> Self {
        Self { visibility: 1.0, thinning: 0.05 }
    }
}

impl Table {
    /// A table of this size with all four walls the same.
    pub fn new(size: Vec2, wall: Wall) -> Self {
        Self { size, walls: [wall; 4], haze: Haze::default() }
    }
}

impl LightScene {
    pub fn new(table: Table) -> Self {
        Self { table, pieces: Vec::new(), lights: Vec::new(), engine: EngineSettings::default() }
    }

    /// The view that shows the whole table.
    pub fn whole_table(&self) -> View {
        View { centre: Vec2::ZERO, height: self.table.size.y }
    }
}

impl Pose {
    pub const IDENTITY: Pose = Pose { pos: Vec2::ZERO, angle: 0.0, scale: 1.0 };

    pub fn at(x: f32, y: f32) -> Self {
        Self { pos: Vec2::new(x, y), angle: 0.0, scale: 1.0 }
    }

    pub fn turned(self, angle: f32) -> Self {
        Self { angle, ..self }
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self { scale, ..self }
    }
}

impl Motion {
    pub fn still(pose: Pose) -> Self {
        Self { keys: vec![pose] }
    }

    /// Whether it moves during the shutter.
    pub fn moves(&self) -> bool {
        self.keys.windows(2).any(|w| w[0] != w[1])
    }
}

impl Outline {
    /// A closed polygon through `points` (anticlockwise).
    pub fn polygon(points: &[Vec2]) -> Self {
        let segs = (0..points.len()).map(|i| Seg::Line { a: points[i], b: points[(i + 1) % points.len()] }).collect();
        Self { segs, closed: true }
    }

    /// An axis-aligned rectangle centred on the origin.
    pub fn rect(w: f32, h: f32) -> Self {
        let (x, y) = (w / 2.0, h / 2.0);
        Self::polygon(&[Vec2::new(-x, -y), Vec2::new(x, -y), Vec2::new(x, y), Vec2::new(-x, y)])
    }

    /// A circle of radius `r` centred on the origin.
    pub fn circle(r: f32) -> Self {
        Self {
            segs: vec![Seg::Arc { centre: Vec2::ZERO, radius: r, start: 0.0, sweep: std::f32::consts::TAU }],
            closed: true,
        }
    }

    /// A regular polygon of `n` sides with corners at radius `r`, one corner at angle `first`.
    pub fn regular(n: usize, r: f32, first: f32) -> Self {
        let points: Vec<Vec2> = (0..n)
            .map(|i| {
                let a = f64::from(first) + std::f64::consts::TAU * i as f64 / n as f64;
                Vec2::new((f64::from(r) * a.cos()) as f32, (f64::from(r) * a.sin()) as f32)
            })
            .collect();
        Self::polygon(&points)
    }

    /// An open straight line from `a` to `b` (a flat mirror, a screen).
    pub fn line(a: Vec2, b: Vec2) -> Self {
        Self { segs: vec![Seg::Line { a, b }], closed: false }
    }

    /// A lens of two equal circular faces, `aperture` across (along y) and `thickness` thick at its middle (along x),
    /// centred on the origin. Convex.
    pub fn biconvex(aperture: f32, thickness: f32) -> Self {
        let h = f64::from(aperture) / 2.0;
        let s = f64::from(thickness) / 2.0; // sagitta of each face
        let r = (h * h + s * s) / (2.0 * s);
        let half = (h / r).asin();
        // Right face: centre to the left of the origin, arc round angle 0.
        let right = Seg::Arc {
            centre: Vec2::new((s - r) as f32, 0.0),
            radius: r as f32,
            start: -half as f32,
            sweep: (2.0 * half) as f32,
        };
        let left = Seg::Arc {
            centre: Vec2::new((r - s) as f32, 0.0),
            radius: r as f32,
            start: (std::f64::consts::PI - half) as f32,
            sweep: (2.0 * half) as f32,
        };
        Self { segs: vec![right, left], closed: true }
    }
}

impl Piece {
    /// A still piece at `pose` with a smooth finish and no edge catch.
    pub fn new(outline: Outline, material: Material, pose: Pose) -> Self {
        Self { outline, material, finish: Finish::Smooth, motion: Motion::still(pose), edge_catch: 0.0 }
    }

    /// A piece of clear `glass` (no glow inside).
    pub fn glass(outline: Outline, kind: Glass, pose: Pose) -> Self {
        Self::new(outline, Material::Glass { kind, glow_inside: 0.0, tint: None }, pose)
    }

    /// Whether light can be inside it (its list order decides which one holds a place).
    pub fn see_through(&self) -> bool {
        self.outline.closed
            && matches!(self.material, Material::Glass { .. } | Material::Graded { .. } | Material::Smoke { .. })
    }
}

impl Light {
    /// A white daylight beam pointing along `angle` from `pos`.
    pub fn beam(pos: Vec2, angle: f32, width: f32, power: f32) -> Self {
        Self {
            kind: LightKind::Beam { width, softness: width * 0.05, rays: 1, enter: false },
            spectrum: Spectrum::Daylight,
            power,
            fade: 0.0,
            motion: Motion::still(Pose { pos, angle, scale: 1.0 }),
        }
    }

    /// A 1 mm laser of one line.
    pub fn laser(pos: Vec2, angle: f32, nm: f32, power: f32) -> Self {
        Self {
            kind: LightKind::Laser { width: 0.001 },
            spectrum: Spectrum::Lines(vec![nm]),
            power,
            fade: 0.0,
            motion: Motion::still(Pose { pos, angle, scale: 1.0 }),
        }
    }

    /// A white lamp.
    pub fn lamp(pos: Vec2, radius: f32, power: f32) -> Self {
        Self {
            kind: LightKind::Lamp { radius },
            spectrum: Spectrum::Daylight,
            power,
            fade: 0.0,
            motion: Motion::still(Pose::at(pos.x, pos.y)),
        }
    }
}
