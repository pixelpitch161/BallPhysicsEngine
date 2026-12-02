//! Grain shapes (a port of the sketch's `makeShape`, `dem.js`): one circle for a round grain, or a
//! clump of circles for a grain with corners — circles at the corners of a random polygon of 3 to 5
//! sides (smaller circles for sharper corners), one in the middle of each long side so other grains
//! can't nestle into it, and a middle one. Mass and turning weight come from the union, and the
//! outline drawn is the convex hull of the circles, so the picture is the grain the physics feels.
//!
//! Shapes are made at unit size (a grain of size `s` has area `area · s²`, turning weight
//! `inertia · s⁴` and reach `reach · s`); the sketch makes them at radius 1, so its numbers are
//! halved here.

use bpe_core::maths::Maths;
use glam::Vec2;

use crate::kind::SandKind;
use crate::numbers::{ROUND_BELOW, SHAPES, hash4};

/// One circle of a shape, at unit size, round the shape's centre of mass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub at: Vec2,
    pub r: f32,
}

/// A grain's shape at unit size.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub circles: Vec<Circle>,
    pub area: f32,
    /// Its turning weight about its centre of mass (density 1).
    pub inertia: f32,
    /// How far from its centre its furthest edge is.
    pub reach: f32,
    /// The convex hull of its circles, counter-clockwise (x right, y up), each circle's ring taken
    /// just outside it so every circle lies within.
    pub hull: Vec<Vec2>,
}

/// The index of the round shape among a kind's shapes (after its [`SHAPES`]).
pub const ROUND: u8 = SHAPES as u8;
/// The most circles a shape has (3 to 5 corners, a side circle for each, a middle one).
pub const MOST_CIRCLES: usize = 12;

/// A kind's shapes: [`SHAPES`] of them, and the round one its small grains use.
#[derive(Clone, Debug, PartialEq)]
pub struct Shapes {
    list: Vec<Shape>,
    round: Shape,
}

impl Shapes {
    /// The kind's shapes (the same for the same kind every time, on every computer).
    pub fn make(kind: &SandKind) -> Shapes {
        let corners = if kind.corners.is_finite() { kind.corners.clamp(0.0, 1.0) } else { 0.0 };
        let list = (0..SHAPES as u32)
            .map(|k| {
                let mut rnd = Mulberry::new(hash4(kind.seed, k, 0x5a4d, 0));
                make_shape(&mut rnd, corners)
            })
            .collect();
        Shapes { list, round: round_shape() }
    }

    /// The [`SHAPES`] shapes.
    pub fn all(&self) -> &[Shape] {
        &self.list
    }

    /// The round shape.
    pub fn round(&self) -> &Shape {
        &self.round
    }

    /// The shape a grain of `size` pixels takes when its shape number is 0: the round one under
    /// [`ROUND_BELOW`].
    pub fn for_size(&self, size: f32) -> &Shape {
        self.get(0, size)
    }

    /// Shape number `index` ([`ROUND`] the round one) for a grain of `size` pixels.
    pub fn get(&self, index: u8, size: f32) -> &Shape {
        if size < ROUND_BELOW || index as usize >= self.list.len() { &self.round } else { &self.list[index as usize] }
    }

    /// The shape number a grain of `size` pixels takes for chance `u` (0 to 1).
    pub fn pick(&self, size: f32, u: f32) -> u8 {
        if size < ROUND_BELOW { ROUND } else { ((u.clamp(0.0, 0.999_999) * SHAPES as f32) as u8).min(ROUND - 1) }
    }

    /// The smallest area (unit size) of the shapes a grain of `size` pixels can take.
    pub fn least_area(&self, size: f32) -> f32 {
        if size < ROUND_BELOW {
            self.round.area
        } else {
            self.list.iter().map(|s| s.area).fold(f32::INFINITY, f32::min)
        }
    }

    /// The furthest reach (unit size) of the shapes a grain of `size` pixels can take.
    pub fn most_reach(&self, size: f32) -> f32 {
        if size < ROUND_BELOW { self.round.reach } else { self.list.iter().map(|s| s.reach).fold(0.0, f32::max) }
    }

    /// The least reach (unit size) of the shapes a grain of `size` pixels can take.
    pub fn least_reach(&self, size: f32) -> f32 {
        if size < ROUND_BELOW {
            self.round.reach
        } else {
            self.list.iter().map(|s| s.reach).fold(f32::INFINITY, f32::min)
        }
    }

