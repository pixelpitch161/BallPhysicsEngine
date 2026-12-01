//! Restart copies of a water body by the frame they are at (Water mode part 2b's, shared since part
//! 10 by the editor's draft and Video mode's water clips): going back plays on from the newest copy
//! at or before the frame asked for, and a copy repeats exactly, so going back never changes the
//! water.

/// The restart copies, oldest first, by the frame they are at, each with about how much room it
/// takes.
pub struct Copies<T> {
    list: Vec<(u32, u64, T)>,
}

impl<T> Default for Copies<T> {
    fn default() -> Self {
        Copies { list: Vec::new() }
    }
}

impl<T> Copies<T> {
    /// Whether a copy at `frame` is kept.
    pub fn has(&self, frame: u32) -> bool {
        self.list.iter().any(|c| c.0 == frame)
    }

    /// Keeps `copy`, at `frame`, taking about `size` bytes.
    pub fn keep(&mut self, frame: u32, size: u64, copy: T) {
        let at = self.list.partition_point(|c| c.0 < frame);
        self.list.insert(at, (frame, size, copy));
    }

    /// Lets every copy after `frame` go.
    pub fn drop_after(&mut self, frame: u32) {
        self.list.retain(|c| c.0 <= frame);
    }

    /// The newest copy at or before `frame`, and the frame it is at.
    pub fn newest_at_or_before(&self, frame: u32) -> Option<&T> {
        self.newest_with_frame(frame).map(|c| c.1)
    }

    /// The newest copy at or before `frame`, with the frame it is at.
    pub fn newest_with_frame(&self, frame: u32) -> Option<(u32, &T)> {
        self.list.iter().rev().find(|c| c.0 <= frame).map(|c| (c.0, &c.2))
    }

    /// While the copies take more than `most`, lets every other one go, keeping the first (the
    /// start) and the newest.
    pub fn prune(&mut self, most: u64) {
        while self.list.len() > 2 && self.bytes() > most {
            let last = self.list.len() - 1;
            let mut i = 0;
            self.list.retain(|_| {
                let keep = i == 0 || i == last || i % 2 == 0;
                i += 1;
                keep
            });
        }
    }

    /// About how much room the copies take.
    pub fn bytes(&self) -> u64 {
        self.list.iter().map(|c| c.1).sum()
    }

    /// The frames copies are kept at, oldest first.
    pub fn frames(&self) -> Vec<u32> {
        self.list.iter().map(|c| c.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_kept_within_their_memory() {
        let mut copies = Copies::default();
        let mib = 1u64 << 20;
        let most = 1u64 << 30;
        for k in 0..10 {
            copies.keep(k * 120, 200 * mib, ());
            copies.prune(most);
        }
        let kept = copies.frames();
        assert_eq!(kept.first(), Some(&0), "the start is always kept");
        assert_eq!(kept.last(), Some(&(9 * 120)), "and the newest");
        assert!(copies.bytes() <= most, "{kept:?}");
        assert!(kept.len() >= 3, "{kept:?}");
        copies.drop_after(5 * 120);
        assert!(copies.frames().iter().all(|f| *f <= 5 * 120));
        assert_eq!(
            copies.newest_with_frame(5 * 120 - 1).map(|c| c.0),
            copies.frames().iter().rev().copied().find(|f| *f < 600)
        );
        assert!(copies.newest_at_or_before(5 * 120 - 1).is_some());
        assert!(copies.has(0));
    }
}
