//! Water mode's own engine (`docs/notes/water.md`).
//!
//! The all-drops engine ([`Water`], [`drops`]: every drop feels its neighbours directly, and deep
//! water is held up by a pressure solved on a grid, the grid core of parts 2a and 2a-2 kept only for
//! that); where drops are born ([`drop`]); the solid field the physics reads ([`solid`]) and the
//! parts that move in it ([`parts`], part 5); the plain drawing on the card, straight from the
//! drops' buffers ([`draw`]); and measurements for tests ([`probe`]). Nothing here knows about
//! scenes, cards or the editor: a later part turns a Water scene into a [`SolidField`], pours,
//! [`Feel`]s and a [`draw::PlainLook`].

pub mod copies;
pub mod draw;
pub mod drop;
pub mod drops;
pub mod follow;
pub mod lumps;
pub mod parts;
pub mod probe;
#[cfg(feature = "test-scenes")]
pub mod scenes;
pub mod solid;
pub mod take;

pub use drop::{AIR, Drop, Pour, Poured, STOPS, WATER, fill, fill_stacked, mix_word};
pub use drops::numbers::{Feel, MixWhen, Numbers};
pub use drops::{
    Drain, DropBuffers, Force, MOST_DRAINS, MOST_DROPS, MOST_FORCES, Push, TOO_BIG_FOR_CARD, Water, WaterGpu,
    WaterState, too_big,
};
pub use lumps::{LumpKind, Lumps, Throw, Timed};
pub use parts::{
    Caught, Cup, DrivenSettings, DrivenState, Joint, MOST_MOVERS, Mover, MoverShape, Movers, Pose, Tip, tipping_pin,
};
pub use solid::{DEFAULT_WETTING, Layout, Part, Solid, SolidField};
