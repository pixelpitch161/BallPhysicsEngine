use super::*;
use bpe_core::{Color, Resolved, Settings, SlotId, Value, resolve};
use bpe_kit::resolve_scene;
use eframe::egui::{self, Modifiers, PointerButton, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use glam::Vec2;

struct State {
    inspector: Inspector,
    scene: Scene,
    kit: Kit,
    resolved: Resolved,
    selection: Selection,
    time: f64,
}

fn harness(selected: Option<ThingId>) -> Harness<'static, State> {
    harness_of(bpe_kit::new_scene(&bpe_kit::registry()), selected)
}

fn harness_of(scene: Scene, selected: Option<ThingId>) -> Harness<'static, State> {
    harness_sized(scene, selected, 4000.0)
}

fn harness_sized(scene: Scene, selected: Option<ThingId>, height: f32) -> Harness<'static, State> {
    let kit = bpe_kit::kit();
    let resolved = resolve_scene(&scene, &kit.registry);
    let mut selection = Selection::default();
    if let Some(id) = selected {
        selection.set(id);
    }
    let state = State { inspector: Inspector::default(), scene, kit, resolved, selection, time: 0.0 };
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, height))
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(120)
        .allow_missing_glyphs()
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, s: &mut State| {
                if show(ui, &mut s.inspector, &mut s.scene, &s.kit, &s.resolved, &s.selection, s.time) {
                    s.resolved = resolve_scene(&s.scene, &s.kit.registry);
                }
            },
            state,
        );
    h.run();
    h
}

/// The first slider a setting's name labels (a ball's Size shows on its Balls card and again
/// on its Look's Body).
fn slider_rect(h: &Harness<'_, State>, label: &str) -> egui::Rect {
    h.get_all_by_role_and_label(Role::Slider, label).next().unwrap().rect()
}

/// Where the test ball's Glow layer keeps its Strength.
const BALL_GLOW: &str = "2/strength";

/// Picks the layer named `name` in the Look editor's lists.
fn pick_layer(h: &mut Harness<'_, State>, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run();
}

/// Presses on the slider and lets go at `fraction` of its width.
fn drag_slider(h: &mut Harness<'_, State>, rect: egui::Rect, fraction: f32) {
    let start = rect.center();
    let end = egui::pos2(rect.left() + rect.width() * fraction, rect.center().y);
    h.hover_at(start);
    h.event(egui::Event::PointerButton {
        pos: start,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerMoved(end));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: end,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

/// The settings of the ball's Body layer (the first of its Look).
fn ball_look(s: &State) -> bpe_core::Params {
    let card = &s.scene.things[&ThingId(2)].slots[&SlotId::Look];
    bpe_core::Params(
        card.params.iter().filter_map(|(k, v)| Some((k.strip_prefix("0/")?.to_owned(), v.clone()))).collect(),
    )
}

/// Right-clicks the first setting `label` names, opening its menu.
fn menu_of(h: &mut Harness<'_, State>, label: &str) {
    h.get_all_by_role_and_label(Role::Label, label).next().unwrap().click_secondary();
    h.run();
}

#[test]
fn a_surface_chip_sets_the_surface_and_its_numbers_in_one_edit() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_role_and_label(Role::Button, "Chrome surface").click();
    h.run();
    let card = &h.state().scene.things[&ThingId(2)].slots[&SlotId::Look];
    assert_eq!(card.params.get("surface"), Some(&Value::Choice("chrome".into())));
    assert_eq!(card.params.get("metal"), Some(&Value::Number(1.0)));
    assert_eq!(card.params.get("roughness"), Some(&Value::Number(0.05)));
    // The numbers stay folded until opened; then they are there to edit, Bulge too on a ball.
    assert!(h.query_all_by_label("Roughness").next().is_none());
    h.get_by_label("Show Surface").click();
    h.run();
    for label in ["Roughness", "Clear coat", "Bends light", "See-through", "Bulge"] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
}

#[test]
fn the_header_colour_button_sets_the_track_colour() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_label("Track colour").click();
    h.run();
    h.get_by_label("Colour hex").click();
    h.run();
    h.get_by_label("Colour hex").type_text("#12abef");
    h.run();
    assert_eq!(h.state().scene.things[&ThingId(2)].colour, Some(TrackColour([0x12, 0xab, 0xef])));
}

#[test]
fn a_balls_colours_are_one_list() {
    let mut h = harness(Some(ThingId(2)));
    assert!(h.query_by_label("Colour").is_none(), "no separate Colour row");
    h.get_by_label("Add a colour").click();
    h.run();
    let p = ball_look(h.state());
    assert!(matches!(p.get("colours"), Some(Value::Gradient(g)) if g.stops.len() == 2), "{p:?}");
}

#[test]
fn a_palette_from_the_menu_sets_the_colours() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_label("Colours palette").click();
    h.run();
    h.get_by_label("Ocean").click();
    h.run();
    let ocean = bpe_kit::paint::palettes::built_in().into_iter().find(|p| p.name == "Ocean").unwrap().colours;
    let p = ball_look(h.state());
    assert_eq!(p.get("colours"), Some(&Value::Gradient(ocean)), "{p:?}");
}

#[test]
fn keyed_gradient_edit_writes_a_key() {
    let mut h = harness(Some(ThingId(2)));
    let colours = Address::on(ThingId(2), SlotId::Look, "0/colours");
    let red_blue = bpe_core::Gradient::even(&[Color::rgb(255, 0, 0), Color::rgb(0, 0, 255)]);
    h.state_mut().scene.set_key(&bpe_kit::kit().registry, &colours, 0.0, Value::Gradient(red_blue.clone())).unwrap();
    h.state_mut().time = 1.0;
    h.run();
    h.get_by_label("Colours bar").click();
    h.run();
    let s = h.state();
    let keys = &s.scene.tracks[&colours].keys;
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert_eq!(keys[0].value, Value::Gradient(red_blue), "the first key is left alone");
    assert_eq!(keys[1].time, 1.0);
    let Value::Gradient(g) = &keys[1].value else { panic!("{:?}", keys[1].value) };
    assert_eq!(g.stops.len(), 3, "the key holds the whole new gradient: {g:?}");
    assert!((g.stops[1].at - 0.5).abs() < 0.01, "{g:?}");
    assert!(s.inspector.keyed_edit);
}

#[test]
fn a_paint_folds_under_its_heading() {
    let mut h = harness(Some(ThingId(2)));
    assert!(h.query_by_label("Add a colour").is_some());
    h.get_by_label("Hide Colours").click();
    h.run();
    assert!(h.query_by_label("Add a colour").is_none(), "the paint's rows fold away");
    assert!(h.query_by_role_and_label(Role::Label, "Shape").is_some(), "rows outside the group stay");
    h.get_by_label("Show Colours").click();
    h.run();
    assert!(h.query_by_label("Add a colour").is_some());
}

#[test]
fn no_dice_padlocks_diamonds_or_module_buttons_are_left() {
    let mut h = harness(Some(ThingId(2)));
    for gone in ["Randomize these settings", "Keyframe Size", "Keyframe Glow", "Make own", "Change here"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    menu_of(&mut h, "Size");
    let items: Vec<String> = h
        .get_all_by_role(Role::Button)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| ["Copy Value", "Paste Value", "Create Keyframe", "Lock when randomizing"].contains(&l.as_str()))
        .collect();
    assert_eq!(items, ["Copy Value", "Paste Value", "Create Keyframe"]);
}

#[test]
fn every_setting_that_applies_shows_and_a_card_folds_away() {
    let mut h = harness(Some(ThingId(2)));
    // A single ball: its own Launch speed shows, the block's rows and columns don't.
    assert!(h.query_by_role_and_label(Role::Label, "Launch speed").is_some());
    assert!(h.query_by_role_and_label(Role::Label, "Columns").is_none(), "a single ball has no columns");
    assert!(h.query_by_role_and_label(Role::Label, "Friction").is_some(), "settings once under More show too");
    h.get_by_label("Hide Placement").click();
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, "Launch speed").is_none());
    assert!(h.query_by_role_and_label(Role::Label, "Rotation").is_none());
    assert!(h.state().inspector.collapsed.contains(&(ThingId(2), None, "placement")));
    h.get_by_label("Show Placement").click();
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, "Launch speed").is_some());
}

#[test]
fn a_shape_shows_only_what_does_something_for_it() {
    let h = harness(Some(ThingId(1)));
    // The shape's bounce only matters when it takes over; ball-only settings never show.
    assert!(h.query_by_role_and_label(Role::Label, "Takes over").is_some());
    for ball_only in ["Bounciness", "Grow per hit", "Hits other balls", "Pops after", "Flash"] {
        assert!(h.query_by_role_and_label(Role::Label, ball_only).is_none(), "{ball_only} shows on the shape");
    }
    // A circle has a size but no sides or corners; its outline shows once, under the Body.
    assert_eq!(h.query_all_by_role_and_label(Role::Label, "Size").count(), 1);
    assert!(h.query_by_role_and_label(Role::Label, "Sides").is_none());
    assert!(h.query_by_role_and_label(Role::Label, "Shape settings").is_some());
}

#[test]
fn editing_a_slider_writes_through_set_at() {
    let mut h = harness(Some(ThingId(2)));
    let rect = slider_rect(&h, "Size");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    let v = s.scene.things[&ThingId(2)].params.get("radius").cloned();
    assert!(matches!(v, Some(Value::Number(r)) if r > 100.0), "{v:?}");
}

#[test]
fn right_clicking_a_slider_opens_the_menu_and_changes_nothing() {
    let mut h = harness(Some(ThingId(2)));
    let before = h.state().scene.clone();
    let rect = slider_rect(&h, "Size");
    let at = egui::pos2(rect.right() - 4.0, rect.center().y);
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
    assert_eq!(h.state().scene, before, "a right-click never changes a value");
    assert!(h.query_by_label("Create Keyframe").is_some(), "the menu is open");
}

/// The test scene with the starter sound on its shape (thing 1).
fn sounding_scene() -> Scene {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    bpe_kit::ensure_mixer(&mut scene, &reg);
    let card = bpe_kit::sound::starter_voice(&reg);
    scene.things.get_mut(&ThingId(1)).unwrap().slots.insert(SlotId::Sound, card);
    scene
}

#[test]
fn follow_sound_menu_adds_a_band() {
    use bpe_core::{LayerId, PulseSource, SoundSource};
    let scene = sounding_scene();
    let shape = scene.things[&ThingId(1)].name.clone();
    let mut h = harness_of(scene, Some(ThingId(2)));
    pick_layer(&mut h, "Glow");
    menu_of(&mut h, "Strength");
    h.get_by_label("Follow sound").click();
    h.run();
    h.get_by_label(&shape).click();
    h.run();
    h.get_by_label("ADSR 1").click();
    h.run();
    let glow = Address::on(ThingId(2), SlotId::Look, BALL_GLOW);
    let pulse = &h.state().scene.pulses[&glow];
    assert_eq!(pulse.source, PulseSource::Sound { shape: ThingId(1), source: SoundSource::Modulator(LayerId(0)) });
    assert_eq!(pulse.amount, Value::Number(0.5), "a quarter of Strength's 0..2");
    assert!(h.query_by_label(&format!("Follows {shape} · ADSR 1")).is_some(), "the band shows");
    // Following a bus, then stopping.
    menu_of(&mut h, "Strength");
    h.get_by_label("Follow sound").click();
    h.run();
    h.get_by_label("Bus 1").click();
    h.run();
    let source = h.state().scene.pulses[&glow].source;
    assert!(matches!(source, PulseSource::Sound { source: SoundSource::Bus(1), .. }), "{source:?}");
    menu_of(&mut h, "Strength");
    h.get_by_label("Stop following sound").click();
    h.run();
    assert!(!h.state().scene.pulses.contains_key(&glow));
    assert!(h.query_by_label(&format!("Follows {shape} · ADSR 1")).is_none());
}

#[test]
fn without_a_sounding_shape_follow_sound_is_greyed_out() {
    let mut h = harness(Some(ThingId(2)));
    menu_of(&mut h, "Size");
    assert!(h.get_by_label("Follow sound").accesskit_node().is_disabled());
}

