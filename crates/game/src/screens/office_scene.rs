//! The pixel-art office behind the game screen: your desk along the bottom
//! (telephone, reading lamp, in-tray), a panelled wall with a tall window
//! onto the capital, and the Calder flag on its pole. The window's sky and
//! a wash of light over the room follow the turn's time of day (#213; see
//! [`crate::daylight`]); the season and the country's mood show outside
//! it (#68; see [`super::outside`]).
//!
//! The scene is anchored to the panel's edges rather than scaled as one
//! picture, so the window and flag sit in the margins either side of the
//! card and the desk peeks out below it at any window size. It is static
//! (no animation, so it costs no repaints and screenshots are byte-stable)
//! and drawn with the same whole-number pixel scale as the title scene.
//! Presentation only: nothing here touches the simulation.

use super::outside::{self, Outside};
use super::title_scene::{Canvas, h2, lerp};
use crate::assets;
use crate::daylight::{self, Light};
use crate::style::palette;
use eframe::egui::{Color32, Painter, Rect, Stroke, StrokeKind, vec2};

/// Art pixels the panel is at least this tall in, which sets the scale.
const ROWS: f32 = 200.0;
/// Height of the desk along the bottom, in art pixels.
const DESK: f32 = 24.0;
/// Left edge of the telephone on the desk, in art pixels.
const PHONE_X: f32 = 30.0;

const TEAL: Color32 = Color32::from_rgb(31, 138, 138);
const TEAL_DARK: Color32 = Color32::from_rgb(22, 98, 104);
const BRASS: Color32 = Color32::from_rgb(200, 150, 60);
const GLASS_TOP: Color32 = Color32::from_rgb(20, 15, 38);
const GLASS_LOW: Color32 = Color32::from_rgb(58, 34, 80);
const CITY: Color32 = Color32::from_rgb(30, 24, 48);
const SUN: Color32 = Color32::from_rgb(255, 226, 150);
const LAMP_GREEN: Color32 = Color32::from_rgb(46, 110, 70);
const PAPER: Color32 = Color32::from_rgb(226, 218, 200);
const PAPER_SHADE: Color32 = Color32::from_rgb(186, 176, 156);
const FOLDER: Color32 = Color32::from_rgb(214, 180, 112);
const FOLDER_SHADE: Color32 = Color32::from_rgb(160, 126, 70);

/// Where the desk's clickable things ended up on screen.
pub(crate) struct Desk {
    /// The telephone, handset and cord included.
    pub phone: Rect,
    /// The in-tray and whatever is stacked in it.
    pub tray: Rect,
    /// Screen y of the desk's top edge, where things stand (the red box).
    pub top: f32,
}

