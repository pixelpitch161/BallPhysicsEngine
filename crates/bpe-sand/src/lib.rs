//! Sand mode's own engine (`docs/notes/sand.md`, design
//! `docs/superpowers/specs/2026-12-02-sand-mode-design.md`).
//!
//! Every grain is a hard stone on the graphics card, from 1 px sand to rocks a tenth of the screen
//! wide: a port of the Sand Feel sketch's engine (`dem.js`), soft-sphere contacts with a sideways
//! spring that holds until it slips, rolling resistance and bounce, clumps of circles for grains
//! with corners ([`shape`]), and sleeping for buried grains. Grains keep their place in the buffers
//! (a grain's serial is its index); each step every grain gathers the forces of its own contacts in
//! a fixed order, so a run repeats to the bit on the same card. Walls come from `bpe-water`'s
//! [`SolidField`](bpe_water::SolidField).
//!
//! [`kind`] and [`shape`] are the kinds of sand and their grains' shapes, [`numbers`] the engine's
//! numbers, [`grain`] a grain as born and read back, [`pour`] spouts and fills, [`take`] a final's
//! moments on disk, [`draw`] the grains drawn as small lit stones.

pub mod body;
pub mod draw;
pub mod grain;
pub mod kind;
pub mod numbers;
pub mod pour;
pub mod probe;
#[cfg(feature = "test-scenes")]
pub mod scenes;
pub mod shape;
pub mod take;

pub use body::{GrainBuffers, Report, Sand, SandGpu, SandState};
pub use draw::{KindLook, Palette, SandDraw, SandDrawGpu, SandLook};
pub use grain::{Grain, GrainOut};
pub use kind::{Preset, SandKind, SketchFeel};
pub use pour::{Fill, Spout};
pub use shape::{Circle, Shape, Shapes};
