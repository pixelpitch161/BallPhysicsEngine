//! A Sand scene's final (Sand S2, `docs/superpowers/plans/sand-mode/s2-editor.md` Task 5): the
//! scene's sand at its true size, played once on the card into a take (`bpe_sand::take`) in the
//! shared finals folder (`crate::things::water::finals`), in a folder named by its print with a
//! **book** (`sand.ron`) beside it: what made it, on what card, and how far it is made. A take is a
//! cache: one that doesn't read, was made on another card or by another engine counts as not made.
//! A make that stops keeps every whole second; the next goes on from its last restart point.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use anyhow::Context;
use bpe_core::{Resolved, Scene};
use bpe_sand::take::{POINT_EVERY, TakeWriter};
use bpe_sand::{Sand, SandGpu};
use serde::{Deserialize, Serialize};

use super::setup::SandSetup;
use crate::things::water::finals::{Finals, PROGRAM, now, write_whole};
use crate::things::water::make::{MakeProgress, card_name};

/// The book's file in a take's folder.
pub const SAND_BOOK: &str = "sand.ron";
/// What a book holds and how.
pub const BOOK_FORMAT: u32 = 1;

/// The kit's Sand sources (`build.rs`): a program whose sand changed never takes an older take.
const SAND_SOURCES: u64 = include!(concat!(env!("OUT_DIR"), "/sand_sources_print.rs"));

/// The engine a Sand take is made with: the sand engine's print, the kit's Sand sources and its
/// Water sources (the course is Water's). A take made with any other is not used.
pub fn engine() -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    (bpe_sand::take::engine_print(), SAND_SOURCES, crate::things::water::finals::engine()).hash(&mut h);
    h.finish()
}

/// What a Sand take is and how far it is made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SandBook {
    pub format: u32,
    pub engine: u64,
    pub program: String,
    /// The card it was made on (`card_name`).
    pub card: String,
    /// The make's print ([`SandMake::print`]).
    pub print: u64,
    /// Frames the take holds whole (whole seconds while it is made; every frame once finished).
    pub frames: u32,
    /// Its restart points' frames.
    pub points: Vec<u32>,
    /// Grains born by the last frame made.
    pub grains: u32,
    /// Seconds spent making, and the frames made in them.
    pub seconds_making: f64,
    pub frames_made: u32,
    /// When it was last used (seconds since 1970).
    pub last_used: u64,
}

impl SandBook {
    /// A book for a take of `print` not made yet, on `card`.
    pub fn new(print: u64, card: &str) -> SandBook {
        SandBook {
            format: BOOK_FORMAT,
            engine: engine(),
            program: PROGRAM.to_string(),
            card: card.to_string(),
            print,
            frames: 0,
            points: Vec::new(),
            grains: 0,
            seconds_making: 0.0,
            frames_made: 0,
            last_used: now(),
        }
    }

    /// Whether this program can use the take on `card`.
    fn usable(&self, card: &str) -> bool {
        self.format == BOOK_FORMAT && self.engine == engine() && self.program == PROGRAM && self.card == card
    }

    /// Seconds a frame took to make (once a few were made).
    pub fn seconds_a_frame(&self) -> Option<f64> {
        (self.frames_made > 30).then(|| self.seconds_making / f64::from(self.frames_made))
    }
}

/// The book in a take's folder `dir`, if it reads.
pub fn read_book(dir: &Path) -> Option<SandBook> {
    let text = std::fs::read_to_string(dir.join(SAND_BOOK)).ok()?;
    ron::from_str(&text).ok()
}

/// Writes `book` into `dir` whole.
pub fn write_book(dir: &Path, book: &SandBook) -> anyhow::Result<()> {
    write_whole(&dir.join(SAND_BOOK), ron::to_string(book)?.as_bytes())
}

/// What a Sand scene's final is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SandStatus {
    /// Frames made from the start (every one right: a changed scene has another print).
    pub made: u32,
    /// Frames the scene needs.
    pub needs: u32,
    /// The frame a make goes on from: the last restart point made, or 0.
    pub restart: u32,
    /// Whether a usable take of this scene is there.
    pub own: bool,
}

impl SandStatus {
    pub fn complete(&self) -> bool {
        self.made >= self.needs
    }

    /// Whether frame `frame` is made.
    pub fn good_at(&self, frame: u32) -> bool {
        frame < self.made
    }
}

/// A Sand scene's final to make.
#[derive(Clone)]
pub struct SandMake {
    /// The scene's sand at its true size.
    pub setup: Arc<SandSetup>,
    /// Frames it holds: every scene frame of its Length and the one at its end.
    pub frames: u32,
    /// Made by itself: a new take is marked so ([`Finals::mark_by_itself`]); any other make keeps
    /// its take for good ([`Finals::keep`]).
    pub by_itself: bool,
}

impl SandMake {
    /// `scene`'s final, `length` seconds long (`None` unless it is a Sand scene).
    pub fn of(scene: &Scene, resolved: &Resolved, length: f64) -> Option<SandMake> {
        let setup = SandSetup::of(scene, resolved, 1)?;
        let frames = (length.max(0.0) * 60.0).round() as u32 + 1;
        Some(SandMake { setup: Arc::new(setup), frames, by_itself: false })
    }

