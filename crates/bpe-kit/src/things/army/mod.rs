//! An Army scene's things (Army mode part B): the **Squad**, a block of fighters of one side and
//! one kind. There is no Side thing and no Field thing: the side is a setting on the squad, and the
//! field is the Battle card's Field size in screens, centred on the world's middle ([`field`]). The battle itself is `bpe-army`'s; a scene
//! becomes its setup in [`setup_of`] and a battle is drawn by [`draw::army_frame`].

pub mod draw;
pub mod field;
pub mod look;
pub mod setup;

use bpe_army::{Kind, Side};
use bpe_core::{EditError, Registry, Scene, SettingDef, Settings, SimKind, SlotId, ThingId, ThingKind, Value};
use glam::Vec2;

use crate::modules::army::{ArmyKind, ArmySide, BATTLE, SquadCard};

pub use field::Field;
pub use setup::setup_of;

pub const SQUAD: &str = "army_squad";

pub const KINDS: [&str; 1] = [SQUAD];

/// A new Army scene's name when none is typed.
pub const NEW_NAME: &str = "Battle";

/// How long a new Army scene's video is, in seconds: long enough for most battles to end.
pub const NEW_LENGTH: f64 = 60.0;

pub struct SquadKind;

impl ThingKind for SquadKind {
    fn id(&self) -> &'static str {
        SQUAD
    }
    fn name(&self) -> &'static str {
        "Squad"
    }
    fn icon(&self) -> &'static str {
        "squad"
    }
    fn help(&self) -> &'static str {
        "A block of fighters of one side and one kind. It fights on its own."
    }
    fn settings(&self) -> &'static [SettingDef] {
        &[]
    }
    fn slots(&self) -> &'static [SlotId] {
        &[SlotId::Squad]
    }
    fn default_slots(&self) -> &'static [SlotId] {
        &[SlotId::Squad]
    }
    fn can_stick_to_screen(&self) -> bool {
        false
    }
    fn family(&self) -> &'static str {
        "Army"
    }
    fn in_sim(&self, sim: SimKind) -> bool {
        sim == SimKind::Army
    }
}

pub fn register(reg: &mut Registry) {
    reg.add_thing(SquadKind);
}

/// A new, empty Army scene: the scene's settings (with its Battle card, the video 60 s long) and
/// the camera. No squads: Aedan places them.
pub fn new_army_scene(reg: &Registry, name: &str) -> Scene {
    let mut scene = Scene::empty(reg);
    scene.sim = SimKind::Army;
    scene.name = if name.trim().is_empty() { NEW_NAME.into() } else { name.trim().into() };
    crate::ensure_camera(&mut scene, reg);
    scene.add_slot(reg, ThingId::ROOT, SlotId::Battle, BATTLE).expect("the kit has the Battle card");
    if let Some(root) = scene.things.get_mut(&ThingId::ROOT) {
        root.params.set("duration", Value::Number(NEW_LENGTH));
    }
    scene
}

/// A squad's name from its side and kind: "Blue spearmen".
pub fn squad_name(side: Side, kind: Kind) -> String {
    format!("{} {}", side.name(), kind.name().to_lowercase())
}

/// Adds a squad of `kind` for `side`, `wide` across and `deep` ranks, standing at world place `at`
/// moved in so that it fits on the field, named from its side and kind.
pub fn add_squad(
    scene: &mut Scene,
    reg: &Registry,
    side: Side,
    kind: Kind,
    wide: u32,
    deep: u32,
    at: Vec2,
) -> Result<ThingId, EditError> {
    let id = crate::add_thing(scene, reg, SQUAD, ThingId::ROOT)?;
    let kind = ArmyKind::from_engine(kind);
    let card = SquadCard { side: ArmySide::from_engine(side), kind, wide, deep, keeps_ranks: kind.keeps_ranks() };
    set_card(scene, id, &card);
    if let Some(thing) = scene.things.get_mut(&id) {
        thing.transform.position = at;
    }
    name_and_fit(scene, id);
    Ok(id)
}

/// The squad's card as it is saved (every setting at its default left out).
pub fn squad_card(scene: &Scene, id: ThingId) -> SquadCard {
    scene.card(id, SlotId::Squad).map(|c| SquadCard::from_params(&c.params)).unwrap_or_default()
}

