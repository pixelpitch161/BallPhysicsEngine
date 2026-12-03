//! Smooth curves as arcs (plan decision 18): the light engine meets lines and circular arcs exactly, so a curve (a pen
//! curve, an oval, a parabola, a letter's outline) is cut into **biarcs**: two arcs meeting with one tangent, matching
//! the curve's tangents at both ends. The normals then turn smoothly along the whole curve, so light bends smoothly
//! (a curve cut into straight pieces would throw light in facets).

use bpe_core::maths::Maths;
use bpe_light::Seg;
use glam::Vec2;

/// A point where an outline turns by more than this (radians, 35°) is a corner: the curve doesn't run smoothly
/// through it.
pub const CORNER: f32 = 0.6109;

/// The arc from `a` leaving along `t` (a unit vector) to `b`; a line when `b` lies straight ahead. Worked out in
/// double precision, so a wide arc's ends land on its points as closely as single precision can hold them.
pub fn arc(a: Vec2, t: Vec2, b: Vec2) -> Seg {
    let (a64, t64, b64) = (a.as_dvec2(), t.as_dvec2().normalize_or_zero(), b.as_dvec2());
    let w = b64 - a64;
    let n = t64.perp();
    let side = n.dot(w);
    // Nearly straight ahead (bowing out less than 1/4,000 of its length): a line.
    if side.abs() <= 1e-3 * w.length() {
        return Seg::Line { a, b };
    }
    let r = w.length_squared() / (2.0 * side);
    let centre = a64 + n * r;
    let (u, v) = (a64 - centre, b64 - centre);
    let mut sweep = u.perp_dot(v).det_atan2(u.dot(v));
    if r > 0.0 && sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    } else if r < 0.0 && sweep > 0.0 {
        sweep -= std::f64::consts::TAU;
    }
    Seg::Arc { centre: centre.as_vec2(), radius: r.abs() as f32, start: u.y.det_atan2(u.x) as f32, sweep: sweep as f32 }
}

/// The biarc from `p0` (leaving along unit `t0`) to `p1` (arriving along unit `t1`): two arcs, or one line or arc when
/// one fits, meeting at a point where they share a tangent.
pub fn biarc(p0: Vec2, t0: Vec2, p1: Vec2, t1: Vec2) -> Vec<Seg> {
    let v = p1 - p0;
    let len = v.length();
    if len <= 1e-9 {
        return Vec::new();
    }
    // Both ends along the chord: a straight line.
    let dir = v / len;
    if t0.dot(dir) > 1.0 - 1e-6 && t1.dot(dir) > 1.0 - 1e-6 {
        return vec![Seg::Line { a: p0, b: p1 }];
    }
    // Worked in f64 and in the form without the near-cancelling difference, so tangents that are nearly parallel (a
    // finely sampled smooth curve) still give a joint between the ends.
    let (v64, t064, t164) = (v.as_dvec2(), t0.as_dvec2(), t1.as_dvec2());
    let vt = v64.dot(t064 + t164);
    let denom = 2.0 * (1.0 - t064.dot(t164));
    let root = (vt * vt + denom * v64.length_squared()).max(0.0).sqrt();
    let d = if vt + root > 1e-300 {
        (v64.length_squared() / (vt + root)) as f32
    } else if denom.abs() > 1e-12 {
        ((-vt + root) / denom) as f32
    } else {
        len / 2.0
    };
    if !(d.is_finite() && d > 0.0) {
        return vec![arc(p0, t0, p1)];
    }
    let joint = (p0 + t0 * d + p1 - t1 * d) / 2.0;
    vec![arc(p0, t0, joint), arc(joint, (p1 - t1 * d - (p0 + t0 * d)).normalize_or(t0), p1)]
}