    /// The take's print: the scene's sand (its length left out: a longer scene goes on with it).
    pub fn print(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        ("sand final", self.setup.print).hash(&mut h);
        h.finish()
    }

    /// Where the scene's final is in `finals`, made on `card`.
    pub fn status(&self, finals: &Finals, card: &str) -> SandStatus {
        let book = read_book(&finals.take_dir(self.print())).filter(|b| b.print == self.print() && b.usable(card));
        match book {
            Some(b) => {
                let made = b.frames.min(self.frames);
                let restart = b.points.iter().copied().filter(|p| *p <= made && *p < self.frames).max().unwrap_or(0);
                SandStatus { made, needs: self.frames, restart, own: true }
            }
            None => SandStatus { made: 0, needs: self.frames, restart: 0, own: false },
        }
    }

    /// Makes what is missing of the final into `finals` on `gpu`; returns its book. `stop` ends it
    /// before the next frame, keeping every whole second (the book says how far it is).
    pub fn make(
        &self,
        gpu: &Arc<SandGpu>,
        finals: &Finals,
        progress: &MakeProgress,
        stop: &AtomicBool,
    ) -> anyhow::Result<SandBook> {
        let card = card_name(gpu.device());
        let print = self.print();
        let dir = finals.take_dir(print);
        let status = self.status(finals, &card);
        if status.complete() {
            finals.touch(print);
            if !self.by_itself {
                finals.keep(print);
            }
            progress.phase.store(2, Ordering::Release);
            return read_book(&dir).context("the final's book doesn't read");
        }
        let mut lock = finals.lock_take(print)?;
        if !status.own {
            // (Another engine's or card's take, or the rest of one that never read: begun afresh.)
            lock.clear_files()?;
        }
        match self.by_itself {
            true if !status.own => finals.mark_by_itself(print),
            true => {}
            false => finals.keep(print),
        }
        let from = status.restart;
        progress.from.store(from, Ordering::Relaxed);
        progress.at.store(from, Ordering::Relaxed);
        progress.to.store(self.frames, Ordering::Relaxed);
        progress.phase.store(0, Ordering::Release);
        let built = Instant::now();
        let mut book = match read_book(&dir).filter(|_| status.own) {
            Some(old) => SandBook { frames: from, last_used: now(), ..old },
            None => SandBook::new(print, &card),
        };
        book.points.retain(|p| *p <= from);
        let (mut writer, mut sand) = if from > 0 {
            let (writer, state) = TakeWriter::resume(&dir, from).context("the final's restart point doesn't read")?;
            (writer, Sand::from_state(gpu.clone(), &state))
        } else {
            let field = self.setup.field();
            let writer = TakeWriter::new(&dir)?;
            (writer, self.setup.start(gpu.clone(), &field))
        };
        writer.push(&sand)?;
        progress.field_ms.store(built.elapsed().as_millis() as u32, Ordering::Relaxed);
        write_book(&dir, &book)?;
        progress.phase.store(1, Ordering::Release);
        let mut mark = Instant::now();
        let mut timed = from;
        while sand.frames() + 1 < self.frames {
            // (Held: the card is the editor's until it lets go. The take stays locked meanwhile, and
            // the wait isn't counted as making time.)
            if progress.hold.load(Ordering::Acquire) {
                let held = Instant::now();
                while progress.hold.load(Ordering::Acquire) && !stop.load(Ordering::Acquire) {
                    lock.keep_fresh();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                mark += held.elapsed();
            }
            if stop.load(Ordering::Acquire) {
                break;
            }
            self.setup.play_frame(&mut sand);
            writer.push(&sand)?;
            if progress.paced.load(Ordering::Acquire) {
                sand.wait();
            }
            lock.keep_fresh();
            let frame = sand.frames();
            progress.at.store(frame, Ordering::Relaxed);
            if frame.is_multiple_of(60) {
                // (The take's head has every frame before this one whole.)
                if frame.is_multiple_of(POINT_EVERY) && !book.points.contains(&frame) {
                    book.points.push(frame);
                }
                let grains = sand.count();
                book.frames = frame;
                book.grains = grains;
                progress.drops.store(grains, Ordering::Relaxed);
                book.seconds_making += mark.elapsed().as_secs_f64();
                book.frames_made += frame - timed;
                (mark, timed) = (Instant::now(), frame);
                write_book(&dir, &book)?;
            }
        }
        if sand.frames() + 1 >= self.frames {
            let info = writer.finish()?;
            book.frames = info.frames;
            book.grains = sand.count();
            progress.bytes.store(info.bytes, Ordering::Relaxed);
        }
        book.seconds_making += mark.elapsed().as_secs_f64();
        book.frames_made += sand.frames().saturating_sub(timed);
        book.last_used = now();
        write_book(&dir, &book)?;
        progress.phase.store(2, Ordering::Release);
        Ok(book)
    }
}
