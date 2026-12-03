//! The scene tree: every thing in order with its folders and riders, selection of one or many,
//! rename, duplicate, delete, collapsing, drag and drop, a filter and a menu for adding things.

use std::collections::BTreeSet;

use crate::selection::Selection;
use crate::style;
use bpe_core::{Attach, EditError, Problem, ProblemKind, Registry, Resolved, Scene, Thing, ThingId, TrackColour};
use bpe_kit::Kit;
use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

#[derive(Default)]
pub struct Tree {
    pub filter: String,
    /// The thing whose name is being edited in place, and the text so far.
    pub renaming: Option<ThingId>,
    pub rename_text: String,
    /// The rename field takes the keyboard on its first frame.
    focus_rename: bool,
    /// Things whose children are folded away.
    pub collapsed: BTreeSet<ThingId>,
    /// What the clipboard holds, in a few words ("Balls"), when it holds things: the row menu's
    /// Paste names it. The studio sets it before drawing.
    pub paste_words: Option<String>,
}

#[derive(Default)]
pub struct TreeOutcome {
    pub edited: bool,
    /// Something was deleted: the first thing that went.
    pub removed: Option<ThingId>,
    /// A word for the status line about something that was refused.
    pub message: Option<String>,
    /// The thing the add menu just added.
    pub added: Option<ThingId>,
    /// Copy was picked in a row's menu: the things to copy (the row, or the whole selection when
    /// the row is part of it).
    pub copy: Option<Vec<ThingId>>,
    /// Paste was picked in this row's menu.
    pub paste: Option<ThingId>,
    /// A row was clicked to select it.
    pub picked: bool,
    /// This edit is an undo step of its own (Duplicate).
    pub separate: bool,
    /// The thing added should open on its Looks tab ("More looks…").
    pub looks: bool,
}

/// Where a dragged row is let go over another row.
#[derive(Clone, Debug, PartialEq)]
pub enum Drop {
    /// Just above the row, as its sibling.
    Before,
    /// Onto the row: into it, grouped or riding.
    Into(Attach),
    /// Just below the row, as its sibling.
    After,
}

