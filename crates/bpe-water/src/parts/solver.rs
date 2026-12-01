//! Driven parts (Water mode part 5b): each is a rigid body that the water and gravity move on its
//! joint (Free, Pin or Slide), stepped on the processor [`SUBSTEPS`] times a frame (240 a second)
//! from the water's push as the card summed it two frames before (`drops/shaders/movers.wgsl`).
//! The water a part shoves is counted as its own mass (the added mass, from its shape: an ellipse's,
//! as wet as the drops round it say), and the late push is corrected by what that mass took then, so
//! a light part in the water neither lags nor rings. Every part meets the course and the other
//! moving parts at points round its outline.

use bpe_core::maths::Maths;
use glam::Vec2;

use super::{Cup, MoverShape, Movers, Pose, tipping_pin};

/// The steps a frame of driven parts takes (240 a second).
pub const SUBSTEPS: u32 = 4;
/// A frame (seconds).
const FRAME: f32 = 1.0 / 60.0;
/// How much of its speed into a face a part keeps, bouncing off it (when it meets it faster than
/// [`BOUNCE_FROM`]), and how much the face holds it back along it, as a share of how hard it is
/// pressed (part 5b decision 25).
const RESTITUTION: f32 = 0.2;
const FRICTION: f32 = 0.5;
/// The slowest meeting (pixels a second) that bounces at all.
const BOUNCE_FROM: f32 = 40.0;
/// How far a part may sink into a face before it is put out (pixels), and the share of the rest
/// put out a step.
const SLOP: f32 = 0.25;
const PUT_OUT: f32 = 0.5;
/// The passes over the meetings a step.
const ITERATIONS: usize = 12;
/// The most points round a part's outline that meet the course.
const MOST_POINTS: usize = 192;
/// How hard a Motor drives toward its speed (a second, at Motor strength 1), and the most it
/// speeds a part up, in gravities (a Pin's at its own size).
const MOTOR_GAIN: f32 = 40.0;
const MOTOR_MOST: f32 = 2.0;
/// The water's added mass, over an ellipse's of the part's own second moments.
const ADDED: f32 = 1.0;

/// How a driven part moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    /// Across, down and round (floats, crates).
    Free,
    /// Round a point of its own (in its own frame, pixels at Scale 1): wheels, flaps, see-saws.
    Pin(Vec2),
    /// Along its own up–down, as it was turned where it starts: gates, pistons.
    Slide,
}

/// A driven part's settings (the Moves card's, part 5b decision 24).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivenSettings {
    pub joint: Joint,
    /// How heavy it is for its size: water is 1 (below 1 it floats).
    pub weight: f32,
    /// How much speed it loses (`exp(-5 Drag t)`), on top of the water's own.
    pub drag: f32,
    /// How hard it is pulled back to where it started (its natural rate is `2π 1.5 Spring` a
    /// second).
    pub spring: f32,
    /// Where it stops (a Pin: radians from its start turn; a Slide: pixels along its line from its
    /// start), if it does.
    pub stops: Option<(f32, f32)>,
    /// How hard its Motor drives toward its speed, 0 to 1.
    pub motor_strength: f32,
    /// The room it holds liquid in, if it catches liquid (part 5c): the liquid there is its own
    /// weight while it is there.
    pub cup: Option<Cup>,
    /// How a Pin part with a cup tips, if it does (part 5c): it then turns round the point
    /// [`tipping_pin`] gives for its body, not its Pin's own.
    pub tip: Option<Tip>,
}

/// How a Pin part that catches liquid tips (part 5c decision 30): it stands while its cup fills and
/// tips once it is `when` full (0 to 1, of all it holds resting turned `lean` radians, clockwise) of
/// a liquid of weight `liquid`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub when: f32,
    pub lean: f32,
    pub liquid: f32,
}

impl DrivenSettings {
    /// Itself with its Pin where it tips, for a part of `body` that tips (else as it is).
    fn tipped(mut self, body: &Body) -> DrivenSettings {
        if let (Joint::Pin(_), Some(cup), Some(tip)) = (self.joint, self.cup, self.tip) {
            let pin = tipping_pin(body, self.weight, &cup, tip.when, tip.liquid, tip.lean);
            if pin.is_finite() {
                self.joint = Joint::Pin(pin);
            }
        }
        self
    }
}

impl Default for DrivenSettings {
    fn default() -> Self {
        DrivenSettings {
            joint: Joint::Free,
            weight: 1.0,
            drag: 0.1,
            spring: 0.0,
            stops: None,
            motor_strength: 0.5,
            cup: None,
            tip: None,
        }
    }
}

/// Where a driven part is and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivenState {
    pub pose: Pose,
    /// Its centre of mass's speed (pixels a second) and its turn's (radians a second).
    pub speed: Vec2,
    pub spin: f32,
    /// Its smooth acceleration over each of the last two frames (newest first), by its joint's own
    /// ways: what the water's added mass took then ([`Solver::frame`]).
    pub lag: [[f32; 3]; 2],
}

impl DrivenState {
    pub fn at(pose: Pose) -> DrivenState {
        DrivenState { pose, speed: Vec2::ZERO, spin: 0.0, lag: [[0.0; 3]; 2] }
    }
}

/// The water's push on a part over a frame, as the card summed it: its mean force (mass times
/// pixels a second squared, water weighing 1 a square pixel), its mean turn about the part's
/// centre of mass (that times pixels), and how many drops lay at its faces at the frame's end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub force: Vec2,
    pub turn: f32,
    pub touches: u32,
    /// The liquid in its cup at the frame's end (part 5c; none without one).
    pub caught: Caught,
}

/// The liquid a part's cup holds (part 5c), as the card counted it at a frame's end: how much it
/// weighs (water weighing 1 a square pixel), its centre in the part's own frame (pixels, at Scale
/// 1), and its second moment about the frame's middle (the sum of each drop's weight times its
/// distance from there squared).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caught {
    pub mass: f32,
    pub at: Vec2,
    pub spread: f32,
}

impl Caught {
    /// Itself if every number is one and it weighs something, else nothing.
    pub fn sane(self) -> Caught {
        let ok = self.mass.is_finite() && self.mass > 0.0 && self.at.is_finite() && self.spread.is_finite();
        if ok { self } else { Caught::default() }
    }

    /// Its second moment about point `p` of the part's own frame.
    fn about(&self, p: Vec2) -> f32 {
        (self.spread - 2.0 * self.mass * self.at.dot(p) + self.mass * p.length_squared()).max(0.0)
    }
}

/// What a part's shape makes of it, at Scale 1: its area, centre of mass (its own frame), second
/// moments about that (across, down, and the two together), points round its outline, and the
/// outline's length.
#[derive(Clone, Debug)]
pub struct Body {
    pub area: f32,
    pub centre: Vec2,
    pub(super) moments: [f32; 3],
    pub(super) outline: Vec<Vec2>,
    pub(super) perimeter: f32,
}

