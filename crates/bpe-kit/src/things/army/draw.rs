//! A battle drawn into a [`Frame`], as sprites: the plain ground, the fallen, the living fighters'
//! shadows and marks, the arrows in flight and the strikes' rays (`look` has every colour). The
//! marks are the sketch's clean ones: a round body in the side's colour with a short line for the
//! spear or the bow on the side it faces, a rider as a horse with its rider on it. A fighter
//! thrusts forward as it lunges (a rider shows its lance), flashes pale when struck, shows the
//! arrow on its bow while it draws, and sways a little at rest. Nothing else goes in the frame: the
//! squads' words and the winner are the editor's, never the video's.

use bpe_army::{Arrow, Battle, Fallen, Fighter, Kind, STEPS_PER_SECOND, Strike};
use bpe_core::maths::Maths;
use bpe_core::{Color, Gradient, Resolved, Settings, ThingId};
use bpe_gfx::{Frame, Particle};
use bpe_runtime::CameraView;
use glam::Vec2;

use super::field::{Field, SCALE};
use super::look::{self, linear};
use crate::SceneSettings;
use crate::paint::{Inputs, Paint, background_gpu};

/// The sprite shapes the marks use (`sprites.wgsl`).
const DOTS: u32 = 6;
const STREAKS: u32 = 9;

/// The picture of `battle` as it stands, for the scene `resolved` (its video's size, bloom and
/// exposure, and the Battle card's Field size). The whole field fills the picture of a 9:16 video
/// (a field of 4 screens is drawn a quarter as big); another shape shows it all, in the middle. The
/// editor's stage zooms in by changing `frame.camera` afterwards.
pub fn army_frame(resolved: &Resolved, battle: &Battle, frame: &mut Frame) {
    let s = resolved.things.get(&ThingId::ROOT).map(|r| SceneSettings::from_params(&r.params)).unwrap_or_default();
    let field = Field::of_resolved(resolved);
    frame.clear();
    frame.width = s.width.max(2);
    frame.height = s.height.max(2);
    frame.video = (frame.width, frame.height);
    frame.bloom = s.bloom;
    frame.exposure = s.exposure;
    frame.time = battle.time();
    frame.camera = whole_field(field, (frame.width, frame.height));
    frame.background_on_screen = true;
    let g = look::GROUND;
    let ground = Paint {
        colours: Gradient::even(&[Color::rgb(g[0], g[1], g[2]), Color::rgb(g[0], g[1], g[2])]),
        span: frame.height as f32,
        ..Paint::default()
    };
    frame.background = background_gpu(&ground, &Inputs::default(), &mut frame.gradients);
    let out = &mut frame.particles;
    let step = battle.step_no();
    out.extend(battle.fallen().iter().filter_map(|f| fallen_mark(field, f, step)));
    let living = || battle.fighters().iter().filter(|f| f.alive);
    out.extend(living().map(|f| shadow(field, f)));
    let time = battle.time();
    for f in living() {
        let order = battle.squads()[f.squad as usize].order;
        marks(field, f, Moment { step, sway: sway(f, order, time) }, out);
    }
    for a in battle.arrows() {
        out.extend(arrow_marks(field, a, step));
    }
    for s in battle.strikes() {
        spark_marks(field, s, step, out);
    }
}

/// When a fighter is drawn: the step, and how far its marks turn from its facing as it sways.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Moment {
    pub step: u32,
    pub sway: f32,
}

/// How far a fighter at rest sways from its facing at `time`, in radians: each to its own beat
/// (its pace and phase), up to 0.1 for a squad that doesn't keep its ranks and 0.03 for a drilled
/// one. Drawing only; the battle never reads it.
pub(crate) fn sway(f: &Fighter, order: f32, time: f32) -> f32 {
    if !f.at_rest {
        return 0.0;
    }
    (time * (1.2 + f.pace) + f.phase).det_sin() * 0.1 * (1.0 - 0.7 * order)
}