#[test]
fn create_keyframe_puts_a_key_at_the_playhead() {
    let mut h = harness(Some(ThingId(2)));
    h.state_mut().time = 2.0;
    h.run();
    menu_of(&mut h, "Size");
    h.get_by_label("Create Keyframe").click();
    h.run();
    let size = Address::own(ThingId(2), "radius");
    let keys = &h.state().scene.tracks[&size].keys;
    assert_eq!(keys.len(), 1);
    assert_eq!((keys[0].time, &keys[0].value), (2.0, &Value::Number(24.0)));
    // Again at the same moment, the key there is replaced, not doubled.
    menu_of(&mut h, "Size");
    h.get_by_label("Create Keyframe").click();
    h.run();
    assert_eq!(h.state().scene.tracks[&size].keys.len(), 1);
    // A layer's setting keys the same way.
    pick_layer(&mut h, "Glow");
    menu_of(&mut h, "Strength");
    h.get_by_label("Create Keyframe").click();
    h.run();
    assert!(h.state().scene.tracks.contains_key(&Address::on(ThingId(2), SlotId::Look, BALL_GLOW)));
    // Launch speed can't have keys, so its Create Keyframe is greyed out.
    menu_of(&mut h, "Launch speed");
    assert!(h.get_by_label("Create Keyframe").accesskit_node().is_disabled());
}

/// The setting menu's button whose label starts with `start`.
fn menu_button_starting<'a>(h: &'a Harness<'_, State>, start: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(Role::Button)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(start)))
        .unwrap_or_else(|| panic!("no {start}"))
}

fn find(h: &mut Harness<'_, State>, text: &str) {
    h.get_by_label(find::FIND).click();
    h.run();
    h.get_by_label(find::FIND).type_text(text);
    h.run();
}

#[test]
fn find_a_setting_shows_every_setting_it_names_on_any_card() {
    let mut h = harness(Some(ThingId(2)));
    find(&mut h, "streng");
    assert!(h.query_all_by_label_contains("Glow").next().is_some(), "the Glow layer's heading");
    assert!(h.query_all_by_label("Strength").next().is_some(), "its Strength row");
    assert!(h.query_by_role_and_label(Role::Label, "Placement").is_none(), "the cards are gone");
    assert!(h.query_by_role_and_label(Role::Button, "Thing").is_none(), "and the jump bar");
    // A found row edits as it does in its card.
    menu_of(&mut h, "Strength");
    h.get_by_label("Create Keyframe").click();
    h.run();
    let keyed: Vec<&Address> = h.state().scene.tracks.keys().collect();
    assert!(
        keyed.iter().any(|a| a.thing == ThingId(2) && a.slot == Some(SlotId::Look) && a.key.ends_with("/strength")),
        "a layer's Strength got a key: {keyed:?}"
    );
    // Escape empties the box.
    find(&mut h, "x");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().inspector.find.is_empty(), "{:?}", h.state().inspector.find);
    // Nothing found says so; Clear brings the cards back.
    h.state_mut().inspector.find = "zzzz".into();
    h.run();
    assert!(h.query_by_label("No settings match \u{201c}zzzz\u{201d}.").is_some());
    h.get_by_label("Clear").click();
    h.run();
    assert!(h.state().inspector.find.is_empty());
    assert!(h.query_by_role_and_label(Role::Button, "Thing").is_some(), "the jump bar is back");
}

#[test]
fn reset_to_default_and_remove_all_keyframes_are_in_the_setting_menu() {
    let mut h = harness(Some(ThingId(2)));
    let size = Address::own(ThingId(2), "radius");
    let start = h.state().scene.things[&ThingId(2)].params.get("radius").cloned();
    menu_of(&mut h, "Size");
    assert!(menu_button_starting(&h, "Reset to default").accesskit_node().is_disabled(), "at its default");
    assert!(h.get_by_label("Remove all keyframes").accesskit_node().is_disabled(), "no keys yet");
    h.key_press(egui::Key::Escape);
    h.run();
    h.state_mut().scene.things.get_mut(&ThingId(2)).unwrap().params.set("radius", Value::Number(40.0));
    h.run();
    menu_of(&mut h, "Size");
    menu_button_starting(&h, "Reset to default").click();
    h.run();
    assert_eq!(h.state().scene.things[&ThingId(2)].params.get("radius").cloned(), start);
    // Two keys, then all of them go; the size stays as it is at the playhead.
    {
        let s = h.state_mut();
        let reg = &s.kit.registry;
        s.scene.set_key(reg, &size, 0.0, Value::Number(10.0)).unwrap();
        s.scene.set_key(reg, &size, 2.0, Value::Number(30.0)).unwrap();
        s.time = 1.0;
    }
    h.run();
    menu_of(&mut h, "Size");
    h.get_by_label("Remove all keyframes").click();
    h.run();
    assert!(!h.state().scene.tracks.contains_key(&size));
    assert_eq!(h.state().scene.things[&ThingId(2)].params.get("radius"), Some(&Value::Number(20.0)));
}

#[test]
fn a_picture_chosen_for_particles_is_kept_in_the_scene() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    let id = bpe_kit::add_thing(&mut scene, &reg, "particles", ThingId::ROOT).unwrap();
    let mut h = harness_of(scene, Some(id));
    let png: std::sync::Arc<[u8]> = b"\x89PNG\r\n\x1a\nrest".to_vec().into();
    let ctx = h.ctx.clone();
    let picked = crate::picture_picker::PictureRequest { name: "Logo".into(), bytes: png.clone() };
    crate::picture_picker::request(&ctx, picked);
    h.run();
    let scene = &h.state().scene;
    assert_eq!(scene.pictures["Logo"].bytes, png);
    assert_eq!(scene.things[&id].params.get("picture"), Some(&Value::Text("Logo".into())));
    // A file that isn't a PNG is refused, and says so.
    let before = h.state().scene.clone();
    let ctx = h.ctx.clone();
    let wrong = crate::picture_picker::PictureRequest { name: "x".into(), bytes: b"GIF89a".to_vec().into() };
    crate::picture_picker::request(&ctx, wrong);
    h.run();
    assert_eq!(h.state().scene, before);
}

#[test]
fn a_picture_chosen_for_a_water_back_goes_on_the_back_card() {
    use bpe_kit::things::water::new_water_scene;
    let reg = bpe_kit::registry();
    let scene = new_water_scene(&reg, "");
    let mut h = harness_of(scene, Some(ThingId::ROOT));
    let png: std::sync::Arc<[u8]> = b"\x89PNG\r\n\x1a\nsky".to_vec().into();
    let ctx = h.ctx.clone();
    crate::picture_picker::request(&ctx, crate::picture_picker::PictureRequest { name: "Sky".into(), bytes: png });
    h.run();
    let scene = &h.state().scene;
    assert!(scene.pictures.contains_key("Sky"));
    let back = scene.card(ThingId::ROOT, SlotId::Back).expect("a Water scene's Back");
    assert_eq!(back.params.get("picture"), Some(&Value::Text("Sky".into())));
    assert_eq!(scene.things[&ThingId::ROOT].params.get("picture"), None);
}

#[test]
fn a_copied_value_pastes_into_another_things_setting() {
    let mut h = harness(Some(ThingId(2)));
    {
        let s = h.state_mut();
        let radius = Address::own(ThingId(2), "radius");
        s.scene.set_at(&s.kit.registry, &radius, Value::Number(75.0)).unwrap();
    }
    h.run();
    menu_of(&mut h, "Size");
    h.get_by_label("Copy Value").click();
    h.run();
    // The shape's Size sits under its Look's Body.
    h.state_mut().selection.set(ThingId(1));
    h.run();
    menu_of(&mut h, "Size");
    h.get_by_label("Paste Value (75 px)").click();
    h.run();
    let size = Address::own(ThingId(1), "size");
    assert_eq!(h.state().scene.value_at(&h.state().kit.registry, &size), Some(Value::Number(75.0)));
}

#[test]
fn a_keyed_or_pulsing_setting_is_marked_for_its_label() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    let size = Address::own(ThingId(2), "radius");
    let def = bpe_kit::BallsSettings::defs().iter().find(|d| d.key == "radius").unwrap();
    assert_eq!(mark_for(&scene, def, &size), KeyMark { can_key: true, keyed: false, pulsed: false });
    scene.set_key(&reg, &size, 0.0, Value::Number(40.0)).unwrap();
    assert!(mark_for(&scene, def, &size).keyed);
    let speed = bpe_kit::BallsSettings::defs().iter().find(|d| d.key == "velocity").unwrap();
    assert!(!mark_for(&scene, speed, &Address::own(ThingId(2), "velocity")).can_key);
}

#[test]
fn editing_a_keyed_slider_writes_a_key_not_the_base_value() {
    let mut h = harness(Some(ThingId(2)));
    let size = Address::own(ThingId(2), "radius");
    h.state_mut().scene.set_key(&bpe_kit::kit().registry, &size, 0.0, Value::Number(40.0)).unwrap();
    h.state_mut().time = 3.0;
    h.run();
    let rect = slider_rect(&h, "Size");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    assert_eq!(s.scene.things[&ThingId(2)].params.get("radius"), None, "the plain value is left alone");
    let keys = &s.scene.tracks[&size].keys;
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert_eq!(keys[1].time, 3.0);
    assert!(matches!(keys[1].value, Value::Number(r) if r > 100.0), "{:?}", keys[1].value);
    assert!(s.inspector.keyed_edit, "the studio pauses on this, so the drag keys one moment");
}

#[test]
fn a_card_can_be_removed_and_added_back() {
    let mut h = harness(Some(ThingId(2)));
    let glow = Address::on(ThingId(2), SlotId::Look, BALL_GLOW);
    h.state_mut().scene.set_key(&bpe_kit::kit().registry, &glow, 1.0, Value::Number(0.5)).unwrap();
    h.run();
    h.get_by_label("Remove Look").click();
    h.run();
    assert!(!h.state().scene.things[&ThingId(2)].slots.contains_key(&SlotId::Look));
    assert!(!h.state().scene.tracks.contains_key(&glow), "the card's keys go with it");
    h.get_by_label("+ Add card").click();
    h.run();
    h.get_by_label("Look").click();
    h.run();
    let card = &h.state().scene.things[&ThingId(2)].slots[&SlotId::Look];
    assert_eq!((card.kind.as_str(), card.layers.len()), ("look.layers", 1), "a fresh look: its Body alone");
}

#[test]
fn remove_and_add_reach_every_selected_thing() {
    let mut h = harness(Some(ThingId(2)));
    let other = {
        let s = h.state_mut();
        let other = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "balls", ThingId::ROOT).unwrap();
        s.selection.extra.insert(other);
        s.resolved = resolve(&s.scene, &s.kit.registry);
        other
    };
    h.run();
    h.get_by_label("Remove Look").click();
    h.run();
    let has_look = |h: &Harness<'_, State>, t: ThingId| h.state().scene.things[&t].slots.contains_key(&SlotId::Look);
    assert!(!has_look(&h, ThingId(2)) && !has_look(&h, other));
    h.get_by_label("+ Add card").click();
    h.run();
    h.get_by_label("Look").click();
    h.run();
    assert!(has_look(&h, ThingId(2)) && has_look(&h, other));
}

/// Drags the first `role` control `label` names by `dx` with the left button.
fn drag_by(h: &mut Harness<'_, State>, role: Role, label: &str, dx: f32) {
    let from = h.get_all_by_role_and_label(role, label).next().unwrap().rect().center();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(from);
    h.run();
    h.event(press(from, true));
    h.step();
    for k in 1..=10 {
        h.event(egui::Event::PointerMoved(from + egui::vec2(dx * k as f32 / 10.0, 0.0)));
        h.step();
    }
    h.event(press(from + egui::vec2(dx, 0.0), false));
    h.run();
}

#[test]
fn with_the_grid_snapping_position_and_rotation_land_on_it() {
    let kit = bpe_kit::kit();
    let scene = bpe_kit::new_scene(&kit.registry);
    let resolved = resolve_scene(&scene, &kit.registry);
    let mut selection = Selection::default();
    selection.set(ThingId(2));
    let state = State { inspector: Inspector::default(), scene, kit, resolved, selection, time: 0.0 };
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 4000.0))
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(120)
        .allow_missing_glyphs()
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, s: &mut State| {
                let snap = crate::setting_snap::SettingSnap { length: 60.0, angle: 15.0 };
                crate::setting_snap::put(ui.ctx(), Some(snap));
                if show(ui, &mut s.inspector, &mut s.scene, &s.kit, &s.resolved, &s.selection, s.time) {
                    s.resolved = resolve_scene(&s.scene, &s.kit.registry);
                }
            },
            state,
        );
    h.run();
    let before = h.state().scene.things[&ThingId(2)].transform;
    drag_by(&mut h, Role::SpinButton, "Position", 80.0);
    let t = h.state().scene.things[&ThingId(2)].transform;
    assert_ne!(t.position.x, before.position.x, "it moved");
    assert_eq!(t.position.x % 60.0, 0.0, "on a grid point: {}", t.position.x);
    drag_by(&mut h, Role::SpinButton, "Rotation", 50.0);
    let degrees = h.state().scene.things[&ThingId(2)].transform.rotation.to_degrees();
    assert!(degrees.abs() > 1.0, "it turned");
    assert!((degrees / 15.0 - (degrees / 15.0).round()).abs() < 1e-3, "on a 15° step: {degrees}");
}

