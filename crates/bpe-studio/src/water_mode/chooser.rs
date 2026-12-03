//! The New scene chooser: Balls, Water, Army, Sand or Light, shown when the app opens and by New. A Water
//! scene then picks one of the seven looks or Plain (`ReadyLook`) and a room to start carving from
//! (`StartingRoom`, water fixes R2), and starts in them (`start_water_scene_in`); an Army scene
//! starts empty (`new_army_scene`); a Sand scene starts with beach sand pouring into an open box
//! (`new_sand_scene`, Sand S2); a Light scene with a white beam splitting in a prism (`new_light_scene`, Light
//! part 2).

use std::sync::Arc;

use bpe_core::SimKind;
use bpe_kit::modules::water::{CarveMask, SCREEN, StartingRoom};
use bpe_kit::things::water::{NEW_NAME, ReadyLook};
use eframe::egui::{self, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::style;

/// The name a new Balls scene has until it is given one.
pub const BALLS_NAME: &str = "New scene";

/// What a new scene is to be.
#[derive(Clone, Debug, PartialEq)]
pub struct NewScene {
    pub sim: SimKind,
    /// A Water scene's starting look (Plain for a Balls scene).
    pub look: ReadyLook,
    /// A Water scene's starting room (All rock for a Balls scene).
    pub room: StartingRoom,
    pub name: String,
}

impl NewScene {
    /// The blank Balls project.
    #[cfg(test)]
    pub fn balls() -> Self {
        Self { sim: SimKind::Balls, look: ReadyLook::Plain, room: StartingRoom::AllRock, name: BALLS_NAME.into() }
    }

    /// A Water scene with `look`, all rock.
    #[cfg(test)]
    pub fn water(look: ReadyLook) -> Self {
        Self { sim: SimKind::Water, look, room: StartingRoom::AllRock, name: NEW_NAME.into() }
    }

    /// An empty Army scene.
    #[cfg(test)]
    pub fn army() -> Self {
        Self {
            sim: SimKind::Army,
            look: ReadyLook::Plain,
            room: StartingRoom::AllRock,
            name: bpe_kit::things::army::NEW_NAME.into(),
        }
    }

    /// A new Sand scene: beach sand pouring into an open box.
    #[cfg(test)]
    pub fn sand() -> Self {
        Self {
            sim: SimKind::Sand,
            look: ReadyLook::Plain,
            room: StartingRoom::AllRock,
            name: bpe_kit::things::sand::NEW_NAME.into(),
        }
    }

    /// A new Light scene: a white beam splitting in a prism.
    #[cfg(test)]
    pub fn light() -> Self {
        Self {
            sim: SimKind::Light,
            look: ReadyLook::Plain,
            room: StartingRoom::AllRock,
            name: bpe_kit::things::light_table::NEW_NAME.into(),
        }
    }
}

/// Which page of the chooser shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Balls, Water, Army, Sand or Light.
    Kind,
    /// A Water scene's look.
    Look,
}

/// The chooser while it is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Chooser {
    pub step: Step,
    pub sim: SimKind,
    pub look: ReadyLook,
    pub room: StartingRoom,
    pub name: String,
    /// The name was typed, so picking the other kind leaves it alone.
    pub named: bool,
    /// Shown as the app opens: there is nothing to go back to, so no Cancel.
    pub at_start: bool,
}

impl Chooser {
    /// The chooser the app opens on.
    pub fn at_start() -> Self {
        Self {
            step: Step::Kind,
            sim: SimKind::Balls,
            look: ReadyLook::Plain,
            room: StartingRoom::AllRock,
            name: BALLS_NAME.into(),
            named: false,
            at_start: true,
        }
    }

    /// The chooser New shows over the open scene.
    pub fn for_new() -> Self {
        Self { at_start: false, ..Self::at_start() }
    }

    fn pick(&mut self, sim: SimKind) {
        self.sim = sim;
        if !self.named {
            self.name = default_name(sim).into();
        }
    }

    fn made(&self) -> NewScene {
        let water = self.sim == SimKind::Water;
        let look = if water { self.look } else { ReadyLook::Plain };
        let room = if water { self.room } else { StartingRoom::AllRock };
        let name = self.name.trim();
        let name = if name.is_empty() { default_name(self.sim) } else { name };
        NewScene { sim: self.sim, look, room, name: name.into() }
    }
}