/// The camera that shows the whole `field` in a picture of `video` (width, height) pixels.
pub fn whole_field(field: Field, video: (u32, u32)) -> CameraView {
    let whole = field.world();
    let zoom = (video.0.max(2) as f32 / whole.x).min(video.1.max(2) as f32 / whole.y);
    CameraView { center: Vec2::ZERO, zoom, turn: 0.0 }
}

/// A streak (a capsule) at `at` along `angle`, `half_length` long each way and `half_width` wide
/// (world units).
fn streak(at: Vec2, angle: f32, half_length: f32, half_width: f32, colour: look::Rgba) -> Particle {
    let mut p = Particle::new(STREAKS, at, angle, half_width, linear(colour));
    p.style[0] = half_length.max(half_width);
    p
}

fn dot(at: Vec2, radius: f32, colour: look::Rgba) -> Particle {
    Particle::new(DOTS, at, 0.0, radius, linear(colour))
}

/// A fallen fighter, fading over [`look::FALLEN_FADE`] seconds; `None` once gone.
pub(crate) fn fallen_mark(field: Field, f: &Fallen, step: u32) -> Option<Particle> {
    let age = step.saturating_sub(f.step) as f32 / STEPS_PER_SECOND as f32;
    let alpha = look::FALLEN_ALPHA * (1.0 - age / look::FALLEN_FADE);
    if alpha <= 0.0 {
        return None;
    }
    let mut p =
        streak(field.to_world(Vec2::new(f.x, f.y)), f.facing, 2.4 * SCALE, 1.6 * SCALE, look::side_look(f.side).dark);
    p.color[3] = alpha;
    Some(p)
}

/// A living fighter's shadow, a little below and right of it.
fn shadow(field: Field, f: &Fighter) -> Particle {
    dot(field.to_world(Vec2::new(f.x + 1.4, f.y + 1.8)), f.kind.values().body * SCALE, look::SHADOW)
}

/// A living fighter's marks at moment `m`, turned to its facing (plus its sway): spearmen a spear
/// then the body, archers the body, the arrow while drawing, then the bow across their front, riders
/// the lance while lunging, the horse, its head and the rider; then its flash while struck, and the
/// light on top. A lunge carries the marks forward (0.9 field units at its height, riders 1.3) and
/// the spear a further 2.2.
pub(crate) fn marks(field: Field, f: &Fighter, m: Moment, out: &mut Vec<Particle>) {
    let r = f.kind.values().body * SCALE;
    let facing = f.facing + m.sway;
    let (sin, cos) = facing.det_sin_cos();
    let ahead = Vec2::new(cos, sin);
    let left = Vec2::new(-sin, cos);
    let thrust = (std::f32::consts::PI * f.lunge()).det_sin();
    let carried = if f.kind == Kind::Riders { 1.3 } else { 0.9 };
    let at = field.to_world(Vec2::new(f.x, f.y)) + ahead * (carried * thrust * SCALE);
    // A point `along` ahead and `across` to its left side (y down: the fighter's right hand).
    let local = |along: f32, across: f32| at + ahead * along + left * across;
    let line = 0.3 * SCALE;
    let main = look::side_look(f.side).main;
    match f.kind {
        Kind::Spearmen => {
            let spear = 1.35 * r + 2.2 * thrust * SCALE;
            out.push(streak(local(spear, 0.55 * r), facing, 1.35 * r, line, look::SPEAR));
            out.push(dot(at, r, main));
        }
        Kind::Archers => {
            out.push(dot(at, r, main));
            if f.drawing_bow() {
                // The arrow on the string, from just behind the body to past the bow.
                out.push(streak(local(0.85 * r, 0.0), facing, 1.35 * r, 0.28 * SCALE, look::ARROW));
            }
            out.push(streak(local(1.25 * r, 0.0), facing + std::f32::consts::FRAC_PI_2, 1.05 * r, line, look::BOW));
        }
        Kind::Riders => {
            if thrust > 0.0 {
                // The lance, couched on its right, out ahead as it strikes.
                let (from, to) = (0.2 * r, (0.2 + 1.5 * thrust) * r);
                out.push(streak(local((from + to) / 2.0, 0.5 * r), facing, (to - from) / 2.0, line, look::LANCE));
            }
            out.push(streak(at, facing, 1.05 * r, 0.58 * r, look::HORSE));
            out.push(dot(local(r, 0.0), 0.36 * r, look::HORSE));
            out.push(dot(local(-0.1 * r, 0.0), 0.46 * r, main));
        }
    }
    if let Some(struck) = f.struck_at {
        let age = m.step.saturating_sub(struck) as f32 / STEPS_PER_SECOND as f32;
        if age < look::FLASH_FOR {
            let size = if f.kind == Kind::Riders { 0.9 } else { 1.0 };
            let mut p = dot(at, size * r, look::FLASH);
            p.color[3] = look::FLASH_ALPHA.min((look::FLASH_FOR - age) / look::FLASH_FOR);
            out.push(p);
        }
    }
    out.push(dot(at + Vec2::new(-0.3 * r, -0.35 * r), 0.4 * r, look::HIGHLIGHT));
}

