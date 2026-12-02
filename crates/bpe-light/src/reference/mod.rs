//! The slow exact tracer: the light engine's rules on the processor, in double precision, kept as simple as possible
//! so the card's pictures can be measured against it (spec section 10). Used only by tests and the harness.
//!
//! It follows the same rules as the card (`path.rs`, `trace/*.wgsl`): the nearest surface, touching surfaces as one
//! event, the medium just past a surface from the see-through piece highest in the list, exact Fresnel shares for both
//! polarisations, four wavelength lanes until something splits them, haze shown along every segment. It draws every
//! path as lines and makes every choice at random.

use crate::geom::{self, EPS_MIN, EPS_QUERY, EPS_SAME, Pose64, V2};
use crate::optics::spectrum::{LANES, SpectrumTable};
use crate::optics::{self, C_M_PER_NS, IndexCurve, cie};
use crate::path::{self, EventKind, ProbeEvent, ProbeRay, salt};
use crate::scene::{Finish, LightKind, LightScene, Material, Piece, View, Wall};
use glam::Vec2;

/// One event of a path traced here.
pub type RefEvent = ProbeEvent;

/// Where the light of a picture went (for the energy check).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ledger {
    pub emitted: f64,
    /// Left through open walls.
    pub left: f64,
    /// Soaked up by black things, mirrors' losses, white surfaces' losses, the event limit.
    pub absorbed: f64,
    /// Taken by the haze.
    pub thinned: f64,
    /// Sent to the camera by surfaces (edge catch).
    pub caught: f64,
}

/// The surface (or wall) a path meets next.
#[derive(Clone, Copy, Debug)]
struct Hit {
    t: f64,
    /// Piece index, or a wall id (`path::wall_id`).
    id: i32,
    normal: V2,
}

/// How the binary choices are made.
enum Policy {
    /// Follow these bits; no roulette.
    Probe { choices: u64, used: u32 },
    /// At random.
    Random { roulette: bool },
}

/// What a path's light is drawn into.
trait Sink {
    fn line(&mut self, a: V2, b: V2, xyz_a: [f64; 3], xyz_b: [f64; 3]);
    fn point(&mut self, p: V2, xyz: [f64; 3]);
    fn event(&mut self, e: ProbeEvent);
    fn ledger(&mut self) -> Option<&mut Ledger>;
}

struct State {
    pos: V2,
    dir: V2,
    lanes: [f64; LANES],
    energy: [f64; LANES],
    alive: [bool; LANES],
    fs: f64,
    time: f64,
    medium: i32,
    events: u32,
    scatters: u32,
    start: f64,
    moment: f64,
    seed: u32,
}

impl State {
    fn total(&self) -> f64 {
        (0..LANES).filter(|&l| self.alive[l]).map(|l| self.energy[l]).sum()
    }
    fn hero(&self) -> usize {
        (0..LANES).find(|&l| self.alive[l]).unwrap_or(0)
    }
    fn scale(&mut self, k: f64) {
        for e in &mut self.energy {
            *e *= k;
        }
    }
}

/// The exact tracer for one scene.
pub struct Tracer<'a> {
    scene: &'a LightScene,
    curves: Vec<Option<IndexCurve>>,
    xyz_scale: f64,
    nearest: bool,
    record_steps: bool,
}

impl<'a> Tracer<'a> {
    pub fn new(scene: &'a LightScene) -> Self {
        let curves = scene
            .pieces
            .iter()
            .map(|p| match p.material {
                Material::Glass { kind, .. } => Some(optics::glass_curve(kind)),
                _ => None,
            })
            .collect();
        Self { scene, curves, xyz_scale: cie::luma_scale(), nearest: false, record_steps: false }
    }

    /// Serve moments by the nearest pose key instead of blending (measuring only).
    pub fn nearest_moments(mut self, nearest: bool) -> Self {
        self.nearest = nearest;
        self
    }

    /// Report every step through a graded medium as an event.
    pub fn with_steps(mut self) -> Self {
        self.record_steps = true;
        self
    }