    /// The mean area (unit size) of the shapes a grain of `size` pixels takes.
    pub fn mean_area(&self, size: f32) -> f32 {
        if size < ROUND_BELOW {
            self.round.area
        } else {
            self.list.iter().map(|s| s.area).sum::<f32>() / self.list.len() as f32
        }
    }
}

/// The sketch's `mulberry` stream.
struct Mulberry(u32);

impl Mulberry {
    fn new(seed: u32) -> Mulberry {
        Mulberry(seed)
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) >> 8) as f32 / 16_777_216.0
    }
}

fn round_shape() -> Shape {
    let c = Circle { at: Vec2::ZERO, r: 0.5 };
    let area = std::f32::consts::PI / 4.0;
    Shape { circles: vec![c], area, inertia: area / 8.0, reach: 0.5, hull: hull_of(&[c]) }
}

/// `makeShape` at the sketch's scale (bounding radius about 1), halved to unit size at the end.
fn make_shape(rnd: &mut Mulberry, corners: f32) -> Shape {
    if corners < 0.06 {
        return round_shape();
    }
    let tau = std::f32::consts::TAU;
    let m = 3 + ((rnd.next() * (1.0 + corners * 2.4)) as usize).min(2);
    let rc = 0.5 - 0.3 * corners;
    let a0 = rnd.next() * tau;
    let mut pts = Vec::with_capacity(m);
    for k in 0..m {
        let ang = a0 + (k as f32 + (rnd.next() - 0.5) * 0.55) * (tau / m as f32);
        let rr = 1.0 - corners * 0.35 * rnd.next();
        pts.push(Vec2::new(ang.det_cos() * rr, ang.det_sin() * rr * (1.0 - corners * 0.25)));
    }
    let mut circ: Vec<(Vec2, f32)> = pts
        .iter()
        .map(|p| {
            let l = p.x.det_hypot(p.y);
            (*p * ((l - rc) / l), rc)
        })
        .collect();
    for k in 0..m {
        let (a, b) = (pts[k], pts[(k + 1) % m]);
        let e = b - a;
        let l = e.x.det_hypot(e.y);
        let mut n = Vec2::new(e.y / l, -e.x / l);
        if n.dot(a + b) < 0.0 {
            n = -n;
        }
        let re = (rc * 1.3).min(l * 0.3);
        if l < 3.4 * rc {
            continue;
        }
        circ.push(((a + b) * 0.5 - n * re, re));
    }
    let mut inr = 1.0f32;
    for k in 0..m {
        let (a, b) = (pts[k], pts[(k + 1) % m]);
        let e = b - a;
        let l = e.x.det_hypot(e.y);
        inr = inr.min((a.x * e.y - a.y * e.x).abs() / l);
    }
    circ.push((Vec2::ZERO, rc.max(inr * 0.92)));
    // Area, centre and turning weight of the union, by sampling on a 48 x 48 grid.
    const N: usize = 48;
    let (mut count, mut sum) = (0u32, Vec2::ZERO);
    let mut inside = Vec::new();
    for i in 0..N {
        for j in 0..N {
            let p = Vec2::new(-1.0 + (i as f32 + 0.5) * 2.0 / N as f32, -1.0 + (j as f32 + 0.5) * 2.0 / N as f32);
            if circ.iter().any(|(c, r)| (p - *c).length_squared() < r * r) {
                count += 1;
                sum += p;
                inside.push(p);
            }
        }
    }
    let da = 4.0 / (N * N) as f32;
    let mid = sum / count.max(1) as f32;
    let turn: f32 = inside.iter().map(|p| (*p - mid).length_squared()).sum();
    let circles: Vec<Circle> = circ.iter().map(|(c, r)| Circle { at: (*c - mid) * 0.5, r: r * 0.5 }).collect();
    let reach = circles.iter().map(|c| c.at.x.det_hypot(c.at.y) + c.r).fold(0.0, f32::max);
    Shape { hull: hull_of(&circles), area: count as f32 * da * 0.25, inertia: turn * da * 0.0625, reach, circles }
}

