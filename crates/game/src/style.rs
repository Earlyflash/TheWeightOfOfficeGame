//! The shared palette and global egui styling.
//!
//! Every colour the front-end paints, UI chrome and pixel art alike, should
//! come from a [`Palette`], so the game reads as one set and a colourblind
//! variant can swap colours in one place (see `docs/ART.md`).

use crate::lang;
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Named colours. Art and UI pick from these rather than hard-coding RGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    // UI chrome
    pub accent: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub muted: Color32,
    pub echo: Color32,
    pub card: Color32,
    /// Body text: brighter than egui's default grey, for legibility.
    pub text: Color32,
    pub bubble: Color32,
    /// Interface chrome: buttons at rest and under the pointer, and the
    /// gold-brown fill of a selected tab or option.
    pub button: Color32,
    pub button_hover: Color32,
    pub selected: Color32,
    // Pixel art
    /// Dark outline around sprites and tiles.
    pub outline: Color32,
    pub gold: Color32,
    pub ember: Color32,
    pub night: Color32,
    pub plum: Color32,
    pub parchment: Color32,
    /// Cabinet room: panelled wall, table wood and chair leather.
    pub wall: Color32,
    pub wall_dark: Color32,
    pub wood: Color32,
    pub wood_dark: Color32,
    pub leather: Color32,
    /// The dilemma folder and the option slips on the desk.
    pub manila: Color32,
    pub manila_dark: Color32,
    /// Quiet text on manila (captions, headings, asides). The newspaper's
    /// [`Palette::ink_faded`] is too pale to read there (#637).
    pub ink_aside: Color32,
    /// Good and bad words on manila, where [`Palette::ink_good`] and
    /// [`Palette::ink_bad`] are too pale to read (#659).
    pub tan_good: Color32,
    pub tan_bad: Color32,
    /// Dark text on paper, and its green and red for good and bad changes.
    pub ink: Color32,
    pub ink_good: Color32,
    pub ink_bad: Color32,
    /// Red rubber-stamp ink.
    pub stamp: Color32,
    /// The chronicle notebook: its faint blue rules, red margin line and
    /// the blue-black ink of the "because of" notes.
    pub rule: Color32,
    pub margin: Color32,
    pub ink_echo: Color32,
    /// The newspaper the report card is printed on, and its faded grey ink
    /// for bylines and asides.
    pub newsprint: Color32,
    pub ink_faded: Color32,
    /// Party colours on election charts: yours first, then the opposition
    /// in content order (colours repeat past the end).
    pub parties: [Color32; 5],
    /// Street portraits (voices from the street): skin tones, hair and
    /// clothes, mixed per person.
    pub skin: [Color32; 5],
    pub hair: [Color32; 5],
    pub clothes: [Color32; 6],
    /// The "worried" quote card, between good and bad ink.
    pub ink_worried: Color32,
    /// The pixel menu rows (title, pause, options, privacy): the fill of the
    /// focused row, a hovered row, the rest edge, the dark well behind a
    /// keycap or level block, and a chosen (ticked) row.
    pub menu_lit: Color32,
    pub menu_hover: Color32,
    pub menu_edge: Color32,
    pub menu_well: Color32,
    pub menu_chosen: Color32,
    /// Extra colours for the small pixel icons (moods, ministries): white,
    /// red, blue and two greys.
    pub icon_white: Color32,
    pub icon_red: Color32,
    pub icon_blue: Color32,
    pub icon_light: Color32,
    pub icon_dark: Color32,
}

impl Palette {
    pub(crate) const STANDARD: Palette = Palette {
        accent: Color32::from_rgb(214, 170, 92),
        good: Color32::from_rgb(110, 190, 120),
        bad: Color32::from_rgb(220, 100, 90),
        muted: Color32::from_rgb(172, 174, 186),
        echo: Color32::from_rgb(150, 170, 220),
        card: Color32::from_rgb(34, 36, 44),
        text: Color32::from_rgb(226, 226, 232),
        bubble: Color32::from_rgb(48, 51, 62),
        button: Color32::from_rgb(58, 40, 78),
        button_hover: Color32::from_rgb(80, 56, 104),
        selected: Color32::from_rgb(132, 96, 52),
        outline: Color32::from_rgb(28, 22, 34),
        gold: Color32::from_rgb(247, 196, 106),
        ember: Color32::from_rgb(242, 154, 85),
        night: Color32::from_rgb(20, 15, 38),
        plum: Color32::from_rgb(46, 27, 74),
        parchment: Color32::from_rgb(242, 230, 208),
        wall: Color32::from_rgb(44, 38, 52),
        wall_dark: Color32::from_rgb(36, 30, 42),
        wood: Color32::from_rgb(122, 78, 48),
        wood_dark: Color32::from_rgb(84, 52, 34),
        leather: Color32::from_rgb(104, 40, 44),
        manila: Color32::from_rgb(196, 160, 98),
        manila_dark: Color32::from_rgb(142, 108, 62),
        ink_aside: Color32::from_rgb(70, 52, 34),
        tan_good: Color32::from_rgb(8, 66, 28),
        tan_bad: Color32::from_rgb(116, 14, 10),
        ink: Color32::from_rgb(40, 32, 30),
        ink_good: Color32::from_rgb(30, 104, 52),
        ink_bad: Color32::from_rgb(160, 40, 32),
        stamp: Color32::from_rgb(178, 44, 40),
        rule: Color32::from_rgb(176, 196, 214),
        margin: Color32::from_rgb(214, 120, 110),
        ink_echo: Color32::from_rgb(40, 66, 130),
        newsprint: Color32::from_rgb(236, 231, 218),
        ink_faded: Color32::from_rgb(96, 90, 86),
        parties: [
            Color32::from_rgb(247, 196, 106),
            Color32::from_rgb(214, 96, 110),
            Color32::from_rgb(96, 150, 220),
            Color32::from_rgb(150, 176, 78),
            Color32::from_rgb(110, 206, 176),
        ],
        skin: [
            Color32::from_rgb(246, 214, 182),
            Color32::from_rgb(226, 178, 138),
            Color32::from_rgb(190, 134, 94),
            Color32::from_rgb(142, 94, 62),
            Color32::from_rgb(98, 64, 44),
        ],
        hair: [
            Color32::from_rgb(40, 30, 28),
            Color32::from_rgb(96, 60, 34),
            Color32::from_rgb(196, 150, 80),
            Color32::from_rgb(150, 60, 34),
            Color32::from_rgb(176, 176, 180),
        ],
        clothes: [
            Color32::from_rgb(64, 96, 150),
            Color32::from_rgb(104, 40, 44),
            Color32::from_rgb(70, 110, 72),
            Color32::from_rgb(196, 160, 98),
            Color32::from_rgb(92, 84, 110),
            Color32::from_rgb(178, 96, 60),
        ],
        ink_worried: Color32::from_rgb(150, 100, 20),
        menu_lit: Color32::from_rgb(58, 34, 80),
        menu_hover: Color32::from_rgb(46, 30, 70),
        menu_edge: Color32::from_rgb(74, 34, 87),
        menu_well: Color32::from_rgb(40, 24, 56),
        menu_chosen: Color32::from_rgb(70, 46, 30),
        icon_white: Color32::from_rgb(255, 255, 255),
        icon_red: Color32::from_rgb(214, 64, 84),
        icon_blue: Color32::from_rgb(70, 110, 180),
        icon_light: Color32::from_rgb(186, 186, 186),
        icon_dark: Color32::from_rgb(92, 92, 92),
    };

