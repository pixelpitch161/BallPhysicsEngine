//! The grains drawn (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 9).

use bpe_core::maths::Maths;
use std::sync::Arc;

use bpe_sand::draw::palette::{self, SHADES};
use bpe_sand::draw::sets;
use bpe_sand::numbers::GRAVITY;
use bpe_sand::scenes;
use bpe_sand::take::{TakeReader, TakeWriter};
use bpe_sand::{Grain, Palette, Preset, Sand, SandDraw, SandDrawGpu, SandGpu, SandKind, SandLook, Shapes};
use bpe_water::SolidField;
use bpe_water::draw::View;
use glam::Vec2;

struct Card {
    sand: Arc<SandGpu>,
    draw: Arc<SandDrawGpu>,
}

fn card() -> Option<Card> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(Card { sand: SandGpu::new(&device, &queue), draw: SandDrawGpu::new(&device, &queue) })
}

/// An open course over the screen (no solids).
fn open(kinds: &[SandKind]) -> SolidField {
    let layout = Sand::field_layout(kinds, Vec2::new(-560.0, -980.0), Vec2::new(560.0, 980.0));
    SolidField::build_least(layout, &[], bpe_water::drops::LEAST_WALL * layout.cell)
}

fn grain(at: Vec2, size: f32, kind: u8, shape: u8, level: u16) -> Grain {
    Grain { at, vel: Vec2::ZERO, angle: 0.0, spin: 0.0, size, kind, shape, level }
}

/// A black back, black solids, every kind Natural.
fn black(kinds: usize) -> SandLook {
    SandLook { back: [0.0; 3], solid: [0.0; 3], ..SandLook::of(Palette::Natural, kinds) }
}

/// Draws `grains` laid on a still body (no frames played).
fn draw(card: &Card, kinds: &[SandKind], grains: &[Grain], view: &View, look: &SandLook) -> Vec<u8> {
    let field = open(kinds);
    let mut sand = Sand::new(card.sand.clone(), &field, GRAVITY, kinds);
    sand.add(grains);
    let mut d = SandDraw::new(card.draw.clone(), &field, kinds);
    d.draw(&sand.buffers(), view, look);
    d.read()
}

fn fine() -> SandKind {
    SandKind { size: 1.0, mix: 1.0, ..SandKind::preset(Preset::BeachSand) }
}

/// 20,000 1 px grains on a lattice over a 200 x 200 patch, moved by `shift` px.
fn fine_patch(shift: f32) -> Vec<Grain> {
    let gap = 200.0 / (20_000f32).sqrt();
    let across = (200.0 / gap) as usize;
    (0..20_000)
        .map(|i| {
            let (c, r) = (i % across, i / across);
            let at = Vec2::new(-100.0 + gap * (c as f32 + 0.5), -100.0 + gap * (r as f32 + 0.5)) + Vec2::splat(shift);
            grain(at, 1.0, 0, 32, 0)
        })
        .collect()
}

fn brightness(pixels: &[u8]) -> f64 {
    pixels.chunks(4).map(|p| f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])).sum::<f64>() / 255.0
}

/// Fine grains add their true share of colour: the picture's brightness is their area times their
/// colours.
#[test]
fn fine_grains_keep_their_area() {
    let Some(card) = card() else { return };
    let kinds = [fine()];
    let grains = fine_patch(0.0);
    let view = View::screen(1.0);
    let pixels = draw(&card, &kinds, &grains, &view, &black(1));
    let area = Shapes::make(&kinds[0]).round().area;
    let want: f64 = grains
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let c = palette::colour(Palette::Natural, 0, i as u32, g.size);
            let shade = SHADES[i & 3];
            let sum: f32 = c.iter().map(|v| (v * shade).min(1.0)).sum();
            f64::from(sum * area * g.size * g.size)
        })
        .sum();
    let got = brightness(&pixels);
    eprintln!("fine patch: {got:.1} drawn, {want:.1} wanted");
    assert!((got / want - 1.0).abs() < 0.05, "{got} drawn for {want}");
}

