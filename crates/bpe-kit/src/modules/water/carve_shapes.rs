//! Shapes carved into a course (water fixes R2): a box, an oval and any outline as `closed` strokes
//! (the inside of their rings by the nonzero winding rule, grown by `size`), and the mirror image of a
//! stroke.
//! The Carve tool's shape tools, Fill area, Smooth all and the starting rooms all make their strokes
//! here, so the editor and the kit carve the same.

use bpe_core::Stroke;
use bpe_core::maths::Maths;
use glam::Vec2;

use super::carve::BAND;

/// How far (world pixels) an oval's outline may stray inside the true ellipse.
pub const OVAL_TOLERANCE: f32 = 0.25;

/// A closed stroke of `rings`, each written closed (its first point again at its end), grown by `grow`;
/// `fill` puts rock back instead of digging. A ring never repeats its first point inside it (so it can't
/// end early), and repeated points are dropped; a ring left with no point is left out.
pub fn rings_stroke(rings: &[Vec<Vec2>], grow: f32, fill: bool) -> Stroke {
    let mut points = Vec::new();
    for ring in rings {
        let ring = clean(ring);
        let Some(first) = ring.first() else { continue };
        points.extend(ring.iter().map(|p| p.to_array()));
        points.push(first.to_array());
    }
    Stroke {
        points,
        size: if grow.is_finite() { grow.max(0.0) } else { 0.0 },
        softness: 0.0,
        strength: 1.0,
        erase: fill,
        closed: true,
        ..Default::default()
    }
}

/// A closed stroke of one outline.
pub fn outline_stroke(points: &[Vec2], grow: f32, fill: bool) -> Stroke {
    rings_stroke(&[points.to_vec()], grow, fill)
}

/// The box with corners `a` and `b` (either way round), its corners rounded by `corner` (kept to half its
/// shorter side): the box drawn in by `corner`, grown back out by it.
pub fn box_stroke(a: Vec2, b: Vec2, corner: f32, fill: bool) -> Stroke {
    let (lo, hi) = (a.min(b), a.max(b));
    let half = (hi - lo) / 2.0;
    let r = if corner.is_finite() { corner.clamp(0.0, half.x.min(half.y)) } else { 0.0 };
    let (lo, hi) = (lo + Vec2::splat(r), hi - Vec2::splat(r));
    outline_stroke(&[lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)], r, fill)
}

/// The oval in the box with corners `a` and `b`: an outline of enough points to stay within
/// [`OVAL_TOLERANCE`] of the ellipse.
pub fn oval_stroke(a: Vec2, b: Vec2, fill: bool) -> Stroke {
    let (lo, hi) = (a.min(b), a.max(b));
    let (middle, r) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
    let n = oval_points(r.x.max(r.y));
    let points: Vec<Vec2> = (0..n)
        .map(|i| {
            let (sin, cos) = (std::f32::consts::TAU * i as f32 / n as f32).det_sin_cos();
            middle + Vec2::new(cos * r.x, sin * r.y)
        })
        .collect();
    outline_stroke(&points, 0.0, fill)
}

/// How many points an oval whose larger radius is `r` takes: enough that no edge's middle is more than
/// [`OVAL_TOLERANCE`] inside the curve, 16 to 256.
pub fn oval_points(r: f32) -> usize {
    if !(r.is_finite() && r > OVAL_TOLERANCE) {
        return 16;
    }
    let half_step = (1.0 - OVAL_TOLERANCE / r).clamp(-1.0, 1.0).det_acos();
    let n = (std::f32::consts::PI / half_step.max(1e-6)).ceil();
    (n as usize).clamp(16, 256)
}