/// A smooth curve through `points` with the tangent `tangents[i]` at each, as biarcs; closed joins the last point back
/// to the first.
pub fn through(points: &[Vec2], tangents: &[Vec2], closed: bool) -> Vec<Seg> {
    let n = points.len();
    let sides = if closed { n } else { n.saturating_sub(1) };
    (0..sides)
        .flat_map(|i| {
            let j = (i + 1) % n;
            biarc(points[i], tangents[i], points[j], tangents[j])
        })
        .collect()
}

/// The cubic Bézier from `p0` (handles `c1`, `c2`) to `p3` as biarcs, cut into `pieces` even steps with the curve's
/// own tangents at each.
pub fn cubic(p0: Vec2, c1: Vec2, c2: Vec2, p3: Vec2, pieces: usize) -> Vec<Seg> {
    let at = |t: f32| {
        let u = 1.0 - t;
        p0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + p3 * (t * t * t)
    };
    let tangent = |t: f32| {
        let u = 1.0 - t;
        let d = (c1 - p0) * (3.0 * u * u) + (c2 - c1) * (6.0 * u * t) + (p3 - c2) * (3.0 * t * t);
        d.normalize_or((p3 - p0).normalize_or(Vec2::X))
    };
    let n = pieces.max(1);
    let points: Vec<Vec2> = (0..=n).map(|k| at(k as f32 / n as f32)).collect();
    let tangents: Vec<Vec2> = (0..=n).map(|k| tangent(k as f32 / n as f32)).collect();
    through(&points, &tangents, false)
}

/// The tangents a polyline's points take for a smooth curve: along the neighbours' chord, or at a corner (a turn over
/// [`CORNER`]) split: `(arriving, leaving)` each along its own side.
pub fn tangents(points: &[Vec2], closed: bool) -> Vec<(Vec2, Vec2)> {
    let n = points.len();
    (0..n)
        .map(|i| {
            let prev = if i > 0 {
                Some(points[i - 1])
            } else if closed {
                Some(points[n - 1])
            } else {
                None
            };
            let next = if i + 1 < n {
                Some(points[i + 1])
            } else if closed {
                Some(points[0])
            } else {
                None
            };
            let p = points[i];
            match (prev, next) {
                (Some(a), Some(b)) => {
                    let (into, out) = ((p - a).normalize_or(Vec2::X), (b - p).normalize_or(Vec2::X));
                    if into.dot(out) < CORNER.det_cos() {
                        (into, out)
                    } else {
                        let t = (b - a).normalize_or(out);
                        (t, t)
                    }
                }
                (None, Some(b)) => {
                    let t = (b - p).normalize_or(Vec2::X);
                    (t, t)
                }
                (Some(a), None) => {
                    let t = (p - a).normalize_or(Vec2::X);
                    (t, t)
                }
                (None, None) => (Vec2::X, Vec2::X),
            }
        })
        .collect()
}

/// A polyline (a letter's flattened outline) as biarcs, smooth everywhere but its corners.
pub fn smooth_polyline(points: &[Vec2], closed: bool) -> Vec<Seg> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let t = tangents(points, closed);
    let sides = if closed { n } else { n - 1 };
    (0..sides)
        .flat_map(|i| {
            let j = (i + 1) % n;
            biarc(points[i], t[i].1, points[j], t[j].0)
        })
        .collect()
}

/// A point `t` (0 to 1) of the way along `seg`.
pub fn point_on(seg: &Seg, t: f32) -> Vec2 {
    match *seg {
        Seg::Line { a, b } => a.lerp(b, t),
        Seg::Arc { centre, radius, start, sweep } => {
            let (s, c) = (start + sweep * t).det_sin_cos();
            centre + Vec2::new(c, s) * radius
        }
    }
}

