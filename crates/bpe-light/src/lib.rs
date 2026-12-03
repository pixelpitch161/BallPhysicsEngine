//! Light mode's engine (`docs/notes/light.md`, spec `docs/superpowers/specs/2026-11-26-light-mode-design.md`).
//!
//! A frozen description of a light table ([`LightScene`]) becomes a picture of the light on the graphics card
//! ([`LightEngine`]): paths of real wavelengths leave the lights, bend, split and bounce by the rules of optics, and
//! the light they show through the haze and on scattering surfaces is added up in whole numbers, so a frame is the
//! same every time it is drawn. [`reference`] is a slow exact tracer on the processor that the tests compare the card
//! with. Nothing here knows about Light things, cards or the editor (part 2).

pub mod engine;
pub mod geom;
pub mod measure;
pub mod optics;
pub mod pack;
pub mod path;
pub mod quality;
pub mod reference;
pub mod scene;
#[cfg(feature = "test-scenes")]
pub mod scenes;

pub use path::{EventKind, ProbeEvent, ProbeRay};

pub use engine::{Draw, DrawStats, FrameDesc, LightEngine, MomentMode, PICTURE_ALIGN};
pub use quality::Quality;
pub use scene::{
    EngineSettings, Filter, Finish, Glass, Haze, Light, LightKind, LightScene, Material, Metal, Motion, Outline, Piece,
    Pose, Seg, Spectrum, Table, Tint, View, Wall,
};
