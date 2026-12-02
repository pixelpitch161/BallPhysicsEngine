//! The narrowest neck sand must pass (Sand S2, decision 9): a draft's bigger grains must never choke
//! an opening the true sand runs through, so the draft's factor is capped where a neck is fewer than
//! [`GRAINS_ACROSS`] draft grains wide.
//!
//! The neck is found on the course's solid field sampled every [`NECK_CELL`] pixels: from each place
//! sand comes in (a spout, a fill's middle), the widest way to every open place (its **bottleneck**,
//! the least clearance along the way), moving never against gravity. A neck is where the way went
//! from wide to narrow and is wide again after: a place whose clearance and the widest clearance before
//! its bottleneck are both clearly more than the bottleneck. A spout by a wall is no neck (the way
//! was never wide before), nor is the floor (the way never gets wide again).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use bpe_water::SolidField;
use glam::Vec2;

/// Pixels between the samples the neck is looked for on.
pub const NECK_CELL: f32 = 4.0;
/// The fewest draft grains across a neck: fewer, and grains can arch over it and jam.
pub const GRAINS_ACROSS: f32 = 6.0;
/// The most a draft's grains are bigger than the true ones.
pub const MOST_FACTOR: u32 = 4;

/// One open sample on the widest-way search's heap, widest first.
struct Open {
    bottleneck: f32,
    at: usize,
}

impl PartialEq for Open {
    fn eq(&self, o: &Open) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Open) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Open) -> Ordering {
        self.bottleneck.total_cmp(&o.bottleneck).then_with(|| o.at.cmp(&self.at))
    }
}

/// The width (pixels) of the narrowest neck the sand from `sources` must pass under gravity `down`
/// (any length; nothing: it may go every way), or `None` when it passes none.
pub fn narrowest_neck(field: &SolidField, sources: &[Vec2], down: Vec2) -> Option<f32> {
    let l = field.layout;
    let size = Vec2::new((l.cols - 1) as f32, (l.rows - 1) as f32) * l.cell;
    let (cols, rows) = ((size.x / NECK_CELL).floor() as usize + 1, (size.y / NECK_CELL).floor() as usize + 1);
    let at = |i: usize| l.origin + Vec2::new((i % cols) as f32, (i / cols) as f32) * NECK_CELL;
    let clear = clearance(&(0..cols * rows).map(|i| field.at(at(i))).collect::<Vec<f32>>(), cols, rows);
    let down = if down.length_squared() > 0.0 && down.is_finite() { down.normalize() } else { Vec2::ZERO };
    // The widest bottleneck to each sample, the widest clearance on the way before that bottleneck,
    // and the widest on the whole way there.
    let mut bottleneck = vec![f32::NEG_INFINITY; clear.len()];
    let mut before = vec![0.0f32; clear.len()];
    let mut widest = vec![0.0f32; clear.len()];
    let mut seen = vec![false; clear.len()];
    let mut heap = BinaryHeap::new();
    for s in sources {
        let g = ((*s - l.origin) / NECK_CELL).round();
        if !(g.x >= 0.0 && g.y >= 0.0 && (g.x as usize) < cols && (g.y as usize) < rows) {
            continue;
        }
        let i = g.y as usize * cols + g.x as usize;
        if clear[i] > 0.0 && bottleneck[i] < f32::INFINITY {
            bottleneck[i] = f32::INFINITY;
            before[i] = clear[i];
            widest[i] = clear[i];
            heap.push(Open { bottleneck: f32::INFINITY, at: i });
        }
    }
    let mut neck: Option<f32> = None;
    while let Some(Open { bottleneck: b, at: i }) = heap.pop() {
        if seen[i] || b < bottleneck[i] {
            continue;
        }
        seen[i] = true;
        if b.is_finite() && clear[i] > b + NECK_CELL && before[i] > b + NECK_CELL {
            neck = Some(neck.map_or(2.0 * b, |n| n.min(2.0 * b)));
        }
        let (x, y) = ((i % cols) as i64, (i / cols) as i64);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let step = Vec2::new(dx as f32, dy as f32);
            if step.dot(down) < -1e-4 {
                continue;
            }
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= cols as i64 || ny >= rows as i64 {
                continue;
            }
            let n = ny as usize * cols + nx as usize;
            if seen[n] || clear[n] <= 0.0 {
                continue;
            }
            let nb = b.min(clear[n]);
            if nb > bottleneck[n] {
                bottleneck[n] = nb;
                // A narrower bottleneck: everything so far is before it.
                before[n] = if clear[n] < b { widest[i] } else { before[i] };
                widest[n] = widest[i].max(clear[n]);
                heap.push(Open { bottleneck: nb, at: n });
            }
        }
    }
    neck
}

