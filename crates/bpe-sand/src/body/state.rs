//! A body's restart point ([`SandState`]): everything a frame boundary holds, so a body made from it
//! plays on exactly as the body it was taken from (the plan's Task 7). The awake list and the still
//! grid are made again from the grains' flags (their order never changes a sum), and the forces are
//! made again by the next step.

use bpe_water::{Layout, SolidField};
use glam::Vec2;

use crate::grain::{Grain, GrainGpu};
use crate::kind::SandKind;
use crate::numbers::{HISTORY, MOST_GRAINS};
use crate::pour::{Pouring, Spout};

/// Everything a body holds at a frame boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct SandState {
    pub kinds: Vec<SandKind>,
    pub gravity: Vec2,
    /// The course now (a fill's outline never: restart points come after frame 0).
    pub field: SolidField,
    /// Every grain born, by serial.
    pub grains: Vec<GrainGpu>,
    /// Both sideways springs' buffers (`HISTORY` slots a grain, key + 1 and the spring's bits), and
    /// which one holds the last step's.
    pub springs: [Vec<[u32; 2]>; 2],
    pub parity: u8,
    /// The grains that left, and the births the card dropped (overlapping, or past the most grains),
    /// since the start.
    pub left: u32,
    pub dropped: u32,
    pub born: u32,
    /// Scene frames, every frame sent, and steps since frame 0.
    pub frames: u32,
    pub played: u32,
    pub steps_done: u64,
    pub spouts: Vec<Spout>,
    pub pouring: Vec<Pouring>,
    pub most: u32,
}

/// Little-endian words, for restart points on disk.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn vec2(&mut self, v: Vec2) {
        self.f32(v.x);
        self.f32(v.y);
    }
    fn grain(&mut self, g: &Grain) {
        self.vec2(g.at);
        self.vec2(g.vel);
        self.f32(g.angle);
        self.f32(g.spin);
        self.f32(g.size);
        self.u32(u32::from(g.kind) | u32::from(g.shape) << 8 | u32::from(g.level) << 16);
    }
}

struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn u32(&mut self) -> anyhow::Result<u32> {
        let b = self.bytes.get(self.at..self.at + 4).ok_or_else(|| anyhow::anyhow!("a restart point ends early"))?;
        self.at += 4;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> anyhow::Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn u64(&mut self) -> anyhow::Result<u64> {
        Ok(u64::from(self.u32()?) | u64::from(self.u32()?) << 32)
    }
    fn vec2(&mut self) -> anyhow::Result<Vec2> {
        Ok(Vec2::new(self.f32()?, self.f32()?))
    }
    fn len(&mut self, each: usize) -> anyhow::Result<usize> {
        let n = self.u32()? as usize;
        anyhow::ensure!(n.saturating_mul(each) <= self.bytes.len() - self.at, "a restart point's list is too long");
        Ok(n)
    }
    fn grain(&mut self) -> anyhow::Result<Grain> {
        let (at, vel, angle, spin, size) = (self.vec2()?, self.vec2()?, self.f32()?, self.f32()?, self.f32()?);
        let w = self.u32()?;
        Ok(Grain { at, vel, angle, spin, size, kind: w as u8, shape: (w >> 8) as u8, level: (w >> 16) as u16 })
    }
}

/// The first word of a restart point's bytes.
const MAGIC: u32 = 0x5341_4e44;

