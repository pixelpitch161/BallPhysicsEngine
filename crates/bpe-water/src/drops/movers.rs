//! A body's moving parts (Water mode part 5): the still field and the parts' own grids on the card,
//! where each part is now and where it will be at the coming frame's end, and the frame's numbers
//! for them (`movers.wgsl`). The body lays them over the still field at each step's end in a frame
//! where they move ([`super::Water::play_frame`]).

use bytemuck::{Pod, Zeroable};
use glam::{UVec2, Vec2};

use super::buffers::STORE;
use super::{FRAME, WORKGROUP, Water};
use crate::parts::{DrivenSettings, DrivenState, MOST_MOVERS, Movers, Pose, Push, Solver, World};
use wgpu::util::DeviceExt;

/// A moving part as a frame sees it. Matches `Mover` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct MoverGpu {
    a: [f32; 4],
    b: [f32; 4],
    e: [f32; 4],
    g: [f32; 4],
    h: [u32; 4],
    c: [f32; 4],
    u: [f32; 4],
    v: [f32; 4],
}

/// The body's moving parts.
#[derive(Clone)]
pub(super) struct Moving {
    pub(super) movers: Movers,
    /// Where each is now (at the boundary the body is at), and at the coming frame's end.
    pub(super) poses: Vec<Pose>,
    pub(super) ends: Vec<Pose>,
    /// How fast each moved over the last frame played (none before the first): what a moment kept
    /// at the boundary says, whether a frame's end or the body's first ([`Water::capture_now`]).
    pub(super) speeds: Vec<Pose>,
    /// Each part's shape as the card takes it (`g` and `h`).
    shapes: Vec<([f32; 4], [u32; 4])>,
    /// The parts the water drives (part 5b), each one's Motor speed (by moving part), and the
    /// driven parts' states a restart point gave, for [`Water::set_driven`].
    pub(super) solver: Option<Solver>,
    pub(super) motors: Vec<f32>,
    pending: Vec<DrivenState>,
}

/// The furthest a field says on the card (cells).
const FAR_CELLS: f32 = 64.0;
/// The lanes the water's push is summed in (`PUSH_LANES` in movers.wgsl).
const PUSH_LANES: usize = 32;

/// No speed at all.
pub(super) const STILL: Pose = Pose { at: Vec2::ZERO, turn: 0.0, scale: 0.0 };

/// A frame's numbers for its moving parts (`Fr`'s `mv`, `mbox`, `dbox` and `movers`).
pub(super) struct Numbered {
    pub(super) mv: [u32; 4],
    pub(super) mbox: [u32; 4],
    pub(super) dbox: [u32; 4],
    pub(super) movers: [MoverGpu; MOST_MOVERS],
}

impl Default for Numbered {
    fn default() -> Self {
        Numbered { mv: [0; 4], mbox: [0; 4], dbox: [0; 4], movers: [MoverGpu::default(); MOST_MOVERS] }
    }
}