fn default_name(sim: SimKind) -> &'static str {
    match sim {
        SimKind::Balls => BALLS_NAME,
        SimKind::Water => NEW_NAME,
        SimKind::Army => bpe_kit::things::army::NEW_NAME,
        SimKind::Sand => bpe_kit::things::sand::NEW_NAME,
        SimKind::Light => bpe_kit::things::light_table::NEW_NAME,
    }
}

/// What the chooser was answered with.
#[derive(Clone, Debug, PartialEq)]
pub enum ChooserOutcome {
    Create(NewScene),
    /// Open a scene…
    Open,
    Cancel,
}

/// Five across (room for a sixth later at this width, Light part 6).
const KIND_TILE: Vec2 = Vec2::new(180.0, 226.0);
const KIND_PICTURE: f32 = 104.0;
const LOOK_TILE: Vec2 = Vec2::new(162.0, 150.0);
const LOOK_PICTURE: f32 = 78.0;
const WIDTH: f32 = 5.0 * KIND_TILE.x + 4.0 * 12.0;
/// The seven rooms in one row across the page.
const ROOM_TILE: Vec2 = Vec2::new(90.0, 142.0);
const ROOM_GAP: f32 = (WIDTH - 7.0 * ROOM_TILE.x) / 6.0;
/// A room's picture: the course, upright (9:16, so a pixel of it at `ROOM_PIXELS` is a square ten of the
/// course's across).
const ROOM_PICTURE: Vec2 = Vec2::new(54.0, 96.0);

/// Shows the chooser as a dialog and says how it was answered, if it was.
pub fn show(ctx: &egui::Context, chooser: &mut Chooser) -> Option<ChooserOutcome> {
    let mut outcome = None;
    let modal = egui::Modal::new(egui::Id::unique("new-scene")).show(ctx, |ui| {
        ui.set_width(WIDTH);
        outcome = match chooser.step {
            Step::Kind => kind_page(ui, chooser),
            Step::Look => look_page(ui, chooser),
        };
    });
    if outcome.is_none() && !chooser.at_start && modal.should_close() {
        outcome = Some(ChooserOutcome::Cancel);
    }
    outcome
}