/// The unit direction `seg` runs at `t`.
pub fn direction_on(seg: &Seg, t: f32) -> Vec2 {
    match *seg {
        Seg::Line { a, b } => (b - a).normalize_or(Vec2::X),
        Seg::Arc { start, sweep, .. } => {
            let (s, c) = (start + sweep * t).det_sin_cos();
            Vec2::new(-s, c) * sweep.signum()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces join (within `reach`) with one tangent.
    fn ends_meet(segs: &[Seg], reach: f32) {
        for w in segs.windows(2) {
            let (a, b) = (point_on(&w[0], 1.0), point_on(&w[1], 0.0));
            assert!(a.distance(b) < reach, "{a} {b}");
            let (ta, tb) = (direction_on(&w[0], 1.0), direction_on(&w[1], 0.0));
            assert!(ta.dot(tb) > 0.9999, "tangents {ta} {tb}");
        }
    }

    #[test]
    fn a_biarc_keeps_both_tangents() {
        let (p0, p1) = (Vec2::ZERO, Vec2::new(1.0, 0.3));
        for (t0, t1) in [
            (Vec2::Y, Vec2::X),
            (Vec2::new(1.0, 1.0).normalize(), Vec2::new(1.0, -1.0).normalize()),
            (Vec2::new(0.2, 1.0).normalize(), Vec2::new(0.2, 1.0).normalize()),
        ] {
            let segs = biarc(p0, t0, p1, t1);
            assert!(!segs.is_empty());
            assert!(point_on(&segs[0], 0.0).distance(p0) < 1e-5);
            assert!(point_on(segs.last().unwrap(), 1.0).distance(p1) < 1e-5);
            assert!(direction_on(&segs[0], 0.0).dot(t0) > 0.9999, "{t0} {segs:?}");
            assert!(direction_on(segs.last().unwrap(), 1.0).dot(t1) > 0.9999, "{t1} {segs:?}");
            ends_meet(&segs, 1e-5);
        }
        assert_eq!(biarc(p0, Vec2::X, Vec2::X, Vec2::X), vec![Seg::Line { a: p0, b: Vec2::X }]);
    }

    #[test]
    fn a_cubic_cut_into_biarcs_stays_on_it() {
        // In pixels: a bend 400 px across (about 600 px long) cut into 24 stays within 0.05 px of the cubic.
        let (p0, c1, c2, p3) = (Vec2::ZERO, Vec2::new(100.0, 300.0), Vec2::new(300.0, -200.0), Vec2::new(400.0, 50.0));
        let segs = cubic(p0, c1, c2, p3, 24);
        ends_meet(&segs, 0.01);
        let curve = |t: f32| {
            let u = 1.0 - t;
            p0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + p3 * (t * t * t)
        };
        let dense: Vec<Vec2> = (0..=4000).map(|k| curve(k as f32 / 4000.0)).collect();
        for s in &segs {
            for k in 0..=20 {
                let p = point_on(s, k as f32 / 20.0);
                let near = dense
                    .windows(2)
                    .map(|w| bpe_core::shape_path::nearest_on_segment(w[0], w[1], p).2)
                    .fold(f32::MAX, f32::min);
                assert!(near < 0.05, "{near} px off the cubic");
            }
        }
    }

    #[test]
    fn a_polyline_keeps_its_corners() {
        let square = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let segs = smooth_polyline(&square, true);
        assert_eq!(segs.len(), 4);
        assert!(segs.iter().all(|s| matches!(s, Seg::Line { .. })), "{segs:?}");
        // A fine polygon round a circle runs smoothly: arcs that keep its radius.
        let ring: Vec<Vec2> = (0..48)
            .map(|k| {
                let (s, c) = (k as f32 / 48.0 * std::f32::consts::TAU).det_sin_cos();
                Vec2::new(c, s)
            })
            .collect();
        let segs = smooth_polyline(&ring, true);
        ends_meet(&segs, 1e-5);
        let last = point_on(segs.last().unwrap(), 1.0);
        assert!(last.distance(ring[0]) < 1e-4);
        for s in &segs {
            let p = point_on(s, 0.5);
            assert!((p.length() - 1.0).abs() < 2e-3, "{}", p.length());
        }
    }
}
