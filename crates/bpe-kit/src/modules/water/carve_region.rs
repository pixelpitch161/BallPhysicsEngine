//! Regions of a carved course (water fixes R2): the open room or the rock joined to a point (the Carve
//! tool's Fill area), and every face of the course after a blur (Smooth all), each as rings round it.
//!
//! A region is the mask's samples of one kind joined side by side (4-connected), the course's edge
//! counting as rock. Its rings are walked with marching squares on the samples, each crossing put where
//! the distance crosses 0 along the side between a sample of the region and one outside it; a cell with
//! two diagonal corners of the region keeps them apart. Rings come out in the same order on every run.

use std::collections::HashMap;

use bpe_core::Strokes;
use bpe_core::maths::Maths;
use glam::Vec2;

use super::carve::{BAND, CarveMask, STEP};
use super::carve_shapes::rings_stroke;

/// How far (world pixels) a simplified ring may stray from the walked one.
pub const TOLERANCE: f32 = 0.3;
/// Smooth all's least and most blur, and its first (world pixels).
pub const SMOOTH_BY: (f32, f32, f32) = (1.0, 48.0, 8.0);

/// The open room or the rock joined to a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Open room (else rock).
    pub open: bool,
    /// The outline of what it joins once it is the other kind: itself and everything of the other kind
    /// touching it (for rock, the rooms round it; for a room, the rock round it and its islands), world
    /// pixels. An outline runs one way round and a hole's the other, as every ring walked here does (what
    /// is inside always on the same side).
    pub joined: Vec<Vec<Vec2>>,
}

impl Region {
    /// The stroke that turns the region into the other kind: dig rock, fill open room. It is the whole
    /// of what the region joins, so where its faces were the distance is the joined area's own (no
    /// seam is left where the old face was), and the faces it keeps stay where they are.
    pub fn flipped(&self) -> bpe_core::Stroke {
        rings_stroke(&self.joined, 0.0, self.open)
    }
}

