//! A word in glass (plan decision 22): the word laid out by the text engine (so its kerning and spacing are the Text
//! thing's), one Piece a letter, each a Letter shape placed where the layout puts it. The pieces go in a new Folder
//! named after the word. Not kept live: once made, each letter is a piece of its own.

use std::collections::BTreeMap;

use bpe_core::scene_fonts::SceneFont;
use bpe_core::{EditError, Registry, Scene, SlotId, ThingId, Value};
use glam::Vec2;

use super::PIECE;

/// The most letters one word makes (a longer text is cut short).
pub const MOST_LETTERS: usize = 40;

/// Where each letter of `text` in `font`, `size` px tall for a capital, sits: its character and the middle of its
/// outline, in screen pixels from the word's middle. Spaces and characters that draw nothing take their room and make
/// no letter.
pub fn letters(text: &str, font: &str, size: f32, fonts: &BTreeMap<String, SceneFont>) -> Vec<(char, Vec2)> {
    let found = crate::text::find(fonts, font, 400.0);
    let spec = crate::text::LayoutSpec {
        words: text.trim(),
        size: size.max(1.0),
        weight: 400.0,
        slant: 0.0,
        letter_spacing: 0.0,
        line_spacing: 1.0,
        align: crate::text::Align::Centre,
        wrap: 0.0,
        case: crate::text::Case::AsTyped,
    };
    let laid = crate::text::layout(found.font(), &spec);
    laid.letters
        .iter()
        .filter(|l| !l.ch.is_whitespace() && l.contours.iter().any(|c| c.len() >= 3))
        .take(MOST_LETTERS)
        .map(|l| (l.ch, (l.min + l.max) / 2.0))
        .collect()
}

/// Makes `text` in glass at `at` (screen pixels): a Folder named after the word holding one Piece a letter, each with
/// `sets` on its cards besides its Letter shape (its material). Returns the folder, or `None` when the word has no
/// letter to draw.
pub fn make_word(
    scene: &mut Scene,
    reg: &Registry,
    text: &str,
    font: &str,
    size: f32,
    at: Vec2,
    sets: &[(SlotId, &'static str, Value)],
) -> Result<Option<ThingId>, EditError> {
    let placed = letters(text, font, size, &scene.fonts);
    if placed.is_empty() {
        return Ok(None);
    }
    let folder = crate::add_thing(scene, reg, "folder", ThingId::ROOT)?;
    if let Some(thing) = scene.things.get_mut(&folder) {
        thing.name = text.trim().into();
    }
    for (ch, middle) in placed {
        let id = crate::add_thing(scene, reg, PIECE, folder)?;
        let Some(thing) = scene.things.get_mut(&id) else { continue };
        thing.name = ch.to_string();
        thing.transform.position = at + middle;
        if let Some(card) = thing.slots.get_mut(&SlotId::Form) {
            card.params.set("form", Value::Choice("letter".into()));
            card.params.set("letter", Value::Text(ch.to_string()));
            card.params.set("font", Value::Text(font.into()));
            card.params.set("size", Value::Number(f64::from(size)));
        }
        for (slot, key, value) in sets {
            if let Some(card) = thing.slots.get_mut(slot) {
                card.params.set(key, value.clone());
            }
        }
    }
    Ok(Some(folder))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::light_table::{LightSetup, empty_light_scene};

    #[test]
    fn a_word_is_a_folder_of_letters_in_order() {
        let reg = crate::registry();
        let mut scene = empty_light_scene(&reg, "");
        let font = crate::text::DEFAULT_FONT;
        let sets = [(SlotId::Material, "kind", Value::Choice("diamond".into()))];
        let folder =
            make_word(&mut scene, &reg, "Hi there", font, 200.0, Vec2::new(0.0, 100.0), &sets).unwrap().unwrap();
        assert_eq!(scene.things[&folder].name, "Hi there");
        let kids: Vec<ThingId> =
            scene.order.iter().copied().filter(|id| scene.things[id].parent == Some(folder)).collect();
        let names: Vec<&str> = kids.iter().map(|id| scene.things[id].name.as_str()).collect();
        assert_eq!(names, ["H", "i", "t", "h", "e", "r", "e"], "the space makes no letter");
        let xs: Vec<f32> = kids.iter().map(|id| scene.things[id].transform.position.x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "left to right: {xs:?}");
        assert!((xs[0] + xs[xs.len() - 1]).abs() < 200.0, "about centred on the click: {xs:?}");
        let resolved = bpe_core::resolve(&scene, &reg);
        let setup = LightSetup::of(&scene, &resolved).unwrap();
        assert_eq!(setup.pieces, kids, "every letter reaches the engine");
        assert!(
            setup
                .scene
                .pieces
                .iter()
                .all(|p| matches!(p.material, bpe_light::Material::Glass { kind: bpe_light::Glass::Diamond, .. }))
        );
        assert_eq!(make_word(&mut scene, &reg, "   ", font, 200.0, Vec2::ZERO, &sets).unwrap(), None);
    }
}