impl Moving {
    /// The frame's numbers: 1 when the parts move between `poses` and `ends`, how many there are and
    /// how many the water drives, the nodes their moves can change, the nodes round the driven ones,
    /// and each part.
    pub(super) fn numbers(&self, layout: &crate::solid::Layout) -> Numbered {
        let mut out = [MoverGpu::default(); MOST_MOVERS];
        let cell = layout.cell;
        let mut driven = 0;
        let mut dbox: Option<(UVec2, UVec2)> = None;
        for (k, (g, h)) in self.shapes.iter().enumerate().take(MOST_MOVERS) {
            let (a, b) = (self.poses[k], self.ends[k]);
            let grid = |p: Pose| [layout.to_grid(p.at).x, layout.to_grid(p.at).y, p.turn, p.scale];
            let speed = a.speed_to(b, FRAME);
            let v = speed.at / cell;
            let centre = self.solver.as_ref().and_then(|s| s.centre_of(k));
            let cup = self.solver.as_ref().and_then(|s| s.cup_of(k));
            let c = match centre {
                Some(own) => {
                    driven += 1;
                    if let Some((lo, hi)) = self.movers.reach_box(k, a, b) {
                        dbox = Some(dbox.map_or((lo, hi), |(p, q)| (p.min(lo), q.max(hi))));
                    }
                    [own.x / cell, own.y / cell, 1.0, if cup.is_some() { 1.0 } else { 0.0 }]
                }
                None => [0.0; 4],
            };
            // (Its cup's corners in cells of its own frame, part 5c.)
            let corners = cup.map_or([Vec2::ZERO; 4], |c| c.corners.map(|p| p / cell));
            let u = [corners[0].x, corners[0].y, corners[1].x, corners[1].y];
            let w = [corners[2].x, corners[2].y, corners[3].x, corners[3].y];
            let e = [v.x, v.y, speed.turn, speed.scale];
            out[k] = MoverGpu { a: grid(a), b: grid(b), e, g: *g, h: *h, c, u, v: w };
        }
        let moved = self.moved_box();
        let (on, (lo, hi)) = match moved {
            Some(b) => (1, b),
            None => (0, (UVec2::ZERO, UVec2::ZERO)),
        };
        let (dlo, dhi) = dbox.unwrap_or((UVec2::ZERO, UVec2::ZERO));
        // (With no node round a driven part on the course, nothing is summed: 0 driven.)
        let driven = if dbox.is_some() { driven } else { 0 };
        Numbered {
            mv: [on, self.shapes.len().min(MOST_MOVERS) as u32, driven, 0],
            mbox: [lo.x, lo.y, hi.x, hi.y],
            dbox: [dlo.x, dlo.y, dhi.x, dhi.y],
            movers: out,
        }
    }

    /// The nodes the coming frame's moves can change, if any part moves.
    pub(super) fn moved_box(&self) -> Option<(UVec2, UVec2)> {
        self.movers.moved_box(&self.poses, &self.ends)
    }

    /// How fast the fastest point of a part moves in the coming frame (pixels a second).
    pub(super) fn fastest(&self) -> f32 {
        self.movers.fastest(&self.poses, &self.ends, FRAME)
    }
    /// Each part's pose a share `t` of the way through the coming frame (where it was keyed at 1) and
    /// its speed over the frame.
    pub(super) fn at_share(&self, t: f32) -> Vec<(Pose, Pose)> {
        let at = |a: Pose, b: Pose| if t >= 1.0 { b } else { Pose::lerp(a, b, t) };
        self.poses.iter().zip(&self.ends).map(|(a, b)| (at(*a, *b), a.speed_to(*b, FRAME))).collect()
    }
}

