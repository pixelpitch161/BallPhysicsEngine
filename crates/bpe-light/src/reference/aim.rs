//! The editor's two helpers worked out with the exact tracer (Light mode part 3, plan decision 10): the **aim guide**
//! (where the middle of a light's beam goes, surface by surface, at one colour) and the **light probe** (the colours
//! and the strength of the light passing near a point). Both run on the processor; neither is ever in a picture.

use super::{Ledger, LightKind, Material, ProbeEvent, Sink, State, Tracer, V2, Wall, enter_room, send};
use crate::geom::{self, EPS_QUERY};
use crate::optics::spectrum::LANES;
use crate::optics::{self, LAMBDA_MAX, LAMBDA_MIN};
use crate::scene::{Finish, LightScene};

/// The most stops an aim guide has.
pub const AIM_STOPS: usize = 64;

/// One place the aim guide's path meets something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimStop {
    /// Where, in metres (y up).
    pub at: V2,
    /// What it met: a piece's index, or a wall (`path::wall_id`); -10 where it ends with nothing met (the stop limit).
    pub piece: i32,
    /// Whether the path ends here.
    pub end: bool,
}

/// Where the middle of light `light`'s beam goes at `nm`: its start, then every surface that turns it (bends,
/// reflects) or ends it, taking the stronger way at glass and half mirrors. Empty for a light that has no one middle
/// (a lamp or a strip) and for a light with no power.
pub fn aim(scene: &LightScene, light: usize, nm: f64) -> Vec<AimStop> {
    let Some(l) = scene.lights.get(light) else { return Vec::new() };
    let pose = geom::pose_at(&l.motion, 0.0, false);
    let half = [f64::from(scene.table.size.x) / 2.0, f64::from(scene.table.size.y) / 2.0];
    let mut pos = pose.to_world([0.0, 0.0]);
    let dir = geom::norm(pose.dir_to_world([1.0, 0.0]));
    match l.kind {
        LightKind::Beam { enter: true, .. } => match enter_room(pos, dir, half) {
            Some(p) => pos = p,
            None => return Vec::new(),
        },
        LightKind::Lamp { .. } | LightKind::Strip { .. } => return Vec::new(),
        _ => {}
    }
    if pos[0].abs() > half[0] || pos[1].abs() > half[1] {
        return Vec::new();
    }
    let tracer = Tracer::new(scene);
    let mut s = State {
        pos,
        dir,
        lanes: [nm; LANES],
        energy: [1.0, 0.0, 0.0, 0.0],
        alive: [true, false, false, false],
        fs: 0.5,
        time: 0.0,
        medium: tracer.medium_at(pos, 0.0),
        events: 0,
        scatters: 0,
        start: 1.0,
        moment: 0.0,
        seed: 0,
        dist: 0.0,
        fade: 0.0,
    };
    let mut stops = vec![AimStop { at: pos, piece: -10, end: false }];
    let stop = |stops: &mut Vec<AimStop>, at: V2, piece: i32, end: bool| stops.push(AimStop { at, piece, end });
    while stops.len() < AIM_STOPS {
        let Some(hit) = tracer.next_hit(s.pos, s.dir, 0.0, f64::INFINITY) else { break };
        if !hit.t.is_finite() {
            break;
        }
        s.pos = geom::add(s.pos, geom::mul(s.dir, hit.t));
        let facing = if geom::dot(s.dir, hit.normal) < 0.0 { hit.normal } else { geom::mul(hit.normal, -1.0) };
        if hit.id < 0 {
            let side = (-1 - hit.id) as usize;
            if let Wall::Mirror = scene.table.walls[side] {
                s.dir = geom::norm(optics::reflect(s.dir, facing));
                stop(&mut stops, s.pos, hit.id, false);
                continue;
            }
            stop(&mut stops, s.pos, hit.id, true);
            return stops;
        }
        let piece = &scene.pieces[hit.id as usize];
        if Tracer::acting(piece) {
            match piece.material {
                Material::Mirror(_) => s.dir = geom::norm(optics::reflect(s.dir, facing)),
                Material::HalfMirror { reflect } => {
                    if reflect > 0.5 {
                        s.dir = geom::norm(optics::reflect(s.dir, facing));
                    }
                }
                _ => {
                    stop(&mut stops, s.pos, hit.id, true);
                    return stops;
                }
            }
            stop(&mut stops, s.pos, hit.id, false);
            continue;
        }
        let past = geom::add(s.pos, geom::mul(s.dir, EPS_QUERY));
        let after = tracer.medium_at(past, 0.0);
        let frosted = matches!(piece.finish, Finish::Frosted { .. }) && (after == hit.id || s.medium == hit.id);
        if frosted {
            stop(&mut stops, s.pos, hit.id, true);
            return stops;
        }
        let n1 = tracer.index(s.medium, nm, s.pos, 0.0);
        let n2 = tracer.index(after, nm, s.pos, 0.0);
        if n1 == n2 {
            s.medium = after;
            continue;
        }
        let (rs, rp) = optics::fresnel(n1, n2, -geom::dot(s.dir, facing));
        if 0.5 * (rs + rp) > 0.5 {
            s.dir = geom::norm(optics::reflect(s.dir, facing));
        } else {
            s.dir = geom::norm(optics::refract(s.dir, facing, n1, n2).unwrap_or(s.dir));
            s.medium = after;
        }
        stop(&mut stops, s.pos, hit.id, false);
    }
    if let Some(last) = stops.last_mut() {
        last.end = true;
    }
    stops
}