/// Whether the closed outline `ring` crosses itself (two of its edges that don't share a corner meet).
pub fn crosses_itself(ring: &[Vec2]) -> bool {
    let n = ring.len();
    if n < 4 {
        return false;
    }
    let edge = |i: usize| (ring[i], ring[(i + 1) % n]);
    let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
    (0..n).any(|i| {
        let (a, b) = edge(i);
        // (Edge i meets edges i - 1 and i + 1 at its own corners.)
        (i + 2..n).filter(|j| (j + 1) % n != i).any(|j| {
            let (c, d) = edge(j);
            let (s1, s2) = (side(a, b, c), side(a, b, d));
            let (s3, s4) = (side(c, d, a), side(c, d, b));
            (s1 > 0.0) != (s2 > 0.0) && (s3 > 0.0) != (s4 > 0.0) && s1 != 0.0 && s3 != 0.0
        })
    })
}

/// `stroke` mirrored about the line `x = middle` (a closed stroke stays closed; all its rings run the
/// other way, so its holes are still holes).
pub fn mirrored(stroke: &Stroke, middle: f32) -> Stroke {
    let points = stroke.points.iter().map(|p| [2.0 * middle - p[0], p[1]]).collect();
    Stroke { points, ..stroke.clone() }
}

/// The course of `size` (centred on the world's middle) and [`BAND`] past it on every side, as one
/// closed dig: Clear to open.
pub fn course_outline(size: Vec2) -> Stroke {
    let half = size / 2.0 + Vec2::splat(BAND);
    box_stroke(-half, half, 0.0, false)
}