enum Action {
    Select(ThingId, Modifiers),
    StartRename(ThingId),
    Rename(ThingId, String),
    Toggle(ThingId),
    /// A Light scene's thing locked on the stage, or unlocked.
    Lock(ThingId),
    Collapse(ThingId, bool),
    Duplicate(ThingId),
    Copy(ThingId),
    Paste(ThingId),
    Delete(Vec<ThingId>),
    /// Delete this row: with everything else selected when the row is part of the selection.
    DeleteRow(ThingId),
    Add(&'static str),
    /// A thing of this kind wearing a ready-made look.
    AddWithLook(&'static str, &'static str),
    /// A plain thing of this kind, opened on its Looks tab.
    AddForLooks(&'static str),
    /// A light of this kind: inside a selected Balls, Emitter or Shape thing it rides on it.
    AddLight(bpe_kit::things::light::LightType),
    /// A Particles thing with this starting look: inside a selected Balls, Emitter or Shape thing
    /// it can ride on it.
    AddParticles(bpe_kit::things::particles::looks::Look),
    /// An Empty Particles thing inside the selected one, born from its particles.
    AddFed(ThingId),
    /// A Text with this starting look.
    AddText(bpe_kit::things::text::looks::Look),
    /// A folder around this row, or around the whole selection when the row is part of it.
    MakeFolder(ThingId),
    Folder(Vec<ThingId>),
    /// How the thing hangs off the parent it already has.
    Attach(ThingId, Attach),
    /// Ride on another thing, keeping the place on screen.
    AttachTo(ThingId, ThingId),
    /// Move under another thing, hanging off it the way it hangs off its parent now.
    MoveInto(ThingId, ThingId),
    Drop(ThingId, ThingId, Drop),
    /// Give the thing another track colour.
    Colour(ThingId, TrackColour),
}

/// Into a selected folder, beside any other selected thing, or under Scene settings: where the add menu puts a
/// new thing.
fn add_parent(scene: &Scene, selection: &Selection) -> ThingId {
    selection
        .primary
        .and_then(|s| scene.things.get(&s))
        .and_then(|t| if t.kind == "folder" { Some(t.id) } else { t.parent })
        .unwrap_or(ThingId::ROOT)
}

/// The add menu's entry for a kind that wears ready-made looks: a submenu of Plain, the favourite looks (each with
/// its two colours) and More looks….
fn with_looks(ui: &mut Ui, kind: &dyn bpe_core::ThingKind) -> Option<Action> {
    let mut action = None;
    let id = kind.id();
    ui.menu_button(kind.name(), |ui| {
        ui.set_min_width(150.0);
        if ui.button("Plain").on_hover_text(kind.help()).clicked() {
            action = Some(Action::Add(id));
            ui.close();
        }
        ui.separator();
        for look in bpe_kit::ready_looks::favourites(id) {
            let button = egui::Button::new(look.name).min_size(egui::vec2(ui.available_width(), 0.0));
            let response = ui.add(button).on_hover_text(look.help);
            // Its two colours at the right end, so the menu shows what each look is.
            let r = response.rect;
            let swatch = Rect::from_center_size(r.right_center() - egui::vec2(12.0, 0.0), egui::vec2(14.0, 14.0));
            crate::looks_page::grid::swatch(ui.painter(), swatch, look);
            if response.clicked() {
                action = Some(Action::AddWithLook(id, look.id));
                ui.close();
            }
        }
        ui.separator();
        if ui.button("More looks…").on_hover_text("Adds a plain one and opens its Looks tab").clicked() {
            action = Some(Action::AddForLooks(id));
            ui.close();
        }
    });
    action
}

/// The headings of the "Add thing" menu, in order. Kinds in no family follow Folder.
const FAMILIES: [&str; 10] =
    ["Bouncers", "Shapes", "Text", "Course", "Lights", "Particles", "Liquids", "Forces", "Army", "Light table"];

/// Draws the tree and applies what was clicked. `selection` follows the clicks.
pub fn show(
    ui: &mut Ui,
    tree: &mut Tree,
    scene: &mut Scene,
    kit: &Kit,
    resolved: &Resolved,
    selection: &mut Selection,
) -> TreeOutcome {
    let reg = &kit.registry;
    let mut action = None;
    let paste_words = tree.paste_words.clone();
    // The rows drawn, top to bottom, for Shift-clicks.
    let mut visible: Vec<ThingId> = Vec::new();
    // The add button keeps its place at the top and the hint at the bottom; the rows scroll in
    // what is left.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.label(
            RichText::new("Drag rows to reorder · drop on a row to group · hold Alt to ride")
                .small()
                .color(style::MUTED),
        );
        ui.add_space(4.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            // "+ Add thing" first, where a new scene's eye goes (the rows scroll under it).
            ui.menu_button("+ Add thing", |ui| {
                ui.set_min_width(160.0);
                let present = |k: &str| scene.things.values().any(|t| t.kind == k);
                // Only the things this kind of scene has (a Water scene's menu lists no balls).
                let kinds: Vec<_> = reg
                    .things()
                    .filter(|k| k.id() != "scene" && k.in_sim(scene.sim) && !(k.single() && present(k.id())))
                    .collect();
                let button = |ui: &mut Ui, kind: &dyn bpe_core::ThingKind| {
                    let clicked = ui.button(kind.name()).on_hover_text(kind.help()).clicked();
                    if clicked {
                        ui.close();
                    }
                    clicked.then_some(Action::Add(kind.id()))
                };
                for family in FAMILIES {
                    let mut in_family = kinds.iter().filter(|k| k.family() == family).peekable();
                    if in_family.peek().is_none() {
                        continue;
                    }
                    ui.label(RichText::new(family).small().color(style::MUTED));
                    for kind in in_family {
                        if kind.id() == bpe_kit::things::light::LIGHT {
                            // One kind, five lamps: each its own entry.
                            for lamp in bpe_kit::things::light::LightType::ALL {
                                if ui.button(lamp.menu_name()).on_hover_text(kind.help()).clicked() {
                                    action = Some(Action::AddLight(lamp));
                                    ui.close();
                                }
                            }
                            continue;
                        }
                        if kind.id() == bpe_kit::things::particles::KIND {
                            // Empty, then the starting looks in their groups.
                            use bpe_kit::things::particles::looks::{GROUPS, Look};
                            if ui.button("Empty").on_hover_text(Look::Empty.help()).clicked() {
                                action = Some(Action::AddParticles(Look::Empty));
                                ui.close();
                            }
                            let feeds = selection
                                .primary
                                .filter(|&s| bpe_kit::things::particles::looks::can_be_fed(scene, s))
                                .and_then(|s| scene.things.get(&s));
                            if let Some(parent) = feeds {
                                let help = "A new Particles thing inside this one, born where its particles die";
                                if ui.button(format!("Empty, fed by {}", parent.name)).on_hover_text(help).clicked() {
                                    action = Some(Action::AddFed(parent.id));
                                    ui.close();
                                }
                            }
                            for (group, looks) in GROUPS {
                                ui.menu_button(group, |ui| {
                                    for &look in looks {
                                        if ui.button(look.name()).on_hover_text(look.help()).clicked() {
                                            action = Some(Action::AddParticles(look));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            continue;
                        }
                        if kind.id() == bpe_kit::things::text::KIND {
                            // Empty text, then the starting looks.
                            use bpe_kit::things::text::looks::{LOOKS, Look};
                            if ui.button(Look::Empty.name()).on_hover_text(Look::Empty.help()).clicked() {
                                action = Some(Action::AddText(Look::Empty));
                                ui.close();
                            }
                            ui.menu_button("Looks", |ui| {
                                // Two dozen looks: the list scrolls in the menu, not past the window's bottom edge.
                                let tall = (ui.ctx().content_rect().height() * 0.6).max(120.0);
                                egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| {
                                    for look in LOOKS {
                                        if ui.button(look.name()).on_hover_text(look.help()).clicked() {
                                            action = Some(Action::AddText(look));
                                            ui.close();
                                        }
                                    }
                                });
                            });
                            continue;
                        }
                        if bpe_kit::ready_looks::wears(kind.id()).is_some() {
                            // Plain, a few favourite looks, then the Looks tab for every look.
                            if let Some(a) = with_looks(ui, *kind) {
                                action = Some(a);
                            }
                            continue;
                        }
                        if let Some(a) = button(ui, *kind) {
                            action = Some(a);
                        }
                    }
                }
                ui.separator();
                let other = |k: &&&dyn bpe_core::ThingKind| !FAMILIES.contains(&k.family());
                for kind in kinds.iter().filter(other).filter(|k| k.id() == "folder") {
                    if let Some(a) = button(ui, *kind) {
                        action = Some(a);
                    }
                }
                for kind in kinds.iter().filter(other).filter(|k| k.id() != "folder") {
                    if let Some(a) = button(ui, *kind) {
                        action = Some(a);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let label = ui.label(RichText::new("Filter").small().color(style::MUTED));
                let edit = egui::TextEdit::singleline(&mut tree.filter)
                    .desired_width(f32::INFINITY)
                    .hint_text("name, kind or tag");
                ui.add(edit).labelled_by(label.id);
            });
            let filter = tree.filter.trim().to_lowercase();
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut rows: Vec<(ThingId, Rect)> = Vec::new();
                for &id in &scene.order {
                    let Some(thing) = scene.things.get(&id) else { continue };
                    if !filter.is_empty() && !matches(thing, &filter) {
                        continue;
                    }
                    let ancestors = scene.ancestors(id);
                    if filter.is_empty() && ancestors.iter().any(|a| tree.collapsed.contains(a)) {
                        continue;
                    }
                    let problems: Vec<String> =
                        resolved.problems.iter().filter(|p| p.thing == id).map(problem_words).collect();
                    let cx = RowCx {
                        depth: ancestors.len(),
                        has_children: !scene.children(id).is_empty(),
                        parent_name: thing.parent.and_then(|p| scene.things.get(&p)).map(|p| p.name.as_str()),
                        problems: &problems,
                        selected: selection.contains(id),
                        single: reg.thing(&thing.kind).is_some_and(|k| k.single()),
                        paste: paste_words.as_deref(),
                    };
                    let rect = row(ui, tree, scene, thing, &cx, &mut action);
                    rows.push((id, rect));
                    visible.push(id);
                }
                if rows.is_empty() && !filter.is_empty() {
                    // An empty tree would look as if the scene were gone.
                    let words = format!("Nothing here matches \u{201c}{}\u{201d}.", tree.filter.trim());
                    ui.label(RichText::new(words).small().color(style::MUTED));
                    if ui.button("Clear filter").clicked() {
                        tree.filter.clear();
                    }
                }
                drop_target(ui, scene, &rows, &mut action);
            });
        });
    });
    // Delete removes everything selected, unless the keyboard is in a text field.
    if action.is_none()
        && !ui.ctx().text_edit_focused()
        && ui.input(|i| i.key_pressed(Key::Delete))
        && selection.primary.is_some()
    {
        action = Some(Action::Delete(selection.all(scene)));
    }

    // A row's own menu acts on the whole selection when the row is part of it.
    let with_selection = |id: ThingId| if selection.contains(id) { selection.all(scene) } else { vec![id] };
    let action = match action {
        Some(Action::DeleteRow(id)) => Some(Action::Delete(with_selection(id))),
        Some(Action::MakeFolder(id)) => Some(Action::Folder(with_selection(id))),
        other => other,
    };

    let mut out = TreeOutcome::default();
    match action {
        None => {}
        Some(Action::Select(id, modifiers)) => {
            out.picked = true;
            if modifiers.command {
                selection.toggle(id);
            } else if modifiers.shift {
                selection.range(id, &visible);
            } else {
                selection.set(id);
            }
        }
        Some(Action::StartRename(id)) => {
            tree.renaming = Some(id);
            tree.rename_text = scene.things.get(&id).map(|t| t.name.clone()).unwrap_or_default();
            tree.focus_rename = true;
            selection.set(id);
        }
        Some(Action::Rename(id, name)) => {
            tree.renaming = None;
            // Its own starters are renamed with it.
            if scene.rename_thing(id, &name) {
                out.edited = true;
            }
        }
        Some(Action::Colour(id, colour)) => {
            if let Some(thing) = scene.things.get_mut(&id)
                && thing.colour != Some(colour)
            {
                thing.colour = Some(colour);
                out.edited = true;
            }
        }
        Some(Action::Toggle(id)) => {
            if let Some(thing) = scene.things.get_mut(&id) {
                thing.enabled = !thing.enabled;
                out.edited = true;
            }
        }
        Some(Action::Lock(id)) => {
            if let Some(thing) = scene.things.get_mut(&id) {
                thing.locked = !thing.locked;
                out.edited = true;
            }
        }
        Some(Action::Collapse(id, collapsed)) => {
            if collapsed {
                tree.collapsed.insert(id);
            } else {
                tree.collapsed.remove(&id);
            }
        }
        Some(Action::Duplicate(id)) => {
            let copies = crate::things::duplicate(scene, reg, &with_selection(id));
            crate::light_mode::arrange::shift_new(scene, &copies);
            select_all(selection, &copies);
            out.edited |= !copies.is_empty();
            out.separate |= !copies.is_empty();
        }
        Some(Action::Copy(id)) => out.copy = Some(with_selection(id)),
        Some(Action::Paste(id)) => out.paste = Some(id),
        Some(Action::DeleteRow(_)) | Some(Action::MakeFolder(_)) => unreachable!("turned into Delete and Folder"),
        Some(Action::Delete(ids)) => {
            if let Some(first) = delete_things(tree, scene, reg, selection, ids) {
                out.removed = Some(first);
                out.edited = true;
            }
        }
        Some(Action::AddWithLook(kind, look)) => {
            let parent = add_parent(scene, selection);
            let added = bpe_kit::ready_looks::find(look)
                .ok_or(bpe_core::EditError::NotAccepted)
                .and_then(|look| bpe_kit::ready_looks::add_with_look(scene, reg, kind, parent, look));
            if let Ok(id) = added {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::AddForLooks(kind)) => {
            if let Ok(id) = bpe_kit::add_thing(scene, reg, kind, add_parent(scene, selection)) {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
                out.looks = true;
            }
        }
        Some(Action::Add(kind)) => {
            let parent = add_parent(scene, selection);
            // The kit gives the thing the cards its kind starts with, such as a ball's look; a new
            // rig comes with four spots.
            let added = if kind == bpe_kit::things::rig::RIG {
                bpe_kit::things::rig::add_rig(scene, reg, parent)
            } else {
                bpe_kit::add_thing(scene, reg, kind, parent)
            };
            if let Ok(id) = added {
                // (A Water Pour starts as a Hose that runs to the scene's end, R5.)
                bpe_kit::things::water::start_by_hand(scene, reg, id);
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::AddLight(lamp)) => {
            // Into a selected thing it can ride, a selected rig or folder, else beside the selection.
            let parent = crate::lights_panel::light_parent(scene, selection.primary);
            if let Ok(id) = bpe_kit::things::light::add_light(scene, reg, lamp, parent) {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::AddParticles(look)) => {
            let parent = particles_parent(scene, selection.primary);
            if let Ok(id) = bpe_kit::things::particles::looks::add_particles(scene, reg, look, parent) {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::AddText(look)) => {
            // Into a selected folder, beside any other selected thing, or under Scene settings.
            let parent = selection
                .primary
                .and_then(|s| scene.things.get(&s))
                .and_then(|t| if t.kind == "folder" { Some(t.id) } else { t.parent })
                .unwrap_or(ThingId::ROOT);
            if let Ok(id) = bpe_kit::things::text::looks::add_text(scene, reg, look, parent) {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::AddFed(parent)) => {
            use bpe_kit::things::particles::looks::{Look, add_particles};
            if let Ok(id) = add_particles(scene, reg, Look::Empty, parent) {
                selection.set(id);
                out.edited = true;
                out.added = Some(id);
            }
        }
        Some(Action::Folder(ids)) => match scene.make_folder(reg, &ids) {
            Ok(folder) => {
                selection.set(folder);
                out.edited = true;
            }
            Err(e) => out.message = Some(refusal(&e)),
        },
        Some(Action::Attach(id, attach)) => match reattach(scene, id, attach) {
            Ok(()) => out.edited = true,
            Err(e) => out.message = Some(refusal(&e)),
        },
        Some(Action::AttachTo(id, parent)) => {
            let ride = Attach::Ride { offset: glam::Vec2::ZERO, turn_with_parent: true, item: None };
            match apply_drop(scene, id, parent, Drop::Into(ride)) {
                Ok(()) => out.edited = true,
                Err(e) => out.message = Some(refusal(&e)),
            }
        }
        Some(Action::MoveInto(id, parent)) => match move_into(scene, id, parent) {
            Ok(()) => out.edited = true,
            Err(e) => out.message = Some(refusal(&e)),
        },
        Some(Action::Drop(dragged, onto, drop)) => match apply_drop(scene, dragged, onto, drop) {
            Ok(()) => out.edited = true,
            Err(e) => out.message = Some(refusal(&e)),
        },
    }
    out
}

/// Where a new Particles thing goes: into a selected folder or a thing it can ride (balls, an
/// emitter, a shape, a Text), else beside the selection, else under Scene settings.
pub fn particles_parent(scene: &Scene, primary: Option<ThingId>) -> ThingId {
    primary
        .and_then(|s| scene.things.get(&s))
        .and_then(|t| {
            let inside = t.kind == "folder" || bpe_kit::riding::RIDDEN.contains(&t.kind.as_str());
            if inside { Some(t.id) } else { t.parent }
        })
        .unwrap_or(ThingId::ROOT)
}

/// Moves `id` under `parent`, keeping how it hangs off its parent: the tree's Move into.
fn move_into(scene: &mut Scene, id: ThingId, parent: ThingId) -> Result<(), EditError> {
    let attach = scene.things.get(&id).map(|t| t.attach).unwrap_or_default();
    apply_drop(scene, id, parent, Drop::Into(attach))
}

/// Where in a row a drop lands: the top quarter puts the thing before the row, the bottom
/// quarter after it, the middle inside it, riding when Alt is held.
pub fn drop_action(row: Rect, pointer: Pos2, alt: bool) -> Drop {
    let along = (pointer.y - row.top()) / row.height().max(1.0);
    if along < 0.25 {
        Drop::Before
    } else if along > 0.75 {
        Drop::After
    } else if alt {
        Drop::Into(Attach::Ride { offset: glam::Vec2::ZERO, turn_with_parent: true, item: None })
    } else {
        Drop::Into(Attach::Group)
    }
}

/// Moves `dragged` where it was dropped. Before and after another row keep how the thing hangs
/// off its parent; into a row groups or rides it there, and riding keeps the thing where it is
/// on screen by measuring its offset from the new parent.
pub fn apply_drop(scene: &mut Scene, dragged: ThingId, onto: ThingId, drop: Drop) -> Result<(), EditError> {
    if dragged == onto {
        return Ok(());
    }
    let world = world_position(scene, dragged).ok_or(EditError::Missing(dragged))?;
    let (parent, attach) = match drop {
        Drop::Before | Drop::After => {
            let parent = scene.things.get(&onto).ok_or(EditError::Missing(onto))?.parent.ok_or(EditError::Root)?;
            (parent, scene.things[&dragged].attach)
        }
        Drop::Into(attach) => (onto, attach),
    };
    let attach = keeping_place(scene, dragged, parent, attach, world);
    scene.set_parent(dragged, parent, attach)?;
    if attach == Attach::Group {
        // Grouped, the thing's own position is where it shows: the spot it had while riding.
        scene.things.get_mut(&dragged).expect("moved above").transform.position = world;
    }
    match drop {
        Drop::Before => scene.move_before(dragged, onto),
        Drop::After => match next_sibling(scene, onto) {
            Some(next) => scene.move_before(dragged, next),
            None => Ok(()),
        },
        Drop::Into(_) => Ok(()),
    }
}

/// Where the thing sits on screen and which way it faces before anything moves, in video
/// pixels and radians: its own transform, or its ride's place worked out from the parent's (and
/// the parent's own ride, all the way up), turning the offset with the parent when the ride says
/// so. Riding one ball of a Balls parent counts as riding the parent's place.
fn world_place(scene: &Scene, id: ThingId) -> Option<(glam::Vec2, f32)> {
    let thing = scene.things.get(&id)?;
    let own = (thing.transform.position, thing.transform.rotation);
    let Attach::Ride { offset, turn_with_parent, .. } = thing.attach else { return Some(own) };
    let Some((parent, angle)) = thing.parent.and_then(|p| world_place(scene, p)) else { return Some(own) };
    Some(if turn_with_parent {
        (parent + glam::Vec2::from_angle(angle).rotate(offset), angle + thing.transform.rotation)
    } else {
        (parent + offset, thing.transform.rotation)
    })
}

/// Where the thing sits on screen before it moves: its own position, or its ride's.
fn world_position(scene: &Scene, id: ThingId) -> Option<glam::Vec2> {
    world_place(scene, id).map(|(position, _)| position)
}

/// The attach to use under `parent` so that a rider stays put on screen: its offset is measured
/// from the parent's place, turned back by the parent's angle when the ride turns with it.
fn keeping_place(scene: &Scene, id: ThingId, parent: ThingId, attach: Attach, world: glam::Vec2) -> Attach {
    match attach {
        Attach::Ride { turn_with_parent, item, .. } if parent != ThingId::ROOT && parent != id => {
            let (anchor, angle) = world_place(scene, parent).unwrap_or_default();
            let offset = world - anchor;
            let offset = if turn_with_parent { glam::Vec2::from_angle(-angle).rotate(offset) } else { offset };
            Attach::Ride { offset, turn_with_parent, item }
        }
        Attach::Ride { .. } => Attach::Group,
        Attach::Group => Attach::Group,
    }
}

/// Switches a thing between riding on and being grouped under the parent it has, without it
/// jumping on screen. A thing that already rides takes the ride as given: an offset, turn or
/// item typed in the inspector is what the user wants, not where the thing happens to be.
pub(crate) fn reattach(scene: &mut Scene, id: ThingId, attach: Attach) -> Result<(), EditError> {
    let world = world_position(scene, id).ok_or(EditError::Missing(id))?;
    let parent = scene.things[&id].parent.ok_or(EditError::Root)?;
    let rides = matches!(scene.things[&id].attach, Attach::Ride { .. });
    let attach = match attach {
        Attach::Ride { .. } if rides && parent != ThingId::ROOT => attach,
        _ => keeping_place(scene, id, parent, attach, world),
    };
    scene.set_attach(id, attach)?;
    if attach == Attach::Group {
        scene.things.get_mut(&id).expect("checked above").transform.position = world;
    }
    Ok(())
}

/// A refused edit, in plain words.
fn refusal(e: &EditError) -> String {
    match e {
        EditError::WouldLoop => "A thing can't go inside itself or its own children.".to_owned(),
        EditError::Root => "Scene settings stay at the top.".to_owned(),
        other => format!("{other}"),
    }
}

/// Paints where a dragged row would land and, when it is let go, says so.
fn drop_target(ui: &mut Ui, scene: &Scene, rows: &[(ThingId, Rect)], action: &mut Option<Action>) {
    let ctx = ui.ctx();
    let Some(thing) = egui::DragAndDrop::payload::<ThingId>(ctx) else { return };
    let Some(pointer) = ctx.pointer_latest_pos() else { return };
    let dragged_name = scene.things.get(&thing).map(|t| t.name.clone());
    let gap = ui.spacing().item_spacing.y * 0.5;
    let over = rows.iter().find(|(_, r)| r.expand2(Vec2::new(0.0, gap)).contains(pointer));
    let Some((id, rect)) = over.filter(|(id, _)| *thing != *id) else {
        // Nothing to land on here: just the name travelling with the pointer.
        if let Some(name) = dragged_name {
            bubble(ui, pointer, name);
        }
        return;
    };
    let (alt, released) = ctx.input(|i| (i.modifiers.alt, i.pointer.any_released()));
    let drop = drop_action(*rect, pointer, alt);
    let stroke = Stroke::new(2.0, style::TEXT);
    match &drop {
        Drop::Before => {
            ui.painter().hline(rect.x_range(), rect.top() - gap, stroke);
        }
        Drop::After => {
            ui.painter().hline(rect.x_range(), rect.bottom() + gap, stroke);
        }
        Drop::Into(_) => {
            ui.painter().rect_stroke(rect.expand(1.0), 4.0, stroke, egui::StrokeKind::Outside);
        }
    }
    let onto = scene.things.get(id).map(|t| t.name.as_str()).unwrap_or_default();
    let what = dragged_name.unwrap_or_default();
    let words = match &drop {
        Drop::Before | Drop::After => format!("{what} beside {onto}"),
        Drop::Into(Attach::Ride { .. }) => format!("{what} rides on {onto}"),
        Drop::Into(Attach::Group) => format!("{what} into {onto}"),
    };
    bubble(ui, pointer, words);
    if released {
        *action = Some(Action::Drop(*thing, *id, drop));
    }
}

/// A word by the pointer while dragging: what is dragged, or what letting go would do.
fn bubble(ui: &Ui, pointer: Pos2, words: String) {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(words, font, style::TEXT);
    let at = pointer + Vec2::new(14.0, 12.0);
    let rect = Rect::from_min_size(at, galley.size() + Vec2::splat(8.0));
    let painter = ui.painter().clone().with_clip_rect(ui.ctx().content_rect());
    painter.rect(rect, 4.0, style::RAISED, Stroke::new(1.0, style::LINE), egui::StrokeKind::Inside);
    painter.galley(at + Vec2::splat(4.0), galley, style::TEXT);
}

/// Whether the filter text appears in the thing's name, kind or tags.
fn matches(thing: &Thing, filter: &str) -> bool {
    thing.name.to_lowercase().contains(filter)
        || thing.kind.to_lowercase().contains(filter)
        || thing.tags.iter().any(|t| t.to_lowercase().contains(filter))
}

/// What a row needs to know about its thing's place in the tree.
struct RowCx<'a> {
    depth: usize,
    has_children: bool,
    parent_name: Option<&'a str>,
    problems: &'a [String],
    selected: bool,
    /// One per scene, such as the camera: it can't be deleted or duplicated.
    single: bool,
    /// What Paste would paste ("Balls"), with things copied.
    paste: Option<&'a str>,
}

/// Draws one row and returns the rectangle it covers: a rounded row with the thing's track colour
/// tag, its kind icon, its name and its eye. The selected row is filled and ringed.
fn row(ui: &mut Ui, tree: &mut Tree, scene: &Scene, thing: &Thing, cx: &RowCx, action: &mut Option<Action>) -> Rect {
    let id = thing.id;
    let track = thing.colour.map(style::track_color);
    let ink = if thing.enabled { style::MUTED } else { style::FAINT };
    // The fill goes under the row, so it is painted once the row's size is known.
    let background = ui.painter().add(egui::Shape::Noop);
    let response = ui.horizontal(|ui| {
        ui.set_min_height(style::TREE_ROW_H);
        // The whole width, so the selection fills the row whatever is on it.
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_space(4.0 + cx.depth as f32 * 14.0);
        // The fold toggle, or its empty place so icons line up.
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::click());
        if cx.has_children {
            let collapsed = tree.collapsed.contains(&id);
            let name = format!("{} {}", if collapsed { "Expand" } else { "Collapse" }, thing.name);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
            style::paint_chevron(ui.painter(), rect, !collapsed, style::MUTED);
            if response.clicked() {
                *action = Some(Action::Collapse(id, !collapsed));
            }
        }
        // The track colour tag, which opens a colour picker; the scene settings has none, but
        // keeps its place.
        let sense = if track.is_some() { Sense::click() } else { Sense::hover() };
        let (spot, tag_response) = ui.allocate_exact_size(Vec2::new(8.0, 18.0), sense);
        if let Some(track) = track {
            let wide = if tag_response.hovered() { 6.0 } else { 4.0 };
            let tag = Rect::from_center_size(spot.center(), Vec2::new(wide, 16.0));
            ui.painter().rect_filled(tag, 2.0, if thing.enabled { track } else { track.gamma_multiply(0.45) });
            let name = format!("Colour of {}", thing.name);
            tag_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
            let tag_response = tag_response.on_hover_text("Click to change this thing's colour");
            egui::Popup::menu(&tag_response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if let Some(colour) = style::track_picker(ui, thing.colour) {
                    *action = Some(Action::Colour(id, colour));
                }
            });
        }
        if thing.rides() {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
            let words = format!("Rides on {}", cx.parent_name.unwrap_or("its parent"));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.clone()));
            paint_hook(ui.painter(), rect, style::MUTED);
            response.on_hover_text(words);
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        let icon_ink = match track {
            Some(track) if cx.selected && thing.enabled => track,
            _ => ink,
        };
        paint_icon(ui.painter(), rect, &thing.kind, icon_ink);

        if tree.renaming == Some(id) {
            rename_field(ui, tree, id, action);
        } else {
            name_button(ui, scene, thing, cx, action);
        }
        if !thing.tags.is_empty() {
            let tags: Vec<&str> = thing.tags.iter().map(String::as_str).collect();
            ui.label(RichText::new(tags.join(" ")).small().color(style::MUTED));
        }
        if !cx.problems.is_empty() {
            let (mark, response) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
            ui.painter().text(mark.center(), egui::Align2::CENTER_CENTER, "!", style::semibold(13.0), style::TEXT);
            response.on_hover_text(cx.problems.join("\n"));
        }
        // Hiding the root would hide the whole scene, so it has no eye.
        if id != ThingId::ROOT {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                let help = if thing.enabled { "Shown. Click to hide it." } else { "Hidden. Click to show it." };
                let (rect, response) = ui.allocate_exact_size(Vec2::new(18.0, 16.0), Sense::click());
                let name = format!("{} {}", if thing.enabled { "Hide" } else { "Show" }, thing.name);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
                let eye = if response.hovered() {
                    style::TEXT
                } else if cx.selected {
                    style::MUTED
                } else {
                    style::FAINT
                };
                paint_eye(ui.painter(), rect, thing.enabled, eye);
                if response.on_hover_text(help).clicked() {
                    *action = Some(Action::Toggle(id));
                }
                // A Light scene's things on the table can be locked there, so a click on the stage passes them by.
                if scene.sim == bpe_core::SimKind::Light && bpe_kit::things::light_table::on_table(&thing.kind) {
                    let help = if thing.locked {
                        "Locked: the stage can't pick or move it. Click to unlock it."
                    } else {
                        "Click to lock it, so the stage can't pick or move it."
                    };
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(14.0, 16.0), Sense::click());
                    let name = format!("{} {}", if thing.locked { "Unlock" } else { "Lock" }, thing.name);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
                    let ink = if thing.locked || response.hovered() { style::TEXT } else { style::FAINT };
                    paint_lock(ui.painter(), rect, thing.locked, ink);
                    if response.on_hover_text(help).clicked() {
                        *action = Some(Action::Lock(id));
                    }
                }
            });
        }
    });
    let rect = response.response.rect;
    let radius = egui::CornerRadius::same(style::RADIUS_ROW);
    if cx.selected {
        let shape = egui::epaint::RectShape::new(
            rect,
            radius,
            style::SELECTED,
            Stroke::new(1.5, style::TEXT),
            egui::StrokeKind::Inside,
        );
        ui.painter().set(background, shape);
    } else if ui.rect_contains_pointer(rect) {
        ui.painter().set(background, egui::epaint::RectShape::filled(rect, radius, style::HOVER));
    }
    rect
}