    fn split(&self) -> f64 {
        f64::from(self.scene.engine.colour_split)
    }

    fn pose(&self, piece: &Piece, moment: f64) -> Pose64 {
        geom::pose_at(&piece.motion, moment, self.nearest)
    }

    /// The see-through piece highest in the list holding `p`, or -1 for the room's air.
    pub fn medium_at(&self, p: V2, moment: f64) -> i32 {
        for (i, piece) in self.scene.pieces.iter().enumerate() {
            if piece.see_through() && geom::contains(&piece.outline, self.pose(piece, moment).to_local(p)) {
                return i as i32;
            }
        }
        -1
    }

    /// The index of a medium at `nm`, at table point `p` (graded media change along the table).
    fn index(&self, medium: i32, nm: f64, p: V2, moment: f64) -> f64 {
        if medium < 0 {
            return 1.0;
        }
        let piece = &self.scene.pieces[medium as usize];
        match piece.material {
            Material::Glass { .. } => self.curves[medium as usize].map_or(1.0, |c| c.index(nm, self.split())),
            Material::Graded { n0, gradient } => {
                let local = self.pose(piece, moment).to_local(p);
                f64::from(n0) + f64::from(gradient.x) * local[0] + f64::from(gradient.y) * local[1]
            }
            _ => 1.0,
        }
    }

    fn group_index(&self, medium: i32, nm: f64, p: V2, moment: f64) -> f64 {
        if medium < 0 {
            return 1.0;
        }
        match self.scene.pieces[medium as usize].material {
            Material::Glass { .. } => self.curves[medium as usize].map_or(1.0, |c| c.group_index(nm, self.split())),
            _ => self.index(medium, nm, p, moment),
        }
    }

    /// `(visibility, thinning, scatter density)` of a medium, per metre.
    fn medium_props(&self, medium: i32) -> (f64, f64, f64) {
        if medium < 0 {
            let h = self.scene.table.haze;
            return (f64::from(h.visibility), f64::from(h.thinning), 0.0);
        }
        match self.scene.pieces[medium as usize].material {
            Material::Glass { glow_inside, .. } => (f64::from(glow_inside), 0.0, 0.0),
            Material::Smoke { density, visibility } => (f64::from(visibility), 0.0, f64::from(density)),
            _ => (0.0, 0.0, 0.0),
        }
    }

    /// Whether a piece always acts on light that meets it (open lines and closed things light cannot pass).
    fn acting(piece: &Piece) -> bool {
        !piece.outline.closed
            || matches!(piece.material, Material::Mirror(_) | Material::Black | Material::White { .. })
    }

    /// The nearest surface along `dir` from `pos` within `t_max`, touching surfaces resolved as one (an acting one
    /// first, then the one highest in the list). `None` if the path is outside the room.
    fn next_hit(&self, pos: V2, dir: V2, moment: f64, t_max: f64) -> Option<Hit> {
        let half = [f64::from(self.scene.table.size.x) / 2.0, f64::from(self.scene.table.size.y) / 2.0];
        // A hair of room: a path that has just met a wall can sit a rounding step beyond it.
        if pos[0].abs() > half[0] + geom::WALL_SLACK || pos[1].abs() > half[1] + geom::WALL_SLACK {
            return None;
        }
        let mut cands: Vec<Hit> = Vec::new();
        // The walls: left, right, bottom, top.
        for axis in 0..2 {
            if dir[axis] != 0.0 {
                let side = if dir[axis] < 0.0 { 0 } else { 1 };
                let wall = if side == 0 { -half[axis] } else { half[axis] };
                let t = (wall - pos[axis]) / dir[axis];
                let mut normal = [0.0; 2];
                normal[axis] = if side == 0 { 1.0 } else { -1.0 };
                cands.push(Hit { t: t.max(0.0), id: path::wall_id(axis * 2 + side), normal });
            }
        }
        let mut hits = Vec::new();
        for (i, piece) in self.scene.pieces.iter().enumerate() {
            let pose = self.pose(piece, moment);
            let o = pose.to_local(pos);
            let d = pose.dir_to_local(dir);
            hits.clear();
            for seg in &piece.outline.segs {
                geom::hit_seg(seg, o, d, EPS_MIN / pose.scale, &mut hits);
            }
            for &(t, n) in &hits {
                cands.push(Hit { t: t * pose.scale, id: i as i32, normal: pose.dir_to_world(n) });
            }
        }
        let best = cands.iter().map(|h| h.t).fold(f64::INFINITY, f64::min);
        if best > t_max {
            return Some(Hit { t: f64::INFINITY, id: -10, normal: [0.0, 0.0] });
        }
        let rank = |h: &Hit| -> (u8, i64) {
            if h.id < 0 {
                (0, i64::from(h.id))
            } else {
                let acting = Self::acting(&self.scene.pieces[h.id as usize]);
                (if acting { 1 } else { 2 }, i64::from(h.id))
            }
        };
        cands.iter().filter(|h| h.t <= best + EPS_SAME).min_by_key(|h| rank(h)).map(|h| Hit { t: best, ..*h })
    }