fn kind_page(ui: &mut Ui, chooser: &mut Chooser) -> Option<ChooserOutcome> {
    let mut outcome = None;
    ui.heading("New scene");
    ui.label(
        RichText::new(
            "What does this scene simulate? Each kind has its own editor, physics and lighting, built for that \
             kind alone.",
        )
        .color(style::MUTED),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let balls = "Bouncing balls, rings, emitters, rules and hit sounds. The editor you know: things in a tree \
                     with their cards.";
        let water = "Liquids running through courses: streams, pools, slopes and openings. Its own course \
                     builder, water physics and water lighting.";
        let army = "Squads of spearmen, archers and riders that fight on their own on a grass field. Place \
                    them, press Play and watch.";
        let sand = "Real grains, from extremely fine sand to rocks, poured through a course you carve. Every \
                    grain is its own stone.";
        let light = "Light through glass on a table: beams, lasers and lamps that bend, split into rainbows and \
                     bounce off mirrors.";
        let kinds = [
            (SimKind::Balls, "Balls", balls),
            (SimKind::Water, "Water", water),
            (SimKind::Army, "Army", army),
            (SimKind::Sand, "Sand", sand),
            (SimKind::Light, "Light", light),
        ];
        for (sim, title, words) in kinds {
            let on = chooser.sim == sim;
            let tile = tile(ui, KIND_TILE, KIND_PICTURE, title, words, on, |ui, rect| match sim {
                SimKind::Balls => balls_picture(ui, rect),
                SimKind::Water => water_picture(ui, rect, ReadyLook::Plain),
                SimKind::Army => army_picture(ui, rect),
                SimKind::Sand => sand_picture(ui, rect),
                SimKind::Light => light_picture(ui, rect),
            });
            if tile.clicked() {
                chooser.pick(sim);
            }
            if tile.double_clicked() && sim != SimKind::Water {
                outcome = Some(ChooserOutcome::Create(chooser.made()));
            }
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        let name = ui.add(egui::TextEdit::singleline(&mut chooser.name).desired_width(260.0)).labelled_by(label.id);
        if name.changed() {
            chooser.named = true;
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui.button("Open a scene…").on_hover_text("Open a scene you saved before, instead of starting one").clicked()
        {
            outcome = Some(ChooserOutcome::Open);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match chooser.sim {
            SimKind::Balls => {
                if ui.add(style::primary_button("Create Balls scene")).clicked() {
                    outcome = Some(ChooserOutcome::Create(chooser.made()));
                }
                cancel(ui, chooser, &mut outcome);
            }
            SimKind::Water => {
                if ui.add(style::primary_button("Next")).on_hover_text("Pick how the water looks").clicked() {
                    chooser.step = Step::Look;
                }
                cancel(ui, chooser, &mut outcome);
            }
            SimKind::Army => {
                if ui.add(style::primary_button("Create Army scene")).clicked() {
                    outcome = Some(ChooserOutcome::Create(chooser.made()));
                }
                cancel(ui, chooser, &mut outcome);
            }
            SimKind::Sand => {
                if ui.add(style::primary_button("Create Sand scene")).clicked() {
                    outcome = Some(ChooserOutcome::Create(chooser.made()));
                }
                cancel(ui, chooser, &mut outcome);
            }
            SimKind::Light => {
                if ui.add(style::primary_button("Create Light scene")).clicked() {
                    outcome = Some(ChooserOutcome::Create(chooser.made()));
                }
                cancel(ui, chooser, &mut outcome);
            }
        });
    });
    outcome
}

fn cancel(ui: &mut Ui, chooser: &Chooser, outcome: &mut Option<ChooserOutcome>) {
    if !chooser.at_start && ui.button("Cancel").clicked() {
        *outcome = Some(ChooserOutcome::Cancel);
    }
}

fn look_page(ui: &mut Ui, chooser: &mut Chooser) -> Option<ChooserOutcome> {
    let mut outcome = None;
    ui.heading("New Water scene");
    ui.label(
        RichText::new(
            "Pick a look and a room to start from. You can change everything afterwards: Use a look on the \
             stage swaps the look, and Carve reshapes the course.",
        )
        .color(style::MUTED),
    );
    ui.add_space(10.0);
    for row in ReadyLook::ALL.chunks(4) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for &look in row {
                let on = chooser.look == look;
                let tile = tile(ui, LOOK_TILE, LOOK_PICTURE, look.title(), look.words(), on, |ui, rect| {
                    water_picture(ui, rect, look);
                });
                if tile.clicked() {
                    chooser.look = look;
                }
                if tile.double_clicked() {
                    outcome = Some(ChooserOutcome::Create(chooser.made()));
                }
            }
        });
        ui.add_space(8.0);
    }
    ui.label(RichText::new("Start from").font(style::semibold(13.0)));
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROOM_GAP;
        for room in StartingRoom::ALL {
            let tile = room_tile(ui, room, chooser.look, chooser.room == room);
            if tile.clicked() {
                chooser.room = room;
            }
            if tile.double_clicked() {
                outcome = Some(ChooserOutcome::Create(chooser.made()));
            }
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui.button("Back").clicked() {
            chooser.step = Step::Kind;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(style::primary_button("Create Water scene")).clicked() {
                outcome = Some(ChooserOutcome::Create(chooser.made()));
            }
            cancel(ui, chooser, &mut outcome);
        });
    });
    outcome
}

/// One tile: a picture, a title and a line or two of words, ringed when picked.
fn tile(
    ui: &mut Ui,
    size: Vec2,
    picture_height: f32,
    title: &str,
    words: &str,
    on: bool,
    picture: impl FnOnce(&Ui, Rect),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, title));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), picture_height));
    let ink = tile_frame(ui, rect, &response, on, |ui| picture(ui, top));
    let left = rect.left() + 10.0;
    let width = rect.width() - 20.0;
    // (The kind tiles are big, the looks' small.)
    let big = size.x > 170.0;
    let name = ui.painter().layout_no_wrap(title.to_owned(), style::semibold(if big { 15.0 } else { 12.5 }), ink);
    let under = top.bottom() + 8.0 + name.size().y + 4.0;
    ui.painter().galley(Pos2::new(left, top.bottom() + 8.0), name, ink);
    let small = FontId::proportional(if big { 12.0 } else { 10.5 });
    let text = ui.painter().layout(words.to_owned(), small, style::MUTED, width);
    ui.painter().galley(Pos2::new(left, under), text, style::MUTED);
    response
}