/// Draws the office into `rect` (the central panel). `card` is the width of
/// the centred card in front of it, so the window and flag can stand in the
/// margins either side of it when there is room. `waiting` is how many
/// put-off dilemmas sit in the in-tray, each drawn as a tied folder, and
/// `view` is what the window looks out on.
/// Returns where the telephone and in-tray are, so the caller can make
/// them clickable.
pub(crate) fn draw(
    painter: &Painter,
    rect: Rect,
    card: f32,
    waiting: usize,
    view: Outside,
) -> Desk {
    let ppp = painter.pixels_per_point();
    let s = scale(rect.height(), ppp);
    let painter = painter.with_clip_rect(rect);
    let c = Canvas {
        painter: &painter,
        origin: assets::snap(rect.min, ppp),
        s,
    };
    let w = (rect.width() / s).ceil();
    let ht = (rect.height() / s).ceil();
    let desk = ht - DESK;
    wall(&c, w, desk);
    // Centre the window and flag in the margins, but never off the wall.
    let margin = ((rect.width() - card) / 2.0 / s).max(0.0);
    let (win_w, flag_w) = (34.0, 22.0);
    let win_x = (margin / 2.0 - win_w / 2.0).max(12.0);
    let flag_x = (w - margin / 2.0 - flag_w / 2.0).min(w - flag_w - 6.0);
    let light = daylight::light();
    window(&c, win_x, 18.0, win_w, desk - 70.0, light, view);
    flag(&c, flag_x, 22.0, desk);
    desk_top(&c, w, desk, ht);
    lamp(&c, 8.0, desk);
    phone(&c, PHONE_X, desk);
    let tray_x = w - 46.0;
    let top = in_tray(&c, tray_x, desk, waiting);
    // The hour's light over the whole room, then the lamp's pool on top
    // of it, so after dark the desk is lit by the lamp alone.
    if let Some(tint) = light.tint() {
        c.rect(0.0, 0.0, w, ht, tint);
    }
    // A cone widening from the shade down to the desk, and a spill of
    // light over the desk's edge.
    let pool = light.lamplight();
    let lamp_mid = 8.0 + 8.0;
    for row in 0..14 {
        let span = 16.0 + row as f32 * 2.0;
        c.rect(
            lamp_mid - span / 2.0,
            desk - 14.0 + row as f32,
            span,
            1.0,
            pool,
        );
    }
    c.rect(lamp_mid - 22.0, desk, 44.0, 4.0, pool);
    let at = |x: f32, y: f32| c.origin + vec2(x, y) * s;
    Desk {
        phone: Rect::from_min_max(at(PHONE_X - 2.0, desk - 11.0), at(PHONE_X + 22.0, desk)),
        tray: Rect::from_min_max(at(tray_x, top), at(tray_x + 32.0, desk)),
        top: at(0.0, desk).y,
    }
}

/// `--office-scene SEASON,LIGHT` (#264): the empty office alone, filling
/// the window, for the website's scene renders (`scripts/site-assets.sh`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Still {
    pub season: outside::Season,
    pub light: Light,
}

impl Still {
    /// Parse `winter,night`: a season, then a time of day (`dawn`, `day`,
    /// `dusk` or `night`); either may be left out.
    pub(crate) fn parse(v: &str) -> Option<Still> {
        let mut still = Still {
            season: outside::Season::default(),
            light: Light::default(),
        };
        for part in v.split(',').map(|p| p.trim().to_ascii_lowercase()) {
            match part.as_str() {
                "winter" => still.season = outside::Season::Winter,
                "spring" => still.season = outside::Season::Spring,
                "summer" => still.season = outside::Season::Summer,
                "autumn" => still.season = outside::Season::Autumn,
                "dawn" => still.light = Light::Dawn,
                "day" => still.light = Light::Day,
                "dusk" => still.light = Light::Dusk,
                "night" => still.light = Light::Night,
                "" => {}
                _ => return None,
            }
        }
        Some(still)
    }

    /// Paint the office into the whole window, with no card in front.
    pub(crate) fn show(self, ui: &mut eframe::egui::Ui) {
        eframe::egui::CentralPanel::default()
            .frame(eframe::egui::Frame::NONE)
            .show(ui, |ui| {
                daylight::set(self.light);
                let view = Outside {
                    season: self.season,
                    ..Outside::default()
                };
                draw(ui.painter(), ui.clip_rect(), 0.0, 0, view);
            });
    }
}

/// Draws a ring around something on the desk (the telephone or the
/// in-tray) when the mouse is over it, so it reads as something you can
/// pick up. `rect` is one of the rects [`draw`] returned.
pub(crate) fn highlight(painter: &Painter, rect: Rect) {
    let pad = rect.height() / 11.0;
    painter.rect_stroke(
        rect.expand(pad),
        0.0,
        Stroke::new(pad, BRASS),
        StrokeKind::Outside,
    );
}

/// Points per art pixel: the largest whole number of physical pixels that
/// still fits at least [`ROWS`] art pixels into `height`.
fn scale(height: f32, ppp: f32) -> f32 {
    (height * ppp / ROWS).floor().max(1.0) / ppp
}

