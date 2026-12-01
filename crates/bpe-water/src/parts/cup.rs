//! A driven part's cup (Water mode part 5c, `docs/superpowers/plans/water-mode/part5-moving-parts.md`
//! decisions 29 and 30): the room a Bucket or a Basin holds liquid in, as four corners of its own
//! frame. The liquid in it is the part's own weight while it is there (the card counts it with the
//! push, `in_cup` in movers.wgsl), and a part that tips when it is so full turns round the point
//! [`tipping_pin`] gives.

use bpe_core::maths::Maths;
use glam::Vec2;

use super::Body;

/// The room a part holds liquid in: a convex four-sided shape in its own frame (pixels, at Scale 1,
/// its place at the middle, as it stands upright).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cup {
    pub corners: [Vec2; 4],
}

/// How many halvings [`Cup::filled`] takes to find its level (a millionth of its height).
const LEVEL_STEPS: usize = 24;

impl Cup {
    /// A cup with `corners` in order round it, either way: `None` when one isn't a number, it has no
    /// room or it isn't convex.
    pub fn new(corners: [Vec2; 4]) -> Option<Cup> {
        if !corners.iter().all(|p| p.is_finite()) {
            return None;
        }
        let cup = Cup { corners };
        let turns: Vec<f32> = (0..4)
            .map(|k| {
                let (a, b, c) = (corners[k], corners[(k + 1) % 4], corners[(k + 2) % 4]);
                cross(b - a, c - b)
            })
            .collect();
        let convex = turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t <= 0.0);
        (convex && cup.area() > 1e-3).then_some(cup)
    }

    /// Its room (square pixels).
    pub fn area(&self) -> f32 {
        area(&self.corners).abs()
    }

    /// Whether point `p` of its own frame is in it (on its edge counts).
    pub fn contains(&self, p: Vec2) -> bool {
        let mut over = false;
        let mut under = false;
        for k in 0..4 {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 4]);
            let side = cross(b - a, p - a);
            over |= side > 0.0;
            under |= side < 0.0;
        }
        !(over && under)
    }

    /// The liquid it holds filled to `share` of its room from its floor up (as it stands upright,
    /// down being more): that liquid's area and its centre.
    pub fn filled(&self, share: f32) -> (f32, Vec2) {
        let (area, at, _) = self.filled_to(share);
        (area, at)
    }

    /// The same, with the height its top lies at.
    fn filled_to(&self, share: f32) -> (f32, Vec2, f32) {
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
        self.filled_to_area(share * self.area())
    }

    /// The liquid it holds filled to `want` square pixels from its lowest point up (down being
    /// more): its area, its centre and the height its top lies at.
    fn filled_to_area(&self, want: f32) -> (f32, Vec2, f32) {
        let top = self.corners.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let floor = self.corners.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        // (The level halved toward the one that holds `want`: what lies below a level grows as it rises.)
        let (mut hi, mut lo) = (floor, top);
        for _ in 0..LEVEL_STEPS {
            let mid = 0.5 * (hi + lo);
            if area(&self.below(mid)).abs() < want {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let level = 0.5 * (hi + lo);
        let held = self.below(level);
        let at = centre(&held).unwrap_or(Vec2::new(0.5 * (self.corners[0].x + self.corners[2].x), floor));
        (area(&held).abs(), at, level)
    }

    /// How wide it is at height `level` (0 above or below it).
    #[cfg(test)]
    fn width_at(&self, level: f32) -> f32 {
        let mut xs = Vec::with_capacity(4);
        for k in 0..4 {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 4]);
            if (a.y - level) * (b.y - level) <= 0.0 && a.y != b.y {
                xs.push(a.x + (b.x - a.x) * (level - a.y) / (b.y - a.y));
            }
        }
        let lo = xs.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi > lo { hi - lo } else { 0.0 }
    }

    /// The part of it at or below height `level` (its own frame's `y >= level`), as a polygon.
    fn below(&self, level: f32) -> Vec<Vec2> {
        let mut out = Vec::with_capacity(6);
        for k in 0..4 {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 4]);
            let (ia, ib) = (a.y >= level, b.y >= level);
            if ia {
                out.push(a);
            }
            if ia != ib {
                let t = (level - a.y) / (b.y - a.y);
                out.push(a + (b - a) * t);
            }
        }
        out
    }

    /// Its middle (the centre of its room).
    pub fn middle(&self) -> Vec2 {
        centre(&self.corners).unwrap_or(Vec2::ZERO)
    }

    /// Itself turned `lean` radians (clockwise) round its frame's middle.
    fn turned(&self, lean: f32) -> Cup {
        let (s, c) = if lean.is_finite() { lean.det_sin_cos() } else { (0.0, 1.0) };
        Cup { corners: self.corners.map(|p| Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)) }
    }

    /// What it holds resting turned `lean` radians (square pixels): its room up to the lower end of
    /// its rim (the line between its two highest corners as it stands upright), where liquid spills.
    pub fn holds(&self, lean: f32) -> f32 {
        let mut by_height = [0, 1, 2, 3];
        by_height.sort_by(|&a, &b| self.corners[a].y.total_cmp(&self.corners[b].y));
        let tilted = self.turned(lean);
        let spill = tilted.corners[by_height[0]].y.max(tilted.corners[by_height[1]].y);
        area(&tilted.below(spill)).abs()
    }
}

