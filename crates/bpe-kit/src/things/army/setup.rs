//! An Army scene becomes the setup `bpe-army` fights out: each squad's side, kind, size and place
//! (in field units, moved in to fit) and how tightly it keeps its ranks, the Battle card's Luck and
//! whether squads can run away.

use bpe_army::{Setup, SquadSetup};
use bpe_core::{Resolved, Scene, Settings, SimKind, SlotId, ThingId};

use super::{Field, SQUAD};
use crate::modules::army::{BattleCard, SquadCard};

/// The battle's setup, and which squad each of its squads is (squad `i` of the battle is the
/// `i`th id), for an Army scene; `None` for any other. Squads come in tree order; a squad that is
/// hidden, or in a hidden folder, is left out. A squad's place is its own position, moved in so that
/// the whole block is on the field, which is the Battle card's Field size.
pub fn setup_of(scene: &Scene, resolved: &Resolved) -> Option<(Setup, Vec<ThingId>)> {
    if scene.sim != SimKind::Army {
        return None;
    }
    let battle = resolved
        .things
        .get(&ThingId::ROOT)
        .and_then(|r| r.slots.get(&SlotId::Battle))
        .map(|c| BattleCard::from_params(&c.params))
        .unwrap_or_default();
    let field = Field::screens(battle.field_size);
    let mut squads = Vec::new();
    let mut ids = Vec::new();
    for &id in &scene.order {
        let (Some(thing), Some(r)) = (scene.things.get(&id), resolved.things.get(&id)) else { continue };
        if thing.kind != SQUAD {
            continue;
        }
        let card = r.slots.get(&SlotId::Squad).map(|c| SquadCard::from_params(&c.params)).unwrap_or_default();
        let (side, kind) = (card.side.to_engine(), card.kind.to_engine());
        let at = field.fit(kind, card.wide, card.deep, field.to_field(thing.transform.position));
        let order = card.keeps_ranks / 100.0;
        squads.push(SquadSetup { order, ..SquadSetup::new(side, kind, at.x, at.y, card.wide, card.deep) });
        ids.push(id);
    }
    let size = field.size();
    Some((Setup { squads, luck: battle.luck, can_run_away: battle.can_run_away, field: (size.x, size.y) }, ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::army::{add_squad, new_army_scene};
    use bpe_army::{Kind, Side};
    use bpe_core::Value;
    use glam::Vec2;

    #[test]
    fn a_scene_becomes_the_engines_setup() {
        let to_world = |p| Field::ONE.to_world(p);
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let blue =
            add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, to_world(Vec2::new(135.0, 400.0))).unwrap();
        let red = add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 3, 3, to_world(Vec2::new(100.0, 90.0))).unwrap();
        let card = scene.card_mut(ThingId::ROOT, SlotId::Battle).unwrap();
        card.params.set("luck", Value::Int(7));
        card.params.set("can_run_away", Value::Bool(true));
        // A squad standing past the edge (moved there in the inspector) is fitted.
        scene.things.get_mut(&red).unwrap().transform.position = to_world(Vec2::new(300.0, 90.0));
        let resolved = crate::resolve_scene(&scene, &reg);
        let (setup, ids) = setup_of(&scene, &resolved).unwrap();
        assert_eq!(ids, [blue, red]);
        assert_eq!((setup.luck, setup.can_run_away), (7, true));
        let want = [
            SquadSetup::new(Side::Blue, Kind::Spearmen, 135.0, 400.0, 9, 3),
            SquadSetup::new(Side::Red, Kind::Riders, 270.0 - 8.5 - 3.1, 90.0, 3, 3),
        ];
        for (got, want) in setup.squads.iter().zip(want) {
            assert_eq!(
                (got.side, got.kind, got.wide, got.deep, got.order),
                (want.side, want.kind, want.wide, want.deep, want.order),
                "each kind keeps its ranks as its own to start"
            );
            assert!((got.x - want.x).abs() < 1e-3 && (got.y - want.y).abs() < 1e-3, "{got:?}");
        }
        // The Keeps ranks dial is the squad's order, 0 to 1.
        scene.card_mut(red, SlotId::Squad).unwrap().params.set("keeps_ranks", Value::Number(30.0));
        let resolved = crate::resolve_scene(&scene, &reg);
        assert_eq!(setup_of(&scene, &resolved).unwrap().0.squads[1].order, 0.3);
        // Hidden, or in a hidden folder: left out.
        scene.things.get_mut(&blue).unwrap().enabled = false;
        let folder = scene.make_folder(&reg, &[red]).unwrap();
        scene.things.get_mut(&folder).unwrap().enabled = false;
        let resolved = crate::resolve_scene(&scene, &reg);
        let (setup, ids) = setup_of(&scene, &resolved).unwrap();
        assert!(setup.squads.is_empty() && ids.is_empty());
        assert_eq!(setup.field, bpe_army::FIELD);
        // Not an Army scene: nothing.
        let balls = crate::new_studio_scene(&reg);
        assert!(setup_of(&balls, &crate::resolve_scene(&balls, &reg)).is_none());
    }

    #[test]
    fn the_field_size_makes_the_battles_field() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        // Placed 1,000 pixels right of the middle: past one screen's edge.
        let far = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, Vec2::new(1000.0, 0.0)).unwrap();
        scene.card_mut(ThingId::ROOT, SlotId::Battle).unwrap().params.set("field_size", Value::Number(3.0));
        scene.things.get_mut(&far).unwrap().transform.position = Vec2::new(1000.0, 0.0);
        let resolved = crate::resolve_scene(&scene, &reg);
        let (setup, _) = setup_of(&scene, &resolved).unwrap();
        assert_eq!(setup.field, (810.0, 1440.0));
        let three = Field::screens(3.0);
        assert!(
            (Vec2::new(setup.squads[0].x, setup.squads[0].y) - three.to_field(Vec2::new(1000.0, 0.0))).length() < 1e-3
        );
        assert_eq!(Field::of_resolved(&resolved), three);
        assert_eq!(Field::of_scene(&scene), three);
    }
}