/// A tile's ground and ring, with `inside` drawn between them; says the ink its words take.
fn tile_frame(ui: &Ui, rect: Rect, response: &egui::Response, on: bool, inside: impl FnOnce(&Ui)) -> egui::Color32 {
    let fill = if on { style::SELECTED } else { style::RAISED };
    ui.painter().rect_filled(rect, style::RADIUS, fill);
    inside(ui);
    let ring = if on {
        Stroke::new(1.5, style::TEXT)
    } else if response.hovered() {
        Stroke::new(1.0, style::MUTED)
    } else {
        Stroke::new(1.0, style::LINE)
    };
    ui.painter().rect_stroke(rect, style::RADIUS, ring, egui::StrokeKind::Inside);
    if on { style::TEXT_STRONG } else { style::TEXT }
}

/// A starting room's tile: its course in small, in the look's colours, and its name (what it is
/// shows on hover).
fn room_tile(ui: &mut Ui, room: StartingRoom, look: ReadyLook, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(ROOM_TILE, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, room.title()));
    if ui.is_rect_visible(rect) {
        let picture =
            Rect::from_min_size(Pos2::new(rect.center().x - ROOM_PICTURE.x / 2.0, rect.top() + 8.0), ROOM_PICTURE);
        let ink = tile_frame(ui, rect, &response, on, |ui| room_picture(ui, picture, room, look));
        // (Each line centred under the picture.)
        let mut job =
            egui::text::LayoutJob::simple(room.title().to_owned(), style::semibold(11.5), ink, rect.width() - 12.0);
        job.halign = egui::Align::Center;
        let name = ui.painter().layout_job(job);
        ui.painter().galley(Pos2::new(rect.center().x, picture.bottom() + 6.0), name, ink);
    }
    response.on_hover_text(room.words())
}

/// How open each pixel of a room's picture is (0 rock to 1 open), worked out once a run.
fn room_openness(ctx: &egui::Context, room: StartingRoom) -> Arc<Vec<f32>> {
    let id = egui::Id::unique(("starting room openness", room));
    if let Some(kept) = ctx.data(|d| d.get_temp::<Arc<Vec<f32>>>(id)) {
        return kept;
    }
    let [w, h] = ROOM_PIXELS;
    let mask = CarveMask::build(SCREEN, &room.strokes(SCREEN));
    let texel = SCREEN.x / w as f32;
    let open: Vec<f32> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let p = (glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * texel) - SCREEN / 2.0;
            (0.5 + mask.at(p) / texel).clamp(0.0, 1.0)
        })
        .collect();
    let open = Arc::new(open);
    ctx.data_mut(|d| d.insert_temp(id, open.clone()));
    open
}

/// A room's picture's size in pixels (twice what it shows at, for sharp screens).
const ROOM_PIXELS: [usize; 2] = [(ROOM_PICTURE.x * 2.0) as usize, (ROOM_PICTURE.y * 2.0) as usize];

/// A starting room in small: its course, rock in the look's solid colour round the open room.
fn room_picture(ui: &Ui, rect: Rect, room: StartingRoom, look: ReadyLook) {
    let ctx = ui.ctx();
    let id = egui::Id::unique(("starting room picture", room, look));
    let texture = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let solid = style::video_bytes(look.swatch().1);
        let pixels =
            room_openness(ctx, room).iter().map(|t| solid.lerp_to_gamma(style::chooser::WATER_BACK, *t)).collect();
        let image = egui::ColorImage::new(ROOM_PIXELS, pixels);
        let texture = ctx.load_texture(format!("starting room {}", room.title()), image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, style::UNTINTED);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, style::LINE), egui::StrokeKind::Outside);
}

