//! A grain as it is born ([`Grain`]) and as it is read back ([`GrainOut`]), and its layout on the
//! card ([`GrainGpu`]).

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

/// A grain to be born: where, how fast, its angle and spin, its size (pixels), its kind, its
/// shape number (`crate::shape::ROUND` the round one) and its colour level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub at: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub spin: f32,
    pub size: f32,
    pub kind: u8,
    pub shape: u8,
    pub level: u16,
}

/// A grain read back from the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrainOut {
    pub at: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub spin: f32,
    pub size: f32,
    pub kind: u8,
    pub shape: u8,
    pub level: u16,
    pub asleep: bool,
    pub alive: bool,
}

/// A grain's flags (`GrainGpu::info[1]`): alive, asleep, and its slow frames (bits 8 to 15).
pub const ALIVE: u32 = 1;
pub const ASLEEP: u32 = 2;

/// A grain on the card. Matches `Grain` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GrainGpu {
    /// x, y, angle, size.
    pub pose: [f32; 4],
    /// vx, vy, spin, 0.
    pub vel: [f32; 4],
    /// kind | shape << 8 | colour level << 16; flags; its grid level; its contacts in its last step.
    pub info: [u32; 4],
}

impl GrainGpu {
    /// A grain born awake, with grid level `grid`.
    pub fn born(g: &Grain, grid: u32) -> GrainGpu {
        GrainGpu {
            pose: [g.at.x, g.at.y, g.angle, g.size],
            vel: [g.vel.x, g.vel.y, g.spin, 0.0],
            info: [u32::from(g.kind) | u32::from(g.shape) << 8 | u32::from(g.level) << 16, ALIVE, grid, 0],
        }
    }

    pub fn out(&self) -> GrainOut {
        GrainOut {
            at: Vec2::new(self.pose[0], self.pose[1]),
            vel: Vec2::new(self.vel[0], self.vel[1]),
            angle: self.pose[2],
            spin: self.vel[2],
            size: self.pose[3],
            kind: (self.info[0] & 0xff) as u8,
            shape: (self.info[0] >> 8 & 0xff) as u8,
            level: (self.info[0] >> 16) as u16,
            asleep: self.info[1] & ASLEEP != 0,
            alive: self.info[1] & ALIVE != 0,
        }
    }
}