#[test]
fn right_dragging_a_position_box_moves_nothing() {
    let mut h = harness(Some(ThingId(2)));
    let before = h.state().scene.clone();
    let rect = h.get_all_by_role_and_label(Role::SpinButton, "Position").next().unwrap().rect();
    let (from, to) = (rect.center(), rect.center() + egui::vec2(80.0, 0.0));
    h.hover_at(from);
    h.event(egui::Event::PointerButton {
        pos: from,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: to,
        button: PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
    assert_eq!(h.state().scene, before);
}

#[test]
fn add_slot_lists_only_slots_the_kind_lacks_and_adds_a_starter() {
    let mut h = harness(Some(ThingId(2)));
    // A new ball has every card a ball starts with: trails and particles are layers of its Look.
    // Only Health (rules part 4) is left to add.
    h.get_by_label("+ Add card").click();
    h.run();
    h.get_by_label("Health").click();
    h.run();
    assert_eq!(h.state().scene.things[&ThingId(2)].slots[&SlotId::Health].kind, "health");
    assert!(h.get_by_label("+ Add card").accesskit_node().is_disabled());
    h.state_mut().scene.things.get_mut(&ThingId(2)).unwrap().slots.remove(&SlotId::Motion);
    h.run();
    h.get_by_label("+ Add card").click();
    h.run();
    assert!(h.query_all_by_label("Trail").next().is_none(), "trails are layers of the Look");
    assert!(h.query_all_by_label("Particles").next().is_none(), "particles are layers of the Look");
    assert!(h.query_all_by_label("Shader").next().is_none(), "a ball's shaders are layers of its Look");
    assert!(h.query_all_by_label("Motion").next().is_none(), "Motion is added as part of Physics");
    // The menu's Physics, not the card's header or the bar's button.
    h.get_all_by_label("Physics").last().expect("the Physics entry").click();
    h.run();
    assert_eq!(h.state().scene.things[&ThingId(2)].slots[&SlotId::Motion].kind, "motion.basic");
}

#[test]
fn a_new_balls_card_edits_straight_away() {
    let mut h = harness(Some(ThingId(2)));
    let before = h.state().scene.things[&ThingId(2)].slots[&SlotId::Motion].params.clone();
    let rect = slider_rect(&h, "Air drag");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    assert_ne!(s.scene.things[&ThingId(2)].slots[&SlotId::Motion].params, before, "the ball's own motion changed");
}

#[test]
fn typing_a_new_name_renames_the_thing() {
    let mut h = harness(Some(ThingId(2)));
    let field = h.get_by_label("Name");
    field.click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("Hero".into()));
    h.run();
    assert_eq!(h.state().scene.things[&ThingId(2)].name, "Hero");
}

#[test]
fn a_mixed_selection_only_edits_things_that_have_the_setting() {
    let mut h = harness(Some(ThingId(2)));
    {
        let s = h.state_mut();
        let c = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "balls", ThingId::ROOT).unwrap();
        s.selection.extra.extend([ThingId(1), c]);
        s.resolved = resolve(&s.scene, &s.kit.registry);
    }
    h.run();
    assert!(h.query_by_label("Editing 3 things").is_some());
    let rect = slider_rect(&h, "Size");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    let big = |id| matches!(s.scene.things[&id].params.get("radius"), Some(Value::Number(r)) if *r > 100.0);
    assert!(big(ThingId(2)) && big(ThingId(3)));
    assert!(s.scene.things[&ThingId(1)].params.get("radius").is_none(), "the shape's Size is another setting");
}

#[test]
fn a_card_edit_reaches_every_selected_thing_with_that_card() {
    let mut h = harness(Some(ThingId(1)));
    let takes_over = |t| Address::on(t, SlotId::Bounce, "takes_over");
    let (picked, other) = {
        let s = h.state_mut();
        let picked = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "shape", ThingId::ROOT).unwrap();
        let other = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "shape", ThingId::ROOT).unwrap();
        for t in [ThingId(1), picked, other] {
            s.scene.set_at(&s.kit.registry, &takes_over(t), Value::Bool(true)).unwrap();
        }
        s.selection.extra.insert(picked);
        s.resolved = resolve(&s.scene, &s.kit.registry);
        (picked, other)
    };
    h.run();
    let rect = slider_rect(&h, "Friction");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    let friction = |t| s.scene.value_at(&s.kit.registry, &Address::on(t, SlotId::Bounce, "friction"));
    assert!(matches!(friction(ThingId(1)), Some(Value::Number(f)) if f > 0.8), "{:?}", friction(ThingId(1)));
    assert_eq!(friction(picked), friction(ThingId(1)), "the other selected shape's bounce changed too");
    assert_ne!(friction(other), friction(ThingId(1)), "a shape that isn't selected is left alone");
}

#[test]
fn a_layer_edit_reaches_only_selected_balls_with_the_same_layer() {
    let mut h = harness(Some(ThingId(2)));
    let (twin, plain) = {
        let s = h.state_mut();
        // A copy has the same layers; a new ball has its Body alone.
        let twin = crate::tree::duplicate(&mut s.scene, &s.kit.registry, ThingId(2)).unwrap();
        let plain = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "balls", ThingId::ROOT).unwrap();
        s.selection.extra.extend([twin, plain]);
        s.resolved = resolve(&s.scene, &s.kit.registry);
        (twin, plain)
    };
    let plain_look = h.state().scene.card(plain, SlotId::Look).unwrap().clone();
    h.run();
    pick_layer(&mut h, "Glow");
    let rect = slider_rect(&h, "Strength");
    drag_slider(&mut h, rect, 0.9);
    let s = h.state();
    let glow = |t| s.scene.value_at(&s.kit.registry, &Address::on(t, SlotId::Look, BALL_GLOW));
    assert!(matches!(glow(ThingId(2)), Some(Value::Number(g)) if g > 1.0));
    assert_eq!(glow(twin), glow(ThingId(2)), "the copy's Glow changed too");
    assert_eq!(s.scene.card(plain, SlotId::Look), Some(&plain_look), "a ball with no Glow is left alone");
}

#[test]
fn the_attach_rows_ride_and_regroup() {
    // The tree moves things (Move into, or a drag); the Placement card hangs them off it.
    let mut scene = bpe_kit::new_scene(&bpe_kit::registry());
    scene.set_parent(ThingId(2), ThingId(1), Attach::Group).unwrap();
    let mut h = harness_of(scene, Some(ThingId(2)));
    assert_eq!(h.state().scene.things[&ThingId(2)].parent, Some(ThingId(1)));
    h.get_by_label("Rides on it").click();
    h.run();
    let s = h.state();
    assert!(
        matches!(s.scene.things[&ThingId(2)].attach, Attach::Ride { offset, turn_with_parent: true, .. } if offset == Vec2::new(0.0, -200.0)),
        "{:?}",
        s.scene.things[&ThingId(2)].attach
    );
    assert!(h.query_all_by_label("Offset").next().is_some() && h.query_all_by_label("Position").next().is_none());
    assert!(h.query_all_by_label("One ball").next().is_none(), "a shape has no balls to ride");
    h.get_by_label("Grouped").click();
    h.run();
    let s = h.state();
    assert_eq!(s.scene.things[&ThingId(2)].attach, Attach::Group);
    assert_eq!(s.scene.things[&ThingId(2)].transform.position, Vec2::new(0.0, -200.0));
}

#[test]
fn a_rider_on_balls_rides_the_group_or_one_ball_counted_from_one() {
    // The shape rides the balls (as the Placement card's Attach rows set it).
    let mut scene = bpe_kit::new_scene(&bpe_kit::registry());
    let ride = Attach::Ride { offset: Vec2::ZERO, turn_with_parent: true, item: None };
    scene.set_parent(ThingId(1), ThingId(2), ride).unwrap();
    let mut h = harness_of(scene, Some(ThingId(1)));
    assert!(h.query_all_by_label("Ball it follows").next().is_none(), "the whole group: no number");
    h.get_by_label("One ball").click();
    h.run();
    let item = |h: &Harness<'static, State>| match h.state().scene.things[&ThingId(1)].attach {
        Attach::Ride { item, .. } => item,
        Attach::Group => panic!("still riding"),
    };
    assert_eq!(item(&h), Some(0), "ball number 1 is the first ball");
    assert!(h.query_all_by_label("Ball it follows").next().is_some());
    h.get_by_label("The whole group").click();
    h.run();
    assert_eq!(item(&h), None);
}

#[test]
fn a_target_setting_has_a_picker() {
    let mut h = harness(Some(ThingId(2)));
    // The bounce card's "Which balls" target shows once the balls hit each other.
    {
        let s = h.state_mut();
        let hits = Address::on(ThingId(2), SlotId::Bounce, "hit_balls");
        s.scene.set_at(&s.kit.registry, &hits, Value::Bool(true)).unwrap();
        s.resolved = resolve(&s.scene, &s.kit.registry);
    }
    h.run();
    // Other balls starts folded, marked as holding the change.
    h.get_by_label("Other balls (changed)").click();
    h.run();
    // The picker is a button named by its row, reading "Anything" until something is picked.
    h.get_by_role_and_label(Role::Button, "Which balls").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Any").click();
    h.run();
    // The kind, not the ball's own Shape setting.
    h.get_all_by_role_and_label(Role::Button, "Shape").last().unwrap().click();
    h.run();
    let s = h.state();
    let bounce = &s.scene.things[&ThingId(2)].slots[&SlotId::Bounce];
    assert_eq!(bounce.params.get("balls_to_hit"), Some(&Value::Target(bpe_core::Target::Kind("shape".into()))));
}

#[test]
fn scene_settings_fits_the_panel() {
    // Long labels and units once pushed the number boxes past the edge, so the panel grew.
    let h = harness(Some(ThingId::ROOT));
    for n in h.get_all_by_role(Role::SpinButton) {
        assert!(n.rect().right() <= 420.0, "{:?} reaches {}", n.accesskit_node().label(), n.rect().right());
    }
}

#[test]
fn target_settings_offer_the_scene_things_and_tags() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    scene.things.get_mut(&ThingId(2)).unwrap().tags.insert("bouncers".into());
    let special = Address::on(ThingId(2), SlotId::Bounce, "special");
    scene.set_at(&reg, &special, Value::Bool(true)).unwrap();
    let mut h = harness_of(scene, Some(ThingId(2)));
    h.get_by_label("Show Against some things").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Those things").click();
    h.run();
    // The Target menu's Thing, not the jump bar's.
    h.get_all_by_label("Thing").last().expect("the Thing submenu").hover();
    h.run();
    // The header's Ball / Group switch is named Ball too.
    assert_eq!(h.query_all_by_label("Ball").count(), 2, "the ball is offered by name");
    h.get_by_label("Tagged").hover();
    h.run();
    h.get_by_label("bouncers").click();
    h.run();
    let target = h.state().scene.things[&ThingId(2)].slots[&SlotId::Bounce].params.get("special_target").cloned();
    assert_eq!(target, Some(Value::Target(bpe_core::Target::Tag("bouncers".into()))));
}

#[test]
fn variation_and_blending_start_folded_and_open_when_clicked() {
    let mut h = harness(Some(ThingId(2)));
    assert!(h.query_all_by_label("Variation").next().is_some(), "the Variation heading");
    assert!(h.query_by_label("Vary hue").is_none(), "Variation starts folded");
    h.get_all_by_label("Variation").next().unwrap().click();
    h.run();
    assert!(h.query_all_by_label("Vary hue").next().is_some(), "a click opens it");
    // It stays open after looking at another thing and coming back.
    h.state_mut().selection.set(ThingId(1));
    h.run();
    h.state_mut().selection.set(ThingId(2));
    h.run();
    assert!(h.query_all_by_label("Vary hue").next().is_some());
    // And a click on the heading folds it again.
    h.get_all_by_label("Variation").next().unwrap().click();
    h.run();
    assert!(h.query_by_label("Vary hue").is_none());
}

