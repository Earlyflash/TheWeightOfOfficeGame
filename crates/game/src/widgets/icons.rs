//! The game's one pixel icon sheet (#183): small marks drawn on an 8x8
//! art grid from the palette, like the portraits and mood badges, so the
//! desk never mixes pixel art with font glyphs or smooth vector shapes.
//! Each art pixel is painted as a whole number of physical pixels and
//! snapped to the pixel grid, so icons stay crisp at any UI scale.
//! Presentation only.

use crate::assets;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Sense, Vec2, vec2};

/// Icon size in art pixels (square).
pub(crate) const ICON: usize = 8;

type Grid = [&'static str; ICON];

/// One mark on the sheet. `#` pixels take the caller's colour, `o` pixels
/// are the shared dark outline and `w` pixels are white.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Up,
    Down,
    Level,
    Tick,
    Cross,
    /// Marks the player's own party wherever parties are listed.
    Star,
    /// A faction (voter bloc) in a list of meter changes.
    Pawn,
    /// An empty tick box, and one ticked (the tick in outline ink).
    Box,
    BoxTicked,
    /// A series' colour key, e.g. in a chart legend.
    Dot,
    /// A hooked arrow back: this happened because of an earlier decision.
    Echo,
    /// Danger: a warning triangle with a white exclamation mark.
    Warn,
    /// A scenario's goal met, and the starred medal for gold.
    Medal,
    MedalStar,
    /// A scenario still to be unlocked, and one just opened.
    Locked,
    Unlocked,
    /// A pen: ask for something in writing.
    Pen,
}

/// The medal for a scenario result: silver for met, gold with a star for
/// gold, so the two differ by more than colour.
pub(crate) fn medal(result: sim::ScenarioResult) -> (Icon, Color32) {
    match result {
        sim::ScenarioResult::Gold => (Icon::MedalStar, palette().gold),
        _ => (Icon::Medal, palette().muted),
    }
}

impl Icon {
    #[cfg(test)]
    pub(crate) const ALL: [Icon; 17] = [
        Icon::Up,
        Icon::Down,
        Icon::Level,
        Icon::Tick,
        Icon::Cross,
        Icon::Star,
        Icon::Pawn,
        Icon::Box,
        Icon::BoxTicked,
        Icon::Dot,
        Icon::Echo,
        Icon::Warn,
        Icon::Medal,
        Icon::MedalStar,
        Icon::Locked,
        Icon::Unlocked,
        Icon::Pen,
    ];

    fn grid(self) -> &'static Grid {
        match self {
            Icon::Up => &UP,
            Icon::Down => &DOWN,
            Icon::Level => &LEVEL,
            Icon::Tick => &TICK,
            Icon::Cross => &CROSS,
            Icon::Star => &STAR,
            Icon::Pawn => &PAWN,
            Icon::Box => &BOX,
            Icon::BoxTicked => &BOX_TICKED,
            Icon::Dot => &DOT,
            Icon::Echo => &ECHO,
            Icon::Warn => &WARN,
            Icon::Medal => &MEDAL,
            Icon::MedalStar => &MEDAL_STAR,
            Icon::Locked => &LOCKED,
            Icon::Unlocked => &UNLOCKED,
            Icon::Pen => &PEN,
        }
    }
}

const UP: Grid = [
    "........", "...oo...", "..o##o..", ".o####o.", "o######o", "oooooooo", "........", "........",
];
const DOWN: Grid = [
    "........", "........", "oooooooo", "o######o", ".o####o.", "..o##o..", "...oo...", "........",
];
const LEVEL: Grid = [
    "........", "..oooo..", ".o####o.", ".o####o.", ".o####o.", ".o####o.", "..oooo..", "........",
];
const TICK: Grid = [
    "......oo", ".....o#o", "o...o#o.", "#o.o#o..", "o#o#o...", ".o#o....", "..o.....", "........",
];
const CROSS: Grid = [
    "oo....oo", "o#o..o#o", ".o#oo#o.", "..o##o..", "..o##o..", ".o#oo#o.", "o#o..o#o", "oo....oo",
];