/// A ring with no point that is no number, no point twice in a row, and its first point never again.
fn clean(ring: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(ring.len());
    for p in ring.iter().copied().filter(|p| p.is_finite()) {
        if out.last() == Some(&p) || out.first() == Some(&p) {
            continue;
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::carve::{CarveMask, rings_of};
    use super::*;
    use crate::modules::water::SCREEN;
    use bpe_core::Strokes;

    fn carved(list: Vec<Stroke>) -> CarveMask {
        CarveMask::build(SCREEN, &Strokes { list })
    }

    fn near(got: f32, want: f32, by: f32) {
        assert!((got - want).abs() <= by, "{got} is not within {by} of {want}");
    }

    #[test]
    fn rings_are_written_closed_and_read_back() {
        let square = vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)];
        let dot = vec![Vec2::new(50.0, 50.0)];
        let messy = vec![Vec2::new(1.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(5.0, 1.0), Vec2::new(1.0, 1.0)];
        let s = rings_stroke(&[square.clone(), dot.clone(), messy, Vec::new()], 3.0, true);
        assert!(s.closed && s.erase && s.size == 3.0 && s.strength == 1.0);
        let back = rings_of(&s.points);
        assert_eq!(back, vec![square, dot, vec![Vec2::new(1.0, 1.0), Vec2::new(5.0, 1.0)]]);
        assert_eq!(rings_stroke(&[], 0.0, false).points, Vec::<[f32; 2]>::new());
    }

    #[test]
    fn a_box_digs_a_box_and_its_corner_rounds() {
        let mask = carved(vec![box_stroke(Vec2::new(200.0, 300.0), Vec2::new(-200.0, -300.0), 0.0, false)]);
        near(mask.at(Vec2::new(0.0, 0.0)), BAND, 0.0);
        near(mask.at(Vec2::new(190.0, 0.0)), 10.0, 0.3);
        near(mask.at(Vec2::new(215.0, 0.0)), -15.0, 0.3);
        near(mask.at(Vec2::new(200.0, -100.0)), 0.0, 0.3);
        // A sharp corner: the distance outside it is to the corner point.
        near(mask.at(Vec2::new(212.0, 316.0)), -20.0, 0.6);
        let round = carved(vec![box_stroke(Vec2::new(-200.0, -300.0), Vec2::new(200.0, 300.0), 40.0, false)]);
        // 40 px round: the face's middle is where it was, the corner's tip is cut off.
        near(round.at(Vec2::new(200.0, 0.0)), 0.0, 0.3);
        let tip = Vec2::new(196.0, 296.0);
        assert!(mask.at(tip) > 0.0 && round.at(tip) < 0.0, "{} {}", mask.at(tip), round.at(tip));
        let along = Vec2::new(160.0, 260.0) + Vec2::splat(40.0 / 2f32.sqrt());
        near(round.at(along), 0.0, 0.6);
        // Too big a corner is kept to half the shorter side: a stadium.
        let pill = box_stroke(Vec2::new(-100.0, -30.0), Vec2::new(100.0, 30.0), 500.0, false);
        assert_eq!(pill.size, 30.0);
        let mask = carved(vec![pill]);
        near(mask.at(Vec2::new(-100.0, 0.0)), 0.0, 0.3);
        near(mask.at(Vec2::new(0.0, 30.0)), 0.0, 0.3);
    }

    #[test]
    fn an_oval_stays_within_a_quarter_pixel() {
        let r = Vec2::new(300.0, 180.0);
        let stroke = oval_stroke(-r, r, false);
        let rings = rings_of(&stroke.points);
        assert_eq!(rings.len(), 1);
        let n = rings[0].len();
        assert!((16..=256).contains(&n), "{n}");
        for i in 0..n {
            let (a, b) = (rings[0][i], rings[0][(i + 1) % n]);
            for p in [a, (a + b) / 2.0] {
                // The ellipse's equation at the point: 1 on it; inside, how far along its own line out.
                let e = (p / r).length();
                let short = (1.0 - e) * p.length() / e;
                assert!(e <= 1.0 + 1e-4 && short <= OVAL_TOLERANCE + 0.01, "{p} {e} {short}");
            }
        }
        assert_eq!(oval_points(0.0), 16);
        assert_eq!(oval_points(1e9), 256);
    }

    #[test]
    fn a_closed_fill_puts_rock_back_and_rings_inside_rings_are_holes() {
        let open = box_stroke(Vec2::splat(-400.0), Vec2::splat(400.0), 0.0, false);
        let back = Stroke { erase: true, ..box_stroke(Vec2::splat(-100.0), Vec2::splat(100.0), 0.0, false) };
        let mask = carved(vec![open.clone(), back]);
        near(mask.at(Vec2::ZERO), -BAND, 0.0);
        near(mask.at(Vec2::new(90.0, 0.0)), -10.0, 0.3);
        near(mask.at(Vec2::new(130.0, 0.0)), 30.0, 0.3);
        // An outer ring and an inner one running the other way round: a frame, its middle left as rock.
        let outer = vec![Vec2::splat(-400.0), Vec2::new(400.0, -400.0), Vec2::splat(400.0), Vec2::new(-400.0, 400.0)];
        let inner = vec![Vec2::splat(-100.0), Vec2::new(-100.0, 100.0), Vec2::splat(100.0), Vec2::new(100.0, -100.0)];
        let frame = carved(vec![rings_stroke(&[outer.clone(), inner], 0.0, false)]);
        for p in [Vec2::ZERO, Vec2::new(90.0, 0.0), Vec2::new(130.0, 0.0), Vec2::new(390.0, 390.0)] {
            near(frame.at(p), mask.at(p), 0.3);
        }
        // Mirrored, every ring runs the other way and the hole is still a hole.
        let twin = carved(vec![mirrored(&rings_stroke(&[outer, inner_of_frame()], 0.0, false), 0.0)]);
        assert!(twin.at(Vec2::ZERO) < 0.0 && twin.at(Vec2::new(300.0, 0.0)) > 0.0);
    }

    fn inner_of_frame() -> Vec<Vec2> {
        vec![Vec2::splat(-100.0), Vec2::new(-100.0, 100.0), Vec2::splat(100.0), Vec2::new(100.0, -100.0)]
    }

    #[test]
    fn a_lasso_that_loops_over_itself_is_dug_where_it_loops() {
        // Round a 200 px circle once and a quarter more, as a hand carries on past where it started.
        let points: Vec<Vec2> = (0..=100)
            .map(|i| {
                let (sin, cos) = (std::f32::consts::TAU * 1.25 * i as f32 / 100.0).det_sin_cos();
                Vec2::new(cos, sin) * 200.0
            })
            .collect();
        assert!(crosses_itself(&points));
        // As drawn it is open everywhere it went round (where it loops too)...
        let inside = [Vec2::ZERO, Vec2::new(120.0, 120.0), Vec2::new(170.0, 40.0), Vec2::new(-150.0, 0.0)];
        let mask = carved(vec![outline_stroke(&points, 0.0, false)]);
        for p in inside {
            assert!(mask.at(p) > 0.0, "{p} {}", mask.at(p));
        }
        // ...and untangled it is one outline, with no face left where it crossed itself.
        let rings = CarveMask::untangled(SCREEN, &points);
        assert_eq!(rings.len(), 1);
        assert!(!crosses_itself(&rings[0]));
        let mask = carved(vec![rings_stroke(&rings, 0.0, false)]);
        for p in inside {
            assert!(mask.at(p) > 20.0, "{p} {}", mask.at(p));
        }
        near(mask.at(Vec2::new(200.0, 0.0)), 0.0, 0.5);
        // A figure of eight digs both loops.
        let eight =
            [Vec2::new(-200.0, -100.0), Vec2::new(200.0, 100.0), Vec2::new(200.0, -100.0), Vec2::new(-200.0, 100.0)];
        assert!(crosses_itself(&eight) && !crosses_itself(&inner_of_frame()));
        let mask = carved(vec![rings_stroke(&CarveMask::untangled(SCREEN, &eight), 0.0, false)]);
        assert!(mask.at(Vec2::new(-150.0, 0.0)) > 0.0 && mask.at(Vec2::new(150.0, 0.0)) > 0.0);
        assert!(mask.at(Vec2::new(0.0, -50.0)) < 0.0, "not between the loops");
    }

    #[test]
    fn a_closed_stroke_may_have_no_size_and_a_dot_is_a_disc() {
        // (On a sample: between two the mask's straight-line blend cuts the top off a cone.)
        let dot = rings_stroke(&[vec![Vec2::new(52.0, 0.0)]], 30.0, false);
        let mask = carved(vec![dot]);
        near(mask.at(Vec2::new(52.0, 0.0)), 30.0, 0.01);
        near(mask.at(Vec2::new(82.0, 0.0)), 0.0, 0.3);
        // A brush stroke of no size carves nothing; a closed one of no size is its outline.
        let brush = Stroke { points: vec![[0.0, 0.0], [100.0, 0.0]], size: 0.0, strength: 1.0, ..Default::default() };
        assert!(!carved(vec![brush]).any_open());
        let tri =
            outline_stroke(&[Vec2::new(-200.0, 200.0), Vec2::new(200.0, 200.0), Vec2::new(0.0, -200.0)], 0.0, false);
        let mask = carved(vec![tri]);
        near(mask.at(Vec2::new(0.0, 100.0)), BAND, 0.01);
        near(mask.at(Vec2::new(0.0, 200.0)), 0.0, 0.3);
    }

    #[test]
    fn mirrored_twice_is_the_stroke() {
        let s = box_stroke(Vec2::new(10.0, 20.0), Vec2::new(200.0, 90.0), 5.0, true);
        let m = mirrored(&s, 30.0);
        assert_eq!(m.points[0], [2.0 * 30.0 - s.points[0][0], s.points[0][1]]);
        assert_eq!(mirrored(&m, 30.0), s);
        let open = course_outline(SCREEN);
        let mask = carved(vec![open]);
        for p in [Vec2::ZERO, Vec2::new(530.0, 950.0), Vec2::new(-530.0, -950.0)] {
            assert!(mask.at(p) > 0.0, "{p}");
        }
        near(mask.at(Vec2::new(540.0, 0.0)), 0.0, 0.01);
    }
}
