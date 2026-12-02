//! Bodies push apart, and the field's edge (stage f). Every push is worked out from where fighters stood when the
//! stage began, then all are added at once; a fighter's whole push in a step is at most its body's radius.

use bpe_core::maths::Maths;

use crate::Kind;
use crate::battle::{Battle, SquadState};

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
    let field = b.setup().field;
    for f in b.fighters.iter_mut().filter(|f| f.alive) {
        if b.squads[f.squad as usize].state == SquadState::Run {
            if f.x < -6.0 || f.x > field.0 + 6.0 || f.y < -6.0 || f.y > field.1 + 6.0 {
                f.alive = false;
            }
        } else {
            let body = f.kind.values().body;
            f.x = f.x.clamp(body, field.0 - body);
            f.y = f.y.clamp(body, field.1 - body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FIELD, Setup, Side, SquadSetup};

    /// A battle of one Blue and one Red spearman on a field `n` screens across and down, the Blue one running.
    fn runner_on(n: f32) -> Battle {
        let one = |side, x| SquadSetup { side, kind: Kind::Spearmen, x, y: 100.0, wide: 1, deep: 1 };
        let field = (FIELD.0 * n, FIELD.1 * n);
        let mut b = Battle::new(&Setup {
            squads: vec![one(Side::Blue, 50.0), one(Side::Red, 200.0)],
            field,
            ..Default::default()
        });
        b.squads[0].state = SquadState::Run;
        b
    }

    #[test]
    fn runners_are_gone_past_the_edge_of_their_field_and_others_kept_on_it() {
        // One screen: past 270 + 6 the runner is gone.
        let mut b = runner_on(1.0);
        b.fighters[0].x = 277.0;
        keep_on_the_field(&mut b);
        assert!(!b.fighters[0].alive);
        // Three screens: there it is still on the field, and only past 810 + 6 is it gone.
        let mut b = runner_on(3.0);
        b.fighters[0].x = 277.0;
        keep_on_the_field(&mut b);
        assert!(b.fighters[0].alive && b.fighters[0].x == 277.0);
        b.fighters[0].y = 1440.0 + 6.5;
        keep_on_the_field(&mut b);
        assert!(!b.fighters[0].alive);
        // A fighter not running is kept on the big field, not the first screen.
        let mut b = runner_on(3.0);
        b.fighters[1].x = 900.0;
        b.fighters[1].y = 700.0;
        keep_on_the_field(&mut b);
        let body = Kind::Spearmen.values().body;
        assert_eq!((b.fighters[1].x, b.fighters[1].y), (810.0 - body, 700.0));
    }
}
