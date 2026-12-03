//! The Ball Studio Design System's tokens: every grey, size and corner the editor uses. Named
//! like the tokens in the Design System page, so the two can be compared line by line.

use eframe::egui::Color32;

/// Window background, status bar and the wells of text and value fields.
pub const GROUND: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// Toolbar, tree, inspector and timeline panels; the base clips are tinted over.
pub const PANEL: Color32 = Color32::from_rgb(0x28, 0x28, 0x28);
/// The neutral surround behind the 9:16 preview.
pub const STAGE: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
/// Dropdowns, small buttons and menus that sit above a panel.
pub const RAISED: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
/// The selected tree row's fill.
pub const SELECTED: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
/// Hover fill for buttons and menu items.
pub const HOVER: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
/// Dividers between panels, sections and timeline groups.
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
/// Control outlines, field borders and slider rails.
pub const LINE: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
/// Disabled text, the eye icon, a switch that is off. Never for text that must be read.
pub const FAINT: Color32 = Color32::from_rgb(0x77, 0x77, 0x77);
/// Setting labels, hints, lane names and counts.
pub const MUTED: Color32 = Color32::from_rgb(0xa0, 0xa0, 0xa0);
/// Values, names and body text; also the fill of on and primary buttons.
pub const TEXT: Color32 = Color32::from_rgb(0xe2, 0xe2, 0xe2);
/// The playhead, the selected row's name, keyframe diamonds and the slider knob.
pub const TEXT_STRONG: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
/// Text on a `TEXT` fill.
pub const ON_LIGHT: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// The part of a slider's rail left of its knob.
pub const SLIDER_FILL: Color32 = Color32::from_rgb(0xbd, 0xbd, 0xbd);
/// A drag handle in the preview that isn't selected: white, mostly see-through.
pub const FAINT_MARK: Color32 = Color32::from_rgba_premultiplied(0x66, 0x66, 0x66, 0x73);
/// The outline that keeps a handle readable over a bright video.
pub const OUTLINE: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
/// The world grid over the preview: the faint lines and the middle ones.
pub const GRID_LINE: Color32 = Color32::from_rgba_premultiplied(0x1c, 0x1c, 0x1c, 0x1c);
pub const GRID_MIDDLE: Color32 = Color32::from_rgba_premultiplied(0x50, 0x50, 0x50, 0x50);
/// The camera's path in the world view.
pub const PATH_LINE: Color32 = Color32::from_rgba_premultiplied(0x3c, 0x3c, 0x3c, 0x3c);
/// The dark pill behind a word drawn over the preview.
pub const PILL: Color32 = Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0xbe);
/// A picture drawn as it is (no tint).
pub const UNTINTED: Color32 = Color32::WHITE;
/// The chip behind a value in a Text's words (`{hits}` …).
pub const TOKEN_BG: Color32 = Color32::from_rgb(0x2f, 0x3f, 0x5a);
/// Words saying something is right: a Light scene that loops cleanly.
pub const GOOD: Color32 = Color32::from_rgb(0x5c, 0xc8, 0x70);
/// The editor's only red: the mark on a rule with a problem, and its words.
pub const PROBLEM: Color32 = Color32::from_rgb(0xe5, 0x4b, 0x4b);

/// Buttons, fields and setting rows.
pub const CONTROL_H: f32 = 26.0;
pub const TREE_ROW_H: f32 = 30.0;
pub const LANE_H: f32 = 23.0;
/// A timeline group's header.
pub const GROUP_H: f32 = 22.0;
pub const TOOLBAR_H: f32 = 40.0;
pub const STATUS_H: f32 = 24.0;
pub const TREE_W: f32 = 480.0;
pub const INSPECTOR_W: f32 = 370.0;
/// The inspector's label column.
pub const LABEL_W: f32 = 108.0;
/// The timeline's lane name column.
pub const LANE_NAME_W: f32 = 120.0;
/// The default corner.
pub const RADIUS: u8 = 2;
/// Tree rows only.
pub const RADIUS_ROW: u8 = 8;

/// The heat map's colours by how bright the light is (1 is as unlit), dark to burnt out. The
/// light pass (`heat` in the lighting shader) uses the same stops.
pub const HEAT: [(f32, Color32); 7] = [
    (0.0, Color32::from_rgb(0x00, 0x00, 0x00)),
    (0.25, Color32::from_rgb(0x1a, 0x2a, 0x9e)),
    (0.5, Color32::from_rgb(0x19, 0xb4, 0xe6)),
    (1.0, Color32::from_rgb(0x3c, 0xcf, 0x4e)),
    (1.5, Color32::from_rgb(0xf2, 0xd2, 0x4b)),
    (2.0, Color32::from_rgb(0xff, 0x3b, 0x2f)),
    (3.0, Color32::from_rgb(0xff, 0xff, 0xff)),
];

/// The picture's channels in the Histogram and the Tone Curve (the video's own red, green and
/// blue, softened to read on the panel).
pub const CHANNEL_RED: Color32 = Color32::from_rgb(0xe8, 0x5c, 0x5c);
pub const CHANNEL_GREEN: Color32 = Color32::from_rgb(0x5c, 0xc8, 0x70);
pub const CHANNEL_BLUE: Color32 = Color32::from_rgb(0x5c, 0x8e, 0xf0);
/// The Waveform's trace (at full strength; fainter where fewer pixels sit).
pub const SCOPE_TRACE: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd6);
/// The Histogram's brightness, under the channels.
pub const CHANNEL_LUMA: Color32 = Color32::from_rgba_premultiplied(0x4a, 0x4a, 0x4a, 0x90);
