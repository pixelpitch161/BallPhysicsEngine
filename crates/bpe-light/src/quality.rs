//! Quality levels: how many samples and slices a frame gets (set from part 1's measurements on the RX 9070 XT,
//! `docs/notes/light.md`).

/// The four quality levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Draft,
    Good,
    Best,
    Final,
}

impl Quality {
    /// Samples of every light a frame.
    pub fn samples(self) -> u32 {
        match self {
            Quality::Draft => 4,
            Quality::Good => 16,
            Quality::Best => 64,
            Quality::Final => 256,
        }
    }

    /// Lone paths sent on where a strip is scattered.
    pub fn scatter_samples(self) -> u32 {
        match self {
            Quality::Draft => 2,
            Quality::Good => 4,
            Quality::Best => 8,
            Quality::Final => 16,
        }
    }
}
