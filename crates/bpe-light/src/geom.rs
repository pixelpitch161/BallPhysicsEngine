//! Outlines on the processor, in double precision: posing a thing at a moment inside the shutter, where a path meets
//! a segment, and whether a point is inside a closed outline. The card's program has the same in single precision
//! (`trace/geom.wgsl`).

use crate::scene::{Motion, Outline, Pose, Seg};

pub type V2 = [f64; 2];

/// Hits nearer than this along a path are ignored (metres): the path has just left that surface.
pub const EPS_MIN: f64 = 1e-6;
/// Hits within this of the nearest are one event (metres): touching surfaces.
pub const EPS_SAME: f64 = 2e-6;
/// How far past a surface the medium is looked up (metres).
/// How far past a wall a path may sit and still be in the room (it has just met the wall; rounding put it there).
pub const WALL_SLACK: f64 = 1e-5;
pub const EPS_QUERY: f64 = 4e-6;
/// The direction a crossing count is taken in: slanted so it never runs exactly through a corner of a drawn shape.
pub const QUERY_DIR: V2 = [0.937_906_7, 0.346_890_4];

pub fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: V2, k: f64) -> V2 {
    [a[0] * k, a[1] * k]
}
pub fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len(a: V2) -> f64 {
    dot(a, a).sqrt()
}
pub fn norm(a: V2) -> V2 {
    let l = len(a);
    if l > 0.0 { mul(a, 1.0 / l) } else { [1.0, 0.0] }
}
pub fn rot(a: V2, angle: f64) -> V2 {
    let (s, c) = angle.sin_cos();
    [c * a[0] - s * a[1], s * a[0] + c * a[1]]
}

/// A pose in double precision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose64 {
    pub pos: V2,
    pub angle: f64,
    pub scale: f64,
}

impl From<Pose> for Pose64 {
    fn from(p: Pose) -> Self {
        Self { pos: [f64::from(p.pos.x), f64::from(p.pos.y)], angle: f64::from(p.angle), scale: f64::from(p.scale) }
    }
}

impl Pose64 {
    /// A point in the thing's own frame, placed on the table.
    pub fn to_world(&self, p: V2) -> V2 {
        add(self.pos, mul(rot(p, self.angle), self.scale))
    }
    /// A direction in the thing's own frame, turned onto the table.
    pub fn dir_to_world(&self, d: V2) -> V2 {
        rot(d, self.angle)
    }
    /// A table point in the thing's own frame.
    pub fn to_local(&self, p: V2) -> V2 {
        mul(rot(sub(p, self.pos), -self.angle), 1.0 / self.scale)
    }
    pub fn dir_to_local(&self, d: V2) -> V2 {
        rot(d, -self.angle)
    }
}

/// Where a thing is at `moment` (0 = the shutter opens, 1 = it closes): its keys blended in a straight line
/// (`nearest`: the nearest key, for measuring the other way of serving moments).
pub fn pose_at(motion: &Motion, moment: f64, nearest: bool) -> Pose64 {
    let keys = &motion.keys;
    if keys.is_empty() {
        return Pose64 { pos: [0.0, 0.0], angle: 0.0, scale: 1.0 };
    }
    if keys.len() == 1 {
        return keys[0].into();
    }
    let f = moment.clamp(0.0, 1.0) * (keys.len() - 1) as f64;
    if nearest {
        return keys[(f.round() as usize).min(keys.len() - 1)].into();
    }
    let i = (f.floor() as usize).min(keys.len() - 2);
    let t = f - i as f64;
    let (a, b): (Pose64, Pose64) = (keys[i].into(), keys[i + 1].into());
    Pose64 {
        pos: add(mul(a.pos, 1.0 - t), mul(b.pos, t)),
        angle: a.angle * (1.0 - t) + b.angle * t,
        scale: a.scale * (1.0 - t) + b.scale * t,
    }
}

/// Where a path from `o` along unit `d` (both in the outline's own frame) meets `seg`: the distance along the path and
/// the outward normal there (to the right of the outline's direction of travel; out of a closed anticlockwise
/// outline). Every crossing further than `t_min`.
pub fn hit_seg(seg: &Seg, o: V2, d: V2, t_min: f64, out: &mut Vec<(f64, V2)>) {
    match *seg {
        Seg::Line { a, b } => {
            let a = [f64::from(a.x), f64::from(a.y)];
            let b = [f64::from(b.x), f64::from(b.y)];
            let e = sub(b, a);
            let den = cross(d, e);
            if den == 0.0 {
                return;
            }
            let ao = sub(a, o);
            let t = cross(ao, e) / den;
            let u = cross(ao, d) / den;
            if t > t_min && (0.0..=1.0).contains(&u) {
                out.push((t, norm([e[1], -e[0]])));
            }
        }
        Seg::Arc { centre, radius, start, sweep } => {
            let c = [f64::from(centre.x), f64::from(centre.y)];
            let r = f64::from(radius);
            let oc = sub(o, c);
            let b = dot(oc, d);
            let cc = dot(oc, oc) - r * r;
            let disc = b * b - cc;
            if disc < 0.0 {
                return;
            }
            let sq = disc.sqrt();
            for t in [-b - sq, -b + sq] {
                if t <= t_min {
                    continue;
                }
                let p = add(oc, mul(d, t));
                if on_arc(p, f64::from(start), f64::from(sweep)) {
                    let radial = mul(p, 1.0 / r);
                    out.push((t, if sweep >= 0.0 { radial } else { mul(radial, -1.0) }));
                }
            }
        }
    }
}

/// Whether the point `p` (from the arc's centre) lies within the arc's span.
fn on_arc(p: V2, start: f64, sweep: f64) -> bool {
    use std::f64::consts::TAU;
    if sweep.abs() >= TAU {
        return true;
    }
    let ang = p[1].atan2(p[0]);
    let (lo, span) = if sweep >= 0.0 { (start, sweep) } else { (start + sweep, -sweep) };
    let rel = (ang - lo).rem_euclid(TAU);
    rel <= span
}

/// Whether `p` (in the outline's own frame) is inside a closed outline: the crossings of a slanted ray from it.
pub fn contains(outline: &Outline, p: V2) -> bool {
    if !outline.closed {
        return false;
    }
    let mut hits = Vec::new();
    for seg in &outline.segs {
        hit_seg(seg, p, QUERY_DIR, 0.0, &mut hits);
    }
    hits.len() % 2 == 1
}

/// The outline's bounds in its own frame: `(min, max)`.
pub fn bounds(outline: &Outline) -> (V2, V2) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let mut take = |p: V2| {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    };
    for seg in &outline.segs {
        match *seg {
            Seg::Line { a, b } => {
                take([f64::from(a.x), f64::from(a.y)]);
                take([f64::from(b.x), f64::from(b.y)]);
            }
            Seg::Arc { centre, radius, .. } => {
                // The whole circle: simple and always enough.
                let (c, r) = ([f64::from(centre.x), f64::from(centre.y)], f64::from(radius));
                take([c[0] - r, c[1] - r]);
                take([c[0] + r, c[1] + r]);
            }
        }
    }
    (lo, hi)
}