#[test]
fn a_folded_section_with_changes_shows_the_dot() {
    let mut h = harness(Some(ThingId(2)));
    assert!(h.query_all_by_label("Variation").next().is_some());
    assert!(h.query_by_label("Variation (changed)").is_none(), "nothing changed yet");
    assert!(h.query_by_label("Changes inside").is_none(), "no dot with defaults");
    h.state_mut().scene.card_mut(ThingId(2), SlotId::Look).unwrap().params.set("0/vary_hue", Value::Number(20.0));
    h.run();
    assert!(h.query_by_label("Variation (changed)").is_some(), "the heading says it holds changes");
    assert!(h.query_by_label("Changes inside").is_some(), "the dot is drawn");
    // Open, the rows show for themselves, so the dot goes.
    h.get_by_label("Variation (changed)").click();
    h.run();
    assert!(h.query_by_label("Changes inside").is_none());
}

#[test]
fn a_folded_section_with_a_keyframe_shows_the_dot() {
    let mut h = harness(Some(ThingId(2)));
    let wobble = Address::on(ThingId(2), SlotId::Look, "0/wobble");
    let reg = bpe_kit::registry();
    let default = h.state().scene.value_at(&reg, &wobble).unwrap();
    h.state_mut().scene.set_key(&reg, &wobble, 0.0, default).unwrap();
    h.run();
    assert!(h.query_by_label("Variation (changed)").is_some(), "a key at the default still moves the video");
    assert!(h.query_by_label("Changes inside").is_some());
}

#[test]
fn a_folded_section_with_only_a_pulse_shows_the_dot() {
    // The ball's Bounce card has a Bounce section; start it at its defaults so it starts clean.
    // The other cards go.
    let mut h = harness(Some(ThingId(2)));
    let s = h.state_mut();
    s.scene.card_mut(ThingId(2), SlotId::Bounce).unwrap().params = bpe_core::Params::default();
    s.scene.remove_slot(ThingId(2), SlotId::Motion);
    s.resolved = resolve(&s.scene, &s.kit.registry);
    h.run();
    h.get_by_label("Hide Bounce").click();
    h.run();
    assert!(h.query_by_label("Bounce (changed)").is_none(), "Bounce holds no changes yet");
    let def = bpe_kit::modules::bounce::BasicBounce::defs().iter().find(|d| d.key == "bounciness").unwrap();
    assert!(def.flags.pulse && def.group == "Bounce");
    let address = Address::on(ThingId(2), SlotId::Bounce, def.key);
    let reg = bpe_kit::registry();
    h.state_mut().scene.set_pulse(&reg, &address, bpe_core::PulseSource::Hits, Value::Number(0.25), 0.25).unwrap();
    h.run();
    assert!(h.query_by_label("Bounce (changed)").is_some(), "a pulse moves the video");
    assert!(h.query_by_label("Changes inside").is_some());
}

#[test]
fn the_header_eye_hides_and_shows_the_thing() {
    let mut h = harness(Some(ThingId(2)));
    assert!(h.state().scene.things[&ThingId(2)].enabled);
    h.get_by_label("Shown").click();
    h.run();
    assert!(!h.state().scene.things[&ThingId(2)].enabled, "the eye hides it");
    h.get_by_label("Shown").click();
    h.run();
    assert!(h.state().scene.things[&ThingId(2)].enabled, "and shows it again");
}

#[test]
fn scene_settings_sum_up_the_grade_and_open_grade_mode() {
    let reg = bpe_kit::registry();
    // No grade yet: the card says so and offers Grade mode.
    let mut h = harness_of(bpe_kit::new_scene(&reg), Some(ThingId::ROOT));
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, "Grade").is_some(), "a Grade card");
    assert!(h.query_all_by_label("No grade yet: the video shows the picture as it is drawn.").next().is_some());
    assert!(h.query_all_by_role_and_label(Role::Slider, "Brightness").next().is_none(), "the old grade is gone");
    h.get_by_label("Open in Grade mode").click();
    h.run();
    assert!(h.state().inspector.open_grade);
    // The graded sunset: on, with its Basic panel changed; the switch turns it off.
    let mut h = harness_of(bpe_kit::scenes::graded_sunset(&reg), Some(ThingId::ROOT));
    h.run();
    assert!(h.query_all_by_label("Changed: Basic.").next().is_some());
    h.query_all_by_role_and_label(Role::CheckBox, "Grade on").next().expect("the switch").click();
    h.run();
    let card = h.state().scene.card(ThingId::ROOT, SlotId::Grade).unwrap();
    assert_eq!(card.params.get("on"), Some(&Value::Bool(false)));
}

/// The kinds of the layers of the scene's Effects card, bottom first.
fn effect_kinds(s: &State) -> Vec<String> {
    s.scene.things[&ThingId::ROOT].slots[&SlotId::Shader].layers.iter().map(|l| l.kind.clone()).collect()
}

#[test]
fn the_effects_card_lists_its_effects_and_adds_them_from_its_menu() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    bpe_kit::fill_slot(&mut scene, &reg, ThingId::ROOT, SlotId::Shader).unwrap();
    assert_eq!(scene.things[&ThingId::ROOT].slots[&SlotId::Shader].kind, bpe_kit::modules::effects::EFFECTS);
    let mut h = harness_of(scene, Some(ThingId::ROOT));
    assert!(h.query_by_role_and_label(Role::Button, "Type").is_none(), "one kind of Effects card");
    assert!(h.query_all_by_label_contains("None yet: add an effect").next().is_some());
    h.get_by_role_and_label(Role::Button, "+ Add effect").click();
    h.run();
    h.get_all_by_label("Kaleidoscope").last().unwrap().click();
    h.run();
    assert_eq!(effect_kinds(h.state()), ["picture.kaleidoscope"]);
    // A picture effect takes the whole picture, its light or its glow.
    assert!(h.query_all_by_label("Takes").next().is_some(), "the Takes row");
    assert!(h.query_all_by_label("Mix").next().is_some(), "the Mix row");
    h.get_by_role_and_label(Role::Button, "+ Add effect").click();
    h.run();
    h.get_all_by_label("Lava").last().unwrap().click();
    h.run();
    assert_eq!(effect_kinds(h.state()), ["picture.kaleidoscope", "picture.lava"]);
    // The new one is picked: a material paints the things, and takes nothing.
    let s = h.state();
    let lava = s.scene.things[&ThingId::ROOT].slots[&SlotId::Shader].layers[1].id;
    assert_eq!(s.inspector.selected_layer.get(&ThingId::ROOT), Some(&lava));
    assert!(h.query_all_by_label("Takes").next().is_none(), "no Takes on a material");
}

#[test]
fn a_water_scene_adds_effects_but_only_the_ones_its_picture_can_feed() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "Water");
    let mut h = harness_of(scene.clone(), Some(ThingId::ROOT));
    h.get_by_role_and_label(Role::Button, "+ Add card").click();
    h.run();
    assert!(h.query_all_by_label("Effects").next().is_some(), "the Effects card is offered");
    bpe_kit::fill_slot(&mut scene, &reg, ThingId::ROOT, SlotId::Shader).unwrap();
    let mut h = harness_of(scene, Some(ThingId::ROOT));
    h.get_by_role_and_label(Role::Button, "+ Add effect").click();
    h.run();
    for shown in ["Kaleidoscope", "Thermal vision", "Own code"] {
        assert!(h.query_all_by_label(shown).next().is_some(), "{shown} is offered");
    }
    for hidden in ["Shockwaves", "Hue storm", "Ball worlds", "Lava", "Materials (paint the things)"] {
        assert!(h.query_all_by_label(hidden).next().is_none(), "{hidden} is not offered");
    }
    h.get_all_by_label("Kaleidoscope").last().unwrap().click();
    h.run();
    assert_eq!(effect_kinds(h.state()), ["picture.kaleidoscope"]);
}

#[test]
fn the_header_is_name_kind_and_shown_then_tags() {
    let h = harness(Some(ThingId(2)));
    for label in ["Name", "Shown", "Tags"] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label} is in the header");
    }
    for gone in ["Parent", "Kind"] {
        assert!(h.query_by_role_and_label(Role::Label, gone).is_none(), "{gone} is no longer a row");
    }
    // The Placement card's heading sits above its Position row.
    let heading = h.get_by_role_and_label(Role::Label, "Placement").rect();
    let position = h.get_by_role_and_label(Role::Label, "Position").rect();
    assert!(heading.top() < position.top(), "Position is under Placement");
    for row in ["Rotation", "Attach", "Stick to screen"] {
        let r = h.get_by_role_and_label(Role::Label, row).rect();
        assert!(heading.top() < r.top(), "{row} is under Placement");
    }
    // A ball's own settings sit by its Look's Ball / Group switch and under Placement: no
    // Balls card.
    assert!(h.query_by_label("Hide Balls").is_none());
    assert!(h.query_by_label_contains("Balls settings").is_none());
    // Launch speed and Z-order are under Placement.
    for row in ["Launch speed", "Z-order"] {
        let r = h.get_by_role_and_label(Role::Label, row).rect();
        assert!(heading.top() < r.top(), "{row} is under Placement");
    }
}

#[test]
fn the_camera_and_scene_settings_have_no_placement_card() {
    let root = harness(Some(ThingId::ROOT));
    assert!(root.query_by_role_and_label(Role::Label, "Placement").is_none());
    assert!(root.query_by_role_and_label(Role::Label, "Shown").is_none(), "the root has no eye");
    assert!(root.query_by_label("Hide Video").is_some(), "the root's first card keeps its title");
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    let camera = bpe_kit::add_thing(&mut scene, &reg, "camera", ThingId::ROOT).unwrap();
    let h = harness_of(scene, Some(camera));
    assert!(h.query_by_role_and_label(Role::Label, "Placement").is_none());
    assert!(h.query_by_role_and_label(Role::Label, "Stick to screen").is_none());
    assert!(h.query_all_by_label("Shown").next().is_some(), "the camera can still be hidden");
}

#[test]
fn the_placement_card_folds_away() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_label("Hide Placement").click();
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, "Rotation").is_none());
    assert!(h.state().inspector.collapsed.contains(&(ThingId(2), None, "placement")));
    h.get_by_label("Show Placement").click();
    h.run();
    assert!(h.query_by_role_and_label(Role::Label, "Rotation").is_some());
}

const BAR_LABELS: [&str; 13] = [
    "Thing",
    "Look",
    "Physics",
    "Motion",
    "Bounce",
    "Shader",
    "Effects",
    "Video",
    "World",
    "Background",
    "Picture",
    "Sound",
    "Mixer",
];

/// The jump bar's buttons, in order, each with whether it is selected.
fn jump_bar(h: &Harness<'_, State>) -> Vec<(String, bool)> {
    h.get_all_by_role(Role::Button)
        .filter_map(|n| {
            let node = n.accesskit_node();
            let label = node.label()?;
            let toggled = node.toggled()?;
            BAR_LABELS.contains(&label.as_str()).then(|| (label, toggled == egui::accesskit::Toggled::True))
        })
        .collect()
}

fn the_bar_button<'h>(h: &'h Harness<'_, State>, label: &'h str) -> egui_kittest::Node<'h> {
    h.get_all_by_role_and_label(Role::Button, label)
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("the bar's button")
}

#[test]
fn slider_columns_line_up_across_cards() {
    let h = harness(Some(ThingId(2)));
    // The Look's Size, under its layer lists, and the Physics card's Gravity.
    let size = h.get_all_by_role_and_label(Role::Slider, "Size").next().unwrap().rect();
    let gravity = slider_rect(&h, "Gravity ×");
    assert!(
        (size.left() - gravity.left()).abs() <= 1.0,
        "Size starts at {}, Gravity at {}",
        size.left(),
        gravity.left()
    );
}

#[test]
fn the_header_and_placement_line_up_with_the_settings() {
    let h = harness(Some(ThingId(2)));
    let label = |l: &str| h.get_all_by_role_and_label(Role::Label, l).next().unwrap().rect().left();
    let size = label("Size");
    for row in ["Name", "Tags", "Position", "Rotation"] {
        assert!((label(row) - size).abs() <= 1.0, "{row}'s label starts at {}, Size's at {size}", label(row));
    }
    let slider = slider_rect(&h, "Size").left();
    let name = h.get_by_role_and_label(Role::TextInput, "Name").rect().left();
    let position = h.get_all_by_role_and_label(Role::SpinButton, "Position").next().unwrap().rect().left();
    let rotation = h.get_by_role_and_label(Role::SpinButton, "Rotation").rect().left();
    for (row, x) in [("Name", name), ("Position", position), ("Rotation", rotation)] {
        assert!((x - slider).abs() <= 1.0, "{row}'s field starts at {x}, Size's slider at {slider}");
    }
}

#[test]
fn the_jump_bar_lists_thing_then_the_slots_in_order() {
    let h = harness_of(bpe_kit::new_scene(&bpe_kit::registry()), Some(ThingId(2)));
    let labels: Vec<String> = jump_bar(&h).into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Thing", "Look", "Physics"]);
    assert_eq!(jump_bar(&h)[0], ("Thing".to_owned(), true), "at the top, Thing is selected");
}