impl CarveMask {
    /// What [`CarveMask::at`] gives at each sample, row by row (the course's edge in: the samples along
    /// it are on its face).
    fn sample_values(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.open.len());
        for y in 0..self.rows {
            for x in 0..self.cols {
                out.push(self.at(self.lo + Vec2::new(x as f32, y as f32) * STEP));
            }
        }
        out
    }

    /// The open room or the rock joined to world point `p` (the sample nearest it, on the course).
    pub fn region_at(&self, p: Vec2) -> Option<Region> {
        let (open, member, v) = self.members_at(p)?;
        // What it joins: the other kind's samples joined to it (each of its neighbours is), signed for
        // that kind, with its own samples deep inside.
        let other: Vec<f32> = v.iter().zip(&member).map(|(d, m)| if *m { BAND } else { -*d }).collect();
        let mut joined = member.clone();
        let mut stack: Vec<(u32, u32)> = (0..self.rows)
            .flat_map(|y| (0..self.cols).map(move |x| (x, y)))
            .filter(|(x, y)| member[(y * self.cols + x) as usize])
            .collect();
        while let Some((x, y)) = stack.pop() {
            let mut visit = |x: u32, y: u32| {
                let i = (y * self.cols + x) as usize;
                // (Rock is 0 or below, open room above 0.)
                let of_the_other_kind = if open { other[i] >= 0.0 } else { other[i] > 0.0 };
                if !joined[i] && of_the_other_kind {
                    joined[i] = true;
                    stack.push((x, y));
                }
            };
            if x > 0 {
                visit(x - 1, y);
            }
            if x + 1 < self.cols {
                visit(x + 1, y);
            }
            if y > 0 {
                visit(x, y - 1);
            }
            if y + 1 < self.rows {
                visit(x, y + 1);
            }
        }
        let joined = self.contours(&joined, &other);
        Some(Region { open, joined })
    }

    /// The region's own outline and its holes' (for tests: only what it joins is carved).
    #[cfg(test)]
    fn own_rings(&self, p: Vec2) -> Vec<Vec<Vec2>> {
        let (_, member, v) = self.members_at(p).unwrap();
        self.contours(&member, &v)
    }

    /// Whether the sample nearest `p` is open, the samples of its kind joined to it, and every sample's
    /// distance signed so that kind is 0 or above.
    fn members_at(&self, p: Vec2) -> Option<(bool, Vec<bool>, Vec<f32>)> {
        if !p.is_finite() {
            return None;
        }
        let values = self.sample_values();
        let g = ((p - self.lo) / STEP).round();
        let (x, y) = (g.x.clamp(0.0, self.cols as f32 - 1.0) as u32, g.y.clamp(0.0, self.rows as f32 - 1.0) as u32);
        let open = values[(y * self.cols + x) as usize] > 0.0;
        // Signed so the region's own samples are 0 or above and the rest below.
        let v: Vec<f32> = values.iter().map(|d| if open { *d } else { -*d }).collect();
        let kind = |i: usize| if open { v[i] > 0.0 } else { v[i] >= 0.0 };
        let mut member = vec![false; v.len()];
        let mut stack = vec![(x, y)];
        member[(y * self.cols + x) as usize] = true;
        while let Some((x, y)) = stack.pop() {
            let mut visit = |x: u32, y: u32| {
                let i = (y * self.cols + x) as usize;
                if !member[i] && kind(i) {
                    member[i] = true;
                    stack.push((x, y));
                }
            };
            if x > 0 {
                visit(x - 1, y);
            }
            if x + 1 < self.cols {
                visit(x + 1, y);
            }
            if y > 0 {
                visit(x, y - 1);
            }
            if y + 1 < self.rows {
                visit(x, y + 1);
            }
        }
        Some((open, member, v))
    }

    /// What the outline `ring` encloses (the nonzero rule: where it loops over itself too), as rings that
    /// cross neither themselves nor each other, walked on the samples of a course of `size`: a lasso or
    /// polygon that crosses itself, whose own edges would leave faces inside what it digs.
    pub fn untangled(size: Vec2, ring: &[Vec2]) -> Vec<Vec<Vec2>> {
        let mut shape = CarveMask::rock(size);
        shape.apply(&super::carve_shapes::outline_stroke(ring, 0.0, false));
        // (A sample on one of its edges inside what it encloses is open by 0: counted in, or the edge
        // would cut a crack into the ring.)
        let member: Vec<bool> = shape.open.iter().map(|d| *d >= 0.0).collect();
        shape.contours(&member, &shape.open)
    }

    /// Every face of the course blurred by `by` world pixels (a Gaussian's spread, kept to
    /// [`SMOOTH_BY`]), as one closed dig over solid rock: Smooth all. No strokes when nothing is open.
    pub fn smoothed(&self, by: f32) -> Strokes {
        let by = if by.is_finite() { by.clamp(SMOOTH_BY.0, SMOOTH_BY.1) } else { SMOOTH_BY.2 };
        let v = self.blurred(&self.sample_values(), by / STEP);
        let member: Vec<bool> = v.iter().map(|d| *d > 0.0).collect();
        let rings = self.contours(&member, &v);
        if rings.is_empty() {
            return Strokes::default();
        }
        Strokes { list: vec![rings_stroke(&rings, 0.0, false)] }
    }

    /// `values` blurred along the rows and then the columns by a Gaussian of spread `sigma` samples; past
    /// the course a value carries on away from it as a distance would (`BAND` deep at most).
    fn blurred(&self, values: &[f32], sigma: f32) -> Vec<f32> {
        let reach = (3.0 * sigma).ceil().max(1.0) as i64;
        let weights: Vec<f32> =
            (-reach..=reach).map(|k| (-((k * k) as f32) / (2.0 * sigma * sigma)).det_exp()).collect();
        let total: f32 = weights.iter().sum();
        let (cols, rows) = (self.cols as i64, self.rows as i64);
        let pass = |from: &[f32], along_rows: bool| -> Vec<f32> {
            let mut out = vec![0.0; from.len()];
            for y in 0..rows {
                for x in 0..cols {
                    let mut sum = 0.0;
                    for (j, w) in weights.iter().enumerate() {
                        let k = j as i64 - reach;
                        let (sx, sy) = if along_rows { (x + k, y) } else { (x, y + k) };
                        let (cx, cy) = (sx.clamp(0, cols - 1), sy.clamp(0, rows - 1));
                        let past = (sx - cx).abs() + (sy - cy).abs();
                        let d = from[(cy * cols + cx) as usize] - past as f32 * STEP;
                        sum += w * d.max(-BAND);
                    }
                    out[(y * cols + x) as usize] = sum / total;
                }
            }
            out
        };
        pass(&pass(values, true), false)
    }

    /// The rings round the samples marked in `member` (the rest, and everything past the course, being
    /// outside), each crossing where `v` (0 or above on members, below 0 off them) crosses 0, simplified
    /// to within [`TOLERANCE`]. Rings of under three points are left out.
    fn contours(&self, member: &[bool], v: &[f32]) -> Vec<Vec<Vec2>> {
        let (cols, rows) = (self.cols as i64, self.rows as i64);
        let inside = |x: i64, y: i64| x >= 0 && y >= 0 && x < cols && y < rows && member[(y * cols + x) as usize];
        let value = |x: i64, y: i64| {
            if x >= 0 && y >= 0 && x < cols && y < rows { v[(y * cols + x) as usize] } else { -STEP }
        };
        // A side between two samples: across from (x, y) to the right, or down.
        let key = |x: i64, y: i64, down: bool| (((y + 1) as u64) << 33) | (((x + 1) as u64) << 1) | u64::from(down);
        let crossing = |k: u64| {
            let down = k & 1 == 1;
            let (x, y) = (((k >> 1) & 0xffff_ffff) as i64 - 1, (k >> 33) as i64 - 1);
            let (bx, by) = if down { (x, y + 1) } else { (x + 1, y) };
            let ((ax, ay), (bx, by)) = if inside(x, y) { ((x, y), (bx, by)) } else { ((bx, by), (x, y)) };
            let (va, vb) = (value(ax, ay), value(bx, by));
            let t = if va - vb > 0.0 { (va / (va - vb)).clamp(0.0, 1.0) } else { 0.0 };
            let pa = self.lo + Vec2::new(ax as f32, ay as f32) * STEP;
            let pb = self.lo + Vec2::new(bx as f32, by as f32) * STEP;
            pa + (pb - pa) * t
        };
        // Each cell's boundary pieces, from the side where it comes in to the side where it goes out,
        // going round the cell's corners clockwise (top left, top right, bottom right, bottom left): a
        // run of member corners comes in on the side before it and goes out on the side after it.
        let mut next: HashMap<u64, u64> = HashMap::new();
        let mut starts: Vec<u64> = Vec::new();
        for y in -1..rows {
            for x in -1..cols {
                let corners = [inside(x, y), inside(x + 1, y), inside(x + 1, y + 1), inside(x, y + 1)];
                if corners.iter().all(|c| *c) || corners.iter().all(|c| !*c) {
                    continue;
                }
                // Side k runs from corner k to corner k + 1.
                let sides = [key(x, y, false), key(x + 1, y, true), key(x, y + 1, false), key(x, y, true)];
                for k in 0..4 {
                    // A run starts at corner k: it comes in on side k - 1 and goes out on the first
                    // side after it whose next corner is outside.
                    if corners[k] && !corners[(k + 3) % 4] {
                        let mut j = k;
                        while corners[(j + 1) % 4] {
                            j = (j + 1) % 4;
                        }
                        let (from, to) = (sides[(k + 3) % 4], sides[j]);
                        next.insert(from, to);
                        starts.push(from);
                    }
                }
            }
        }
        let mut rings = Vec::new();
        let mut done: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for start in starts {
            if done.contains(&start) {
                continue;
            }
            let mut ring = Vec::new();
            let mut at = start;
            while done.insert(at) {
                ring.push(crossing(at));
                match next.get(&at) {
                    Some(n) => at = *n,
                    None => break,
                }
            }
            let ring = simplify(&ring, TOLERANCE);
            if ring.len() >= 3 {
                rings.push(ring);
            }
        }
        rings
    }
}

