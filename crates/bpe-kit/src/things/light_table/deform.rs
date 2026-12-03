//! Outlines that move within themselves (Light mode part 4, plan decision 14): Ripple's travelling waves, Jiggle's
//! wobbling lobes and Breathe along a direction. The outline is cut into samples, each sample moved (Ripple and Jiggle
//! along the outward normal, Breathe by a stretch about the outline's middle), each moved sample's direction taken from
//! its neighbours a hair either side, and neighbouring samples joined by biarcs, so the normals turn smoothly and the
//! light bends without facets (spec section 2, Geometry). Moves along the normal fade to nothing at corners, so corners
//! stay closed and where they were.
//!
//! Works in the outline's own frame (metres, y up); the [`Deform`]s are in pixels of the screen (y down), as the
//! Moves card's settings are.

use bpe_core::maths::Maths;
use bpe_light::{Outline, Seg};
use glam::Vec2;

use super::PX_PER_M;
use super::biarc::{self, CORNER};
use super::motion::Deform;
use crate::modules::light_table::moves::RippleEdge;

/// The most samples one outline is cut into: keeps the light engine quick.
pub const MOST_SAMPLES: usize = 512;
/// Samples are at most this far apart (px), and at most an eighth of the shortest wave.
const SAMPLE_PX: f32 = 4.0;
/// How far either side of a sample its direction is read (a share of its segment).
const HAIR: f32 = 1e-3;

