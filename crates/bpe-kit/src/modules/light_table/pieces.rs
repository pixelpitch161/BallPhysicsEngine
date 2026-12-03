//! A Piece's and a Volume's cards: the **Shape** (its outline), a Piece's **Material**, a Volume's **Medium** (smoke)
//! and the **Look** both share (edge catch, glow inside, an outline and a tint drawn on top). Light mode parts 2 and 3.

use bpe_core::{Choice, Color, Settings};

/// A Piece's or a Volume's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum PieceForm {
    /// A triangle with a corner up: equal sides at 60°, or any corner angle.
    #[default]
    Prism,
    /// A triangle with a square corner.
    RightPrism,
    /// A rectangle.
    Block,
    /// A circle.
    Ball,
    /// Half a circle, flat side down.
    HalfBall,
    /// Two equal outward-curved faces: brings light together.
    Lens,
    /// Two inward-curved faces: spreads light out.
    ConcaveLens,
    /// Flat on one side, curved on the other.
    FlatLens,
    /// Both faces curved the same way, like a spectacle lens.
    Meniscus,
    /// A long round-ended bar: carries light along it.
    Rod,
    /// A rod curved round a bend.
    BentRod,
    /// A cut gem's side: a flat top, sloping crown and a point below.
    Gem,
    /// A circle with a round hole.
    Ring,
    /// A straight line (a mirror, a screen, a stop).
    Line,
    /// Part of a circle, open (a curved mirror).
    CurvedLine,
    /// An open dish that brings parallel light to one point.
    Parabola,
    /// A stretched circle.
    Oval,
    /// An even shape of 3 to 24 sides.
    Drum,
    /// A line with a gap in its middle that light squeezes through.
    Slit,
    /// Two lines meeting at a corner (a V).
    Blades,
    /// A flat lens cut into steps, as a lighthouse's.
    FresnelLens,
    /// A shape drawn with the Pen.
    Pen,
    /// One letter in a font.
    Letter,
}

impl PieceForm {
    /// Whether the outline is closed (has an inside light can travel in).
    pub fn closed(self, pen_closed: bool) -> bool {
        match self {
            PieceForm::Line | PieceForm::CurvedLine | PieceForm::Parabola | PieceForm::Slit | PieceForm::Blades => {
                false
            }
            PieceForm::Pen => pen_closed,
            _ => true,
        }
    }
}

/// A Piece's or a Volume's Shape card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct ShapeCard {
    #[setting(label = "Shape", simple, group = "Outline")]
    pub form: PieceForm,
    /// A prism's side, a ball's width, a lens's height, a line's length, a letter's height.
    #[setting(
        label = "Size",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form!=block|rod|oval|pen",
        keyframe
    )]
    pub size: f32,
    #[setting(
        label = "Width",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=block|rod|oval",
        keyframe
    )]
    pub width: f32,
    #[setting(
        label = "Height",
        range(1, 4000),
        span(4, 1000),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=block|rod|oval",
        keyframe
    )]
    pub height: f32,
    /// How thick a lens is at its middle, a ring's band, a bent rod.
    #[setting(
        label = "Thickness",
        range(1, 2000),
        span(1, 400),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=lens|concave_lens|flat_lens|meniscus|fresnel_lens|ring|bent_rod",
        keyframe
    )]
    pub thickness: f32,
    /// The prism's top corner.
    #[setting(label = "Corner", range(5, 170), unit = "°", simple, group = "Outline", when = "form=prism", keyframe)]
    pub angle: f32,
    #[setting(label = "Sides", range(3, 24), simple, group = "Outline", when = "form=drum")]
    pub sides: u32,
    /// How far a bent rod or a curved line turns, or how wide the V of the blades opens.
    #[setting(
        label = "Bend",
        range(1, 350),
        unit = "°",
        simple,
        group = "Outline",
        when = "form=bent_rod|curved_line|blades",
        keyframe
    )]
    pub bend: f32,
    /// How deep the dish is.
    #[setting(
        label = "Depth",
        range(1, 2000),
        span(1, 400),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=parabola",
        keyframe
    )]
    pub depth: f32,
    /// The slit's opening.
    #[setting(
        label = "Gap",
        range(0, 2000),
        span(0, 200),
        unit = "px",
        simple,
        group = "Outline",
        when = "form=slit",
        keyframe
    )]
    pub gap: f32,
    /// The pen's points, in px from the piece's place, before its turn.
    #[setting(label = "Points", group = "Outline", when = "form=pen")]
    pub points: Vec<[f32; 2]>,
    /// The pen shape joins its last point back to its first.
    #[setting(label = "Closed", simple, group = "Outline", when = "form=pen")]
    pub closed: bool,
    /// The pen shape runs smoothly through its points instead of in straight sides.
    #[setting(label = "Curved", simple, group = "Outline", when = "form=pen")]
    pub curved: bool,
    #[setting(label = "Letter", simple, group = "Outline", when = "form=letter")]
    pub letter: String,
    #[setting(label = "Font", unit = "font", simple, group = "Outline", when = "form=letter")]
    pub font: String,
    /// The outline mirrored, left for right as it stands unturned (Mirror copy sets it; it shows only on shapes that
    /// aren't the same both ways).
    #[setting(label = "Flipped", group = "Outline")]
    pub flip: bool,
}