/// Writes `card` onto the squad's Squad card, leaving out the values that are the defaults.
fn set_card(scene: &mut Scene, id: ThingId, card: &SquadCard) {
    let Some(slot) = scene.card_mut(id, SlotId::Squad) else { return };
    // (`to_params` already leaves the defaults out, so a value going back to its default is cleared first.)
    for d in SquadCard::defs() {
        slot.params.remove(d.key);
    }
    for (key, value) in card.to_params().0 {
        slot.params.set(&key, value);
    }
}

/// Names squad `id` from its card ("Blue spearmen", or "Blue spearmen 2" when that is taken) and
/// moves it in so that it fits on the field. A squad added from the tree's menu comes through here.
pub fn name_and_fit(scene: &mut Scene, id: ThingId) {
    let card = squad_card(scene, id);
    let field = Field::of_scene(scene);
    let (side, kind) = (card.side.to_engine(), card.kind.to_engine());
    // (Its own placeholder name is taken by itself: it is let go first.)
    if let Some(thing) = scene.things.get_mut(&id) {
        thing.name.clear();
    }
    let name = scene.free_name(&squad_name(side, kind));
    if let Some(thing) = scene.things.get_mut(&id) {
        thing.name = name;
        let at = field.fit(kind, card.wide, card.deep, field.to_field(thing.transform.position));
        thing.transform.position = field.to_world(at);
    }
}

/// A squad whose Kind changed (from `before` to `scene`) takes the new kind's Keeps ranks when its
/// dial still stands at the old kind's, so a dial nobody touched follows the kind and one set by
/// hand stays. Whether any changed. The editor runs it on every edit, in the same undo step.
pub fn follow_kinds(scene: &mut Scene, before: &Scene) -> bool {
    if scene.sim != SimKind::Army {
        return false;
    }
    let ids: Vec<ThingId> = scene.things.values().filter(|t| t.kind == SQUAD).map(|t| t.id).collect();
    let mut changed = false;
    for id in ids.into_iter().filter(|id| before.things.get(id).is_some_and(|t| t.kind == SQUAD)) {
        let (was, mut card) = (squad_card(before, id), squad_card(scene, id));
        if card.kind != was.kind && (card.keeps_ranks - was.kind.keeps_ranks()).abs() < 1e-3 {
            card.keeps_ranks = card.kind.keeps_ranks();
            set_card(scene, id, &card);
            changed = true;
        }
    }
    changed
}