/// A segment's length (metres).
fn seg_len(seg: &Seg) -> f32 {
    match *seg {
        Seg::Line { a, b } => a.distance(b),
        Seg::Arc { radius, sweep, .. } => radius * sweep.abs(),
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// One loop of an outline: its segments' indices, where each starts along the loop, its length, whether it closes,
/// and where its corners are along it.
struct Run {
    segs: Vec<usize>,
    starts: Vec<f32>,
    length: f32,
    closed: bool,
    corners: Vec<f32>,
}

impl Run {
    /// How much a move along the normal shows at `s` along the loop: none at a corner, all of it `fade` away.
    fn window(&self, s: f32, fade_most: f32) -> f32 {
        if self.corners.is_empty() {
            return 1.0;
        }
        let (mut before, mut after) = (f32::NEG_INFINITY, f32::INFINITY);
        for &c in &self.corners {
            let cands: &[f32] = if self.closed { &[c - self.length, c, c + self.length] } else { &[c] };
            for &c in cands {
                if c <= s {
                    before = before.max(c);
                }
                if c >= s {
                    after = after.min(c);
                }
            }
        }
        let gap = after - before;
        let fade = (gap / 3.0).min(fade_most).max(1e-9);
        smooth((s - before).min(after - s) / fade)
    }
}

/// The wave length (px) a Ripple round the Whole outline really has on `outline`: `length` fitted so a whole number of
/// waves go round its first closed loop (the loop check's measure of a wave).
pub fn fitted_length(outline: &Outline, length: f32) -> f32 {
    let m = length.max(2.0) / PX_PER_M;
    runs(outline)
        .iter()
        .find(|r| r.closed && r.length > 0.0)
        .map_or(length, |r| r.length / (r.length / m).round().max(1.0) * PX_PER_M)
}

/// The loops of `outline`: a new one starts wherever a segment doesn't begin where the last one ended.
fn runs(outline: &Outline) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut last_end: Option<Vec2> = None;
    for (i, seg) in outline.segs.iter().enumerate() {
        let from = biarc::point_on(seg, 0.0);
        if last_end.is_none_or(|e| e.distance(from) > 1e-6) {
            out.push(Run {
                segs: Vec::new(),
                starts: Vec::new(),
                length: 0.0,
                closed: outline.closed,
                corners: Vec::new(),
            });
        }
        let run = out.last_mut().expect("a run was started");
        run.starts.push(run.length);
        run.segs.push(i);
        run.length += seg_len(seg);
        last_end = Some(biarc::point_on(seg, 1.0));
    }
    for run in &mut out {
        let n = run.segs.len();
        for k in 0..n {
            let seg = &outline.segs[run.segs[k]];
            let prev = if k > 0 {
                Some(&outline.segs[run.segs[k - 1]])
            } else if run.closed {
                Some(&outline.segs[run.segs[n - 1]])
            } else {
                None
            };
            let corner = match prev {
                Some(p) => biarc::direction_on(p, 1.0).angle_to(biarc::direction_on(seg, 0.0)).abs() > CORNER,
                None => true,
            };
            if corner {
                run.corners.push(run.starts[k]);
            }
        }
        if !run.closed {
            run.corners.push(run.length);
        }
    }
    out
}

/// `outline` changed by `deforms` (Ripple, Jiggle, Breathe along a direction), or as it is when there are none.
pub fn deform(outline: &Outline, deforms: &[Deform]) -> Outline {
    if deforms.is_empty() || outline.segs.is_empty() {
        return outline.clone();
    }
    let px = |v: f32| v / PX_PER_M;
    // The outline's middle (its box's), for Jiggle's angle and Breathe's stretch.
    let (mut lo, mut hi) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for seg in &outline.segs {
        for k in 0..=8 {
            let p = biarc::point_on(seg, k as f32 / 8.0);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
    }
    let middle = (lo + hi) / 2.0;
    // The shortest wave sets how finely it is cut.
    let mut shortest = f32::INFINITY;
    for d in deforms {
        match d {
            Deform::Ripple { waves, .. } => {
                for w in waves {
                    shortest = shortest.min(px(w.length));
                }
            }
            Deform::Jiggle { lobes, .. } => {
                let around = (hi - lo).length() * std::f32::consts::PI / 2.0;
                shortest = shortest.min(around / (*lobes as f32 + 1.0));
            }
            Deform::Stretch { .. } => {}
        }
    }
    let total: f32 = outline.segs.iter().map(seg_len).sum();
    let mut spacing = px(SAMPLE_PX).min(shortest / 8.0);
    if total / spacing > MOST_SAMPLES as f32 {
        spacing = total / MOST_SAMPLES as f32;
    }
    let fade_most = if shortest.is_finite() { shortest / 2.0 } else { f32::INFINITY };
    let runs = runs(outline);
    let mut segs = Vec::new();
    for run in &runs {
        // A whole number of each wave round a closed loop, so the join doesn't show.
        let fitted = |length: f32| -> f32 {
            if run.closed && run.length > 0.0 {
                run.length / (run.length / px(length)).round().max(1.0)
            } else {
                px(length)
            }
        };
        // How far the point at `s` along the loop, at `p` with outward normal `n`, moves out.
        let out_by = |p: Vec2, n: Vec2, s: f32| -> f32 {
            let mut d = 0.0;
            for def in deforms {
                match def {
                    Deform::Ripple { edge, waves } => {
                        let (weight, u) = match edge {
                            RippleEdge::WholeOutline => (1.0, s),
                            RippleEdge::Top => (facing(n, Vec2::Y), p.x),
                            RippleEdge::Bottom => (facing(n, -Vec2::Y), p.x),
                            RippleEdge::Left => (facing(n, -Vec2::X), -p.y),
                            RippleEdge::Right => (facing(n, Vec2::X), -p.y),
                        };
                        if weight <= 0.0 {
                            continue;
                        }
                        for w in waves {
                            let length =
                                if *edge == RippleEdge::WholeOutline { fitted(w.length) } else { px(w.length) };
                            let phase = (u - px(w.travelled)) / length * std::f32::consts::TAU;
                            d += weight * px(w.height) * phase.det_sin();
                        }
                    }
                    Deform::Jiggle { much, lobes, cycles } => {
                        let q = p - middle;
                        let theta = q.y.det_atan2(q.x);
                        let n = *lobes as f32;
                        let tau = std::f32::consts::TAU * cycles;
                        d += px(*much)
                            * ((n * theta).det_cos() * tau.det_sin()
                                + 0.5 * ((n + 1.0) * theta + 1.3).det_cos() * (1.5 * tau + 0.7).det_sin());
                    }
                    Deform::Stretch { .. } => {}
                }
            }
            d * run.window(s, fade_most)
        };
        // The stretches, one after another, about the middle (each along its direction; the screen's clockwise angle
        // is the outline's anticlockwise one turned back).
        let stretch = |p: Vec2| -> Vec2 {
            let mut p = p;
            for def in deforms {
                if let Deform::Stretch { direction, factor } = def {
                    let (s, c) = (-direction).det_sin_cos();
                    let axis = Vec2::new(c, s);
                    let q = p - middle;
                    let along = q.dot(axis);
                    p = middle + q + axis * along * (factor - 1.0);
                }
            }
            p
        };
        let moves_out = deforms.iter().any(|d| !matches!(d, Deform::Stretch { .. }));
        for (k, &i) in run.segs.iter().enumerate() {
            let seg = &outline.segs[i];
            let len = seg_len(seg);
            let start = run.starts[k];
            // Where the point `t` of the way along this segment goes.
            let moved = |t: f32| -> Vec2 {
                let p = biarc::point_on(seg, t);
                let d = biarc::direction_on(seg, t);
                let n = Vec2::new(d.y, -d.x);
                let by = if moves_out { out_by(p, n, start + t * len) } else { 0.0 };
                stretch(p + n * by)
            };
            let count = ((len / spacing).ceil() as usize).max(1);
            let ts: Vec<f32> = (0..=count).map(|j| j as f32 / count as f32).collect();
            let still = ts.iter().all(|&t| {
                let p = biarc::point_on(seg, t);
                moved(t).distance(p) < 1e-9
            });
            if still {
                segs.push(*seg);
                continue;
            }
            if let Seg::Line { a, b } = *seg
                && !moves_out
            {
                segs.push(Seg::Line { a: stretch(a), b: stretch(b) });
                continue;
            }
            let points: Vec<Vec2> = ts.iter().map(|&t| moved(t)).collect();
            let dirs: Vec<Vec2> = ts
                .iter()
                .map(|&t| {
                    let (a, b) = ((t - HAIR).max(0.0), (t + HAIR).min(1.0));
                    (moved(b) - moved(a)).normalize_or(biarc::direction_on(seg, t))
                })
                .collect();
            for j in 0..count {
                segs.extend(biarc::biarc(points[j], dirs[j], points[j + 1], dirs[j + 1]));
            }
        }
    }
    Outline { segs, closed: outline.closed }
}

/// How much an outward normal `n` faces `way`: all of it within 30°, none past 60°.
fn facing(n: Vec2, way: Vec2) -> f32 {
    smooth((n.dot(way) - 0.5) / (0.866 - 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::light_table::motion::Wave;

    /// Every segment starts where the one before it ended (within `reach` metres), round each loop.
    fn joined(o: &Outline, reach: f32) -> bool {
        o.segs.windows(2).all(|w| biarc::point_on(&w[0], 1.0).distance(biarc::point_on(&w[1], 0.0)) < reach)
    }

    fn points(o: &Outline) -> Vec<Vec2> {
        o.segs.iter().flat_map(|s| (0..=4).map(move |k| biarc::point_on(s, k as f32 / 4.0))).collect()
    }

    #[test]
    fn a_rippled_block_stays_closed_with_its_corners_in_place() {
        let block = Outline::rect(0.3, 0.1);
        let waves = vec![Wave { height: 10.0, length: 120.0, travelled: 0.0 }];
        let rippled = deform(&block, &[Deform::Ripple { edge: RippleEdge::Top, waves }]);
        assert!(rippled.closed && rippled.segs.len() > 4);
        assert!(joined(&rippled, 1e-5), "no gaps");
        let first = biarc::point_on(&rippled.segs[0], 0.0);
        let last = biarc::point_on(rippled.segs.last().unwrap(), 1.0);
        assert!(first.distance(last) < 1e-5, "closed round");
        // The corners stay where they were.
        let pts = points(&rippled);
        for corner in [Vec2::new(-0.15, -0.05), Vec2::new(0.15, -0.05), Vec2::new(0.15, 0.05), Vec2::new(-0.15, 0.05)] {
            assert!(pts.iter().any(|p| p.distance(corner) < 1e-5), "{corner}");
        }
        // The top moves up and down by about the height; the bottom doesn't move.
        let top = pts.iter().filter(|p| p.y > 0.03).map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        assert!((top - (0.05 + 10.0 / PX_PER_M)).abs() < 1.5 / PX_PER_M, "crest at {}", top * PX_PER_M);
        let mut bottom = pts.iter().filter(|p| p.y < 0.0 && p.x.abs() < 0.15 - 1e-4);
        assert!(bottom.clone().count() > 0 && bottom.all(|p| (p.y + 0.05).abs() < 1e-6), "the bottom stays flat");
    }

    #[test]
    fn a_rippled_ball_is_smooth_all_round() {
        let ball = Outline::circle(0.1);
        let waves = vec![Wave { height: 6.0, length: 100.0, travelled: 37.0 }];
        let rippled = deform(&ball, &[Deform::Ripple { edge: RippleEdge::WholeOutline, waves }]);
        assert!(joined(&rippled, 1e-5));
        // Neighbouring pieces meet on one tangent: the light finds no facets.
        let n = rippled.segs.len();
        for i in 0..n {
            let (a, b) = (&rippled.segs[i], &rippled.segs[(i + 1) % n]);
            let turn = biarc::direction_on(a, 1.0).angle_to(biarc::direction_on(b, 0.0)).abs();
            assert!(turn < 0.02, "a kink of {turn} rad at {i}");
        }
    }

    #[test]
    fn jiggle_and_breathe_keep_a_shape_closed() {
        let ball = Outline::circle(0.1);
        let jiggled = deform(&ball, &[Deform::Jiggle { much: 12.0, lobes: 3, cycles: 0.25 }]);
        assert!(joined(&jiggled, 1e-5) && jiggled.closed);
        let r: Vec<f32> = points(&jiggled).iter().map(|p| p.length()).collect();
        let (lo, hi) = r.iter().fold((f32::INFINITY, 0.0f32), |(l, h), &x| (l.min(x), h.max(x)));
        assert!(hi - lo > 10.0 / PX_PER_M, "it wobbles: {lo} to {hi}");
        // Breathing along across (0°) to twice as wide: a block's width doubles and its height stays.
        let block = Outline::rect(0.2, 0.1);
        let wide = deform(&block, &[Deform::Stretch { direction: 0.0, factor: 2.0 }]);
        assert_eq!(wide.segs.len(), 4, "a block's sides stay lines");
        let pts = points(&wide);
        let xs = pts.iter().map(|p| p.x).fold(0.0f32, |m, x| m.max(x.abs()));
        let ys = pts.iter().map(|p| p.y).fold(0.0f32, |m, y| m.max(y.abs()));
        assert!((xs - 0.2).abs() < 1e-5 && (ys - 0.05).abs() < 1e-5, "{xs} {ys}");
        // Upright (90° on the screen) fattens it top to bottom instead.
        let tall = deform(&block, &[Deform::Stretch { direction: std::f32::consts::FRAC_PI_2, factor: 2.0 }]);
        let ys = points(&tall).iter().map(|p| p.y).fold(0.0f32, |m, y| m.max(y.abs()));
        assert!((ys - 0.1).abs() < 1e-5, "{ys}");
    }

    #[test]
    fn no_moves_leave_the_outline_as_it_is() {
        let prism = Outline::regular(3, 0.1, 0.0);
        assert_eq!(deform(&prism, &[]), prism);
        // Waves on the top edge of a prism standing on its side reach no side that faces up.
        let waves = vec![Wave { height: 5.0, length: 50.0, travelled: 0.0 }];
        let block = Outline::rect(0.2, 0.1);
        let bottom = deform(&block, &[Deform::Ripple { edge: RippleEdge::Bottom, waves }]);
        assert!(bottom.segs.len() > 4 && joined(&bottom, 1e-5));
    }
}
