//! What a Water scene's camera follows (part 9c, `docs/superpowers/plans/water-mode/part9-big-courses.md`):
//! each frame the card adds up the liquid in blocks of [`FOLLOW_BLOCK`] world pixels (`report.wgsl`), the
//! host reads the blocks back with the frame's report ([`FollowMap`], `Water::follow_maps`), and a
//! [`Summary`] turns the maps, in frame order, into where the water's front, its busiest part and all of
//! it are each frame ([`FollowFrame`]). Nothing here moves the water: the maps are made whether anything
//! follows or not, so a camera edit never needs the final made again.

use glam::Vec2;

use crate::solid::Layout;

/// A follow block's side, in world pixels.
pub const FOLLOW_BLOCK: f32 = 64.0;
/// The words a block takes on the card: its liquid's drops, the sum of their speeds (pixels a second,
/// each at most 65535), and the sums of their places across and down in the block (1/16 pixel).
pub const FOLLOW_WORDS: usize = 4;
/// The share of a block the liquid must cover for the water's front to have reached it.
const REACHED: f32 = 0.05;
/// How long a block counts toward the front once reached (frames: half a second).
const FRONT_FRAMES: u32 = 30;
/// The busiest water: the blur round each block (blocks each way) and how far round the busiest block
/// its moving liquid is taken (blocks each way).
const BUSY_BLUR: i32 = 2;
const BUSY_ROUND: i32 = 3;

/// The blocks over a course: from the layout's first node, `across` x `down` of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FollowGrid {
    /// The world place of block 0's top left corner (the layout's first node).
    pub origin: Vec2,
    pub across: u32,
    pub down: u32,
    /// The layout's cell (pixels): a drop's room is a quarter of its square.
    pub cell: f32,
}

impl FollowGrid {
    pub fn of(layout: &Layout) -> FollowGrid {
        let size = |nodes: u32| ((nodes as f32 * layout.cell) / FOLLOW_BLOCK).ceil().max(1.0) as u32;
        FollowGrid { origin: layout.origin, across: size(layout.cols), down: size(layout.rows), cell: layout.cell }
    }

    pub fn blocks(&self) -> usize {
        self.across as usize * self.down as usize
    }

    /// Block `at`'s top left corner, in world pixels.
    pub fn corner(&self, at: u32) -> Vec2 {
        self.origin + Vec2::new((at % self.across) as f32, (at / self.across) as f32) * FOLLOW_BLOCK
    }

    /// The drops that cover `share` of a block.
    fn drops_for(&self, share: f32) -> f32 {
        share * FOLLOW_BLOCK * FOLLOW_BLOCK / (self.cell * self.cell * 0.25).max(1e-6)
    }
}

/// One block's liquid in a frame, as the card added it up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FollowBlock {
    /// The block's number (row by row).
    pub at: u32,
    pub drops: u32,
    /// The sum of its drops' speeds, pixels a second.
    pub speed: u32,
    /// The sums of its drops' places in the block, 1/16 pixel.
    pub x: u32,
    pub y: u32,
}

impl FollowBlock {
    /// The middle of its liquid, in world pixels.
    pub fn middle(&self, grid: &FollowGrid) -> Vec2 {
        let n = self.drops.max(1) as f32;
        grid.corner(self.at) + Vec2::new(self.x as f32 / n, self.y as f32 / n) / 16.0
    }
}

/// The liquid at the end of water frame `frame` (its moment is `frame + 1`): the blocks that hold any,
/// in block order, and where each moving part was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FollowMap {
    pub frame: u32,
    pub blocks: Vec<FollowBlock>,
    /// Each moving part's place (world pixels), in the body's order.
    pub parts: Vec<Vec2>,
}

impl FollowMap {
    /// The map of frame `frame` from the card's words ([`FOLLOW_WORDS`] a block).
    pub fn of_words(frame: u32, words: &[u32], parts: Vec<Vec2>) -> FollowMap {
        let blocks = words
            .chunks_exact(FOLLOW_WORDS)
            .enumerate()
            .filter(|(_, w)| w[0] > 0)
            .map(|(at, w)| FollowBlock { at: at as u32, drops: w[0], speed: w[1], x: w[2], y: w[3] })
            .collect();
        FollowMap { frame, blocks, parts }
    }