    /// Colour-blind safe (#63): good and bad become blue and orange, which
    /// stay distinct under the common red-green deficiencies, and the party
    /// colours are re-picked from the same safe set.
    pub(crate) const COLOURBLIND: Palette = Palette {
        good: Color32::from_rgb(90, 160, 230),
        bad: Color32::from_rgb(235, 150, 50),
        ink_good: Color32::from_rgb(30, 84, 160),
        ink_bad: Color32::from_rgb(160, 84, 10),
        tan_good: Color32::from_rgb(12, 52, 122),
        tan_bad: Color32::from_rgb(98, 42, 0),
        ink_worried: Color32::from_rgb(110, 90, 40),
        parties: [
            Color32::from_rgb(247, 196, 106),
            Color32::from_rgb(204, 121, 167),
            Color32::from_rgb(86, 180, 233),
            Color32::from_rgb(213, 94, 0),
            Color32::from_rgb(0, 158, 115),
        ],
        ..Palette::STANDARD
    };

    /// High contrast (#63): white body text, brighter asides and good/bad,
    /// darker cards and bubbles behind them, and black ink on paper.
    pub(crate) const HIGH_CONTRAST: Palette = Palette {
        good: Color32::from_rgb(120, 235, 140),
        bad: Color32::from_rgb(255, 120, 105),
        muted: Color32::from_rgb(218, 220, 228),
        card: Color32::from_rgb(12, 12, 16),
        text: Color32::WHITE,
        bubble: Color32::from_rgb(20, 20, 26),
        ink: Color32::from_rgb(0, 0, 0),
        ink_good: Color32::from_rgb(0, 80, 30),
        ink_bad: Color32::from_rgb(140, 0, 0),
        ink_faded: Color32::from_rgb(56, 50, 48),
        ink_aside: Color32::from_rgb(48, 34, 22),
        tan_good: Color32::from_rgb(0, 56, 20),
        tan_bad: Color32::from_rgb(100, 0, 0),
        ink_echo: Color32::from_rgb(10, 36, 110),
        ..Palette::STANDARD
    };

    /// The palette for a colour setting.
    pub(crate) const fn of(colours: Colours) -> &'static Palette {
        match colours {
            Colours::Standard => &Palette::STANDARD,
            Colours::Colourblind => &Palette::COLOURBLIND,
            Colours::HighContrast => &Palette::HIGH_CONTRAST,
        }
    }
}

/// The colour setting on the options screen (#63).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Colours {
    #[default]
    Standard,
    Colourblind,
    HighContrast,
}

impl Colours {
    pub(crate) const ALL: [Colours; 3] = [
        Colours::Standard,
        Colours::Colourblind,
        Colours::HighContrast,
    ];

    pub(crate) fn label(self) -> &'static str {
        lang::t(match self {
            Colours::Standard => "options.colours.standard",
            Colours::Colourblind => "options.colours.colourblind",
            Colours::HighContrast => "options.colours.high_contrast",
        })
    }

    /// What telemetry calls it (docs/PRIVACY.md), whatever the language.
    pub(crate) fn sent_as(self) -> &'static str {
        match self {
            Colours::Standard => "standard",
            Colours::Colourblind => "colour-blind",
            Colours::HighContrast => "high contrast", // lang-ok: sent, never shown
        }
    }

    /// Parse a `--colours` value: the setting's file name or its label.
    pub(crate) fn parse(s: &str) -> Option<Colours> {
        let s = s.to_ascii_lowercase().replace([' ', '_'], "-");
        match s.as_str() {
            "standard" => Some(Colours::Standard),
            "colourblind" | "colour-blind" | "colorblind" | "color-blind" => {
                Some(Colours::Colourblind)
            }
            "high-contrast" | "contrast" => Some(Colours::HighContrast),
            _ => None,
        }
    }

    fn index(self) -> u8 {
        match self {
            Colours::Standard => 0,
            Colours::Colourblind => 1,
            Colours::HighContrast => 2,
        }
    }
}

/// The colour setting in force, read by [`palette`] while painting. A
/// process-wide switch rather than a parameter, because every widget paints
/// from the palette; it only ever changes from the options screen or at
/// launch.
static COLOURS: AtomicU8 = AtomicU8::new(0);

/// Switch the palette and re-theme egui's widgets to match.
pub(crate) fn set_colours(ctx: &egui::Context, colours: Colours) {
    COLOURS.store(colours.index(), Ordering::Relaxed);
    ctx.set_visuals(visuals(palette()));
}

/// The player's colour setting (#63).
pub(crate) fn colours() -> Colours {
    Colours::ALL[COLOURS.load(Ordering::Relaxed) as usize % Colours::ALL.len()]
}

/// The palette in use: the player's colour setting (#63).
pub(crate) fn palette() -> &'static Palette {
    let c = Colours::ALL[COLOURS.load(Ordering::Relaxed) as usize % Colours::ALL.len()];
    Palette::of(c)
}

pub(crate) fn setup_style(ctx: &egui::Context) {
    ctx.set_fonts(fonts(BodyFont::Readable));
    ctx.set_visuals(visuals(palette()));
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(14.0, 8.0);
        s.text_styles = text_styles();
    });
}

// ---------------------------------------------------------------------------
// Type: two bundled fonts and one small scale
// ---------------------------------------------------------------------------

/// The pixel display font (Silkscreen, OFL): titles, headings, nameplates,
/// buttons and tabs. Drawn on an 8px grid, so its sizes are multiples of 8
/// and it stays crisp.
const PIXEL_FONT: &[u8] = include_bytes!("../assets/fonts/Silkscreen-Regular.ttf");
/// The body font (Atkinson Hyperlegible, OFL): dilemma text, reports and
/// speech bubbles. Chosen for letterforms that are hard to confuse.
const BODY_FONT: &[u8] = include_bytes!("../assets/fonts/AtkinsonHyperlegible-Regular.ttf");

/// The name of the pixel font's family in egui.
const PIXEL: &str = "pixel";
/// The family for running text ([`Type::Lead`] and smaller): the body font,
/// or the player's reading font in front of it (#63). Chrome drawn with
/// egui's plain text styles (top bar, tick boxes) stays on the body font, so
/// a wide reading font can't push it out of its fixed layout.
const READING: &str = "reading";

/// The dyslexia-friendly body font (OpenDyslexic, OFL), offered on the
/// Access tab (#63). Weighted, wider letterforms that resist flipping.
const DYSLEXIC_FONT: &[u8] = include_bytes!("../assets/fonts/OpenDyslexic-Regular.otf");