    fn xyz_of(&self, s: &State) -> [f64; 3] {
        let mut out = [0.0; 3];
        for l in 0..LANES {
            if s.alive[l] && s.energy[l] != 0.0 {
                let b = cie::xyz_bar(s.lanes[l]);
                for k in 0..3 {
                    out[k] += s.energy[l] * b[k] * self.xyz_scale;
                }
            }
        }
        out
    }

    fn rand(s: &State, salt: u32) -> f64 {
        path::rand3(s.seed, s.events, salt)
    }

    fn event(&self, sink: &mut dyn Sink, s: &State, kind: EventKind, id: i32) {
        sink.event(ProbeEvent {
            pos: Vec2::new(s.pos[0] as f32, s.pos[1] as f32),
            kind,
            piece: id,
            energy: s.total() as f32,
            s_share: s.fs as f32,
            time_ns: s.time as f32,
            medium_after: s.medium,
        });
    }

    /// Moves the path `t` along its direction, drawing the light it shows on the way and thinning it.
    fn travel(&self, sink: &mut dyn Sink, s: &mut State, t: f64) {
        let (vis, thin, _) = self.medium_props(s.medium);
        let end = geom::add(s.pos, geom::mul(s.dir, t));
        let e0 = self.xyz_of(s);
        let keep = (-thin * t).exp();
        if keep < 1.0 {
            let lost = s.total() * (1.0 - keep);
            if let Some(l) = sink.ledger() {
                l.thinned += lost;
            }
            s.scale(keep);
        }
        if vis > 0.0 {
            let e1 = self.xyz_of(s);
            sink.line(s.pos, end, e0.map(|v| v * vis), e1.map(|v| v * vis));
        }
        let hero = s.lanes[s.hero()];
        let mid = geom::add(s.pos, geom::mul(s.dir, t * 0.5));
        s.time += t * self.group_index(s.medium, hero, mid, s.moment) / C_M_PER_NS;
        s.pos = end;
    }

    fn absorb(sink: &mut dyn Sink, s: &mut State) {
        let e = s.total();
        if let Some(l) = sink.ledger() {
            l.absorbed += e;
        }
        s.alive = [false; LANES];
    }