    /// The maps as bytes (a take's follow file holds a chunk's).
    pub fn to_bytes(maps: &[FollowMap]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut put = |v: u32| out.extend_from_slice(&v.to_le_bytes());
        put(maps.len() as u32);
        for m in maps {
            put(m.frame);
            put(m.blocks.len() as u32);
            put(m.parts.len() as u32);
            for b in &m.blocks {
                for v in [b.at, b.drops, b.speed, b.x, b.y] {
                    put(v);
                }
            }
            for p in &m.parts {
                put(p.x.to_bits());
                put(p.y.to_bits());
            }
        }
        out
    }

    /// Maps from [`FollowMap::to_bytes`]'s bytes.
    pub fn from_bytes(bytes: &[u8]) -> anyhow::Result<Vec<FollowMap>> {
        let mut at = 0;
        let mut get = || -> anyhow::Result<u32> {
            let b = bytes.get(at..at + 4).ok_or_else(|| anyhow::anyhow!("the follow maps are cut short"))?;
            at += 4;
            Ok(u32::from_le_bytes(b.try_into().expect("four bytes")))
        };
        let count = get()?;
        anyhow::ensure!(count as usize <= bytes.len() / 12, "the follow maps are broken");
        let mut maps = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let frame = get()?;
            let (blocks, parts) = (get()?, get()?);
            anyhow::ensure!(
                (blocks as usize).saturating_mul(20).saturating_add(parts as usize * 8) <= bytes.len(),
                "the follow maps are broken"
            );
            let mut m = FollowMap { frame, blocks: Vec::with_capacity(blocks as usize), parts: Vec::new() };
            for _ in 0..blocks {
                let (a, drops, speed, x, y) = (get()?, get()?, get()?, get()?, get()?);
                m.blocks.push(FollowBlock { at: a, drops, speed, x, y });
            }
            for _ in 0..parts {
                let (x, y) = (f32::from_bits(get()?), f32::from_bits(get()?));
                m.parts.push(Vec2::new(x, y));
            }
            maps.push(m);
        }
        Ok(maps)
    }
}

/// A place to follow and how much room round it (half its size), in world pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub centre: Vec2,
    pub half: Vec2,
}

/// What the camera can follow at the end of a water frame. Each is `None` only until there first is
/// one; after that a frame with none keeps the last (the shot rests where the water last was).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FollowFrame {
    /// Where the water has just arrived: the blocks it reached in the last half second, by their liquid.
    pub front: Option<Spot>,
    /// The moving liquid round the block with the most of it (blurred over 5 x 5 blocks).
    pub busiest: Option<Spot>,
    /// All the liquid.
    pub all: Option<Spot>,
    /// Each moving part's place.
    pub parts: Vec<Vec2>,
}

/// The maps of a body (or a take), frame by frame from frame 0, as what the camera follows.
#[derive(Clone, Debug)]
pub struct Summary {
    grid: FollowGrid,
    /// The frame each block was first reached by the water (`u32::MAX`: not yet).
    reached: Vec<u32>,
    frames: Vec<FollowFrame>,
    /// (Kept between frames: each block's speed sum this frame, zeroed after.)
    speed: Vec<u32>,
}

impl Summary {
    pub fn new(grid: FollowGrid) -> Summary {
        Summary { grid, reached: vec![u32::MAX; grid.blocks()], frames: Vec::new(), speed: vec![0; grid.blocks()] }
    }

    pub fn grid(&self) -> FollowGrid {
        self.grid
    }

    /// What to follow at the end of each frame summed so far (frame `k` at `k`).
    pub fn frames(&self) -> &[FollowFrame] {
        &self.frames
    }