/// OpenDyslexic draws much larger than Hyperlegible at the same size: a
/// taller x-height and wider letters. Scaled to this, it reads at about the
/// standard font's size, so the desk's options stay on screen at 1280x800
/// (#339).
const DYSLEXIC_SCALE: f32 = 0.85;
/// OpenDyslexic's line height at "Normal" spacing, as a multiple of the
/// size: about Hyperlegible's own.
const DYSLEXIC_LINE: f32 = 1.3;

/// The font for running text, chosen on the Access tab (#63). Titles,
/// buttons and nameplates keep the pixel font whatever is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BodyFont {
    #[default]
    Readable,
    Dyslexic,
}

impl BodyFont {
    pub(crate) const ALL: [BodyFont; 2] = [BodyFont::Readable, BodyFont::Dyslexic];

    fn bytes(self) -> &'static [u8] {
        match self {
            BodyFont::Readable => BODY_FONT,
            BodyFont::Dyslexic => DYSLEXIC_FONT,
        }
    }

    /// How this font's glyphs are scaled against the type scale.
    fn tweak(self) -> egui::FontTweak {
        egui::FontTweak {
            scale: match self {
                BodyFont::Readable => 1.0,
                BodyFont::Dyslexic => DYSLEXIC_SCALE,
            },
            ..Default::default()
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            BodyFont::Readable => "Hyperlegible", // lang-ok: a font's name
            BodyFont::Dyslexic => "OpenDyslexic", // lang-ok: a font's name
        }
    }

    /// Parse a `--font` value: the setting's file name or its label.
    pub(crate) fn parse(s: &str) -> Option<BodyFont> {
        match s.to_ascii_lowercase().as_str() {
            "readable" | "hyperlegible" | "default" => Some(BodyFont::Readable),
            "dyslexic" | "opendyslexic" => Some(BodyFont::Dyslexic),
            _ => None,
        }
    }
}

/// Extra space between wrapped lines of running text (#63).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LineSpacing {
    #[default]
    Normal,
    Relaxed,
    Wide,
}

impl LineSpacing {
    pub(crate) const ALL: [LineSpacing; 3] =
        [LineSpacing::Normal, LineSpacing::Relaxed, LineSpacing::Wide];

    /// Line height as a multiple of the font size, or `None` for the
    /// font's own spacing.
    pub(crate) fn factor(self) -> Option<f32> {
        match self {
            LineSpacing::Normal => None,
            LineSpacing::Relaxed => Some(1.5),
            LineSpacing::Wide => Some(1.8),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        lang::t(match self {
            LineSpacing::Normal => "options.spacing.normal",
            LineSpacing::Relaxed => "options.spacing.relaxed",
            LineSpacing::Wide => "options.spacing.wide",
        })
    }

    pub(crate) fn parse(s: &str) -> Option<LineSpacing> {
        LineSpacing::ALL
            .into_iter()
            .find(|l| format!("{l:?}").eq_ignore_ascii_case(s))
    }

    fn index(self) -> u8 {
        match self {
            LineSpacing::Normal => 0,
            LineSpacing::Relaxed => 1,
            LineSpacing::Wide => 2,
        }
    }
}

/// The line spacing in force, read by [`TypeExt::ty`] while laying out
/// text. Process-wide for the same reason as the palette.
static LINE_SPACING: AtomicU8 = AtomicU8::new(0);

/// Switch the line spacing for running text.
pub(crate) fn set_line_spacing(spacing: LineSpacing) {
    LINE_SPACING.store(spacing.index(), Ordering::Relaxed);
}

/// The line spacing in use.
pub(crate) fn line_spacing() -> LineSpacing {
    LineSpacing::ALL[LINE_SPACING.load(Ordering::Relaxed) as usize % LineSpacing::ALL.len()]
}

/// Whether the reading font is OpenDyslexic, read by [`Type::line_height`]
/// for the same reason as the line spacing.
static READING_FONT: AtomicBool = AtomicBool::new(false);

fn reading_font() -> BodyFont {
    if READING_FONT.load(Ordering::Relaxed) {
        BodyFont::Dyslexic
    } else {
        BodyFont::Readable
    }
}

/// Whether the player's font or line spacing sets running text taller than
/// the standard look, so a full screen has to pack tighter (#488).
pub(crate) fn large_text() -> bool {
    line_spacing() != LineSpacing::Normal || reading_font() == BodyFont::Dyslexic
}

/// Switch the reading font. egui rebuilds its font atlas on the next frame.
pub(crate) fn set_body_font(ctx: &egui::Context, body: BodyFont) {
    READING_FONT.store(body == BodyFont::Dyslexic, Ordering::Relaxed);
    ctx.set_fonts(fonts(body));
}

/// egui's fonts with ours in front. The body font becomes the proportional
/// family; the pixel font gets its own family. egui's own fonts stay behind
/// both as fallbacks for symbols ours lack (arrows, ticks, emoji).
pub(crate) fn fonts(body: BodyFont) -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert(
        "body".into(),
        Arc::new(egui::FontData::from_static(BODY_FONT)),
    );
    f.font_data.insert(
        PIXEL.into(),
        Arc::new(egui::FontData::from_static(PIXEL_FONT)),
    );
    let fallback = f
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut body_family = vec!["body".to_string()];
    body_family.extend(fallback.iter().cloned());
    // The reading family: the player's choice, then the body font for any
    // glyph it lacks.
    let mut reading_family = body_family.clone();
    if body != BodyFont::Readable {
        f.font_data.insert(
            READING.into(),
            Arc::new(egui::FontData::from_static(body.bytes()).tweak(body.tweak())),
        );
        reading_family.insert(0, READING.to_string());
    }
    let mut pixel_family = vec![PIXEL.to_string(), "body".to_string()];
    pixel_family.extend(fallback);
    f.families.insert(FontFamily::Proportional, body_family);
    f.families
        .insert(FontFamily::Name(READING.into()), reading_family);
    f.families
        .insert(FontFamily::Name(PIXEL.into()), pixel_family);
    f
}

/// The type scale. Every piece of text picks one of these rather than an
/// ad-hoc size, so screens match. Pixel sizes are whole multiples of the
/// font's 8px grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    /// Screen titles and the newspaper masthead (pixel).
    Title,
    /// Dilemma titles, headlines, big choices (pixel).
    Heading,
    /// Buttons, tabs, nameplates and small headings (pixel).
    Label,
    /// Emphasised running text: the lead quote, a strong speech bubble.
    Lead,
    /// Running text: dilemmas, reports, speech bubbles.
    Body,
    /// Secondary text: asides, deltas, hints.
    Small,
    /// The smallest print: chart labels, captions, bylines.
    Caption,
}

impl Type {
    #[cfg(test)]
    pub(crate) const ALL: [Type; 7] = [
        Type::Title,
        Type::Heading,
        Type::Label,
        Type::Lead,
        Type::Body,
        Type::Small,
        Type::Caption,
    ];