    /// Follows one path to its end.
    fn run(&self, sink: &mut dyn Sink, s: &mut State, policy: &mut Policy) {
        let max_events = self.scene.engine.max_events.min(crate::scene::MOST_EVENTS);
        let budget = self.scene.engine.scatter_bounces.min(crate::scene::MOST_SCATTER_BOUNCES);
        let mut guard = 0u32;
        loop {
            guard += 1;
            if guard > path::MOST_STEPS || s.total() <= 0.0 {
                break;
            }
            if s.events >= max_events {
                let id = -10;
                Self::absorb(sink, s);
                self.event(sink, s, EventKind::Absorb, id);
                break;
            }
            // A graded medium moves the path in short curved steps.
            if let Some(Material::Graded { gradient, .. }) =
                (s.medium >= 0).then(|| self.scene.pieces[s.medium as usize].material)
            {
                let piece = &self.scene.pieces[s.medium as usize];
                let pose = self.pose(piece, s.moment);
                let g = geom::mul(pose.dir_to_world([f64::from(gradient.x), f64::from(gradient.y)]), 1.0 / pose.scale);
                let h = path::GRADED_STEP;
                let hero = s.lanes[s.hero()];
                let n = self.index(s.medium, hero, s.pos, s.moment);
                let tv = geom::mul(s.dir, n);
                let t_mid = geom::add(tv, geom::mul(g, h * 0.5));
                let d_mid = geom::norm(t_mid);
                match self.next_hit(s.pos, d_mid, s.moment, h) {
                    Some(hit) if hit.t.is_finite() => {
                        s.dir = d_mid;
                        self.travel(sink, s, hit.t);
                        if !self.surface(sink, s, hit, policy, budget) {
                            break;
                        }
                    }
                    Some(_) => {
                        s.dir = d_mid;
                        self.travel(sink, s, h);
                        let t_end = geom::add(tv, geom::mul(g, h));
                        s.dir = geom::norm(t_end);
                        if self.record_steps {
                            self.event(sink, s, EventKind::Step, s.medium);
                        }
                    }
                    None => break,
                }
                continue;
            }
            let Some(hit) = self.next_hit(s.pos, s.dir, s.moment, f64::INFINITY) else {
                // Outside the room: gone.
                if let Some(l) = sink.ledger() {
                    l.left += s.total();
                }
                break;
            };
            // Smoke: the path may scatter before it reaches the surface.
            let (_, _, density) = self.medium_props(s.medium);
            if density > 0.0 {
                if s.scatters < budget {
                    let u = Self::rand(s, salt::FLIGHT);
                    let d = -(1.0 - u).ln() / density;
                    if d < hit.t {
                        self.travel(sink, s, d);
                        let g = path::SMOKE_LEAN;
                        let v = Self::rand(s, salt::SCATTER_DIR);
                        let theta = 2.0 * (((1.0 - g) / (1.0 + g)) * (std::f64::consts::PI * (v - 0.5)).tan()).atan();
                        s.dir = geom::norm(geom::rot(s.dir, theta));
                        s.scatters += 1;
                        let medium = s.medium;
                        self.event(sink, s, EventKind::Scatter, medium);
                        s.events += 1;
                        continue;
                    }
                } else {
                    // No scatter bounces left: what would scatter is lost.
                    let keep = (-density * hit.t).exp();
                    let lost = s.total() * (1.0 - keep);
                    self.travel(sink, s, hit.t);
                    if let Some(l) = sink.ledger() {
                        l.absorbed += lost;
                    }
                    s.scale(keep);
                    if !self.surface(sink, s, hit, policy, budget) {
                        break;
                    }
                    continue;
                }
            }
            self.travel(sink, s, hit.t);
            if !self.surface(sink, s, hit, policy, budget) {
                break;
            }
        }
    }