impl SandState {
    /// The restart point as bytes (little-endian; the take keeps them lz4-compressed).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = Out::default();
        o.u32(MAGIC);
        o.u32(self.kinds.len() as u32);
        for k in &self.kinds {
            for v in [k.size, k.mix, k.corners, k.grip, k.rolling, k.bounce] {
                o.f32(v);
            }
            o.u32(k.seed);
        }
        o.vec2(self.gravity);
        let l = &self.field.layout;
        o.vec2(l.origin);
        o.f32(l.cell);
        o.u32(l.cols);
        o.u32(l.rows);
        o.u32(self.field.distance.len() as u32);
        for d in &self.field.distance {
            o.f32(*d);
        }
        o.u32(self.grains.len() as u32);
        for g in &self.grains {
            for v in g.pose.iter().chain(&g.vel) {
                o.f32(*v);
            }
            for v in g.info {
                o.u32(v);
            }
        }
        for s in &self.springs {
            o.u32(s.len() as u32);
            for e in s {
                o.u32(e[0]);
                o.u32(e[1]);
            }
        }
        o.u32(u32::from(self.parity));
        for v in [self.left, self.dropped, self.born, self.frames, self.played] {
            o.u32(v);
        }
        o.u64(self.steps_done);
        o.u32(self.spouts.len() as u32);
        for s in &self.spouts {
            o.u32(u32::from(s.kind));
            o.vec2(s.at);
            o.vec2(s.aim);
            for v in [s.width, s.rate, s.speed, s.start, s.stop, s.level, s.drift] {
                o.f32(v);
            }
        }
        o.u32(self.pouring.len() as u32);
        for p in &self.pouring {
            o.f32(p.owed);
            o.u32(p.recent.len() as u32);
            for (g, frame) in &p.recent {
                o.grain(g);
                o.u32(*frame);
            }
            let (size, shape) = p.next.unwrap_or((0.0, 0));
            o.u32(u32::from(p.next.is_some()));
            o.f32(size);
            o.u32(u32::from(shape));
        }
        o.u32(self.most);
        o.0
    }

    pub fn from_bytes(bytes: &[u8]) -> anyhow::Result<SandState> {
        let mut i = In { bytes, at: 0 };
        anyhow::ensure!(i.u32()? == MAGIC, "not a sand restart point");
        let n = i.len(28)?;
        let mut kinds = Vec::with_capacity(n);
        for _ in 0..n {
            let (size, mix, corners, grip, rolling, bounce) =
                (i.f32()?, i.f32()?, i.f32()?, i.f32()?, i.f32()?, i.f32()?);
            kinds.push(SandKind { size, mix, corners, grip, rolling, bounce, seed: i.u32()? });
        }
        let gravity = i.vec2()?;
        let layout = Layout { origin: i.vec2()?, cell: i.f32()?, cols: i.u32()?, rows: i.u32()? };
        anyhow::ensure!(
            layout.cols >= 2 && layout.rows >= 2 && layout.cell > 0.0 && layout.cell.is_finite(),
            "a restart point's course is broken"
        );
        let n = i.len(4)?;
        anyhow::ensure!(n == layout.nodes(), "a restart point's course doesn't fit its layout");
        let distance = (0..n).map(|_| i.f32()).collect::<anyhow::Result<Vec<f32>>>()?;
        let field = SolidField { layout, wetting: vec![1.0; n], owner: vec![0; n], distance };
        let n = i.len(48)?;
        anyhow::ensure!(n <= MOST_GRAINS as usize, "a restart point holds more grains than a body may");
        let mut grains = Vec::with_capacity(n);
        for _ in 0..n {
            let mut g = GrainGpu::default();
            for v in g.pose.iter_mut().chain(g.vel.iter_mut()) {
                *v = i.f32()?;
            }
            for v in g.info.iter_mut() {
                *v = i.u32()?;
            }
            grains.push(g);
        }
        let mut springs: [Vec<[u32; 2]>; 2] = [Vec::new(), Vec::new()];
        for s in springs.iter_mut() {
            let n = i.len(8)?;
            // (A body writes them into buffers sized by its grains.)
            anyhow::ensure!(n == grains.len() * HISTORY as usize, "a restart point's springs don't fit its grains");
            for _ in 0..n {
                s.push([i.u32()?, i.u32()?]);
            }
        }
        let parity = i.u32()? as u8 & 1;
        let (left, dropped, born, frames, played) = (i.u32()?, i.u32()?, i.u32()?, i.u32()?, i.u32()?);
        let steps_done = i.u64()?;
        let n = i.len(44)?;
        let mut spouts = Vec::with_capacity(n);
        for _ in 0..n {
            let kind = i.u32()? as u8;
            let (at, aim) = (i.vec2()?, i.vec2()?);
            let (width, rate, speed, start, stop, level, drift) =
                (i.f32()?, i.f32()?, i.f32()?, i.f32()?, i.f32()?, i.f32()?, i.f32()?);
            spouts.push(Spout { kind, at, aim, width, rate, speed, start, stop, level, drift });
        }
        let n = i.len(20)?;
        let mut pouring = Vec::with_capacity(n);
        for _ in 0..n {
            let owed = i.f32()?;
            let m = i.len(36)?;
            let mut recent = Vec::with_capacity(m);
            for _ in 0..m {
                recent.push((i.grain()?, i.u32()?));
            }
            let waiting = i.u32()? != 0;
            let (size, shape) = (i.f32()?, i.u32()?);
            let next = waiting.then_some((size, shape.min(u32::from(u8::MAX)) as u8));
            pouring.push(Pouring { owed, recent, next });
        }
        let most = i.u32()?.clamp(1, MOST_GRAINS);
        Ok(SandState {
            kinds,
            gravity,
            field,
            grains,
            springs,
            parity,
            left,
            dropped,
            born,
            frames,
            played,
            steps_done,
            spouts,
            pouring,
            most,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> SandState {
        let layout = Layout { origin: Vec2::new(-8.0, -8.0), cell: 2.0, cols: 9, rows: 9 };
        let n = layout.nodes();
        let field = SolidField { layout, wetting: vec![1.0; n], owner: vec![0; n], distance: vec![5.0; n] };
        let grain = Grain {
            at: Vec2::new(1.0, 2.0),
            vel: Vec2::ZERO,
            angle: 0.5,
            spin: 0.0,
            size: 3.0,
            kind: 0,
            shape: 1,
            level: 4,
        };
        let grains = vec![GrainGpu::default(); 2];
        let springs = [vec![[1, 2]; 2 * HISTORY as usize], vec![[3, 4]; 2 * HISTORY as usize]];
        SandState {
            kinds: vec![SandKind::default()],
            gravity: Vec2::new(0.0, 4200.0),
            field,
            grains,
            springs,
            parity: 1,
            left: 0,
            dropped: 3,
            born: 2,
            frames: 120,
            played: 121,
            steps_done: 9_000,
            spouts: vec![Spout::default()],
            pouring: vec![Pouring { owed: 1.5, recent: vec![(grain, 119)], next: Some((3.0, 2)) }],
            most: 1_000,
        }
    }

    /// A broken restart point is refused, never a panic, and never one a body can't be made from.
    #[test]
    fn a_broken_restart_point_is_refused_never_a_panic() {
        let state = small();
        let bytes = state.to_bytes();
        assert_eq!(SandState::from_bytes(&bytes).unwrap(), state);
        for cut in 0..bytes.len() {
            assert!(SandState::from_bytes(&bytes[..cut]).is_err());
        }
        for at in 0..bytes.len() {
            for flip in [0x01u8, 0x80, 0xff] {
                let mut x = bytes.clone();
                x[at] ^= flip;
                let _ = SandState::from_bytes(&x);
            }
        }
        // Springs that don't fit the grains (a body writes them into buffers sized by its grains).
        let mut more = state.clone();
        more.springs[0].push([5, 6]);
        assert!(SandState::from_bytes(&more.to_bytes()).is_err());
        // A course with no cells across.
        let mut flat = state.clone();
        flat.field.layout.cols = 0;
        flat.field.layout.rows = 0;
        flat.field.distance.clear();
        assert!(SandState::from_bytes(&flat.to_bytes()).is_err());
        // More grains than a body may hold is mended to the most.
        let mut most = state;
        most.most = u32::MAX;
        assert_eq!(SandState::from_bytes(&most.to_bytes()).unwrap().most, crate::numbers::MOST_GRAINS);
    }
}