    pub(crate) fn size(self) -> f32 {
        match self {
            Type::Title => 32.0,
            Type::Heading => 24.0,
            Type::Label => 16.0,
            Type::Lead => 20.0,
            Type::Body => 16.0,
            Type::Small => 14.0,
            Type::Caption => 12.0,
        }
    }

    pub(crate) fn is_pixel(self) -> bool {
        matches!(self, Type::Title | Type::Heading | Type::Label)
    }

    pub(crate) fn family(self) -> FontFamily {
        if self.is_pixel() {
            FontFamily::Name(PIXEL.into())
        } else {
            FontFamily::Name(READING.into())
        }
    }

    pub(crate) fn font(self) -> FontId {
        FontId::new(self.size(), self.family())
    }

    /// This size on the body font whatever the reading font, for chrome
    /// laid out to a fixed width (the top bar, nameplates).
    pub(crate) fn chrome(self) -> FontId {
        if self.is_pixel() {
            self.font()
        } else {
            FontId::proportional(self.size())
        }
    }

    /// The line height for this size under the player's line spacing, or
    /// `None` for the font's own. Pixel text is never respaced: it is
    /// short and drawn to fit its art.
    pub(crate) fn line_height(self) -> Option<f32> {
        self.line_height_with(line_spacing(), reading_font())
    }

    fn line_height_with(self, spacing: LineSpacing, font: BodyFont) -> Option<f32> {
        if self.is_pixel() {
            return None;
        }
        // OpenDyslexic's own line gap is far looser than Hyperlegible's, so
        // its "Normal" is set to match the standard font's; Relaxed and Wide
        // still open it up (#339).
        let normal = match font {
            BodyFont::Readable => None,
            BodyFont::Dyslexic => Some(DYSLEXIC_LINE),
        };
        spacing
            .factor()
            .or(normal)
            .map(|f| (self.size() * f).round())
    }
}

/// The pixel font at an explicit size, for text drawn to fit art that
/// scales with its frame (the title logo, the breaking-news card). Prefer [`Type`] everywhere else.
pub(crate) fn pixel_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(PIXEL.into()))
}

/// The body (reading) font at an explicit size, for text drawn to fit art
/// that scales with its frame (the title strapline, the zoomed decision
/// map). Prefer [`Type`] everywhere else.
pub(crate) fn body_font(size: f32) -> FontId {
    FontId::new(size, Type::Body.family())
}

/// A fixed-width font for raw data shown as-is (the telemetry payload on
/// the privacy screen). Not for prose or numbers in running text.
pub(crate) fn code_font() -> FontId {
    FontId::monospace(Type::Small.size())
}

/// The one look for a section heading on a panel, window or card ("THE
/// NATION", "THE PRESS OFFICE"): pixel capitals at [`Type::Label`] in the
/// muted colour. Use it, or [`section_text`] inside a collapsing header,
/// rather than styling headings by hand.
pub(crate) fn section_text(title: &str) -> RichText {
    RichText::new(title.to_uppercase())
        .ty(Type::Label)
        .color(palette().muted)
}

/// Lay this `ui`'s plain text in the body font whatever the reading font,
/// for chrome laid out to a fixed width (the top bar): the reading font is
/// for running text, and OpenDyslexic's wide letters overflow the bar.
pub(crate) fn chrome_ui(ui: &mut egui::Ui) {
    let s = &mut ui.style_mut().text_styles;
    s.insert(egui::TextStyle::Body, Type::Body.chrome());
    s.insert(egui::TextStyle::Small, Type::Caption.chrome());
}

/// An image tint that leaves the image as drawn.
pub(crate) const TINT_NONE: Color32 = Color32::WHITE;
/// The tint for a portrait that isn't speaking: dimmed into the background.
pub(crate) const TINT_DIM: Color32 = Color32::from_gray(150);
/// The tint for a portrait that has left office: darker still.
pub(crate) const TINT_GONE: Color32 = Color32::from_gray(90);

/// `c` at `alpha` (0 to 255), for veils and glows over a scene.
pub(crate) fn veil(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Black at `alpha`: a shade laid over a scene to dim it.
pub(crate) fn shade(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

/// `c` towards white, for the lit edge of a pixel frame.
pub(crate) fn lighten(c: Color32) -> Color32 {
    mix(c, Color32::WHITE, 0.35)
}

/// `c` towards black, for the shaded edge of a pixel frame.
pub(crate) fn darken(c: Color32) -> Color32 {
    mix(c, Color32::BLACK, 0.3)
}

/// The tile behind the initials of someone with no portrait yet: a muted
/// colour at `hue` (0 to 1), picked from their id.
pub(crate) fn initials_tile(hue: f32) -> Color32 {
    egui::ecolor::Hsva::new(hue, 0.45, 0.55, 1.0).into()
}

/// The hard drop shadow under pixel panels and menu rows.
pub(crate) fn drop_shadow() -> Color32 {
    shade(140)
}

/// The backdrop behind a modal (pause, options, privacy).
pub(crate) fn scrim() -> Color32 {
    shade(170)
}

/// How a pixel menu row is drawn: fill, border and ink.
pub(crate) struct MenuLook {
    pub fill: Color32,
    pub border: Color32,
    pub ink: Color32,
}

/// The state of a pixel menu row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Rest,
    /// Under the pointer but not focused (title scenario cards).
    Hover,
    /// Focused or under the pointer.
    Lit,
    /// Picked (a ticked choice).
    Chosen,
    /// Switched off: a row at rest, faded by [`menu_painter`].
    Disabled,
}

/// The one look for pixel menu rows, shared by the title, pause, options
/// and privacy screens so they match.
pub(crate) fn menu_look(state: Menu) -> MenuLook {
    let p = palette();
    let (fill, border, ink) = match state {
        Menu::Rest | Menu::Disabled => (p.plum, p.menu_edge, p.parchment),
        Menu::Hover => (p.menu_hover, veil(p.gold, 153), p.parchment),
        Menu::Lit => (p.menu_lit, p.gold, p.gold),
        Menu::Chosen => (p.menu_chosen, p.gold, p.gold),
    };
    MenuLook { fill, border, ink }
}

/// What to draw a pixel menu row with. A switched-off row is faded whole
/// (fill, edge, shadow and text), exactly as `add_enabled_ui(false, ..)`
/// fades the title's buttons, so it reads the same on every screen (#523).
pub(crate) fn menu_painter(ui: &egui::Ui, state: Menu) -> egui::Painter {
    let mut p = ui.painter().clone();
    if state == Menu::Disabled {
        p.multiply_opacity(ui.visuals().disabled_alpha());
    }
    p
}

/// A button in the one button style: [`Type::Label`] pixel text. Use it
/// (`ui.add(style::button("Back"))`) rather than `ui.button("Back")`: egui
/// 0.37 lays out a plain-string label in the body font, so plain-string
/// buttons came out in a different font from the rest.
pub(crate) fn button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).ty(Type::Label))
}