    /// What a surface does to a path that has just reached it. `false` ends the path.
    fn surface(&self, sink: &mut dyn Sink, s: &mut State, hit: Hit, policy: &mut Policy, budget: u32) -> bool {
        let facing = if geom::dot(s.dir, hit.normal) < 0.0 { hit.normal } else { geom::mul(hit.normal, -1.0) };
        // Walls.
        if hit.id < 0 {
            let side = (-1 - hit.id) as usize;
            return match self.scene.table.walls[side] {
                Wall::Open => {
                    if let Some(l) = sink.ledger() {
                        l.left += s.total();
                    }
                    self.event(sink, s, EventKind::Leave, hit.id);
                    false
                }
                Wall::Black => {
                    Self::absorb(sink, s);
                    self.event(sink, s, EventKind::Absorb, hit.id);
                    false
                }
                Wall::Mirror => self.mirror(sink, s, facing, hit.id, crate::scene::Metal::Silver, policy),
                Wall::White { albedo, glow } => {
                    self.white(sink, s, facing, hit.id, f64::from(albedo), f64::from(glow), budget)
                }
            };
        }
        let piece = &self.scene.pieces[hit.id as usize];
        if piece.edge_catch > 0.0 {
            let share = f64::from(piece.edge_catch).min(1.0);
            let xyz = self.xyz_of(s);
            sink.point(s.pos, xyz.map(|v| v * share));
            if let Some(l) = sink.ledger() {
                l.caught += s.total() * share;
            }
            s.scale(1.0 - share);
        }
        if Self::acting(piece) {
            return match piece.material {
                Material::Mirror(metal) => self.mirror(sink, s, facing, hit.id, metal, policy),
                Material::White { albedo, glow } => {
                    self.white(sink, s, facing, hit.id, f64::from(albedo), f64::from(glow), budget)
                }
                _ => {
                    Self::absorb(sink, s);
                    self.event(sink, s, EventKind::Absorb, hit.id);
                    false
                }
            };
        }
        // A see-through surface: the media on its two sides.
        let past = geom::add(s.pos, geom::mul(s.dir, EPS_QUERY));
        let after = self.medium_at(past, s.moment);
        let finish = if after == hit.id || s.medium == hit.id { piece.finish } else { Finish::Smooth };
        let mut n1 = [1.0; LANES];
        let mut n2 = [1.0; LANES];
        for l in 0..LANES {
            n1[l] = self.index(s.medium, s.lanes[l], s.pos, s.moment);
            n2[l] = self.index(after, s.lanes[l], s.pos, s.moment);
        }
        let hero = s.hero();
        let same = (0..LANES).all(|l| !s.alive[l] || n1[l] == n2[l]);
        if same && finish == Finish::Smooth {
            s.medium = after;
            return true;
        }
        // Lanes that would bend apart: keep one at random.
        let alive: Vec<usize> = (0..LANES).filter(|&l| s.alive[l]).collect();
        let dispersive = alive.iter().any(|&l| n1[l] != n1[hero] || n2[l] != n2[hero]);
        if dispersive && alive.len() > 1 {
            let k = alive[((Self::rand(s, salt::LANE) * alive.len() as f64) as usize).min(alive.len() - 1)];
            let total = s.total();
            s.alive = [false; LANES];
            s.alive[k] = true;
            s.energy = [0.0; LANES];
            s.energy[k] = total;
        }
        let hero = s.hero();
        let (n1, n2) = (n1[hero], n2[hero]);
        // A frosted surface tilts its normal.
        let mut normal = facing;
        if let Finish::Frosted { roughness } = finish {
            for attempt in 0..4u32 {
                let a = Self::rand(s, salt::TILT_A + attempt * 16).max(1e-12);
                let b = Self::rand(s, salt::TILT_B + attempt * 16);
                let gauss = (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos();
                let tilted = geom::rot(facing, gauss * path::FROST_SPREAD * f64::from(roughness));
                if geom::dot(s.dir, tilted) < 0.0 {
                    normal = tilted;
                    break;
                }
            }
        }
        let cos_i = -geom::dot(s.dir, normal);
        let (rs, rp) = optics::fresnel(n1, n2, cos_i);
        let r = s.fs * rs + (1.0 - s.fs) * rp;
        let reflect = if r >= 1.0 {
            true
        } else if r <= 0.0 {
            false
        } else {
            match policy {
                Policy::Probe { choices, used } => {
                    let bit = (*choices >> (*used).min(63)) & 1 == 1;
                    *used += 1;
                    s.scale(if bit { r } else { 1.0 - r });
                    bit
                }
                Policy::Random { .. } => Self::rand(s, salt::CHOICE) < r,
            }
        };
        if reflect {
            s.fs = if r > 0.0 { s.fs * rs / r } else { s.fs };
            s.dir = geom::norm(optics::reflect(s.dir, normal));
            self.event(sink, s, EventKind::Reflect, hit.id);
        } else {
            s.fs = s.fs * (1.0 - rs) / (1.0 - r);
            s.dir = geom::norm(optics::refract(s.dir, normal, n1, n2).unwrap_or(s.dir));
            s.medium = after;
            self.event(sink, s, EventKind::Refract, hit.id);
        }
        s.events += 1;
        self.roulette(s, policy)
    }

    #[allow(clippy::too_many_arguments)]
    fn mirror(
        &self,
        sink: &mut dyn Sink,
        s: &mut State,
        facing: V2,
        id: i32,
        metal: crate::scene::Metal,
        policy: &mut Policy,
    ) -> bool {
        let before = s.total();
        for l in 0..LANES {
            s.energy[l] *= optics::metal_reflectance(metal, s.lanes[l]);
        }
        if let Some(led) = sink.ledger() {
            led.absorbed += before - s.total();
        }
        s.dir = geom::norm(optics::reflect(s.dir, facing));
        self.event(sink, s, EventKind::Reflect, id);
        s.events += 1;
        self.roulette(s, policy)
    }

    #[allow(clippy::too_many_arguments)]
    fn white(
        &self,
        sink: &mut dyn Sink,
        s: &mut State,
        facing: V2,
        id: i32,
        albedo: f64,
        glow: f64,
        budget: u32,
    ) -> bool {
        let xyz = self.xyz_of(s);
        sink.point(s.pos, xyz.map(|v| v * glow));
        if s.scatters >= budget {
            Self::absorb(sink, s);
            self.event(sink, s, EventKind::Absorb, id);
            return false;
        }
        let before = s.total();
        s.scale(albedo);
        if let Some(l) = sink.ledger() {
            l.absorbed += before - s.total();
        }
        let u = Self::rand(s, salt::SCATTER_DIR);
        s.dir = geom::norm(geom::rot(facing, (2.0 * u - 1.0).clamp(-1.0, 1.0).asin()));
        s.scatters += 1;
        self.event(sink, s, EventKind::Scatter, id);
        s.events += 1;
        true
    }

    fn roulette(&self, s: &mut State, policy: &mut Policy) -> bool {
        let Policy::Random { roulette: true } = policy else { return true };
        let e = s.total();
        let floor = path::ROULETTE_BELOW * s.start;
        if e >= floor || e <= 0.0 {
            return e > 0.0;
        }
        let p = e / floor;
        if Self::rand(s, salt::ROULETTE) < p {
            s.scale(1.0 / p);
            true
        } else {
            s.alive = [false; LANES];
            false
        }
    }

    /// Follows one test ray (energy 1, one wavelength), its choices given by `ray.choices`.
    pub fn trace_ray(&self, ray: &ProbeRay) -> Vec<RefEvent> {
        let mut sink = Events(Vec::new());
        let pos = [f64::from(ray.pos.x), f64::from(ray.pos.y)];
        let moment = f64::from(ray.moment);
        let mut s = State {
            pos,
            dir: geom::norm([f64::from(ray.dir.x), f64::from(ray.dir.y)]),
            lanes: [f64::from(ray.wavelength); LANES],
            energy: [1.0, 0.0, 0.0, 0.0],
            alive: [true, false, false, false],
            fs: 0.5,
            time: 0.0,
            medium: self.medium_at(pos, moment),
            events: 0,
            scatters: 0,
            start: 1.0,
            moment,
            seed: ray.seed,
        };
        let mut policy = Policy::Probe { choices: ray.choices, used: 0 };
        self.run(&mut sink, &mut s, &mut policy);
        sink.0
    }
}

struct Events(Vec<ProbeEvent>);

impl Sink for Events {
    fn line(&mut self, _: V2, _: V2, _: [f64; 3], _: [f64; 3]) {}
    fn point(&mut self, _: V2, _: [f64; 3]) {}
    fn event(&mut self, e: ProbeEvent) {
        self.0.push(e);
    }
    fn ledger(&mut self) -> Option<&mut Ledger> {
        None
    }
}

/// A picture of light per square metre, XYZ per pixel, row 0 at the top.
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub view: View,
    pub sums: Vec<[f64; 3]>,
    pub ledger: Ledger,
}

