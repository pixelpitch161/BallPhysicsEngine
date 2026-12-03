//! A Shape card's outline in metres (plan decision 17): every form in the piece's own frame, y up, its middle at 0.
//! Curves are exact arcs: circles and lens faces as themselves, ovals, parabolas, pen curves and letters cut into
//! biarcs (`biarc`), so their normals turn smoothly.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bpe_core::maths::Maths;
use bpe_core::scene_fonts::SceneFont;
use bpe_light::{Outline, Seg};
use glam::Vec2;

use super::{PX_PER_M, biarc};
use crate::modules::light_table::{PieceForm, ShapeCard};

/// The smallest size an outline is given, in metres, so a size of 0 typed in a file can't make a piece with no extent.
pub const LEAST_SIZE: f32 = 1e-5;
/// Steps a Fresnel lens's face is cut into on each side of its middle.
pub const FRESNEL_ZONES: usize = 5;
/// Points an oval's outline is fitted through (biarcs between them).
const OVAL_POINTS: usize = 32;
/// Points a parabola is fitted through.
const PARABOLA_POINTS: usize = 16;
/// An inner face or hole is at most this share of the outer size.
const MOST_INNER: f32 = 0.95;

fn m(px: f32) -> f32 {
    (px / PX_PER_M).max(LEAST_SIZE)
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn line(a: Vec2, b: Vec2) -> Seg {
    Seg::Line { a, b }
}

fn closed(segs: Vec<Seg>) -> Outline {
    Outline { segs, closed: true }
}

fn open(segs: Vec<Seg>) -> Outline {
    Outline { segs, closed: false }
}

/// A Shape card's outline in metres in the piece's own frame; `None` when it draws nothing (a pen shape with too few
/// points, a letter the font has no outline for).
pub fn outline_of(shape: &ShapeCard, fonts: &BTreeMap<String, SceneFont>) -> Option<Outline> {
    let outline = unflipped(shape, fonts)?;
    Some(if shape.flip { flipped(&outline) } else { outline })
}

/// `outline` mirrored across its own across-line (y to -y), its segments run backwards so a closed one still runs
/// anticlockwise (Mirror copy, part 4).
pub fn flipped(outline: &Outline) -> Outline {
    let segs = outline
        .segs
        .iter()
        .rev()
        .map(|seg| match *seg {
            Seg::Line { a, b } => Seg::Line { a: v(b.x, -b.y), b: v(a.x, -a.y) },
            Seg::Arc { centre, radius, start, sweep } => {
                Seg::Arc { centre: v(centre.x, -centre.y), radius, start: -(start + sweep), sweep }
            }
        })
        .collect();
    Outline { segs, closed: outline.closed }
}

/// [`outline_of`] before the Flipped switch.
fn unflipped(shape: &ShapeCard, fonts: &BTreeMap<String, SceneFont>) -> Option<Outline> {
    let size = m(shape.size);
    Some(match shape.form {
        PieceForm::Prism => prism(size, shape.angle.clamp(1.0, 178.0).to_radians()),
        PieceForm::RightPrism => {
            let c = size / 3.0;
            Outline::polygon(&[v(-c, -c), v(2.0 * c, -c), v(-c, 2.0 * c)])
        }
        PieceForm::Block => Outline::rect(m(shape.width), m(shape.height)),
        PieceForm::Ball => Outline::circle(size / 2.0),
        PieceForm::HalfBall => {
            let r = size / 2.0;
            closed(vec![
                line(v(-r, -r / 2.0), v(r, -r / 2.0)),
                Seg::Arc { centre: v(0.0, -r / 2.0), radius: r, start: 0.0, sweep: PI },
            ])
        }
        PieceForm::Lens => Outline::biconvex(size, m(shape.thickness).min(0.9 * size)),
        PieceForm::FlatLens => flat_lens(size, m(shape.thickness)),
        PieceForm::ConcaveLens => concave_lens(size, m(shape.thickness)),
        PieceForm::Meniscus => meniscus(size, m(shape.thickness)),
        PieceForm::Rod => rod(m(shape.width), m(shape.height)),
        PieceForm::BentRod => bent_rod(size, m(shape.thickness), shape.bend.clamp(1.0, 350.0).to_radians()),
        PieceForm::Gem => gem(size),
        PieceForm::Ring => {
            let r = size / 2.0;
            let inner = (r - m(shape.thickness)).clamp(r * 0.05, r * MOST_INNER);
            closed(vec![
                Seg::Arc { centre: Vec2::ZERO, radius: r, start: 0.0, sweep: TAU },
                Seg::Arc { centre: Vec2::ZERO, radius: inner, start: 0.0, sweep: -TAU },
            ])
        }
        PieceForm::Line => Outline::line(v(-size / 2.0, 0.0), v(size / 2.0, 0.0)),
        PieceForm::CurvedLine => curved_line(size, shape.bend.clamp(1.0, 350.0).to_radians()),
        PieceForm::Parabola => parabola(size, m(shape.depth)),
        PieceForm::Oval => oval(m(shape.width) / 2.0, m(shape.height) / 2.0),
        PieceForm::Drum => Outline::regular(shape.sides.clamp(3, 24) as usize, size / 2.0, FRAC_PI_2),
        PieceForm::Slit => {
            let half = size / 2.0;
            let gap = (m(shape.gap) / 2.0).min(half * 0.9);
            open(vec![line(v(0.0, -half), v(0.0, -gap)), line(v(0.0, gap), v(0.0, half))])
        }
        PieceForm::Blades => {
            let half = shape.bend.clamp(1.0, 179.0).to_radians() / 2.0;
            let (s, c) = half.det_sin_cos();
            let apex = v(size * c / 2.0, 0.0);
            open(vec![line(apex - v(size * c, size * s), apex), line(apex, apex - v(size * c, -size * s))])
        }
        PieceForm::FresnelLens => fresnel(size, m(shape.thickness)),
        PieceForm::Pen => pen(shape)?,
        PieceForm::Letter => letter(shape, fonts)?,
    })
}

/// A triangle with a corner of `apex` radians at the top and two sides `side` long from it, its middle (where its
/// medians meet) at 0.
fn prism(side: f32, apex: f32) -> Outline {
    let (s, c) = (apex / 2.0).det_sin_cos();
    let (half, h) = (side * s, side * c);
    Outline::polygon(&[v(0.0, 2.0 * h / 3.0), v(-half, -h / 3.0), v(half, -h / 3.0)])
}

/// Flat on the left, one curved face on the right reaching `thick` out at the middle (at most half the height).
fn flat_lens(height: f32, thick: f32) -> Outline {
    let hh = height / 2.0;
    let t = thick.min(hh * MOST_INNER);
    let r = (hh * hh + t * t) / (2.0 * t);
    let half = (hh / r).min(1.0).det_asin();
    closed(vec![
        Seg::Arc { centre: v(t / 2.0 - r, 0.0), radius: r, start: -half, sweep: 2.0 * half },
        line(v(-t / 2.0, hh), v(-t / 2.0, -hh)),
    ])
}

/// Two inward-curved faces, `thick` apart at the middle and thicker at the edges.
fn concave_lens(height: f32, thick: f32) -> Outline {
    let hh = height / 2.0;
    let r = 0.75 * height;
    let half = (hh / r).det_asin();
    let sag = r - (r * r - hh * hh).sqrt();
    let t = thick / 2.0;
    let e = t + sag;
    closed(vec![
        line(v(-e, -hh), v(e, -hh)),
        Seg::Arc { centre: v(t + r, 0.0), radius: r, start: PI + half, sweep: -2.0 * half },
        line(v(e, hh), v(-e, hh)),
        Seg::Arc { centre: v(-t - r, 0.0), radius: r, start: half, sweep: -2.0 * half },
    ])
}

/// Both faces curved to the right (a spectacle lens): the right face more strongly, `thick` apart at the middle.
fn meniscus(height: f32, thick: f32) -> Outline {
    let hh = height / 2.0;
    let (r1, r2) = (0.8 * height, 1.4 * height);
    let (h1, h2) = ((hh / r1).det_asin(), (hh / r2).det_asin());
    let sag1 = r1 - (r1 * r1 - hh * hh).sqrt();
    let sag2 = r2 - (r2 * r2 - hh * hh).sqrt();
    // The edge keeps a little thickness.
    let t = thick.max(sag1 - sag2 + 0.02 * height);
    let (right, left) = (t / 2.0, -t / 2.0);
    // Centred between its leftmost (the left face's edges) and rightmost (the right face's middle) points.
    let dx = -0.5 * (right + left - sag2);
    closed(vec![
        Seg::Arc { centre: v(right - r1 + dx, 0.0), radius: r1, start: -h1, sweep: 2.0 * h1 },
        line(v(right - sag1 + dx, hh), v(left - sag2 + dx, hh)),
        Seg::Arc { centre: v(left - r2 + dx, 0.0), radius: r2, start: h2, sweep: -2.0 * h2 },
        line(v(left - sag2 + dx, -hh), v(right - sag1 + dx, -hh)),
    ])
}

/// A bar `length` long and `thick` thick with round ends.
fn rod(length: f32, thick: f32) -> Outline {
    let r = thick / 2.0;
    let a = (length / 2.0 - r).max(0.0);
    if a <= 0.0 {
        return Outline::circle(length.max(thick) / 2.0);
    }
    closed(vec![
        Seg::Arc { centre: v(a, 0.0), radius: r, start: -FRAC_PI_2, sweep: PI },
        line(v(a, r), v(-a, r)),
        Seg::Arc { centre: v(-a, 0.0), radius: r, start: FRAC_PI_2, sweep: PI },
        line(v(-a, -r), v(a, -r)),
    ])
}

/// A rod `thick` thick bent through `bend` radians round a middle line `size` across, curving over the top.
fn bent_rod(size: f32, thick: f32, bend: f32) -> Outline {
    let r = size / 2.0;
    let half_t = (thick / 2.0).min(r * MOST_INNER);
    let (outer, inner) = (r + half_t, r - half_t);
    let first = FRAC_PI_2 - bend / 2.0;
    let low = if bend <= PI { r * (bend / 2.0).det_cos() } else { -r };
    let centre = v(0.0, -(r + low) / 2.0);
    let at = |radius: f32, a: f32| {
        let (s, c) = a.det_sin_cos();
        centre + v(c, s) * radius
    };
    let last = first + bend;
    closed(vec![
        Seg::Arc { centre, radius: outer, start: first, sweep: bend },
        line(at(outer, last), at(inner, last)),
        Seg::Arc { centre, radius: inner, start: last, sweep: -bend },
        line(at(inner, first), at(outer, first)),
    ])
}

/// A round brilliant's side, `width` across its girdle.
fn gem(width: f32) -> Outline {
    let (crown, pavilion) = (0.16 * width, 0.43 * width);
    let dy = (pavilion - crown) / 2.0;
    Outline::polygon(&[
        v(0.0, -pavilion + dy),
        v(width / 2.0, dy),
        v(0.28 * width, crown + dy),
        v(-0.28 * width, crown + dy),
        v(-width / 2.0, dy),
    ])
}

/// An open arc with a chord `chord` long turning through `bend` radians, its hollow facing left.
fn curved_line(chord: f32, bend: f32) -> Outline {
    let half = bend / 2.0;
    let r = chord / 2.0 / half.det_sin().max(1e-6);
    let cx = -(r + r * half.det_cos()) / 2.0;
    open(vec![Seg::Arc { centre: v(cx, 0.0), radius: r, start: -half, sweep: bend }])
}

/// An open parabolic dish `across` wide and `depth` deep, its hollow facing left: parallel light from the left meets
/// at its focus.
fn parabola(across: f32, depth: f32) -> Outline {
    let hh = across / 2.0;
    let k = depth / (hh * hh);
    let n = PARABOLA_POINTS;
    let points: Vec<Vec2> = (0..=n)
        .map(|i| {
            let y = -hh + across * i as f32 / n as f32;
            v(depth / 2.0 - k * y * y, y)
        })
        .collect();
    let tangents: Vec<Vec2> = points.iter().map(|p| v(-2.0 * k * p.y, 1.0).normalize()).collect();
    open(biarc::through(&points, &tangents, false))
}

/// An ellipse of half-widths `a` (across) and `b` (up).
fn oval(a: f32, b: f32) -> Outline {
    let n = OVAL_POINTS;
    let angle = |i: usize| i as f32 / n as f32 * TAU;
    let points: Vec<Vec2> = (0..n)
        .map(|i| {
            let (s, c) = angle(i).det_sin_cos();
            v(a * c, b * s)
        })
        .collect();
    let tangents: Vec<Vec2> = (0..n)
        .map(|i| {
            let (s, c) = angle(i).det_sin_cos();
            v(-a * s, b * c).normalize()
        })
        .collect();
    closed(biarc::through(&points, &tangents, true))
}

/// A flat lens with its curved face cut into steps that fall back to a thin plate: `height` tall, the plate `thick`.
fn fresnel(height: f32, thick: f32) -> Outline {
    let hh = height / 2.0;
    let r = 0.75 * height;
    let n = FRESNEL_ZONES;
    let zone = hh / n as f32;
    let y = |k: usize| zone * k as f32;
    let reach = |y: f32| (r * r - y * y).max(0.0).sqrt();
    let base = thick / 2.0;
    // Zone k's face: an arc of radius r whose outer edge (at y(k + 1)) sits on the plate.
    let centre = |k: usize| base - reach(y(k + 1));
    let x_at = |k: usize, at: f32| centre(k) + reach(at);
    let ang = |at: f32| (at / r).det_asin();
    let dx = -(x_at(0, 0.0) - base) / 2.0;
    let p = |x: f32, at: f32| v(x + dx, at);
    let mut segs = vec![line(p(-base, -hh), p(base, -hh))];
    for k in (1..n).rev() {
        segs.push(Seg::Arc {
            centre: p(centre(k), 0.0),
            radius: r,
            start: ang(-y(k + 1)),
            sweep: ang(y(k + 1)) - ang(y(k)),
        });
        segs.push(line(p(x_at(k, y(k)), -y(k)), p(base, -y(k))));
    }
    segs.push(Seg::Arc { centre: p(centre(0), 0.0), radius: r, start: -ang(y(1)), sweep: 2.0 * ang(y(1)) });
    for k in 1..n {
        segs.push(line(p(base, y(k)), p(x_at(k, y(k)), y(k))));
        segs.push(Seg::Arc {
            centre: p(centre(k), 0.0),
            radius: r,
            start: ang(y(k)),
            sweep: ang(y(k + 1)) - ang(y(k)),
        });
    }
    segs.push(line(p(base, hh), p(-base, hh)));
    segs.push(line(p(-base, hh), p(-base, -hh)));
    closed(segs)
}

/// The pen's points in metres, y up.
pub fn pen_points(shape: &ShapeCard) -> Vec<Vec2> {
    shape.points.iter().filter(|p| p[0].is_finite() && p[1].is_finite()).map(|p| v(p[0], -p[1]) / PX_PER_M).collect()
}

/// A drawn shape: straight sides between its points, or a smooth curve through them (each point's tangent along its
/// neighbours, as a Catmull-Rom curve's).
fn pen(shape: &ShapeCard) -> Option<Outline> {
    let mut points = pen_points(shape);
    points.dedup_by(|a, b| a.distance(*b) < LEAST_SIZE);
    let is_closed = shape.closed;
    if is_closed && points.len() > 1 && points[0].distance(points[points.len() - 1]) < LEAST_SIZE {
        points.pop();
    }
    if points.len() < if is_closed { 3 } else { 2 } {
        return None;
    }
    let n = points.len();
    let segs = if shape.curved {
        let tangents: Vec<Vec2> = (0..n)
            .map(|i| {
                let prev = if i > 0 {
                    points[i - 1]
                } else if is_closed {
                    points[n - 1]
                } else {
                    points[i]
                };
                let next = if i + 1 < n {
                    points[i + 1]
                } else if is_closed {
                    points[0]
                } else {
                    points[i]
                };
                (next - prev).normalize_or(Vec2::X)
            })
            .collect();
        biarc::through(&points, &tangents, is_closed)
    } else {
        let sides = if is_closed { n } else { n - 1 };
        (0..sides).map(|i| line(points[i], points[(i + 1) % n])).collect()
    };
    Some(Outline { segs, closed: is_closed })
}

/// One letter in its font, `size` px tall for a capital, its outline's middle at 0: each contour a smooth loop of
/// biarcs (holes work by the engine's crossing count).
fn letter(shape: &ShapeCard, fonts: &BTreeMap<String, SceneFont>) -> Option<Outline> {
    let ch = shape.letter.chars().find(|c| !c.is_whitespace())?;
    let font = crate::text::find(fonts, &shape.font, 400.0);
    let text = ch.to_string();
    let spec = crate::text::LayoutSpec {
        words: &text,
        size: shape.size.max(1.0),
        weight: 400.0,
        slant: 0.0,
        letter_spacing: 0.0,
        line_spacing: 1.0,
        align: crate::text::Align::Centre,
        wrap: 0.0,
        case: crate::text::Case::AsTyped,
    };
    let laid = crate::text::layout(font.font(), &spec);
    let l = laid.letters.first()?;
    // The letter's bounds in the block, and its points from its pen position: centred on the bounds' middle.
    let middle = (l.min + l.max) / 2.0 - l.origin;
    let segs: Vec<Seg> = l
        .contours
        .iter()
        .filter(|c| c.len() >= 3)
        .flat_map(|c| {
            let pts: Vec<Vec2> = c.iter().map(|p| v(p.x - middle.x, middle.y - p.y) / PX_PER_M).collect();
            biarc::smooth_polyline(&pts, true)
        })
        .collect();
    (!segs.is_empty()).then(|| closed(segs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::light_table::PieceForm;
    use bpe_core::Choice;

    /// An outline's points, arcs at 64 a turn.
    fn points(o: &Outline) -> Vec<Vec<Vec2>> {
        let mut loops = vec![Vec::new()];
        for s in &o.segs {
            let steps = match *s {
                Seg::Line { .. } => 1,
                Seg::Arc { sweep, .. } => (sweep.abs() / TAU * 64.0).ceil().max(2.0) as usize,
            };
            let start = biarc::point_on(s, 0.0);
            let cur = loops.last_mut().unwrap();
            if cur.last().is_some_and(|p: &Vec2| p.distance(start) > 1e-5) {
                loops.push(Vec::new());
            }
            let cur = loops.last_mut().unwrap();
            for k in 0..steps {
                cur.push(biarc::point_on(s, k as f32 / steps as f32));
            }
            cur.push(biarc::point_on(s, 1.0));
        }
        loops
    }

    fn crossings(loops: &[Vec<Vec2>], q: Vec2) -> usize {
        loops
            .iter()
            .flat_map(|l| (0..l.len().saturating_sub(1)).map(move |i| (l[i], l[i + 1])))
            .filter(|(a, b)| bpe_core::shape_path::crosses(*a, *b, q))
            .count()
    }

    fn every_form() -> Vec<ShapeCard> {
        PieceForm::NAMES
            .iter()
            .map(|n| {
                let form = <PieceForm as Choice>::from_name(n).unwrap();
                let mut s = ShapeCard { form, ..Default::default() };
                if form == PieceForm::Pen {
                    s.points = vec![[-100.0, 50.0], [100.0, 60.0], [0.0, -120.0]];
                    s.curved = true;
                }
                s
            })
            .collect()
    }

    #[test]
    fn every_closed_form_closes_has_area_and_holds_its_middle() {
        let fonts = BTreeMap::new();
        for shape in every_form() {
            let o = outline_of(&shape, &fonts).unwrap_or_else(|| panic!("{:?} drew nothing", shape.form));
            assert_eq!(o.closed, shape.form.closed(shape.closed), "{:?}", shape.form);
            let loops = points(&o);
            let (lo, hi) = loops.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let middle = (lo + hi) / 2.0;
            assert!(middle.length() < 0.25 * (hi - lo).max_element(), "{:?} is centred at {middle}", shape.form);
            assert!((hi - lo).max_element() > 0.02, "{:?} is too small: {lo} {hi}", shape.form);
            if !o.closed {
                continue;
            }
            for l in &loops {
                assert!(l[0].distance(l[l.len() - 1]) < 1e-4, "{:?}: a loop doesn't close", shape.form);
            }
            // Holds its own middle, 0 (the ring and the bent rod hold a point of their band, a letter of its stroke).
            let inside = match shape.form {
                PieceForm::Ring => v(0.0, (shape.size - shape.thickness / 2.0) / 2.0 / PX_PER_M),
                PieceForm::BentRod => (lo + hi) / 2.0 + v(0.0, (hi.y - lo.y) * 0.45),
                PieceForm::Letter => {
                    // A's left leg, a little up from the bottom.
                    let p = loops[0].iter().fold(Vec2::MAX, |a, p| a.min(*p));
                    let near = loops[0].iter().copied().filter(|q| q.y < p.y + 0.002).fold(Vec2::MAX, Vec2::min);
                    near + v(0.003, 0.001)
                }
                // (Just off the middle, so the count never meets a corner exactly.)
                _ => v(1.3e-5, 1.7e-5),
            };
            assert_eq!(crossings(&loops, inside) % 2, 1, "{:?} doesn't hold {inside}", shape.form);
            assert_eq!(crossings(&loops, hi + Vec2::ONE) % 2, 0, "{:?}", shape.form);
        }
    }

    #[test]
    fn sizes_are_the_cards() {
        let fonts = BTreeMap::new();
        let bounds = |s: &ShapeCard| {
            let o = outline_of(s, &fonts).unwrap();
            let pts: Vec<Vec2> = points(&o).into_iter().flatten().collect();
            let (lo, hi) = pts.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            (hi - lo) * PX_PER_M
        };
        let near = |a: Vec2, b: Vec2| a.distance(b) < 0.5;
        let card =
            |form| ShapeCard { form, size: 192.0, width: 400.0, height: 100.0, thickness: 40.0, ..Default::default() };
        assert!(near(bounds(&card(PieceForm::Ball)), v(192.0, 192.0)));
        assert!(near(bounds(&card(PieceForm::Rod)), v(400.0, 100.0)));
        assert!(near(bounds(&card(PieceForm::Oval)), v(400.0, 100.0)));
        assert!(near(bounds(&card(PieceForm::HalfBall)), v(192.0, 96.0)));
        assert!(near(bounds(&card(PieceForm::Ring)), v(192.0, 192.0)));
        assert!(near(bounds(&card(PieceForm::FlatLens)), v(40.0, 192.0)));
        assert!((bounds(&card(PieceForm::Slit)).y - 192.0).abs() < 0.5);
        let right = bounds(&card(PieceForm::RightPrism));
        assert!(near(right, v(192.0, 192.0)), "{right}");
        let equal = bounds(&ShapeCard { angle: 60.0, ..card(PieceForm::Prism) });
        assert!(near(equal, v(192.0, 192.0 * 3f32.sqrt() / 2.0)), "{equal}");
        let parabola = bounds(&ShapeCard { depth: 50.0, ..card(PieceForm::Parabola) });
        assert!(near(parabola, v(50.0, 192.0)), "{parabola}");
        let drum = bounds(&ShapeCard { sides: 4, ..card(PieceForm::Drum) });
        assert!(near(drum, v(192.0, 192.0)), "a square drum stands on a corner: {drum}");
    }

    #[test]
    fn a_parabola_brings_parallel_light_to_its_focus() {
        // y = depth/2 - k y^2 opens left; its focus sits 1/(4k) inside the vertex.
        let (across, depth) = (0.2, 0.05);
        let k = depth / (across / 2.0 * across / 2.0);
        let o = parabola(across, depth);
        let focus = v(depth / 2.0 - 1.0 / (4.0 * k), 0.0);
        for s in &o.segs {
            for t in [0.25, 0.5, 0.75] {
                let p = biarc::point_on(s, t);
                let d = biarc::direction_on(s, t);
                // A ray from the left meeting here turns towards the focus.
                let n = d.perp().normalize();
                let r = Vec2::X - 2.0 * Vec2::X.dot(n) * n;
                let to_focus = (focus - p).normalize();
                if p.y.abs() > 1e-3 {
                    assert!(r.dot(to_focus) > 0.9995, "at {p}: {r} vs {to_focus}");
                }
            }
        }
    }

    #[test]
    fn a_pen_shape_needs_enough_points() {
        let fonts = BTreeMap::new();
        let pen =
            |points: Vec<[f32; 2]>, closed| ShapeCard { form: PieceForm::Pen, points, closed, ..Default::default() };
        assert!(outline_of(&pen(vec![[0.0, 0.0], [10.0, 0.0]], true), &fonts).is_none());
        let open = outline_of(&pen(vec![[0.0, 0.0], [10.0, 0.0]], false), &fonts).unwrap();
        assert!(!open.closed && open.segs.len() == 1);
        assert!(outline_of(&pen(vec![[0.0, 0.0]], false), &fonts).is_none());
        // Screen points are y down: a point 100 px up the screen is 100 px up the table.
        let up = outline_of(&pen(vec![[0.0, 0.0], [0.0, -100.0]], false), &fonts).unwrap();
        assert_eq!(up.segs[0], line(Vec2::ZERO, v(0.0, 100.0 / PX_PER_M)));
    }

    #[test]
    fn a_space_makes_no_letter() {
        let fonts = BTreeMap::new();
        let space = ShapeCard { form: PieceForm::Letter, letter: " ".into(), ..Default::default() };
        assert!(outline_of(&space, &fonts).is_none());
        let o = outline_of(&ShapeCard { form: PieceForm::Letter, letter: "O".into(), ..Default::default() }, &fonts)
            .unwrap();
        assert!(points(&o).len() >= 2, "an O has a hole");
    }
}
