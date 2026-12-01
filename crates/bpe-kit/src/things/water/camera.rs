//! A Water scene's camera (Water mode part 9c, `docs/superpowers/plans/water-mode/part9-big-courses.md`):
//! the keyed shot (Position and Zoom), and, with Follow on, the travel that keeps the shot on the water's
//! front, its busiest part, all of it or a thing, worked out frame by frame from frame 0 off the follow
//! maps (`bpe_water::follow`) as the Balls camera's spring is (`things/camera/sim.rs`). Nothing here
//! is physics: the water never depends on the camera, and the maps are made whether anything follows.

use std::hash::{DefaultHasher, Hash, Hasher};

use bpe_core::maths::Maths;
use bpe_core::{Address, Registry, Scene, Settings, SlotId, Target, ThingId, Value};
use bpe_water::follow::{FollowFrame, Spot};
use glam::Vec2;

use crate::modules::water::{SCREEN, WaterWorld};
use crate::things::camera::{CameraSettings, FollowWater};

/// Steps of the camera's spring a water frame.
const SPRING_STEPS: u32 = 4;
/// A water frame, in seconds.
const FRAME: f32 = 1.0 / 60.0;
/// How long the target's speed (for Lead) is smoothed over, in seconds: the front and the busiest water
/// move in 64 px steps as blocks come and go, so one frame's step is no speed to lead by.
const SPEED_SMOOTHING: f32 = 0.25;
/// The most speed Lead leads by (px/s), so a jump of the target never throws the shot.
const MOST_LEAD_SPEED: f32 = 3000.0;

/// The camera's keyed shot at water time `tau`: its middle and its zoom.
pub fn keyed_at(scene: &Scene, reg: &Registry, tau: f64) -> (Vec2, f32) {
    match crate::camera_of(scene) {
        Some(camera) => {
            let at = |key: &str| scene.value_at_time(reg, &Address::own(camera, key), tau);
            let centre = match at("position") {
                Some(Value::Vec2([x, y])) => Vec2::new(x, y),
                _ => Vec2::ZERO,
            };
            let zoom = match at("zoom") {
                Some(Value::Number(z)) if z > 0.0 && z.is_finite() => z as f32,
                _ => 1.0,
            };
            (centre, zoom)
        }
        None => (Vec2::ZERO, 1.0),
    }
}

/// The course's size in world pixels (it is centred on the world's middle), from the scene's Water card.
pub fn course_size_of(scene: &Scene) -> Vec2 {
    let card = scene.things.get(&ThingId::ROOT).and_then(|t| t.slots.get(&SlotId::Water));
    card.map_or(SCREEN, |card| WaterWorld::from_params(&card.params).course_size())
}

/// What the follow has to go on: what to follow at the end of each water frame played so far, the
/// moving parts' things in the body's order, and a number that changes whenever the frames are of
/// other water (a new draft body, another take).
#[derive(Clone, Copy, Debug)]
pub struct FollowData<'a> {
    pub frames: &'a [FollowFrame],
    pub parts: &'a [ThingId],
    pub id: u64,
}

/// Where the travel is between two water frames.
#[derive(Clone, Copy, Debug, Default)]
struct Travel {
    pos: Vec2,
    vel: Vec2,
    zoom: f32,
    /// The target last frame, and its speed smoothed (for Lead).
    last: Option<Vec2>,
    speed: Vec2,
}

/// The camera's shots, worked out once and kept: the travel at each water moment it has the follow
/// maps for, started again when the camera, the course or the water changes.
#[derive(Debug, Default)]
pub struct Shots {
    key: Option<u64>,
    /// The shot's middle and zoom at each moment (moment `m`: after `m` water frames).
    track: Vec<(Vec2, f32)>,
    travel: Travel,
}

impl Shots {
    pub fn new() -> Shots {
        Shots::default()
    }

    /// The camera's 9:16 shot at water time `tau`: its middle and its size, in world pixels. With
    /// Follow on and `data`, the shot follows the water (holding its last shot where the maps run
    /// out) and stays on the course; without, it is the keyed shot.
    pub fn shot_at(&mut self, scene: &Scene, reg: &Registry, tau: f64, data: Option<FollowData>) -> (Vec2, Vec2) {
        self.shots_at(scene, reg, &[tau], data)[0]
    }