/// Striped wallpaper over a panelled wainscot, with a picture rail.
fn wall(c: &Canvas, w: f32, desk: f32) {
    let rail = desk - 52.0;
    c.rect(0.0, 0.0, w, desk, palette().wall);
    let stripe = lerp(palette().wall, palette().wall_dark, 0.6);
    let mut x = 3.0;
    while x < w {
        c.rect(x, 0.0, 1.0, rail, stripe);
        // A small diamond between stripes, alternating height.
        let y = if (x as u32 / 10).is_multiple_of(2) {
            14.0
        } else {
            34.0
        };
        let mut d = y;
        while d < rail - 4.0 {
            c.px(x + 5.0, d, stripe);
            c.px(x + 4.0, d + 1.0, stripe);
            c.px(x + 6.0, d + 1.0, stripe);
            c.px(x + 5.0, d + 2.0, stripe);
            d += 40.0;
        }
        x += 10.0;
    }
    c.rect(0.0, 0.0, w, 3.0, palette().wall_dark);
    c.rect(0.0, 3.0, w, 1.0, palette().outline);
    // Wainscot: dark panels under a wooden rail.
    c.rect(0.0, rail, w, desk - rail, palette().wall_dark);
    c.rect(0.0, rail, w, 3.0, palette().wood_dark);
    c.rect(0.0, rail, w, 1.0, palette().wood);
    let mut x = 4.0;
    while x + 30.0 < w {
        outline(
            c,
            x,
            rail + 8.0,
            30.0,
            desk - rail - 14.0,
            palette().outline,
        );
        outline(
            c,
            x + 1.0,
            rail + 9.0,
            28.0,
            desk - rail - 16.0,
            lerp(palette().wall_dark, palette().wall, 0.5),
        );
        x += 36.0;
    }
}

/// The window's sky at each hour: the top and bottom of the glass, the
/// city's rooftops, and one in how many of its windows is lit.
fn sky(light: Light) -> (Color32, Color32, Color32, u32) {
    match light {
        Light::Night => (GLASS_TOP, GLASS_LOW, CITY, 3),
        Light::Dusk => (
            Color32::from_rgb(58, 40, 96),
            Color32::from_rgb(228, 120, 84),
            Color32::from_rgb(42, 30, 58),
            5,
        ),
        Light::Dawn => (
            Color32::from_rgb(92, 112, 172),
            Color32::from_rgb(248, 190, 150),
            Color32::from_rgb(64, 58, 88),
            9,
        ),
        Light::Day => (
            Color32::from_rgb(108, 168, 220),
            Color32::from_rgb(192, 222, 240),
            Color32::from_rgb(86, 94, 120),
            0,
        ),
    }
}

/// A tall sash window onto the capital between red curtains, its sky
/// matching the time of day and the weather, the season and the mood of
/// the street outside.
fn window(c: &Canvas, x: f32, y: f32, w: f32, ht: f32, light: Light, view: Outside) {
    let ht = ht.max(40.0);
    let (glass_top, glass_low, city, lit) = sky(light);
    let (glass_top, glass_low) = (view.sky(glass_top), view.sky(glass_low));
    // Glass: the sky in bands, then stars and a moon after dark or the
    // sun by day, over the city.
    let bands = 6;
    for i in 0..bands {
        let k = i as f32 / (bands - 1) as f32;
        let top = y + ht * i as f32 / bands as f32;
        c.rect(
            x,
            top,
            w,
            ht / bands as f32 + 1.0,
            lerp(glass_top, glass_low, k),
        );
    }
    match light {
        _ if !view.clear() => {}
        Light::Night | Light::Dusk => stars_and_moon(c, x, y, w, ht, light, glass_top, glass_low),
        Light::Dawn => sun(c, x + w * 0.7, y + ht - 32.0),
        Light::Day => sun(c, x + w - 10.0, y + 6.0),
    }
    outside::sky_layer(c, view, x, y, w, ht);
    // Rooftops with lit windows, and the parliament dome.
    let base = y + ht;
    let mut roofs = Vec::new();
    let mut bx = 0.0;
    let mut i = 0;
    while bx < w {
        let bw = 4.0 + (h2(i, 3) % 5) as f32;
        let bh = 6.0 + (h2(i, 5) % 12) as f32;
        let bw = bw.min(w - bx);
        c.rect(x + bx, base - bh, bw, bh, city);
        roofs.push((bx, bw, bh));
        for wy in (2..bh as u32 - 1).step_by(3) {
            for wx in (1..bw as u32).step_by(2) {
                if lit > 0 && h2(i * 31 + wx, wy).is_multiple_of(lit) {
                    c.px(x + bx + wx as f32, base - bh + wy as f32, palette().gold);
                }
            }
        }
        bx += bw;
        i += 1;
    }
    let dx = x + w * 0.35;
    for (dy, span) in [(0.0, 2.0), (1.0, 4.0), (2.0, 8.0), (3.0, 10.0), (4.0, 10.0)] {
        c.rect(dx - span / 2.0, base - 22.0 + dy, span, 1.0, city);
    }
    c.rect(dx - 6.0, base - 17.0, 12.0, 17.0, city);
    c.rect(dx, base - 25.0, 1.0, 3.0, city);
    c.px(dx, base - 26.0, palette().ember);
    outside::street_layer(c, view, x, y, w, base, &roofs);
    frame_and_curtains(c, x, y, w, ht);
}