impl Picture {
    pub fn new(w: u32, h: u32, view: View) -> Self {
        Self { w, h, view, sums: vec![[0.0; 3]; (w * h) as usize], ledger: Ledger::default() }
    }

    /// Metres a pixel.
    pub fn pixel(&self) -> f64 {
        f64::from(self.view.height) / f64::from(self.h)
    }

    /// A table point in pixels (x right, y down; pixel centres at `i + 0.5`).
    pub fn to_px(&self, p: V2) -> V2 {
        let s = self.pixel();
        [
            (p[0] - f64::from(self.view.centre.x)) / s + f64::from(self.w) / 2.0,
            (f64::from(self.view.centre.y) - p[1]) / s + f64::from(self.h) / 2.0,
        ]
    }

    fn add(&mut self, x: i64, y: i64, v: [f64; 3], k: f64) {
        if x < 0 || y < 0 || x >= i64::from(self.w) || y >= i64::from(self.h) || k <= 0.0 {
            return;
        }
        let px = &mut self.sums[(y * i64::from(self.w) + x) as usize];
        for c in 0..3 {
            px[c] += v[c] * k;
        }
    }
}

impl Sink for Picture {
    /// A Wu line: each column along the major axis gets its share of the length, split between the two pixels nearest
    /// the line across it. `xyz_*` are light per metre at the two ends.
    fn line(&mut self, a: V2, b: V2, xyz_a: [f64; 3], xyz_b: [f64; 3]) {
        let area = self.pixel() * self.pixel();
        let (pa, pb) = (self.to_px(a), self.to_px(b));
        let d = geom::sub(pb, pa);
        let major = if d[0].abs() >= d[1].abs() { 0 } else { 1 };
        let minor = 1 - major;
        let span = d[major].abs();
        if span < 1e-12 {
            return;
        }
        let metres = geom::len(geom::sub(b, a));
        let (lo, hi) = if d[major] >= 0.0 { (pa, pb) } else { (pb, pa) };
        let slope = (hi[minor] - lo[minor]) / (hi[major] - lo[major]);
        let limit = if major == 0 { self.w } else { self.h };
        let c0 = lo[major].floor().max(0.0) as i64;
        let c1 = (hi[major].ceil() as i64).min(i64::from(limit)) - 1;
        for c in c0..=c1 {
            let x0 = (c as f64).max(lo[major]);
            let x1 = (c as f64 + 1.0).min(hi[major]);
            let f = x1 - x0;
            if f <= 0.0 {
                continue;
            }
            let xm = 0.5 * (x0 + x1);
            let ym = lo[minor] + (xm - lo[major]) * slope;
            // Where along a → b this column's middle is, for the colour.
            let along = ((xm - pa[major]) / (pb[major] - pa[major])).clamp(0.0, 1.0);
            let v: [f64; 3] = std::array::from_fn(|k| xyz_a[k] + (xyz_b[k] - xyz_a[k]) * along);
            let len_m = f / span * metres;
            let k = len_m / area;
            let r = ym - 0.5;
            let r0 = r.floor();
            let t = r - r0;
            let (x, y0) = (c, r0 as i64);
            if major == 0 {
                self.add(x, y0, v, k * (1.0 - t));
                self.add(x, y0 + 1, v, k * t);
            } else {
                self.add(y0, x, v, k * (1.0 - t));
                self.add(y0 + 1, x, v, k * t);
            }
        }
    }