const STAR: Grid = [
    "...oo...", "..o##o..", "oo####oo", "o######o", ".o####o.", ".o####o.", "o##oo##o", "oo....oo",
];
const PAWN: Grid = [
    "...oo...", "..o##o..", "..o##o..", "...oo...", "..o##o..", ".o####o.", "o######o", "oooooooo",
];

const BOX: Grid = [
    "oooooooo", "o######o", "o######o", "o######o", "o######o", "o######o", "o######o", "oooooooo",
];
const BOX_TICKED: Grid = [
    "oooooooo", "o######o", "o#####oo", "o####ooo", "oo##oo#o", "ooooo##o", "o#oo###o", "oooooooo",
];

const DOT: Grid = [
    "..oooo..", ".o####o.", "o######o", "o######o", "o######o", "o######o", ".o####o.", "..oooo..",
];
const ECHO: Grid = [
    "......oo", ".....o#o", "..o..o#o", ".o#ooo#o", "o######o", ".o#ooooo", "..o.....", "........",
];
const WARN: Grid = [
    "...##...", "...##...", "..#ww#..", "..#ww#..", ".##ww##.", ".######.", "###ww###", "########",
];

const MEDAL: Grid = [
    "..oooo..", ".o####o.", "o######o", "o######o", ".o####o.", "..oooo..", ".##oo##.", ".##..##.",
];
const MEDAL_STAR: Grid = [
    "..oooo..", ".o#ww#o.", "o#wwww#o", "o##ww##o", ".o####o.", "..oooo..", ".##oo##.", ".##..##.",
];
const LOCKED: Grid = [
    "..####..", ".#....#.", ".#....#.", "oooooooo", "o######o", "o##oo##o", "o######o", "oooooooo",
];
const UNLOCKED: Grid = [
    "..####..", ".#....#.", ".#......", "oooooooo", "o######o", "o##oo##o", "o######o", "oooooooo",
];
const PEN: Grid = [
    ".....oo.", "....o##o", "...o###o", "..o###o.", ".o###o..", "o###o...", "o##o....", "ooo.....",
];

/// Marks too small for the 8x8 sheet, for charts with little room such as
/// the term's timeline: `#` pixels take the caller's colour.
pub(crate) type Mark = &'static [&'static str];
/// A consequence of an earlier decision.
pub(crate) const MARK_DIAMOND: Mark = &["..#..", ".###.", "#####", ".###.", "..#.."];
/// A minister who left.
pub(crate) const MARK_CROSS: Mark = &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"];
/// A turn of a long crisis: a warning flag.
pub(crate) const MARK_CRISIS: Mark = &["###..", "#####", "###..", "#....", "#...."];
/// The latest point on a trend line.
pub(crate) const MARK_POINT: Mark = &[".##.", "####", "####", ".##."];
/// A section that is folded shut, and one that is open. The open one also
/// marks a drop-down list.
pub(crate) const MARK_SHUT: Mark = &["#...", "##..", "###.", "####", "###.", "##..", "#..."];
pub(crate) const MARK_OPEN: Mark = &["#######", ".#####.", "..###..", "...#..."];
/// An election: a ballot box with its slot.
pub(crate) const MARK_BALLOT: Mark = &[
    "..####..", "########", "#......#", "#......#", "#......#", "########",
];

/// Paints `mark` in `color` centred on `centre`, about one point per art
/// pixel and snapped to the pixel grid.
pub(crate) fn paint_mark(painter: &Painter, mark: Mark, color: Color32, centre: Pos2, ppp: f32) {
    let px = ppp.round().max(1.0) / ppp;
    let size = vec2(mark[0].len() as f32, mark.len() as f32) * px;
    let at = assets::snap(centre - size / 2.0, ppp);
    paint_grid(painter, mark, at, px, |c| (c == b'#').then_some(color));
}