/// Each sample's clearance: its distance to the nearest solid, worked out again from the solids' edges
/// (a two-pass chamfer from the samples near them). A carved course's field is a carving's strokes put
/// together, which says too little inside where strokes overlap (an edge of one stroke lying in another's
/// open room isn't a wall); only near a wall is it right.
fn clearance(field: &[f32], cols: usize, rows: usize) -> Vec<f32> {
    let near = 1.5 * NECK_CELL;
    let mut d: Vec<f32> = field
        .iter()
        .map(|&f| {
            if f <= 0.0 || f.is_nan() {
                0.0
            } else if f < near {
                f
            } else {
                f32::INFINITY
            }
        })
        .collect();
    let diagonal = NECK_CELL * std::f32::consts::SQRT_2;
    let forward = [(-1i64, 0i64, NECK_CELL), (-1, -1, diagonal), (0, -1, NECK_CELL), (1, -1, diagonal)];
    let mut pass = |order: &mut dyn Iterator<Item = usize>, steps: &[(i64, i64, f32)]| {
        for i in order {
            if d[i] == 0.0 {
                continue;
            }
            let (x, y) = ((i % cols) as i64, (i / cols) as i64);
            for &(dx, dy, w) in steps {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < cols && (ny as usize) < rows {
                    let n = ny as usize * cols + nx as usize;
                    d[i] = d[i].min(d[n] + w);
                }
            }
        }
    };
    pass(&mut (0..cols * rows), &forward);
    let backward = forward.map(|(dx, dy, w)| (-dx, -dy, w));
    pass(&mut (0..cols * rows).rev(), &backward);
    // (Open samples with no solid anywhere keep the field's own word.)
    d.iter().zip(field).map(|(&c, &f)| if c.is_finite() { c } else { f }).collect()
}

/// The most a draft's grains may be bigger than the true ones when the narrowest neck is `neck`
/// pixels wide and the largest Sand's grains `largest` pixels: [`GRAINS_ACROSS`] draft grains must fit
/// across it. 1 to [`MOST_FACTOR`]; no neck: no cap.
pub fn most_factor(neck: Option<f32>, largest: f32) -> u32 {
    match neck {
        Some(n) if n.is_finite() && largest > 0.0 => {
            let f = (n / (GRAINS_ACROSS * largest)).floor();
            if f >= MOST_FACTOR as f32 { MOST_FACTOR } else { (f.max(1.0)) as u32 }
        }
        _ => MOST_FACTOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::water::carve_shapes::box_stroke;
    use crate::modules::water::{CarveMask, SCREEN};
    use bpe_core::Strokes;

    /// Two 400 x 500 rooms joined by a neck `neck` px wide and 60 px tall, carved out of rock.
    fn hourglass(neck: f32) -> SolidField {
        let v = Vec2::new;
        let h = neck / 2.0;
        let list = vec![
            box_stroke(v(-200.0, -600.0), v(200.0, -100.0), 0.0, false),
            box_stroke(v(-h, -110.0), v(h, -30.0), 0.0, false),
            box_stroke(v(-200.0, -40.0), v(200.0, 460.0), 0.0, false),
        ];
        CarveMask::build(SCREEN, &Strokes { list }).field(2.0)
    }

    #[test]
    fn the_neck_caps_the_draft_factor() {
        let field = hourglass(40.0);
        let down = Vec2::Y;
        let neck = narrowest_neck(&field, &[Vec2::new(0.0, -400.0)], down).expect("the hourglass's neck");
        assert!((neck - 40.0).abs() <= 8.0, "the neck is 40 px wide, found {neck}");
        assert_eq!(narrowest_neck(&field, &[Vec2::new(0.0, 200.0)], down), None, "poured below the neck");
        let wide = CarveMask::build(
            SCREEN,
            &Strokes { list: vec![box_stroke(Vec2::new(-480.0, -1000.0), Vec2::new(480.0, 900.0), 0.0, false)] },
        )
        .field(2.0);
        assert_eq!(narrowest_neck(&wide, &[Vec2::new(0.0, -700.0)], down), None, "an open box has no neck");
        assert_eq!(narrowest_neck(&wide, &[Vec2::new(-470.0, -700.0)], down), None, "a spout by a wall is not a neck");
        assert_eq!(narrowest_neck(&field, &[Vec2::new(0.0, -400.0)], -down), None, "sand never climbs to it");
        assert_eq!(most_factor(Some(40.0), 3.0), 2);
        assert_eq!(most_factor(Some(10.0), 3.0), 1);
        assert_eq!(most_factor(None, 3.0), 4);
        assert_eq!(most_factor(Some(1000.0), 1.0), 4);
        assert_eq!(most_factor(Some(f32::NAN), 3.0), 4);
    }

    #[test]
    fn overlapping_strokes_make_no_neck() {
        let v = Vec2::new;
        // Two rooms carved one over the other, overlapping by 10 px: one open room, though each stroke
        // alone says its edge is 5 px away all along the seam.
        let list = vec![
            box_stroke(v(-300.0, -800.0), v(300.0, -200.0), 0.0, false),
            box_stroke(v(-300.0, -210.0), v(300.0, 500.0), 0.0, false),
        ];
        let field = CarveMask::build(SCREEN, &Strokes { list }).field(2.0);
        assert_eq!(narrowest_neck(&field, &[Vec2::new(0.0, -500.0)], Vec2::Y), None);
    }

    #[test]
    fn a_source_in_rock_finds_no_neck() {
        let field = hourglass(40.0);
        assert_eq!(narrowest_neck(&field, &[Vec2::new(400.0, 0.0)], Vec2::Y), None);
        assert_eq!(narrowest_neck(&field, &[], Vec2::Y), None);
    }
}