impl Default for ShapeCard {
    fn default() -> Self {
        Self {
            form: PieceForm::Prism,
            size: 260.0,
            width: 300.0,
            height: 200.0,
            thickness: 60.0,
            angle: 60.0,
            sides: 6,
            bend: 90.0,
            depth: 80.0,
            gap: 20.0,
            points: Vec::new(),
            closed: true,
            curved: false,
            letter: "A".into(),
            font: crate::text::DEFAULT_FONT.into(),
            flip: false,
        }
    }
}

/// What a Piece is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum LightMaterial {
    /// Ordinary clear glass: splits colours a little.
    #[default]
    CrownGlass,
    /// Heavy glass: splits colours strongly.
    FlintGlass,
    /// Pure glass: bends less and splits colours very little.
    FusedQuartz,
    /// Clear plastic.
    Acrylic,
    Water,
    /// Bends light hard and splits colours strongly: its sparkle.
    Diamond,
    /// A hole: a piece of air inside another piece.
    Air,
    /// Clear glass that bends and splits as much as you set.
    CustomGlass,
    /// A silver mirror.
    Silver,
    /// An aluminium mirror: a little greyer than silver.
    Aluminium,
    /// A gold mirror: keeps reds and yellows, loses blue.
    Gold,
    /// A half-silvered mirror: lets some light through and turns the rest back.
    HalfMirror,
    /// Soaks up all the light (a stop, black velvet).
    Black,
    /// Scatters the light that lands on it and glows (a screen).
    White,
}

impl LightMaterial {
    /// Whether light goes through it (glass, water and air): a line can't be made of it.
    pub fn see_through(self) -> bool {
        !matches!(
            self,
            LightMaterial::Silver
                | LightMaterial::Aluminium
                | LightMaterial::Gold
                | LightMaterial::HalfMirror
                | LightMaterial::Black
                | LightMaterial::White
        )
    }

    /// Whether it is a kind of glass (it can be coloured and frosted).
    pub fn glassy(self) -> bool {
        self.see_through() && self != LightMaterial::Air
    }
}

/// A coloured glass's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum GlassColour {
    #[default]
    Clear,
    Red,
    Amber,
    Yellow,
    Green,
    Cyan,
    Blue,
    Violet,
    Magenta,
}

/// The material keys a glass kind shows (colour, frost).
#[cfg(test)]
const GLASSY: &str = "kind=crown_glass|flint_glass|fused_quartz|acrylic|water|diamond|custom_glass";

/// A Piece's Material card.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MaterialCard {
    #[setting(label = "Material", simple, group = "Made of")]
    pub kind: LightMaterial,
    /// How strongly it bends light (its index, at yellow light): water is 1.33, glass about 1.5, diamond 2.42.
    #[setting(
        label = "Bends",
        range(1, 4),
        span(1, 3),
        simple,
        group = "Made of",
        when = "kind=custom_glass",
        keyframe
    )]
    pub index: f32,
    /// How little it splits colours (its Abbe number): lower splits more; heavy flint is about 25, crown 64.
    #[setting(label = "Abbe number", range(5, 100), group = "Made of", when = "kind=custom_glass", keyframe)]
    pub abbe: f32,
    /// How much of the light a half mirror turns back.
    #[setting(label = "Turns back", range(0, 1), simple, group = "Made of", when = "kind=half_mirror", keyframe)]
    pub reflect: f32,
    /// The glass's colour: it soaks up the other colours as light crosses it.
    #[setting(
        label = "Colour",
        simple,
        group = "Colour glass",
        when = "kind=crown_glass|flint_glass|fused_quartz|acrylic|water|diamond|custom_glass"
    )]
    pub colour: GlassColour,
    /// How deep the colour is: 1 is a sheet of coloured filter for every 2 mm of glass.
    #[setting(
        label = "Depth",
        range(0, 10),
        span(0, 3),
        simple,
        group = "Colour glass",
        when = "kind=crown_glass|flint_glass|fused_quartz|acrylic|water|diamond|custom_glass and colour!=clear",
        keyframe
    )]
    pub depth: f32,
    /// How rough its surface is: light going in or out spreads (0: smooth and clear).
    #[setting(
        label = "Frost",
        range(0, 1),
        simple,
        group = "Frost",
        when = "kind=crown_glass|flint_glass|fused_quartz|acrylic|water|diamond|custom_glass",
        keyframe
    )]
    pub frost: f32,
}