/// A round sun, with a paler rim, centred on (`cx`, `cy`).
fn sun(c: &Canvas, cx: f32, cy: f32) {
    let rim = lerp(SUN, palette().parchment, 0.5);
    for (dy, span) in [
        (-3.0, 2.0),
        (-2.0, 4.0),
        (-1.0, 6.0),
        (0.0, 6.0),
        (1.0, 4.0),
        (2.0, 2.0),
    ] {
        c.rect(cx - span / 2.0 - 1.0, cy + dy, span + 2.0, 1.0, rim);
        c.rect(cx - span / 2.0, cy + dy, span, 1.0, SUN);
    }
}

/// Stars and a crescent moon; at dusk only the brightest stars are out,
/// high in the darkening sky.
#[allow(clippy::too_many_arguments)]
fn stars_and_moon(
    c: &Canvas,
    x: f32,
    y: f32,
    w: f32,
    ht: f32,
    light: Light,
    glass_top: Color32,
    glass_low: Color32,
) {
    let dusk = light == Light::Dusk;
    let depth = if dusk { 4 } else { 2 };
    for i in 0..(w * ht / 40.0) as u32 {
        let r = h2(i, 7);
        let (sx, sy) = (
            (r % w as u32) as f32,
            ((r >> 8) % (ht as u32 / depth)) as f32,
        );
        let bright = (r >> 20).is_multiple_of(3);
        if dusk && !bright {
            continue;
        }
        c.px(
            x + sx,
            y + sy,
            if bright {
                palette().parchment
            } else {
                palette().muted
            },
        );
    }
    // A crescent moon in the upper right pane.
    let (mx, my) = (x + w - 11.0, y + 8.0);
    for (dy, span) in [(0.0, 2.0), (1.0, 4.0), (2.0, 4.0), (3.0, 4.0), (4.0, 2.0)] {
        c.rect(
            mx + (4.0 - span) / 2.0,
            my + dy,
            span,
            1.0,
            palette().parchment,
        );
    }
    for (dy, span) in [(1.0, 2.0), (2.0, 2.0), (3.0, 2.0)] {
        c.rect(
            mx + 3.0,
            my + dy,
            span,
            1.0,
            lerp(glass_top, glass_low, 0.2),
        );
    }
}