impl Water {
    /// Gives the body the course's moving parts (at most [`MOST_MOVERS`]; the field it was made on
    /// must be `movers.still`), each at its pose in `poses` (a missing one at its default), and lays
    /// them over the still field on the card there, with the deep water's solids worked out again: a
    /// fresh body and one made from a restart point both start from the card's own field. With no
    /// parts, nothing changes.
    pub fn set_movers(&mut self, movers: Movers, poses: &[Pose]) {
        // (A field of another layout than the body's would be read as this one's.)
        debug_assert_eq!(movers.still.layout, self.layout, "the moving parts are on the body's own course");
        if movers.is_empty() || movers.still.layout != self.layout {
            return;
        }
        let mut movers = movers;
        movers.movers.truncate(MOST_MOVERS);
        let layout = self.layout;
        let cell = layout.cell;
        let n = layout.nodes();
        let mut still = movers.still.for_card();
        still.truncate(2 * n);
        let mut grids: Vec<f32> = Vec::new();
        let mut shapes = Vec::with_capacity(movers.len());
        for m in &movers.movers {
            let s = &m.shape;
            let at = grids.len() as u32;
            grids.extend(s.distance.iter().map(|d| (d / cell).clamp(-FAR_CELLS, FAR_CELLS)));
            let origin: Vec2 = s.origin / cell;
            let thinnest = (m.thinnest / cell).to_bits();
            shapes.push(([origin.x, origin.y, s.radius / cell, m.wet()], [s.cols, s.rows, at, thinnest]));
        }
        let device = &self.gpu.device;
        self.still_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("water still field"),
            contents: bytemuck::cast_slice(&still),
            usage: STORE,
        });
        if grids.is_empty() {
            grids.push(FAR_CELLS);
        }
        self.shapes_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("water moving parts"),
            contents: bytemuck::cast_slice(&grids),
            usage: STORE,
        });
        let poses: Vec<Pose> = (0..movers.len()).map(|k| poses.get(k).copied().unwrap_or_default().sane()).collect();
        let speeds = vec![STILL; poses.len()];
        let motors = vec![0.0; poses.len()];
        self.moving = Some(Moving {
            movers,
            ends: poses.clone(),
            poses,
            speeds,
            shapes,
            solver: None,
            motors,
            pending: Vec::new(),
        });
        self.bind();
        self.lay_movers_everywhere();
    }

    /// Lays the moving parts at their poses now over the whole still field on the card, and works out
    /// the deep water's solids in every live tile.
    pub(super) fn lay_movers_everywhere(&mut self) {
        let Some(moving) = &self.moving else { return };
        let gpu = self.gpu.clone();
        let mut numbered = moving.numbers(&self.layout);
        numbered.mv[0] = 1;
        let mut frame = self.frame_gpu(FRAME / self.numbers.floor.max(1) as f32, false, 0.0);
        frame.mv = numbered.mv;
        frame.mbox = [0, 0, self.layout.cols - 1, self.layout.rows - 1];
        frame.dbox = numbered.dbox;
        frame.movers = numbered.movers;
        gpu.queue.write_buffer(&self.frame_uniform, 0, bytemuck::bytes_of(&frame));
        let mut step = [0u8; super::passes::STEP_BYTES as usize];
        step[16..20].copy_from_slice(&1.0f32.to_le_bytes());
        gpu.queue.write_buffer(&self.step_uniform, 0, &step);
        let mut encoder =
            gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("water movers") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("water movers"),
                timestamp_writes: None,
            });
            let group = |p: super::P| &self.groups[(p as usize * 2 + self.now) * 2];
            pass.set_pipeline(&gpu.pipes.list[super::P::Movers as usize].0);
            pass.set_bind_group(0, group(super::P::Movers), &[0]);
            pass.dispatch_workgroups(self.layout.cols.div_ceil(16), self.layout.rows.div_ceil(16), 1);
            pass.set_pipeline(&gpu.pipes.list[super::P::DeepWalls as usize].0);
            pass.set_bind_group(0, group(super::P::DeepWalls), &[0]);
            // (The live tiles' solids by cell; the others are worked out as each is made.)
            pass.dispatch_workgroups((self.tiles.live() * super::TILE_CELLS).div_ceil(WORKGROUP).max(1), 1, 1);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    /// Gives a body made from a restart point ([`Water::from_state`]) the course's moving parts where
    /// the state says they are, and how fast they moved over the frame before it (the driven ones
    /// take theirs from it when they are given: [`Water::set_driven`]).
    pub fn resume_movers(&mut self, movers: Movers, state: &super::WaterState) {
        self.set_movers(movers, &state.poses);
        if let Some(m) = &mut self.moving {
            for (k, speed) in m.speeds.iter_mut().enumerate() {
                *speed = state.speeds.get(k).copied().unwrap_or(STILL);
            }
            m.pending.clone_from(&state.driven);
        }
    }

    /// Lets the water drive `parts` of the moving parts (each one's place among them and its
    /// settings, part 5b), each from where it is now at rest, or as the restart point the body was
    /// made from says ([`Water::resume_movers`]). The poses [`Water::move_to`] gives them are then
    /// not used: the water, gravity and their joints move them.
    pub fn set_driven(&mut self, parts: &[(usize, DrivenSettings)]) {
        let Some(m) = &mut self.moving else { return };
        let mut solver = Solver::new(&m.movers, parts);
        if solver.is_empty() {
            m.solver = None;
            return;
        }
        for p in &mut solver.parts {
            p.state = DrivenState::at(m.poses[p.mover]);
        }
        if m.pending.len() == solver.parts.len() {
            solver.set_states(&m.pending);
        }
        m.pending.clear();
        m.solver = Some(solver);
        let bytes = (PUSH_LANES * MOST_MOVERS * super::clock::PUSH_WORDS * 4) as u64;
        if self.push_buf.size() < bytes {
            self.push_buf = super::buffers::storage(&self.gpu.device, "water pushes", bytes);
            self.bind();
        }
    }

    /// Each moving part's Motor speed for the coming frames (by moving part: a Pin's radians a
    /// second, a Slide's pixels a second; 0 is off).
    pub fn set_motors(&mut self, motors: &[f32]) {
        if let Some(m) = &mut self.moving {
            for (k, v) in m.motors.iter_mut().enumerate() {
                *v = motors.get(k).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
            }
        }
    }

    /// The driven parts' states, in the order they were given.
    pub fn driven_states(&self) -> Vec<DrivenState> {
        self.moving.as_ref().and_then(|m| m.solver.as_ref()).map_or_else(Vec::new, Solver::states)
    }

    /// The water's push on each moving part in the report read at the boundary the body is at (that
    /// of two frames before): what the driven parts move by.
    pub fn pushes(&self) -> Vec<Push> {
        let n = self.moving.as_ref().map_or(0, |m| m.movers.len());
        let clock = self.clock.lock().expect("the clock");
        let pushes = super::clock::Pushes(&clock.pushes);
        (0..n).map(|k| pushes.push(k, self.layout.cell)).collect()
    }

    /// Steps the driven parts through the coming frame (after the boundary is settled: the report two
    /// frames back is read), and puts them at its end.
    pub(super) fn drive(&mut self) {
        if self.moving.as_ref().is_none_or(|m| m.solver.is_none()) {
            return;
        }
        let pushes = self.pushes();
        let l = self.layout;
        let edge = super::EDGE + 0.05;
        let edges = self.edges_shut.then(|| {
            (
                l.to_world(Vec2::splat(edge)),
                l.to_world(Vec2::new(l.cols as f32 - 1.0 - edge, l.rows as f32 - 1.0 - edge)),
            )
        });
        let density = self.feels.first().map_or(1.0, super::Feel::mass);
        let gravity = self.gravity;
        let Some(m) = &mut self.moving else { return };
        let Moving { movers, poses, ends, solver, motors, .. } = m;
        let Some(solver) = solver else { return };
        let world = World { movers, from: poses, to: ends, gravity, density, edges, motors };
        solver.frame(&world, &pushes);
        for (k, pose) in solver.poses() {
            ends[k] = pose;
        }
    }

    /// How fast each moving part moved over the last frame played.
    pub fn move_speeds(&self) -> &[Pose] {
        self.moving.as_ref().map_or(&[], |m| &m.speeds)
    }

    /// Where each moving part is at the coming frame's end (from the next frame; it starts the frame
    /// where it is now). A missing one stays where it is.
    pub fn move_to(&mut self, ends: &[Pose]) {
        if let Some(m) = &mut self.moving {
            for (k, end) in m.ends.iter_mut().enumerate() {
                *end = ends.get(k).copied().map_or(m.poses[k], Pose::sane);
            }
        }
    }

    /// Each moving part's pose a share `t` through the coming frame and its speed over it (none
    /// without parts).
    pub(super) fn poses_at_share(&self, t: f32) -> Vec<(Pose, Pose)> {
        self.moving.as_ref().map_or_else(Vec::new, |m| m.at_share(t))
    }

    /// Where each moving part is now (at the boundary the body is at).
    pub fn poses(&self) -> &[Pose] {
        self.moving.as_ref().map_or(&[], |m| &m.poses)
    }

    /// The course's moving parts, if it has any.
    pub fn movers(&self) -> Option<&Movers> {
        self.moving.as_ref().map(|m| &m.movers)
    }

    /// The field on the card now: the distances (cells), the Wettings, and each node's moving part
    /// (its number plus 1). Waits for the card: tests only.
    #[doc(hidden)]
    pub fn solid_field_now(&self) -> Vec<f32> {
        let bytes = (3 * self.layout.nodes() * 4) as u64;
        bytemuck::pod_collect_to_vec(&self.read_buffer(&self.solid, bytes))
    }
}

/// A placeholder for a body with no moving parts (a binding must have a buffer).
pub(super) fn empty(device: &wgpu::Device, label: &'static str) -> wgpu::Buffer {
    super::buffers::storage(device, label, 256)
}