/// A strike's rays at `step`, for a quarter of a second: five orange ones where it landed, three
/// grey ones where it missed, flying out and fading. Each strike turns its rays its own way (by
/// where it is), so no two look alike.
pub(crate) fn spark_marks(field: Field, s: &Strike, step: u32, out: &mut Vec<Particle>) {
    let age = step.saturating_sub(s.step) as f32 / STEPS_PER_SECOND as f32;
    let p = age / look::SPARK_FOR;
    if p >= 1.0 {
        return;
    }
    let (n, colour) = if s.landed { (5, look::SPARK_HIT) } else { (3, look::SPARK_MISS) };
    let (near, far) = (0.6 + 1.2 * p, 1.4 + 2.6 * p);
    for i in 0..n {
        let angle = i as f32 * std::f32::consts::TAU / n as f32 + s.x;
        let (sin, cos) = angle.det_sin_cos();
        let mid = Vec2::new(s.x, s.y) + Vec2::new(cos, sin) * ((near + far) / 2.0);
        let mut ray = streak(field.to_world(mid), angle, (far - near) / 2.0 * SCALE, 0.225 * SCALE, colour);
        ray.color[3] = 1.0 - p;
        out.push(ray);
    }
}

/// An arrow in flight at `step`: its shadow on the ground and the arrow above it, highest halfway.
pub(crate) fn arrow_marks(field: Field, a: &Arrow, step: u32) -> [Particle; 2] {
    let flight = a.lands_at.saturating_sub(a.shot_at).max(1) as f32;
    let p = (step.saturating_sub(a.shot_at) as f32 / flight).clamp(0.0, 1.0);
    let (from, to) = (Vec2::new(a.from.0, a.from.1), Vec2::new(a.to.0, a.to.1));
    let at = from + (to - from) * p;
    let h = (std::f32::consts::PI * p).det_sin() * 20.0;
    let d = to - from;
    let angle = d.y.det_atan2(d.x);
    [
        streak(
            field.to_world(Vec2::new(at.x + 0.12 * h, at.y + 0.16 * h)),
            angle,
            2.6 * SCALE,
            0.35 * SCALE,
            look::SHADOW,
        ),
        streak(field.to_world(Vec2::new(at.x, at.y - 0.45 * h)), angle, 2.6 * SCALE, 0.28 * SCALE, look::ARROW),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::army::{add_squad, new_army_scene, setup_of};
    use bpe_army::Side;
    use bpe_core::{SlotId, Value};

    /// A place on one screen of field, in world units.
    fn world(x: f32, y: f32) -> Vec2 {
        Field::ONE.to_world(Vec2::new(x, y))
    }

    fn battle_of(scene: &bpe_core::Scene, reg: &bpe_core::Registry) -> (Resolved, Battle) {
        let resolved = crate::resolve_scene(scene, reg);
        let (setup, _) = setup_of(scene, &resolved).unwrap();
        (resolved, Battle::new(&setup))
    }

    #[test]
    fn a_setup_draws_its_fighters() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, world(135.0, 400.0)).unwrap();
        add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 3, 3, world(135.0, 100.0)).unwrap();
        add_squad(&mut scene, &reg, Side::Red, Kind::Archers, 2, 1, world(60.0, 60.0)).unwrap();
        let (resolved, battle) = battle_of(&scene, &reg);
        let mut frame = Frame::default();
        army_frame(&resolved, &battle, &mut frame);
        // A shadow each, then spearmen 3 marks, riders 4, archers 3.
        assert_eq!(frame.particles.len(), 38 + 27 * 3 + 9 * 4 + 2 * 3);
        assert_eq!((frame.width, frame.height, frame.camera.zoom), (1080, 1920, 1.0));
        assert!(frame.particles.iter().all(|p| p.place.iter().all(|v| v.is_finite())));
        // Every fighter's body is inside the picture.
        assert!(frame.particles.iter().all(|p| p.at().x.abs() < 540.0 && p.at().y.abs() < 960.0));
    }

    #[test]
    fn a_big_field_is_drawn_whole() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        scene.card_mut(ThingId::ROOT, SlotId::Battle).unwrap().params.set("field_size", Value::Number(4.0));
        // Squads near the big field's bottom-right and top-right corners, far outside the first screen (one above
        // the other, so they face straight up and down and their blocks stand as fitted).
        add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, Vec2::new(2000.0, 3700.0)).unwrap();
        add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 3, 3, Vec2::new(2000.0, -3800.0)).unwrap();
        let (resolved, battle) = battle_of(&scene, &reg);
        let mut frame = Frame::default();
        army_frame(&resolved, &battle, &mut frame);
        assert_eq!((frame.width, frame.height), (1080, 1920));
        assert!((frame.camera.zoom - 0.25).abs() < 1e-6 && frame.camera.center == Vec2::ZERO);
        // Every mark lands inside the picture once the camera shows it a quarter as big.
        let on_picture = |p: &Particle| {
            let at = p.at() * frame.camera.zoom;
            at.x.abs() < 540.0 && at.y.abs() < 960.0
        };
        assert!(frame.particles.iter().all(on_picture));
        // And some lie far outside one screen.
        assert!(frame.particles.iter().any(|p| p.at().x > 1900.0 && p.at().y > 3600.0));
        assert!(frame.particles.iter().any(|p| p.at().x > 1900.0 && p.at().y < -3600.0));
    }

    #[test]
    fn a_wide_video_fits_the_field() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let root = scene.things.get_mut(&ThingId::ROOT).unwrap();
        root.params.set("width", Value::Int(1920));
        root.params.set("height", Value::Int(1080));
        let (resolved, battle) = battle_of(&scene, &reg);
        let mut frame = Frame::default();
        army_frame(&resolved, &battle, &mut frame);
        assert_eq!((frame.width, frame.height), (1920, 1080));
        assert!((frame.camera.zoom - 1080.0 / 1920.0).abs() < 1e-6);
        // The field's corners land inside the picture.
        let corner = Field::ONE.world() / 2.0 * frame.camera.zoom;
        assert!(corner.x <= 960.0 && corner.y <= 540.0 + 1e-3, "{corner}");
    }

    #[test]
    fn an_arrow_rises_and_lands() {
        // An arrow from a real battle (archers shooting at archers), sent along a line of our own.
        let mut battle = Battle::new(&bpe_army::setups::get("archers_archers"));
        while battle.arrows().is_empty() {
            assert!(battle.step_no() < 1200, "the archers shoot within 20 s");
            battle.step();
        }
        let mut a = battle.arrows()[0];
        (a.from, a.to, a.shot_at, a.lands_at, a.side) = ((100.0, 300.0), (100.0, 100.0), 60, 120, Side::Blue);
        let at = |step| arrow_marks(Field::ONE, &a, step);
        let close = |p: Vec2, q: Vec2| (p - q).length() < 1e-3;
        assert!(close(at(60)[1].at(), world(100.0, 300.0)));
        assert!(close(at(120)[1].at(), world(100.0, 100.0)));
        // Halfway it is highest: 0.45 x 20 field units above its line.
        assert!(close(at(90)[1].at(), world(100.0, 200.0 - 9.0)));
        // Its shadow stays near the line, below and to the right.
        let shadow = at(90)[0].at();
        assert!(close(shadow, world(100.0 + 2.4, 200.0 + 3.2)));
        // Before it is shot and after it lands it is at its ends.
        assert!(close(at(0)[1].at(), world(100.0, 300.0)) && close(at(500)[1].at(), world(100.0, 100.0)));
    }

    #[test]
    fn the_fallen_fade_over_twenty_seconds() {
        let f = Fallen { x: 10.0, y: 20.0, facing: 0.0, side: Side::Red, kind: Kind::Riders, step: 600 };
        let alpha = |step| fallen_mark(Field::ONE, &f, step).map(|p| p.color[3]);
        assert!((alpha(600).unwrap() - 0.8).abs() < 1e-6);
        assert!((alpha(600 + 600).unwrap() - 0.4).abs() < 1e-6);
        assert_eq!(alpha(600 + 1200), None);
        assert_eq!(fallen_mark(Field::ONE, &f, 600).unwrap().color[..3], linear(look::RED.dark)[..3]);
    }

    /// Whether `p` is drawn in `colour` (whatever its alpha).
    fn coloured(p: &Particle, colour: look::Rgba) -> bool {
        p.color[..3] == linear(colour)[..3]
    }

    /// The example battle run until `found` picks a fighter out of it.
    fn until(found: impl Fn(&Battle) -> Option<usize>) -> (Battle, usize) {
        let mut battle = Battle::new(&bpe_army::setups::get("example"));
        loop {
            assert!(battle.step_no() < 60 * 60, "it happens within a minute");
            battle.step();
            if let Some(i) = found(&battle) {
                return (battle, i);
            }
        }
    }

    #[test]
    fn a_strike_shows_rays_and_a_flash() {
        let (battle, _) = until(|b| b.strikes().iter().any(|s| s.landed && s.step == b.step_no()).then_some(0));
        let step = battle.step_no();
        let mut rays = Vec::new();
        for s in battle.strikes() {
            spark_marks(Field::ONE, s, step, &mut rays);
        }
        assert!(rays.iter().all(|p| coloured(p, look::SPARK_HIT) || coloured(p, look::SPARK_MISS)));
        let fresh = battle.strikes().iter().filter(|s| s.step == step);
        assert!(rays.len() >= fresh.map(|s| if s.landed { 5 } else { 3 }).sum::<usize>());
        // A quarter of a second on, a strike's rays are gone.
        let mut later = Vec::new();
        spark_marks(Field::ONE, &battle.strikes()[0], battle.strikes()[0].step + 15, &mut later);
        assert!(later.is_empty());
        // The fighter it landed on (struck this step) flashes, full strength: one more mark than it has unstruck.
        let struck = battle.fighters().iter().find(|f| f.alive && f.struck_at == Some(step)).expect("someone was hit");
        let drawn = |f: &Fighter, step| {
            let mut out = Vec::new();
            marks(Field::ONE, f, Moment { step, ..Moment::default() }, &mut out);
            out
        };
        let now = drawn(struck, step);
        let flash = now.iter().find(|p| coloured(p, look::FLASH)).expect("a flash");
        assert!((flash.color[3] - look::FLASH_ALPHA).abs() < 1e-6);
        assert_eq!(drawn(struck, step + 10).len(), now.len() - 1, "gone after 0.16 s");
        // The whole frame carries them.
        let mut frame = Frame::default();
        army_frame(
            &crate::resolve_scene(&new_army_scene(&crate::registry(), ""), &crate::registry()),
            &battle,
            &mut frame,
        );
        assert!(frame.particles.iter().any(|p| coloured(p, look::SPARK_HIT)));
        assert!(frame.particles.iter().any(|p| coloured(p, look::FLASH)));
    }

    #[test]
    fn a_lunge_moves_the_marks() {
        let lunging =
            |b: &Battle| b.fighters().iter().position(|f| f.alive && f.kind == Kind::Spearmen && f.lunge() > 0.4);
        let (battle, i) = until(lunging);
        let f = &battle.fighters()[i];
        let mut out = Vec::new();
        marks(Field::ONE, f, Moment::default(), &mut out);
        let thrust = (std::f32::consts::PI * f.lunge()).det_sin();
        let (sin, cos) = f.facing.det_sin_cos();
        let ahead = Vec2::new(cos, sin);
        let body = out.iter().find(|p| coloured(p, look::side_look(f.side).main)).unwrap();
        let rest = Field::ONE.to_world(Vec2::new(f.x, f.y));
        assert!((body.at() - (rest + ahead * 0.9 * thrust * SCALE)).length() < 1e-3, "the body thrusts forward");
        let spear = out.iter().find(|p| coloured(p, look::SPEAR)).unwrap();
        let along = (spear.at() - rest).dot(ahead);
        let r = f.kind.values().body * SCALE;
        assert!((along - (1.35 * r + (0.9 + 2.2) * thrust * SCALE)).abs() < 1e-3, "the spear goes further");
    }

    #[test]
    fn a_drawn_bow_shows_its_arrow() {
        let (battle, i) = until(|b| b.fighters().iter().position(|f| f.alive && f.drawing_bow()));
        let f = &battle.fighters()[i];
        let mut out = Vec::new();
        marks(Field::ONE, f, Moment::default(), &mut out);
        assert_eq!(out.iter().filter(|p| coloured(p, look::ARROW)).count(), 1, "the arrow on the bow");
        assert_eq!(out.len(), 4, "the body, the arrow, the bow and the light");
    }

    #[test]
    fn a_fighter_at_rest_sways_a_little() {
        let battle = Battle::new(&bpe_army::setups::get("example"));
        let f = &battle.fighters()[0];
        assert!(f.at_rest);
        let most = |order| (0..600).map(|n| sway(f, order, n as f32 / 60.0).abs()).fold(0.0f32, f32::max);
        assert!((most(0.0) - 0.1).abs() < 0.01 && (most(1.0) - 0.03).abs() < 0.003, "{} {}", most(0.0), most(1.0));
        let other = &battle.fighters()[1];
        assert_ne!(sway(f, 0.9, 1.0), sway(other, 0.9, 1.0), "each to its own beat");
    }

    #[test]
    fn the_ground_is_plain_white() {
        let reg = crate::registry();
        let scene = new_army_scene(&reg, "");
        let (resolved, battle) = battle_of(&scene, &reg);
        let mut frame = Frame::default();
        army_frame(&resolved, &battle, &mut frame);
        let ends = frame.background.ends.expect("a plain two-colour blend");
        assert_eq!(ends[0], ends[1], "one colour top to bottom");
        assert_eq!(ends[0][..3], linear(look::GROUND)[..3]);
        assert!(look::GROUND[..3].iter().all(|&c| c > 220), "white-ish");
        assert!(frame.particles.is_empty(), "no patches on the ground");
    }
}