/// About a point a cell along an outline of `crossings` (each with the way its face looks), at
/// most [`MOST_POINTS`]: a long one keeps one point of each way in each square of `every` cells, so
/// every side, and both faces of a thin wall, keep their share. (Taking every n-th in the order the
/// crossings were found would keep one side of each row and lose the other.)
fn thinned(crossings: &[(Vec2, u8)], cell: f32) -> Vec<Vec2> {
    let mut kept: Vec<Vec2> = crossings.iter().map(|c| c.0).collect();
    let mut every = 1.0f32;
    while kept.len() > MOST_POINTS {
        every += 1.0;
        let size = every * cell;
        let mut seen = std::collections::HashSet::new();
        kept = crossings
            .iter()
            .filter(|(p, way)| seen.insert(((p.x / size).floor() as i32, (p.y / size).floor() as i32, *way)))
            .map(|c| c.0)
            .collect();
    }
    kept
}

impl Body {
    /// The body of `shape`: each node a share of a cell's square by how far inside it is.
    pub fn of(shape: &MoverShape) -> Body {
        let c = shape.cell;
        let node = |x: u32, y: u32| shape.origin + Vec2::new(x as f32, y as f32) * c;
        let d = |x: u32, y: u32| shape.distance[(y * shape.cols + x) as usize];
        let (mut area, mut first) = (0.0f64, glam::DVec2::ZERO);
        for y in 0..shape.rows {
            for x in 0..shape.cols {
                let share = f64::from((0.5 - d(x, y) / c).clamp(0.0, 1.0)) * f64::from(c * c);
                area += share;
                first += node(x, y).as_dvec2() * share;
            }
        }
        let centre = if area > 0.0 { (first / area).as_vec2() } else { Vec2::ZERO };
        let mut m = [0.0f64; 3];
        for y in 0..shape.rows {
            for x in 0..shape.cols {
                let share = f64::from((0.5 - d(x, y) / c).clamp(0.0, 1.0)) * f64::from(c * c);
                let r = (node(x, y) - centre).as_dvec2();
                m[0] += share * r.x * r.x;
                m[1] += share * r.y * r.y;
                m[2] += share * r.x * r.y;
            }
        }
        // (A node's square has its own moment: a twelfth of a cell squared each way.)
        let own = area * f64::from(c * c) / 12.0;
        let moments = [(m[0] + own) as f32, (m[1] + own) as f32, m[2] as f32];
        // The outline: where the distance crosses 0 between two nodes side by side or one over the
        // other, with the way its face looks (0 right, 1 left, 2 down, 3 up).
        let mut crossings: Vec<(Vec2, u8)> = Vec::new();
        for y in 0..shape.rows {
            for x in 0..shape.cols {
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if nx >= shape.cols || ny >= shape.rows {
                        continue;
                    }
                    let (a, b) = (d(x, y), d(nx, ny));
                    if (a < 0.0) != (b < 0.0) {
                        let t = a / (a - b);
                        let way = u8::from(a >= 0.0) + if ny > y { 2 } else { 0 };
                        crossings.push((node(x, y) + (node(nx, ny) - node(x, y)) * t, way));
                    }
                }
            }
        }
        let perimeter = crossings.len() as f32 * c;
        Body { area: (area as f32).max(c * c * 0.25), centre, moments, outline: thinned(&crossings, c), perimeter }
    }

    /// Its turning moment about its centre of mass per unit weight (`∫ r² dA`) at Scale 1.
    pub fn inertia(&self) -> f32 {
        self.moments[0] + self.moments[1]
    }

    /// The water's added mass for moving across and down (a 2 × 2, its own frame) and for turning
    /// about its centre of mass, per unit of the water's weight, at Scale 1: an ellipse's of the
    /// same second moments (`ρ π b²` along its long way, `ρ π a²` across it, `ρ π (a² − b²)² / 8`
    /// turning).
    fn added(&self) -> ([[f32; 2]; 2], f32) {
        let [sxx, syy, sxy] = self.moments;
        let half = 0.5 * (sxx + syy);
        let root = (0.25 * (sxx - syy) * (sxx - syy) + sxy * sxy).sqrt();
        let (l1, l2) = (half + root, (half - root).max(0.0));
        // (The long way, e1, and its semi-axis squared a²; across it, b².)
        let e1 = if sxy.abs() > 1e-6 * (sxx + syy) {
            Vec2::new(l1 - syy, sxy).normalize_or(Vec2::X)
        } else if sxx >= syy {
            Vec2::X
        } else {
            Vec2::Y
        };
        let e2 = Vec2::new(-e1.y, e1.x);
        let (a2, b2) = (4.0 * l1 / self.area, 4.0 * l2 / self.area);
        let pi = std::f32::consts::PI;
        let (m1, m2) = (ADDED * pi * b2, ADDED * pi * a2);
        let t = [
            [m1 * e1.x * e1.x + m2 * e2.x * e2.x, m1 * e1.x * e1.y + m2 * e2.x * e2.y],
            [m1 * e1.x * e1.y + m2 * e2.x * e2.y, m1 * e1.y * e1.y + m2 * e2.y * e2.y],
        ];
        (t, ADDED * pi * (a2 - b2) * (a2 - b2) / 8.0)
    }
}

/// A driven part: the moving part it is (its place among the course's moving parts), its settings,
/// its body, where it started, and where it is now.
#[derive(Clone, Debug)]
pub struct DrivenPart {
    pub mover: usize,
    pub settings: DrivenSettings,
    pub body: Body,
    pub start: Pose,
    pub state: DrivenState,
    /// The liquid its cup holds in the frame being stepped (the card's count two frames back).
    pub caught: Caught,
}

/// The world a frame of driven parts moves in: the course's still field and every moving part
/// (each part's pose at the frame's start and end: the driven parts' are their own, the others'
/// their keys'), gravity (pixels a second squared), the liquid's weight (water 1), the course's
/// edges where they stop things (world pixels), each part's Motor speed (by moving part: a Pin's
/// radians a second, a Slide's pixels a second; 0 is off), and the water's cell.
pub struct World<'a> {
    pub movers: &'a Movers,
    pub from: &'a [Pose],
    pub to: &'a [Pose],
    pub gravity: Vec2,
    pub density: f32,
    pub edges: Option<(Vec2, Vec2)>,
    pub motors: &'a [f32],
}

/// A part's joint's own ways: how it moves (up to three numbers: a Free part's centre across and
/// down and its turn; a Pin's turn; a Slide's travel), its mass along them, and what moves it.
struct Ways {
    /// Free: 3; Pin and Slide: 1.
    n: usize,
    /// Its mass along its ways (a Free part's across and down are a 2 × 2 with the water's), and
    /// one over it.
    mass: [[f32; 3]; 3],
    inv: [[f32; 3]; 3],
    /// The water's share of `mass`.
    added: [[f32; 3]; 3],
    /// The pin (world) or the slide's way.
    pin: Vec2,
    axis: Vec2,
}