/// The fold mark of a collapsing header, in place of egui's smooth triangle.
pub(crate) fn fold_icon(ui: &mut egui::Ui, openness: f32, response: &egui::Response) {
    let mark = if openness > 0.5 { MARK_OPEN } else { MARK_SHUT };
    let color = ui.style().interact(response).fg_stroke.color;
    let ppp = ui.ctx().pixels_per_point();
    paint_mark(ui.painter(), mark, color, response.rect.center(), ppp);
}

/// The arrow of a drop-down list, in place of egui's smooth triangle.
pub(crate) fn drop_icon(
    ui: &egui::Ui,
    rect: Rect,
    visuals: &egui::style::WidgetVisuals,
    _open: bool,
) {
    let ppp = ui.ctx().pixels_per_point();
    let color = visuals.fg_stroke.color;
    paint_mark(ui.painter(), MARK_OPEN, color, rect.center(), ppp);
}

/// Physical pixels per art pixel for an icon about `points` tall.
pub(crate) fn icon_px(points: f32, ppp: f32) -> f32 {
    assets::whole_scale(ICON as f32, points, ppp) / ppp
}

/// Paints `icon` in `color` with its top-left at `at`, each art pixel `px`
/// points square, and returns the area it covers.
pub(crate) fn paint_icon(
    painter: &Painter,
    icon: Icon,
    color: Color32,
    at: Pos2,
    px: f32,
    ppp: f32,
) -> Rect {
    paint_icon_faded(painter, icon, color, at, (px, ppp), 1.0)
}

/// [`paint_icon`] with the whole icon, outline too, at `alpha` (0..1), for
/// marks that fade out such as the floating meter changes.
pub(crate) fn paint_icon_faded(
    painter: &Painter,
    icon: Icon,
    color: Color32,
    at: Pos2,
    (px, ppp): (f32, f32),
    alpha: f32,
) -> Rect {
    let at = assets::snap(at, ppp);
    let color = color.gamma_multiply(alpha);
    let outline = palette().outline.gamma_multiply(alpha);
    let white = palette().icon_white.gamma_multiply(alpha);
    paint_grid(painter, icon.grid(), at, px, |c| match c {
        b'#' => Some(color),
        b'o' => Some(outline),
        b'w' => Some(white),
        _ => None,
    });
    Rect::from_min_size(at, vec2(ICON as f32 * px, ICON as f32 * px))
}

/// Paints `rows` of art pixels, each `px` points square, from `at` (already
/// on the pixel grid), coloured by `fill` (`None` leaves a pixel empty).
fn paint_grid(
    painter: &Painter,
    rows: &[&str],
    at: Pos2,
    px: f32,
    fill: impl Fn(u8) -> Option<Color32>,
) {
    // One mesh of plain quads: no edge feathering, so even one-physical-
    // pixel art pixels come out solid.
    let mut mesh = egui::Mesh::default();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            let Some(fill) = fill(c) else { continue };
            let min = at + vec2(x as f32 * px, y as f32 * px);
            mesh.add_colored_rect(Rect::from_min_size(min, vec2(px, px)), fill);
        }
    }
    painter.add(mesh);
}

/// Shapes worked out cell by cell rather than drawn as a grid, such as the
/// dials, the voters ring and the seats of the chamber: every art pixel in
/// `rows` within `reach` of `centre` takes the colour `cell` gives for its
/// offset from the centre (y up is negative; `None` leaves it empty). `px`
/// is points per art pixel, as from [`cell_px`]; `centre` should be snapped.
pub(crate) fn cells(
    centre: Pos2,
    reach: f32,
    rows: Rows,
    px: f32,
    cell: impl Fn(Vec2) -> Option<Color32>,
) -> egui::Shape {
    let n = (reach / px).ceil() as i32;
    let last = match rows {
        Rows::Upper => 0,
        Rows::All => n,
    };
    let mut mesh = egui::Mesh::default();
    for gy in -n..last {
        // Runs of one colour along a row are one quad.
        let mut run: Option<(i32, Color32)> = None;
        for gx in -n..=n {
            let c = (gx < n)
                .then(|| cell(vec2(gx as f32 + 0.5, gy as f32 + 0.5) * px))
                .flatten();
            if run.map(|r| r.1) != c {
                if let Some((x0, col)) = run {
                    let min = centre + vec2(x0 as f32, gy as f32) * px;
                    let size = vec2((gx - x0) as f32, 1.0) * px;
                    mesh.add_colored_rect(Rect::from_min_size(min, size), col);
                }
                run = c.map(|c| (gx, c));
            }
        }
    }
    egui::Shape::mesh(mesh)
}