    /// [`Shots::shot_at`] at each of `taus`.
    pub fn shots_at(
        &mut self,
        scene: &Scene,
        reg: &Registry,
        taus: &[f64],
        data: Option<FollowData>,
    ) -> Vec<(Vec2, Vec2)> {
        let keyed = |tau: f64| {
            let (centre, zoom) = keyed_at(scene, reg, tau);
            (centre, SCREEN / zoom)
        };
        let settings =
            crate::camera_of(scene).and_then(|c| scene.things.get(&c)).map(|t| CameraSettings::from_params(&t.params));
        let course = course_size_of(scene);
        let Some(s) = settings.filter(|s| s.follow) else {
            return taus.iter().map(|&t| keyed(t)).collect();
        };
        // (Following with nothing to follow yet: the keyed shot, on the course as the travel will be.)
        let Some(data) = data else {
            return taus.iter().map(|&t| keyed(t)).map(|(c, shot)| (kept_in(c, shot, course, &s), shot)).collect();
        };
        let camera = crate::camera_of(scene).unwrap_or(ThingId::ROOT);
        let key = key_of(scene, camera, course, &data);
        if self.key != Some(key) {
            *self = Shots { key: Some(key), ..Shots::default() };
        }
        let most = data.frames.len();
        taus.iter()
            .map(|&tau| {
                let at = tau.max(0.0) * 60.0;
                let m = at.floor() as usize;
                // (Moment `m` needs the map of frame `m - 1`; the track goes to the maps' end.)
                while self.track.len() <= (m + 1).min(most) {
                    let n = self.track.len();
                    let shot = self.step(scene, reg, &s, n, &data);
                    self.track.push(shot);
                }
                let last = self.track.len() - 1;
                let (a, b) = (self.track[m.min(last)], self.track[(m + 1).min(last)]);
                let f = if m < last { (at - m as f64) as f32 } else { 0.0 };
                let centre = a.0.lerp(b.0, f);
                let zoom = a.1 + (b.1 - a.1) * f;
                let shot = SCREEN / zoom.max(0.01);
                (kept_in(centre, shot, course, &s), shot)
            })
            .collect()
    }

    /// The shot at moment `n` (the track's next).
    fn step(&mut self, scene: &Scene, reg: &Registry, s: &CameraSettings, n: usize, data: &FollowData) -> (Vec2, f32) {
        let time = n as f64 / 60.0;
        let (key, key_zoom) = keyed_at(scene, reg, time);
        let camera = crate::camera_of(scene).unwrap_or(ThingId::ROOT);
        let amount = match scene.value_at_time(reg, &Address::own(camera, "follow_amount"), time) {
            Some(Value::Number(a)) if a.is_finite() => (a as f32).clamp(0.0, 1.0),
            _ => s.follow_amount.clamp(0.0, 1.0),
        };
        if n == 0 {
            self.travel = Travel { pos: key, vel: Vec2::ZERO, zoom: key_zoom, last: None, speed: Vec2::ZERO };
            return (key, key_zoom);
        }
        let frame = &data.frames[n - 1];
        let target = target_of(scene, s, frame, data.parts, camera);
        let t = &mut self.travel;
        let omega = 40.0 + (2.0 - 40.0) * s.smoothness.clamp(0.0, 1.0);
        match target {
            Some(spot) => {
                if let Some(l) = t.last {
                    let step = (spot.centre - l) / FRAME;
                    t.speed += (step - t.speed) * (1.0 - (-FRAME / SPEED_SMOOTHING).det_exp());
                }
                t.last = Some(spot.centre);
                let mut goal = spot.centre + t.speed.clamp_length_max(MOST_LEAD_SPEED) * s.lead.clamp(0.0, 2.0);
                // Slack: the target roams the middle of the shot without moving the camera.
                let slack = SCREEN / key_zoom.max(0.01) * 0.5 * s.slack.clamp(0.0, 0.8);
                let d = goal - t.pos;
                goal = t.pos
                    + Vec2::new(
                        d.x.signum() * (d.x.abs() - slack.x).max(0.0),
                        d.y.signum() * (d.y.abs() - slack.y).max(0.0),
                    );
                let aim = key.lerp(goal, amount);
                let goal_zoom = if s.fit_all {
                    let need = (spot.half + s.fit_margin.max(0.0)).max(Vec2::splat(1.0));
                    key_zoom.min((SCREEN.x * 0.5 / need.x).min(SCREEN.y * 0.5 / need.y))
                } else {
                    key_zoom
                };
                let dt = FRAME / SPRING_STEPS as f32;
                for _ in 0..SPRING_STEPS {
                    if s.smoothness <= 0.0 {
                        t.pos = aim;
                        t.vel = Vec2::ZERO;
                        t.zoom = goal_zoom;
                    } else {
                        let accel = (aim - t.pos) * (omega * omega) - t.vel * (2.0 * omega);
                        t.vel += accel * dt;
                        t.pos += t.vel * dt;
                        t.zoom += (goal_zoom - t.zoom) * (1.0 - (-omega * dt).det_exp());
                    }
                }
            }
            // Nothing to follow: hold, and start the target's speed again when it comes back.
            None => {
                t.vel = Vec2::ZERO;
                t.last = None;
                t.speed = Vec2::ZERO;
            }
        }
        (t.pos, if s.fit_all { t.zoom } else { key_zoom })
    }
}