    /// Adds `map`, the next frame's: a map of a frame already summed is skipped (a copy plays the same
    /// water), and frames missing before it keep what came before.
    pub fn push(&mut self, map: &FollowMap) {
        let k = map.frame as usize;
        if k < self.frames.len() {
            return;
        }
        while self.frames.len() < k {
            let last = self.frames.last().cloned().unwrap_or_default();
            self.frames.push(last);
        }
        let last = self.frames.last().cloned().unwrap_or_default();
        let grid = self.grid;
        let blocks: Vec<&FollowBlock> = map.blocks.iter().filter(|b| (b.at as usize) < grid.blocks()).collect();
        // All the water.
        let all = spot_of(&grid, blocks.iter().map(|b| (*b, b.drops as f32)));
        // The front: the blocks reached in the last half second.
        let need = grid.drops_for(REACHED);
        for b in &blocks {
            let r = &mut self.reached[b.at as usize];
            if *r == u32::MAX && b.drops as f32 >= need {
                *r = map.frame;
            }
        }
        let fresh = |b: &&&FollowBlock| {
            let r = self.reached[b.at as usize];
            r != u32::MAX && map.frame - r < FRONT_FRAMES
        };
        let front = spot_of(&grid, blocks.iter().filter(fresh).map(|b| (*b, b.drops as f32)));
        // The busiest water.
        for b in &blocks {
            self.speed[b.at as usize] = b.speed;
        }
        let busy = |at: u32, reach: i32| {
            let (bx, by) = ((at % grid.across) as i32, (at / grid.across) as i32);
            let mut sum = 0u64;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (x, y) = (bx + dx, by + dy);
                    if x >= 0 && y >= 0 && (x as u32) < grid.across && (y as u32) < grid.down {
                        sum += u64::from(self.speed[(y as u32 * grid.across + x as u32) as usize]);
                    }
                }
            }
            sum
        };
        let mut best: Option<(u64, u32)> = None;
        for b in &blocks {
            let s = busy(b.at, BUSY_BLUR);
            if s > 0 && best.is_none_or(|(m, _)| s > m) {
                best = Some((s, b.at));
            }
        }
        let busiest = best.and_then(|(_, at)| {
            let (cx, cy) = ((at % grid.across) as i32, (at / grid.across) as i32);
            let near = |b: &&&FollowBlock| {
                let (x, y) = ((b.at % grid.across) as i32, (b.at / grid.across) as i32);
                (x - cx).abs() <= BUSY_ROUND && (y - cy).abs() <= BUSY_ROUND && b.speed > 0
            };
            spot_of(&grid, blocks.iter().filter(near).map(|b| (*b, b.speed as f32)))
        });
        for b in &blocks {
            self.speed[b.at as usize] = 0;
        }
        self.frames.push(FollowFrame {
            front: front.or(last.front),
            busiest: busiest.or(last.busiest),
            all: all.or(last.all),
            parts: map.parts.clone(),
        });
    }
}