/// A Balls scene in small: a ring on a dark ground with three balls in it.
fn balls_picture(ui: &Ui, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, style::chooser::BALLS_GROUND);
    let c = rect.center();
    let r = rect.height() * 0.4;
    painter.circle_stroke(c, r, Stroke::new(2.0, style::chooser::BALLS_RING));
    let spots = [(-0.35, 0.2, 0.2), (0.3, -0.25, 0.14), (0.15, 0.45, 0.1)];
    for ((x, y, size), colour) in spots.into_iter().zip(style::chooser::BALLS) {
        painter.circle_filled(c + Vec2::new(x, y) * r, size * r, colour);
    }
}

/// An Army scene in small: two blocks of fighters on the grass, Blue below and Red above.
fn army_picture(ui: &Ui, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, style::army::ground());
    let (w, h) = (rect.width(), rect.height());
    let r = h * 0.035;
    for (side, y) in [(bpe_army::Side::Red, 0.28), (bpe_army::Side::Blue, 0.72)] {
        for row in 0..3 {
            for col in 0..9 {
                let at = rect.min + Vec2::new(w * (0.32 + col as f32 * 0.045), h * (y - 0.08 + row as f32 * 0.08));
                painter.circle_filled(at, r, style::army::main(side));
            }
        }
    }
}

/// A Sand scene in small: a heap of grains under a spout pouring onto it.
fn sand_picture(ui: &Ui, rect: Rect) {
    use style::chooser::{SAND_BACK, SAND_GRAINS, SAND_ROCK};
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, SAND_ROCK);
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + Vec2::new(x * w, y * h);
    painter.rect_filled(Rect::from_min_max(at(0.12, 0.08), at(0.88, 0.88)), 6.0, SAND_BACK);
    // The spout, and the grains falling from it.
    let spout = vec![at(0.42, 0.08), at(0.58, 0.08), at(0.53, 0.2), at(0.47, 0.2)];
    painter.add(egui::Shape::convex_polygon(spout, SAND_ROCK, Stroke::NONE));
    let r = h * 0.018;
    for k in 0..9 {
        let x = 0.5 + if k % 2 == 0 { -0.008 } else { 0.008 };
        painter.circle_filled(at(x, 0.24 + k as f32 * 0.045), r, SAND_GRAINS[k % SAND_GRAINS.len()]);
    }
    // The heap: rows of grains, each narrower than the one under it.
    for row in 0..7 {
        let half = 0.36 - row as f32 * 0.045;
        let y = 0.85 - row as f32 * 0.04;
        let n = (half * 2.0 / 0.04) as usize;
        for i in 0..=n {
            let x = 0.5 - half + i as f32 * (2.0 * half / n.max(1) as f32);
            painter.circle_filled(at(x, y), r * 1.15, SAND_GRAINS[(i + row) % SAND_GRAINS.len()]);
        }
    }
}

/// A Light scene in small: a white beam from the left into a prism, fanning out as a rainbow.
fn light_picture(ui: &Ui, rect: Rect) {
    use style::chooser::{LIGHT_BEAM, LIGHT_GLASS, LIGHT_RAINBOW, LIGHT_TABLE};
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, LIGHT_TABLE);
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + Vec2::new(x * w, y * h);
    // The prism, a corner up, and the beam meeting its left face.
    let prism = [at(0.5, 0.2), at(0.66, 0.78), at(0.34, 0.78)];
    let hit = at(0.43, 0.48);
    painter.line_segment([at(0.0, 0.62), hit], Stroke::new(3.0, LIGHT_BEAM));
    // Inside, the light runs on to the right face, then fans out red (least bent) to violet.
    let out = at(0.6, 0.52);
    painter.line_segment([hit, out], Stroke::new(2.5, LIGHT_BEAM.gamma_multiply(0.6)));
    for (k, colour) in LIGHT_RAINBOW.iter().enumerate() {
        let y = 0.6 + k as f32 * 0.07;
        painter.line_segment([out, at(1.0, y)], Stroke::new(2.0, *colour));
    }
    painter.add(egui::Shape::closed_line(prism.to_vec(), Stroke::new(1.5, LIGHT_GLASS)));
}