#[test]
fn tags_can_be_typed_a_letter_at_a_time() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_role_and_label(Role::TextInput, "Tags").click();
    h.run();
    for letter in "red blue".chars() {
        h.get_by_role_and_label(Role::TextInput, "Tags").type_text(&letter.to_string());
        h.run();
    }
    h.key_press(egui::Key::Enter);
    h.run();
    let tags: Vec<&str> = h.state().scene.things[&ThingId(2)].tags.iter().map(String::as_str).collect();
    assert_eq!(tags, ["blue", "red"]);
}

#[test]
fn a_balls_thing_button_jumps_to_its_placement() {
    let mut h = harness_sized(bpe_kit::new_scene(&bpe_kit::registry()), Some(ThingId(2)), 600.0);
    the_bar_button(&h, "Physics").click();
    h.run();
    the_bar_button(&h, "Thing").click();
    h.run();
    let s = h.state();
    assert!(s.inspector.jump_to.is_none(), "the jump landed on a card that is drawn");
    let tops = &s.inspector.card_tops;
    let top = tops.iter().find(|(c, _)| *c == Card::Placement).expect("Placement's top").1;
    assert!(top.abs() <= 2.0, "Placement's header is at the top of the scroll area, at {top}");
    let selected: Vec<String> = jump_bar(&h).into_iter().filter(|(_, on)| *on).map(|(l, _)| l).collect();
    assert_eq!(selected, ["Thing"]);
}

#[test]
fn the_jump_bar_unfolds_and_scrolls_to_physics() {
    let mut h = harness_sized(bpe_kit::new_scene(&bpe_kit::registry()), Some(ThingId(2)), 600.0);
    h.state_mut().inspector.collapsed.insert(Card::Physics.fold_key(ThingId(2)));
    h.run();
    assert!(h.query_by_label("Show Physics").is_some(), "the Physics card starts folded");
    the_bar_button(&h, "Physics").click();
    h.run();
    let s = h.state();
    let open = !s.inspector.collapsed.contains(&Card::Physics.fold_key(ThingId(2)));
    assert!(open, "the Physics card is open");
    assert!(s.inspector.jump_to.is_none());
    let tops = &s.inspector.card_tops;
    let top = tops.iter().find(|(c, _)| *c == Card::Physics).expect("Physics' top").1;
    assert!(top.abs() <= 2.0, "Physics' header is at the top of the scroll area, at {top}");
    // The header's own rect sits just under the bar, where the scroll area starts.
    let header = h.get_by_label("Hide Physics").rect();
    let bar = the_bar_button(&h, "Thing").rect();
    assert!(header.top() > bar.bottom() && header.top() < bar.bottom() + 60.0, "{header:?} under {bar:?}");
    let selected: Vec<String> = jump_bar(&h).into_iter().filter(|(_, on)| *on).map(|(l, _)| l).collect();
    assert_eq!(selected, ["Physics"], "tops {:?} bar {:?}", h.state().inspector.card_tops, jump_bar(&h));
}

/// Scene settings with every slot it can have, so its cards run well past one screen.
#[test]
fn the_lighting_card_saves_and_deletes_lighting_scenes() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    bpe_kit::things::rig::add_rig(&mut scene, &reg, ThingId::ROOT).unwrap();
    let mut h = harness_of(scene, Some(ThingId::ROOT));
    let names =
        |s: &State| bpe_kit::modules::light_scenes::scenes_of(&s.scene).into_iter().map(|s| s.name).collect::<Vec<_>>();
    let save = |h: &mut Harness<'_, State>| {
        let add = h.get_by_label("+ Save the lights as a scene");
        add.scroll_to_me();
        add.click();
        h.run();
    };
    save(&mut h);
    save(&mut h);
    assert_eq!(names(h.state()), ["Scene 1", "Scene 2"]);
    assert!(h.query_by_label("2 scenes").is_some(), "the grid row counts them");
    let menu = h.get_by_label("Scene 1 menu");
    menu.scroll_to_me();
    menu.click();
    h.run();
    h.get_by_label("Delete").click();
    h.run();
    assert_eq!(names(h.state()), ["Scene 2"]);
}

#[test]
fn the_lighting_card_asks_for_a_final_frame() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    bpe_kit::things::rig::add_rig(&mut scene, &reg, ThingId::ROOT).unwrap();
    let mut h = harness_of(scene, Some(ThingId::ROOT));
    assert!(!h.state().inspector.final_frame_wanted);
    let button = h.get_by_label("Preview final frame");
    button.scroll_to_me();
    button.click();
    h.run();
    assert!(h.state().inspector.final_frame_wanted, "the app opens the final frame");
}

fn a_root_with_every_slot() -> Scene {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    bpe_kit::fill_slot(&mut scene, &reg, ThingId::ROOT, SlotId::Shader).unwrap();
    // The mixer is there too, but has a panel of its own, not a card here.
    bpe_kit::ensure_mixer(&mut scene, &reg);
    scene
}

/// The top of a root card's strong title.
fn heading_top(h: &Harness<'_, State>, name: &str) -> f32 {
    h.get_by_role_and_label(Role::Label, name).rect().top()
}

#[test]
fn scene_settings_shows_a_card_per_group() {
    let h = harness(Some(ThingId::ROOT));
    let mut last = f32::NEG_INFINITY;
    for name in bpe_kit::ROOT_CARDS {
        assert!(h.query_by_label(&format!("Hide {name}")).is_some(), "{name} has a fold arrow");
        let top = heading_top(&h, name);
        assert!(top > last, "{name} comes after the card before it");
        last = top;
    }
    let tops: Vec<Card> = h.state().inspector.card_tops.iter().map(|(c, _)| *c).collect();
    // Then the Grade summary (colour grading), edited in Grade mode.
    let mut want: Vec<Card> = bpe_kit::ROOT_CARDS.map(Card::Section).to_vec();
    want.push(Card::Section("Grade"));
    assert_eq!(tops, want, "the cards in order, and nothing else");
    assert!(h.query_by_label("Hide Scene settings").is_none(), "no single Scene settings card");
}

#[test]
fn the_root_jump_bar_lists_the_cards_then_the_slots() {
    let h = harness(Some(ThingId::ROOT));
    let labels: Vec<String> = jump_bar(&h).into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, bpe_kit::ROOT_CARDS);
    assert_eq!(jump_bar(&h)[0], ("Video".to_owned(), true), "at the top, Video is selected");
    assert!(h.query_by_role_and_label(Role::Button, "Thing").is_none(), "no Thing button on the root");
    assert!(h.query_by_role_and_label(Role::Button, "Scene settings").is_none());
    // Its slots follow, in the order their cards are drawn.
    let h = harness_of(a_root_with_every_slot(), Some(ThingId::ROOT));
    let labels: Vec<String> = jump_bar(&h).into_iter().map(|(l, _)| l).collect();
    let mut want: Vec<&str> = bpe_kit::ROOT_CARDS.to_vec();
    want.push("Effects");
    assert_eq!(labels, want);
}

#[test]
fn jumping_to_background_scrolls_it_to_the_top() {
    let mut h = harness_sized(a_root_with_every_slot(), Some(ThingId::ROOT), 600.0);
    the_bar_button(&h, "Background").click();
    h.run();
    let s = h.state();
    let tops = &s.inspector.card_tops;
    let top = tops.iter().find(|(c, _)| *c == Card::Section("Background")).expect("Background's top").1;
    assert!(top.abs() <= 1.0, "Background's header is at the top of the scroll area, at {top}");
    assert_eq!(selected_in_bar(&h), ["Background"]);
}

#[test]
fn a_root_card_with_no_shown_rows_still_has_its_title() {
    let kit = bpe_kit::kit();
    let scene = bpe_kit::new_scene(&kit.registry);
    let resolved = resolve_scene(&scene, &kit.registry);
    let state =
        State { inspector: Inspector::default(), scene, kit, resolved, selection: Selection::default(), time: 0.0 };
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 800.0))
        .allow_missing_glyphs()
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, s: &mut State| {
                let choices = TargetChoices::from_scene(&s.scene, &s.kit.registry);
                let thing = s.scene.things[&ThingId::ROOT].clone();
                let cx = OwnCx {
                    scene: &s.scene,
                    kit: &s.kit,
                    resolved: &s.resolved,
                    choices: &choices,
                    id: ThingId::ROOT,
                    thing: &thing,
                    time: s.time,
                    label_width: label_width(420.0),
                    applies: &|_| false,
                };
                let mut edits = Vec::new();
                root_card(ui, &mut s.inspector, &cx, "World", &mut edits);
            },
            state,
        );
    h.run();
    assert!(h.query_by_label("Hide World").is_some(), "the card keeps its fold arrow");
    assert!(h.query_by_role_and_label(Role::Label, "World").is_some(), "and its title");
    assert!(h.query_by_role_and_label(Role::Label, "Gravity").is_none(), "no rows");
    assert!(h.query_by_role_and_label(Role::Label, "Seed").is_none(), "no rows");
    assert!(h.query_all_by_role(Role::Slider).next().is_none(), "no grid row is drawn");
}

fn selected_in_bar(h: &Harness<'_, State>) -> Vec<String> {
    jump_bar(h).into_iter().filter(|(_, on)| *on).map(|(l, _)| l).collect()
}

fn wheel(h: &mut Harness<'_, State>, dy: f32) {
    h.hover_at(egui::pos2(200.0, 400.0));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

#[test]
fn a_short_last_card_stays_marked_after_jumping_to_it() {
    let mut h = harness_sized(bpe_kit::new_scene(&bpe_kit::registry()), Some(ThingId(2)), 600.0);
    // Physics with its Motion, Bounce and Growing folded is short enough not to reach the top.
    for (slot, group) in [(SlotId::Motion, "Motion"), (SlotId::Bounce, "Bounce"), (SlotId::Bounce, "Growing")] {
        h.state_mut().inspector.collapsed.insert((ThingId(2), Some(slot), group));
    }
    h.run();
    the_bar_button(&h, "Physics").click();
    h.run();
    let tops = &h.state().inspector.card_tops;
    let last = tops.iter().find(|(c, _)| *c == Card::Physics).expect("Physics' top").1;
    assert!(last > 1.0, "Physics is too short to reach the top, at {last}");
    assert_eq!(selected_in_bar(&h), ["Physics"], "the card jumped to stays marked");
    // A scroll hands the mark back to the card at the top.
    wheel(&mut h, 40.0);
    assert_ne!(selected_in_bar(&h), ["Physics"]);
    assert!(h.state().inspector.jumped.is_none());
}

#[test]
fn the_jump_bar_marks_the_card_at_the_top_while_scrolling() {
    let mut h = harness_sized(bpe_kit::new_scene(&bpe_kit::registry()), Some(ThingId(2)), 600.0);
    // Scroll down until Look's header has passed the top but Physics' hasn't.
    for _ in 0..200 {
        let tops = &h.state().inspector.card_tops;
        let top_of = |card| tops.iter().find(|(c, _)| *c == card).map(|(_, t)| *t);
        if top_of(Card::Slot(SlotId::Look)).is_some_and(|t| t < -1.0) {
            break;
        }
        h.hover_at(egui::pos2(200.0, 400.0));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    let tops = &h.state().inspector.card_tops;
    let look = tops.iter().find(|(c, _)| *c == Card::Slot(SlotId::Look)).unwrap().1;
    let physics = tops.iter().find(|(c, _)| *c == Card::Physics).unwrap().1;
    assert!(look < -1.0 && physics > 1.0, "scrolled past Look's header but not Physics': {look}, {physics}");
    let selected: Vec<String> = jump_bar(&h).into_iter().filter(|(_, on)| *on).map(|(l, _)| l).collect();
    assert_eq!(selected, ["Look"]);
}

#[test]
fn a_ball_shows_one_physics_card_with_motion_and_bounce_inside() {
    let h = harness(Some(ThingId(2)));
    let tops = &h.state().inspector.card_tops;
    assert_eq!(tops.iter().filter(|(c, _)| *c == Card::Physics).count(), 1, "one Physics card: {tops:?}");
    assert!(
        !tops.iter().any(|(c, _)| matches!(c, Card::Slot(SlotId::Motion) | Card::Slot(SlotId::Bounce))),
        "no Motion or Bounce card of their own: {tops:?}"
    );
    assert!(h.query_by_label("Hide Physics").is_some(), "the Physics card's fold arrow");
    for row in ["Gravity ×", "Bounciness"] {
        assert!(h.query_all_by_role_and_label(Role::Slider, row).next().is_some(), "{row} shows");
    }
    for heading in ["Hide Motion", "Hide Bounce", "Hide Growing", "Show Other balls", "Show Against some things"] {
        assert!(h.query_by_label(heading).is_some(), "the {heading} heading");
    }
    // Motion's settings read first.
    let gravity = slider_rect(&h, "Gravity ×").top();
    let bounciness = slider_rect(&h, "Bounciness").top();
    assert!(gravity < bounciness, "Gravity × at {gravity}, Bounciness at {bounciness}");
}

#[test]
fn removing_physics_takes_both_cards_off() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_label("Remove Physics").click();
    h.run();
    let slots = &h.state().scene.things[&ThingId(2)].slots;
    assert!(!slots.contains_key(&SlotId::Motion) && !slots.contains_key(&SlotId::Bounce));
    assert!(h.query_by_label("Hide Physics").is_none(), "no Physics card left");
}

#[test]
fn adding_physics_brings_both_back() {
    let mut h = harness(Some(ThingId(2)));
    h.get_by_label("Remove Physics").click();
    h.run();
    h.get_by_label("+ Add card").click();
    h.run();
    assert_eq!(h.query_all_by_label("Physics").count(), 1, "one Physics entry in the menu");
    h.get_by_label("Physics").click();
    h.run();
    let slots = &h.state().scene.things[&ThingId(2)].slots;
    assert_eq!(slots[&SlotId::Motion].kind, "motion.basic");
    assert_eq!(slots[&SlotId::Bounce].kind, "bounce.basic");
}

#[test]
fn a_shape_shows_bounce_settings_only() {
    let h = harness(Some(ThingId(1)));
    assert_eq!(h.state().scene.things[&ThingId(1)].kind, "shape", "the new scene's thing 1 is a shape");
    assert!(h.state().inspector.card_tops.iter().any(|(c, _)| *c == Card::Physics), "a Physics card");
    assert!(h.query_all_by_label("Takes over").next().is_some());
    assert!(h.query_all_by_role_and_label(Role::Slider, "Bounciness").next().is_none(), "only with Takes over");
    assert!(h.query_all_by_label("Gravity ×").next().is_none(), "a shape has no Motion card");
    assert!(h.query_by_label("Hide Motion").is_none());
    assert!(h.query_by_label("Hide Bounce").is_some(), "the shape's Bounce settings show");
}

#[test]
fn the_jump_bar_has_one_physics_chip() {
    let h = harness(Some(ThingId(2)));
    let labels: Vec<String> = jump_bar(&h).into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels.iter().filter(|l| *l == "Physics").count(), 1, "{labels:?}");
    assert!(!labels.iter().any(|l| l == "Motion" || l == "Bounce"), "{labels:?}");
}