/// Bins of the probe's spectrum: 10 nm each from 380 to 780.
pub const PROBE_BINS: usize = 40;

/// What the probe found near a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Sampled {
    /// The light in each 10 nm bin, per square metre (the light passing times the length of path inside the circle,
    /// over the circle's area).
    pub spectrum: [f64; PROBE_BINS],
    /// All of it.
    pub light: f64,
}

/// The light passing within `radius` metres of `at`: `paths` paths sent from every light as the exact tracer sends
/// them (`render`), every segment's lanes added into their bins by the length of it inside the circle.
pub fn sample_near(scene: &LightScene, at: V2, radius: f64, paths: u64, seed: u32) -> Sampled {
    let mut probe = Probe { at, radius: radius.max(1e-6), bins: [0.0; PROBE_BINS], ledger: Ledger::default() };
    send(scene, &mut probe, paths, seed, true);
    let area = std::f64::consts::PI * probe.radius * probe.radius;
    let spectrum = probe.bins.map(|v| v / area);
    Sampled { light: spectrum.iter().sum(), spectrum }
}

struct Probe {
    at: V2,
    radius: f64,
    bins: [f64; PROBE_BINS],
    ledger: Ledger,
}

impl Sink for Probe {
    fn line(&mut self, _: V2, _: V2, _: [f64; 3], _: [f64; 3]) {}
    fn point(&mut self, _: V2, _: [f64; 3]) {}
    fn event(&mut self, _: ProbeEvent) {}
    fn ledger(&mut self) -> Option<&mut Ledger> {
        Some(&mut self.ledger)
    }
    fn segment(&mut self, a: V2, b: V2, lanes: &[f64; LANES], light: &[f64; LANES]) {
        let inside = chord(a, b, self.at, self.radius);
        if inside <= 0.0 {
            return;
        }
        for l in 0..LANES {
            if light[l] > 0.0 {
                let f = ((lanes[l] - LAMBDA_MIN) / (LAMBDA_MAX - LAMBDA_MIN) * PROBE_BINS as f64) as usize;
                self.bins[f.min(PROBE_BINS - 1)] += light[l] * inside;
            }
        }
    }
}

