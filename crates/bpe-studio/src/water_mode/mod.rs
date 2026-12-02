//! Water mode in the editor (Water mode part 1): the New scene chooser, and a Water scene's own
//! stage in place of the ball preview; the water's draft playing there (part 2b); Make final, the
//! Final view and the Final lane (part 8).

pub mod auto;
pub mod auto_ui;
pub mod camera_tool;
pub mod carve_shapes;
pub mod carve_tool;
pub mod chooser;
pub mod course_view;
pub mod draft;
pub mod final_job;
pub mod final_ui;
pub mod final_view;
pub mod follow;
pub mod graded;
pub mod held;
pub mod lamp_handles;
pub mod pace;
pub mod pen_tool;
pub mod picture;
pub mod piece_tool;
pub mod place_handles;
pub mod rail;
pub mod solid_edit;
pub mod stage;

pub use chooser::{Chooser, ChooserOutcome, NewScene};
pub use stage::{WaterStage, stage};

#[cfg(test)]
mod camera_tests;
#[cfg(test)]
mod carve_tests;
#[cfg(test)]
mod lamp_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod solid_tests;
#[cfg(test)]
mod tests;
