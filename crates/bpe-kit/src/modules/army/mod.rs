//! An Army scene's cards (Army mode part B): the **Battle** card on the scene's settings and the
//! **Squad** card on each Squad. Plain settings: the battle itself is `bpe-army`'s, worked out
//! from them by [`crate::things::army::setup_of`]. None of them can be keyed, followed or varied:
//! a key on a squad would be a scripted order, and squads act on their own.

use bpe_core::{Choice, ModuleKind, Registry, SettingDef, Settings, SlotId};

use crate::things::army::SQUAD;

pub const BATTLE: &str = "army.battle";
pub const SQUAD_CARD: &str = "army.squad";

pub const CARDS: [&str; 2] = [BATTLE, SQUAD_CARD];

/// Which side a squad fights for. Its colours are fixed in this build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum ArmySide {
    #[default]
    Blue,
    Red,
}

impl ArmySide {
    pub fn to_engine(self) -> bpe_army::Side {
        match self {
            ArmySide::Blue => bpe_army::Side::Blue,
            ArmySide::Red => bpe_army::Side::Red,
        }
    }

    pub fn from_engine(side: bpe_army::Side) -> Self {
        match side {
            bpe_army::Side::Blue => ArmySide::Blue,
            bpe_army::Side::Red => ArmySide::Red,
        }
    }
}

/// What a squad's fighters are. Each kind has one fixed habit in this build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum ArmyKind {
    #[default]
    Spearmen,
    Archers,
    Riders,
}

impl ArmyKind {
    pub fn to_engine(self) -> bpe_army::Kind {
        match self {
            ArmyKind::Spearmen => bpe_army::Kind::Spearmen,
            ArmyKind::Archers => bpe_army::Kind::Archers,
            ArmyKind::Riders => bpe_army::Kind::Riders,
        }
    }

    pub fn from_engine(kind: bpe_army::Kind) -> Self {
        match kind {
            bpe_army::Kind::Spearmen => ArmyKind::Spearmen,
            bpe_army::Kind::Archers => ArmyKind::Archers,
            bpe_army::Kind::Riders => ArmyKind::Riders,
        }
    }

    /// Where a squad of this kind starts its Keeps ranks dial, in percent: its kind's own order.
    pub fn keeps_ranks(self) -> f32 {
        (self.to_engine().values().order * 100.0).round()
    }
}

/// The Battle card: what the whole battle reads besides the squads.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct BattleCard {
    /// Every number gives its own battle. The same setup and Luck always give the same battle.
    #[setting(label = "Luck", range(1, 999999), simple, group = "Battle")]
    pub luck: u32,
    /// Off, squads fight to the last. On, a squad down to about a third runs off the field and
    /// doesn't come back (a squad of one never runs).
    #[setting(label = "Squads can run away", simple, group = "Battle")]
    pub can_run_away: bool,
    /// How big the field is, in screens of the video: 1 is one screen, 4 is four screens across and
    /// four down, room for much bigger battles. The stage zooms out to show the whole field.
    #[setting(label = "Field size", range(1, 10), unit = "screens", simple, group = "Battle")]
    pub field_size: f32,
}

impl Default for BattleCard {
    fn default() -> Self {
        Self { luck: 1, can_run_away: false, field_size: 1.0 }
    }
}

/// The Squad card: a squad's side, kind and size. Where it stands is its placement.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SquadCard {
    /// Which side it fights for.
    #[setting(label = "Side", simple, group = "Squad")]
    pub side: ArmySide,
    /// What its fighters are: spearmen walk at the nearest enemy, archers shoot from afar and back
    /// away from what comes close, riders go round and charge.
    #[setting(label = "Kind", simple, group = "Squad")]
    pub kind: ArmyKind,
    /// How many fighters across.
    #[setting(label = "Wide", range(1, 100), simple, group = "Squad")]
    pub wide: u32,
    /// How many ranks.
    #[setting(label = "Deep", range(1, 50), simple, group = "Squad")]
    pub deep: u32,
    /// How tightly its fighters keep their ranks. Near 100 % they hold their places, turn and step
    /// as one block and wait behind a friend; near 0 % each fights for itself, strays from its
    /// place, circles and goes round. Each kind starts at its own (spearmen 90 %, archers 45 %,
    /// riders 60 %), and changing Kind moves it to the new kind's unless it was changed by hand.
    #[setting(label = "Keeps ranks", range(0, 100), unit = "%", simple, group = "Squad")]
    pub keeps_ranks: f32,
}

