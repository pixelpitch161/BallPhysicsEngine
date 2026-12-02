//! A fighter chooses its own enemy (stage d): near, in front of its file if its squad keeps its ranks, not already
//! set upon by others, and better still with its back turned. The sketch's `pick`.

use bpe_core::maths::Maths;

use crate::act::from_the_front;
use crate::battle::{Battle, Fighter};

/// How near an enemy must be for the fighter to look at it when it has nobody to fight.
const LOOK: f32 = 60.0;

/// Fighter `me`'s enemy within `sight` (lowest score: its distance, plus 5 for each fighter beyond one other already
/// on it, plus how far it stands to the side of the squad's facing times 0.8 times the squad's order; less 6 x
/// (1 - 0.7 x order) when it isn't facing `me`, and less 4 when it is already `me`'s enemy), and the nearest enemy
/// within 60 to look at. `on` counts how many fighters had each fighter as their enemy last step. Ties go to the
/// lower fighter number.
pub(crate) fn pick(b: &Battle, on: &[u16], me: &Fighter, sight: f32) -> (Option<u32>, Option<u32>) {
    let q = &b.squads[me.squad as usize];
    let o = q.order;
    let (sa, ca) = q.facing.det_sin_cos();
    let (mut best, mut best_score) = (None::<u32>, f32::MAX);
    let (mut look, mut look_d) = (None::<u32>, LOOK);
    for j in b.grids[me.side.other() as usize].near(me.x, me.y, sight.max(LOOK)) {
        let e = &b.fighters[j as usize];
        let (dx, dy) = (e.x - me.x, e.y - me.y);
        let d = (dx * dx + dy * dy).sqrt();
        if d < look_d || (d == look_d && look.is_some_and(|l| j < l)) {
            (look, look_d) = (Some(j), d);
        }
        if d > sight {
            continue;
        }
        let mine = me.foe == Some(j);
        let others = on[j as usize].saturating_sub(mine as u16);
        let mut score = d + 5.0 * others.saturating_sub(1) as f32 + o * (-sa * dx + ca * dy).abs() * 0.8;
        if !from_the_front(e.x, e.y, e.facing, me.x, me.y) {
            score -= 6.0 * (1.0 - o * 0.7);
        }
        if mine {
            score -= 4.0;
        }
        if score < best_score || (score == best_score && best.is_some_and(|k| j < k)) {
            (best, best_score) = (Some(j), score);
        }
    }
    (best, look)
}
