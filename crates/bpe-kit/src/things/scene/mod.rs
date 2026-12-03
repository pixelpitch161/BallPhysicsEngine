//! Scene settings: the root of every scene. Its settings are the video, the world and the
//! picture, and its effects slot acts on the whole scene; nothing under it inherits it.

pub mod draw;
pub mod sim;

/// The First beat at setting as seconds the beat counting can use (0 when it is not a
/// number, at most 600).
pub fn first_beat_seconds(first_beat: f32) -> f64 {
    if first_beat.is_finite() { (first_beat as f64).clamp(0.0, 600.0) } else { 0.0 }
}

pub use sim::SceneSim;

use crate::paint::Paint;
use bpe_core::{Choice, Color, SettingDef, Settings, SimKind, SlotId, ThingKind};
use glam::Vec2;

pub struct SceneKind;

/// The root's inspector cards, in order. Every scene setting's `group` is one of these.
pub const ROOT_CARDS: [&str; 5] = ["Video", "World", "Background", "Picture", "Sound"];

/// Which note a time signature's beat is: the bottom number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeBottom {
    Two,
    #[default]
    Four,
    Eight,
    Sixteen,
}

impl TimeBottom {
    /// The bottom number itself.
    pub fn beats(self) -> u32 {
        match self {
            TimeBottom::Two => 2,
            TimeBottom::Four => 4,
            TimeBottom::Eight => 8,
            TimeBottom::Sixteen => 16,
        }
    }
}

impl Choice for TimeBottom {
    const NAMES: &'static [&'static str] = &["2", "4", "8", "16"];
    fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
    fn from_name(n: &str) -> Option<Self> {
        [TimeBottom::Two, TimeBottom::Four, TimeBottom::Eight, TimeBottom::Sixteen].into_iter().find(|t| t.name() == n)
    }
}

#[derive(Clone, Debug, PartialEq, Settings)]
pub struct SceneSettings {
    /// The video's width in pixels.
    #[setting(label = "Width", range(2, 7680), unit = "px", group = "Video")]
    pub width: u32,
    /// The video's height in pixels.
    #[setting(label = "Height", range(2, 7680), unit = "px", group = "Video")]
    pub height: u32,
    /// Frames per second.
    #[setting(label = "Frame rate", range(1, 240), unit = "fps", group = "Video")]
    pub fps: u32,
    /// How long the video runs.
    #[setting(label = "Length", range(1, 600), unit = "s", simple, group = "Video")]
    pub duration: f32,
    /// A Light scene's video runs round and round: what changes from frame to frame counts round the Length, so the
    /// last frame leads back into the first (Light mode part 4). Shown only in a Light scene.
    #[setting(label = "Loop", group = "Video")]
    pub loops: bool,
    /// How hard everything is pulled, and which way. Down is positive y.
    #[setting(label = "Gravity", unit = "px/s²", simple, keyframe, group = "World")]
    pub gravity: Vec2,
    /// How many times a second the physics moves everything.
    #[setting(label = "Physics rate", range(60, 2000), unit = "per s", group = "World")]
    pub steps_per_second: u32,
    /// Where the scene's random numbers start. For now only the camera's shake reads it.
    #[setting(label = "Seed", range(0, 1000000), group = "World")]
    pub seed: u32,
    /// The colours behind everything, at any angle or spreading from a centre.
    #[setting(
        paint,
        label = "Colours",
        prefix = "background_",
        follows = "place|time",
        screen_only,
        simple,
        no_vary,
        group = "Background"
    )]
    pub background: Paint,
    /// Keep the background still on the screen while the camera moves; off paints it across
    /// the world instead.
    #[setting(label = "Background stays on screen", group = "Background")]
    pub background_on_screen: bool,
    /// How much light the background gives off onto everything in front of it (with a Lighting
    /// card): 0 none. Below 0 it gives darkness.
    #[setting(label = "Gives off light", span(0, 4), keyframe, pulse, group = "Background")]
    pub bg_glow: f32,
    /// Where the background's light gets its colour.
    #[setting(label = "Its light's colour from", when = "bg_glow", group = "Background")]
    pub bg_glow_from: crate::modules::look::layers::gives_light::EmitFrom,
    /// The background's light's colour.
    #[setting(label = "Its light's colour", when = "bg_glow_from=own", keyframe, group = "Background")]
    pub bg_glow_colour: Color,
    /// How much bright things bleed light around them.
    #[setting(label = "Bloom", range(0, 1), simple, keyframe, pulse, group = "Picture")]
    pub bloom: f32,
    /// How bright the whole picture is.
    #[setting(label = "Exposure", range(0.1, 4), keyframe, pulse, group = "Picture")]
    pub exposure: f32,
    /// How fast the music goes, in beats a minute. Sound and the timeline's grid follow it;
    /// the physics doesn't.
    #[setting(label = "Tempo", range(20, 300), unit = "BPM", group = "Sound")]
    pub tempo: f32,
    /// Where the first beat (and the first bar) lands, so the beats line up with a song that
    /// doesn't start on one. Everything that counts beats or bars counts from here.
    #[setting(label = "First beat at", range(0, 600), span(0, 10), unit = "s", group = "Sound")]
    pub first_beat: f32,
    /// The time signature's top number: beats in a bar.
    #[setting(label = "Beats in a bar", range(1, 16), group = "Sound")]
    pub time_top: u32,
    /// The time signature's bottom number: which note counts as a beat.
    #[setting(label = "Beat note", group = "Sound")]
    pub time_bottom: TimeBottom,
}