/// A fine heap moved by part of a pixel keeps its brightness.
#[test]
fn moving_a_fine_heap_by_part_of_a_pixel_doesnt_flicker() {
    let Some(card) = card() else { return };
    let kinds = [fine()];
    let view = View::screen(1.0);
    let totals: Vec<f64> = [0.0, 0.25, 0.5, 0.75]
        .iter()
        .map(|&shift| brightness(&draw(&card, &kinds, &fine_patch(shift), &view, &black(1))))
        .collect();
    eprintln!("shifted: {totals:?}");
    for t in &totals {
        assert!((t / totals[0] - 1.0).abs() < 0.01, "{totals:?}");
    }
}

/// A body drawn twice draws the same bytes.
#[test]
fn a_still_body_draws_the_same_twice() {
    let Some(card) = card() else { return };
    let set = sets::grains();
    let mut sand = Sand::new(card.sand.clone(), &set.field, GRAVITY, &set.kinds);
    sand.add(&set.grains);
    let mut d = SandDraw::new(card.draw.clone(), &set.field, &set.kinds);
    let view = View::screen(0.25);
    d.draw(&sand.buffers(), &view, &set.look);
    let a = d.read();
    d.draw(&sand.buffers(), &view, &set.look);
    assert!(a == d.read(), "the same body drew differently");
    assert!(a.chunks(4).any(|p| p != &a[..4]), "something is drawn");
}

/// The signed distance from `p` to the convex polygon `hull` (inside below 0).
fn hull_distance(p: Vec2, hull: &[Vec2]) -> f32 {
    let mut twice = 0.0;
    for i in 0..hull.len() {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        twice += a.x * b.y - a.y * b.x;
    }
    let mut inside = -f32::INFINITY;
    let mut outside = f32::INFINITY;
    let mut out = false;
    for i in 0..hull.len() {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        let e = b - a;
        let n = if twice > 0.0 { Vec2::new(e.y, -e.x) } else { Vec2::new(-e.y, e.x) }.normalize();
        let side = (p - a).dot(n);
        inside = inside.max(side);
        if side > 0.0 {
            out = true;
        }
        let t = ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
        outside = outside.min((a + e * t).distance(p));
    }
    if out { outside } else { inside }
}

/// A rock covers its hull and nothing past it.
#[test]
fn a_rock_covers_its_hull_and_no_more() {
    let Some(card) = card() else { return };
    let kind = SandKind::preset(Preset::Rocky);
    let shapes = Shapes::make(&kind);
    let (shape, size, angle) = (5u8, 45.0, 0.7);
    let at = Vec2::new(10.0, 20.0);
    let rock = Grain { angle, ..grain(at, size, 0, shape, 0) };
    let view = View::screen(1.0);
    let look = black(1);
    let pixels = draw(&card, &[kind], &[rock], &view, &look);
    let (cs, sn) = (angle.det_cos(), angle.det_sin());
    let hull: Vec<Vec2> = shapes
        .get(shape, size)
        .hull
        .iter()
        .map(|p| {
            let l = *p * size;
            at + Vec2::new(cs * l.x - sn * l.y, sn * l.x + cs * l.y)
        })
        .collect();
    let (mut inside, mut covered) = (0, 0);
    for y in 0..view.height {
        for x in 0..view.width {
            let i = ((y * view.width + x) * 4) as usize;
            let lit = pixels[i] as u32 + pixels[i + 1] as u32 + pixels[i + 2] as u32;
            let w = view.lo + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / view.scale;
            let d = hull_distance(w, &hull);
            if lit > 0 {
                assert!(d < 1.0, "a pixel {d} px past the hull is drawn ({lit})");
            }
            if d < -0.5 {
                inside += 1;
                if lit > 60 {
                    covered += 1;
                }
            }
        }
    }
    eprintln!("rock: {covered} of {inside} pixels inside covered");
    assert!(inside > 400 && covered * 100 >= inside * 95, "{covered} of {inside}");
}

/// The sketch's lit disc at its middle: the colour at its gradient's place there.
fn middle_colour(rgb: [f32; 3], shade: f32) -> [f32; 3] {
    let c0 = Vec2::new(-0.28, -0.4);
    let (r0, dr) = (0.05f32, 0.95f32);
    let dc = -c0;
    let a = dc.dot(dc) - dr * dr;
    let qq = -c0;
    let b = qq.dot(dc) + r0 * dr;
    let c = qq.dot(qq) - r0 * r0;
    let t = ((b - (b * b - a * c).max(0.0).sqrt()) / a).clamp(0.0, 1.0);
    rgb.map(|v| {
        let v = v * 255.0;
        let s0 = (v * shade * 1.02 + 16.0).clamp(0.0, 255.0);
        let s1 = (v * shade).clamp(0.0, 255.0);
        (s0 + (s1 - s0) * (t / 0.6)) / 255.0
    })
}