/// Moves every squad of an Army scene in so that its whole block is on the field (after its Wide,
/// Deep or Kind changed, a Position was typed past the edge, or the Field size got smaller), so a
/// squad is never kept at a place the battle doesn't show it. Whether any moved.
pub fn fit_squads(scene: &mut Scene) -> bool {
    if scene.sim != SimKind::Army {
        return false;
    }
    let ids: Vec<ThingId> = scene.things.values().filter(|t| t.kind == SQUAD).map(|t| t.id).collect();
    let field = Field::of_scene(scene);
    let mut moved = false;
    for id in ids {
        let card = squad_card(scene, id);
        let Some(thing) = scene.things.get_mut(&id) else { continue };
        let at = field.to_world(field.fit(
            card.kind.to_engine(),
            card.wide,
            card.deep,
            field.to_field(thing.transform.position),
        ));
        if (at - thing.transform.position).abs().max_element() > 1e-3 {
            thing.transform.position = at;
            moved = true;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::scene::root_cards;

    fn to_world(p: Vec2) -> Vec2 {
        Field::ONE.to_world(p)
    }

    fn to_field(p: Vec2) -> Vec2 {
        Field::ONE.to_field(p)
    }

    #[test]
    fn a_smaller_field_moves_squads_in_and_a_bigger_one_keeps_them() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let size = |scene: &mut Scene, n: f64| {
            scene.card_mut(ThingId::ROOT, SlotId::Battle).unwrap().params.set("field_size", Value::Number(n));
        };
        size(&mut scene, 4.0);
        // 3,000 pixels below the middle: on a field of 4 screens (3,840 down each way), past one of 2.
        let id = add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 5, 2, Vec2::new(-1500.0, 3000.0)).unwrap();
        assert_eq!(scene.things[&id].transform.position, Vec2::new(-1500.0, 3000.0));
        size(&mut scene, 6.0);
        assert!(!fit_squads(&mut scene), "a bigger field keeps every squad where it is");
        size(&mut scene, 2.0);
        assert!(fit_squads(&mut scene));
        let two = Field::screens(2.0);
        let at = two.to_field(scene.things[&id].transform.position);
        // Moved in from the left and from the bottom: five riders reach 2 x 8.5 + 3.1 across, and a middle stays 8
        // from the edge.
        assert!((at - Vec2::new(20.1, 960.0 - 8.0)).length() < 1e-3, "{at}");
    }

    #[test]
    fn a_squad_made_too_wide_for_where_it_stands_is_moved_in() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let id =
            add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 1, 1, to_world(Vec2::new(260.0, 240.0))).unwrap();
        assert!(!fit_squads(&mut scene), "it fits as it is");
        scene.card_mut(id, SlotId::Squad).unwrap().params.set("wide", bpe_core::Value::Int(30));
        assert!(fit_squads(&mut scene));
        let at = to_field(scene.things[&id].transform.position);
        // 30 spearmen reach 14.5 x 5.2 + 2.2 = 77.6 each way.
        assert!((at - Vec2::new(270.0 - 77.6, 240.0)).length() < 1e-3, "{at}");
        assert!(!fit_squads(&mut scene), "and stays");
    }

    #[test]
    fn an_army_scene_saves_and_opens_again_with_its_squads() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "Hill fight");
        let blue = to_world(Vec2::new(135.0, 360.0));
        let spears = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, blue).unwrap();
        add_squad(&mut scene, &reg, Side::Red, Kind::Archers, 12, 2, to_world(Vec2::new(135.0, 90.0))).unwrap();
        scene.card_mut(spears, SlotId::Squad).unwrap().params.set("keeps_ranks", Value::Number(30.0));
        let battle = &mut scene.card_mut(ThingId::ROOT, SlotId::Battle).unwrap().params;
        battle.set("luck", bpe_core::Value::Int(77));
        battle.set("can_run_away", bpe_core::Value::Bool(true));
        let opened = bpe_core::save::load(&bpe_core::save::save(&scene), &reg).unwrap();
        assert!(opened == scene, "the same scene comes back");
        let setup = |s: &Scene| setup_of(s, &crate::resolve_scene(s, &reg)).unwrap().0;
        let found = setup(&opened);
        assert_eq!(found, setup(&scene));
        assert_eq!((found.squads.len(), found.luck, found.can_run_away), (2, 77, true));
        // Each squad's Keeps ranks comes back: the one set to 30 %, and archers' own 45 %.
        assert_eq!(found.squads.iter().map(|q| q.order).collect::<Vec<_>>(), [0.3, 0.45]);
    }

    #[test]
    fn a_new_army_scene_is_settings_and_a_camera() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "  ");
        assert_eq!(scene.sim, SimKind::Army);
        assert_eq!(scene.name, NEW_NAME);
        let kinds: Vec<&str> = scene.things.values().map(|t| t.kind.as_str()).collect();
        assert_eq!(kinds, ["scene", "camera"]);
        assert!(scene.card(ThingId::ROOT, SlotId::Battle).is_some());
        crate::ensure_mixer(&mut scene, &reg);
        assert!(scene.card(ThingId::ROOT, SlotId::Mixer).is_none(), "an Army scene has no sound");
        let resolved = crate::resolve_scene(&scene, &reg);
        assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
        let settings = crate::SceneSettings::from_params(&resolved.things[&ThingId::ROOT].params);
        assert_eq!(settings.duration, 60.0);
        let card = &resolved.things[&ThingId::ROOT].slots[&SlotId::Battle];
        assert_eq!(crate::modules::army::BattleCard::from_params(&card.params), Default::default());
        assert_eq!(new_army_scene(&reg, " Hill fight ").name, "Hill fight");
    }

    #[test]
    fn an_army_scene_offers_squads_and_folders_only() {
        let reg = crate::registry();
        let mut offered: Vec<&str> = reg.things().filter(|k| k.in_sim(SimKind::Army)).map(|k| k.id()).collect();
        offered.sort_unstable();
        assert_eq!(offered, [SQUAD, "camera", "folder", "scene"]);
        let mut scene = new_army_scene(&reg, "");
        assert_eq!(
            crate::add_thing(&mut scene, &reg, "balls", ThingId::ROOT),
            Err(EditError::WrongScene("balls".into(), SimKind::Army))
        );
        let mut balls = crate::new_studio_scene(&reg);
        assert_eq!(
            crate::add_thing(&mut balls, &reg, SQUAD, ThingId::ROOT),
            Err(EditError::WrongScene(SQUAD.into(), SimKind::Balls))
        );
    }

    #[test]
    fn the_root_shows_video_picture_and_battle_and_the_camera_nothing() {
        let reg = crate::registry();
        assert_eq!(root_cards(SimKind::Army), &["Video", "Picture"]);
        let camera = reg.thing("camera").unwrap();
        assert!(camera.settings().iter().all(|d| !camera.offered(d, SimKind::Army)));
        assert!(camera.settings().iter().any(|d| camera.offered(d, SimKind::Balls)));
    }

    #[test]
    fn a_squad_is_named_and_fitted() {
        let reg = crate::registry();
        assert_eq!(squad_name(Side::Red, Kind::Riders), "Red riders");
        let mut scene = new_army_scene(&reg, "");
        let a = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, Vec2::ZERO).unwrap();
        assert_eq!(scene.things[&a].name, "Blue spearmen");
        assert_eq!(scene.things[&a].transform.position, Vec2::ZERO);
        let card = squad_card(&scene, a);
        assert_eq!((card.side, card.kind, card.wide, card.deep), (ArmySide::Blue, ArmyKind::Spearmen, 9, 3));
        let b = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 9, 3, Vec2::new(-540.0, -960.0)).unwrap();
        assert_eq!(scene.things[&b].name, "Blue spearmen 2");
        let at = to_field(scene.things[&b].transform.position);
        // (Its ranks reach 7.4 up, but the battle keeps a middle 8 from the edge.)
        assert!((at - Vec2::new(23.0, 8.0)).length() < 1e-3, "{at}");
        // A lone Blue spearman's card is empty: every value is the default.
        let c = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 1, 1, Vec2::ZERO).unwrap();
        assert!(scene.card(c, SlotId::Squad).unwrap().params.0.is_empty());
        let r = add_squad(&mut scene, &reg, Side::Red, Kind::Archers, 4, 2, Vec2::ZERO).unwrap();
        assert_eq!(scene.things[&r].name, "Red archers");
    }

    #[test]
    fn a_squad_starts_at_its_kinds_keeps_ranks() {
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let spears = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 1, 1, Vec2::ZERO).unwrap();
        let archers = add_squad(&mut scene, &reg, Side::Red, Kind::Archers, 1, 1, Vec2::ZERO).unwrap();
        let riders = add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 1, 1, Vec2::ZERO).unwrap();
        let held = |id| scene.card(id, SlotId::Squad).unwrap().params.get("keeps_ranks").cloned();
        // Spearmen's 90 % is the card's default, so their card leaves it out.
        assert_eq!((held(spears), held(archers)), (None, Some(Value::Number(45.0))));
        let dials = [spears, archers, riders].map(|id| squad_card(&scene, id).keeps_ranks);
        assert_eq!(dials, [90.0, 45.0, 60.0]);
    }

    #[test]
    fn the_dial_follows_kind_only_when_untouched() {
        use bpe_core::SettingValue;
        let reg = crate::registry();
        let mut scene = new_army_scene(&reg, "");
        let untouched = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 4, 2, Vec2::ZERO).unwrap();
        let touched = add_squad(&mut scene, &reg, Side::Blue, Kind::Spearmen, 4, 2, Vec2::ZERO).unwrap();
        scene.card_mut(touched, SlotId::Squad).unwrap().params.set("keeps_ranks", Value::Number(70.0));
        let before = scene.clone();
        assert!(!follow_kinds(&mut scene, &before), "no Kind changed, nothing moves");
        for id in [untouched, touched] {
            scene.card_mut(id, SlotId::Squad).unwrap().params.set("kind", ArmyKind::Archers.to_value());
        }
        assert!(follow_kinds(&mut scene, &before));
        assert_eq!(squad_card(&scene, untouched).keeps_ranks, 45.0, "an untouched dial follows the kind");
        assert_eq!(squad_card(&scene, touched).keeps_ranks, 70.0, "a dial set by hand stays");
        // Back to spearmen: 45 is archers' own, so it follows again (and is left out of the card as the default).
        let before = scene.clone();
        scene.card_mut(untouched, SlotId::Squad).unwrap().params.set("kind", ArmyKind::Spearmen.to_value());
        assert!(follow_kinds(&mut scene, &before));
        let params = &scene.card(untouched, SlotId::Squad).unwrap().params;
        assert!(params.get("keeps_ranks").is_none(), "{params:?}");
        // A squad that is new since `before` is left as it was added.
        let before = scene.clone();
        let new = add_squad(&mut scene, &reg, Side::Red, Kind::Riders, 1, 1, Vec2::ZERO).unwrap();
        assert!(!follow_kinds(&mut scene, &before) && squad_card(&scene, new).keeps_ranks == 60.0);
    }
}
