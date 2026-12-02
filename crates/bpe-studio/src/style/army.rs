//! An Army scene's stage aids: the ghost of a squad being laid out, the squads' words, the selected
//! squad's outline. They are in the scene's own colours (`bpe_kit::things::army::look`), so they
//! match the picture under them (the design system's one exception: "the video owns colour").

use bpe_army::Side;
use bpe_kit::things::army::look::{self, Rgba};
use eframe::egui::Color32;

fn colour(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]) // scene colour
}

/// The ground, where the picture can't be drawn (no graphics card).
pub fn ground() -> Color32 {
    colour(look::GROUND)
}

/// A side's fighters' colour.
pub fn main(side: Side) -> Color32 {
    colour(look::side_look(side).main)
}

/// A side's light colour: its words on their dark pills.
pub fn lite(side: Side) -> Color32 {
    colour(look::side_look(side).lite)
}

/// The selected squad's dashed outline: dark, on the white ground.
pub const SELECTED: Color32 = Color32::from_rgb(0x22, 0x25, 0x2b); // scene colour

/// Behind the squads' words and the winner: the sketch's dark pill.
pub const PILL: Color32 = Color32::from_rgba_premultiplied(12, 13, 18, 214); // scene colour

/// The winner's words.
pub const WORDS: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // scene colour
