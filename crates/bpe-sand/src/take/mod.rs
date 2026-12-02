//! A sand final's take on disk (the spec's section 3): sixty moments a scene second, a chunk file a
//! second (`bpe_water`'s chunk files), each starting with a **key moment** (every living grain's
//! pose) and then **change moments** (only the grains whose quantized pose changed since the last
//! one kept, found on the card: [`moved`]). Places are kept in 1/16 px (1/8 px on a course over
//! 4,096 px), angles in 1/65,536 of a turn ([`codec`]). A grain's looks are kept once, in the
//! looks file of the second it is born; restart points every 120 frames ([`point`]).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use bpe_water::drops::capture::Moment;
use bpe_water::take::chunk::{Chunk, ChunkWriter};

use crate::body::{Sand, SandState};

pub mod codec;
pub(crate) mod moved;
pub mod point;

use codec::Kept3;
pub use point::{GrainLook, TakeHead};

/// What a take's files hold and how.
pub const TAKE_FORMAT: u32 = 1;
/// Bumped by hand when the engine's host code changes what it makes (its sources are hashed too).
pub const ENGINE_VERSION: u32 = 1;
/// Frames between restart points.
pub const POINT_EVERY: u32 = 120;

/// A print of the engine's sources (`build.rs`).
const SOURCES_PRINT: u64 = include!(concat!(env!("OUT_DIR"), "/sources_print.rs"));

/// The engine's print: its shader and sources, the take's format and the engine's version. A take
/// made with another print is never used.
pub fn engine_print() -> u64 {
    let mut h = DefaultHasher::new();
    crate::body::engine_source().hash(&mut h);
    SOURCES_PRINT.hash(&mut h);
    TAKE_FORMAT.hash(&mut h);
    ENGINE_VERSION.hash(&mut h);
    h.finish()
}

/// Quanta a pixel for a course `w` x `h` pixels.
pub fn per_px(w: f32, h: f32) -> f32 {
    if w.max(h) > 4096.0 { 8.0 } else { 16.0 }
}

/// A grain's pose as a take keeps it: quantized x, y and angle.
pub fn quantize(at: glam::Vec2, angle: f32, per_px: f32) -> [i32; 3] {
    let q = |v: f32| (v + 0.5).floor() as i32;
    let a = q(angle * (65_536.0 / std::f32::consts::TAU));
    [q(at.x * per_px), q(at.y * per_px), a & 0xffff]
}

/// What a finished take holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeInfo {
    pub frames: u32,
    pub bytes: u64,
}

/// Writes a take as its body plays.
pub struct TakeWriter {
    dir: PathBuf,
    moved: Option<moved::Moved>,
    per_px: f32,
    chunk: Option<ChunkWriter>,
    last: Vec<Kept3>,
    /// Serials so far, and the first serial and looks of this second's births.
    count: u32,
    looks_first: u32,
    looks: Vec<GrainLook>,
    frames: u32,
    bytes: u64,
    /// The bytes of each moment written (for measuring).
    pub moment_bytes: Vec<u64>,
}

impl TakeWriter {
    /// A take in `dir` (made if missing; its old files are written over).
    pub fn new(dir: &Path) -> anyhow::Result<TakeWriter> {
        std::fs::create_dir_all(dir).with_context(|| format!("couldn't make {}", dir.display()))?;
        Ok(TakeWriter {
            dir: dir.to_path_buf(),
            moved: None,
            per_px: 16.0,
            chunk: None,
            last: Vec::new(),
            count: 0,
            looks_first: 0,
            looks: Vec::new(),
            frames: 0,
            bytes: 0,
            moment_bytes: Vec::new(),
        })
    }

