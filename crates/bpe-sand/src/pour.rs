//! Where sand comes from: spouts that pour a stream across their width ([`Spout`]), and fills
//! packed in an outline at the start ([`Fill`]). Each frame the processor makes the spouts' birth
//! candidates ([`candidates`]): the band behind each mouth, filled by dart throwing with a hash
//! (chance is a hash of the kind's seed, the spout, the frame and the try, never a stream), never
//! two overlapping, nor overlapping where the last frames' candidates have flown since. The card
//! then drops any that would overlap a grain or a solid (`born.wgsl`).

use bpe_water::{Solid, SolidField};
use glam::Vec2;

use crate::grain::Grain;
use crate::kind::SandKind;
use crate::numbers::{hash4, unit};
use crate::shape::Shapes;

/// A spout pouring one kind of sand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spout {
    pub kind: u8,
    /// Its mouth's middle (world pixels).
    pub at: Vec2,
    /// The way it pours (made unit; down when nothing).
    pub aim: Vec2,
    /// Its mouth's width (pixels).
    pub width: f32,
    /// Square pixels of sand a second.
    pub rate: f32,
    /// The stream's speed (pixels a second).
    pub speed: f32,
    /// When it starts and stops (scene seconds; `f32::INFINITY` never stops).
    pub start: f32,
    pub stop: f32,
    /// The colour level of its first grains, and how fast it drifts (levels a second).
    pub level: f32,
    pub drift: f32,
}

impl Default for Spout {
    fn default() -> Self {
        Spout {
            kind: 0,
            at: Vec2::new(0.0, -600.0),
            aim: Vec2::Y,
            width: 30.0,
            rate: 20_000.0,
            speed: 600.0,
            start: 0.0,
            stop: f32::INFINITY,
            level: 0.0,
            drift: 0.0,
        }
    }
}

/// Sand already there at the start, packed in an outline and settled before the first frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub kind: u8,
    /// A closed outline (world pixels).
    pub outline: Vec<Vec2>,
    /// How full, 0 to 1 of the outline's height, from its bottom up.
    pub fullness: f32,
    /// The colour level at its bottom, and the levels added each 100 px up.
    pub level: f32,
    pub bands: f32,
}

/// What a spout carries from frame to frame: the area it owes, its last frames' candidates (to
/// keep new ones off where they have flown), and the size and shape of a grain still waiting for
/// room (so a mouth that is nearly full doesn't pour small grains in place of big ones).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pouring {
    pub owed: f32,
    pub recent: Vec<(Grain, u32)>,
    pub next: Option<(f32, u8)>,
}

/// A colour level from a start, a drift and a time, wrapping at 65,536.
pub fn level_at(start: f32, drift: f32, t: f32) -> u16 {
    let l = start + drift * t;
    if !l.is_finite() {
        return 0;
    }
    (l.floor().rem_euclid(65_536.0)) as u16
}

/// A small hash grid of discs, to keep candidates apart.
pub(crate) struct Discs {
    cell: f32,
    map: std::collections::HashMap<(i32, i32), Vec<(Vec2, f32)>>,
}

impl Discs {
    pub(crate) fn new(cell: f32) -> Discs {
        Discs { cell: cell.max(0.5), map: std::collections::HashMap::new() }
    }

    fn key(&self, p: Vec2) -> (i32, i32) {
        ((p.x / self.cell).floor() as i32, (p.y / self.cell).floor() as i32)
    }