    fn point(&mut self, p: V2, xyz: [f64; 3]) {
        let area = self.pixel() * self.pixel();
        let q = self.to_px(p);
        let (x, y) = (q[0] - 0.5, q[1] - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let k = 1.0 / area;
        self.add(x0, y0, xyz, k * (1.0 - tx) * (1.0 - ty));
        self.add(x0 + 1, y0, xyz, k * tx * (1.0 - ty));
        self.add(x0, y0 + 1, xyz, k * (1.0 - tx) * ty);
        self.add(x0 + 1, y0 + 1, xyz, k * tx * ty);
    }

    fn event(&mut self, _: ProbeEvent) {}

    fn ledger(&mut self) -> Option<&mut Ledger> {
        Some(&mut self.ledger)
    }
}

/// Where a light's path at spread `u` (0 ..= 1) starts, which way it goes and its weight (the light's share density
/// there: 1 on average over `u`), at `moment`, from the disc point `disc` (two numbers in 0 .. 1, lamps only).
pub fn emit(kind: LightKind, pose: Pose64, u: f64, disc: [f64; 2]) -> (V2, V2, f64) {
    match kind {
        LightKind::Beam { width, softness } => beam_emit(pose, f64::from(width), f64::from(softness), u),
        LightKind::Laser { width } => beam_emit(pose, f64::from(width), 0.0, u),
        LightKind::Lamp { radius } => {
            let a = std::f64::consts::TAU * u;
            let r = f64::from(radius) * disc[0].sqrt();
            let b = std::f64::consts::TAU * disc[1];
            let start = pose.to_world([r * b.cos(), r * b.sin()]);
            (start, [a.cos(), a.sin()], 1.0)
        }
    }
}

fn beam_emit(pose: Pose64, w: f64, s: f64, u: f64) -> (V2, V2, f64) {
    let span = w + 2.0 * s;
    let x = (u - 0.5) * span;
    let edge = x.abs() - w / 2.0;
    let profile = if edge <= 0.0 || s <= 0.0 {
        if edge <= 0.0 { 1.0 } else { 0.0 }
    } else {
        let t = (1.0 - edge / s).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let weight = profile * span / (w + s).max(1e-12);
    let start = pose.to_world([0.0, x / pose.scale]);
    (start, pose.dir_to_world([1.0, 0.0]), weight)
}

/// Draws the scene with `paths` paths shared between the lights by their power, every path as lines, at `w × h`.
/// `roulette` off keeps every path to its end (for the energy check).
pub fn render(scene: &LightScene, w: u32, h: u32, view: View, paths: u64, seed: u32, roulette: bool) -> Picture {
    let tracer = Tracer::new(scene);
    let mut pic = Picture::new(w, h, view);
    let total_power: f64 = scene.lights.iter().map(|l| f64::from(l.power.max(0.0))).sum();
    if total_power <= 0.0 {
        return pic;
    }
    let golden = 0.618_033_988_749_894_9;
    let plastic = [0.754_877_666_246_692_7, 0.569_840_290_998_053_3];
    for (li, light) in scene.lights.iter().enumerate() {
        let share = f64::from(light.power.max(0.0)) / total_power;
        let n = ((paths as f64 * share).round() as u64).max(1);
        let table = SpectrumTable::new(&light.spectrum);
        for i in 0..n {
            let key = path::pcg(seed ^ path::pcg(li as u32 ^ path::pcg(i as u32)));
            let jit = |salt: u32| path::rand3(key, 0xffff, salt);
            let u = (i as f64 + jit(11)) / n as f64;
            let offset = (i as f64 * golden + jit(12)).fract();
            let moment = (i as f64 * plastic[0] + jit(13)).fract();
            let disc = [(i as f64 * plastic[1] + jit(14)).fract(), jit(15)];
            let pose = geom::pose_at(&light.motion, moment, false);
            let (pos, dir, weight) = emit(light.kind, pose, u, disc);
            let energy = f64::from(light.power) * weight / n as f64;
            if energy <= 0.0 {
                continue;
            }
            pic.ledger.emitted += energy;
            let mut s = State {
                pos,
                dir: geom::norm(dir),
                lanes: table.lanes(offset),
                energy: [energy / LANES as f64; LANES],
                alive: [true; LANES],
                fs: 0.5,
                time: 0.0,
                medium: tracer.medium_at(pos, moment),
                events: 0,
                scatters: 0,
                start: energy,
                moment,
                seed: key,
            };
            let mut policy = Policy::Random { roulette };
            tracer.run(&mut pic, &mut s, &mut policy);
        }
    }
    pic
}