/// What the camera follows at the end of a frame, if there is anything.
fn target_of(scene: &Scene, s: &CameraSettings, frame: &FollowFrame, parts: &[ThingId], me: ThingId) -> Option<Spot> {
    match s.follow_water {
        FollowWater::TheFront => frame.front,
        FollowWater::TheBusiestWater => frame.busiest,
        FollowWater::AllTheWater => frame.all,
        FollowWater::AThing => {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (mut sum, mut n) = (Vec2::ZERO, 0.0);
            for id in &scene.order {
                if *id == me || !crate::things::water::is_placed(&scene.things[id].kind) {
                    continue;
                }
                if !matches(scene, &s.follow_thing, me, *id) {
                    continue;
                }
                let place = match parts.iter().position(|p| p == id).and_then(|i| frame.parts.get(i)) {
                    Some(p) => *p,
                    None => scene.things[id].transform.position,
                };
                lo = lo.min(place);
                hi = hi.max(place);
                sum += place;
                n += 1.0;
            }
            (n > 0.0).then(|| Spot { centre: sum / n, half: (hi - lo) * 0.5 })
        }
    }
}

fn matches(scene: &Scene, target: &Target, me: ThingId, other: ThingId) -> bool {
    scene.target_matches(target, me, other)
}

/// `centre` moved so a shot `shot` across stays on the course (centred on it where the course is
/// smaller), then inside the World box when Stay inside is on.
fn kept_in(mut centre: Vec2, shot: Vec2, course: Vec2, s: &CameraSettings) -> Vec2 {
    let clamp = |centre: &mut Vec2, middle: Vec2, size: Vec2| {
        for axis in 0..2 {
            let room = (size[axis] - shot[axis]) * 0.5;
            centre[axis] =
                if room <= 0.0 { middle[axis] } else { centre[axis].clamp(middle[axis] - room, middle[axis] + room) };
        }
    };
    clamp(&mut centre, Vec2::ZERO, course);
    if s.stay_inside {
        clamp(&mut centre, s.box_centre, s.box_size.abs());
    }
    centre
}