fn mul(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// A 3 × 3's inverse (by its cofactors; a nearly flat one as if its determinant were tiny).
fn inverse3(m: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let c = |i: usize, j: usize| {
        let (r0, r1) = ((i + 1) % 3, (i + 2) % 3);
        let (c0, c1) = ((j + 1) % 3, (j + 2) % 3);
        m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    let det = if det.abs() > 1e-12 { det } else { 1e-12 };
    let mut inv = [[0.0f32; 3]; 3];
    for (i, row) in inv.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = c(j, i) / det;
        }
    }
    inv
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// A turn's way at `r` from its middle: a clockwise turn (y down) moves `r` along `(-r.y, r.x)`.
fn perp(r: Vec2) -> Vec2 {
    Vec2::new(-r.y, r.x)
}

fn rotate(v: Vec2, turn: f32) -> Vec2 {
    let (s, c) = turn.det_sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl DrivenPart {
    /// Its scale (driven parts keep the one they start at).
    fn scale(&self) -> f32 {
        self.start.scale.max(0.01)
    }

    /// Its centre of mass in the world.
    fn centre(&self) -> Vec2 {
        self.state.pose.to_world(self.body.centre)
    }

    fn pin(&self) -> Vec2 {
        match self.settings.joint {
            Joint::Pin(p) => self.start.to_world(p),
            _ => self.start.at,
        }
    }

    /// The slide's way: its own down, as it started.
    fn axis(&self) -> Vec2 {
        rotate(Vec2::Y, self.start.turn)
    }

    /// Its ways, masses with `wet` of the water's added mass (the liquid weighing `density`).
    fn ways(&self, density: f32, wet: f32) -> Ways {
        let s = self.scale();
        let w = self.settings.weight.max(0.01);
        let (area, inertia) = (self.body.area * s * s, self.body.inertia() * s * s * s * s);
        let (t, turn_added) = self.body.added();
        let k = density.max(0.0) * wet.clamp(0.0, 1.0);
        // (The added mass in the world, as the part is turned now.)
        let (sn, cs) = self.state.pose.turn.det_sin_cos();
        let r = [[cs, -sn], [sn, cs]];
        let mut tw = [[0.0f32; 2]; 2];
        for (i, row) in tw.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                let mut sum = 0.0;
                for a in 0..2 {
                    for b in 0..2 {
                        sum += r[i][a] * t[a][b] * r[j][b];
                    }
                }
                *v = sum * k * s * s;
            }
        }
        let turn_added = turn_added * k * s * s * s * s;
        let (pin, axis) = (self.pin(), self.axis());
        let mut mass = [[0.0f32; 3]; 3];
        let mut added = [[0.0f32; 3]; 3];
        // (The liquid in its cup is its own while it is there: as heavy, and as hard to turn, part 5c.
        // Its mass is the drops' own; its place and spread are in the own frame at Scale 1.)
        let held = self.caught.mass;
        let n = match self.settings.joint {
            Joint::Free => {
                for i in 0..2 {
                    for j in 0..2 {
                        added[i][j] = tw[i][j];
                        mass[i][j] = tw[i][j] + if i == j { w * area + held } else { 0.0 };
                    }
                }
                added[2][2] = turn_added;
                mass[2][2] = w * inertia + turn_added + self.caught.about(self.body.centre) * s * s;
                // (The liquid is to one side of the part's own centre: moving it and turning it are
                // tied, so the two fall together without turning.)
                if held > 0.0 {
                    let tied = perp(self.state.pose.to_world(self.caught.at) - self.centre()) * held;
                    (mass[0][2], mass[1][2]) = (tied.x, tied.y);
                    (mass[2][0], mass[2][1]) = (tied.x, tied.y);
                }
                3
            }
            Joint::Pin(own) => {
                let d = self.centre() - pin;
                let u = perp(d);
                let along = u.x * (tw[0][0] * u.x + tw[0][1] * u.y) + u.y * (tw[1][0] * u.x + tw[1][1] * u.y);
                added[0][0] = turn_added + along;
                mass[0][0] = w * (inertia + area * d.length_squared()) + added[0][0] + self.caught.about(own) * s * s;
                1
            }
            Joint::Slide => {
                let a = axis;
                added[0][0] = a.x * (tw[0][0] * a.x + tw[0][1] * a.y) + a.y * (tw[1][0] * a.x + tw[1][1] * a.y);
                mass[0][0] = w * area + added[0][0] + held;
                1
            }
        };
        let mut inv = [[0.0f32; 3]; 3];
        if n == 3 && (mass[0][2] != 0.0 || mass[1][2] != 0.0) {
            inv = inverse3(&mass);
        } else if n == 3 {
            let det = mass[0][0] * mass[1][1] - mass[0][1] * mass[1][0];
            let det = if det.abs() > 1e-12 { det } else { 1e-12 };
            inv[0][0] = mass[1][1] / det;
            inv[1][1] = mass[0][0] / det;
            inv[0][1] = -mass[0][1] / det;
            inv[1][0] = -mass[1][0] / det;
            inv[2][2] = 1.0 / mass[2][2].max(1e-12);
        } else {
            inv[0][0] = 1.0 / mass[0][0].max(1e-12);
        }
        Ways { n, mass, inv, added, pin, axis }
    }

    /// Its speed along its ways.
    fn speeds(&self, ways: &Ways) -> [f32; 3] {
        match self.settings.joint {
            Joint::Free => [self.state.speed.x, self.state.speed.y, self.state.spin],
            Joint::Pin(_) => [self.state.spin, 0.0, 0.0],
            Joint::Slide => [self.state.speed.dot(ways.axis), 0.0, 0.0],
        }
    }

    /// Takes speeds `q` along its ways.
    fn set_speeds(&mut self, ways: &Ways, q: [f32; 3]) {
        let q = if q.iter().all(|v| v.is_finite()) { q } else { [0.0; 3] };
        match self.settings.joint {
            Joint::Free => {
                self.state.speed = Vec2::new(q[0], q[1]);
                self.state.spin = q[2];
            }
            Joint::Pin(_) => {
                self.state.spin = q[0];
                self.state.speed = perp(self.centre() - ways.pin) * q[0];
            }
            Joint::Slide => {
                self.state.spin = 0.0;
                self.state.speed = ways.axis * q[0];
            }
        }
    }

    /// How a speed `q` along its ways moves world point `p` along `n`: the row that takes `q` to
    /// that speed.
    fn row(&self, ways: &Ways, p: Vec2, n: Vec2) -> [f32; 3] {
        match self.settings.joint {
            Joint::Free => [n.x, n.y, cross(p - self.centre(), n)],
            Joint::Pin(_) => [cross(p - ways.pin, n), 0.0, 0.0],
            Joint::Slide => [ways.axis.dot(n), 0.0, 0.0],
        }
    }

    /// What force `f` at its centre of mass and turn `t` about it do along its ways.
    fn along(&self, ways: &Ways, f: Vec2, t: f32) -> [f32; 3] {
        match self.settings.joint {
            Joint::Free => [f.x, f.y, t],
            Joint::Pin(_) => [t + cross(self.centre() - ways.pin, f), 0.0, 0.0],
            Joint::Slide => [f.dot(ways.axis), 0.0, 0.0],
        }
    }

    /// How fast world point `p` of it moves.
    fn speed_at(&self, p: Vec2) -> Vec2 {
        self.state.speed + perp(p - self.centre()) * self.state.spin
    }

    /// Where it is along its ways from where it started (a Free part's centre's offset and turn; a
    /// Pin's turn; a Slide's travel).
    fn offset(&self) -> [f32; 3] {
        let p = self.state.pose;
        match self.settings.joint {
            Joint::Free => {
                let d = self.centre() - self.start.to_world(self.body.centre);
                [d.x, d.y, p.turn - self.start.turn]
            }
            Joint::Pin(_) => [p.turn - self.start.turn, 0.0, 0.0],
            Joint::Slide => [(p.at - self.start.at).dot(self.axis()), 0.0, 0.0],
        }
    }

    /// Moves it by `dq` along its ways (its pose kept on its joint).
    fn shift(&mut self, ways: &Ways, dq: [f32; 3]) {
        if !dq.iter().all(|v| v.is_finite()) {
            return;
        }
        let s = self.scale();
        let p = self.state.pose;
        let c = self.body.centre * s;
        self.state.pose = match self.settings.joint {
            Joint::Free => {
                let centre = self.centre() + Vec2::new(dq[0], dq[1]);
                let turn = p.turn + dq[2];
                Pose::new(centre - rotate(c, turn), turn, p.scale)
            }
            Joint::Pin(own) => {
                // (The pin stays where it is: the part turns round it.)
                let turn = p.turn + dq[0];
                Pose::new(ways.pin - rotate(own * s, turn), turn, p.scale)
            }
            Joint::Slide => Pose::new(p.at + ways.axis * dq[0], self.start.turn, p.scale),
        };
    }
}

