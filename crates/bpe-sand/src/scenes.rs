//! The physics test scenes (feature `test-scenes`): the Sand Feel sketch's setups scaled x 3 and
//! moved to the world's middle (sketch `(x, y)` -> `((x - 180) · 3, (y - 320) · 3)`), and a few of
//! the plan's own. Not scenes anyone opens.
//!
//! World pixels, y down, a 1080 x 1920 screen round the middle. The sketch's walls are capsules of
//! radius 3 (9 px here).

use std::sync::Arc;

use bpe_water::{Layout, Solid, SolidField};
use glam::Vec2;

use crate::body::{Sand, SandGpu};
use crate::grain::Grain;
use crate::kind::SandKind;
use crate::numbers::GRAVITY;
use crate::pour::{Fill, Spout};

/// The sketch's point `(x, y)` in the world.
pub fn sketch(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - 180.0) * 3.0, (y - 320.0) * 3.0)
}

/// The sketch's wall from `(ax, ay)` to `(bx, by)` of radius `r` (sketch pixels).
fn wall(ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> Solid {
    Solid::Line { a: sketch(ax, ay), b: sketch(bx, by), thickness: 2.0 * r * 3.0 }
}

/// The sketch's pour rate at its Rate 0.5 (sketch px² a second), in the world.
pub const SKETCH_RATE: f32 = (1500.0 + 4000.0 * 0.5 + 9000.0 * 0.25) * 9.0;

/// A test scene.
#[derive(Clone, Debug)]
pub struct Scene {
    pub name: &'static str,
    pub layout: Layout,
    pub solids: Vec<Solid>,
    /// Solids there at the start and taken away after the first frame (a column's gate).
    pub gate: Vec<Solid>,
    pub gravity: Vec2,
    pub kinds: Vec<SandKind>,
    pub spouts: Vec<Spout>,
    pub fills: Vec<Fill>,
    pub grains: Vec<Grain>,
    /// The floor's top (world y).
    pub floor: f32,
}

/// A scene being played.
pub struct Running {
    pub sand: Sand,
    pub scene: Scene,
    /// The course after the gate has gone.
    pub open: Option<SolidField>,
}

impl Scene {
    /// The course's field, with or without the gate.
    pub fn field(&self, gated: bool) -> SolidField {
        let mut solids = self.solids.clone();
        if gated {
            solids.extend(self.gate.iter().cloned());
        }
        SolidField::build_least(self.layout, &solids, bpe_water::drops::LEAST_WALL * self.layout.cell)
    }

    /// Starts the scene: the body made, its fills settled, its grains added, its spouts set.
    pub fn start(&self, gpu: &Arc<SandGpu>) -> Running {
        let gated = !self.gate.is_empty();
        let mut sand = Sand::new(gpu.clone(), &self.field(gated), self.gravity, &self.kinds);
        sand.fill(&self.fills);
        if !self.grains.is_empty() {
            sand.add(&self.grains);
        }
        sand.set_spouts(&self.spouts);
        Running { sand, scene: self.clone(), open: gated.then(|| self.field(false)) }
    }
}

impl Running {
    /// One frame (the gate goes after the first).
    pub fn frame(&mut self) {
        self.sand.frame();
        if let Some(open) = self.open.take() {
            self.sand.set_field(&open);
        }
    }

    /// Frames until `seconds` of scene time have been played.
    pub fn run_to(&mut self, seconds: f32) {
        while (self.sand.frames() as f32) < seconds * 60.0 - 0.5 {
            self.frame();
        }
    }

    /// Stops every spout.
    pub fn stop_pouring(&mut self) {
        self.sand.set_spouts(&[]);
    }
}

fn layout(kinds: &[SandKind]) -> Layout {
    Sand::field_layout(kinds, Vec2::new(-560.0, -1040.0), Vec2::new(560.0, 990.0))
}

/// The sketch's box: its floor (top at y 900) and side walls.
fn walls() -> Vec<Solid> {
    vec![
        wall(-20.0, 623.0, 380.0, 623.0, 3.0),
        wall(3.0, -20.0, 3.0, 623.0, 3.0),
        wall(357.0, -20.0, 357.0, 623.0, 3.0),
    ]
}

const FLOOR: f32 = 900.0;

fn base(name: &'static str, kinds: &[SandKind]) -> Scene {
    Scene {
        name,
        layout: layout(kinds),
        solids: walls(),
        gate: Vec::new(),
        gravity: GRAVITY,
        kinds: kinds.to_vec(),
        spouts: Vec::new(),
        fills: Vec::new(),
        grains: Vec::new(),
        floor: FLOOR,
    }
}

/// The spout's mouth for `kind`: the sketch's `max(10, 2.2 · largest)` (sketch pixels), here.
fn mouth(kind: &SandKind) -> f32 {
    (2.2 * kind.largest()).max(30.0)
}

/// Heap: one spout onto the floor (the sketch's at (180, 130), 200 px/s), pouring `rate` px² a second.
pub fn heap(kinds: &[SandKind], rate: f32) -> Scene {
    let mut s = base("heap", kinds);
    s.spouts.push(Spout {
        kind: 0,
        at: sketch(180.0, 130.0),
        width: mouth(&kinds[0]),
        rate,
        speed: 600.0,
        ..Spout::default()
    });
    s
}

/// The sketch's pour rate (its px² a second) at its Rate `r`: `1500 + 4000 r + 9000 r²`.
pub fn sketch_rate(r: f32) -> f32 {
    1500.0 + 4000.0 * r + 9000.0 * r * r
}

/// The sketch's heap at `k` world px a sketch px (3 is the screen's; smaller is a smaller box for
/// smaller grains, so a heap of the same grains across): its box, its spout at (180, 130) pouring
/// `rate` sketch px² a second at 200 sketch px a second (both scaled to the box, the speed so a
/// grain's fall is alike at any size), on the screen's floor.
pub fn heap_scaled(kinds: &[SandKind], rate: f32, k: f32) -> Scene {
    let mut s = base("heap", kinds);
    let at = |x: f32, y: f32| Vec2::new((x - 180.0) * k, FLOOR - (620.0 - y) * k);
    let line = |a: Vec2, b: Vec2| Solid::Line { a, b, thickness: 6.0 * k };
    let (floor_l, floor_r) = (at(-20.0, 623.0), at(380.0, 623.0));
    s.solids =
        vec![line(floor_l, floor_r), line(at(3.0, -20.0), at(3.0, 623.0)), line(at(357.0, -20.0), at(357.0, 623.0))];
    s.spouts.push(Spout {
        kind: 0,
        at: at(180.0, 130.0),
        width: (2.2 * kinds[0].largest()).max(10.0 * k),
        rate: rate * k * k,
        speed: 600.0 * (k / 3.0).sqrt(),
        ..Spout::default()
    });
    s
}

/// Steps: a spout onto three shelves, so the sand heaps and spills from one to the next.
pub fn steps(kinds: &[SandKind], rate: f32) -> Scene {
    let mut s = base("steps", kinds);
    s.solids.extend([
        wall(3.0, 230.0, 196.0, 230.0, 4.0),
        wall(164.0, 380.0, 357.0, 380.0, 4.0),
        wall(3.0, 515.0, 200.0, 515.0, 4.0),
    ]);
    s.spouts.push(Spout {
        kind: 0,
        at: sketch(70.0, 60.0),
        width: mouth(&kinds[0]),
        rate: rate * 0.8,
        speed: 660.0,
        ..Spout::default()
    });
    s
}

/// Hourglass: a top bulb filled and settled, draining through a neck `neck` px wide between the
/// walls' faces (the sketch's glass, its neck from sketch y 300 to 340; the sketch's `nw` is between
/// the walls' middles, each wall 3 sketch px either side of its middle); the fill's outline closes
/// the neck until frame 0.
pub fn hourglass(kinds: &[SandKind], neck: f32, fullness: f32) -> Scene {
    let mut s = base("hourglass", kinds);
    let nw = neck / 3.0 + 2.0 * 3.0;
    let cx = 180.0;
    let (l, r, top, bot, ny0, ny1) = (34.0, 326.0, 26.0, 614.0, 300.0, 340.0);
    let glass = [(l, top), (l, 170.0), (cx - nw / 2.0, ny0), (cx - nw / 2.0, ny1), (l, 470.0), (l, bot)];
    s.solids.clear();
    for k in 0..glass.len() - 1 {
        let ((ax, ay), (bx, by)) = (glass[k], glass[k + 1]);
        s.solids.push(wall(ax, ay, bx, by, 3.0));
        s.solids.push(wall(360.0 - ax, ay, 360.0 - bx, by, 3.0));
    }
    s.solids.push(wall(l, bot, r, bot, 3.0));
    s.solids.push(wall(l, top, r, top, 3.0));
    let inset = 3.0;
    let outline = vec![
        sketch(l + inset, top + inset),
        sketch(l + inset, 170.0),
        sketch(cx - nw / 2.0, ny0),
        sketch(cx + nw / 2.0, ny0),
        sketch(r - inset, 170.0),
        sketch(r - inset, top + inset),
    ];
    s.fills.push(Fill { kind: 0, outline, fullness, level: 0.0, bands: 4.0 });
    s.floor = sketch(0.0, bot - 3.0).y;
    s
}

/// The hourglass's neck: its middle (world) and width.
pub fn hourglass_neck(neck: f32) -> (Vec2, f32) {
    (sketch(180.0, 320.0), neck)
}

/// Column: a block `height` px tall and `width` wide against the left wall, held by a gate on its
/// right that goes after the first frame.
pub fn column(kinds: &[SandKind], height: f32, width: f32) -> Scene {
    let mut s = base("column", kinds);
    let left = sketch(3.0, 0.0).x + 9.0;
    let outline = vec![
        Vec2::new(left, FLOOR - height),
        Vec2::new(left + width, FLOOR - height),
        Vec2::new(left + width, FLOOR),
        Vec2::new(left, FLOOR),
    ];
    s.gate.push(Solid::Line {
        a: Vec2::new(left + width + 6.0, FLOOR - height - 40.0),
        b: Vec2::new(left + width + 6.0, FLOOR),
        thickness: 12.0,
    });
    s.fills.push(Fill { kind: 0, outline, fullness: 1.0, level: 0.0, bands: 4.0 });
    s
}

/// Funnel: a V of two walls whose hole is `hole` px wide (at y -100), filled from the hole up to
/// `fullness` of the V's height (600 px), over the box's floor.
pub fn funnel(kinds: &[SandKind], hole: f32, fullness: f32) -> Scene {
    let mut s = base("funnel", kinds);
    let (y_hole, y_top) = (FUNNEL_HOLE, FUNNEL_HOLE - 600.0);
    let h = 0.5 * hole + 6.0;
    s.solids.push(Solid::Line { a: Vec2::new(-480.0, y_top), b: Vec2::new(-h, y_hole), thickness: 12.0 });
    s.solids.push(Solid::Line { a: Vec2::new(480.0, y_top), b: Vec2::new(h, y_hole), thickness: 12.0 });
    let outline = vec![
        Vec2::new(-470.0, y_top),
        Vec2::new(470.0, y_top),
        Vec2::new(0.5 * hole, y_hole),
        Vec2::new(-0.5 * hole, y_hole),
    ];
    s.fills.push(Fill { kind: 0, outline, fullness, level: 0.0, bands: 4.0 });
    s
}

/// The funnel's hole's height (world y).
pub const FUNNEL_HOLE: f32 = -100.0;