/// What the shots depend on besides the time: the camera (its settings and keys), the course's size and
/// the water followed.
fn key_of(scene: &Scene, camera: ThingId, course: Vec2, data: &FollowData) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{:?}", scene.things.get(&camera)).hash(&mut h);
    for (a, track) in &scene.tracks {
        if a.thing == camera {
            format!("{a:?}{track:?}").hash(&mut h);
        }
    }
    if CameraSettings::from_params(&scene.things[&camera].params).follow_water == FollowWater::AThing {
        for id in &scene.order {
            if let Some(t) = scene.things.get(id) {
                format!("{id:?}{:?}{:?}", t.transform.position, t.tags).hash(&mut h);
            }
        }
    }
    course.x.to_bits().hash(&mut h);
    course.y.to_bits().hash(&mut h);
    data.id.hash(&mut h);
    data.parts.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(f: impl FnOnce(&mut bpe_core::Params)) -> (Scene, crate::Kit) {
        let kit = crate::kit();
        let reg = &kit.registry;
        let mut scene = crate::things::water::new_water_scene(reg, "");
        let camera = crate::ensure_camera(&mut scene, reg);
        let p = &mut scene.things.get_mut(&camera).unwrap().params;
        p.set("follow", Value::Bool(true));
        f(p);
        (scene, kit)
    }

    fn spot(x: f32, y: f32) -> Option<Spot> {
        Some(Spot { centre: Vec2::new(x, y), half: Vec2::splat(100.0) })
    }

    /// A front that moves down a tall course a block a frame.
    fn front_down(frames: usize) -> Vec<FollowFrame> {
        (0..frames).map(|k| FollowFrame { front: spot(0.0, k as f32 * 10.0), ..FollowFrame::default() }).collect()
    }

    fn tall(scene: &mut Scene) {
        let world = scene.things.get_mut(&ThingId::ROOT).unwrap().slots.get_mut(&SlotId::Water).unwrap();
        world.params.set("screens_tall", Value::Int(4));
    }

    fn data(frames: &[FollowFrame]) -> FollowData<'_> {
        FollowData { frames, parts: &[], id: 1 }
    }

    #[test]
    fn without_follow_the_shot_is_keyed() {
        let (scene, reg) = scene(|p| {
            p.set("follow", Value::Bool(false));
            p.set("position", Value::Vec2([10.0, 20.0]));
            p.set("zoom", Value::Number(2.0));
        });
        let frames = front_down(100);
        let (centre, shot) = Shots::new().shot_at(&scene, &reg.registry, 1.0, Some(data(&frames)));
        assert_eq!((centre, shot), (Vec2::new(10.0, 20.0), SCREEN / 2.0));
        assert_eq!(Shots::new().shot_at(&scene, &reg.registry, 1.0, None), (Vec2::new(10.0, 20.0), SCREEN / 2.0));
    }

    #[test]
    fn smoothness_0_snaps_to_the_front_and_lead_leads() {
        let (mut scene, reg) = scene(|p| {
            p.set("smoothness", Value::Number(0.0));
            p.set("lead", Value::Number(0.0));
            p.set("slack", Value::Number(0.0));
        });
        tall(&mut scene);
        let frames = front_down(200);
        let mut shots = Shots::new();
        let (centre, _) = shots.shot_at(&scene, &reg.registry, 100.0 / 60.0, Some(data(&frames)));
        assert!((centre.y - 990.0).abs() < 1e-3, "on the front of frame 99: {centre}");
        let camera = crate::camera_of(&scene).unwrap();
        scene.things.get_mut(&camera).unwrap().params.set("lead", Value::Number(0.5));
        let (led, _) = shots.shot_at(&scene, &reg.registry, 100.0 / 60.0, Some(data(&frames)));
        assert!((led.y - (990.0 + 600.0 * 0.5)).abs() < 1.0, "half a second on at 600 px a second: {led}");
        // A jump of the front is no speed to lead by.
        let mut jumped = front_down(200);
        jumped[98].front = spot(0.0, 990.0 + 64.0);
        let mut shots = Shots::new();
        let (before, _) = shots.shot_at(&scene, &reg.registry, 98.0 / 60.0, Some(data(&jumped)));
        let (after, _) = shots.shot_at(&scene, &reg.registry, 99.0 / 60.0, Some(data(&jumped)));
        // (84 px in a frame is 5040 px/s: led by it, the shot would go 2500 px on; smoothed, a few hundred.)
        assert!(after.y - before.y < 300.0, "a step of the front leads by little: {before} then {after}");
    }

    #[test]
    fn a_smooth_camera_catches_up_and_the_same_maps_give_the_same_shots() {
        let (mut scene, reg) = scene(|p| p.set("slack", Value::Number(0.0)));
        tall(&mut scene);
        let frames: Vec<FollowFrame> =
            (0..240).map(|_| FollowFrame { all: spot(0.0, 1500.0), ..Default::default() }).collect();
        let camera = crate::camera_of(&scene).unwrap();
        scene.things.get_mut(&camera).unwrap().params.set("follow_water", Value::Choice("all_the_water".into()));
        let mut shots = Shots::new();
        let early = shots.shot_at(&scene, &reg.registry, 0.05, Some(data(&frames))).0;
        let late = shots.shot_at(&scene, &reg.registry, 3.9, Some(data(&frames))).0;
        assert!(early.y < 1000.0, "it starts at the keyed shot: {early}");
        assert!((late.y - 1500.0).abs() < 5.0, "and gets there: {late}");
        let again = Shots::new().shot_at(&scene, &reg.registry, 3.9, Some(data(&frames))).0;
        assert_eq!(late, again, "scrubbing is playing straight");
        // Past the maps it holds its last shot.
        let past = shots.shot_at(&scene, &reg.registry, 10.0, Some(data(&frames))).0;
        assert_eq!(past, shots.shot_at(&scene, &reg.registry, 4.0, Some(data(&frames))).0);
    }

    #[test]
    fn the_shot_stays_on_the_course_and_in_the_box() {
        let (mut scene, reg) = scene(|p| p.set("smoothness", Value::Number(0.0)));
        tall(&mut scene);
        // The water far below the course's foot (3840 tall: its foot is at 3840).
        let frames: Vec<FollowFrame> =
            (0..60).map(|_| FollowFrame { front: spot(900.0, 9000.0), ..Default::default() }).collect();
        let (centre, shot) = Shots::new().shot_at(&scene, &reg.registry, 0.9, Some(data(&frames)));
        assert_eq!(centre.x, 0.0, "a course one screen wide holds the shot in its middle");
        assert!((centre.y - (3840.0 - shot.y * 0.5)).abs() < 1e-3, "at its foot: {centre}");
        let camera = crate::camera_of(&scene).unwrap();
        let p = &mut scene.things.get_mut(&camera).unwrap().params;
        p.set("stay_inside", Value::Bool(true));
        p.set("box_size", Value::Vec2([1080.0, 4000.0]));
        p.set("box_centre", Value::Vec2([0.0, 0.0]));
        let (boxed, _) = Shots::new().shot_at(&scene, &reg.registry, 0.9, Some(data(&frames)));
        assert!((boxed.y - (2000.0 - shot.y * 0.5)).abs() < 1e-3, "inside the box: {boxed}");
    }

    #[test]
    fn a_thing_is_followed_where_it_is() {
        let (mut scene, reg) = scene(|p| {
            p.set("smoothness", Value::Number(0.0));
            p.set("lead", Value::Number(0.0));
            p.set("slack", Value::Number(0.0));
            p.set("follow_water", Value::Choice("a_thing".into()));
        });
        tall(&mut scene);
        let piece = crate::add_thing(&mut scene, &reg.registry, crate::things::water::PIECE, ThingId::ROOT).unwrap();
        scene.things.get_mut(&piece).unwrap().transform.position = Vec2::new(0.0, 700.0);
        let frames = vec![FollowFrame::default(); 30];
        let (still, _) = Shots::new().shot_at(&scene, &reg.registry, 0.4, Some(data(&frames)));
        assert!((still.y - 700.0).abs() < 1e-3, "a still piece at its place: {still}");
        // A moving one where the maps put it.
        let moved: Vec<FollowFrame> = (0..30)
            .map(|k| FollowFrame { parts: vec![Vec2::new(0.0, 1000.0 + k as f32)], ..Default::default() })
            .collect();
        let parts = [piece];
        let follow = FollowData { frames: &moved, parts: &parts, id: 2 };
        let (moving, _) = Shots::new().shot_at(&scene, &reg.registry, 0.4, Some(follow));
        assert!((moving.y - 1023.0).abs() < 1e-3, "{moving}");
    }
}
