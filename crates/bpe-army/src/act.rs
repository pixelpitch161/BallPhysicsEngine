//! What a fighter does (stage d): turn, move, strike or shoot. Every fighter acts on the battle as the squads'
//! thinking left it, and its deeds are written after every fighter has acted.

use crate::battle::{Battle, DT, slot, turn_towards};

/// What one fighter did this step.
pub(crate) struct Deed {
    pub x: f32,
    pub y: f32,
    pub facing: f32,
}

/// Fighter `i` (alive) acts.
pub(crate) fn act(b: &Battle, i: usize) -> Deed {
    let f = &b.fighters[i];
    let q = &b.squads[f.squad as usize];
    let k = f.kind.values();
    let (tx, ty) = slot(q, f.ox, f.oy);
    let facing = turn_towards(f.facing, q.facing, 4.0 * DT);
    let (x, y) = step_towards((f.x, f.y), (tx, ty), k.speed * 1.3 * DT);
    Deed { x, y, facing }
}

/// From `from` towards `to` by at most `most`.
fn step_towards(from: (f32, f32), to: (f32, f32), most: f32) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    if d > 0.01 {
        let s = d.min(most);
        (from.0 + dx / d * s, from.1 + dy / d * s)
    } else {
        from
    }
}