/// The convex hull of `circles`, counter-clockwise: each circle's ring of 32 points taken just
/// outside it (so the hull holds every circle), then the monotone chain.
fn hull_of(circles: &[Circle]) -> Vec<Vec2> {
    const RING: usize = 32;
    let out = 1.0 / (std::f32::consts::PI / RING as f32).det_cos();
    let mut ring = Vec::with_capacity(circles.len() * RING);
    for c in circles {
        for k in 0..RING {
            let t = k as f32 / RING as f32 * std::f32::consts::TAU;
            ring.push(c.at + Vec2::new(t.det_cos(), t.det_sin()) * c.r * out);
        }
    }
    ring.sort_by(|p, q| p.x.total_cmp(&q.x).then(p.y.total_cmp(&q.y)));
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lo: Vec<Vec2> = Vec::new();
    for &p in &ring {
        while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], p) <= 0.0 {
            lo.pop();
        }
        lo.push(p);
    }
    let mut hi: Vec<Vec2> = Vec::new();
    for &p in ring.iter().rev() {
        while hi.len() >= 2 && cross(hi[hi.len() - 2], hi[hi.len() - 1], p) <= 0.0 {
            hi.pop();
        }
        hi.push(p);
    }
    lo.pop();
    hi.pop();
    lo.extend(hi);
    lo
}

/// How far `p` lies outside the convex counter-clockwise polygon `hull` (below 0 inside).
pub fn outside_hull(hull: &[Vec2], p: Vec2) -> f32 {
    let mut most = f32::NEG_INFINITY;
    for k in 0..hull.len() {
        let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
        let e = b - a;
        let l = e.length();
        if l > 0.0 {
            most = most.max(-(e.x * (p.y - a.y) - e.y * (p.x - a.x)) / l);
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Preset;

    #[test]
    fn round_grains_are_one_circle_and_small_grains_stay_round() {
        let sh = Shapes::make(&SandKind::preset(Preset::BeachSand));
        assert!(sh.all().iter().all(|s| s.circles.len() == 1));
        let rocky = Shapes::make(&SandKind::preset(Preset::Rocky));
        assert!(rocky.all().iter().all(|s| (4..=12).contains(&s.circles.len())), "{:?}", rocky.all());
        assert!(Shapes::for_size(&rocky, 2.5).circles.len() == 1); // under ROUND_BELOW
        assert!(rocky.all().iter().all(|s| s.circles.len() <= MOST_CIRCLES));
    }

    #[test]
    fn a_disc_weighs_and_turns_like_a_disc() {
        let shapes = Shapes::make(&SandKind::preset(Preset::BeachSand));
        let disc = &shapes.all()[0];
        assert!((disc.area - std::f32::consts::PI / 4.0).abs() < 0.02);
        assert!((disc.inertia - disc.area / 8.0).abs() / (disc.area / 8.0) < 0.03); // m r²/2 with r = 1/2
    }

    #[test]
    fn the_hull_holds_every_circle() {
        for preset in [Preset::CoarseSand, Preset::Gravel, Preset::Rocky] {
            let shapes = Shapes::make(&SandKind::preset(preset));
            for s in shapes.all().iter().chain([shapes.round()]) {
                assert!(s.hull.len() >= 3);
                for c in &s.circles {
                    for k in 0..360 {
                        let t = k as f32 / 360.0 * std::f32::consts::TAU;
                        let p = c.at + Vec2::new(t.det_cos(), t.det_sin()) * c.r;
                        assert!(outside_hull(&s.hull, p) < 1e-3, "{preset:?}: {p} outside its hull");
                    }
                }
                // And the hull is no bigger than the circles' reach.
                assert!(s.hull.iter().all(|p| p.length() < s.reach * 1.01 + 1e-4));
            }
        }
    }

    #[test]
    fn rocks_weigh_about_their_hull() {
        let shapes = Shapes::make(&SandKind::preset(Preset::Rocky));
        for s in shapes.all() {
            let mut hull_area = 0.0;
            for k in 0..s.hull.len() {
                let (a, b) = (s.hull[k], s.hull[(k + 1) % s.hull.len()]);
                hull_area += 0.5 * (a.x * b.y - a.y * b.x);
            }
            assert!(hull_area > 0.0, "counter-clockwise");
            assert!(s.area > 0.6 * hull_area && s.area <= hull_area * 1.02, "{} of {hull_area}", s.area);
            assert!(s.reach > 0.3 && s.reach <= 0.55, "{}", s.reach);
        }
    }

    #[test]
    fn the_same_kind_makes_the_same_shapes() {
        let k = SandKind::preset(Preset::Gravel);
        assert_eq!(Shapes::make(&k), Shapes::make(&k));
        assert_ne!(Shapes::make(&k), Shapes::make(&SandKind { seed: 12, ..k }));
    }
}