    pub(crate) fn free(&self, p: Vec2, r: f32) -> bool {
        let (x, y) = self.key(p);
        let reach = (r / self.cell).ceil() as i32 + 1;
        for cy in y - reach..=y + reach {
            for cx in x - reach..=x + reach {
                if let Some(list) = self.map.get(&(cx, cy)) {
                    for (q, rq) in list {
                        if (*q - p).length_squared() < (r + rq) * (r + rq) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    pub(crate) fn add(&mut self, p: Vec2, r: f32) {
        let k = self.key(p);
        self.map.entry(k).or_default().push((p, r));
    }
}

/// The frame's birth candidates of every spout, in spout order. `t` is the scene time at the frame's
/// start and `span` its length (seconds), `frame` the frame's number (for chance), `gravity` the
/// course's. `pouring[k]` carries spout `k` (resized to the spouts).
#[allow(clippy::too_many_arguments)]
pub fn candidates(
    spouts: &[Spout],
    kinds: &[SandKind],
    shapes: &[Shapes],
    field: &SolidField,
    frame: u32,
    t: f32,
    span: f32,
    gravity: Vec2,
    pouring: &mut Vec<Pouring>,
) -> Vec<Grain> {
    pouring.resize(spouts.len(), Pouring::default());
    let mut out = Vec::new();
    let largest = kinds.iter().map(|k| k.largest()).fold(1.0f32, f32::max);
    let mut discs = Discs::new(largest);
    // Where the last frames' candidates have flown by now (free flight).
    for p in pouring.iter() {
        for (g, born) in &p.recent {
            let age = frame.saturating_sub(*born) as f32 * span.max(1.0 / 600.0);
            let at = g.at + g.vel * age + 0.5 * gravity * age * age;
            discs.add(at, 0.5 * g.size * reach_scale(shapes, g));
        }
    }
    for (k, spout) in spouts.iter().enumerate() {
        let state = &mut pouring[k];
        state.recent.retain(|(_, born)| frame.saturating_sub(*born) <= 3);
        let Some(kind) = kinds.get(spout.kind as usize) else { continue };
        let shapes_k = &shapes[spout.kind as usize];
        let on = t + span > spout.start && t < spout.stop;
        // (A rate or span that isn't a number counts as none.)
        if !on || spout.rate.is_nan() || spout.rate <= 0.0 || span.is_nan() || span <= 0.0 {
            continue;
        }
        state.owed += spout.rate * span;
        let aim = if spout.aim.length_squared() > 1e-8 { spout.aim.normalize() } else { Vec2::Y };
        let side = Vec2::new(-aim.y, aim.x);
        let width = spout.width.max(kind.largest());
        let level = level_at(spout.level, spout.drift, t);
        let expected = (state.owed / (shapes_k.mean_area(kind.size) * kind.size * kind.size)).max(1.0);
        let tries = (expected * 4.0).clamp(40.0, 200_000.0) as u32;
        for tr in 0..tries {
            let h = |salt: u32| unit(hash4(kind.seed ^ salt, k as u32, frame, tr));
            // A grain that found no room keeps its size and shape until it is born (one of another
            // kind's sizes, after the spout's sand was changed, is picked again).
            let waiting = state.next.take().filter(|(size, _)| (kind.smallest()..=kind.largest()).contains(size));
            let (size, shape) = waiting.unwrap_or_else(|| {
                let size = kind.pick_size(h(0x11));
                (size, shapes_k.pick(size, h(0x22)))
            });
            let s = shapes_k.get(shape, size);
            let area = s.area * size * size;
            if state.owed < area {
                state.next = Some((size, shape));
                break;
            }
            // When it left the mouth: a moment before the frame, so it has been falling since and is
            // as far out and as fast as that makes it. A frame's grains then join the last frame's in
            // one even stream (grains all born at the frame's start fall together, and the gaps
            // between frames' batches widen as they speed up). Up to a frame ago, plus the time its
            // own size takes to come out, so a grain bigger than a frame's stream still fits.
            let speed = spout.speed.max(0.0);
            let slack = size / speed.max((gravity.length() * size).sqrt()).max(1.0);
            let across = (h(0x44) - 0.5) * (width - size).max(0.0);
            let mouth = spout.at + side * across;
            let r = s.reach * size;
            // (Never past a solid its fall from the mouth meets in that time, nor in it.)
            let ago = clear_fall(field, mouth, aim * speed, gravity, h(0x33) * (span + slack), r - 0.02 * size);
            // (Summed in this order, a stream in the open is born to the bit where it was before
            // walls were looked for, so the runs measured then still stand.)
            let at = spout.at + aim * (speed * ago) + 0.5 * gravity * ago * ago + side * across;
            if !discs.free(at, r) {
                state.next = Some((size, shape));
                continue;
            }
            let g = Grain {
                at,
                vel: aim * speed + gravity * ago + side * (h(0x55) - 0.5) * 8.0 * 3.0,
                angle: h(0x66) * std::f32::consts::TAU,
                spin: 0.0,
                size,
                kind: spout.kind,
                shape,
                level,
            };
            discs.add(at, r);
            state.owed -= area;
            state.recent.push((g, frame));
            out.push(g);
        }
        // At most four frames' worth is carried (the sketch's), or the biggest grain's, so a rock
        // bigger than four frames' worth still comes.
        let biggest = std::f32::consts::PI * (shapes_k.most_reach(kind.largest()) * kind.largest()).powi(2);
        state.owed = state.owed.min((4.0 * spout.rate / 60.0).max(biggest));
    }
    out
}

/// How long a grain of reach `r` may have fallen from `from`, leaving it at `v`, up to `most` seconds:
/// `most` when its path stays `r` clear of every solid, else the last moment it is (born there, it
/// comes at the solid, never through it). A mouth already within `r` of a solid gives `most` unless
/// the path goes into one, then 0 (the card's check takes it from there).
fn clear_fall(field: &SolidField, from: Vec2, v: Vec2, gravity: Vec2, most: f32, r: f32) -> f32 {
    if most.is_nan() || most <= 0.0 {
        return 0.0;
    }
    let at = |t: f32| from + v * t + 0.5 * gravity * t * t;
    // Sphere tracing along the path: from a point `d` clear, the path can't meet the solid in less
    // than `d` of its length (half that, as the field is read between its nodes), and never passes
    // more than half a cell unread.
    let fastest = (v.length() + gravity.length() * most).max(1e-3);
    let least = 0.5 * field.layout.cell / fastest;
    let first_under = |clear: f32| {
        let (mut t, mut last) = (0.0f32, 0.0f32);
        loop {
            let d = field.at(at(t)) - clear;
            if d < 0.0 {
                return Some(last);
            }
            last = t;
            if t >= most {
                return None;
            }
            t = (t + (0.5 * d / fastest).max(least)).min(most);
        }
    };
    if field.at(from) >= r {
        first_under(r).unwrap_or(most)
    } else if first_under(0.0).is_some() {
        0.0
    } else {
        most
    }
}

fn reach_scale(shapes: &[Shapes], g: &Grain) -> f32 {
    shapes.get(g.kind as usize).map_or(1.0, |s| 2.0 * s.get(g.shape, g.size).reach)
}

/// A fill's grains: rows of the mix's largest grain, each row shifted half a grain from the last
/// (so the rows nest), jittered, sizes picked, inside the outline less half a grain and `margin`,
/// out of `field`'s solids and clear of the discs in `taken` (which the new grains join), up to
/// `fullness` of the outline's height from its bottom. `pass` changes the jitter and sizes, for the
/// passes that top a settled fill up.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pack(
    fill: &Fill,
    kind: &SandKind,
    shapes: &Shapes,
    field: &SolidField,
    margin: f32,
    k: u32,
    pass: u32,
    taken: &mut Discs,
) -> Vec<Grain> {
    let mut out = Vec::new();
    if fill.outline.len() < 3 || !fill.outline.iter().all(|p| p.is_finite()) {
        return out;
    }
    let shape = Solid::Polygon { points: fill.outline.clone(), filled: true, thickness: 0.0 };
    let (lo, hi) = fill
        .outline
        .iter()
        .fold((Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)), |(a, b), p| (a.min(*p), b.max(*p)));
    let height = hi.y - lo.y;
    let full = if fill.fullness.is_finite() { fill.fullness.clamp(0.0, 1.0) } else { 1.0 };
    let top = hi.y - full * height;
    let big = 2.0 * shapes.most_reach(kind.largest()) * kind.largest();
    let (dx, dy) = (big * 1.02, big * 1.02 * 0.866);
    let k = k.wrapping_add(pass.wrapping_mul(0x9e37));
    let mut row = 0u32;
    let mut y = hi.y - 0.55 * big;
    while y > top {
        let shift = if row % 2 == 1 { 0.5 * dx } else { 0.0 };
        let mut x = lo.x + 0.55 * big + shift + unit(hash4(kind.seed, k, row, 0x77)) * 0.1 * big;
        let mut col = 0u32;
        while x < hi.x - 0.5 * big {
            let h = |salt: u32| unit(hash4(kind.seed ^ salt, k, row, col));
            let size = kind.pick_size(h(0x11)).min(kind.largest());
            let index = shapes.pick(size, h(0x22));
            let reach = shapes.get(index, size).reach * size;
            let slack = 0.2 * (big - 2.0 * reach).max(0.0);
            let at = Vec2::new(x + (h(0x33) - 0.5) * slack, y + (h(0x44) - 0.5) * slack);
            let inside = shape.distance(at, 0.0) < -(reach + margin);
            let clear = field.at(at) > reach + 0.02 * size;
            if inside && clear && taken.free(at, reach + 0.01 * size) {
                taken.add(at, reach);
                let level = level_at(fill.level, fill.bands / 100.0, hi.y - at.y);
                out.push(Grain {
                    at,
                    vel: Vec2::ZERO,
                    angle: h(0x55) * std::f32::consts::TAU,
                    spin: 0.0,
                    size,
                    kind: fill.kind,
                    shape: index,
                    level,
                });
            }
            x += dx;
            col += 1;
        }
        y -= dy;
        row += 1;
    }
    out
}

/// A level's distance in levels from another, the short way round (for tests of drift).
pub fn level_gap(a: u16, b: u16) -> u16 {
    let d = a.wrapping_sub(b);
    d.min(b.wrapping_sub(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Preset;
    use bpe_core::maths::Maths;

    /// The grains a spout pours in `field`, as many frames of it make them.
    fn poured_in(kind: SandKind, spout: Spout, field: &SolidField, frames: u32) -> Vec<Grain> {
        let kinds = [kind];
        let shapes = [Shapes::make(&kind)];
        let mut pouring = Vec::new();
        let span = 1.0 / 60.0;
        let mut grains = Vec::new();
        for f in 0..frames {
            grains.extend(candidates(
                std::slice::from_ref(&spout),
                &kinds,
                &shapes,
                field,
                f,
                f as f32 * span,
                span,
                Vec2::new(0.0, 4200.0),
                &mut pouring,
            ));
        }
        grains
    }

    /// The sizes a spout pours in the open, as many frames of it make them.
    fn poured(kind: SandKind, spout: Spout, frames: u32) -> Vec<f32> {
        let field = open(&[kind]);
        poured_in(kind, spout, &field, frames).iter().map(|g| g.size).collect()
    }

    fn open(kinds: &[SandKind]) -> SolidField {
        SolidField::build(crate::Sand::field_layout(kinds, Vec2::splat(-200.0), Vec2::splat(200.0)), &[])
    }

    /// A spout keeps its kind's mix of sizes: a grain with no room yet waits for room, rather than
    /// giving way to one that fits (which would pour small grains over big ones).
    #[test]
    fn a_spout_keeps_its_kinds_mix_of_sizes() {
        let kind = SandKind { size: 18.4, mix: 4.8, ..SandKind::preset(Preset::BeachSand) };
        let spout = Spout { width: 2.2 * kind.largest(), rate: 51_750.0, speed: 600.0, ..Spout::default() };
        let sizes = poured(kind, spout, 600);
        let (lo, hi) = (kind.smallest(), kind.largest());
        let want = (hi - lo) / (hi / lo).det_ln();
        let mean = sizes.iter().sum::<f32>() / sizes.len() as f32;
        assert!(sizes.len() > 500, "{} grains", sizes.len());
        assert!((mean / want - 1.0).abs() < 0.05, "the poured grains are {mean} px on average, the mix's {want} px");
    }

    /// A spout's grains are never born past a wall its stream meets within the frame (each is born
    /// where it would be had it left the mouth a moment before, which near a wall is past it), nor
    /// in it: they are born short of it, coming at it.
    #[test]
    fn a_spout_never_pours_through_a_wall_by_its_mouth() {
        let kind = SandKind::preset(Preset::BeachSand);
        let layout = crate::Sand::field_layout(&[kind], Vec2::splat(-200.0), Vec2::splat(200.0));
        // A wall 6 px thick, 10 px under the mouth, across the stream.
        let wall = Solid::rect(Vec2::new(-150.0, 10.0), Vec2::new(150.0, 16.0), true, 0.0);
        let field = SolidField::build_least(layout, &[wall], bpe_water::drops::LEAST_WALL * layout.cell);
        let spout = Spout { at: Vec2::ZERO, width: 40.0, rate: 20_000.0, speed: 600.0, ..Spout::default() };
        let shapes = Shapes::make(&kind);
        let grains = poured_in(kind, spout, &field, 120);
        assert!(grains.len() > 200, "{} grains", grains.len());
        for g in &grains {
            let r = shapes.get(g.shape, g.size).reach * g.size;
            assert!(
                g.at.y + r <= 10.0 + 0.05 * g.size,
                "a {} px grain born at {} (the wall from y 10 to 16)",
                g.size,
                g.at
            );
        }
    }
}