/// The window's frame, glazing bars and sill, and the curtains.
fn frame_and_curtains(c: &Canvas, x: f32, y: f32, w: f32, ht: f32) {
    // Frame, glazing bars and sill.
    let frame = palette().wood_dark;
    outline(c, x - 2.0, y - 2.0, w + 4.0, ht + 4.0, frame);
    outline(c, x - 3.0, y - 3.0, w + 6.0, ht + 6.0, palette().outline);
    c.rect(x + w / 2.0 - 1.0, y, 2.0, ht, frame);
    c.rect(x, y + ht * 0.45, w, 2.0, frame);
    c.rect(x - 5.0, y + ht + 1.0, w + 10.0, 3.0, palette().wood);
    c.rect(x - 5.0, y + ht + 4.0, w + 10.0, 1.0, palette().outline);
    // Curtains, tied back, with a pelmet across the top.
    for cx in [x - 9.0, x + w + 2.0] {
        c.rect(cx, y - 4.0, 7.0, ht + 2.0, palette().leather);
        for f in [2.0, 5.0] {
            c.rect(
                cx + f,
                y - 4.0,
                1.0,
                ht + 2.0,
                lerp(palette().leather, palette().outline, 0.4),
            );
        }
        c.rect(cx, y + ht * 0.6, 7.0, 2.0, palette().gold);
    }
    c.rect(x - 10.0, y - 7.0, w + 20.0, 4.0, palette().leather);
    c.rect(x - 10.0, y - 4.0, w + 20.0, 1.0, palette().gold);
}

/// The Calder flag (teal with a gold band) hanging from a brass-topped pole.
fn flag(c: &Canvas, x: f32, top: f32, floor: f32) {
    c.rect(x, top, 2.0, floor - top, palette().wood_dark);
    c.rect(x, top, 1.0, floor - top, palette().wood);
    c.rect(x - 1.0, top - 3.0, 4.0, 3.0, palette().gold);
    c.px(x, top - 4.0, palette().gold);
    // The cloth hangs in folds from a crossbar.
    let (fx, fw, fh) = (x + 2.0, 18.0, 34.0);
    c.rect(fx, top + 1.0, fw + 1.0, 1.0, BRASS);
    for col in 0..fw as u32 {
        let fold = col % 6;
        let shaded = fold >= 4;
        let len = fh + if fold == 2 { 1.0 } else { 0.0 } - (col as f32 * 0.15);
        for row in 0..len as u32 {
            let band = (14..19).contains(&row);
            let color = match (band, shaded) {
                (true, false) => palette().gold,
                (true, true) => BRASS,
                (false, false) => TEAL,
                (false, true) => TEAL_DARK,
            };
            c.px(fx + col as f32, top + 2.0 + row as f32, color);
        }
    }
    // A tassel.
    c.rect(fx + fw, top + 2.0, 1.0, 10.0, palette().gold);
    c.rect(fx + fw - 1.0, top + 12.0, 3.0, 3.0, palette().gold);
}

/// The desk: a lit edge over the dark front, with drawers.
fn desk_top(c: &Canvas, w: f32, desk: f32, ht: f32) {
    c.rect(0.0, desk, w, ht - desk, palette().wood_dark);
    c.rect(0.0, desk, w, 4.0, palette().wood);
    c.rect(
        0.0,
        desk,
        w,
        1.0,
        lerp(palette().wood, palette().parchment, 0.3),
    );
    c.rect(0.0, desk + 4.0, w, 1.0, palette().outline);
    // A green leather writing pad across the middle.
    c.rect(w * 0.25, desk + 1.0, w * 0.5, 2.0, LAMP_GREEN);
    let mut x = 6.0;
    while x + 40.0 < w {
        outline(c, x, desk + 8.0, 40.0, 10.0, palette().outline);
        c.rect(x + 18.0, desk + 12.0, 4.0, 2.0, palette().gold);
        x += 48.0;
    }
}

/// A banker's lamp: brass stand, green shade and a pool of warm light.
fn lamp(c: &Canvas, x: f32, desk: f32) {
    c.rect(x, desk - 2.0, 14.0, 2.0, BRASS);
    c.rect(x + 6.0, desk - 14.0, 2.0, 12.0, BRASS);
    c.rect(x, desk - 19.0, 16.0, 5.0, LAMP_GREEN);
    c.rect(
        x,
        desk - 19.0,
        16.0,
        1.0,
        lerp(LAMP_GREEN, palette().parchment, 0.4),
    );
    c.rect(x + 1.0, desk - 14.0, 14.0, 1.0, palette().gold);
}