impl Default for SceneSettings {
    fn default() -> Self {
        Self {
            duration: 20.0,
            loops: false,
            gravity: Vec2::new(0.0, 500.0),
            background: Paint::solid(Color::rgb(0x80, 0x80, 0x80)),
            bloom: 0.0,
            width: 1080,
            height: 1920,
            fps: 60,
            steps_per_second: 240,
            exposure: 1.0,
            seed: 1,
            background_on_screen: true,
            bg_glow: 0.0,
            bg_glow_from: crate::modules::look::layers::gives_light::EmitFrom::ItsColours,
            bg_glow_colour: Color::WHITE,
            tempo: 120.0,
            first_beat: 0.0,
            time_top: 4,
            time_bottom: TimeBottom::Four,
        }
    }
}

impl ThingKind for SceneKind {
    fn id(&self) -> &'static str {
        "scene"
    }
    fn name(&self) -> &'static str {
        "Scene settings"
    }
    fn icon(&self) -> &'static str {
        "scene"
    }
    fn help(&self) -> &'static str {
        "The video, the world and the picture, plus effects for the whole scene."
    }
    fn settings(&self) -> &'static [SettingDef] {
        SceneSettings::defs()
    }
    fn slots(&self) -> &'static [SlotId] {
        &[
            SlotId::Shader,
            SlotId::Lighting,
            SlotId::Air,
            SlotId::Mixer,
            SlotId::Grade,
            // A Water scene's cards (Water mode part 1).
            SlotId::Water,
            SlotId::WaterLight,
            SlotId::Back,
            // An Army scene's card (Army mode part B).
            SlotId::Battle,
            // A Sand scene's card (Sand mode S2).
            SlotId::SandWorld,
            // A Light scene's cards (Light mode part 2).
            SlotId::Table,
            SlotId::LightAir,
            SlotId::Engine,
        ]
    }
    fn default_slots(&self) -> &'static [SlotId] {
        &[]
    }
    fn slot_label(&self, slot: SlotId) -> &'static str {
        match slot {
            SlotId::Shader => "Effects",
            other => other.name(),
        }
    }
    fn in_sim(&self, _sim: SimKind) -> bool {
        true
    }
    /// A Water scene has no balls: the World card (the balls' gravity and physics rate; the
    /// water's gravity is on the Water card), the Background card (the Back card's job) and the
    /// Sound card (a Water scene has no sound) are hidden there. An Army scene has no sound yet either.
    fn offered(&self, def: &SettingDef, sim: SimKind) -> bool {
        // By key: the inspector blanks a def's group when its card's title already says it.
        let card = SceneSettings::defs().iter().find(|d| d.key == def.key).map(|d| d.group);
        card.is_none_or(|card| root_cards(sim).contains(&card))
    }
}