/// A Water scene in small, in `look`'s colours: a course carved into a basin, a stream running
/// into the pool in it.
fn water_picture(ui: &Ui, rect: Rect, look: ReadyLook) {
    let (liquid, solid) = look.swatch();
    let (liquid, solid) = (style::video_bytes(liquid), style::video_bytes(solid));
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, solid);
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + Vec2::new(x * w, y * h);
    // The carved space: a chute from the top left down into a basin.
    let carved = Rect::from_min_max(at(0.12, 0.12), at(0.88, 0.86));
    painter.rect_filled(carved, 6.0, style::chooser::WATER_BACK);
    // A ledge the stream runs off.
    painter.rect_filled(Rect::from_min_max(at(0.12, 0.38), at(0.46, 0.5)), 0.0, solid);
    // The stream along the ledge and down, then the pool.
    painter.rect_filled(Rect::from_min_max(at(0.2, 0.3), at(0.5, 0.38)), 3.0, liquid);
    painter.rect_filled(Rect::from_min_max(at(0.46, 0.3), at(0.53, 0.7)), 3.0, liquid);
    painter.rect_filled(Rect::from_min_max(at(0.12, 0.66), at(0.88, 0.86)), 6.0, liquid);
    // A tap where it comes in.
    let tap = vec![at(0.16, 0.17), at(0.26, 0.17), at(0.21, 0.27)];
    painter.add(egui::Shape::convex_polygon(tap, liquid, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    type State = (Chooser, Option<ChooserOutcome>);

    fn harness(chooser: Chooser) -> Harness<'static, State> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1000.0, 760.0))
            .allow_missing_glyphs()
            .with_context_setup(style::apply)
            .build_ui_state(
                |ui, (chooser, outcome): &mut State| {
                    if let Some(answer) = show(ui.ctx(), chooser) {
                        *outcome = Some(answer);
                    }
                },
                (chooser, None),
            );
        h.run();
        h
    }

    fn has(h: &Harness<State>, label: &str) -> bool {
        h.query_all_by_label(label).next().is_some()
    }

    fn click(h: &mut Harness<State>, label: &str) {
        h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).click();
        h.run();
    }

    #[test]
    fn balls_is_one_click_and_create() {
        let mut h = harness(Chooser::for_new());
        assert!(has(&h, "New scene") && has(&h, "Balls") && has(&h, "Water"));
        click(&mut h, "Balls");
        click(&mut h, "Create Balls scene");
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(NewScene::balls())));
        assert_eq!(NewScene::balls().name, "New scene");
    }

    #[test]
    fn water_offers_plain_and_the_six_looks_then_creates() {
        let mut h = harness(Chooser::for_new());
        click(&mut h, "Water");
        assert_eq!(h.state().0.name, "Water course");
        assert!(!has(&h, "Create Balls scene"));
        click(&mut h, "Next");
        assert_eq!(h.state().0.step, Step::Look);
        for look in ReadyLook::ALL {
            assert!(has(&h, look.title()), "{}", look.title());
        }
        assert_eq!(h.state().0.look, ReadyLook::Plain, "Plain is picked until another is");
        click(&mut h, "Back");
        assert_eq!(h.state().0.step, Step::Kind);
        click(&mut h, "Next");
        click(&mut h, "Neon in the dark");
        click(&mut h, "Create Water scene");
        let want = NewScene { look: ReadyLook::Neon, ..NewScene::water(ReadyLook::Plain) };
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(want)));
    }

    #[test]
    fn a_typed_name_is_kept_when_the_kind_changes_and_an_empty_one_gets_the_usual() {
        let mut chooser = Chooser::for_new();
        chooser.name = "Cave".into();
        chooser.named = true;
        let mut h = harness(chooser);
        click(&mut h, "Water");
        assert_eq!(h.state().0.name, "Cave");
        click(&mut h, "Balls");
        click(&mut h, "Create Balls scene");
        let made = |h: &Harness<State>| match &h.state().1 {
            Some(ChooserOutcome::Create(new)) => new.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!((made(&h).sim, made(&h).name.as_str()), (SimKind::Balls, "Cave"));
        // A Water pick's look never rides along on a Balls scene, and a blank name gets the usual one.
        let mut chooser = Chooser::for_new();
        chooser.look = ReadyLook::Molten;
        chooser.name = "  ".into();
        chooser.named = true;
        assert_eq!(chooser.made(), NewScene::balls());
        chooser.sim = SimKind::Water;
        assert_eq!(chooser.made(), NewScene::water(ReadyLook::Molten));
    }

    #[test]
    fn the_looks_page_offers_the_seven_rooms_all_rock_first() {
        let mut h = harness(Chooser::for_new());
        click(&mut h, "Water");
        click(&mut h, "Next");
        for room in StartingRoom::ALL {
            assert!(has(&h, room.title()), "{}", room.title());
        }
        assert_eq!(h.state().0.room, StartingRoom::AllRock, "All rock is picked until another is");
        click(&mut h, "Tall jar");
        click(&mut h, "Molten");
        click(&mut h, "Create Water scene");
        let want = NewScene {
            sim: SimKind::Water,
            look: ReadyLook::Molten,
            room: StartingRoom::TallJar,
            name: NEW_NAME.into(),
        };
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(want)));
        // A room never rides along on a Balls scene.
        let mut chooser = Chooser::for_new();
        chooser.room = StartingRoom::Zigzag;
        assert_eq!(chooser.made(), NewScene::balls());
    }

    #[test]
    fn a_rooms_picture_is_its_course() {
        let ctx = egui::Context::default();
        let all_rock = room_openness(&ctx, StartingRoom::AllRock);
        assert!(all_rock.iter().all(|t| *t == 0.0));
        let open = room_openness(&ctx, StartingRoom::OpenBox);
        let [w, h] = ROOM_PIXELS;
        assert_eq!(open.len(), w * h);
        assert_eq!(open[h / 2 * w + w / 2], 1.0, "the middle is open");
        assert_eq!(open[0], 0.0, "the corner is rock");
        assert!(Arc::ptr_eq(&open, &room_openness(&ctx, StartingRoom::OpenBox)), "worked out once");
    }

    #[test]
    fn army_is_one_click_and_create() {
        let mut h = harness(Chooser::for_new());
        assert!(has(&h, "Army"));
        click(&mut h, "Army");
        assert_eq!(h.state().0.name, "Battle");
        assert!(!has(&h, "Create Balls scene") && !has(&h, "Next"));
        click(&mut h, "Create Army scene");
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(NewScene::army())));
    }

    #[test]
    fn sand_is_one_click_and_create() {
        let mut h = harness(Chooser::for_new());
        for kind in ["Balls", "Water", "Army", "Sand"] {
            assert!(has(&h, kind), "{kind}'s tile");
        }
        click(&mut h, "Sand");
        assert_eq!(h.state().0.name, "Sand");
        assert!(!has(&h, "Create Balls scene") && !has(&h, "Next"));
        click(&mut h, "Create Sand scene");
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(NewScene::sand())));
    }

    #[test]
    fn light_is_one_click_and_create() {
        let mut h = harness(Chooser::for_new());
        for kind in ["Balls", "Water", "Army", "Sand", "Light"] {
            assert!(has(&h, kind), "{kind}'s tile");
        }
        click(&mut h, "Light");
        assert_eq!(h.state().0.name, "Light");
        assert!(!has(&h, "Create Sand scene") && !has(&h, "Next"));
        click(&mut h, "Create Light scene");
        assert_eq!(h.state().1, Some(ChooserOutcome::Create(NewScene::light())));
    }

    #[test]
    fn cancel_is_only_there_for_new() {
        let mut h = harness(Chooser::for_new());
        assert!(has(&h, "Open a scene…"));
        click(&mut h, "Cancel");
        assert_eq!(h.state().1, Some(ChooserOutcome::Cancel));
        let mut h = harness(Chooser::at_start());
        assert!(!has(&h, "Cancel") && has(&h, "Open a scene…"));
        click(&mut h, "Water");
        click(&mut h, "Next");
        assert!(!has(&h, "Cancel"), "nor on the looks page");
        let mut h = harness(Chooser::at_start());
        click(&mut h, "Open a scene…");
        assert_eq!(h.state().1, Some(ChooserOutcome::Open));
    }
}