/// The in-place rename field, taking the keyboard on its first frame.
fn rename_field(ui: &mut Ui, tree: &mut Tree, id: ThingId, action: &mut Option<Action>) {
    let edit_id = ui.make_persistent_id(("rename", id));
    if std::mem::take(&mut tree.focus_rename) {
        // The whole name is selected, so typing replaces it.
        let mut state = egui::text_edit::TextEditState::default();
        let end = egui::text::CCursor::new(tree.rename_text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
        state.store(ui.ctx(), edit_id);
        ui.memory_mut(|m| m.request_focus(edit_id));
    }
    let label = ui.label(RichText::new("Name").small().color(style::MUTED));
    let edit = egui::TextEdit::singleline(&mut tree.rename_text).id(edit_id).desired_width(f32::INFINITY);
    let response = ui.add(edit).labelled_by(label.id);
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        tree.renaming = None;
    } else if response.lost_focus() || ui.input(|i| i.key_pressed(Key::Enter)) {
        *action = Some(Action::Rename(id, tree.rename_text.clone()));
    }
}

/// The thing's name: a selectable button that can be dragged to another row, with the row's
/// right-click menu.
fn name_button(ui: &mut Ui, scene: &Scene, thing: &Thing, cx: &RowCx, action: &mut Option<Action>) {
    let id = thing.id;
    let text = match (cx.selected, thing.enabled) {
        (_, false) => RichText::new(&thing.name).color(style::FAINT),
        (true, true) => RichText::new(&thing.name).font(style::medium(13.0)).color(style::TEXT_STRONG),
        (false, true) => RichText::new(&thing.name).color(style::TEXT),
    };
    // Frameless: the row behind it shows the selection and the hover.
    let mut button = egui::Button::new(text).frame(false);
    if id != ThingId::ROOT {
        // A drag-only layer over the button would swallow its clicks, so the button drags too.
        button = button.sense(Sense::click_and_drag());
    }
    let response = ui.add(button);
    if id != ThingId::ROOT {
        response.dnd_set_drag_payload(id);
    }
    if response.double_clicked() {
        *action = Some(Action::StartRename(id));
    } else if response.clicked() {
        *action = Some(Action::Select(id, ui.input(|i| i.modifiers)));
    }
    response.context_menu(|ui| context_menu(ui, scene, thing, cx.single, cx.paste, action));
}

