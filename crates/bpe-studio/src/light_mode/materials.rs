//! The material list (plan decision 28): every material a Piece can be made of, in the spec's families, each with
//! a picture the light engine draws and its facts in words worked out from its index curve ("Bends 1.517 · Splits
//! colour a little · Light slows to 65%"). Picking one sets the Piece's Material card.

use bpe_core::{Choice, SlotId, Value};
use bpe_kit::modules::light_table::{GlassColour, LightMaterial, MaterialCard};
use bpe_kit::things::light_table::PIECE;
use bpe_kit::things::light_table::palette::{Ready, Shelf, Shown};
use bpe_kit::things::light_table::setup::glass_of;
use bpe_light::optics::{C_LINE, D_LINE, F_LINE, glass_curve};

/// The families the list is cut into, in its order.
pub const FAMILIES: [&str; 6] = [
    "Liquids and ice",
    "Glass and crystal",
    "Coloured and frosted",
    "Mirrors and metal",
    "Where light lands",
    "Coatings and gratings",
];

/// One material in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    /// Its family, an index into [`FAMILIES`].
    pub family: usize,
    /// The Material card's Made of, Colour and Frost it sets.
    pub kind: LightMaterial,
    pub colour: GlassColour,
    pub frost: f32,
    /// Comes with a later part: shown greyed, can't be picked.
    pub later: bool,
}

const fn entry(id: &'static str, name: &'static str, family: usize, kind: LightMaterial) -> Entry {
    Entry { id, name, family, kind, colour: GlassColour::Clear, frost: 0.0, later: false }
}

const fn coloured(id: &'static str, name: &'static str, colour: GlassColour) -> Entry {
    Entry { id, name, family: 2, kind: LightMaterial::CrownGlass, colour, frost: 0.0, later: false }
}

const fn later(id: &'static str, name: &'static str) -> Entry {
    Entry { id, name, family: 5, kind: LightMaterial::CrownGlass, colour: GlassColour::Clear, frost: 0.0, later: true }
}

/// How frosted the Frosted glass entry is.
pub const FROSTED: f32 = 0.5;

/// Every material, family by family.
pub const ALL: [Entry; 27] = [
    entry("water", "Water", 0, LightMaterial::Water),
    entry("crown_glass", "Crown glass", 1, LightMaterial::CrownGlass),
    entry("flint_glass", "Flint glass", 1, LightMaterial::FlintGlass),
    entry("fused_quartz", "Fused quartz", 1, LightMaterial::FusedQuartz),
    entry("acrylic", "Acrylic", 1, LightMaterial::Acrylic),
    entry("diamond", "Diamond", 1, LightMaterial::Diamond),
    entry("custom_glass", "Custom glass", 1, LightMaterial::CustomGlass),
    entry("air", "Air (a hole)", 1, LightMaterial::Air),
    coloured("red_glass", "Red glass", GlassColour::Red),
    coloured("amber_glass", "Amber glass", GlassColour::Amber),
    coloured("yellow_glass", "Yellow glass", GlassColour::Yellow),
    coloured("green_glass", "Green glass", GlassColour::Green),
    coloured("cyan_glass", "Cyan glass", GlassColour::Cyan),
    coloured("blue_glass", "Blue glass", GlassColour::Blue),
    coloured("violet_glass", "Violet glass", GlassColour::Violet),
    coloured("magenta_glass", "Magenta glass", GlassColour::Magenta),
    Entry { frost: FROSTED, ..entry("frosted_glass", "Frosted glass", 2, LightMaterial::CrownGlass) },
    entry("silver", "Silver mirror", 3, LightMaterial::Silver),
    entry("aluminium", "Aluminium", 3, LightMaterial::Aluminium),
    entry("gold", "Gold", 3, LightMaterial::Gold),
    entry("half_mirror", "Half mirror", 3, LightMaterial::HalfMirror),
    entry("white", "White card", 4, LightMaterial::White),
    entry("black", "Black velvet", 4, LightMaterial::Black),
    later("thin_film", "Soap film"),
    later("coated", "Anti-glare coating"),
    later("dichroic", "Dichroic glass"),
    later("grating", "Grating"),
];

/// The entry called `id`.
pub fn find(id: &str) -> Option<&'static Entry> {
    ALL.iter().find(|e| e.id == id)
}

/// The entry a Material card is now, if one matches (Custom glass whatever its numbers; a coloured glass of any glass
/// kind shows as its colour; anything frosted as Frosted glass).
pub fn entry_of(card: &MaterialCard) -> Option<&'static Entry> {
    let glassy = card.kind.glassy();
    if glassy && card.colour != GlassColour::Clear {
        return ALL.iter().find(|e| e.family == 2 && e.colour == card.colour);
    }
    if glassy && card.frost > 0.0 {
        return find("frosted_glass");
    }
    ALL.iter().find(|e| !e.later && e.kind == card.kind && e.colour == GlassColour::Clear && e.frost == 0.0)
}