/// The desk telephone: handset resting on its cradle, and a dial.
fn phone(c: &Canvas, x: f32, desk: f32) {
    let body = palette().leather;
    let dark = lerp(palette().leather, palette().outline, 0.5);
    c.rect(x, desk - 6.0, 16.0, 6.0, body);
    c.rect(x + 1.0, desk - 7.0, 14.0, 1.0, body);
    c.rect(x, desk - 1.0, 16.0, 1.0, dark);
    c.rect(x + 6.0, desk - 5.0, 4.0, 3.0, palette().parchment);
    c.px(x + 7.0, desk - 4.0, dark);
    // Handset.
    c.rect(x - 1.0, desk - 10.0, 18.0, 2.0, dark);
    c.rect(x - 2.0, desk - 11.0, 4.0, 3.0, dark);
    c.rect(x + 14.0, desk - 11.0, 4.0, 3.0, dark);
    // Cord.
    for i in 0..5 {
        c.px(x + 17.0 + i as f32, desk - 3.0 + (i % 2) as f32, dark);
    }
}

/// Most folders drawn in the in-tray; more than this still shows this many.
const MAX_FOLDERS: usize = 3;

/// A wire in-tray stacked with papers awaiting your signature, with one
/// buff folder tied in red tape on top for each put-off dilemma. Returns
/// the art-pixel y of the top of the pile.
fn in_tray(c: &Canvas, x: f32, desk: f32, waiting: usize) -> f32 {
    for i in 0..4 {
        let y = desk - 3.0 - i as f32 * 2.0;
        let off = (i % 2) as f32;
        c.rect(
            x + 2.0 + off,
            y,
            26.0,
            2.0,
            if i % 2 == 0 { PAPER } else { PAPER_SHADE },
        );
    }
    c.rect(x + 5.0, desk - 11.0, 18.0, 1.0, palette().ember);
    outline(c, x, desk - 8.0, 32.0, 8.0, BRASS);
    c.rect(
        x + 1.0,
        desk - 1.0,
        30.0,
        1.0,
        lerp(BRASS, palette().outline, 0.4),
    );
    let mut top = desk - 11.0;
    for i in 0..waiting.min(MAX_FOLDERS) {
        // Each folder sits a little higher and askew from the one below.
        let y = desk - 14.0 - i as f32 * 3.0;
        let off = if i % 2 == 0 { 0.0 } else { 2.0 };
        c.rect(x + 3.0 + off, y, 24.0, 3.0, FOLDER);
        c.rect(x + 3.0 + off, y + 2.0, 24.0, 1.0, FOLDER_SHADE);
        c.rect(x + 4.0 + off, y - 1.0, 7.0, 1.0, FOLDER);
        c.rect(x + 14.0 + off, y, 2.0, 3.0, palette().ember);
        top = y - 1.0;
    }
    top
}

/// A one-pixel rectangle outline.
fn outline(c: &Canvas, x: f32, y: f32, w: f32, ht: f32, color: Color32) {
    c.rect(x, y, w, 1.0, color);
    c.rect(x, y + ht - 1.0, w, 1.0, color);
    c.rect(x, y, 1.0, ht, color);
    c.rect(x + w - 1.0, y, 1.0, ht, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_a_whole_number_of_physical_pixels() {
        for (ht, ppp) in [(755.0, 1.0), (1035.0, 1.0), (755.0, 1.5), (1035.0, 2.0)] {
            let s = scale(ht, ppp);
            let phys = s * ppp;
            assert_eq!(phys, phys.round(), "{ht} at {ppp}");
            assert!(ht / s >= ROWS, "{ht} at {ppp} shows fewer than {ROWS} rows");
        }
    }
}

#[cfg(test)]
mod still_tests {
    use super::*;

    #[test]
    fn parses_season_and_light() {
        let s = Still::parse("winter,night").unwrap();
        assert_eq!(s.season, outside::Season::Winter);
        assert_eq!(s.light, Light::Night);
        assert_eq!(Still::parse("dusk").unwrap().light, Light::Dusk);
        assert!(Still::parse("monsoon").is_none());
    }
}