/// A meeting between a part and a face (another part's, or the course's): the point, the way out
/// (from the face into the part), how deep the point is, the other part if it is one (a driven
/// part's place among the solver's parts, or a moving part's speed there), and the impulses so far.
struct Meeting {
    part: usize,
    point: Vec2,
    normal: Vec2,
    other: Other,
    target: f32,
    depth: f32,
    normal_impulse: f32,
    side_impulse: f32,
}

#[derive(Clone, Copy)]
enum Other {
    Still,
    Moving(Vec2),
    Driven(usize),
}

/// Every driven part of a course.
#[derive(Clone, Debug, Default)]
pub struct Solver {
    pub parts: Vec<DrivenPart>,
}

impl Solver {
    /// The driven parts `parts` (each a moving part's place in `movers` and its settings), each at
    /// rest where it starts (its mover's `start`: its Spring, Stops, pin and slide are from there).
    pub fn new(movers: &Movers, parts: &[(usize, DrivenSettings)]) -> Solver {
        let parts = parts
            .iter()
            .filter(|(k, _)| *k < movers.len())
            .map(|&(k, settings)| {
                let start = movers.movers[k].start.sane();
                let body = Body::of(&movers.movers[k].shape);
                DrivenPart {
                    mover: k,
                    settings: settings.tipped(&body),
                    body,
                    start,
                    state: DrivenState::at(start),
                    caught: Caught::default(),
                }
            })
            .collect();
        Solver { parts }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Whether moving part `k` is driven.
    pub fn drives(&self, k: usize) -> bool {
        self.parts.iter().any(|p| p.mover == k)
    }

    /// Each driven part's state, in order.
    pub fn states(&self) -> Vec<DrivenState> {
        self.parts.iter().map(|p| p.state).collect()
    }

    /// Takes each driven part's state from `states` (a restart point's), where there is one.
    pub fn set_states(&mut self, states: &[DrivenState]) {
        for (p, s) in self.parts.iter_mut().zip(states) {
            p.state = *s;
        }
    }

    /// How wet part `p` is to the water by the drops at its faces (`touches`): 1 when they lie all
    /// round it.
    fn wet(p: &DrivenPart, touches: u32, cell: f32) -> f32 {
        // (Under water, about four and a half drops lie within a cell of a face for each cell along it:
        // a part is taken as all wet from about three quarters of that, as the added mass is better
        // too much than too little.)
        let all = 3.5 * p.body.perimeter * p.scale() / cell.max(1e-3);
        (touches as f32 / all.max(1.0)).clamp(0.0, 1.0)
    }

    /// One frame: each driven part moved by `pushes` (by moving part; the water's push two frames
    /// before), gravity, its joint and settings, and the faces it meets, [`SUBSTEPS`] times.
    pub fn frame(&mut self, world: &World<'_>, pushes: &[Push]) {
        let h = FRAME / SUBSTEPS as f32;
        let cell = world.movers.still.layout.cell;
        let wets: Vec<f32> =
            self.parts.iter().map(|p| Solver::wet(p, pushes.get(p.mover).map_or(0, |q| q.touches), cell)).collect();
        for p in &mut self.parts {
            let caught = pushes.get(p.mover).map_or_else(Caught::default, |q| q.caught.sane());
            p.caught = if p.settings.cup.is_some() { caught } else { Caught::default() };
        }
        let mut smooth = vec![[0.0f32; 3]; self.parts.len()];
        for sub in 0..SUBSTEPS {
            let t = (sub + 1) as f32 / SUBSTEPS as f32;
            // Forces: the water's (late, with its added mass's share then put back), gravity, the
            // Spring and the Motor.
            let mut ways = Vec::with_capacity(self.parts.len());
            for (i, p) in self.parts.iter_mut().enumerate() {
                let w = p.ways(world.density, wets[i]);
                let push = pushes.get(p.mover).copied().unwrap_or_default();
                let mut f = p.along(&w, push.force, push.turn);
                let late = mul(&w.added, p.state.lag[1]);
                let s = p.scale();
                let own = p.settings.weight.max(0.01) * p.body.area * s * s;
                let mut g = p.along(&w, world.gravity * own, 0.0);
                if p.caught.mass > 0.0 {
                    // (Its liquid's weight, where the liquid is.)
                    let at = p.state.pose.to_world(p.caught.at);
                    let fg = world.gravity * p.caught.mass;
                    let held = p.along(&w, fg, cross(at - p.centre(), fg));
                    for d in 0..w.n {
                        g[d] += held[d];
                    }
                }
                let rate = std::f32::consts::TAU * 1.5 * p.settings.spring.max(0.0);
                let off = p.offset();
                let q = p.speeds(&w);
                for d in 0..w.n {
                    f[d] += late[d] + g[d] - w.mass[d][d] * rate * rate * off[d];
                }
                let motor = world.motors.get(p.mover).copied().unwrap_or(0.0);
                let strength = p.settings.motor_strength.clamp(0.0, 1.0);
                if motor != 0.0 && motor.is_finite() && strength > 0.0 && w.n == 1 {
                    let reach = match p.settings.joint {
                        Joint::Pin(_) => {
                            (w.mass[0][0] / (p.settings.weight.max(0.01) * p.body.area * s * s).max(1e-6)).sqrt()
                        }
                        _ => 1.0,
                    };
                    let most = MOTOR_MOST * strength * world.gravity.length().max(1.0) / reach.max(cell);
                    let a = (MOTOR_GAIN * strength * (motor - q[0])).clamp(-most, most);
                    f[0] += w.mass[0][0] * a;
                }
                let a = mul(&w.inv, f);
                let mut q = q;
                for d in 0..w.n {
                    q[d] += a[d] * h;
                    smooth[i][d] += a[d] / SUBSTEPS as f32;
                }
                p.set_speeds(&w, q);
                ways.push(w);
            }
            // The faces each part meets, at its speed now: none of its speed into them (a bounce off a
            // fast meeting), and their hold along them.
            let mut meetings = self.meetings(world, t, true);
            let mut q: Vec<[f32; 3]> = self.parts.iter().zip(&ways).map(|(p, w)| p.speeds(w)).collect();
            self.solve(&ways, &mut meetings, &mut q, None);
            // Drag, and on along its speeds to its Stops.
            for (i, p) in self.parts.iter_mut().enumerate() {
                let w = &ways[i];
                let keep = (-5.0 * p.settings.drag.max(0.0) * h).det_exp();
                for v in q[i].iter_mut().take(w.n) {
                    *v *= keep;
                }
                p.set_speeds(w, q[i]);
                let q = q[i];
                p.shift(w, [q[0] * h, q[1] * h, q[2] * h]);
                Solver::stop(p, w);
            }
            // Put out of what they still sink into (all but a little of it, a share a step), as a
            // move of its own that keeps no speed.
            let mut meetings = self.meetings(world, t, false);
            let mut out = vec![[0.0f32; 3]; self.parts.len()];
            self.solve(&ways, &mut meetings, &mut out, Some(h));
            for (i, p) in self.parts.iter_mut().enumerate() {
                let o = out[i];
                p.shift(&ways[i], [o[0] * h, o[1] * h, o[2] * h]);
                Solver::stop(p, &ways[i]);
            }
        }
        for (p, a) in self.parts.iter_mut().zip(smooth) {
            p.state.lag = [a, p.state.lag[0]];
            p.state.pose = p.state.pose.sane();
            if !(p.state.speed.is_finite() && p.state.spin.is_finite()) {
                p.state.speed = Vec2::ZERO;
                p.state.spin = 0.0;
            }
        }
    }

    /// Keeps part `p` within its Stops, keeping none of its speed past them.
    fn stop(p: &mut DrivenPart, w: &Ways) {
        let Some((lo, hi)) = p.settings.stops else { return };
        if !matches!(p.settings.joint, Joint::Pin(_) | Joint::Slide) {
            return;
        }
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let at = p.offset()[0];
        let mut q = p.speeds(w);
        if at < lo {
            p.shift(w, [lo - at, 0.0, 0.0]);
            q[0] = q[0].max(0.0);
        } else if at > hi {
            p.shift(w, [hi - at, 0.0, 0.0]);
            q[0] = q[0].min(0.0);
        }
        p.set_speeds(w, q);
    }

    /// The other moving parts' poses a share `t` through the frame.
    fn pose_of(world: &World<'_>, k: usize, t: f32) -> Pose {
        let a = world.from.get(k).copied().unwrap_or_default();
        let b = world.to.get(k).copied().unwrap_or(a);
        if t >= 1.0 { b } else { Pose::lerp(a, b, t) }.sane()
    }

    /// The faces' distance (pixels, below 0 inside) at world point `p` for part `i` (the course's,
    /// and every other moving part's at its pose a share `t` through the frame), its way out, and
    /// what it is.
    fn face_at(&self, world: &World<'_>, i: usize, p: Vec2, t: f32) -> Option<(f32, Vec2, Other)> {
        let cell = world.movers.still.layout.cell;
        let e = 0.5 * cell;
        let mut best: Option<(f32, Vec2, Other)> = None;
        let mut take = |d: f32, grad: Vec2, other: Other| {
            if d < 0.0 && best.is_none_or(|b| d < b.0) {
                let n = grad.normalize_or_zero();
                if n != Vec2::ZERO {
                    best = Some((d, n, other));
                }
            }
        };
        // (The course: the still field, and its edges when they stop the water.)
        let still = |q: Vec2| {
            let d = world.movers.still.at(q);
            match world.edges {
                Some((lo, hi)) => d.min((q - lo).min_element()).min((hi - q).min_element()),
                None => d,
            }
        };
        let d = still(p);
        if d < 0.0 {
            let grad = Vec2::new(
                still(p + Vec2::X * e) - still(p - Vec2::X * e),
                still(p + Vec2::Y * e) - still(p - Vec2::Y * e),
            );
            take(d, grad, Other::Still);
        }
        let me = self.parts[i].mover;
        for (k, m) in world.movers.movers.iter().enumerate() {
            if k == me {
                continue;
            }
            let driven = self.parts.iter().position(|q| q.mover == k);
            let pose = match driven {
                Some(j) => self.parts[j].state.pose,
                None => Solver::pose_of(world, k, t),
            };
            let reach = m.shape.radius * pose.scale + cell;
            if p.distance_squared(pose.at) > reach * reach {
                continue;
            }
            let grow = Movers::grow(m, pose.scale, cell);
            let field = |q: Vec2| m.shape.at(pose.to_own(q)) * pose.scale - grow;
            let d = field(p);
            if d >= 0.0 {
                continue;
            }
            let grad = Vec2::new(
                field(p + Vec2::X * e) - field(p - Vec2::X * e),
                field(p + Vec2::Y * e) - field(p - Vec2::Y * e),
            );
            let other = match driven {
                Some(j) => Other::Driven(j),
                None => {
                    let (a, b) =
                        (world.from.get(k).copied().unwrap_or_default(), world.to.get(k).copied().unwrap_or_default());
                    let v = a.speed_to(b, FRAME);
                    let r = p - pose.at;
                    Other::Moving(v.at + perp(r) * v.turn + r * (v.scale / pose.scale.max(0.01)))
                }
            };
            take(d, grad, other);
        }
        best
    }

    /// Every point of every part that lies in a face a share `t` through the frame: how deep, and
    /// (`speeds`) how fast it is to leave it (a bounce off a fast meeting).
    fn meetings(&self, world: &World<'_>, t: f32, speeds: bool) -> Vec<Meeting> {
        let mut out = Vec::new();
        for (i, p) in self.parts.iter().enumerate() {
            for own in &p.body.outline {
                let point = p.state.pose.to_world(*own);
                let Some((d, normal, other)) = self.face_at(world, i, point, t) else { continue };
                let mut target = 0.0;
                if speeds {
                    let v = p.speed_at(point) - self.other_speed(other, point);
                    let vn = v.dot(normal);
                    if vn < -BOUNCE_FROM {
                        target = -RESTITUTION * vn;
                    }
                }
                out.push(Meeting {
                    part: i,
                    point,
                    normal,
                    other,
                    target,
                    depth: -d,
                    normal_impulse: 0.0,
                    side_impulse: 0.0,
                });
            }
        }
        out
    }

    fn other_speed(&self, other: Other, p: Vec2) -> Vec2 {
        match other {
            Other::Still => Vec2::ZERO,
            Other::Moving(v) => v,
            Other::Driven(j) => self.parts[j].speed_at(p),
        }
    }

    /// Solves `meetings` for the parts' speeds `q` (along their ways): passes over them, each way
    /// round in turn, each meeting taking the impulse that stops its point going into its face (or
    /// bounces it off), never pulling, and the face's hold along it. With `out` (a step's seconds),
    /// the speeds are a move's that puts each point out of its face instead: no bounce, no hold.
    fn solve(&self, ways: &[Ways], meetings: &mut [Meeting], q: &mut [[f32; 3]], out: Option<f32>) {
        // (The row of part `i` at `p` along `dir`, and its share of the meeting's weight.)
        let row = |i: usize, p: Vec2, dir: Vec2| self.parts[i].row(&ways[i], p, dir);
        let weight = |i: usize, r: [f32; 3]| dot3(r, mul(&ways[i].inv, r));
        let give = |q: &mut [[f32; 3]], i: usize, r: [f32; 3], amount: f32| {
            let dq = mul(&ways[i].inv, r);
            for d in 0..ways[i].n {
                q[i][d] += dq[d] * amount;
            }
        };
        let n = meetings.len();
        for pass in 0..ITERATIONS {
            for k in 0..n {
                let m = &mut meetings[if pass % 2 == 0 { k } else { n - 1 - k }];
                let i = m.part;
                let other = match m.other {
                    Other::Driven(j) => Some(j),
                    _ => None,
                };
                let face = |dir: Vec2| match (m.other, out) {
                    (Other::Moving(v), None) => v.dot(dir),
                    _ => 0.0,
                };
                // (How fast the point goes along `dir` beside the face's own.)
                let rel = |q: &[[f32; 3]], dir: Vec2| {
                    let mut v = dot3(row(i, m.point, dir), q[i]) - face(dir);
                    if let Some(j) = other {
                        v -= dot3(row(j, m.point, dir), q[j]);
                    }
                    v
                };
                let (ri, rj) = (row(i, m.point, m.normal), other.map(|j| row(j, m.point, m.normal)));
                let wn = weight(i, ri) + other.zip(rj).map_or(0.0, |(j, r)| weight(j, r));
                if wn <= 1e-12 {
                    continue;
                }
                let target = match out {
                    Some(h) => PUT_OUT * (m.depth - SLOP).max(0.0) / h,
                    None => m.target,
                };
                let total = (m.normal_impulse + (target - rel(q, m.normal)) / wn).max(0.0);
                let dl = total - m.normal_impulse;
                m.normal_impulse = total;
                give(q, i, ri, dl);
                if let (Some(j), Some(r)) = (other, rj) {
                    give(q, j, r, -dl);
                }
                if out.is_some() {
                    continue;
                }
                let side = perp(m.normal);
                let (si, sj) = (row(i, m.point, side), other.map(|j| row(j, m.point, side)));
                let ws = weight(i, si) + other.zip(sj).map_or(0.0, |(j, r)| weight(j, r));
                if ws > 1e-12 {
                    let most = FRICTION * m.normal_impulse;
                    let total = (m.side_impulse - rel(q, side) / ws).clamp(-most, most);
                    let dl = total - m.side_impulse;
                    m.side_impulse = total;
                    give(q, i, si, dl);
                    if let (Some(j), Some(r)) = (other, sj) {
                        give(q, j, r, -dl);
                    }
                }
            }
        }
    }

    /// Each driven part's pose now, by moving part (`(k, pose)`).
    pub fn poses(&self) -> impl Iterator<Item = (usize, Pose)> + '_ {
        self.parts.iter().map(|p| (p.mover, p.state.pose))
    }