#[test]
fn editing_inside_physics_edits_the_right_card() {
    let mut h = harness(Some(ThingId(2)));
    let card = |h: &Harness<'_, State>, slot| h.state().scene.things[&ThingId(2)].slots[&slot].params.clone();
    let (motion, bounce) = (card(&h, SlotId::Motion), card(&h, SlotId::Bounce));
    let rect = slider_rect(&h, "Air drag");
    drag_slider(&mut h, rect, 0.9);
    assert_ne!(card(&h, SlotId::Motion), motion, "Air drag is Motion's");
    assert_eq!(card(&h, SlotId::Bounce), bounce, "Bounce is untouched");
    let motion = card(&h, SlotId::Motion);
    let rect = slider_rect(&h, "Bounciness");
    drag_slider(&mut h, rect, 0.2);
    assert_ne!(card(&h, SlotId::Bounce), bounce, "Bounciness is Bounce's");
    assert_eq!(card(&h, SlotId::Motion), motion, "Motion is untouched");
}

#[test]
fn adding_physics_fills_every_selected_ball() {
    let mut h = harness(Some(ThingId(2)));
    {
        let s = h.state_mut();
        let other = bpe_kit::add_thing(&mut s.scene, &s.kit.registry, "balls", ThingId::ROOT).unwrap();
        s.scene.remove_slot(ThingId(2), SlotId::Bounce);
        s.scene.remove_slot(other, SlotId::Motion);
        s.scene.remove_slot(other, SlotId::Bounce);
        s.selection.extra.insert(other);
        s.resolved = resolve(&s.scene, &s.kit.registry);
    }
    h.run();
    h.get_by_label("+ Add card").click();
    h.run();
    h.get_all_by_label("Physics").last().expect("the Physics entry").click();
    h.run();
    let s = h.state();
    for t in [ThingId(2), *s.selection.extra.last().expect("the other ball")] {
        let slots = &s.scene.things[&t].slots;
        assert!(slots.contains_key(&SlotId::Motion) && slots.contains_key(&SlotId::Bounce), "{t:?}");
    }
}

/// A blank scene with one Text, selected.
fn text_harness() -> (Harness<'static, State>, ThingId) {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    let id = bpe_kit::add_thing(&mut scene, &reg, bpe_kit::things::text::KIND, ThingId::ROOT).unwrap();
    (harness_of(scene, Some(id)), id)
}

fn text_settings(h: &Harness<'_, State>, id: ThingId) -> bpe_kit::things::text::TextSettings {
    bpe_kit::things::text::TextSettings::from_params(&h.state().scene.things[&id].params)
}

fn font_file(name: &str) -> Vec<u8> {
    std::fs::read(bpe_kit::text::fonts::repo_fonts_dir().join(name)).unwrap()
}

#[test]
fn typing_in_the_words_box_changes_the_words() {
    let (mut h, id) = text_harness();
    let words = h.get_by_role_and_label(Role::MultilineTextInput, "Words");
    words.click();
    h.run();
    h.get_by_role_and_label(Role::MultilineTextInput, "Words").type_text("HELLO\nWORLD");
    h.run();
    assert!(text_settings(&h, id).words.ends_with("HELLO\nWORLD"), "{:?}", text_settings(&h, id).words);
}

#[test]
fn insert_value_puts_a_value_in_the_words() {
    let (mut h, id) = text_harness();
    h.get_by_role_and_label(Role::Button, "Insert value").click();
    h.run();
    h.get_by_label("Time").click();
    h.run();
    assert!(text_settings(&h, id).words.ends_with("{time}"), "{:?}", text_settings(&h, id).words);
}

#[test]
fn a_text_shows_its_show_and_riding_rows() {
    let (h, _) = text_harness();
    for label in ["Show", "Appear", "Disappear", "Timed by", "Fast letters"] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
}

#[test]
fn the_font_picker_lists_every_group_and_picks_a_font() {
    let (mut h, id) = text_harness();
    h.get_by_role_and_label(Role::Button, "Font").click();
    h.run();
    for group in bpe_kit::text::fonts::FontGroup::ALL {
        assert!(h.query_all_by_label(group.name()).next().is_some(), "{}", group.name());
    }
    assert!(h.query_all_by_label("Bebas Neue").next().is_some());
    let antons = h.query_all_by_label("Anton").count();
    h.get_by_label("Search fonts").click();
    h.run();
    h.get_by_label("Search fonts").type_text("beb");
    h.run();
    assert_eq!(h.query_all_by_label("Anton").count(), antons - 1, "Anton is hidden");
    h.get_by_role_and_label(Role::Button, "Bebas Neue").click();
    h.run();
    assert_eq!(text_settings(&h, id).font, "Bebas Neue");
}

#[test]
fn load_font_adds_it_to_the_scene_and_uses_it() {
    let (mut h, id) = text_harness();
    let ctx = h.ctx.clone();
    let bytes = font_file("BebasNeue.ttf");
    crate::font_picker::request(&ctx, crate::font_picker::FontRequest::Load(bytes, "file".into()));
    // One frame (one undo step) both keeps the font and sets the text in it.
    h.step();
    assert!(h.state().scene.fonts.contains_key("Bebas Neue"), "named by its family");
    assert_eq!(text_settings(&h, id).font, "Bebas Neue");
    h.run();
    // Loaded fonts head the picker, each with Remove.
    h.get_by_role_and_label(Role::Button, "Font").click();
    h.run();
    assert!(h.query_by_label("Loaded").is_some());
    h.get_by_label("Remove Bebas Neue").click();
    h.run();
    assert!(h.state().scene.fonts.is_empty());
}

#[test]
fn load_font_refuses_a_file_that_is_not_a_font() {
    let (mut h, _) = text_harness();
    let before = h.state().scene.clone();
    let ctx = h.ctx.clone();
    crate::font_picker::request(&ctx, crate::font_picker::FontRequest::Load(b"not a font".to_vec(), "x".into()));
    h.run();
    assert_eq!(h.state().scene, before, "the scene is unchanged");
    assert!(h.query_by_label(crate::font_picker::NOT_A_FONT).is_some());
    let ctx = h.ctx.clone();
    crate::font_picker::request(&ctx, crate::font_picker::FontRequest::Load(Vec::new(), "empty".into()));
    h.run();
    assert_eq!(h.state().scene, before, "nor an empty file");
}

#[test]
fn a_missing_font_says_so_on_the_row() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::new_scene(&reg);
    let id = bpe_kit::add_thing(&mut scene, &reg, bpe_kit::things::text::KIND, ThingId::ROOT).unwrap();
    scene.things.get_mut(&id).unwrap().params.set("font", Value::Text("Nope".into()));
    let h = harness_of(scene, Some(id));
    assert!(h.query_by_label("Font \"Nope\" not found; showing IBM Plex Sans instead").is_some());
}

#[test]
fn the_body_of_a_text_points_at_the_words_card() {
    let (h, _) = text_harness();
    assert!(h.query_by_label("The words, font and path are in the Words card above.").is_some());
    assert!(h.query_all_by_label("Drag corners and sides in the video to mould it.").next().is_none());
}

#[test]
fn a_text_cannot_add_a_particles_layer() {
    let (h, _) = text_harness();
    assert!(h.query_all_by_label("+ Add particles").next().is_none());
    assert!(h.query_all_by_label("+ Add layer").next().is_some(), "but paint layers, yes");
}

/// A new Water scene with one thing of `kind` added and selected (`None`: its settings).
fn water_harness(kind: Option<&str>) -> Harness<'static, State> {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "");
    let selected = match kind {
        Some(bpe_kit::things::water::COURSE) => bpe_kit::things::water::course_of(&scene).expect("it has a Course"),
        Some(kind) => bpe_kit::add_thing(&mut scene, &reg, kind, ThingId::ROOT).expect("a Water thing"),
        None => ThingId::ROOT,
    };
    harness_of(scene, Some(selected))
}

