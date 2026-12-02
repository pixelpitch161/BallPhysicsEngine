//! How long the water draft's frames take on this card (Water fixes R1): the draft thread times
//! each frame it plays and keeps its slowest second, which Auto draft detail reads before a play
//! (`auto`). A new body starts a new pace.

/// The first frames of a body that are not timed (the card warming up to its programs).
pub const WARM: u32 = 10;

/// Frames in a timed second.
pub const SECOND: u32 = 60;

/// One frame of the video, in milliseconds.
pub const FRAME_MS: f32 = 1000.0 / 60.0;

/// How long a body's frames took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DraftPace {
    /// Pixels a cell of the body timed.
    pub cell: f32,
    /// Whole seconds (of [`SECOND`] frames) timed.
    pub seconds: u32,
    /// The slowest second's mean milliseconds a frame, with its mean liquid drops and steps a frame.
    pub worst_ms: f32,
    pub drops: u32,
    pub steps: f32,
    /// The frames seen so far (the warm ones too), and the open second's sums.
    frames: u32,
    open: u32,
    sum_ms: f64,
    sum_drops: f64,
    sum_steps: f64,
}

impl DraftPace {
    /// A pace for a body at `cell` pixels a cell, nothing timed yet.
    pub fn new(cell: f32) -> DraftPace {
        DraftPace { cell, ..DraftPace::default() }
    }

    /// One frame took `ms` milliseconds with `drops` liquid drops in `steps` steps.
    pub fn record(&mut self, ms: f32, drops: u32, steps: u32) {
        self.frames += 1;
        if self.frames <= WARM || !ms.is_finite() {
            return;
        }
        self.open += 1;
        self.sum_ms += f64::from(ms);
        self.sum_drops += f64::from(drops);
        self.sum_steps += f64::from(steps);
        if self.open < SECOND {
            return;
        }
        let n = f64::from(self.open);
        let mean = (self.sum_ms / n) as f32;
        if self.seconds == 0 || mean > self.worst_ms {
            self.worst_ms = mean;
            self.drops = (self.sum_drops / n).round() as u32;
            self.steps = (self.sum_steps / n) as f32;
        }
        self.seconds += 1;
        (self.open, self.sum_ms, self.sum_drops, self.sum_steps) = (0, 0.0, 0.0, 0.0);
    }

    /// A pace of `seconds` whole seconds whose slowest took `worst_ms` a frame with `drops` drops in
    /// `steps` steps (tests).
    #[cfg(test)]
    pub fn timed_at(cell: f32, seconds: u32, worst_ms: f32, drops: u32, steps: f32) -> DraftPace {
        DraftPace { cell, seconds, worst_ms, drops, steps, ..DraftPace::default() }
    }

    /// The pace once a whole second is timed.
    pub fn timed(&self) -> Option<DraftPace> {
        (self.seconds > 0).then_some(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slowest_second_is_kept() {
        let mut pace = DraftPace::new(6.0);
        for _ in 0..WARM {
            pace.record(99.0, 1, 1);
        }
        assert_eq!(pace.timed(), None, "the warm frames aren't timed");
        for _ in 0..SECOND {
            pace.record(5.0, 1000, 8);
        }
        let one = pace.timed().expect("a second timed");
        assert_eq!((one.seconds, one.worst_ms, one.drops, one.steps), (1, 5.0, 1000, 8.0));
        for _ in 0..SECOND {
            pace.record(12.0, 3000, 16);
        }
        for _ in 0..SECOND - 1 {
            pace.record(50.0, 9000, 32);
        }
        let two = pace.timed().unwrap();
        assert_eq!((two.seconds, two.worst_ms, two.drops, two.steps), (2, 12.0, 3000, 16.0), "59 frames are no second");
        assert_eq!(two.cell, 6.0);
        pace.record(50.0, 9000, 32);
        assert_eq!(pace.timed().unwrap().worst_ms, 50.0);
    }
}