/// Which half of the grid [`cells`] fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rows {
    /// Only above the centre, for half-round dials.
    Upper,
    All,
}

/// Points per art pixel for cells about `art_px` points square, a whole
/// number of physical pixels.
pub(crate) fn cell_px(art_px: f32, ppp: f32) -> f32 {
    assets::whole_scale(1.0, art_px, ppp) / ppp
}

/// A pixel disc about `radius` points round, with a rim one art pixel wide
/// and `fill` inside it (`None` leaves it hollow), about eight art pixels
/// across like the icons.
pub(crate) fn disc(
    centre: Pos2,
    radius: f32,
    fill: Option<Color32>,
    rim: Color32,
    ppp: f32,
) -> egui::Shape {
    let px = icon_px(radius * 2.0, ppp);
    let r = (radius / px).round().max(2.0) * px;
    cells(assets::snap(centre, ppp), r, Rows::All, px, |off| {
        let d = off.length();
        if d > r {
            None
        } else if d > r - px {
            Some(rim)
        } else {
            fill
        }
    })
}

/// An icon laid out inline, about `points` tall, e.g. beside a label.
pub(crate) fn icon(ui: &mut egui::Ui, icon: Icon, color: Color32, points: f32) -> egui::Response {
    let ppp = ui.ctx().pixels_per_point();
    let px = icon_px(points, ppp);
    let side = ICON as f32 * px;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_icon(ui.painter(), icon, color, rect.min, px, ppp);
    }
    response
}

/// `icon` in `color`, then `text` (set in `ty`) wrapping beside it, the
/// icon as tall as the text and centred on its first line. For inline
/// marks such as "because of" lines.
pub(crate) fn icon_label(
    ui: &mut egui::Ui,
    (icon, color): (Icon, Color32),
    text: egui::RichText,
    ty: Type,
) {
    let font = ty.font();
    let line = ty
        .line_height()
        .unwrap_or_else(|| ui.fonts_mut(|f| f.row_height(&font)));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = (ty.size() * 0.3).round();
        let ppp = ui.ctx().pixels_per_point();
        let px = icon_px(ty.size() * 0.8, ppp);
        let side = ICON as f32 * px;
        let (rect, _) = ui.allocate_exact_size(vec2(side, line), Sense::hover());
        if ui.is_rect_visible(rect) {
            let at = Pos2::new(rect.left(), rect.center().y - side / 2.0);
            paint_icon(ui.painter(), icon, color, at, px, ppp);
        }
        ui.add(egui::Label::new(text.ty(ty)).wrap());
    });
}

/// Paints `text` with `icon` beside it (before it when `icon_first`), the
/// pair placed as one block at `anchor` by `align`, the icon no taller
/// as the font. For painter-drawn labels such as chart captions and
/// buttons. Returns the area covered.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_with_text(
    painter: &Painter,
    anchor: Pos2,
    align: egui::Align2,
    (icon, icon_color): (Icon, Color32),
    icon_first: bool,
    text: String,
    font: egui::FontId,
    text_color: Color32,
) -> Rect {
    let ppp = painter.ctx().pixels_per_point();
    let px = icon_px(font.size, ppp);
    let side = ICON as f32 * px;
    let gap = (font.size * 0.3).round();
    let galley = painter.layout_no_wrap(text, font, text_color);
    let size = vec2(galley.size().x + gap + side, galley.size().y.max(side));
    let rect = align.anchor_size(anchor, size);
    let (text_x, icon_x) = if icon_first {
        (rect.left() + side + gap, rect.left())
    } else {
        (rect.left(), rect.left() + galley.size().x + gap)
    };
    let text_y = rect.center().y - galley.size().y / 2.0;
    paint_icon(
        painter,
        icon,
        icon_color,
        Pos2::new(icon_x, rect.center().y - side / 2.0),
        px,
        ppp,
    );
    painter.galley(Pos2::new(text_x, text_y), galley, text_color);
    rect
}