/// Rainbow grains at levels 0, 16 and 32 take the palette's colours at those levels.
#[test]
fn palettes_band_by_level() {
    let Some(card) = card() else { return };
    let kinds = [SandKind { size: 40.0, mix: 1.0, corners: 0.0, ..SandKind::default() }];
    let view = View::screen(1.0);
    let at = |k: usize| view.lo + Vec2::new(300.5 + 100.0 * k as f32, 400.5);
    let grains: Vec<Grain> = [0u16, 16, 32].iter().enumerate().map(|(k, &l)| grain(at(k), 40.0, 0, 0, l)).collect();
    let look = SandLook { back: [0.0; 3], ..SandLook::of(Palette::Rainbow, 1) };
    let pixels = draw(&card, &kinds, &grains, &view, &look);
    let table = Palette::Rainbow.table().unwrap();
    for (k, &level) in [0usize, 16, 32].iter().enumerate() {
        let p = at(k) - view.lo;
        let i = ((p.y as u32 * view.width + p.x as u32) * 4) as usize;
        let want = middle_colour(table[level].map(|v| v / 255.0), SHADES[k & 3]);
        for c in 0..3 {
            let got = f32::from(pixels[i + c]) / 255.0;
            assert!((got - want[c]).abs() < 2.0 / 255.0, "level {level}: {:?} for {want:?}", &pixels[i..i + 3]);
        }
    }
}

/// A take's moment draws exactly as the body did at that frame.
#[test]
fn a_moment_draws_as_the_body_does() {
    let Some(card) = card() else { return };
    let kinds = vec![
        SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) },
        SandKind { size: 30.0, ..SandKind::preset(Preset::Rocky) },
    ];
    let mut scene = scenes::heap(&kinds, 0.5 * scenes::SKETCH_RATE);
    let mut rocks = scene.spouts[0];
    rocks.kind = 1;
    rocks.at.x += 200.0;
    rocks.width = 90.0;
    scene.spouts.push(rocks);
    let mut run = scene.start(&card.sand);
    let dir = std::env::temp_dir().join(format!("bpe-sand-draw-moment-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let mut writer = TakeWriter::new(&dir).unwrap();
    writer.push(&run.sand).unwrap();
    for _ in 0..40 {
        run.frame();
        writer.push(&run.sand).unwrap();
    }
    writer.finish().unwrap();
    let view = View::screen(0.5);
    let look = SandLook::of(Palette::DesertDusk, kinds.len());
    let mut d = SandDraw::new(card.draw.clone(), &run.scene.field(false), &kinds);
    d.draw(&run.sand.buffers(), &view, &look);
    let live = d.read();
    let mut reader = TakeReader::open(&dir).unwrap();
    let moment = reader.moment(40).unwrap().clone();
    assert!(moment.looks.iter().any(|l| l.kind == 1), "rocks were poured");
    d.draw_moment(&moment, &view, &look);
    let kept = d.read();
    let differ = live.iter().zip(&kept).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes differ");
    std::fs::remove_dir_all(&dir).ok();
}

/// The shader's table of shapes has room for every kind's shapes and the round one.
#[test]
fn the_shapes_table_matches_the_shader() {
    let source = include_str!("../src/draw/shaders/grains.wgsl");
    assert!(source.contains(&format!("const SHAPES_A_KIND: u32 = {}u;", bpe_sand::numbers::SHAPES + 1)));
    assert!(source.contains(&format!("const ROUND: u32 = {}u;", bpe_sand::shape::ROUND)));
    assert!(source.contains(&format!("const STONE_FROM: f32 = {:.1};", palette::STONE_FROM)));
    assert!(source.contains(&format!("const ROUND_BELOW: f32 = {:.1};", bpe_sand::numbers::ROUND_BELOW)));
}