/// The one of a row of [`button`]s on paper that is the player's choice so
/// far: gold with dark words, like the minister they believe on the desk.
/// The brown `selected` fill reads as switched off on tan paper (#653).
/// The edge is as wide as a plain button's, so the row stays put.
pub(crate) fn chosen_button(text: impl Into<String>) -> egui::Button<'static> {
    let p = palette();
    egui::Button::new(RichText::new(text).ty(Type::Label).color(p.ink))
        .fill(p.gold)
        .stroke(egui::Stroke::new(1.0, p.ink))
}

/// One width for a group of [`button`]s, so siblings line up instead of
/// each sizing to its own label (#309): the widest label plus the
/// button's own padding. Give it to each button as `.min_size(..)`.
pub(crate) fn button_group_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let widest = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.to_string(), Type::Label.font(), egui::Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    widest + 2.0 * ui.spacing().button_padding.x
}

/// One pixel tab: the Options card's look, shared by every tab row so tabs
/// read the same on every screen (#301). Gold when current or lit.
pub(crate) fn tab_button(p: &egui::Painter, r: egui::Rect, text: &str, current: bool, lit: bool) {
    let pal = palette();
    let (fill, border, ink) = match (current, lit) {
        (true, true) => (pal.menu_lit, pal.gold, pal.gold),
        (true, false) => (pal.menu_lit, pal.gold, pal.parchment),
        (false, true) => (pal.plum, pal.gold, pal.gold),
        (false, false) => (pal.plum, pal.menu_edge, pal.muted),
    };
    p.rect_filled(r.translate(egui::vec2(3.0, 3.0)), 0.0, drop_shadow());
    p.rect_filled(r, 0.0, fill);
    p.rect_stroke(
        r,
        0.0,
        egui::Stroke::new(2.0, border),
        egui::StrokeKind::Inside,
    );
    p.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        Type::Label.font(),
        ink,
    );
}

/// A row of [`tab_button`]s across the available width, returning the tab
/// clicked this frame. Tabs share one width; if they would not all fit on
/// one line they wrap into equal rows.
pub(crate) fn tab_strip(ui: &mut egui::Ui, labels: &[&str], current: usize) -> Option<usize> {
    const H: f32 = 30.0;
    const GAP: f32 = 6.0;
    if labels.is_empty() {
        return None;
    }
    let full = ui.available_width();
    let widest = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.to_string(), Type::Label.font(), egui::Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let need = widest + 24.0 + GAP;
    let per_row = ((full / need).floor() as usize).clamp(1, labels.len());
    let rows = labels.len().div_ceil(per_row);
    let per_row = labels.len().div_ceil(rows);
    let tab_w = full / per_row as f32;
    let height = rows as f32 * (H + GAP) - GAP;
    let (strip, _) = ui.allocate_exact_size(egui::vec2(full, height), egui::Sense::hover());
    let mut clicked = None;
    for (n, label) in labels.iter().enumerate() {
        let (row, col) = (n / per_row, n % per_row);
        let r = egui::Rect::from_min_size(
            egui::pos2(
                strip.left() + tab_w * col as f32,
                strip.top() + (H + GAP) * row as f32,
            ),
            egui::vec2(tab_w - GAP, H),
        );
        let resp = ui.interact(
            r,
            ui.scope_id().with(("tab_strip", labels[0], n)),
            egui::Sense::click(),
        );
        if resp.clicked() {
            clicked = Some(n);
        }
        tab_button(ui.painter(), r, label, n == current, resp.hovered());
    }
    clicked
}

/// The one "Back" button that closes a title-screen card (How to Play,
/// Credits, Options, the privacy pages): a full-width pixel menu row,
/// 40 px tall, in [`menu_look`] with [`Type::Label`] text, so every card
/// closes the same way, in the same place (#196).
pub(crate) fn back_button(ui: &mut egui::Ui, focused: bool) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 40.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let on = focused || resp.hovered();
    let look = menu_look(if on { Menu::Lit } else { Menu::Rest });
    let p = ui.painter();
    p.rect_filled(rect.translate(egui::vec2(4.0, 4.0)), 0.0, drop_shadow());
    p.rect_filled(rect, 0.0, look.fill);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(if focused { 3.0 } else { 2.0 }, look.border),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        lang::t("common.back"),
        Type::Label.font(),
        look.ink,
    );
    resp
}

/// Shorthand: `RichText::new(s).ty(Type::Body)`.
pub(crate) trait TypeExt {
    fn ty(self, t: Type) -> Self;
    /// Like [`TypeExt::ty`] but on [`Type::chrome`]: never the reading font.
    fn chrome(self, t: Type) -> Self;
}

impl TypeExt for RichText {
    fn ty(self, t: Type) -> Self {
        let text = self.font(t.font());
        match t.line_height() {
            Some(h) => text.line_height(Some(h)),
            None => text,
        }
    }

    fn chrome(self, t: Type) -> Self {
        self.font(t.chrome())
    }
}

/// egui's named text styles mapped onto the scale, so plain labels,
/// buttons and `.heading()` follow it too.
fn text_styles() -> std::collections::BTreeMap<egui::TextStyle, FontId> {
    use egui::TextStyle;
    [
        (TextStyle::Heading, Type::Heading.font()),
        (TextStyle::Body, Type::Body.font()),
        (TextStyle::Button, Type::Label.font()),
        (TextStyle::Small, Type::Caption.font()),
        // Kept for genuine numbers in tables only.
        (TextStyle::Monospace, FontId::monospace(Type::Small.size())),
    ]
    .into()
}

/// egui's widgets themed from the palette, so the chrome around the pixel
/// scenes (top bar, side panel, buttons, tabs, tick boxes, windows) reads as
/// part of the same night-and-gold set instead of stock grey and blue.
/// Square corners and hard, unblurred shadows suit the pixel art.
pub(crate) fn visuals(p: &Palette) -> egui::Visuals {
    use egui::{CornerRadius, Shadow, Stroke};
    let square = CornerRadius::ZERO;
    let mut v = egui::Visuals::dark();
    v.panel_fill = p.wall_dark;
    v.window_fill = p.night;
    v.window_stroke = Stroke::new(2.0, p.accent);
    v.window_corner_radius = square;
    v.menu_corner_radius = square;
    v.window_shadow = Shadow {
        offset: [6, 6],
        blur: 0,
        spread: 0,
        color: p.outline.gamma_multiply(0.8),
    };
    v.popup_shadow = Shadow {
        offset: [3, 3],
        blur: 0,
        spread: 0,
        color: p.outline.gamma_multiply(0.8),
    };
    v.faint_bg_color = p.wall;
    v.extreme_bg_color = p.outline;
    v.text_edit_bg_color = Some(p.outline);
    v.code_bg_color = p.outline;
    v.hyperlink_color = p.gold;
    v.warn_fg_color = p.ember;
    v.error_fg_color = p.bad;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, p.parchment);

    let w = &mut v.widgets;
    // Labels, separators and frames that don't react to the pointer.
    w.noninteractive.bg_fill = p.wall_dark;
    w.noninteractive.weak_bg_fill = p.wall_dark;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.wall);
    // egui's default dark text is a mid grey; playtesters found it hard to
    // read. Brighten plain text, and buttons' labels a touch more.
    w.noninteractive.fg_stroke.color = p.text;
    // At rest: a plum button with a dim brass edge.
    w.inactive.weak_bg_fill = p.button;
    w.inactive.bg_fill = p.outline;
    w.inactive.bg_stroke = Stroke::new(1.0, p.manila_dark);
    w.inactive.fg_stroke.color = p.text;
    // Under the pointer: lighter plum, gold edge.
    w.hovered.weak_bg_fill = p.button_hover;
    w.hovered.bg_fill = p.button_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.gold);
    w.hovered.fg_stroke.color = Color32::WHITE;
    // Pressed: sinks back to the outline colour with a gold edge.
    w.active.weak_bg_fill = p.outline;
    w.active.bg_fill = p.outline;
    w.active.bg_stroke = Stroke::new(2.0, p.gold);
    w.active.fg_stroke.color = Color32::WHITE;
    // An open menu or combo box.
    w.open.weak_bg_fill = p.button;
    w.open.bg_fill = p.outline;
    w.open.bg_stroke = Stroke::new(1.0, p.accent);
    w.open.fg_stroke.color = p.gold;
    for s in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        s.corner_radius = square;
        s.expansion = 0.0;
    }
    v
}