/// The Material card's settings picking `entry` sets.
pub fn sets(entry: &Entry) -> Vec<(SlotId, &'static str, Value)> {
    vec![
        (SlotId::Material, "kind", Value::Choice(entry.kind.name().into())),
        (SlotId::Material, "colour", Value::Choice(entry.colour.name().into())),
        (SlotId::Material, "frost", Value::Number(f64::from(entry.frost))),
    ]
}

/// A ball of `entry` in a beam, for its picture.
pub fn ready_of(entry: &Entry) -> Ready {
    let mut sets =
        vec![(SlotId::Form, "form", Value::Choice("ball".into())), (SlotId::Form, "size", Value::Number(300.0))];
    sets.extend(self::sets(entry));
    Ready {
        id: entry.id,
        name: entry.name,
        shelf: Shelf::Glass,
        later: None,
        kind: PIECE,
        sets,
        shown: Shown::Beam { width: 90.0, angle: 0.0, turn: 0.0 },
    }
}

/// How much a glass with this Abbe number splits white light into colours.
fn splits(abbe: f64) -> &'static str {
    match abbe {
        a if a >= 70.0 => "Splits colour hardly at all",
        a if a >= 50.0 => "Splits colour a little",
        a if a >= 35.0 => "Splits colour clearly",
        _ => "Splits colour a lot",
    }
}

/// The entry's facts in words. `card` gives Custom glass its numbers.
pub fn facts(entry: &Entry, card: &MaterialCard) -> String {
    let mut sample = MaterialCard { kind: entry.kind, ..card.clone() };
    if entry.kind != LightMaterial::CustomGlass {
        sample = MaterialCard { kind: entry.kind, ..MaterialCard::default() };
    }
    if let Some(glass) = glass_of(&sample) {
        if entry.kind == LightMaterial::Air {
            return "Doesn't bend light: a hole in the glass around it".into();
        }
        let curve = glass_curve(glass);
        let nd = curve.raw(D_LINE);
        let spread = curve.raw(F_LINE) - curve.raw(C_LINE);
        let abbe = if spread > 0.0 { (nd - 1.0) / spread } else { f64::INFINITY };
        let slows = 100.0 / curve.group_index(550.0, 1.0);
        let mut words = format!("Bends {nd:.3} · {} · Light slows to {slows:.0}%", splits(abbe));
        if entry.colour != GlassColour::Clear {
            words = format!("Lets its colour through · {words}");
        } else if entry.frost > 0.0 {
            words = format!("Spreads the light it lets through · {words}");
        }
        return words;
    }
    match entry.kind {
        LightMaterial::Silver => "Reflects nearly all light, every colour".into(),
        LightMaterial::Aluminium => "Reflects most light, a touch cooler than silver".into(),
        LightMaterial::Gold => "Reflects reds and yellows, soaks up blue".into(),
        LightMaterial::HalfMirror => "Reflects part of the light, lets the rest through".into(),
        LightMaterial::White => "Light lands on it and glows back every way".into(),
        LightMaterial::Black => "Soaks up all light that lands on it".into(),
        _ if entry.later => "Coming in part 8".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_facts_come_from_the_index_curve() {
        let card = MaterialCard::default();
        let crown = facts(find("crown_glass").unwrap(), &card);
        assert!(crown.starts_with("Bends 1.517 · Splits colour a little · Light slows to 6"), "{crown}");
        let flint = facts(find("flint_glass").unwrap(), &card);
        assert!(flint.contains("Bends 1.785") && flint.contains("a lot"), "{flint}");
        let diamond = facts(find("diamond").unwrap(), &card);
        assert!(diamond.contains("Bends 2.4"), "{diamond}");
        let custom = MaterialCard { index: 1.9, abbe: 20.0, ..card.clone() };
        assert!(facts(find("custom_glass").unwrap(), &custom).contains("Bends 1.900 · Splits colour a lot"));
        assert!(facts(find("gold").unwrap(), &card).contains("soaks up blue"));
    }

    #[test]
    fn a_card_shows_as_its_entry() {
        let card = MaterialCard::default();
        assert_eq!(entry_of(&card).map(|e| e.id), Some("crown_glass"));
        let red = MaterialCard { kind: LightMaterial::Acrylic, colour: GlassColour::Red, ..card.clone() };
        assert_eq!(entry_of(&red).map(|e| e.id), Some("red_glass"));
        let frosted = MaterialCard { frost: 0.2, ..card.clone() };
        assert_eq!(entry_of(&frosted).map(|e| e.id), Some("frosted_glass"));
        let gold = MaterialCard { kind: LightMaterial::Gold, ..card };
        assert_eq!(entry_of(&gold).map(|e| e.id), Some("gold"));
        let ids: std::collections::HashSet<&str> = ALL.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), ALL.len(), "every id once");
    }
}