/// A closed ring with the points that stray less than `tolerance` from the line their neighbours left
/// would make taken away (Douglas and Peucker's), and points in a row closer than a hundredth of a pixel
/// merged.
pub fn simplify(ring: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    let mut ring: Vec<Vec2> = ring.to_vec();
    ring.dedup_by(|a, b| a.distance(*b) < 0.01);
    if ring.len() > 1 && ring[0].distance(ring[ring.len() - 1]) < 0.01 {
        ring.pop();
    }
    if ring.len() <= 3 {
        return ring;
    }
    // Split at the point furthest from the first, then keep what each half needs.
    let far =
        (1..ring.len()).max_by(|a, b| ring[*a].distance(ring[0]).total_cmp(&ring[*b].distance(ring[0]))).unwrap_or(1);
    let mut keep = vec![false; ring.len()];
    keep[0] = true;
    keep[far] = true;
    let mut spans = vec![(0, far), (far, ring.len())];
    while let Some((a, b)) = spans.pop() {
        if b <= a + 1 {
            continue;
        }
        let (pa, pb) = (ring[a], ring[b % ring.len()]);
        let mut worst = (0.0, a);
        for (i, p) in ring.iter().enumerate().take(b).skip(a + 1) {
            let d = line_distance(pa, pb, *p);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tolerance {
            keep[worst.1] = true;
            spans.push((a, worst.1));
            spans.push((worst.1, b));
        }
    }
    ring.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

/// How far `p` is from the segment `a` to `b`.
fn line_distance(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let ab = b - a;
    let len = ab.length_squared();
    let t = if len > 0.0 { ((p - a).dot(ab) / len).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod tests {
    use super::super::carve_shapes::{box_stroke, course_outline, oval_stroke};
    use super::*;
    use crate::modules::water::SCREEN;
    use bpe_core::Stroke;

    fn carved(list: Vec<Stroke>) -> CarveMask {
        CarveMask::build(SCREEN, &Strokes { list })
    }

    fn with(mask: &CarveMask, stroke: Stroke) -> CarveMask {
        let mut m = mask.clone();
        m.apply(&stroke);
        m
    }

    fn near(got: f32, want: f32, by: f32) {
        assert!((got - want).abs() <= by, "{got} is not within {by} of {want}");
    }

    /// A round ring dug with a brush: rock inside it, rock outside it.
    fn ring_of_brush() -> CarveMask {
        let points: Vec<[f32; 2]> = (0..=64)
            .map(|i| {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / 64.0).det_sin_cos();
                [200.0 * cos, 200.0 * sin]
            })
            .collect();
        carved(vec![Stroke { points, size: 12.0, strength: 1.0, ..Default::default() }])
    }

    #[test]
    fn the_rock_inside_a_dug_ring_is_its_own_region_and_digging_it_opens_it() {
        let mask = ring_of_brush();
        let island = mask.region_at(Vec2::ZERO).unwrap();
        assert!(!island.open);
        let rings = mask.own_rings(Vec2::ZERO);
        assert_eq!(rings.len(), 1, "one outline, no holes");
        // Its outline is on the ring's inner face, about 188 px out.
        for p in &rings[0] {
            near(p.length(), 188.0, 1.5);
        }
        let dug = with(&mask, island.flipped());
        for p in [Vec2::ZERO, Vec2::new(150.0, 0.0), Vec2::new(0.0, -186.0), Vec2::new(-200.0, 0.0)] {
            assert!(dug.at(p) > 0.0, "{p} {}", dug.at(p));
        }
        // No seam where the island's face was: the distance there is the whole disc's (24 px to its
        // outer face), not a dip.
        near(dug.at(Vec2::new(188.0, 0.0)), 24.0, 1.0);
        near(dug.at(Vec2::new(0.0, -170.0)), 42.0, 1.0);
        // Only what the ring held: outside it stays rock, and the outer face is where it was.
        near(dug.at(Vec2::new(212.0, 0.0)), mask.at(Vec2::new(212.0, 0.0)), 0.3);
        assert!(dug.at(Vec2::new(260.0, 0.0)) < 0.0);
        // The same as one dig of the whole disc, away from its face.
        let disc = carved(vec![oval_stroke(Vec2::splat(-212.0), Vec2::splat(212.0), false)]);
        for p in [Vec2::new(0.0, 205.0), Vec2::new(140.0, 140.0), Vec2::new(0.0, 225.0), Vec2::new(160.0, 160.0)] {
            assert_eq!(dug.at(p) > 0.0, disc.at(p) > 0.0, "{p}");
        }
    }

    #[test]
    fn filling_an_open_room_puts_it_all_back() {
        let mask = carved(vec![box_stroke(Vec2::new(-300.0, -200.0), Vec2::new(300.0, 400.0), 30.0, false)]);
        let room = mask.region_at(Vec2::new(10.0, 10.0)).unwrap();
        assert!(room.open);
        assert_eq!(mask.own_rings(Vec2::new(10.0, 10.0)).len(), 1);
        let filled = with(&mask, room.flipped());
        assert!(!filled.any_open(), "no sample is open");
        assert!(filled.open.iter().all(|d| *d < -0.5), "no hairline where the face was");
    }

    #[test]
    fn a_room_round_an_island_with_a_chamber_fills_alone() {
        // A room, a pillar left in it, and a chamber dug in the pillar.
        let room = box_stroke(Vec2::splat(-400.0), Vec2::splat(400.0), 0.0, false);
        let pillar = Stroke { erase: true, ..box_stroke(Vec2::splat(-150.0), Vec2::splat(150.0), 0.0, false) };
        let chamber = box_stroke(Vec2::splat(-60.0), Vec2::splat(60.0), 0.0, false);
        let mask = carved(vec![room, pillar, chamber]);
        let around = mask.region_at(Vec2::new(300.0, 0.0)).unwrap();
        assert!(around.open);
        let rings = mask.own_rings(Vec2::new(300.0, 0.0));
        assert_eq!(rings.len(), 2, "the room's outline and the pillar's");
        // They run opposite ways round, so the pillar is a hole.
        let turn = |r: &Vec<Vec2>| (0..r.len()).map(|i| r[i].perp_dot(r[(i + 1) % r.len()])).sum::<f32>().signum();
        assert_eq!(turn(&rings[0]), -turn(&rings[1]));
        let filled = with(&mask, around.flipped());
        assert!(filled.at(Vec2::new(300.0, 0.0)) < 0.0 && filled.at(Vec2::new(-200.0, -300.0)) < 0.0);
        assert!(filled.at(Vec2::ZERO) > 0.0, "the chamber stays open");
        near(filled.at(Vec2::new(50.0, 0.0)), mask.at(Vec2::new(50.0, 0.0)), 0.3);
        // Where the pillar's face was is deep in rock now, not a seam.
        assert!(filled.at(Vec2::new(150.0, 0.0)) < -40.0, "{}", filled.at(Vec2::new(150.0, 0.0)));
        // Digging the pillar back out joins the room and the chamber into one room, with no seam.
        let pillar = mask.region_at(Vec2::new(100.0, 0.0)).unwrap();
        assert!(!pillar.open);
        let dug = with(&mask, pillar.flipped());
        for p in [Vec2::ZERO, Vec2::new(60.0, 0.0), Vec2::new(150.0, 0.0), Vec2::new(0.0, -150.0)] {
            assert!(dug.at(p) > 40.0, "{p} {}", dug.at(p));
        }
        // Its rings stay on the faces.
        for p in rings.iter().flatten() {
            assert!(mask.at(*p).abs() < 0.5, "{p} {}", mask.at(*p));
        }
    }

    #[test]
    fn the_rock_that_reaches_the_edge_digs_open_round_the_rooms() {
        let room = box_stroke(Vec2::splat(-100.0), Vec2::splat(100.0), 0.0, false);
        let mask = carved(vec![room]);
        let rock = mask.region_at(Vec2::new(400.0, 800.0)).unwrap();
        assert!(!rock.open);
        assert_eq!(mask.own_rings(Vec2::new(400.0, 800.0)).len(), 2, "the course's edge and the room");
        let dug = with(&mask, rock.flipped());
        for p in [Vec2::new(400.0, 800.0), Vec2::ZERO, Vec2::new(536.0, 0.0), Vec2::new(-530.0, -950.0)] {
            assert!(dug.at(p) > 0.0, "{p}");
        }
        // An all-rock course's one region is the whole course.
        let rock = CarveMask::rock(SCREEN).region_at(Vec2::ZERO).unwrap();
        assert!(!rock.open && CarveMask::rock(SCREEN).own_rings(Vec2::ZERO).len() == 1);
        assert!(with(&CarveMask::rock(SCREEN), rock.flipped()).at(Vec2::ZERO) > 0.0);
    }

    #[test]
    fn regions_come_out_the_same_every_time() {
        let mask = ring_of_brush();
        assert_eq!(mask.region_at(Vec2::ZERO), mask.region_at(Vec2::ZERO));
        assert_eq!(mask.smoothed(8.0), mask.smoothed(8.0));
    }

    #[test]
    fn smooth_all_rounds_corners_keeps_faces_and_openings() {
        let room = box_stroke(Vec2::new(-300.0, -400.0), Vec2::new(300.0, 400.0), 0.0, false);
        // An opening 24 px high out of the room's right side.
        let slot = box_stroke(Vec2::new(290.0, -12.0), Vec2::new(480.0, 12.0), 0.0, false);
        let mask = carved(vec![room, slot]);
        let smooth = CarveMask::build(SCREEN, &mask.smoothed(8.0));
        assert_eq!(mask.smoothed(8.0).list.len(), 1);
        assert!(mask.smoothed(8.0).list[0].closed);
        // A straight face stays put.
        for p in [Vec2::new(0.0, 400.0), Vec2::new(-300.0, 100.0), Vec2::new(0.0, -400.0)] {
            near(smooth.at(p), 0.0, 0.5);
        }
        // The corner is rounded: its tip is rock now.
        let tip = Vec2::new(298.0, 398.0);
        assert!(mask.at(tip) > 0.0 && smooth.at(tip) < -1.0, "{} {}", mask.at(tip), smooth.at(tip));
        // The opening is still open along its length.
        for x in [320.0, 400.0, 450.0] {
            assert!(smooth.at(Vec2::new(x, 0.0)) > 2.0, "{x} {}", smooth.at(Vec2::new(x, 0.0)));
        }
        // Nothing carved: nothing to smooth.
        assert!(CarveMask::rock(SCREEN).smoothed(8.0).list.is_empty());
        // A course open to its edge keeps its edge as its face.
        let open = carved(vec![course_outline(SCREEN)]);
        let smooth = CarveMask::build(SCREEN, &open.smoothed(8.0));
        for p in [Vec2::ZERO, Vec2::new(500.0, 0.0), Vec2::new(0.0, 930.0)] {
            assert!(smooth.at(p) > 0.0, "{p}");
        }
    }

    #[test]
    fn simplify_keeps_corners_and_drops_points_on_a_line() {
        let mut ring = Vec::new();
        for i in 0..10 {
            ring.push(Vec2::new(i as f32 * 10.0, 0.0));
        }
        for i in 0..10 {
            ring.push(Vec2::new(100.0, i as f32 * 10.0));
        }
        for i in 0..10 {
            ring.push(Vec2::new(100.0 - i as f32 * 10.0, 100.0));
        }
        for i in 0..10 {
            ring.push(Vec2::new(0.0, 100.0 - i as f32 * 10.0));
        }
        let s = simplify(&ring, TOLERANCE);
        assert_eq!(s.len(), 4, "{s:?}");
        for c in [Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::splat(100.0), Vec2::new(0.0, 100.0)] {
            assert!(s.contains(&c), "{c}");
        }
    }
}