/// A colour `k` (0 to 1) of the way from `a` to `b`, for gradients in the
/// illustrated scenes.
pub(crate) fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The hand-picked colours of the illustrated scenes: the title screen's
/// parliament at sunset, the office around the desk and the view from its
/// window. They are art, not interface, so they stay the same in every
/// palette; keeping them here means every colour the game draws lives in
/// this one file (#180). Where a scene colour equals a palette step it uses
/// that step.
pub(crate) mod art {
    use super::{Color32, Palette};

    const P: Palette = Palette::STANDARD;

    /// The wash laid over the office at dawn, dusk and night.
    pub(crate) const WASH_DAWN: Color32 = Color32::from_rgb(255, 170, 140);
    pub(crate) const WASH_DUSK: Color32 = Color32::from_rgb(150, 70, 110);
    pub(crate) const WASH_NIGHT: Color32 = Color32::from_rgb(10, 14, 48);

    // Shared by the title and the office: Calder's flag and brass.
    /// The teal of Calder's flag.
    pub(crate) const TEAL: Color32 = Color32::from_rgb(31, 138, 138);
    /// The flag's teal in shadow.
    pub(crate) const TEAL_DARK: Color32 = Color32::from_rgb(22, 98, 104);
    /// Brass fittings, and the flag's gold in shadow.
    pub(crate) const BRASS: Color32 = Color32::from_rgb(200, 150, 60);
    /// A lit window across the city.
    pub(crate) const WINDOW_LIT: Color32 = Color32::from_rgb(255, 207, 107);
    /// A clear day sky.
    pub(crate) const DAY_SKY: Color32 = Color32::from_rgb(108, 168, 220);

    // Title screen.
    /// The title's sky, top to horizon.
    pub(crate) const TITLE_SKY: [Color32; 10] = [
        P.night,
        Color32::from_rgb(31, 22, 56),
        P.plum,
        P.menu_edge,
        Color32::from_rgb(110, 42, 92),
        Color32::from_rgb(151, 58, 90),
        Color32::from_rgb(196, 80, 90),
        Color32::from_rgb(226, 112, 79),
        P.ember,
        P.gold,
    ];
    /// A faint star.
    pub(crate) const STAR: Color32 = Color32::from_rgb(170, 150, 200);
    /// The haze around the setting sun (drawn veiled).
    pub(crate) const SUN_HAZE: Color32 = Color32::from_rgb(255, 190, 110);
    /// The sun's top edge.
    pub(crate) const SUN_TOP: Color32 = Color32::from_rgb(255, 224, 140);
    /// The sun's lower edge.
    pub(crate) const SUN_LOW: Color32 = Color32::from_rgb(255, 110, 92);
    /// A sunset cloud (drawn veiled).
    pub(crate) const CLOUD: Color32 = Color32::from_rgb(196, 92, 120);
    /// The sunlit underside of a cloud (drawn veiled).
    pub(crate) const CLOUD_LIT: Color32 = Color32::from_rgb(250, 150, 110);
    /// Parliament's stone.
    pub(crate) const STONE: Color32 = Color32::from_rgb(214, 196, 170);
    /// Stone catching the sun.
    pub(crate) const STONE_LIT: Color32 = Color32::from_rgb(238, 222, 194);
    /// Stone in shade.
    pub(crate) const STONE_SHADE: Color32 = Color32::from_rgb(150, 124, 120);
    /// The deep shadow between columns.
    pub(crate) const STONE_DEEP: Color32 = Color32::from_rgb(92, 66, 84);
    /// Honey-coloured stone, for the River Hall.
    pub(crate) const SANDSTONE: Color32 = Color32::from_rgb(206, 170, 122);
    /// Cooler grey stone, for the Glass Forum.
    pub(crate) const STONE_COOL: Color32 = Color32::from_rgb(188, 178, 176);
    /// Slate roofs and dark steel.
    pub(crate) const SLATE: Color32 = Color32::from_rgb(62, 58, 88);
    /// Slate catching the light.
    pub(crate) const SLATE_LIT: Color32 = Color32::from_rgb(96, 92, 126);
    /// Red roof tiles, their sunlit side, and the ribs between them.
    pub(crate) const TILE: Color32 = Color32::from_rgb(142, 62, 58);
    pub(crate) const TILE_LIT: Color32 = Color32::from_rgb(186, 92, 72);
    pub(crate) const TILE_DARK: Color32 = Color32::from_rgb(98, 40, 50);
    /// A glass dome, cool at the top and lit from the chamber below.
    pub(crate) const GLASS_COOL: Color32 = Color32::from_rgb(112, 160, 184);
    pub(crate) const GLASS_WARM: Color32 = Color32::from_rgb(244, 196, 124);
    /// Light glancing off glass.
    pub(crate) const GLASS_SHINE: Color32 = Color32::from_rgb(206, 230, 232);
    /// The copper dome.
    pub(crate) const DOME: Color32 = Color32::from_rgb(120, 158, 150);
    /// The dome's sunlit side.
    pub(crate) const DOME_LIT: Color32 = Color32::from_rgb(168, 204, 186);
    /// The dome's ribs.
    pub(crate) const DOME_RIB: Color32 = Color32::from_rgb(96, 130, 124);
    /// The glow of the open doorway (drawn veiled).
    pub(crate) const DOOR_GLOW: Color32 = Color32::from_rgb(255, 200, 110);
    /// The plaza's paving.
    pub(crate) const PLAZA: Color32 = Color32::from_rgb(28, 19, 40);
    /// A light paving seam.
    pub(crate) const PLAZA_SEAM: Color32 = Color32::from_rgb(36, 25, 50);
    /// A dark paving seam.
    pub(crate) const PLAZA_SEAM_DARK: Color32 = Color32::from_rgb(32, 22, 45);
    /// The reflecting pool.
    pub(crate) const POOL: Color32 = Color32::from_rgb(58, 32, 74);
    /// The pool's rim.
    pub(crate) const POOL_RIM: Color32 = Color32::from_rgb(90, 50, 96);
    /// Iron posts and flag bases.
    pub(crate) const IRON: Color32 = Color32::from_rgb(14, 10, 22);
    /// A street lamp's halo (drawn veiled).
    pub(crate) const LAMP_HALO: Color32 = Color32::from_rgb(255, 210, 130);
    /// A street lamp's light.
    pub(crate) const LAMP_LIGHT: Color32 = Color32::from_rgb(255, 227, 154);
    /// Citizens crossing the square, in silhouette.
    pub(crate) const CROWD: Color32 = Color32::from_rgb(12, 8, 18);