fn shown(h: &Harness<'_, State>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

#[test]
fn a_water_scenes_settings_show_its_own_cards_and_none_of_the_balls() {
    let h = water_harness(None);
    // (The Grade card since part 6d: Grade mode grades a Water scene's shot.)
    for card in ["Video", "Picture", "Water", "Light", "Back", "Grade"] {
        assert!(shown(&h, card), "{card} shows");
    }
    assert!(shown(&h, "Open in Grade mode"));
    // (A Water scene has no sound: no Sound card with its beats, R5.)
    assert!(!shown(&h, "Tempo"), "no Sound card");
    for card in ["World", "Background", "Lighting", "Air", "Sound"] {
        assert!(!shown(&h, card), "{card} belongs to a Balls scene");
    }
    assert!(shown(&h, "Screens wide") && !shown(&h, "Starting look"));
    // The scene's Water, Light and Back cards are what a Water scene is: they stay.
    for card in ["Water", "Light", "Back"] {
        assert!(!shown(&h, &format!("Remove {card}")), "{card} can't be removed");
    }
}

#[test]
fn a_balls_scenes_settings_are_as_they_were() {
    let h = harness(Some(ThingId::ROOT));
    for card in bpe_kit::ROOT_CARDS {
        assert!(shown(&h, card), "{card} shows");
    }
    assert!(!shown(&h, "Screens wide"), "no Water card in a Balls scene");
}

#[test]
fn a_liquid_shows_feel_look_and_mixing_and_heat_is_not_offered_until_it_works() {
    let h = water_harness(Some(bpe_kit::things::water::LIQUID));
    let id = h.state().selection.primary.unwrap();
    for card in ["Feel", "Look", "Mixing"] {
        assert!(shown(&h, card), "{card} shows");
        assert!(!shown(&h, &format!("Remove {card}")), "{card} is what a Liquid is");
    }
    assert!(shown(&h, "Thickness"));
    assert!(!shown(&h, "Position") && !shown(&h, "Attach"), "a Liquid is not at a place");
    // Heat does nothing yet (R5): not offered, so the Liquid has every card it can add.
    assert!(h.get_by_label("+ Add card").accesskit_node().is_disabled());
    // A saved scene's Heat card loads, is kept and isn't shown.
    let mut scene = h.state().scene.clone();
    let reg = bpe_kit::registry();
    bpe_kit::fill_slot(&mut scene, &reg, id, SlotId::Heat).unwrap();
    let h = harness_of(scene, Some(id));
    assert!(h.state().scene.things[&id].slots.contains_key(&SlotId::Heat), "kept");
    assert!(!shown(&h, "Heat") && !shown(&h, "Temperature"), "not shown");
}

#[test]
fn a_cards_title_is_not_repeated_by_its_first_heading() {
    // A Pour's card is titled Pour and its settings' group is Pour too: one heading.
    let h = water_harness(Some(bpe_kit::things::water::POUR));
    // (A heading's fold arrow is "Hide" and its name: the card's own, and no group's under it.)
    assert_eq!(h.query_all_by_label("Hide Pour").count(), 1, "the card's title only");
    assert!(shown(&h, "Width"), "its settings show under it");
    // The scene's Light card keeps its own second group's heading.
    let h = water_harness(None);
    assert!(shown(&h, "Quality"), "a different group keeps its heading");
}

#[test]
fn use_a_liquid_sets_every_selected_liquid() {
    use bpe_kit::modules::water::{FeelCard, ReadyLiquid, WaterLook};
    use bpe_kit::things::water::{LIQUID, POUR};
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "");
    let first = bpe_kit::add_thing(&mut scene, &reg, LIQUID, ThingId::ROOT).unwrap();
    let second = bpe_kit::add_thing(&mut scene, &reg, LIQUID, ThingId::ROOT).unwrap();
    let pour = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    scene.things.get_mut(&second).unwrap().name = "River".into();
    let pour_before = scene.things[&pour].clone();
    let mut h = harness_of(scene, Some(first));
    h.state_mut().selection.toggle(second);
    h.state_mut().selection.toggle(pour);
    h.run();
    assert!(!h.state().inspector.own_step);
    h.get_by_label("Use a liquid…").click();
    h.run();
    h.get_by_label("Honey").click();
    h.run();
    let s = h.state();
    let honey = ReadyLiquid::Honey.row();
    for id in [first, second] {
        let card = |slot: SlotId| &s.resolved.things[&id].slots[&slot].params;
        assert_eq!(FeelCard::from_params(card(SlotId::Feel)), honey.feel, "{id:?} flows like honey");
        assert_eq!(WaterLook::from_params(card(SlotId::Look)).colour, honey.look.colour, "and is its colour");
    }
    assert_eq!(s.scene.things[&first].name, "Honey");
    assert_eq!(s.scene.things[&second].name, "River", "a name the person typed stays");
    assert_eq!(s.scene.things[&pour], pour_before, "a selected Pour is left alone");
    assert!(s.inspector.own_step, "an undo step of its own");
}

#[test]
fn only_a_liquid_offers_use_a_liquid() {
    let h = water_harness(Some(bpe_kit::things::water::LIQUID));
    assert!(shown(&h, "Use a liquid…"));
    for kind in [Some(bpe_kit::things::water::POUR), Some(bpe_kit::things::water::COURSE), None] {
        let h = water_harness(kind);
        assert!(!shown(&h, "Use a liquid…"), "{kind:?}");
    }
}

#[test]
fn a_pour_has_a_place_and_a_turn_and_nothing_to_ride() {
    let h = water_harness(Some(bpe_kit::things::water::POUR));
    assert!(shown(&h, "Position") && shown(&h, "Rotation"));
    assert!(!shown(&h, "Attach") && !shown(&h, "Stick to screen"));
    assert!(shown(&h, "Rate"), "its Pour card");
    // Its Liquid picks from a Water scene's kinds only.
    let kinds = TargetChoices::from_scene(&h.state().scene, &h.state().kit.registry).kinds;
    assert!(kinds.iter().any(|(id, _)| id == bpe_kit::things::water::LIQUID));
    assert!(!kinds.iter().any(|(id, _)| id == "balls" || id == "shape" || id == "text"));
}

#[test]
fn the_course_shows_its_rock_and_no_placement() {
    let h = water_harness(Some(bpe_kit::things::water::COURSE));
    assert!(shown(&h, "Rock"));
    assert!(!shown(&h, "Position") && !shown(&h, "Rotation") && !shown(&h, "Attach"));
}

#[test]
fn nothing_follows_sound_light_or_health_in_a_water_scene() {
    let mut h = water_harness(Some(bpe_kit::things::water::LIQUID));
    menu_of(&mut h, "Thickness");
    assert!(shown(&h, "Create Keyframe"), "the menu is open");
    for item in ["Follow sound", "Follow light", "Follow health"] {
        assert!(!shown(&h, item), "{item} is not offered");
    }
}

#[test]
fn finding_a_setting_in_a_water_scene_looks_through_its_cards() {
    let mut h = water_harness(None);
    find(&mut h, "screens");
    assert!(shown(&h, "Screens wide") && shown(&h, "Screens tall"));
    let mut h = water_harness(None);
    find(&mut h, "gravity");
    assert!(shown(&h, "Gravity") && shown(&h, "Water"), "the Water card's gravity");
    assert!(!shown(&h, "Scene settings"), "not the balls' World, which a Water scene doesn't offer");
}

/// A Water Bucket made Driven turns on a pin and catches liquid in the same step (part 5c), a Gate
/// slides; a setting the card already holds stays as it is.
#[test]
fn a_piece_made_driven_takes_its_kinds_ready_settings() {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "Ready");
    let piece = |scene: &mut Scene, kind: &str| {
        let id = bpe_kit::add_thing(scene, &reg, bpe_kit::things::water::PIECE, ThingId::ROOT).unwrap();
        scene.card_mut(id, SlotId::Form).unwrap().params.set("piece", Value::Choice(kind.into()));
        id
    };
    let bucket = piece(&mut scene, "bucket");
    let gate = piece(&mut scene, "gate");
    scene.card_mut(gate, SlotId::Moves).unwrap().params.set("travel_to", Value::Number(40.0));
    let mut inspector = Inspector::default();
    let driven = || vec![edits::Edit::SetSlot(SlotId::Moves, "moves".into(), Value::Choice("driven".into()))];
    for id in [bucket, gate] {
        assert!(edits::apply(&mut scene, &reg, &mut inspector, (id, &[id]), (0.0, None), driven()));
    }
    let moves = |id: ThingId| scene.things[&id].slots[&SlotId::Moves].params.clone();
    let b = moves(bucket);
    assert_eq!(b.get("joint"), Some(&Value::Choice("pin".into())));
    assert_eq!(b.get("catches"), Some(&Value::Bool(true)));
    let g = moves(gate);
    assert_eq!(g.get("joint"), Some(&Value::Choice("slide".into())));
    assert_eq!(g.get("travel_from"), Some(&Value::Number(-200.0)));
    assert_eq!(g.get("travel_to"), Some(&Value::Number(40.0)), "its own Travel stays");
    // (A piece already Driven, picked with another and made Driven again, keeps what it was set to.)
    scene.card_mut(bucket, SlotId::Moves).unwrap().params.remove("catches");
    assert!(edits::apply(&mut scene, &reg, &mut inspector, (gate, &[gate, bucket]), (0.0, None), driven()));
    assert_eq!(scene.things[&bucket].slots[&SlotId::Moves].params.get("catches"), None, "Catches stays off");
}

/// A Water scene with a Lamp at the middle (and a room carved round it when `room`), and the Lamp.
fn lamp_scene(room: bool) -> (Scene, ThingId) {
    use bpe_kit::things::water::{LAMP, course_of, new_water_scene};
    let reg = bpe_kit::registry();
    let mut scene = new_water_scene(&reg, "");
    let lamp = bpe_kit::add_thing(&mut scene, &reg, LAMP, ThingId::ROOT).unwrap();
    if room {
        let course = course_of(&scene).unwrap();
        let dot = bpe_core::Stroke { points: vec![[0.0, 0.0]], size: 400.0, strength: 1.0, ..Default::default() };
        let card = scene.things.get_mut(&course).unwrap().slots.get_mut(&SlotId::Form).unwrap();
        card.params.set("carved", Value::Strokes(bpe_core::Strokes { list: vec![dot] }));
    }
    (scene, lamp)
}

#[test]
fn a_lamp_in_rock_says_it_lights_nothing() {
    let (scene, lamp) = lamp_scene(false);
    assert!(shown(&harness_of(scene, Some(lamp)), water_lamp::IN_ROCK), "all rock round it");
    let (scene, lamp) = lamp_scene(true);
    assert!(!shown(&harness_of(scene, Some(lamp)), water_lamp::IN_ROCK), "in the room");
}

#[test]
fn dim_the_room_dims_it_only_when_pressed() {
    let (mut scene, lamp) = lamp_scene(true);
    let reg = bpe_kit::registry();
    let second = bpe_kit::add_thing(&mut scene, &reg, bpe_kit::things::water::LAMP, ThingId::ROOT).unwrap();
    let ambient = |h: &Harness<'_, State>| {
        let card = &h.state().resolved.things[&ThingId::ROOT].slots[&SlotId::WaterLight].params;
        bpe_kit::modules::water::WaterLightCard::from_params(card).ambient
    };
    // Only on the scene's first lamp.
    let h = harness_of(scene.clone(), Some(second));
    assert!(!shown(&h, water_lamp::DIM_THE_ROOM));
    let mut h = harness_of(scene, Some(lamp));
    assert!(shown(&h, water_lamp::FULLY_LIT) && shown(&h, water_lamp::DIM_THE_ROOM));
    assert_eq!(ambient(&h), 1.0, "nothing changes until it is pressed");
    h.get_by_label(water_lamp::DIM_THE_ROOM).click();
    h.run();
    assert_eq!(ambient(&h), 0.25);
    assert!(h.state().inspector.own_step, "an undo step of its own");
    assert!(!shown(&h, water_lamp::DIM_THE_ROOM), "the room is dim now");
}

#[test]
fn a_water_lamp_has_no_rotation() {
    let h = water_harness(Some(bpe_kit::things::water::LAMP));
    assert!(shown(&h, "Aim"), "its Lamp card");
    assert!(!shown(&h, "Rotation"), "it is pointed by its Aim");
}

#[test]
fn a_flow_preset_sets_every_selected_pour_as_its_own_undo_step() {
    use bpe_kit::modules::water::{PourCard, PourPreset};
    use bpe_kit::things::water::POUR;
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "");
    let first = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    let second = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    // A Rain picked with them keeps its Width: it is the rain's span.
    let rain = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    scene.set_at(&reg, &Address::on(rain, SlotId::Main, "kind"), Value::Choice("rain".into())).unwrap();
    // The first's Width has keys: the preset keys it at the playhead.
    let width = Address::on(first, SlotId::Main, "width");
    scene.set_key(&reg, &width, 0.0, Value::Number(40.0)).unwrap();
    scene.set_key(&reg, &width, 5.0, Value::Number(10.0)).unwrap();
    let mut h = harness_of(scene, Some(first));
    h.state_mut().selection.toggle(second);
    h.state_mut().selection.toggle(rain);
    h.run();
    assert!(shown(&h, water_pour::FLOW), "a Tap has the row");
    assert!(!h.state().inspector.own_step);
    h.get_by_label("Hose").click();
    h.run();
    let s = h.state();
    let (w, sp, r) = PourPreset::Hose.numbers();
    for id in [first, second] {
        let c = PourCard::from_params(&s.resolved.things[&id].slots[&SlotId::Main].params);
        assert_eq!((c.speed, c.rate), (sp, r), "{id:?}");
    }
    let second_card = PourCard::from_params(&s.resolved.things[&second].slots[&SlotId::Main].params);
    assert_eq!(second_card.width, w);
    let rain_card = PourCard::from_params(&s.resolved.things[&rain].slots[&SlotId::Main].params);
    assert_eq!(rain_card.width, PourCard::default().width, "not a Tap: left alone");
    assert!(s.scene.keyed(&width), "still keyed");
    assert_eq!(s.scene.value_at_time(&reg, &width, 0.0), Some(Value::Number(f64::from(w))), "keyed at the playhead");
    assert_eq!(s.scene.value_at_time(&reg, &width, 5.0), Some(Value::Number(10.0)), "its other key stays");
    assert!(s.inspector.own_step, "an undo step of its own");
}