/// The root's inspector cards in a scene of kind `sim`, in order.
pub fn root_cards(sim: SimKind) -> &'static [&'static str] {
    match sim {
        SimKind::Balls => &ROOT_CARDS,
        // (A Water scene has no sound: its Sound card's beats would set nothing, Water review fixes R5.)
        SimKind::Water => &["Video", "Picture"],
        // (The Battle card shows with the scene's cards: `SlotId::shown_in`.)
        SimKind::Army => &["Video", "Picture"],
        // Bloom and exposure do nothing to the sand's drawing, so a Sand scene shows only its
        // video's size, rate and length (the Sand world card shows with the scene's cards).
        SimKind::Sand => &["Video"],
        // Nor do they to the light's picture (its exposure is the Camera's, part 5): only the video's size, rate and
        // length (the Table, Air and Engine cards show with the scene's cards).
        SimKind::Light => &["Video"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels_in(card: &str) -> Vec<&'static str> {
        SceneSettings::defs().iter().filter(|d| d.group == card).map(|d| d.label).collect()
    }

    #[test]
    fn a_water_scene_hides_the_ball_settings() {
        let k = SceneKind;
        assert_eq!(root_cards(SimKind::Balls), &ROOT_CARDS);
        assert_eq!(root_cards(SimKind::Water), &["Video", "Picture"]);
        for d in SceneSettings::defs() {
            assert!(k.offered(d, SimKind::Balls), "{}", d.key);
            assert_eq!(k.offered(d, SimKind::Water), ["Video", "Picture"].contains(&d.group), "{}", d.key);
        }
        let hidden: Vec<&str> =
            SceneSettings::defs().iter().filter(|d| !k.offered(d, SimKind::Water)).map(|d| d.key).collect();
        assert!(hidden.contains(&"gravity") && hidden.contains(&"steps_per_second"), "{hidden:?}");
        assert!(k.in_sim(SimKind::Water) && k.in_sim(SimKind::Balls));
    }

    #[test]
    fn every_root_setting_is_on_a_card() {
        for d in SceneSettings::defs() {
            assert!(ROOT_CARDS.contains(&d.group), "{} has group {:?}", d.key, d.group);
        }
    }

    #[test]
    fn root_cards_hold_the_spec_rows() {
        assert_eq!(labels_in("Video"), ["Width", "Height", "Frame rate", "Length"]);
        assert_eq!(labels_in("World"), ["Gravity", "Physics rate", "Seed"]);
        assert_eq!(
            labels_in("Background"),
            [
                "Colours",
                "Colours follow",
                "Direction",
                "Centre",
                "Colours end at",
                "Beyond the last colour",
                "Scroll",
                "Take hit colour",
                "Step time",
                "Background stays on screen",
                "Gives off light",
                "Its light's colour from",
                "Its light's colour"
            ]
        );
        // The grade moved to its own card (colour grading).
        assert_eq!(labels_in("Picture"), ["Bloom", "Exposure"]);
        assert!(SceneSettings::defs().iter().all(|d| !d.key.starts_with("grade_")));
    }

    #[test]
    fn scene_settings_keep_their_effects_slot_to_themselves() {
        let k = SceneKind;
        assert_eq!(k.name(), "Scene settings");
        assert_eq!(k.slots()[..5], [SlotId::Shader, SlotId::Lighting, SlotId::Air, SlotId::Mixer, SlotId::Grade]);
        assert_eq!(k.slots()[5..8], [SlotId::Water, SlotId::WaterLight, SlotId::Back], "a Water scene's cards");
        assert_eq!(k.slots()[8..10], [SlotId::Battle, SlotId::SandWorld], "an Army scene's card and a Sand scene's");
        assert_eq!(k.slots()[10..], [SlotId::Table, SlotId::LightAir, SlotId::Engine], "a Light scene's cards");
        assert_eq!(root_cards(SimKind::Light), &["Video"]);
        assert!(k.default_slots().is_empty());
        assert_eq!(k.slot_label(SlotId::Shader), "Effects");
    }

    #[test]
    fn the_background_is_one_paint_that_follows_place_or_time_on_the_screen() {
        let defs = SceneSettings::defs();
        let keys: Vec<_> = defs.iter().map(|d| d.key).collect();
        for gone in ["background_top", "background_bottom", "background_space"] {
            assert!(!keys.contains(&gone), "{gone}");
        }
        assert_eq!(keys.iter().filter(|k| **k == "background_on_screen").count(), 1);
        for key in ["background_colours", "background_follow", "background_angle", "background_span"] {
            assert!(keys.contains(&key), "{key}");
        }
        let follow = defs.iter().find(|d| d.key == "background_follow").unwrap();
        assert_eq!(follow.ty, bpe_core::ValueType::Choice(&["place", "time"]));
        let d = SceneSettings::default().background;
        assert_eq!((d.angle, d.span, d.centre), (90.0, 1920.0, Vec2::ZERO));
        assert_eq!(d.colours.stops.len(), 1, "a plain grey");
    }
}