    // The office.
    /// The window glass at the top, at night.
    pub(crate) const GLASS_TOP: Color32 = P.night;
    /// The window glass at the bottom, at night.
    pub(crate) const GLASS_LOW: Color32 = P.menu_lit;
    /// The city's rooftops at night.
    pub(crate) const CITY: Color32 = Color32::from_rgb(30, 24, 48);
    /// Sunlight through the window.
    pub(crate) const SUN: Color32 = Color32::from_rgb(255, 226, 150);
    /// The green banker's lamp.
    pub(crate) const LAMP_GREEN: Color32 = Color32::from_rgb(46, 110, 70);
    /// Paper on the desk.
    pub(crate) const PAPER: Color32 = Color32::from_rgb(226, 218, 200);
    /// Paper's shaded edge.
    pub(crate) const PAPER_SHADE: Color32 = Color32::from_rgb(186, 176, 156);
    /// A folder on the desk.
    pub(crate) const FOLDER: Color32 = Color32::from_rgb(214, 180, 112);
    /// A folder's shaded edge.
    pub(crate) const FOLDER_SHADE: Color32 = Color32::from_rgb(160, 126, 70);
    /// The window's sky at dusk: glass top, glass bottom, rooftops.
    pub(crate) const DUSK_SKY: [Color32; 3] = [
        Color32::from_rgb(58, 40, 96),
        Color32::from_rgb(228, 120, 84),
        Color32::from_rgb(42, 30, 58),
    ];
    /// The window's sky at dawn: glass top, glass bottom, rooftops.
    pub(crate) const DAWN_SKY: [Color32; 3] = [
        Color32::from_rgb(92, 112, 172),
        Color32::from_rgb(248, 190, 150),
        Color32::from_rgb(64, 58, 88),
    ];
    /// The window's sky by day: glass top, glass bottom, rooftops.
    pub(crate) const DAY_WINDOW: [Color32; 3] = [
        DAY_SKY,
        Color32::from_rgb(192, 222, 240),
        Color32::from_rgb(86, 94, 120),
    ];

    // The view outside.
    /// Snow.
    pub(crate) const SNOW: Color32 = Color32::from_rgb(236, 240, 248);
    /// Rain.
    pub(crate) const RAIN: Color32 = Color32::from_rgb(150, 170, 196);
    /// Smoke after the fireworks.
    pub(crate) const SMOKE: Color32 = Color32::from_rgb(92, 90, 96);
    /// A tree trunk.
    pub(crate) const TRUNK: Color32 = Color32::from_rgb(70, 48, 36);
    /// A pink firework.
    pub(crate) const FIREWORK_PINK: Color32 = Color32::from_rgb(244, 120, 170);
    /// Spring leaves.
    pub(crate) const LEAF_SPRING: Color32 = Color32::from_rgb(96, 168, 84);
    /// Spring blossom.
    pub(crate) const BLOSSOM: Color32 = Color32::from_rgb(244, 178, 200);
    /// Summer leaves.
    pub(crate) const LEAF_SUMMER: Color32 = Color32::from_rgb(46, 120, 62);
    /// Autumn leaves.
    pub(crate) const LEAF_AUTUMN: Color32 = Color32::from_rgb(200, 112, 40);