    /// Goes on with the take in `dir` from its restart point at frame `from` (a multiple of
    /// [`POINT_EVERY`] the take has whole): its head is cut back to `from` frames first, and the
    /// body to play on is made from the state returned (`Sand::from_state`); push its moment at
    /// `from` first. Refused when the take is of another format or engine, or has no such point.
    pub fn resume(dir: &Path, from: u32) -> anyhow::Result<(TakeWriter, SandState)> {
        let head = point::read_head(dir)?;
        ensure!(head.format == TAKE_FORMAT, "the take is of another format ({})", head.format);
        ensure!(head.print == engine_print(), "the take was made by another engine");
        ensure!(
            from > 0 && from.is_multiple_of(POINT_EVERY) && from <= head.frames,
            "the take has no restart point to go on from at frame {from}"
        );
        let state = point::read_point(dir, from)?;
        ensure!(state.frames == from, "the restart point at frame {from} is broken");
        // Every grain born before the moment at `from` has its looks in the seconds before it.
        let mut count = 0;
        for second in 0..from / 60 {
            let (first, looks) = point::read_looks(dir, second)?;
            ensure!(first == count, "the take's looks are broken");
            count += looks.len() as u32;
        }
        point::write_head(dir, &TakeHead { frames: from, ..head })?;
        let writer = TakeWriter {
            per_px: head.per_px,
            count,
            looks_first: count,
            frames: from,
            bytes: head.bytes,
            ..TakeWriter::new(dir)?
        };
        Ok((writer, state))
    }

    /// Keeps the body's moment now (its frame `sand.frames()`, which must be the next one: push
    /// frame 0 before the first frame, then after each frame). Waits for the card.
    pub fn push(&mut self, sand: &Sand) -> anyhow::Result<()> {
        let frame = sand.frames();
        ensure!(frame == self.frames, "a take's moments come in order: {frame} after {}", self.frames);
        if self.moved.is_none() {
            let l = sand.layout();
            self.per_px = per_px((l.cols - 1) as f32 * l.cell, (l.rows - 1) as f32 * l.cell);
            self.moved = Some(moved::Moved::new(sand.gpu().device()));
        }
        let second = frame / 60;
        let key = frame.is_multiple_of(60);
        if key {
            self.close_second()?;
            self.chunk = Some(ChunkWriter::new(&self.dir, second)?);
        }
        let count = sand.exact_count();
        let kept = self.moved.as_mut().expect("made above").run(sand, count, key, self.per_px);
        if count > self.count {
            let born = sand.read_range(self.count, count);
            self.looks.extend(born.iter().map(|g| {
                let o = g.out();
                GrainLook { size: o.size, kind: o.kind, shape: o.shape, level: o.level }
            }));
            self.count = count;
        }
        let bytes = codec::encode(frame, key, count, &kept, &mut self.last);
        self.chunk.as_mut().expect("a chunk is open").push(Moment { frame, steps: 0, of: 1 }, &bytes)?;
        self.moment_bytes.push(bytes.len() as u64);
        if frame.is_multiple_of(POINT_EVERY) && frame > 0 {
            self.bytes += point::write_point(&self.dir, frame, &sand.state())?;
        }
        self.frames += 1;
        Ok(())
    }

    /// Finishes this second's chunk and looks, and says so in the head: a take whose make stops
    /// part-way reads to its last whole second.
    fn close_second(&mut self) -> anyhow::Result<()> {
        if let Some(chunk) = self.chunk.take() {
            let second = chunk.second();
            self.bytes += chunk.finish()?.bytes;
            self.bytes += point::write_looks(&self.dir, second, self.looks_first, &self.looks)?;
            self.looks_first = self.count;
            self.looks.clear();
            self.write_head()?;
        }
        Ok(())
    }

    /// The head for the moments kept whole so far.
    fn write_head(&self) -> anyhow::Result<()> {
        let head = TakeHead {
            format: TAKE_FORMAT,
            print: engine_print(),
            frames: self.frames,
            per_px: self.per_px,
            bytes: self.bytes,
        };
        point::write_head(&self.dir, &head)
    }

    /// Moments kept so far (the next one pushed is this frame's).
    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// Finishes the take: its last chunk, its looks and its head.
    pub fn finish(mut self) -> anyhow::Result<TakeInfo> {
        self.close_second()?;
        self.write_head()?;
        Ok(TakeInfo { frames: self.frames, bytes: self.bytes })
    }
}

/// One moment of a take: every serial's pose (x, y, angle; NaN where the grain is gone or not yet
/// born) and looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TakeMoment {
    pub frame: u32,
    pub poses: Vec<[f32; 3]>,
    pub looks: Vec<GrainLook>,
}

