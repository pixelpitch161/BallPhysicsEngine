//! Bodies push apart, and the field's edge (stage f). Every push is worked out from where fighters stood when the
//! stage began, then all are added at once; a fighter's whole push in a step is at most its body's radius.

use bpe_core::maths::Maths;

use crate::battle::{Battle, SquadState};
use crate::{FIELD, Kind};

/// The biggest body (a rider's): how far to look for a body that touches.
const BIGGEST_BODY: f32 = 3.1;
/// Bodies closer than this are at the same place.
const SAME_PLACE: f32 = 0.001;

/// How far each fighter is pushed (zero for the fallen). Needs the grids of where fighters stand now.
pub(crate) fn pushes(b: &Battle) -> Vec<(f32, f32)> {
    b.fighters
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if !f.alive {
                return (0.0, 0.0);
            }
            let body = f.kind.values().body;
            let (mut px, mut py) = (0.0f32, 0.0f32);
            for grid in &b.grids {
                for j in grid.near(f.x, f.y, body + BIGGEST_BODY) {
                    let j = j as usize;
                    if j == i {
                        continue;
                    }
                    let o = &b.fighters[j];
                    let least = body + o.kind.values().body;
                    let (dx, dy) = (f.x - o.x, f.y - o.y);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d >= least {
                        continue;
                    }
                    // A rider shoves a foot soldier four times as hard as the foot soldier shoves back.
                    let share = match (f.kind == Kind::Riders, o.kind == Kind::Riders) {
                        (false, true) => 0.8,
                        (true, false) => 0.2,
                        _ => 0.5,
                    };
                    let push = (least - d) * share * 0.6;
                    let (ux, uy) = if d > SAME_PLACE {
                        (dx / d, dy / d)
                    } else {
                        // At the same place: apart along a way that comes from the lower fighter number.
                        let lower = i.min(j);
                        let (sin, cos) = (2.399963 * lower as f32).det_sin_cos();
                        if i == lower { (cos, sin) } else { (-cos, -sin) }
                    };
                    px += ux * push;
                    py += uy * push;
                }
            }
            // However many bodies press on it, a fighter is pushed at most its own body's radius in a step, so a
            // pile-up spreads out over a few steps instead of flinging fighters across the field.
            let total = (px * px + py * py).sqrt();
            if total > body { (px / total * body, py / total * body) } else { (px, py) }
        })
        .collect()
}

/// After the push: fighters stay on the field, except runners, who are gone once 6 beyond an edge.
pub(crate) fn keep_on_the_field(b: &mut Battle) {
    for f in b.fighters.iter_mut().filter(|f| f.alive) {
        if b.squads[f.squad as usize].state == SquadState::Run {
            if f.x < -6.0 || f.x > FIELD.0 + 6.0 || f.y < -6.0 || f.y > FIELD.1 + 6.0 {
                f.alive = false;
            }
        } else {
            let body = f.kind.values().body;
            f.x = f.x.clamp(body, FIELD.0 - body);
            f.y = f.y.clamp(body, FIELD.1 - body);
        }
    }
}