fn context_menu(
    ui: &mut Ui,
    scene: &Scene,
    thing: &Thing,
    single: bool,
    paste: Option<&str>,
    action: &mut Option<Action>,
) {
    let id = thing.id;
    if ui.button("Rename").clicked() {
        *action = Some(Action::StartRename(id));
        ui.close();
    }
    // Paste on the scene settings puts the copy at the top level.
    let paste_item = |ui: &mut Ui, action: &mut Option<Action>| {
        let words = paste.map_or("Paste".to_owned(), |w| format!("Paste {w}"));
        let button = egui::Button::new(words).shortcut_text("Ctrl+V");
        let help = if thing.kind == "folder" { "Into this folder" } else { "Right after this thing" };
        let r =
            ui.add_enabled(paste.is_some(), button).on_hover_text(help).on_disabled_hover_text("Copy a thing first");
        if r.clicked() {
            *action = Some(Action::Paste(id));
            ui.close();
        }
    };
    if id == ThingId::ROOT {
        paste_item(ui, action);
    }
    if id != ThingId::ROOT {
        // The picker stays open while it is dragged in or typed into.
        let stay =
            egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::SubMenuButton::new("Colour").config(stay).ui(ui, |ui| {
            if let Some(colour) = style::track_picker(ui, thing.colour) {
                *action = Some(Action::Colour(id, colour));
            }
        });
        ui.separator();
        if !single {
            let duplicate = egui::Button::new("Duplicate").shortcut_text("Ctrl+D");
            if ui.add(duplicate).on_hover_text("A copy with everything under it, right after it").clicked() {
                *action = Some(Action::Duplicate(id));
                ui.close();
            }
            let copy = egui::Button::new("Copy").shortcut_text("Ctrl+C");
            let help = "Copy it with everything under it, its keys and the fonts and pictures it uses, to paste \
                        here or into another scene";
            if ui.add(copy).on_hover_text(help).clicked() {
                *action = Some(Action::Copy(id));
                ui.close();
            }
        }
        paste_item(ui, action);
        if !single && ui.add(egui::Button::new("Delete").shortcut_text("Del")).clicked() {
            *action = Some(Action::DeleteRow(id));
            ui.close();
        }
        ui.separator();
        if ui.button("Make folder from selection").on_hover_text("A folder around every selected thing.").clicked() {
            *action = Some(Action::MakeFolder(id));
            ui.close();
        }
        let (rides, ride) = match &thing.attach {
            Attach::Ride { .. } => (true, "Group under parent"),
            Attach::Group => (false, "Ride on parent"),
        };
        let help = if rides {
            "Stop following the parent; keep its own place."
        } else {
            "Follow the parent as it moves and turns."
        };
        if ui.button(ride).on_hover_text(help).clicked() {
            let attach = if rides {
                Attach::Group
            } else {
                Attach::Ride { offset: glam::Vec2::ZERO, turn_with_parent: true, item: None }
            };
            *action = Some(Action::Attach(id, attach));
            ui.close();
        }
        ui.menu_button("Attach to", |ui| {
            ui.label(RichText::new("Ride on…").small().color(style::MUTED));
            // Everything but the thing itself, what hangs under it, and Scene settings.
            let under = scene.descendants(id);
            for other in scene.order.iter().filter(|o| **o != id && **o != ThingId::ROOT && !under.contains(o)) {
                let Some(name) = scene.things.get(other).map(|t| t.name.as_str()) else { continue };
                if ui.button(name).clicked() {
                    *action = Some(Action::AttachTo(id, *other));
                    ui.close();
                }
            }
        });
        // Scene settings and the folders, but not the thing itself, what hangs under it, or
        // where it already is.
        let under = scene.descendants(id);
        let parent = thing.parent.unwrap_or(ThingId::ROOT);
        let places: Vec<(ThingId, &str)> = scene
            .order
            .iter()
            .filter(|o| **o != id && **o != parent && !under.contains(o))
            .filter_map(|o| scene.things.get(o).map(|t| (*o, t)))
            .filter(|(o, t)| *o == ThingId::ROOT || t.kind == "folder")
            .map(|(o, t)| (o, t.name.as_str()))
            .collect();
        ui.add_enabled_ui(!places.is_empty(), |ui| {
            ui.menu_button("Move into", |ui| {
                for (other, name) in &places {
                    if ui.button(*name).clicked() {
                        *action = Some(Action::MoveInto(id, *other));
                        ui.close();
                    }
                }
            })
            .response
            .on_disabled_hover_text("Make a folder first");
        });
    }
}

/// A hook from above into the icon: this thing rides on the one over it.
fn paint_hook(painter: &egui::Painter, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(1.3, ink);
    let x = rect.left() + 3.0;
    let y = rect.center().y + 1.0;
    painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, y)], stroke);
    painter.line_segment([egui::pos2(x, y), egui::pos2(rect.right(), y)], stroke);
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(rect.right(), y),
            egui::pos2(rect.right() - 3.0, y - 2.5),
            egui::pos2(rect.right() - 3.0, y + 2.5),
        ],
        ink,
        Stroke::NONE,
    ));
}

/// A padlock: shut for a locked thing, its shackle open for one that isn't.
pub(crate) fn paint_lock(painter: &egui::Painter, rect: Rect, shut: bool, ink: Color32) {
    let c = rect.center();
    let body = Rect::from_center_size(c + egui::vec2(0.0, 2.5), egui::vec2(9.0, 7.0));
    let stroke = Stroke::new(1.3, ink);
    if shut {
        painter.rect_filled(body, 1.5, ink);
    } else {
        painter.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
    }
    // The shackle: an arch over the body, lifted off one side when open.
    let lift = if shut { 0.0 } else { 2.5 };
    let mut arch = Vec::new();
    for i in 0..=10 {
        let a = std::f32::consts::PI * i as f32 / 10.0;
        arch.push(egui::pos2(c.x - 3.0 * a.cos(), body.top() - lift - 4.0 * a.sin()));
    }
    arch.insert(0, egui::pos2(c.x - 3.0, body.top() - if shut { 0.0 } else { lift }));
    if shut {
        arch.push(egui::pos2(c.x + 3.0, body.top()));
    }
    painter.add(egui::Shape::line(arch, stroke));
}

/// An open eye for a shown thing, a struck-through one for a hidden thing.
pub(crate) fn paint_eye(painter: &egui::Painter, rect: Rect, open: bool, ink: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.3, ink);
    let (w, h) = (rect.width() * 0.42, rect.height() * 0.28);
    // The lids: two arcs meeting at the corners of the eye.
    let mut top = Vec::new();
    let mut bottom = Vec::new();
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let x = c.x - w + 2.0 * w * t;
        let bulge = (std::f32::consts::PI * t).sin() * h;
        top.push(egui::pos2(x, c.y - bulge));
        bottom.push(egui::pos2(x, c.y + bulge));
    }
    painter.add(egui::Shape::line(top, stroke));
    painter.add(egui::Shape::line(bottom, stroke));
    if open {
        painter.circle_filled(c, h * 0.55, ink);
    } else {
        painter.line_segment([egui::pos2(c.x - w, c.y + h + 2.0), egui::pos2(c.x + w, c.y - h - 2.0)], stroke);
    }
}

/// The shape drawn next to a thing of some kind in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    /// A shape: a hexagon outline.
    Shape,
    /// Balls.
    Disc,
    /// An emitter: a ring with a dot.
    Emitter,
    /// The scene's defaults.
    Square,
    /// A folder: a tabbed box.
    Folder,
    /// The camera: a 9:16 frame.
    Frame,
    /// A light: a bulb with rays.
    Lamp,
    /// A rig: a bar with lamps hanging from it.
    Rig,
    /// A liquid: a drop.
    Drop,
    /// A Particles thing: a scatter of specks.
    Specks,
    /// A Text: a capital T.
    Letter,
    /// A Sand Spout: a funnel pouring.
    Funnel,
    /// A Sand Fill: a heap.
    Heap,
    /// A Light scene's Rig: a hub with three spokes.
    Hub,
    /// Anything else.
    Diamond,
}

fn icon_shape(kind: &str) -> Icon {
    match kind {
        "shape" => Icon::Shape,
        "balls" => Icon::Disc,
        "emitter" => Icon::Emitter,
        "scene" => Icon::Square,
        "camera" => Icon::Frame,
        "folder" => Icon::Folder,
        "light" => Icon::Lamp,
        "rig" => Icon::Rig,
        bpe_kit::things::particles::KIND => Icon::Specks,
        bpe_kit::things::text::KIND => Icon::Letter,
        bpe_kit::things::liquid::KIND => Icon::Drop,
        bpe_kit::things::water::COURSE => Icon::Square,
        bpe_kit::things::water::PIECE | bpe_kit::things::water::WALL => Icon::Shape,
        bpe_kit::things::water::LIQUID | bpe_kit::things::water::POUR => Icon::Drop,
        bpe_kit::things::water::DRAIN => Icon::Emitter,
        bpe_kit::things::water::FORCE => Icon::Specks,
        bpe_kit::things::water::LAMP => Icon::Lamp,
        bpe_kit::things::army::SQUAD => Icon::Specks,
        bpe_kit::things::sand::SAND => Icon::Specks,
        bpe_kit::things::sand::SPOUT => Icon::Funnel,
        bpe_kit::things::sand::FILL => Icon::Heap,
        bpe_kit::things::light_table::SOURCE => Icon::Lamp,
        bpe_kit::things::light_table::PIECE => Icon::Shape,
        bpe_kit::things::light_table::VOLUME => Icon::Specks,
        bpe_kit::things::light_table::RIG => Icon::Hub,
        _ => Icon::Diamond,
    }
}