/// Reads a take's moments.
pub struct TakeReader {
    dir: PathBuf,
    head: TakeHead,
    looks: Vec<GrainLook>,
    looks_seconds: u32,
    chunk: Option<(u32, Chunk)>,
    last: Vec<Kept3>,
    /// The frame `last` is at.
    at: Option<u32>,
    moment: TakeMoment,
    /// The frame `moment` was built for (asked for again, it is handed back as it is).
    built: Option<u32>,
}

impl TakeReader {
    /// Opens the take in `dir`: refused when it has no head or was made by another engine. A take
    /// whose make stopped part-way reads to its last whole second.
    pub fn open(dir: &Path) -> anyhow::Result<TakeReader> {
        let reader = TakeReader::open_stored(dir)?;
        ensure!(reader.head.print == engine_print(), "the take was made by another engine");
        Ok(reader)
    }

    /// Opens a take kept for a test (the kit's pinned take): its format is checked but not the
    /// engine that made it, so a change to the engine doesn't break it.
    pub fn open_stored(dir: &Path) -> anyhow::Result<TakeReader> {
        let head = point::read_head(dir)?;
        ensure!(head.format == TAKE_FORMAT, "the take is of another format ({})", head.format);
        ensure!(head.per_px > 0.0 && head.per_px.is_finite(), "the take's head is broken");
        Ok(TakeReader {
            dir: dir.to_path_buf(),
            head,
            looks: Vec::new(),
            looks_seconds: 0,
            chunk: None,
            last: Vec::new(),
            at: None,
            moment: TakeMoment::default(),
            built: None,
        })
    }

    pub fn frames(&self) -> u32 {
        self.head.frames
    }

    pub fn head(&self) -> &TakeHead {
        &self.head
    }

    /// Moment `frame` (reading on from the last one asked for when it can).
    pub fn moment(&mut self, frame: u32) -> anyhow::Result<&TakeMoment> {
        ensure!(frame < self.head.frames, "the take has no frame {frame}");
        if self.built == Some(frame) {
            return Ok(&self.moment);
        }
        self.built = None;
        let second = frame / 60;
        while self.looks_seconds <= second {
            let (first, looks) = point::read_looks(&self.dir, self.looks_seconds)?;
            ensure!(first as usize == self.looks.len(), "the take's looks are broken");
            self.looks.extend(looks);
            self.looks_seconds += 1;
        }
        let from = match (self.at, &self.chunk) {
            (Some(at), Some((s, _))) if *s == second && at <= frame => at + 1,
            _ => {
                self.chunk = Some((second, Chunk::open(&self.dir, second)?));
                60 * second
            }
        };
        let (_, chunk) = self.chunk.as_mut().expect("opened above");
        for f in from..=frame {
            let i = chunk.moments().position(|m| m.frame == f).context("a moment is missing")?;
            let head = codec::decode(&chunk.bytes(i)?, &mut self.last)?;
            ensure!(head.frame == f && head.key == (f % 60 == 0), "the take's moments are broken");
            self.at = Some(f);
        }
        let per = self.head.per_px;
        let unit = std::f32::consts::TAU / 65_536.0;
        self.moment.frame = frame;
        self.moment.poses = self
            .last
            .iter()
            .map(|k| match k {
                Some(q) => [q[0] as f32 / per, q[1] as f32 / per, f32::from(q[2] as u16 as i16) * unit],
                None => [f32::NAN; 3],
            })
            .collect();
        let n = self.last.len().min(self.looks.len());
        self.moment.looks = self.looks[..n].to_vec();
        self.built = Some(frame);
        Ok(&self.moment)
    }

    /// The restart point at `frame` (a multiple of [`POINT_EVERY`]).
    pub fn point(&self, frame: u32) -> anyhow::Result<SandState> {
        // (A take made again in the same folder leaves the last one's later files behind.)
        ensure!(
            frame > 0 && frame.is_multiple_of(POINT_EVERY) && frame < self.head.frames,
            "the take has no restart point at frame {frame}"
        );
        let state = point::read_point(&self.dir, frame)?;
        ensure!(state.frames == frame, "the restart point at frame {frame} is broken");
        Ok(state)
    }
}