/// The middle of `blocks`' liquid by each one's weight, and half the span of the blocks; `None` with
/// no weight.
fn spot_of<'a>(grid: &FollowGrid, blocks: impl Iterator<Item = (&'a FollowBlock, f32)>) -> Option<Spot> {
    let (mut sum, mut weight) = (glam::DVec2::ZERO, 0.0f64);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for (b, w) in blocks {
        if w <= 0.0 {
            continue;
        }
        sum += b.middle(grid).as_dvec2() * f64::from(w);
        weight += f64::from(w);
        let corner = grid.corner(b.at);
        lo = lo.min(corner);
        hi = hi.max(corner + Vec2::splat(FOLLOW_BLOCK));
    }
    (weight > 0.0).then(|| Spot { centre: (sum / weight).as_vec2(), half: (hi - lo) * 0.5 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> FollowGrid {
        FollowGrid { origin: Vec2::new(-320.0, -640.0), across: 10, down: 20, cell: 4.0 }
    }

    /// A block full of still liquid (256 drops at 4 px fill 64 x 64) with its middle in the middle.
    fn full(at: u32) -> FollowBlock {
        FollowBlock { at, drops: 1024, speed: 0, x: 1024 * 512, y: 1024 * 512 }
    }

    fn moving(at: u32, speed: u32) -> FollowBlock {
        FollowBlock { speed, ..full(at) }
    }

    fn map(frame: u32, blocks: Vec<FollowBlock>) -> FollowMap {
        FollowMap { frame, blocks, parts: Vec::new() }
    }

    #[test]
    fn a_grid_covers_the_course() {
        let layout = Layout { origin: Vec2::new(-10.0, -20.0), cell: 3.0, cols: 361, rows: 641 };
        let g = FollowGrid::of(&layout);
        assert_eq!((g.across, g.down), (17, 31), "1083 x 1923 pixels in blocks of 64");
        assert_eq!(g.corner(18), Vec2::new(54.0, 44.0));
    }

    #[test]
    fn the_words_and_the_bytes_read_back() {
        let words = [0, 0, 0, 0, 5, 100, 80, 160, 0, 9, 9, 9];
        let m = FollowMap::of_words(7, &words, vec![Vec2::new(1.5, -2.0)]);
        assert_eq!(m.blocks, vec![FollowBlock { at: 1, drops: 5, speed: 100, x: 80, y: 160 }]);
        assert_eq!(m.blocks[0].middle(&grid()), Vec2::new(-320.0 + 64.0 + 1.0, -640.0 + 2.0));
        let maps = vec![m.clone(), map(8, vec![full(3), full(4)])];
        assert_eq!(FollowMap::from_bytes(&FollowMap::to_bytes(&maps)).unwrap(), maps);
        assert!(FollowMap::from_bytes(&FollowMap::to_bytes(&maps)[..30]).is_err());
        assert!(FollowMap::from_bytes(&[255, 255, 255, 255]).is_err());
    }

    #[test]
    fn all_the_water_is_its_middle_and_span() {
        let mut s = Summary::new(grid());
        s.push(&map(0, vec![full(0), full(12)]));
        let all = s.frames()[0].all.unwrap();
        assert_eq!(all.centre, grid().origin + Vec2::new(96.0, 64.0));
        assert_eq!(all.half, Vec2::new(96.0, 64.0));
    }

    /// The front moves down a tall course as the water reaches each block, and stays at the last one
    /// once the water stops.
    #[test]
    fn the_front_follows_where_the_water_arrives() {
        let g = grid();
        let mut s = Summary::new(g);
        let mut blocks = vec![full(5)];
        for k in 0..200u32 {
            if k % 10 == 0 && k > 0 && k <= 150 {
                blocks.push(full(5 + 10 * (k / 10)));
            }
            s.push(&map(k, blocks.clone()));
        }
        let f = &s.frames();
        let row = |k: usize| ((f[k].front.unwrap().centre.y - g.origin.y) / 64.0).floor() as i32;
        assert_eq!(row(0), 0, "at first, the water where it starts");
        assert!(row(60) >= 5 && row(60) <= 6, "row {}", row(60));
        assert_eq!(row(155), 14, "the three blocks reached last");
        assert_eq!(row(199), 15, "it stays there");
        assert_eq!(f[199].front, f[180].front);
        // A block with too little water hasn't been reached.
        let mut thin = Summary::new(g);
        thin.push(&map(0, vec![full(0)]));
        for k in 1..60 {
            thin.push(&map(k, vec![full(0), FollowBlock { drops: 10, ..full(190) }]));
        }
        assert!(thin.frames()[59].front.unwrap().centre.y < g.origin.y + 64.0);
    }

    #[test]
    fn the_busiest_water_is_a_moving_stream_not_a_still_pool() {
        let g = grid();
        let mut s = Summary::new(g);
        let pool: Vec<FollowBlock> = (150..200).map(full).collect();
        let mut blocks = pool.clone();
        blocks.extend([moving(23, 5000), moving(33, 8000), moving(43, 6000)]);
        s.push(&map(0, blocks));
        let b = s.frames()[0].busiest.unwrap();
        let block = ((b.centre - g.origin) / 64.0).floor();
        assert_eq!(block.x, 3.0);
        assert!((2.0..=4.0).contains(&block.y), "{block}");
        // Then nothing moves: it stays.
        s.push(&map(1, pool));
        assert_eq!(s.frames()[1].busiest, Some(b));
    }

    #[test]
    fn maps_of_frames_summed_already_are_skipped_and_gaps_keep_the_last() {
        let mut s = Summary::new(grid());
        s.push(&map(0, vec![full(0)]));
        s.push(&map(0, vec![full(99)]));
        assert_eq!(s.frames().len(), 1);
        s.push(&map(3, vec![full(1)]));
        assert_eq!(s.frames().len(), 4);
        assert_eq!(s.frames()[2], s.frames()[0]);
        let mut again = Summary::new(grid());
        again.push(&map(0, vec![full(0)]));
        again.push(&map(3, vec![full(1)]));
        assert_eq!(again.frames(), s.frames(), "the same maps give the same frames");
    }
}