pub(crate) fn paint_icon(painter: &egui::Painter, rect: Rect, kind: &str, ink: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.32;
    let stroke = Stroke::new(1.5, ink);
    match icon_shape(kind) {
        Icon::Shape => {
            let corners: Vec<Pos2> =
                (0..6).map(|k| c + Vec2::angled((k as f32 + 0.5) * std::f32::consts::FRAC_PI_3) * r).collect();
            painter.add(egui::Shape::closed_line(corners, stroke));
        }
        Icon::Disc => {
            painter.circle_filled(c, r * 0.8, ink);
        }
        Icon::Emitter => {
            painter.circle_stroke(c, r * 0.95, stroke);
            painter.circle_filled(c, r * 0.35, ink);
        }
        Icon::Square => {
            painter.rect_filled(Rect::from_center_size(c, Vec2::splat(r * 1.6)), 2.0, ink);
        }
        Icon::Folder => {
            let body = Rect::from_center_size(c + Vec2::new(0.0, r * 0.2), Vec2::new(r * 2.0, r * 1.4));
            painter.rect_stroke(body, 1.5, Stroke::new(1.3, ink), egui::StrokeKind::Inside);
            let tab = Rect::from_min_size(body.left_top() - Vec2::new(0.0, r * 0.5), Vec2::new(r * 0.9, r * 0.5));
            painter.rect_filled(tab, 1.0, ink);
        }
        Icon::Frame => {
            let rect = Rect::from_center_size(c, Vec2::new(r * 1.15, r * 2.0));
            painter.rect_stroke(rect, 1.5, Stroke::new(1.6, ink), egui::StrokeKind::Inside);
            painter.circle_filled(c, r * 0.28, ink);
        }
        Icon::Lamp => {
            painter.circle_filled(c, r * 0.45, ink);
            for k in 0..8 {
                let d = Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                painter.line_segment([c + d * r * 0.7, c + d * r * 1.05], Stroke::new(1.2, ink));
            }
        }
        Icon::Rig => {
            painter.line_segment([c + Vec2::new(-r * 1.05, -r * 0.6), c + Vec2::new(r * 1.05, -r * 0.6)], stroke);
            for k in [-1.0f32, 0.0, 1.0] {
                let top = c + Vec2::new(k * r * 0.7, -r * 0.6);
                let cone = vec![top, top + Vec2::new(-r * 0.3, r * 0.9), top + Vec2::new(r * 0.3, r * 0.9)];
                painter.add(egui::Shape::convex_polygon(cone, ink, Stroke::NONE));
            }
        }
        Icon::Hub => {
            painter.circle_stroke(c, r * 0.35, stroke);
            for k in 0..3 {
                let a = std::f32::consts::TAU * k as f32 / 3.0 - std::f32::consts::FRAC_PI_2;
                let way = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + way * r * 0.35, c + way * r], stroke);
                painter.circle_filled(c + way * r, r * 0.18, ink);
            }
        }
        Icon::Specks => {
            let specks = [
                (-0.6, -0.55, 0.3),
                (0.45, -0.7, 0.22),
                (0.05, -0.05, 0.36),
                (-0.7, 0.45, 0.22),
                (0.65, 0.35, 0.28),
                (0.0, 0.8, 0.18),
            ];
            for (x, y, size) in specks {
                painter.circle_filled(c + Vec2::new(x, y) * r, size * r, ink);
            }
        }
        Icon::Funnel => {
            let top = vec![
                c + Vec2::new(-r * 1.0, -r * 0.95),
                c + Vec2::new(r * 1.0, -r * 0.95),
                c + Vec2::new(r * 0.22, r * 0.05),
                c + Vec2::new(-r * 0.22, r * 0.05),
            ];
            painter.add(egui::Shape::convex_polygon(top, ink, Stroke::NONE));
            for (x, y) in [(0.0, 0.45), (-0.2, 0.8), (0.22, 0.95)] {
                painter.circle_filled(c + Vec2::new(x, y) * r, r * 0.13, ink);
            }
        }
        Icon::Heap => {
            let heap = vec![
                c + Vec2::new(-r * 1.05, r * 0.75),
                c + Vec2::new(-r * 0.45, -r * 0.1),
                c + Vec2::new(0.0, -r * 0.45),
                c + Vec2::new(r * 0.45, -r * 0.1),
                c + Vec2::new(r * 1.05, r * 0.75),
            ];
            painter.add(egui::Shape::convex_polygon(heap, ink, Stroke::NONE));
        }
        Icon::Letter => {
            let bar = Rect::from_center_size(c + Vec2::new(0.0, -r * 0.8), Vec2::new(r * 2.0, r * 0.45));
            painter.rect_filled(bar, 0.5, ink);
            let stem = Rect::from_center_size(c + Vec2::new(0.0, r * 0.15), Vec2::new(r * 0.5, r * 1.75));
            painter.rect_filled(stem, 0.5, ink);
        }
        Icon::Drop => {
            // A round bottom drawn up to a point.
            let middle = c + Vec2::new(0.0, r * 0.35);
            painter.circle_filled(middle, r * 0.7, ink);
            let tip = vec![
                c + Vec2::new(0.0, -r * 1.05),
                middle + Vec2::new(r * 0.66, -r * 0.25),
                middle + Vec2::new(-r * 0.66, -r * 0.25),
            ];
            painter.add(egui::Shape::convex_polygon(tip, ink, Stroke::NONE));
        }
        Icon::Diamond => {
            let points =
                vec![c + Vec2::new(0.0, -r), c + Vec2::new(r, 0.0), c + Vec2::new(0.0, r), c + Vec2::new(-r, 0.0)];
            painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
        }
    }
}

/// A copy of `id` with everything under it, right after it (tests' shorthand for
/// [`crate::things::duplicate`]). The scene settings and the camera can't be copied.
#[cfg(test)]
pub fn duplicate(scene: &mut Scene, reg: &Registry, id: ThingId) -> Option<ThingId> {
    crate::things::duplicate(scene, reg, &[id]).first().copied()
}

/// Whether `id` or anything under it is a one-per-scene thing, such as the camera.
fn holds_single(scene: &Scene, reg: &Registry, id: ThingId) -> bool {
    scene.things.values().any(|t| {
        reg.thing(&t.kind).is_some_and(|k| k.single())
            && std::iter::successors(Some(t.id), |c| scene.things.get(c).and_then(|t| t.parent)).any(|a| a == id)
    })
}

/// Deletes `ids` with everything under them, parents first (a child whose parent went is gone
/// already). Nothing holding a one-per-scene thing (the camera) goes. Returns the first thing
/// that went.
pub fn delete_things(
    tree: &mut Tree,
    scene: &mut Scene,
    reg: &Registry,
    selection: &mut Selection,
    ids: Vec<ThingId>,
) -> Option<ThingId> {
    let ids: Vec<ThingId> = ids.into_iter().filter(|&id| !holds_single(scene, reg, id)).collect();
    let mut first = None;
    for id in ids {
        if let Ok(removed) = scene.remove_thing(id) {
            selection.remove(&removed);
            if tree.renaming.is_some_and(|r| removed.contains(&r)) {
                tree.renaming = None;
            }
            first.get_or_insert(id);
        }
    }
    first
}

/// Selects `ids`: the first as the primary, the rest with it.
pub fn select_all(selection: &mut Selection, ids: &[ThingId]) {
    if let Some((&first, rest)) = ids.split_first() {
        selection.set(first);
        selection.extra.extend(rest.iter().copied());
    }
}

/// The sibling after `id` under the same parent, if any.
fn next_sibling(scene: &Scene, id: ThingId) -> Option<ThingId> {
    let parent = scene.things.get(&id)?.parent?;
    let siblings = scene.children(parent);
    let at = siblings.iter().position(|&s| s == id)?;
    siblings.get(at + 1).copied()
}