    /// A grey of lightness `l`, cooled a touch, for an overcast sky.
    pub(crate) fn overcast(l: u8) -> Color32 {
        Color32::from_rgb(l, l, l.saturating_add(6))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colourblind_variant_keeps_good_and_bad_apart() {
        let p = Palette::COLOURBLIND;
        assert_ne!(p.good, p.bad);
        assert_ne!(p.good, Palette::STANDARD.good);
        assert_eq!(p.outline, Palette::STANDARD.outline);
        // No red-green pair left: good is blue, bad orange.
        assert!(p.good.b() > p.good.g() && p.bad.r() > p.bad.b());
    }

    /// Screens keep `const` copies of the chrome colours (gold, night...),
    /// so the variants must leave those alone.
    #[test]
    fn variants_only_change_the_colours_they_mean_to() {
        for c in Colours::ALL {
            let p = Palette::of(c);
            let s = Palette::STANDARD;
            for (a, b) in [
                (p.accent, s.accent),
                (p.echo, s.echo),
                (p.gold, s.gold),
                (p.ember, s.ember),
                (p.night, s.night),
                (p.plum, s.plum),
                (p.parchment, s.parchment),
            ] {
                assert_eq!(a, b, "{c:?} changed a const chrome colour");
            }
        }
    }

    /// Relative luminance, 0..1 (sRGB, roughly).
    fn lum(c: Color32) -> f32 {
        let f = |v: u8| (v as f32 / 255.0).powf(2.2);
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// The department on a coalition minister's name card, which is in their
    /// party's colour (#646).
    #[test]
    fn a_department_is_readable_on_every_party_colour() {
        for c in Colours::ALL {
            let p = Palette::of(c);
            for party in p.parties {
                let dept = contrast(p.outline, party);
                assert!(dept >= 4.5, "{c:?} {party:?}: {dept:.2} to 1");
            }
        }
    }

    /// The choice made on the budget's great project strip (#653): easy to
    /// read, and brighter than both the paper and the buttons beside it.
    #[test]
    fn a_chosen_button_stands_out_on_tan_paper() {
        for c in Colours::ALL {
            let p = Palette::of(c);
            let words = contrast(p.ink, p.gold);
            assert!(words >= 4.5, "{c:?}: {words:.2} to 1 is too faint");
            let edge = contrast(p.ink, p.manila);
            assert!(edge >= 3.0, "{c:?}: edge {edge:.2} to 1");
            assert!(lum(p.gold) > lum(p.manila), "{c:?}: duller than the paper");
            let beside = contrast(p.gold, p.button);
            assert!(beside >= 4.5, "{c:?}: like its neighbours, {beside:.2}");
        }
    }

    #[test]
    fn high_contrast_raises_contrast_where_text_sits() {
        let s = Palette::STANDARD;
        let h = Palette::HIGH_CONTRAST;
        for (name, f) in [
            (
                "text on card",
                (|p: &Palette| contrast(p.text, p.card)) as fn(&Palette) -> f32,
            ),
            ("asides on card", |p| contrast(p.muted, p.card)),
            ("good on card", |p| contrast(p.good, p.card)),
            ("bad on card", |p| contrast(p.bad, p.card)),
            ("ink on manila", |p| contrast(p.ink, p.manila)),
            ("quiet ink on manila", |p| contrast(p.ink_aside, p.manila)),
            ("good on manila", |p| contrast(p.tan_good, p.manila)),
            ("bad on manila", |p| contrast(p.tan_bad, p.manila)),
            ("faded ink on newsprint", |p| {
                contrast(p.ink_faded, p.newsprint)
            }),
        ] {
            assert!(f(&h) > f(&s), "{name}: high contrast is no higher");
            assert!(f(&h) >= 4.5, "{name}: below WCAG AA");
        }
    }

    /// "For" and "against" a great project, and the meters its strip on the
    /// budget moves (#659). Darker must not mean alike: each keeps its hue.
    #[test]
    fn good_and_bad_words_on_tan_paper_are_readable_and_tell_apart() {
        for c in Colours::ALL {
            let p = Palette::of(c);
            for (name, ink) in [("good", p.tan_good), ("bad", p.tan_bad)] {
                let words = contrast(ink, p.manila);
                assert!(words >= 4.5, "{c:?}: {name} is {words:.2} to 1, too faint");
            }
            // How much bluer than red (or greener, outside the colour-blind
            // palette, whose pair must differ in blue and yellow).
            let cool = |k: Color32| {
                let other = if c == Colours::Colourblind {
                    k.b()
                } else {
                    k.g()
                };
                i32::from(other) - i32::from(k.r())
            };
            let apart = cool(p.tan_good) - cool(p.tan_bad);
            assert!(apart >= 100, "{c:?}: good and bad are {apart} apart");
        }
    }

    /// Captions on the budget, great project and handover papers (#637), and
    /// on the parchment row picked in the project list.
    #[test]
    fn quiet_ink_on_tan_paper_is_readable_but_quieter_than_ink() {
        for c in Colours::ALL {
            let p = Palette::of(c);
            for paper in [p.manila, p.parchment] {
                let quiet = contrast(p.ink_aside, paper);
                assert!(quiet >= 4.5, "{c:?}: {quiet:.2} to 1 is too faint");
                assert!(quiet < contrast(p.ink, paper), "{c:?}: as loud as ink");
            }
        }
    }

    #[test]
    fn colour_settings_parse_from_flags_and_round_trip() {
        assert_eq!(Colours::parse("colourblind"), Some(Colours::Colourblind));
        assert_eq!(Colours::parse("High contrast"), Some(Colours::HighContrast));
        assert_eq!(Colours::parse("color-blind"), Some(Colours::Colourblind));
        assert_eq!(Colours::parse("sepia"), None);
        for c in Colours::ALL {
            assert_eq!(Colours::ALL[c.index() as usize], c);
            assert_eq!(Colours::parse(c.label()), Some(c));
        }
    }

    #[test]
    fn type_scale_is_ordered_and_pixel_sizes_sit_on_the_grid() {
        for t in Type::ALL {
            if t.is_pixel() {
                assert_eq!(t.size() % 8.0, 0.0, "{t:?} is off the 8px grid");
            }
        }
        assert!(Type::Title.size() > Type::Heading.size());
        assert!(Type::Heading.size() > Type::Label.size());
        assert!(Type::Lead.size() > Type::Body.size());
        assert!(Type::Body.size() > Type::Small.size());
        assert!(Type::Small.size() > Type::Caption.size());
    }

    #[test]
    fn bundled_fonts_lead_their_families_with_fallbacks_behind() {
        let f = fonts(BodyFont::Readable);
        let prop = &f.families[&FontFamily::Proportional];
        assert_eq!(prop[0], "body");
        assert!(prop.len() > 1, "egui fallbacks kept for symbols");
        let pixel = &f.families[&FontFamily::Name(PIXEL.into())];
        assert_eq!(pixel[0], PIXEL);
        assert!(f.font_data.contains_key("body"));
        assert!(f.font_data.contains_key(PIXEL));
        let reading = &f.families[&FontFamily::Name(READING.into())];
        assert_eq!(reading, prop, "the default reading font is the body font");
        let f = fonts(BodyFont::Dyslexic);
        let reading = &f.families[&FontFamily::Name(READING.into())];
        assert_eq!(reading[..2], [READING.to_string(), "body".to_string()]);
        assert_eq!(f.families[&FontFamily::Proportional][0], "body");
        // Both are real TrueType files; OpenDyslexic is OpenType (CFF).
        for bytes in [PIXEL_FONT, BODY_FONT] {
            assert_eq!(&bytes[..4], &[0, 1, 0, 0]);
        }
        assert_eq!(&DYSLEXIC_FONT[..4], b"OTTO");
    }

    #[test]
    fn every_body_font_loads_and_lays_out_text() {
        for body in BodyFont::ALL {
            let mut f = egui::epaint::text::Fonts::new(Default::default(), fonts(body));
            let galley = f.with_pixels_per_point(1.0).layout_no_wrap(
                "The cabinet sits.".into(),
                Type::Body.font(),
                Color32::WHITE,
            );
            assert!(galley.size().x > 50.0, "{body:?} drew no glyphs");
            assert_eq!(BodyFont::parse(body.label()), Some(body));
        }
    }

    #[test]
    fn line_spacing_respaces_running_text_but_not_pixel_text() {
        for spacing in LineSpacing::ALL {
            assert_eq!(LineSpacing::parse(spacing.label()), Some(spacing));
        }
        let (wide, normal) = (LineSpacing::Wide, LineSpacing::Normal);
        let (std, dys) = (BodyFont::Readable, BodyFont::Dyslexic);
        assert_eq!(Type::Body.line_height_with(wide, std), Some(29.0));
        assert_eq!(Type::Heading.line_height_with(wide, std), None);
        assert_eq!(Type::Body.line_height_with(normal, std), None);
        // OpenDyslexic's loose own spacing is tightened only at Normal (#339).
        assert_eq!(Type::Body.line_height_with(normal, dys), Some(21.0));
        assert_eq!(Type::Body.line_height_with(wide, dys), Some(29.0));
        assert_eq!(Type::Heading.line_height_with(normal, dys), None);
    }

    #[test]
    fn chrome_uses_the_palette_not_egui_defaults() {
        let p = Palette::STANDARD;
        let v = visuals(&p);
        let stock = egui::Visuals::dark();
        assert_eq!(v.selection.bg_fill, p.selected);
        assert_ne!(v.selection.bg_fill, stock.selection.bg_fill);
        assert_eq!(v.panel_fill, p.wall_dark);
        assert_eq!(v.widgets.inactive.weak_bg_fill, p.button);
        assert_eq!(v.window_shadow.blur, 0);
        assert_eq!(v.widgets.hovered.corner_radius, egui::CornerRadius::ZERO);
    }
}
