//! The course's distances worked out again for sand (Sand S2). A carved course's field is its strokes
//! put together, each stroke's distance held within [`crate::modules::water::carve::BAND`] (48 px) and
//! smoothly merged, which is right only near a face: inside where two strokes overlap, an edge of one
//! lying in the other's open room says a wall is a few pixels away (a seam), and past the band every
//! place says 48 px. Water reads the field only near faces, but a grain feels it as far as it is big,
//! so a seam would be an invisible shelf and a rock 100 px across would feel walls everywhere.
//!
//! So the sand's field keeps the carving's distance only at the samples beside a face (where the sign
//! changes) and works every other one out again as the distance to the nearest point of a face, carried
//! from sample to sample in two passes (dead reckoning: each sample keeps the face point nearest it).

use bpe_water::SolidField;
use glam::Vec2;

/// `field` with every distance away from its faces made the true distance to the nearest face (open
/// above 0, solid at or below). A field with no face is returned as it is.
pub fn true_distances(field: &SolidField) -> SolidField {
    let l = field.layout;
    let (cols, rows) = (l.cols as usize, l.rows as usize);
    let d = &field.distance;
    let open = |i: usize| d[i] > 0.0;
    let at = |i: usize| Vec2::new((i % cols) as f32, (i / cols) as f32) * l.cell;
    // The face point nearest each sample beside a face: back along the field's slope by its distance.
    let mut face: Vec<Option<Vec2>> = vec![None; d.len()];
    let mut any = false;
    for y in 0..rows {
        for x in 0..cols {
            let i = y * cols + x;
            let beside = [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                nx >= 0 && ny >= 0 && (nx as usize) < cols && (ny as usize) < rows && {
                    let n = ny as usize * cols + nx as usize;
                    open(n) != open(i)
                }
            });
            if !beside {
                continue;
            }
            let v = |xx: usize, yy: usize| d[yy * cols + xx];
            let gx = v((x + 1).min(cols - 1), y) - v(x.saturating_sub(1), y);
            let gy = v(x, (y + 1).min(rows - 1)) - v(x, y.saturating_sub(1));
            let slope = Vec2::new(gx, gy);
            let normal = if slope.length_squared() > 0.0 { slope.normalize() } else { Vec2::ZERO };
            face[i] = Some(at(i) - normal * d[i]);
            any = true;
        }
    }
    if !any {
        return field.clone();
    }
    let mut best: Vec<f32> =
        face.iter().enumerate().map(|(i, f)| f.map_or(f32::INFINITY, |f| (at(i) - f).length())).collect();
    let forward = [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0)];
    let backward = forward.map(|(dx, dy)| (-dx, -dy));
    for (steps, rev) in [(forward, false), (backward, true)] {
        let order: Box<dyn Iterator<Item = usize>> =
            if rev { Box::new((0..d.len()).rev()) } else { Box::new(0..d.len()) };
        for i in order {
            let (x, y) = ((i % cols) as i64, (i / cols) as i64);
            for &(dx, dy) in &steps {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= cols as i64 || ny >= rows as i64 {
                    continue;
                }
                let Some(f) = face[ny as usize * cols + nx as usize] else { continue };
                let far = (at(i) - f).length();
                if far < best[i] {
                    best[i] = far;
                    face[i] = Some(f);
                }
            }
        }
    }
    let distance = d
        .iter()
        .zip(&best)
        .map(|(&raw, &b)| {
            if !b.is_finite() {
                raw
            } else {
                let b = b.min(SolidField::FAR);
                if raw > 0.0 { b.max(f32::MIN_POSITIVE) } else { -b }
            }
        })
        .collect();
    SolidField { distance, ..field.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::water::carve_shapes::box_stroke;
    use crate::modules::water::{CarveMask, SCREEN};
    use bpe_core::Strokes;

    fn carved(list: Vec<bpe_core::Stroke>, cell: f32) -> SolidField {
        CarveMask::build(SCREEN, &Strokes { list }).field(cell)
    }

    #[test]
    fn far_from_any_wall_the_distance_is_true() {
        let v = Vec2::new;
        let raw = carved(vec![box_stroke(v(-480.0, -1000.0), v(480.0, 900.0), 0.0, false)], 2.0);
        assert!(raw.at(v(0.0, 0.0)) <= 48.0, "the carving says no more than its band");
        let field = true_distances(&raw);
        assert_eq!(field.layout, raw.layout);
        let d = field.at(v(0.0, 0.0));
        assert!((d - 480.0).abs() < 1.0, "half the room's width from both walls: {d}");
        // Near a wall the carving's own distance is kept, near enough.
        for p in [v(470.0, 0.0), v(-476.0, 300.0), v(0.0, 897.0), v(200.0, 905.0)] {
            assert!((field.at(p) - raw.at(p)).abs() < 0.35, "{p}: {} against {}", field.at(p), raw.at(p));
        }
        assert!(field.at(v(0.0, 930.0)) < -25.0, "inside the floor: {}", field.at(v(0.0, 930.0)));
    }

    #[test]
    fn seams_of_overlapping_strokes_are_no_walls() {
        let v = Vec2::new;
        let raw = carved(
            vec![
                box_stroke(v(-300.0, -800.0), v(300.0, -200.0), 0.0, false),
                box_stroke(v(-300.0, -210.0), v(300.0, 500.0), 0.0, false),
            ],
            2.0,
        );
        assert!(raw.at(v(0.0, -205.0)) < 8.0, "each stroke says its edge is near: {}", raw.at(v(0.0, -205.0)));
        let field = true_distances(&raw);
        let d = field.at(v(0.0, -205.0));
        assert!((d - 300.0).abs() < 1.0, "the side walls are the nearest: {d}");
        assert_eq!(field.wetting, raw.wetting);
        assert_eq!(field.owner, raw.owner);
    }

    #[test]
    fn a_course_with_no_wall_keeps_its_field() {
        let open =
            SolidField::from_distance(bpe_water::Layout::cover(Vec2::splat(-50.0), Vec2::splat(50.0), 2.0), |_, _| {
                30.0
            });
        assert_eq!(true_distances(&open).distance, open.distance);
    }
}