/// Where a part of `body` (Weight `weight`) that catches liquid in `cup` turns round so that it
/// stands while its cup fills and tips once it is `share` full of a liquid of weight `liquid` (part 5c
/// decision 30; full being all it [holds](Cup::holds) as it rests), resting turned `lean` radians
/// (clockwise; less than nothing the other way) toward the side it tips to: on the cup's middle line, at the height where, turned so, it and that much
/// liquid (its top level, run to the low side) weigh straight over the pin. With less liquid their
/// weight lies to the high side of the pin and holds it at its rest; with more, to the low side, and
/// it tips. (Upright, a level-topped liquid's weight would move with a tilt as if it stood higher by
/// its top's width cubed over twelve over the whole weight: a ship's metacentre the other way up.
/// Worked out at the rest itself it needs no such sum.)
pub fn tipping_pin(body: &Body, weight: f32, cup: &Cup, share: f32, liquid: f32, lean: f32) -> Vec2 {
    let own = weight.max(0.0) * body.area.max(0.0);
    let liquid = liquid.max(0.0);
    let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
    let want = share * cup.holds(lean);
    let (s, c) = if lean.is_finite() { lean.det_sin_cos() } else { (0.0, 1.0) };
    let turned = |p: Vec2| Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let tilted = cup.turned(lean);
    let (area, at, _) = tilted.filled_to_area(want);
    let held = liquid * area;
    let total = own + held;
    let middle = cup.middle().x;
    if total.is_nan() || total <= 1e-6 || s.abs() < 1e-4 {
        return Vec2::new(middle, cup.filled_to_area(want).1.y);
    }
    // (Where the two weigh, across, as it rests; the pin's own point on the middle line that lies
    // straight under it then.)
    let across = (turned(body.centre).x * own + at.x * held) / total;
    let y = (middle * c - across) / s;
    let pin = Vec2::new(middle, y);
    if pin.is_finite() { pin } else { cup.middle() }
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// A polygon's signed area (the shoelace sum).
fn area(points: &[Vec2]) -> f32 {
    let n = points.len();
    (0..n).map(|k| cross(points[k], points[(k + 1) % n])).sum::<f32>() / 2.0
}

/// A polygon's centre of area, if it has an area.
fn centre(points: &[Vec2]) -> Option<Vec2> {
    let n = points.len();
    let a = area(points);
    if a.abs() < 1e-6 {
        return None;
    }
    let mut sum = Vec2::ZERO;
    for k in 0..n {
        let (p, q) = (points[k], points[(k + 1) % n]);
        sum += (p + q) * cross(p, q);
    }
    Some(sum / (6.0 * a))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bucket's inside: 120 wide at its rim (y -80), 80 at its floor (y 80).
    fn bucket() -> Cup {
        Cup::new([Vec2::new(-60.0, -80.0), Vec2::new(-40.0, 80.0), Vec2::new(40.0, 80.0), Vec2::new(60.0, -80.0)])
            .unwrap()
    }

    #[test]
    fn a_cup_holds_what_is_inside_its_corners() {
        let c = bucket();
        assert!((c.area() - 100.0 * 160.0).abs() < 1e-2, "{}", c.area());
        assert!(c.contains(Vec2::ZERO) && c.contains(Vec2::new(-38.0, 70.0)) && !c.contains(Vec2::new(-45.0, 70.0)));
        assert!(!c.contains(Vec2::new(-45.0, 79.0 + 5.0)) && !c.contains(Vec2::new(55.0, 75.0)));
        assert!(!c.contains(Vec2::new(0.0, -81.0)), "nothing over its rim");
        assert!(c.contains(Vec2::new(0.0, 80.0)), "its floor's edge counts");
        // Either way round.
        let mut back = c.corners;
        back.reverse();
        assert!(Cup::new(back).unwrap().contains(Vec2::new(-38.0, 70.0)));
        assert_eq!(Cup::new([Vec2::ZERO; 4]), None, "no room");
        let bent = [Vec2::new(-50.0, -50.0), Vec2::new(0.0, 0.0), Vec2::new(50.0, -50.0), Vec2::new(0.0, 50.0)];
        assert_eq!(Cup::new(bent), None, "not convex");
    }

    #[test]
    fn a_cup_holds_up_to_its_low_rim() {
        let c = bucket();
        assert!((c.holds(0.0) - c.area()).abs() < 1.0, "upright, all of it");
        // (Turned, its liquid's top meets its lower rim corner: under it a whole rim's drop less.)
        let lean = 0.15f32;
        let (s, co) = lean.det_sin_cos();
        let rim = |p: Vec2| p.x * s + p.y * co;
        let low = rim(Vec2::new(60.0, -80.0)).max(rim(Vec2::new(-60.0, -80.0)));
        let (_, _, level) = c.turned(lean).filled_to_area(c.holds(lean));
        assert!((level - low).abs() < 0.01, "{level} {low}");
        assert!((c.holds(-lean) - c.holds(lean)).abs() < 1.0, "the same either way");
        assert!(c.holds(0.3) < c.holds(lean), "less the further it leans");
    }

    #[test]
    fn a_cup_filled_holds_its_share_from_its_floor() {
        let c = bucket();
        let (none, _) = c.filled(0.0);
        assert!(none < 1.0);
        let (all, middle) = c.filled(1.0);
        assert!((all - c.area()).abs() < 1.0 && (middle - c.middle()).length() < 0.1);
        let (half, at) = c.filled(0.5);
        assert!((half - 0.5 * c.area()).abs() < 1.0, "{half}");
        // (Narrower at its floor, so half of it reaches above its half height.)
        assert!(at.x.abs() < 1e-3 && at.y > 0.0 && at.y < 80.0, "{at}");
        let (_, low) = c.filled(0.2);
        assert!(low.y > at.y, "less liquid lies lower: {low} under {at}");
    }

    #[test]
    fn the_pin_lies_where_it_and_its_liquid_tip_over_it() {
        let c = bucket();
        let body =
            Body { area: 4000.0, centre: Vec2::new(0.0, 40.0), moments: [0.0; 3], outline: Vec::new(), perimeter: 0.0 };
        let lean = 0.15f32;
        let pin = tipping_pin(&body, 1.0, &c, 0.8, 1.0, lean);
        assert!(pin.x.abs() < 1e-3 && pin.y < body.centre.y, "on its middle line, over the part alone: {pin}");
        // (Resting at its lean, how far right of the pin it and `share` of liquid weigh.)
        let (s, co) = lean.det_sin_cos();
        let turned = |p: Vec2| Vec2::new(p.x * co - p.y * s, p.x * s + p.y * co);
        let tilted = c.turned(lean);
        let holds = c.holds(lean);
        assert!(holds < c.area() && holds > 0.6 * c.area(), "it spills from its low rim: {holds}");
        let past = |share: f32| {
            let (area, at, _) = tilted.filled_to_area(share * holds);
            (turned(body.centre).x * 4000.0 + at.x * area) / (4000.0 + area) - turned(pin).x
        };
        assert!(past(0.8).abs() < 0.05, "straight over the pin four fifths full: {}", past(0.8));
        assert!(past(0.7) < -0.5 && past(0.3) < past(0.7), "less full, to the high side: it rests");
        assert!(past(0.9) > 0.5, "fuller, to the low side: it tips");
        // A small lean: as a ship's metacentre says, upright.
        let (area, at, level) = c.filled_to_area(0.8 * c.holds(0.01));
        let b = c.width_at(level);
        let rise = b * b * b / 12.0 / (4000.0 + area);
        let upright = (body.centre * 4000.0 + at * area) / (4000.0 + area) - Vec2::new(0.0, rise);
        let small = tipping_pin(&body, 1.0, &c, 0.8, 1.0, 0.01);
        assert!((small - upright).length() < 1.0, "{small} {upright}");
        // A heavier liquid draws it toward the liquid.
        let heavy = tipping_pin(&body, 1.0, &c, 0.8, 3.0, lean);
        assert!(heavy.y < pin.y, "{heavy} {pin}");
        // Leaning the other way, the same height.
        let other = tipping_pin(&body, 1.0, &c, 0.8, 1.0, -lean);
        assert!((other - pin).length() < 1e-2, "{other} {pin}");
    }
}