/// A tick box drawn from the sheet, in place of egui's vector one: a
/// pixel box the height of the label's font, ticked in outline ink, with
/// the label beside it. Clicking the box or its label toggles `checked`.
pub(crate) fn checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let text: egui::WidgetText = text.into();
    let galley = (!text.is_empty()).then(|| {
        text.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        )
    });
    let ppp = ui.ctx().pixels_per_point();
    let line = galley
        .as_ref()
        .map_or(ui.spacing().interact_size.y, |g| g.size().y);
    let px = icon_px(line * 0.8, ppp);
    let side = ICON as f32 * px;
    let gap = ui.spacing().icon_spacing;
    let width = side + galley.as_ref().map_or(0.0, |g| gap + g.size().x);
    let height = line.max(side).max(ui.spacing().interact_size.y);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    let label = galley
        .as_ref()
        .map_or(String::new(), |g| g.text().to_owned());
    let (on, enabled) = (*checked, ui.is_enabled());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, &label));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            palette().manila
        } else {
            palette().parchment
        };
        let icon = if *checked { Icon::BoxTicked } else { Icon::Box };
        let at = Pos2::new(rect.left(), rect.center().y - side / 2.0);
        paint_icon(ui.painter(), icon, fill, at, px, ppp);
        if let Some(g) = galley {
            let color = ui.style().interact(&response).text_color();
            let pos = Pos2::new(rect.left() + side + gap, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, color);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_square_and_use_known_pixels() {
        for i in Icon::ALL {
            for row in i.grid() {
                assert_eq!(row.len(), ICON, "{i:?}");
                assert!(row.bytes().all(|c| matches!(c, b'.' | b'#' | b'o' | b'w')));
            }
            assert!(
                i.grid().iter().any(|r| r.contains('#')),
                "{i:?} has no fill"
            );
        }
    }

    #[test]
    fn marks_are_rectangles_of_known_pixels() {
        for mark in [
            MARK_DIAMOND,
            MARK_CROSS,
            MARK_CRISIS,
            MARK_POINT,
            MARK_SHUT,
            MARK_OPEN,
            MARK_BALLOT,
        ] {
            for row in mark {
                assert_eq!(row.len(), mark[0].len(), "{mark:?}");
                assert!(row.bytes().all(|c| matches!(c, b'.' | b'#')));
            }
        }
    }

    #[test]
    fn cells_stay_on_the_grid_and_in_their_half() {
        let c = Pos2::new(50.0, 50.0);
        let all = |_: Vec2| Some(Color32::WHITE); // style-ok: test colour
        let bounds = |rows| cells(c, 9.0, rows, 2.0, all).visual_bounding_rect();
        assert_eq!(
            bounds(Rows::Upper),
            Rect::from_min_max(c - vec2(10.0, 10.0), c + vec2(10.0, 0.0))
        );
        assert_eq!(
            bounds(Rows::All),
            Rect::from_center_size(c, Vec2::splat(20.0))
        );
    }

    #[test]
    fn discs_are_symmetric_and_near_the_size_asked_for() {
        let c = Pos2::new(50.0, 50.0);
        for ppp in [1.0, 1.5, 2.0] {
            for r in [2.0, 3.5, 5.0, 8.0] {
                let b = disc(c, r, None, palette().muted, ppp).visual_bounding_rect();
                assert!((b.center() - c).length() < 0.01, "{r} at {ppp}: {b:?}");
                assert!((b.width() / 2.0 - r).abs() <= 1.0, "{r} at {ppp}: {b:?}");
            }
        }
    }

    #[test]
    fn icons_draw_at_whole_physical_pixels() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let px = icon_px(12.0, ppp);
            assert_eq!((px * ppp).fract(), 0.0);
            assert!(px * ppp >= 1.0);
        }
    }
}