#[test]
fn only_a_tap_shows_the_flow_presets() {
    use bpe_kit::things::water::POUR;
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "");
    let pour = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    scene.set_at(&reg, &Address::on(pour, SlotId::Main, "kind"), Value::Choice("rain".into())).unwrap();
    assert!(!shown(&harness_of(scene, Some(pour)), water_pour::FLOW), "a Rain has no Rate");
    for kind in [Some(bpe_kit::things::water::DRAIN), Some(bpe_kit::things::water::LIQUID), None] {
        assert!(!shown(&water_harness(kind), water_pour::FLOW), "{kind:?}");
    }
}

#[test]
fn a_water_scenes_length_takes_the_pours_that_ran_to_its_end_along() {
    use bpe_kit::things::water::POUR;
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::water::new_water_scene(&reg, "");
    let to_end = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    bpe_kit::things::water::start_by_hand(&mut scene, &reg, to_end);
    let early = bpe_kit::add_thing(&mut scene, &reg, POUR, ThingId::ROOT).unwrap();
    let stops = |id| Address::on(id, SlotId::Main, "stops");
    scene.set_at(&reg, &stops(early), Value::Number(12.0)).unwrap();
    let mut inspector = Inspector::default();
    let root = ThingId::ROOT;
    // One drag of the Length, from 20 down past the early pour's end and up to 30.
    for length in [16.0, 12.0, 8.0, 12.0, 30.0] {
        let edit = vec![Edit::SetOwn("duration".into(), Value::Number(length))];
        assert!(edits::apply(&mut scene, &reg, &mut inspector, (root, &[root]), (0.0, None), edit));
    }
    assert_eq!(scene.value_at_time(&reg, &stops(to_end), 0.0), Some(Value::Number(30.0)), "ran to the end: still does");
    assert_eq!(scene.value_at_time(&reg, &stops(early), 0.0), Some(Value::Number(12.0)), "passed over: stays");
}

/// A new Army scene with one Blue spearmen squad, and what is selected (`None`: the squad).
fn army_harness(root: bool) -> Harness<'static, State> {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::army::new_army_scene(&reg, "");
    let squad = bpe_kit::things::army::add_squad(
        &mut scene,
        &reg,
        bpe_army::Side::Blue,
        bpe_army::Kind::Spearmen,
        9,
        3,
        Vec2::ZERO,
    )
    .unwrap();
    harness_of(scene, Some(if root { ThingId::ROOT } else { squad }))
}

#[test]
fn the_inspector_shows_only_what_an_army_scene_has() {
    // A squad: its place, and its Squad card, which stays.
    let h = army_harness(false);
    for row in ["Position", "Squad", "Side", "Kind", "Wide", "Deep", "Keeps ranks"] {
        assert!(shown(&h, row), "{row} shows");
    }
    for row in ["Rotation", "Attach", "Stick to screen", "Z-order", "Remove Squad", "Look", "Motion"] {
        assert!(!shown(&h, row), "{row} is not a squad's");
    }
    // The scene: the video, the picture and the battle, which stays.
    let mut h = army_harness(true);
    for card in ["Video", "Picture", "Battle", "Luck", "Squads can run away"] {
        assert!(shown(&h, card), "{card} shows");
    }
    for card in ["Sound", "World", "Background", "Grade", "Remove Battle", "Open in Grade mode"] {
        assert!(!shown(&h, card), "{card} is not an Army scene's");
    }
    // Nothing in it is keyed: the battle plays out on its own.
    menu_of(&mut h, "Bloom");
    assert!(h.query_by_label("Copy Value").is_some(), "the menu is open");
    assert!(h.query_by_label("Create Keyframe").is_none_or(|n| n.accesskit_node().is_disabled()));
    let def = bpe_kit::SceneSettings::defs().iter().find(|d| d.key == "bloom").unwrap();
    let scene = &h.state().scene;
    assert!(!mark_for(scene, def, &Address::own(ThingId::ROOT, "bloom")).can_key);
}

/// The new Sand scene, with what is selected: the root, its Sand or its Spout.
fn sand_harness(kind: &str) -> Harness<'static, State> {
    let reg = bpe_kit::registry();
    let scene = bpe_kit::things::sand::new_sand_scene(&reg, "");
    let id = scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap_or(ThingId::ROOT);
    harness_of(scene, Some(id))
}

#[test]
fn the_inspector_shows_only_what_a_sand_scene_has() {
    // The scene: the video and the Sand world, which stays; no picture and no grading yet.
    let mut h = sand_harness("scene");
    for card in ["Video", "Sand world", "Gravity", "Slow motion", "Draft"] {
        assert!(shown(&h, card), "{card} shows");
    }
    for card in ["Picture", "Sound", "World", "Background", "Grade", "Open in Grade mode", "Remove Sand world"] {
        assert!(!shown(&h, card), "{card} is not a Sand scene's");
    }
    // Its settings can be keyed (unlike an Army scene's).
    menu_of(&mut h, "Gravity");
    assert!(h.query_by_label("Create Keyframe").is_some_and(|n| !n.accesskit_node().is_disabled()));
    // A Sand: its Grains, Feel and Colour, which stay; it has no place.
    let h = sand_harness(bpe_kit::things::sand::SAND);
    for row in ["Grains", "Feel", "Colour", "Grain size"] {
        assert!(shown(&h, row), "{row} shows");
    }
    for row in ["Position", "Remove Grains", "Remove Feel", "Remove Colour", "Look", "Motion"] {
        assert!(!shown(&h, row), "{row} is not a Sand's");
    }
    // A Spout: its place (no turn, no riding) and its Spout card.
    let h = sand_harness(bpe_kit::things::sand::SPOUT);
    for row in ["Position", "Spout", "Rate"] {
        assert!(shown(&h, row), "{row} shows");
    }
    for row in ["Rotation", "Attach", "Remove Spout"] {
        assert!(!shown(&h, row), "{row} is not a Spout's");
    }
}

/// The new Light scene with a Volume added, and what is selected: the root, its Light, its Piece or the Volume.
fn light_harness(kind: &str) -> Harness<'static, State> {
    let reg = bpe_kit::registry();
    let mut scene = bpe_kit::things::light_table::new_light_scene(&reg, "");
    bpe_kit::add_thing(&mut scene, &reg, bpe_kit::things::light_table::VOLUME, ThingId::ROOT).unwrap();
    let id = scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap_or(ThingId::ROOT);
    harness_of(scene, Some(id))
}

#[test]
fn the_inspector_shows_light_cards() {
    use bpe_kit::things::light_table::{PIECE, SOURCE, VOLUME};
    // The scene: the video, the table's walls, the air and the engine, which stay; no picture and no grading yet.
    let h = light_harness("scene");
    for card in ["Video", "Table", "Air", "Engine", "Left wall", "Haze", "Bounces"] {
        assert!(shown(&h, card), "{card} shows");
    }
    for card in ["Picture", "Sound", "World", "Background", "Grade", "Open in Grade mode", "Remove Table"] {
        assert!(!shown(&h, card), "{card} is not a Light scene's");
    }
    // A Light: its place and turn (no riding), its Source and Spectrum.
    let h = light_harness(SOURCE);
    for row in ["Position", "Rotation", "Source", "Spectrum", "Type", "Width", "Brightness", "Colour"] {
        assert!(shown(&h, row), "{row} shows");
    }
    for row in ["Attach", "Stick to screen", "Z-order", "Remove Source", "Look", "Motion", "Size", "Wavelength"] {
        assert!(!shown(&h, row), "{row} is not a white beam's");
    }
    // A Piece: its Shape and Material; a Volume: its Shape and Medium.
    let h = light_harness(PIECE);
    for row in ["Shape", "Material", "Size"] {
        assert!(shown(&h, row), "{row} shows");
    }
    assert!(!shown(&h, "Medium") && !shown(&h, "Bends"), "a flint prism has no Medium and no Bends");
    let h = light_harness(VOLUME);
    for row in ["Shape", "Medium", "Thickness", "Shows light"] {
        assert!(shown(&h, row), "{row} shows");
    }
    assert!(!shown(&h, "Material"));
}

// A Sand's knobs and Start from (Sand S2, Task 11).

/// The new Sand scene with its Sand picked.
fn a_sand() -> (Harness<'static, State>, ThingId) {
    let h = sand_harness(bpe_kit::things::sand::SAND);
    let sand = h.state().selection.primary.unwrap();
    (h, sand)
}

/// The Sand's Grains and Feel cards as they resolve.
fn sand_cards(s: &State, sand: ThingId) -> (bpe_kit::modules::sand::GrainsCard, bpe_kit::modules::sand::FeelCard) {
    let slots = &s.resolved.things[&sand].slots;
    (
        bpe_kit::modules::sand::GrainsCard::from_params(&slots[&SlotId::Grains].params),
        bpe_kit::modules::sand::FeelCard::from_params(&slots[&SlotId::SandFeel].params),
    )
}

#[test]
fn a_sand_shows_its_knobs_with_ends_and_readouts() {
    let (h, _) = a_sand();
    let words = [
        ("fine", "rocks", "Sand, 3.0 px"),
        ("even", "mixed", "2.5 to 3.7 px"),
        ("round", "jagged", "round"),
        ("slippery", "grippy", "friction 0.60"),
        ("rolls", "holds", "rolling resistance 0.45"),
        ("dead", "bouncy", "restitution 0.20"),
    ];
    for (low, high, readout) in words {
        assert!(shown(&h, low) && shown(&h, high), "{low} / {high}");
        assert!(shown(&h, readout), "{readout}");
    }
    // Not on other things' sliders.
    let h = harness(Some(ThingId(2)));
    assert!(!shown(&h, "slippery") && !shown(&h, "friction 0.60"));
}

#[test]
fn start_from_sets_the_six_knobs_in_one_undo() {
    use bpe_kit::modules::sand::{preset_cards, preset_of};
    use bpe_sand::Preset;
    let (mut h, sand) = a_sand();
    assert!(shown(&h, sand_presets::START_FROM));
    assert_eq!(preset_of(&sand_cards(h.state(), sand).0, &sand_cards(h.state(), sand).1), Some(Preset::BeachSand));
    assert!(!h.state().inspector.own_step);
    h.get_by_label("Rocky").click();
    h.run();
    let (grains, feel) = sand_cards(h.state(), sand);
    assert_eq!((grains.size, feel.grip), (45.0, 0.7));
    assert_eq!((grains, feel), preset_cards(Preset::Rocky), "all six knobs");
    assert!(h.state().inspector.own_step, "an undo step of its own");
}

#[test]
fn grain_size_slides_on_a_log_scale() {
    let (mut h, sand) = a_sand();
    let rect = slider_rect(&h, "Grain size");
    drag_slider(&mut h, rect, 0.5);
    let size = sand_cards(h.state(), sand).0.size;
    assert!((8.0..12.5).contains(&size), "the middle of 1 to 100 px on a log scale is about 10 px: {size}");
    // Size mix stays even.
    let rect = slider_rect(&h, "Size mix");
    drag_slider(&mut h, rect, 0.5);
    let mix = sand_cards(h.state(), sand).0.mix;
    assert!((5.0..6.0).contains(&mix), "Size mix slides evenly: {mix}");
}

#[test]
fn a_light_piece_picks_its_material_from_the_list() {
    use bpe_core::Choice;
    use bpe_kit::modules::light_table::{LightMaterial, MaterialCard};
    let reg = bpe_kit::registry();
    let scene = bpe_kit::things::light_table::new_light_scene(&reg, "");
    let piece = bpe_kit::things::light_table::PIECE;
    let prism = scene.order.iter().copied().find(|id| scene.things[id].kind == piece).unwrap();
    let mut h = harness_of(scene, Some(prism));
    assert!(shown(&h, light_material::MATERIAL));
    let card = |s: &State| MaterialCard::from_params(&s.resolved.things[&prism].slots[&SlotId::Material].params);
    let now = crate::light_mode::materials::entry_of(&card(h.state())).unwrap().name;
    h.get_by_role_and_label(Role::Button, now).click();
    h.run();
    assert!(shown(&h, "Mirrors and metal") && shown(&h, "Coatings and gratings"), "the families show");
    let gold = h.get_by_role_and_label(Role::Button, "Gold");
    gold.scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::Button, "Gold").click();
    h.run();
    assert_eq!(card(h.state()).kind, LightMaterial::Gold);
    assert!(h.state().inspector.own_step, "an undo step of its own");
    // A coloured glass sets its colour too.
    h.get_by_role_and_label(Role::Button, "Gold").click();
    h.run();
    let red = h.get_by_role_and_label(Role::Button, "Red glass");
    red.scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::Button, "Red glass").click();
    h.run();
    let red = card(h.state());
    assert_eq!((red.kind, red.colour.name()), (LightMaterial::CrownGlass, "red"));
}