impl Default for MaterialCard {
    fn default() -> Self {
        Self {
            kind: LightMaterial::CrownGlass,
            index: 1.5,
            abbe: 40.0,
            reflect: 0.5,
            colour: GlassColour::Clear,
            depth: 1.0,
            frost: 0.0,
        }
    }
}

/// A Volume's Medium card: smoke.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct MediumCard {
    /// How often light is scattered inside it.
    #[setting(label = "Thickness", range(0, 200), span(0, 40), unit = "/m", simple, group = "Smoke patch", keyframe)]
    pub density: f32,
    /// How strongly it shows light passing through.
    #[setting(label = "Shows light", range(0, 50), span(0, 10), unit = "/m", simple, group = "Smoke patch", keyframe)]
    pub shows: f32,
}

impl Default for MediumCard {
    fn default() -> Self {
        Self { density: 8.0, shows: 3.0 }
    }
}

/// How thick a drawn outline is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Choice)]
pub enum OutlineWidth {
    #[default]
    Off,
    /// 2 px of the 1080 x 1920 screen.
    Thin,
    /// 5 px.
    Thick,
}

impl OutlineWidth {
    /// The line's width in px of the screen (0: none).
    pub fn px(self) -> f32 {
        match self {
            OutlineWidth::Off => 0.0,
            OutlineWidth::Thin => 2.0,
            OutlineWidth::Thick => 5.0,
        }
    }
}

/// A new piece's Edge catch: a lit glass edge shows as a fine bright line, an unlit piece stays dark.
pub const EDGE_CATCH: f32 = 0.15;
/// A new piece's Glow inside: none, so glass is clear unless asked.
pub const GLOW_INSIDE: f32 = 0.0;

/// A Piece's or a Volume's Look card: how it shows besides the light it bends.
#[derive(Clone, Debug, PartialEq, Settings)]
pub struct LookCard {
    /// How much of the light meeting its surfaces it shows as a bright edge.
    #[setting(label = "Edge catch", range(0, 1), simple, group = "Light catch", when = "thing=light_piece", keyframe)]
    pub edge: f32,
    /// How strongly light crossing glass shows inside it, as haze shows it in the air.
    #[setting(
        label = "Glow inside",
        range(0, 50),
        span(0, 10),
        unit = "/m",
        simple,
        group = "Light catch",
        when = "thing=light_piece",
        keyframe
    )]
    pub glow: f32,
    /// A line drawn round it, on top of the light.
    #[setting(label = "Outline", simple, group = "Drawn on top")]
    pub outline: OutlineWidth,
    #[setting(label = "Outline colour", simple, group = "Drawn on top", when = "outline!=off")]
    pub outline_colour: Color,
    /// A colour laid over its inside, on top of the light (0: none).
    #[setting(label = "Tint", range(0, 1), simple, group = "Drawn on top", keyframe)]
    pub tint: f32,
    #[setting(label = "Tint colour", simple, group = "Drawn on top", when = "tint")]
    pub tint_colour: Color,
}

impl Default for LookCard {
    fn default() -> Self {
        Self {
            edge: EDGE_CATCH,
            glow: GLOW_INSIDE,
            outline: OutlineWidth::Off,
            outline_colour: Color::rgb(0xe8, 0xee, 0xf6),
            tint: 0.0,
            tint_colour: Color::rgb(0x8c, 0xbf, 0xff),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_settings_show_for_every_glass() {
        let when = |key: &str| MaterialCard::defs().iter().find(|d| d.key == key).unwrap().when;
        assert_eq!(when("colour"), GLASSY);
        assert_eq!(when("frost"), GLASSY);
        assert_eq!(when("depth"), format!("{GLASSY} and colour!=clear"));
        let names: Vec<&str> = GLASSY.trim_start_matches("kind=").split('|').collect();
        for m in LightMaterial::NAMES {
            let kind = <LightMaterial as Choice>::from_name(m).unwrap();
            assert_eq!(names.contains(m), kind.glassy(), "{m}");
        }
    }
}