/// The length of segment `a`-`b` inside the circle round `c` of radius `r`.
fn chord(a: V2, b: V2, c: V2, r: f64) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = geom::len(d);
    if len <= 0.0 {
        return 0.0;
    }
    let u = [d[0] / len, d[1] / len];
    let ac = [c[0] - a[0], c[1] - a[1]];
    let along = geom::dot(ac, u);
    let off2 = geom::dot(ac, ac) - along * along;
    let h2 = r * r - off2;
    if h2 <= 0.0 {
        return 0.0;
    }
    let h = h2.sqrt();
    ((along + h).min(len) - (along - h).max(0.0)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Glass, Light, Metal, Outline, Piece, Pose, Table};
    use glam::Vec2;

    fn table() -> LightScene {
        LightScene::new(Table::new(Vec2::new(1.0, 1.0), Wall::Black))
    }

    #[test]
    fn the_aim_turns_ninety_degrees_at_a_mirror_at_forty_five() {
        let mut s = table();
        s.pieces.push(Piece::new(
            Outline::line(Vec2::new(-0.1, 0.0), Vec2::new(0.1, 0.0)),
            Material::Mirror(Metal::Silver),
            Pose::at(0.0, 0.0).turned(std::f32::consts::FRAC_PI_4),
        ));
        s.lights.push(Light::beam(Vec2::new(-0.3, 0.0), 0.0, 0.02, 1.0));
        let stops = aim(&s, 0, 550.0);
        assert_eq!(stops.len(), 3, "{stops:?}");
        assert!(geom::len([stops[1].at[0], stops[1].at[1]]) < 1e-9, "{stops:?}");
        // From the mirror at the middle straight up to the top wall.
        assert!((stops[2].at[0]).abs() < 1e-6 && (stops[2].at[1] - 0.5).abs() < 1e-6, "{stops:?}");
        assert!(stops[2].end && !stops[1].end);
    }

    #[test]
    fn the_aim_bends_by_snell_at_glass_and_turns_back_where_glass_holds_it() {
        let mut s = table();
        // A slab: the aim enters at 30° and leaves parallel to where it came in.
        s.pieces.push(Piece::glass(Outline::rect(0.2, 0.6), Glass::Crown, Pose::IDENTITY));
        let a = 30f32.to_radians();
        s.lights.push(Light::beam(Vec2::new(-0.3, -0.1), a, 0.02, 1.0));
        let stops = aim(&s, 0, 550.0);
        assert!(stops.len() >= 4, "{stops:?}");
        let d = |i: usize| geom::norm([stops[i + 1].at[0] - stops[i].at[0], stops[i + 1].at[1] - stops[i].at[1]]);
        let inside = d(1);
        let n = optics::glass_curve(Glass::Crown).index(550.0, 1.0);
        let sin_in = inside[1];
        assert!((f64::from(a).sin() - n * sin_in).abs() < 1e-6, "Snell: {} vs {}", f64::from(a).sin(), n * sin_in);
        let out = d(2);
        assert!((out[1] - f64::from(a).sin()).abs() < 1e-6, "{out:?}");

        // A ray inside glass meeting a face past the critical angle reflects.
        let mut s = table();
        s.pieces.push(Piece::glass(Outline::rect(0.8, 0.2), Glass::Flint, Pose::IDENTITY));
        s.lights.push(Light::laser(Vec2::new(-0.2, -0.05), 50f32.to_radians(), 550.0, 1.0));
        let stops = aim(&s, 0, 550.0);
        // Up to the top face, back down to the bottom face: still inside.
        assert!(stops.len() >= 3, "{stops:?}");
        assert!((stops[1].at[1] - 0.1).abs() < 1e-6 && (stops[2].at[1] + 0.1).abs() < 1e-6, "{stops:?}");
    }

    #[test]
    fn a_lamp_has_no_aim() {
        let mut s = table();
        s.lights.push(Light::lamp(Vec2::ZERO, 0.0, 1.0));
        assert!(aim(&s, 0, 550.0).is_empty());
        assert!(aim(&s, 3, 550.0).is_empty());
    }

    #[test]
    fn the_probe_near_a_laser_finds_its_colour_and_nothing_away_from_it() {
        let mut s = table();
        s.lights.push(Light::laser(Vec2::new(-0.4, 0.0), 0.0, 532.0, 1.0));
        let near = sample_near(&s, [0.0, 0.0], 0.01, 2000, 7);
        let bin = ((532.0 - LAMBDA_MIN) / 10.0) as usize;
        assert!(near.light > 0.0);
        assert!((near.spectrum[bin] - near.light).abs() < 1e-9 * near.light, "{near:?}");
        let away = sample_near(&s, [0.0, 0.2], 0.01, 2000, 7);
        assert_eq!(away.light, 0.0);
    }

    #[test]
    fn a_chord_is_the_length_inside() {
        assert!((chord([-1.0, 0.0], [1.0, 0.0], [0.0, 0.0], 0.5) - 1.0).abs() < 1e-12);
        assert!((chord([0.0, 0.0], [1.0, 0.0], [0.0, 0.0], 0.5) - 0.5).abs() < 1e-12);
        assert_eq!(chord([-1.0, 1.0], [1.0, 1.0], [0.0, 0.0], 0.5), 0.0);
    }
}
