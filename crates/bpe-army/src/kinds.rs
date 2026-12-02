//! The two sides and the three kinds of fighter, with each kind's fixed numbers.

/// One of the two sides of a battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Blue,
    Red,
}

impl Side {
    /// Both sides, Blue first.
    pub const ALL: [Side; 2] = [Side::Blue, Side::Red];

    /// The side's name as the editor shows it.
    pub fn name(self) -> &'static str {
        match self {
            Side::Blue => "Blue",
            Side::Red => "Red",
        }
    }

    /// The side it fights.
    pub fn other(self) -> Side {
        match self {
            Side::Blue => Side::Red,
            Side::Red => Side::Blue,
        }
    }
}

/// A kind of fighter. Each has one fixed habit (the squad's, in `think`) and fixed numbers ([`Kind::values`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Spearmen,
    Archers,
    Riders,
}

/// A kind's numbers, in field units (the field is 270 x 480) and seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindValues {
    /// The body's radius.
    pub body: f32,
    /// How far apart neighbours stand in a squad's ranks.
    pub spacing: f32,
    /// Walking speed, in units a second.
    pub speed: f32,
    /// Hits it takes to fall.
    pub health: i32,
    /// How far beyond the foe's body a strike reaches.
    pub reach: f32,
    /// The chance an ordinary strike from the front lands.
    pub hit: f32,
    /// How fast a fighter turns towards its foe, in radians a second.
    pub turn: f32,
    /// How far it shoots (archers only).
    pub range: Option<f32>,
    /// How tightly a new squad of this kind keeps its ranks, 0 (every fighter for themselves) to 1 (drilled): the
    /// squad's Keeps ranks dial starts here (Aedan's "Each kind its own way").
    pub order: f32,
}

impl Kind {
    /// The three kinds, in the order the editor shows them.
    pub const ALL: [Kind; 3] = [Kind::Spearmen, Kind::Archers, Kind::Riders];

    /// The kind's name as the editor shows it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Spearmen => "Spearmen",
            Kind::Archers => "Archers",
            Kind::Riders => "Riders",
        }
    }

    /// The kind's numbers: the playable sketch's, the only place they live.
    pub fn values(self) -> KindValues {
        match self {
            Kind::Spearmen => KindValues {
                body: 2.2,
                spacing: 5.2,
                speed: 13.0,
                health: 3,
                reach: 5.5,
                hit: 0.55,
                turn: 1.6,
                range: None,
                order: 0.9,
            },
            Kind::Archers => KindValues {
                body: 1.9,
                spacing: 6.4,
                speed: 15.0,
                health: 1,
                reach: 3.0,
                hit: 0.3,
                turn: 5.0,
                range: Some(135.0),
                order: 0.45,
            },
            Kind::Riders => KindValues {
                body: 3.1,
                spacing: 8.5,
                speed: 36.0,
                health: 4,
                reach: 4.5,
                hit: 0.6,
                turn: 3.0,
                range: None,
                order: 0.6,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_have_the_sketchs_numbers() {
        let v = Kind::Spearmen.values();
        assert_eq!(
            (v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range),
            (2.2, 5.2, 13.0, 3, 5.5, 0.55, 1.6, None)
        );
        let v = Kind::Archers.values();
        assert_eq!(
            (v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range),
            (1.9, 6.4, 15.0, 1, 3.0, 0.3, 5.0, Some(135.0))
        );
        let v = Kind::Riders.values();
        assert_eq!(
            (v.body, v.spacing, v.speed, v.health, v.reach, v.hit, v.turn, v.range),
            (3.1, 8.5, 36.0, 4, 4.5, 0.6, 3.0, None)
        );
        assert_eq!(Kind::ALL.map(|k| k.values().order), [0.9, 0.45, 0.6], "each kind its own way");
        assert_eq!(Kind::ALL.map(Kind::name), ["Spearmen", "Archers", "Riders"]);
        assert_eq!(Side::ALL.map(Side::name), ["Blue", "Red"]);
        assert_eq!(Side::Blue.other(), Side::Red);
    }
}