/// What a resolve problem means, in plain words.
pub fn problem_words(p: &Problem) -> String {
    let slot = p.slot.map(|s| s.name()).unwrap_or("A slot");
    match &p.kind {
        ProblemKind::UnknownKind(k) => format!("Its kind \"{k}\" isn't installed"),
        ProblemKind::UnknownCardKind(k) => format!("{slot} uses \"{k}\", which isn't installed or doesn't fit here"),
        ProblemKind::UnknownLayerKind(k) => format!("{slot} has a layer of kind \"{k}\", which isn't installed"),
        ProblemKind::MissingTarget(t) => format!("A setting points at a thing that isn't in the scene (id {})", t.0),
        ProblemKind::WrongScene(k) => format!("Its kind \"{k}\" doesn't go in this kind of scene, so it is left out"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_core::{Address, Problem, ProblemKind, Resolved, SlotId, Value, resolve};
    use eframe::egui::{self, Key, PointerButton};
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    struct State {
        tree: Tree,
        scene: Scene,
        kit: Kit,
        resolved: Resolved,
        selection: Selection,
        messages: Vec<String>,
        added: Vec<ThingId>,
        /// An add asked for its Looks tab.
        outcomes_looks: bool,
        history: crate::history::History,
    }

    fn harness() -> Harness<'static, State> {
        harness_of(bpe_kit::new_scene(&bpe_kit::registry()))
    }

    fn harness_of(scene: Scene) -> Harness<'static, State> {
        let kit = bpe_kit::kit();
        let resolved = resolve(&scene, &kit.registry);
        let state = State {
            tree: Tree::default(),
            scene,
            kit,
            resolved,
            selection: Selection::default(),
            messages: Vec::new(),
            added: Vec::new(),
            outcomes_looks: false,
            history: crate::history::History::default(),
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(260.0, 1200.0))
            // Real frame times, so two quick clicks count as a double-click.
            .with_step_dt(1.0 / 60.0)
            .with_max_steps(120)
            .allow_missing_glyphs()
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, s: &mut State| {
                    let before = s.scene.clone();
                    let out = show(ui, &mut s.tree, &mut s.scene, &s.kit, &s.resolved, &mut s.selection);
                    if out.edited {
                        // Like the studio: a tree edit is its own undo step.
                        s.history.record(before, true);
                        s.resolved = resolve(&s.scene, &s.kit.registry);
                    }
                    s.messages.extend(out.message);
                    s.added.extend(out.added);
                    s.outcomes_looks |= out.looks;
                },
                state,
            );
        h.run();
        h
    }

    /// Clicks the row called `label` with `modifiers` held.
    fn click_with(h: &mut Harness<'_, State>, label: &str, modifiers: Modifiers) {
        h.get_by_label(label).click_modifiers(modifiers);
        h.run();
    }

    /// Presses at `from`, moves to `to` in a few steps and lets go, with `modifiers` held.
    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2, modifiers: Modifiers) {
        h.hover_at(from);
        h.step();
        h.event(egui::Event::ModifiersChanged(modifiers));
        h.event(egui::Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
        h.step();
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            h.event(egui::Event::PointerMoved(from + (to - from) * t));
            h.step();
        }
        h.event(egui::Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
        h.step();
        h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
        h.run();
    }

    fn add_folder(h: &mut Harness<'_, State>) -> ThingId {
        let s = h.state_mut();
        let f = s.scene.add_thing(&s.kit.registry, "folder", ThingId::ROOT).unwrap();
        s.resolved = resolve(&s.scene, &s.kit.registry);
        h.run();
        f
    }

    #[test]
    fn adding_a_thing_lists_and_selects_it() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Balls").click();
        h.run();
        h.get_by_label("Plain").click();
        h.run();
        let s = h.state();
        assert_eq!(s.scene.things.len(), 4);
        assert_eq!(s.selection.primary, Some(ThingId(3)));
        // The new scene's ball is called "Ball", so the first added Balls keeps the kind's name.
        assert_eq!(s.scene.things[&ThingId(3)].name, "Balls");
        assert_eq!(s.scene.things[&ThingId(3)].parent, Some(ThingId::ROOT));
        assert!(h.query_by_label("Balls").is_some());
    }

    #[test]
    fn add_thing_groups_kinds_under_headings() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        // A Balls scene's families ("Course" and "Forces" are a Water scene's).
        for f in ["Bouncers", "Shapes", "Text", "Lights", "Particles", "Liquids"] {
            assert!(h.query_by_label(f).is_some(), "{f} heading");
        }
        for f in ["Course", "Forces"] {
            assert!(h.query_by_label(f).is_none(), "{f} is a Water scene's heading");
        }
        let y = |h: &Harness<'_, State>, l: &str| h.get_by_label(l).rect().min.y;
        assert!(y(&h, "Bouncers") < y(&h, "Balls"));
        assert!(y(&h, "Balls") < y(&h, "Shapes"));
        assert!(y(&h, "Shapes") < y(&h, "Folder"), "Folder comes after the families");
    }

    #[test]
    fn a_water_scenes_add_menu_lists_water_things_and_no_ball_things() {
        use bpe_kit::things::water;
        let reg = bpe_kit::registry();
        let scene = water::new_water_scene(&reg, "");
        let mut h = harness_of(scene);
        h.get_by_label("+ Add thing").click();
        h.run();
        let shown = |h: &Harness<'_, State>, l: &str| h.query_all_by_label(l).next().is_some();
        for name in ["Piece", "Wall", "Liquid", "Pour", "Drain", "Force", "Lamp", "Folder"] {
            assert!(shown(&h, name), "{name} is offered");
        }
        for heading in ["Liquids", "Forces", "Lights"] {
            assert!(shown(&h, heading), "{heading} heading");
        }
        for name in ["Balls", "Emitter", "Shape", "Text", "Rig", "Bouncers", "Shapes", "Particles"] {
            assert!(!shown(&h, name), "{name} belongs to a Balls scene");
        }
        // The Course is there already, and there is only one. (Its heading shows above Piece.)
        assert_eq!(h.query_all_by_label("Course").count(), 2, "the Course's row and the Course heading");
        h.get_by_label("Pour").click();
        h.run();
        let s = h.state();
        let added = s.selection.primary.expect("the new Pour is selected");
        assert_eq!(s.scene.things[&added].kind, water::POUR);
        assert!(s.scene.things[&added].slots.contains_key(&bpe_core::SlotId::Main));
    }

    #[test]
    fn a_rig_comes_with_four_spots_and_takes_a_new_light_inside() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        // The pointer, still on the Add thing button, sits on the last particles group, whose
        // menu covers Rig: point at another entry first so it closes.
        h.get_by_label("Balls").hover();
        h.run();
        h.get_by_label("Rig").click();
        h.run();
        let rig = h.state().selection.primary.expect("the rig is selected");
        let s = h.state();
        assert_eq!(s.scene.things[&rig].kind, "rig");
        assert_eq!(s.scene.children(rig).len(), 4, "four spots");
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Point light").click();
        h.run();
        let s = h.state();
        let light = s.selection.primary.unwrap();
        assert_eq!(s.scene.things[&light].parent, Some(rig), "inside the selected rig");
    }

    #[test]
    fn the_add_menu_has_a_text_heading_with_empty_text() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        let y = |h: &Harness<'_, State>, l: &str| h.get_by_label(l).rect().min.y;
        assert!(y(&h, "Shapes") < y(&h, "Text") && y(&h, "Text") < y(&h, "Lights"), "between Shapes and Lights");
        h.get_by_label("Empty text").click();
        h.run();
        let s = h.state();
        let id = s.selection.primary.expect("the new text is selected");
        assert_eq!(s.scene.things[&id].kind, bpe_kit::things::text::KIND);
        assert_eq!(s.scene.things[&id].parent, Some(ThingId::ROOT));
    }

    #[test]
    fn the_looks_submenu_adds_a_hook_title() {
        let mut h = harness();
        h.set_size(egui::vec2(900.0, 1200.0));
        h.run();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Looks").hover();
        h.run();
        h.get_by_label("Hook title").click();
        h.run();
        let s = h.state();
        let id = s.selection.primary.expect("the new text is selected");
        assert_eq!(s.scene.things[&id].name, "Hook title");
        let words =
            <bpe_kit::things::text::TextSettings as bpe_core::Settings>::from_params(&s.scene.things[&id].params);
        assert_eq!(words.words, "WAIT FOR\nTHE LAST\nONE…");
    }

    #[test]
    fn the_looks_submenu_scrolls_in_a_low_window() {
        // The review's find: two dozen looks ran past the window's bottom edge.
        let mut h = harness();
        h.set_size(egui::vec2(900.0, 500.0));
        h.run();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Looks").hover();
        h.run();
        let last = bpe_kit::things::text::looks::LOOKS.last().unwrap().name();
        h.get_by_label(last).scroll_to_me();
        h.run();
        let rect = h.get_by_label(last).rect();
        assert!(rect.bottom() <= 500.0, "{last} can be brought inside the window: {rect:?}");
        h.get_by_label(last).click();
        h.run();
        let s = h.state();
        assert_eq!(s.scene.things[&s.selection.primary.unwrap()].name, last);
    }

    #[test]
    fn particles_are_added_empty_or_with_a_starting_look() {
        use bpe_kit::things::particles::{BornFrom, KIND, ParticlesSettings};
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Empty").click();
        h.run();
        let empty = h.state().selection.primary.expect("the new thing is selected");
        assert_eq!(h.state().scene.things[&empty].kind, KIND);
        assert_eq!(h.state().scene.things[&empty].parent, Some(ThingId::ROOT));
        // A starting look from its group, inside the selected ball: it rides it.
        h.state_mut().selection.set(ThingId(2));
        // Room for the group's menu beside the Add thing menu.
        h.set_size(egui::vec2(900.0, 900.0));
        h.run();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Fire and energy").hover();
        h.run();
        h.get_by_label("Fire on a ball").click();
        h.run();
        let s = h.state();
        let fire = s.selection.primary.unwrap();
        assert_ne!(fire, empty);
        assert_eq!(s.scene.things[&fire].name, "Fire on a ball");
        assert_eq!(s.scene.things[&fire].parent, Some(ThingId(2)), "inside the selected ball");
        let source = <ParticlesSettings as bpe_core::Settings>::from_params(&s.scene.things[&fire].params);
        assert_eq!(source.from, BornFrom::RidingItsParent);
    }

    #[test]
    fn moire_adds_its_two_grids_from_the_experimental_group() {
        use bpe_kit::things::particles::KIND;
        let mut h = harness();
        h.set_size(egui::vec2(900.0, 900.0));
        h.run();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Experimental and psychedelic").hover();
        h.run();
        h.get_by_label("Moiré").click();
        h.run();
        let s = h.state();
        let names: Vec<&str> = s.scene.things.values().filter(|t| t.kind == KIND).map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.contains(&"Moiré") && names.contains(&"Moiré 2"));
        let picked = s.selection.primary.unwrap();
        assert_eq!(s.scene.things[&picked].name, "Moiré", "the first grid is selected");
    }

    #[test]
    fn a_selected_particles_thing_can_feed_a_new_empty_one() {
        use bpe_kit::things::particles::{BornFrom, FedWhen, KIND, ParticlesSettings};
        let mut h = harness();
        h.set_size(egui::vec2(900.0, 900.0));
        h.run();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Empty").click();
        h.run();
        let parent = h.state().selection.primary.unwrap();
        let name = h.state().scene.things[&parent].name.clone();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label(&format!("Empty, fed by {name}")).click();
        h.run();
        let s = h.state();
        let fed = s.selection.primary.unwrap();
        assert_ne!(fed, parent);
        assert_eq!(s.scene.things[&fed].kind, KIND);
        assert_eq!(s.scene.things[&fed].parent, Some(parent), "inside the one feeding it");
        let source = <ParticlesSettings as bpe_core::Settings>::from_params(&s.scene.things[&fed].params);
        assert_eq!((source.from, source.fed_when), (BornFrom::ItsParentsParticles, FedWhen::Die));
    }

    #[test]
    fn adding_into_a_selected_folder_puts_the_thing_inside() {
        let mut h = harness();
        let f = add_folder(&mut h);
        h.state_mut().selection.set(f);
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Balls").click();
        h.run();
        h.get_by_label("Plain").click();
        h.run();
        assert_eq!(h.state().scene.things[&ThingId(4)].parent, Some(f));
    }

    #[test]
    fn delete_removes_the_selected_thing_but_never_the_root() {
        let mut h = harness();
        h.get_by_label("Ball").click();
        h.run();
        h.key_press(Key::Delete);
        h.run();
        assert!(!h.state().scene.things.contains_key(&ThingId(2)));
        assert_eq!(h.state().selection.primary, None);
        h.state_mut().selection.set(ThingId::ROOT);
        h.key_press(Key::Delete);
        h.run();
        assert!(h.state().scene.things.contains_key(&ThingId::ROOT));
    }

    #[test]
    fn ctrl_click_extends_the_selection_and_delete_removes_it_all() {
        let mut h = harness();
        h.get_by_label("Shape").click();
        h.run();
        click_with(&mut h, "Ball", Modifiers::COMMAND);
        assert_eq!(h.state().selection.all(&h.state().scene), vec![ThingId(1), ThingId(2)]);
        // Ctrl-clicking again takes it out.
        click_with(&mut h, "Ball", Modifiers::COMMAND);
        assert_eq!(h.state().selection.all(&h.state().scene), vec![ThingId(1)]);
        click_with(&mut h, "Ball", Modifiers::COMMAND);
        h.key_press(Key::Delete);
        h.run();
        assert_eq!(h.state().scene.things.len(), 1);
        assert_eq!(h.state().selection, Selection::default());
    }

    #[test]
    fn shift_click_selects_the_rows_between() {
        let mut h = harness();
        let f = add_folder(&mut h);
        h.get_by_label("Shape").click();
        h.run();
        click_with(&mut h, "Folder", Modifiers::SHIFT);
        assert_eq!(h.state().selection.all(&h.state().scene), vec![ThingId(1), ThingId(2), f]);
    }

    #[test]
    fn the_filter_hides_other_rows() {
        let mut h = harness();
        // Typing goes to the focused field, and a click is what focuses it.
        h.get_by_label("Filter").click();
        h.run();
        h.get_by_label("Filter").type_text("hap");
        h.run();
        assert!(h.query_by_label("Shape").is_some());
        assert!(h.query_by_label("Ball").is_none());
    }

    #[test]
    fn a_filter_that_matches_nothing_says_so_and_can_be_cleared() {
        let mut h = harness();
        h.get_by_label("Filter").click();
        h.run();
        h.get_by_label("Filter").type_text("zzz");
        h.run();
        assert!(h.query_by_label("Ball").is_none());
        assert!(h.query_by_label("Nothing here matches \u{201c}zzz\u{201d}.").is_some());
        h.get_by_label("Clear filter").click();
        h.run();
        assert!(h.query_by_label("Ball").is_some(), "the rows are back");
        assert!(h.query_by_label("Clear filter").is_none());
    }

    #[test]
    fn double_clicking_a_name_renames_it_in_place() {
        let mut h = harness();
        h.get_by_label("Ball").click();
        h.step();
        h.get_by_label("Ball").click();
        h.run();
        assert_eq!(h.state().tree.renaming, Some(ThingId(2)));
        h.event(egui::Event::Text("Hero".into()));
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(h.state().tree.renaming, None);
        assert_eq!(h.state().scene.things[&ThingId(2)].name, "Hero");
        assert!(h.query_by_label("Hero").is_some());
    }

    #[test]
    fn a_duplicate_sits_beside_the_original_with_its_settings() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        scene.things.get_mut(&ThingId(2)).unwrap().params.set("radius", Value::Number(40.0));
        let copy = duplicate(&mut scene, &kit.registry, ThingId(2)).unwrap();
        assert_eq!(copy, ThingId(3));
        let (original, copied) = (&scene.things[&ThingId(2)], &scene.things[&ThingId(3)]);
        assert_eq!(copied.name, "Ball copy");
        assert_eq!(copied.parent, original.parent);
        assert_eq!(copied.params, original.params);
        assert!(copied.slots.keys().eq(original.slots.keys()), "the same slots, each with its own starter");
        assert_eq!(copied.transform, original.transform);
        assert_eq!(scene.order, vec![ThingId::ROOT, ThingId(1), ThingId(2), ThingId(3)]);
        assert_eq!(duplicate(&mut scene, &kit.registry, ThingId::ROOT), None);
    }

    #[test]
    fn a_duplicate_keeps_its_z_order_and_stick_to_screen_and_gets_its_own_colour() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        let ball = scene.things.get_mut(&ThingId(2)).unwrap();
        ball.z_order = 7;
        ball.screen = Some(true);
        ball.enabled = false;
        ball.tags.insert("hero".into());
        let copy = duplicate(&mut scene, &kit.registry, ThingId(2)).unwrap();
        let (original, copied) = (&scene.things[&ThingId(2)], &scene.things[&copy]);
        assert_eq!(copied.z_order, 7);
        assert_eq!(copied.screen, Some(true));
        assert!(!copied.enabled);
        assert_eq!(copied.tags, original.tags);
        assert_eq!((copied.id, copied.kind.as_str()), (copy, original.kind.as_str()));
        assert!(copied.colour.is_some() && copied.colour != original.colour, "a colour of its own");
        // Everything else is the original's.
        let same =
            bpe_core::Thing { id: original.id, name: original.name.clone(), colour: original.colour, ..copied.clone() };
        assert_eq!(&same, original);
    }

    #[test]
    fn renaming_a_thing_keeps_its_cards() {
        let mut h = harness();
        let cards = h.state().scene.things[&ThingId(2)].slots.clone();
        h.get_by_label("Ball").click();
        h.step();
        h.get_by_label("Ball").click();
        h.run();
        h.event(egui::Event::Text("Hero".into()));
        h.key_press(Key::Enter);
        h.run();
        let s = h.state();
        assert_eq!(s.scene.things[&ThingId(2)].name, "Hero");
        assert_eq!(s.scene.things[&ThingId(2)].slots, cards);
        assert!(h.query_by_label("Hero").is_some());
    }

    #[test]
    fn duplicating_gives_the_copy_its_own_cards_and_keys() {
        let kit = bpe_kit::kit();
        let reg = &kit.registry;
        let mut scene = bpe_kit::new_scene(reg);
        // The test ball's Glow layer's Strength.
        let glow = |t| Address::on(t, SlotId::Look, "2/strength");
        scene.set_key(reg, &glow(ThingId(2)), 1.0, Value::Number(0.5)).unwrap();
        let copy = duplicate(&mut scene, reg, ThingId(2)).unwrap();
        assert_eq!(scene.things[&copy].slots, scene.things[&ThingId(2)].slots);
        assert_eq!(scene.tracks[&glow(copy)], scene.tracks[&glow(ThingId(2))], "the copy's glow moves the same");
        scene.set_key(reg, &glow(copy), 1.0, Value::Number(0.9)).unwrap();
        assert_eq!(
            scene.value_at_time(reg, &glow(ThingId(2)), 1.0),
            Some(Value::Number(0.5)),
            "changing the copy leaves the original alone"
        );
    }

    #[test]
    fn undo_after_delete_brings_the_cards_back() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        let cards = scene.things[&ThingId(2)].slots.clone();
        let mut history = crate::history::History::default();
        history.record(scene.clone(), true);
        scene.remove_thing(ThingId(2)).unwrap();
        assert!(history.undo(&mut scene));
        assert_eq!(scene.things[&ThingId(2)].slots, cards);
    }

    #[test]
    fn moving_a_thing_out_of_a_folder_keeps_its_look() {
        let mut h = harness();
        let f = add_folder(&mut h);
        let look = {
            let s = h.state_mut();
            let glow = Address::on(ThingId(2), SlotId::Look, "2/strength");
            s.scene.set_at(&s.kit.registry, &glow, Value::Number(0.7)).unwrap();
            s.scene.set_parent(ThingId(2), f, Attach::Group).unwrap();
            s.resolved = resolve(&s.scene, &s.kit.registry);
            s.scene.things[&ThingId(2)].slots[&SlotId::Look].clone()
        };
        h.run();
        let from = h.get_by_label("Ball").rect().center();
        let arena = h.get_by_label("Shape").rect();
        drag(&mut h, from, egui::pos2(arena.center().x, arena.top() + 1.0), Modifiers::NONE);
        let s = h.state();
        assert_eq!(s.scene.things[&ThingId(2)].parent, Some(ThingId::ROOT));
        assert_eq!(s.scene.things[&ThingId(2)].slots[&SlotId::Look], look);
    }

    #[test]
    fn problems_are_said_in_plain_words() {
        let p = Problem {
            thing: ThingId(2),
            slot: Some(SlotId::Look),
            kind: ProblemKind::UnknownCardKind("look.x".into()),
        };
        assert_eq!(problem_words(&p), "Look uses \"look.x\", which isn't installed or doesn't fit here");
        let p = Problem { thing: ThingId(2), slot: None, kind: ProblemKind::UnknownKind("blob".into()) };
        assert_eq!(problem_words(&p), "Its kind \"blob\" isn't installed");
        let p = Problem { thing: ThingId(1), slot: None, kind: ProblemKind::WrongScene("balls".into()) };
        assert_eq!(problem_words(&p), "Its kind \"balls\" doesn't go in this kind of scene, so it is left out");
    }

    #[test]
    fn the_root_has_no_eye_and_other_things_can_be_hidden() {
        let mut h = harness();
        assert!(h.query_by_label("Hide Scene settings").is_none());
        h.get_by_label("Hide Ball").click();
        h.run();
        assert!(!h.state().scene.things[&ThingId(2)].enabled);
        h.get_by_label("Show Ball").click();
        h.run();
        assert!(h.state().scene.things[&ThingId(2)].enabled);
    }

    #[test]
    fn icons_exist_for_every_kit_kind() {
        let reg = bpe_kit::registry();
        for kind in reg.things() {
            assert_ne!(icon_shape(kind.id()), Icon::Diamond, "{} has no icon of its own", kind.id());
        }
        assert_eq!(icon_shape("something-else"), Icon::Diamond);
    }

    #[test]
    fn drop_zones_split_a_row_in_three() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 20.0));
        assert_eq!(drop_action(rect, egui::pos2(10.0, 2.0), false), Drop::Before);
        assert_eq!(drop_action(rect, egui::pos2(10.0, 19.0), false), Drop::After);
        assert_eq!(drop_action(rect, egui::pos2(10.0, 10.0), false), Drop::Into(Attach::Group));
        assert!(matches!(
            drop_action(rect, egui::pos2(10.0, 10.0), true),
            Drop::Into(Attach::Ride { turn_with_parent: true, .. })
        ));
    }

    #[test]
    fn applying_drops_regroups_reorders_and_refuses_loops() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        let f = scene.add_thing(&kit.registry, "folder", ThingId::ROOT).unwrap();
        apply_drop(&mut scene, ThingId(2), f, Drop::Into(Attach::Group)).unwrap();
        assert_eq!(scene.things[&ThingId(2)].parent, Some(f));
        apply_drop(&mut scene, ThingId(2), ThingId(1), Drop::Before).unwrap();
        assert_eq!(scene.order, vec![ThingId::ROOT, ThingId(2), ThingId(1), f]);
        apply_drop(&mut scene, f, ThingId(2), Drop::After).unwrap();
        assert_eq!(scene.order, vec![ThingId::ROOT, ThingId(2), f, ThingId(1)]);
        scene.things.get_mut(&ThingId(2)).unwrap().transform.position = glam::Vec2::new(50.0, 0.0);
        let ride = Attach::Ride { offset: glam::Vec2::ZERO, turn_with_parent: true, item: None };
        apply_drop(&mut scene, ThingId(2), ThingId(1), Drop::Into(ride)).unwrap();
        assert!(
            matches!(scene.things[&ThingId(2)].attach, Attach::Ride { offset, .. } if offset == glam::Vec2::new(50.0, 0.0))
        );
        // Moved beside the folder, the rider keeps riding its new parent from the same spot.
        apply_drop(&mut scene, ThingId(2), f, Drop::Before).unwrap();
        assert_eq!(scene.things[&ThingId(2)].parent, Some(ThingId::ROOT));
        assert_eq!(scene.things[&ThingId(2)].attach, Attach::Group);
        assert_eq!(scene.things[&ThingId(2)].transform.position, glam::Vec2::new(50.0, 0.0));
        // Back under the shape, nothing can make the shape hang under it.
        apply_drop(&mut scene, ThingId(2), ThingId(1), Drop::Into(Attach::Group)).unwrap();
        assert!(matches!(
            apply_drop(&mut scene, ThingId(1), ThingId(2), Drop::Into(Attach::Group)),
            Err(EditError::WouldLoop)
        ));
        assert!(matches!(apply_drop(&mut scene, f, ThingId::ROOT, Drop::Before), Err(EditError::Root)));
        // Dropping a thing on itself changes nothing.
        let before = scene.clone();
        apply_drop(&mut scene, f, f, Drop::Into(Attach::Group)).unwrap();
        assert_eq!(scene, before);
    }

    #[test]
    fn grouping_a_rider_back_under_its_parent_keeps_its_place() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        scene.things.get_mut(&ThingId(1)).unwrap().transform.position = glam::Vec2::new(100.0, 100.0);
        let ride = Attach::Ride { offset: glam::Vec2::new(10.0, 0.0), turn_with_parent: true, item: None };
        scene.set_parent(ThingId(2), ThingId(1), ride).unwrap();
        reattach(&mut scene, ThingId(2), Attach::Group).unwrap();
        assert_eq!(scene.things[&ThingId(2)].attach, Attach::Group);
        assert_eq!(scene.things[&ThingId(2)].transform.position, glam::Vec2::new(110.0, 100.0));
        reattach(&mut scene, ThingId(2), ride).unwrap();
        assert!(
            matches!(scene.things[&ThingId(2)].attach, Attach::Ride { offset, .. } if offset == glam::Vec2::new(10.0, 0.0))
        );
        // Already riding, a new offset (typed in the inspector) is taken as it is.
        let typed = Attach::Ride { offset: glam::Vec2::new(0.0, -100.0), turn_with_parent: false, item: None };
        reattach(&mut scene, ThingId(2), typed).unwrap();
        assert_eq!(scene.things[&ThingId(2)].attach, typed);
        assert!(matches!(reattach(&mut scene, ThingId::ROOT, Attach::Group), Err(EditError::Root)));
    }

    #[test]
    fn a_rider_dropped_at_the_top_level_keeps_its_place_and_turned_parents_are_measured_right() {
        let kit = bpe_kit::kit();
        let mut scene = bpe_kit::new_scene(&kit.registry);
        let f = scene.add_thing(&kit.registry, "folder", ThingId::ROOT).unwrap();
        scene.things.get_mut(&ThingId(1)).unwrap().transform.position = glam::Vec2::new(100.0, 100.0);
        let ride = Attach::Ride { offset: glam::Vec2::new(0.0, -50.0), turn_with_parent: true, item: None };
        scene.set_parent(ThingId(2), ThingId(1), ride).unwrap();
        // Dropped beside the folder at the top level, the balls stop riding where they were.
        apply_drop(&mut scene, ThingId(2), f, Drop::Before).unwrap();
        assert_eq!(scene.things[&ThingId(2)].parent, Some(ThingId::ROOT));
        assert_eq!(scene.things[&ThingId(2)].attach, Attach::Group);
        assert_eq!(scene.things[&ThingId(2)].transform.position, glam::Vec2::new(100.0, 50.0));
        // The arena is turned a quarter: riding it from (100, 50) is an offset of (-50, 0) before
        // the turn, which the turn puts above the centre.
        scene.things.get_mut(&ThingId(1)).unwrap().transform.rotation = std::f32::consts::FRAC_PI_2;
        apply_drop(&mut scene, ThingId(2), ThingId(1), Drop::Into(ride)).unwrap();
        let Attach::Ride { offset, .. } = scene.things[&ThingId(2)].attach else { panic!() };
        assert!((offset - glam::Vec2::new(-50.0, 0.0)).length() < 1e-3, "{offset:?}");
        assert!((world_position(&scene, ThingId(2)).unwrap() - glam::Vec2::new(100.0, 50.0)).length() < 1e-3);
        // A folder riding the shape carries its own riders' places along.
        apply_drop(&mut scene, f, ThingId(1), Drop::Into(ride)).unwrap();
        apply_drop(&mut scene, ThingId(2), f, Drop::Into(ride)).unwrap();
        assert!((world_position(&scene, ThingId(2)).unwrap() - glam::Vec2::new(100.0, 50.0)).length() < 1e-3);
    }

    #[test]
    fn a_collapsed_folder_hides_its_children_and_a_rider_shows_a_hook() {
        let mut h = harness();
        {
            let s = h.state_mut();
            let f = s.scene.add_thing(&s.kit.registry, "folder", ThingId::ROOT).unwrap();
            s.scene.set_parent(ThingId(2), f, Attach::Group).unwrap();
            let ride = Attach::Ride { offset: glam::Vec2::ZERO, turn_with_parent: true, item: None };
            s.scene.set_parent(ThingId(1), ThingId(2), ride).unwrap();
            s.resolved = resolve(&s.scene, &s.kit.registry);
        }
        h.run();
        assert!(h.query_by_label("Ball").is_some());
        assert!(h.query_by_label("Rides on Ball").is_some());
        h.get_by_label("Collapse Folder").click();
        h.run();
        assert!(h.query_by_label("Ball").is_none());
        assert!(h.query_by_label("Shape").is_none());
        h.get_by_label("Expand Folder").click();
        h.run();
        assert!(h.query_by_label("Ball").is_some());
    }

    #[test]
    fn dragging_a_row_onto_a_folder_groups_it_there() {
        let mut h = harness();
        let f = add_folder(&mut h);
        let from = h.get_by_label("Ball").rect().center();
        let to = h.get_by_label("Folder").rect().center();
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().scene.things[&ThingId(2)].parent, Some(f));
        assert_eq!(h.state().scene.things[&ThingId(2)].attach, Attach::Group);
        // Dragging it back out, onto the top edge of the shape's row, puts it before the shape.
        let from = h.get_by_label("Ball").rect().center();
        let arena = h.get_by_label("Shape").rect();
        drag(&mut h, from, egui::pos2(arena.center().x, arena.top() + 1.0), Modifiers::NONE);
        assert_eq!(h.state().scene.order, vec![ThingId::ROOT, ThingId(2), ThingId(1), f]);
        // A thing can't be dropped into itself: the status line says so.
        let from = h.get_by_label("Scene settings").rect().center();
        let to = h.get_by_label("Folder").rect().center();
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().scene.things[&ThingId::ROOT].parent, None);
        assert!(h.state().messages.is_empty(), "the root isn't draggable at all: {:?}", h.state().messages);
    }

    #[test]
    fn dragging_with_alt_makes_the_thing_ride() {
        let mut h = harness();
        let from = h.get_by_label("Ball").rect().center();
        let to = h.get_by_label("Shape").rect().center();
        drag(&mut h, from, to, Modifiers::ALT);
        let thing = &h.state().scene.things[&ThingId(2)];
        assert_eq!(thing.parent, Some(ThingId(1)));
        assert!(matches!(thing.attach, Attach::Ride { .. }), "{:?}", thing.attach);
    }

    #[test]
    fn making_a_folder_from_the_tree_keeps_looks() {
        let mut h = harness();
        let before = {
            let s = h.state_mut();
            let glow = Address::on(ThingId(2), SlotId::Look, "2/strength");
            s.scene.set_at(&s.kit.registry, &glow, Value::Number(0.7)).unwrap();
            s.resolved = resolve(&s.scene, &s.kit.registry);
            s.selection.set(ThingId(1));
            s.selection.extra.insert(ThingId(2));
            s.resolved.things[&ThingId(2)].slots[&SlotId::Look].params.clone()
        };
        h.run();
        h.get_by_label("Shape").click_secondary();
        h.run();
        h.get_by_label("Make folder from selection").click();
        h.run();
        let s = h.state();
        let folder = s.scene.things[&ThingId(2)].parent.unwrap();
        assert_eq!(s.scene.things[&folder].kind, "folder");
        let now = resolve(&s.scene, &s.kit.registry).things[&ThingId(2)].slots[&SlotId::Look].params.clone();
        assert_eq!(now, before);
    }

    #[test]
    fn camera_cannot_be_deleted_or_doubled() {
        let mut h = harness();
        let s = h.state_mut();
        let cam = bpe_kit::ensure_camera(&mut s.scene, &s.kit.registry);
        s.resolved = resolve(&s.scene, &s.kit.registry);
        h.run();
        h.get_by_label("Camera").click();
        h.run();
        h.key_press(Key::Delete);
        h.run();
        assert!(h.state().scene.things.contains_key(&cam));
        h.get_by_label("+ Add thing").click();
        h.run();
        assert!(h.query_by_label("Camera").is_none() || h.query_all_by_label("Camera").count() == 1);
        assert!(duplicate(&mut h.state_mut().scene, &bpe_kit::registry(), cam).is_none());
    }

    #[test]
    fn the_add_menu_adds_a_ball_wearing_a_favourite_look() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Balls").click();
        h.run();
        for look in bpe_kit::ready_looks::favourites("balls") {
            assert!(h.query_by_label(look.name).is_some(), "{} in the menu", look.name);
        }
        h.get_by_label("Chrome").click();
        h.run();
        let s = h.state();
        let id = s.selection.primary.expect("the new balls are selected");
        let card = s.scene.card(id, bpe_core::SlotId::Look).unwrap();
        let shine = bpe_kit::modules::look::layers::SHINE;
        assert!(card.layers.iter().any(|l| l.kind == shine), "it wears Chrome");
    }

    #[test]
    fn more_looks_adds_a_plain_emitter_for_the_looks_tab() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Emitter").click();
        h.run();
        h.get_by_label("More looks…").click();
        h.run();
        let s = h.state();
        let id = s.selection.primary.expect("the new emitter is selected");
        assert_eq!(s.scene.things[&id].kind, bpe_kit::things::emitter::KIND);
        assert!(s.outcomes_looks, "it opens on its Looks tab");
    }

    #[test]
    fn the_add_menu_says_what_it_added() {
        let mut h = harness();
        h.get_by_label("+ Add thing").click();
        h.run();
        h.get_by_label("Balls").click();
        h.run();
        h.get_by_label("Plain").click();
        h.run();
        assert_eq!(h.state().added, [ThingId(3)]);
    }

    #[test]
    fn a_row_menu_changes_the_track_colour() {
        let mut h = harness();
        let before = h.state().scene.clone();
        let teal = TrackColour([0x3f, 0xd6, 0xb5]);
        assert_ne!(before.things[&ThingId(2)].colour, Some(teal));
        h.get_by_label("Ball").click_secondary();
        h.run();
        h.get_by_label("Colour").click();
        h.run();
        h.get_by_label("Colour hex").click();
        h.run();
        h.get_by_label("Colour hex").type_text("#3fd6b5");
        h.run();
        let s = h.state_mut();
        assert_eq!(s.scene.things[&ThingId(2)].colour, Some(teal));
        assert_eq!(s.history.undo.len(), 1, "one undo step");
        assert!(s.history.undo(&mut s.scene));
        assert_eq!(s.scene, before);
    }

    #[test]
    fn move_into_puts_a_thing_in_a_folder() {
        let mut h = harness();
        let f = add_folder(&mut h);
        let before = h.state().scene.clone();
        let row = h.get_by_label("Folder").rect();
        h.get_by_label("Ball").click_secondary();
        h.run();
        h.get_by_label("Move into").click();
        h.run();
        // The folder's name shows on its row and in the menu.
        h.get_all_by_label("Folder").find(|n| n.rect() != row).expect("the folder is offered").click();
        h.run();
        let s = h.state_mut();
        assert_eq!(s.scene.things[&ThingId(2)].parent, Some(f));
        assert_eq!(s.history.undo.len(), 1, "one undo step");
        assert!(s.history.undo(&mut s.scene));
        assert_eq!(s.scene, before);
    }

    #[test]
    fn move_into_leaves_out_the_thing_and_whats_under_it() {
        let mut h = harness();
        let f = add_folder(&mut h);
        {
            let s = h.state_mut();
            s.scene.set_parent(ThingId(2), f, Attach::Group).unwrap();
            s.resolved = resolve(&s.scene, &s.kit.registry);
        }
        h.run();
        let rows = |h: &Harness<'_, State>, name: &str| h.query_all_by_label(name).count();
        let (folder, ball, arena, root) =
            (rows(&h, "Folder"), rows(&h, "Ball"), rows(&h, "Shape"), rows(&h, "Scene settings"));
        h.get_by_label("Folder").click_secondary();
        h.run();
        h.get_by_label("Move into").click();
        h.run();
        assert_eq!(rows(&h, "Folder"), folder, "not the folder itself");
        assert_eq!(rows(&h, "Ball"), ball, "not what is in it");
        assert_eq!(rows(&h, "Shape"), arena, "only folders and the root are offered");
        assert_eq!(rows(&h, "Scene settings"), root, "not where it already is");
        h.key_press(Key::Escape);
        h.run();
        h.get_by_label("Ball").click_secondary();
        h.run();
        h.get_by_label("Move into").click();
        h.run();
        assert_eq!(rows(&h, "Scene settings"), root + 1, "a thing in a folder can go back to the top");
        assert_eq!(rows(&h, "Folder"), folder, "not the folder it is already in");
    }

    #[test]
    fn move_into_is_off_with_no_folder_to_move_into() {
        let mut h = harness();
        let before = h.state().scene.clone();
        h.get_by_label("Ball").click_secondary();
        h.run();
        let entry = h.get_by_label("Move into");
        assert!(entry.accesskit_node().is_disabled(), "nothing to move into at the top with no folders");
        entry.click();
        h.run();
        assert_eq!(h.query_all_by_label("Scene settings").count(), 1, "no submenu opens");
        assert_eq!(h.state().scene, before);
    }
}