impl Default for SquadCard {
    fn default() -> Self {
        Self { side: ArmySide::Blue, kind: ArmyKind::Spearmen, wide: 1, deep: 1, keeps_ranks: 90.0 }
    }
}

pub struct ArmyCard {
    id: &'static str,
    name: &'static str,
    help: &'static str,
    slot: SlotId,
    defs: fn() -> &'static [SettingDef],
    fits: &'static [&'static str],
}

impl ModuleKind for ArmyCard {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn help(&self) -> &'static str {
        self.help
    }
    fn slot(&self) -> SlotId {
        self.slot
    }
    fn settings(&self) -> &'static [SettingDef] {
        (self.defs)()
    }
    fn fits(&self, thing_kind: &str) -> bool {
        self.fits.contains(&thing_kind)
    }
}

/// Every Army card kind.
fn cards() -> [ArmyCard; 2] {
    [
        ArmyCard {
            id: BATTLE,
            name: "Battle",
            help: "The whole battle: its Luck, and whether squads can run away.",
            slot: SlotId::Battle,
            defs: BattleCard::defs,
            fits: &["scene"],
        },
        ArmyCard {
            id: SQUAD_CARD,
            name: "Squad",
            help: "The squad's side, its kind of fighters, how many across and how many ranks, and how tightly \
                   they keep their ranks.",
            slot: SlotId::Squad,
            defs: SquadCard::defs,
            fits: &[SQUAD],
        },
    ]
}

pub fn register(reg: &mut Registry) {
    for c in cards() {
        reg.add_module(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_is_registered_and_is_an_army_scenes() {
        let reg = crate::registry();
        for id in CARDS {
            let kind = reg.module(id).unwrap_or_else(|| panic!("{id} is not registered"));
            assert!(kind.slot().in_sim(bpe_core::SimKind::Army), "{id}");
            assert!(!kind.fits("balls") && !kind.fits(crate::things::water::POUR), "{id}");
        }
        assert!(reg.module(BATTLE).unwrap().fits("scene"));
        assert!(reg.module(SQUAD_CARD).unwrap().fits(SQUAD));
    }

    #[test]
    fn the_cards_never_key_follow_or_vary() {
        let reg = crate::registry();
        for id in CARDS {
            let kind = reg.module(id).unwrap();
            for d in kind.settings() {
                assert!(!d.flags.keyframe && !d.flags.pulse, "{id} {}", d.key);
                assert!(kind.vary(d.key).is_none(), "{id} {}", d.key);
            }
        }
        let range = |key: &str| SquadCard::defs().iter().find(|d| d.key == key).and_then(|d| d.range);
        assert_eq!(range("wide"), Some((1.0, bpe_army::MAX_WIDE as f64)));
        assert_eq!(range("deep"), Some((1.0, bpe_army::MAX_DEEP as f64)));
        assert_eq!(range("keeps_ranks"), Some((0.0, 100.0)));
        // An old squad, saved without the dial, opens at spearmen's, the card's own default.
        assert_eq!(SquadCard::default().keeps_ranks, ArmyKind::Spearmen.keeps_ranks());
        assert_eq!(BattleCard::default(), BattleCard { luck: 1, can_run_away: false, field_size: 1.0 });
        // Field size runs over the field's whole range, one screen to ten.
        let size = BattleCard::defs().iter().find(|d| d.key == "field_size").and_then(|d| d.range);
        let screens = crate::things::army::field::SCREENS;
        assert_eq!(size, Some((f64::from(screens.0), f64::from(screens.1))));
    }

    #[test]
    fn the_cards_name_the_engines_sides_and_kinds() {
        for side in bpe_army::Side::ALL {
            assert_eq!(ArmySide::from_engine(side).to_engine(), side);
        }
        for kind in bpe_army::Kind::ALL {
            assert_eq!(ArmyKind::from_engine(kind).to_engine(), kind);
        }
        let starts = [ArmyKind::Spearmen, ArmyKind::Archers, ArmyKind::Riders].map(ArmyKind::keeps_ranks);
        assert_eq!(starts, [90.0, 45.0, 60.0]);
    }
}