    /// Part `k`'s centre of mass in its own frame (pixels at Scale 1), if it is driven.
    pub fn centre_of(&self, k: usize) -> Option<Vec2> {
        self.parts.iter().find(|p| p.mover == k).map(|p| p.body.centre)
    }

    /// Moving part `k`'s cup, if the water drives it and it catches liquid.
    pub fn cup_of(&self, k: usize) -> Option<Cup> {
        self.parts.iter().find(|p| p.mover == k).and_then(|p| p.settings.cup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::Mover;
    use crate::solid::{Layout, Solid, SolidField};
    use std::sync::Arc;

    const CELL: f32 = 4.0;
    const G: Vec2 = Vec2::new(0.0, 4000.0);

    fn field(solids: &[Solid]) -> SolidField {
        let layout = Layout::cover(Vec2::new(-400.0, -400.0), Vec2::new(400.0, 400.0), CELL);
        SolidField::build_least(layout, solids, 1.5 * CELL)
    }

    fn floor() -> Solid {
        Solid::rect(Vec2::new(-500.0, 200.0), Vec2::new(500.0, 500.0), true, 0.0)
    }

    /// Moving parts of `solids` (each one part's, in its own frame), at `places`.
    fn movers(still: SolidField, parts: &[(Vec<Solid>, Vec2)]) -> Movers {
        let l = still.layout;
        let movers = parts
            .iter()
            .enumerate()
            .map(|(k, (solids, at))| {
                let shape = MoverShape::of(solids, l.cell, 1.5 * l.cell, l.origin - *at).unwrap();
                Mover {
                    shape: Arc::new(shape),
                    wetting: 1.0,
                    owner: k as u16 + 1,
                    start: Pose::new(*at, 0.0, 1.0),
                    thinnest: 1.5 * l.cell,
                }
            })
            .collect();
        Movers { still: Arc::new(still), movers }
    }

    fn block(w: f32, h: f32) -> Vec<Solid> {
        vec![Solid::rect(Vec2::new(-0.5 * w, -0.5 * h), Vec2::new(0.5 * w, 0.5 * h), true, 0.0)]
    }

    /// Plays `frames` frames of `solver` on `movers` in still air.
    fn play(solver: &mut Solver, movers: &Movers, gravity: Vec2, motors: &[f32], frames: usize) {
        for _ in 0..frames {
            let poses: Vec<Pose> = (0..movers.len())
                .map(|k| solver.parts.iter().find(|p| p.mover == k).map_or(movers.movers[k].start, |p| p.state.pose))
                .collect();
            let world = World { movers, from: &poses, to: &poses, gravity, density: 1.0, edges: None, motors };
            solver.frame(&world, &[]);
        }
    }

    fn one(movers: &Movers, settings: DrivenSettings) -> Solver {
        Solver::new(movers, &[(0, settings)])
    }

    #[test]
    fn a_body_has_its_area_centre_and_turning_moment() {
        let m = movers(field(&[]), &[(block(80.0, 40.0), Vec2::ZERO)]);
        let b = Body::of(&m.movers[0].shape);
        assert!((b.area - 3200.0).abs() < 0.03 * 3200.0, "{}", b.area);
        assert!(b.centre.length() < 0.5, "{}", b.centre);
        // (A block's: its area times (w² + h²) / 12.)
        let want = 3200.0 * (80.0f32 * 80.0 + 40.0 * 40.0) / 12.0;
        assert!((b.inertia() - want).abs() < 0.06 * want, "{} is not {want}", b.inertia());
        assert!(b.outline.len() > 40 && b.outline.iter().all(|p| p.x.abs() < 42.0 && p.y.abs() < 22.0));
        // (Along its long way it shoves less water than across it.)
        let (t, _) = b.added();
        assert!(t[1][1] > 3.0 * t[0][0], "{t:?}");
    }

    #[test]
    fn a_long_outline_keeps_every_side() {
        // (On fine cells a big crate's and a tall gate's outlines are thinned: each side keeps its share.)
        for (w, h) in [(200.0, 200.0), (100.0, 300.0)] {
            let l = Layout::cover(Vec2::new(-400.0, -400.0), Vec2::new(400.0, 400.0), 3.0);
            let shape = MoverShape::of(&block(w, h), 3.0, 4.5, l.origin).unwrap();
            let b = Body::of(&shape);
            assert!(b.outline.len() <= MOST_POINTS, "{}", b.outline.len());
            let near = |p: &Vec2, side: u8| match side {
                0 => p.x > 0.5 * w - 3.0,
                1 => p.x < -0.5 * w + 3.0,
                2 => p.y > 0.5 * h - 3.0,
                _ => p.y < -0.5 * h + 3.0,
            };
            for side in 0..4u8 {
                let long = if side < 2 { h } else { w };
                let n = b.outline.iter().filter(|p| near(p, side)).count();
                let want = (long / (w + h) * 0.5 * MOST_POINTS as f32 * 0.5) as usize;
                assert!(n >= want, "{w} x {h}: side {side} has {n} points, wanted {want}");
            }
        }
    }

    #[test]
    fn a_part_in_air_falls_at_gravity() {
        let m = movers(field(&[]), &[(block(40.0, 40.0), Vec2::new(0.0, -300.0))]);
        let mut s = one(&m, DrivenSettings { drag: 0.0, ..Default::default() });
        play(&mut s, &m, G, &[], 6);
        let t = 0.1;
        let p = s.parts[0].state;
        assert!((p.speed.y - G.y * t).abs() < 0.01 * G.y * t, "{}", p.speed.y);
        let fell = p.pose.at.y + 300.0;
        assert!((fell - 0.5 * G.y * t * t).abs() < 0.06 * 0.5 * G.y * t * t, "{fell}");
        assert_eq!(p.pose.turn, 0.0);
    }

    fn bar() -> Vec<Solid> {
        vec![Solid::rect(Vec2::new(0.0, -6.0), Vec2::new(120.0, 6.0), true, 0.0)]
    }

    #[test]
    fn a_pinned_bar_swings_down_and_settles_under_drag() {
        let m = movers(field(&[]), &[(bar(), Vec2::ZERO)]);
        let mut s = one(&m, DrivenSettings { joint: Joint::Pin(Vec2::ZERO), drag: 0.6, ..Default::default() });
        play(&mut s, &m, G, &[], 600);
        let p = s.parts[0].state;
        // (Clockwise on the screen, y down: a bar along x pinned at its end hangs at a quarter turn.)
        assert!((p.pose.turn - std::f32::consts::FRAC_PI_2).abs() < 0.02, "{}", p.pose.turn);
        assert!(p.spin.abs() < 0.05, "{}", p.spin);
        assert!(p.pose.at.length() < 1e-3, "the pin stays: {}", p.pose.at);
    }

    /// The liquid a part's cup holds weighs where it lies: a block pinned at its middle (balanced)
    /// with liquid to its right turns clockwise, and is slower to turn the more it holds; without a
    /// cup the same count is nothing to it.
    #[test]
    fn the_liquid_in_a_cup_weighs_on_its_part() {
        let m = movers(field(&[]), &[(block(80.0, 40.0), Vec2::ZERO)]);
        let cup =
            Cup::new([Vec2::new(-40.0, -20.0), Vec2::new(-40.0, 20.0), Vec2::new(40.0, 20.0), Vec2::new(40.0, -20.0)]);
        let held = |mass: f32| Push {
            caught: Caught { mass, at: Vec2::new(30.0, 0.0), spread: mass * 900.0 },
            ..Push::default()
        };
        let turned = |cup: Option<Cup>, mass: f32, frames: usize| {
            let mut s = one(&m, DrivenSettings { joint: Joint::Pin(Vec2::ZERO), drag: 0.0, cup, ..Default::default() });
            let pushes = [held(mass)];
            for _ in 0..frames {
                let poses = [s.parts[0].state.pose];
                let world =
                    World { movers: &m, from: &poses, to: &poses, gravity: G, density: 1.0, edges: None, motors: &[] };
                s.frame(&world, &pushes);
            }
            s.parts[0].state.pose.turn
        };
        assert_eq!(turned(None, 1000.0, 10), 0.0, "no cup, no liquid held");
        let light = turned(cup, 500.0, 6);
        let heavy = turned(cup, 4000.0, 6);
        assert!(light > 0.0 && heavy > light, "{light} {heavy}");
        // (Its turn's pull: the liquid's weight times its reach, over the block's moment and the
        // liquid's own: for little liquid, about that over the block's alone.)
        let block = 3200.0 * (80.0f32 * 80.0 + 40.0 * 40.0) / 12.0;
        let t = 6.0 / 60.0;
        let want = 0.5 * 500.0 * G.y * 30.0 / (block + 500.0 * 900.0) * t * t;
        assert!((light - want).abs() < 0.15 * want, "{light} is not about {want}");
    }

    #[test]
    fn a_free_part_with_liquid_to_one_side_falls_without_turning() {
        let m = movers(field(&[]), &[(block(80.0, 40.0), Vec2::new(0.0, -300.0))]);
        let cup =
            Cup::new([Vec2::new(-40.0, -20.0), Vec2::new(-40.0, 20.0), Vec2::new(40.0, 20.0), Vec2::new(40.0, -20.0)]);
        let mut s = one(&m, DrivenSettings { drag: 0.0, cup, ..Default::default() });
        let caught = Caught { mass: 2000.0, at: Vec2::new(30.0, 0.0), spread: 2000.0 * 900.0 };
        let pushes = [Push { caught, ..Push::default() }];
        let start = s.parts[0].state.pose.at;
        for _ in 0..10 {
            let poses = [s.parts[0].state.pose];
            let world =
                World { movers: &m, from: &poses, to: &poses, gravity: G, density: 1.0, edges: None, motors: &[] };
            s.frame(&world, &pushes);
        }
        let p = s.parts[0].state.pose;
        assert!(p.turn.abs() < 1e-3, "it turned {}", p.turn);
        let t = 10.0 / 60.0;
        let want = 0.5 * G.y * t * t;
        assert!(((p.at - start).y - want).abs() < 0.05 * want, "fell {} not {want}", (p.at - start).y);
    }

    #[test]
    fn stops_hold_a_pin_and_keep_no_speed_past_them() {
        let m = movers(field(&[]), &[(bar(), Vec2::ZERO)]);
        let lim = 0.5;
        let mut s = one(
            &m,
            DrivenSettings { joint: Joint::Pin(Vec2::ZERO), drag: 0.0, stops: Some((-lim, lim)), ..Default::default() },
        );
        play(&mut s, &m, G, &[], 120);
        let p = s.parts[0].state;
        assert!((p.pose.turn - lim).abs() < 1e-4, "{}", p.pose.turn);
        assert!(p.spin.abs() < 1e-3, "{}", p.spin);
    }

    #[test]
    fn a_spring_brings_a_part_back() {
        let m = movers(field(&[]), &[(block(40.0, 40.0), Vec2::ZERO)]);
        let mut s = one(&m, DrivenSettings { spring: 1.0, drag: 0.5, ..Default::default() });
        s.parts[0].state.pose = Pose::new(Vec2::new(60.0, -30.0), 0.7, 1.0);
        play(&mut s, &m, Vec2::ZERO, &[], 360);
        let p = s.parts[0].state;
        assert!(p.pose.at.length() < 0.5, "{}", p.pose.at);
        assert!(p.pose.turn.abs() < 0.01, "{}", p.pose.turn);
    }

    #[test]
    fn a_motor_reaches_its_speed() {
        let wheel = vec![Solid::Circle { centre: Vec2::ZERO, radius: 50.0, filled: true, thickness: 0.0 }];
        let m = movers(field(&[]), &[(wheel, Vec2::ZERO)]);
        let mut s = one(&m, DrivenSettings { joint: Joint::Pin(Vec2::ZERO), drag: 0.0, ..Default::default() });
        let want = std::f32::consts::TAU;
        play(&mut s, &m, G, &[want], 60);
        let p = s.parts[0].state;
        assert!((p.spin - want).abs() < 0.02 * want, "{}", p.spin);
    }

    #[test]
    fn a_slide_keeps_to_its_line_and_stops_at_its_travel() {
        let m = movers(field(&[]), &[(block(30.0, 60.0), Vec2::ZERO)]);
        let mut s = one(
            &m,
            DrivenSettings { joint: Joint::Slide, drag: 0.0, stops: Some((-10.0, 80.0)), ..Default::default() },
        );
        // (Turned a sixth of a turn where it starts: it slides along its own down.)
        let start = Pose::new(Vec2::ZERO, 0.5, 1.0);
        s.parts[0].start = start;
        s.parts[0].state.pose = start;
        play(&mut s, &m, G, &[], 60);
        let p = s.parts[0].state;
        let axis = rotate(Vec2::Y, 0.5);
        assert!(cross(axis, p.pose.at).abs() < 1e-3, "off its line: {}", p.pose.at);
        assert!((p.pose.at.dot(axis) - 80.0).abs() < 1e-3, "{}", p.pose.at.dot(axis));
        assert_eq!(p.pose.turn, 0.5);
        assert!(p.speed.length() < 1e-3);
    }

    /// A crate's bottom (its pose's at plus half its height) over `frames`, and its fastest speed in
    /// the last second.
    fn settle(s: &mut Solver, m: &Movers, frames: usize) -> f32 {
        let mut fastest = 0.0f32;
        for f in 0..frames {
            play(s, m, G, &[], 1);
            if f + 60 >= frames {
                fastest = s.parts.iter().map(|p| p.state.speed.length()).fold(fastest, f32::max);
            }
        }
        fastest
    }

    #[test]
    fn a_free_crate_rests_on_a_floor() {
        let m = movers(field(&[floor()]), &[(block(40.0, 40.0), Vec2::new(0.0, 150.0))]);
        let mut s = one(&m, DrivenSettings::default());
        let fastest = settle(&mut s, &m, 240);
        let p = s.parts[0].state;
        let bottom = p.pose.at.y + 20.0;
        assert!((bottom - 200.0).abs() < 1.5, "its bottom is at {bottom}");
        assert!(fastest < 2.0, "it still moves at {fastest}");
        assert!(p.pose.turn.abs() < 0.02, "{}", p.pose.turn);
    }

    #[test]
    fn two_crates_stack() {
        let m = movers(
            field(&[floor()]),
            &[(block(40.0, 40.0), Vec2::new(0.0, 150.0)), (block(40.0, 40.0), Vec2::new(4.0, 90.0))],
        );
        let mut s = Solver::new(&m, &[(0, DrivenSettings::default()), (1, DrivenSettings::default())]);
        let fastest = settle(&mut s, &m, 360);
        let (a, b) = (s.parts[0].state.pose, s.parts[1].state.pose);
        assert!((a.at.y + 20.0 - 200.0).abs() < 2.0, "the lower at {}", a.at);
        assert!((b.at.y + 20.0 - (a.at.y - 20.0)).abs() < 3.0, "the upper at {} on {}", b.at, a.at);
        assert!(fastest < 3.0, "they still move at {fastest}");
        assert!(a.turn.abs() < 0.03 && b.turn.abs() < 0.03, "{} {}", a.turn, b.turn);
    }

    #[test]
    fn a_crate_dropped_turned_lands_and_lies_flat() {
        let m = movers(field(&[floor()]), &[(block(60.0, 30.0), Vec2::new(0.0, 0.0))]);
        let mut s = one(&m, DrivenSettings::default());
        let start = Pose::new(Vec2::ZERO, 0.4, 1.0);
        s.parts[0].start = start;
        s.parts[0].state.pose = start;
        let fastest = settle(&mut s, &m, 600);
        let p = s.parts[0].state.pose;
        // (On its long side: flat, its bottom on the floor.)
        let flat = p.turn.rem_euclid(std::f32::consts::PI);
        let flat = flat.min(std::f32::consts::PI - flat);
        assert!(flat < 0.03, "it lies at {}", p.turn);
        assert!((p.at.y + 15.0 - 200.0).abs() < 2.0, "{}", p.at);
        assert!(fastest < 2.0, "{fastest}");
    }

    #[test]
    fn a_part_meets_a_keyframed_part_that_pushes_it() {
        // (A paddle keyed across the floor pushes a crate along.)
        let m = movers(
            field(&[floor()]),
            &[(block(40.0, 40.0), Vec2::new(0.0, 179.0)), (block(10.0, 60.0), Vec2::new(-60.0, 168.0))],
        );
        let mut s = Solver::new(&m, &[(0, DrivenSettings::default())]);
        let mut paddle = m.movers[1].start;
        for _ in 0..60 {
            let from = vec![s.parts[0].state.pose, paddle];
            paddle.at.x += 2.0;
            let to = vec![s.parts[0].state.pose, paddle];
            let world = World { movers: &m, from: &from, to: &to, gravity: G, density: 1.0, edges: None, motors: &[] };
            s.frame(&world, &[]);
        }
        let crate_left = s.parts[0].state.pose.at.x - 20.0;
        let paddle_right = paddle.at.x + 5.0;
        assert!(crate_left > paddle_right - 2.0, "the crate at {crate_left}, the paddle at {paddle_right}");
        assert!(s.parts[0].state.pose.at.x > 30.0, "{}", s.parts[0].state.pose.at);
    }
}
