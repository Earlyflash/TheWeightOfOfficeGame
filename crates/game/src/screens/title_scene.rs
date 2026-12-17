//! The animated pixel-art backdrop behind the title screen: the Calder
//! parliament at dusk, with a striped setting sun, twinkling stars, drifting
//! clouds, birds and the odd plane, two skylines that stand still (they only
//! shift a little with the pointer), a waving flag, a reflecting pool, people
//! crossing the plaza and cars driving past the steps.
//!
//! Everything is drawn procedurally on a small virtual canvas and scaled up
//! by a whole number so the pixels stay square and crisp. It is a pure
//! function of time and pointer position, so screenshots with a fixed time
//! are byte-stable.

use crate::assets;
use crate::style::{Palette, art, mix, veil};
use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2, vec2};

/// Virtual canvas size in art pixels (16:9).
pub(crate) const W: f32 = 320.0;
pub(crate) const H: f32 = 180.0;
/// Where the plaza meets the sky.
const GROUND: f32 = 132.0;

pub(crate) const GOLD: Color32 = Palette::STANDARD.gold;
pub(crate) const EMBER: Color32 = Palette::STANDARD.ember;
pub(crate) const NIGHT: Color32 = Palette::STANDARD.night;
pub(crate) const PLUM: Color32 = Palette::STANDARD.plum;
pub(crate) const PARCHMENT: Color32 = Palette::STANDARD.parchment;

const SKY: [Color32; 10] = art::TITLE_SKY;
/// Top edge of each sky band; the last band ends at the horizon.
const SKY_BANDS: [f32; 10] = [0.0, 22.0, 40.0, 56.0, 70.0, 82.0, 93.0, 103.0, 112.0, 121.0];

/// A cheap deterministic integer hash (no `rand` needed for scenery).
pub(super) fn h(a: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE3D);
    x ^ (x >> 16)
}

pub(super) fn h2(a: u32, b: u32) -> u32 {
    h(a ^ h(b).rotate_left(7))
}

/// Maps art pixels to screen points.
pub(super) struct Canvas<'a> {
    pub(super) painter: &'a Painter,
    pub(super) origin: Pos2,
    pub(super) s: f32,
}

impl Canvas<'_> {
    pub(super) fn rect(&self, x: f32, y: f32, w: f32, hgt: f32, c: Color32) {
        let min = self.origin + vec2(x.round(), y.round()) * self.s;
        let size = vec2(w.round(), hgt.round()) * self.s;
        self.painter
            .rect_filled(Rect::from_min_size(min, size), 0.0, c);
    }

    pub(super) fn px(&self, x: f32, y: f32, c: Color32) {
        self.rect(x, y, 1.0, 1.0, c);
    }

    fn glow(&self, x: f32, y: f32, r: f32, c: Color32) {
        let centre = self.origin + vec2(x, y) * self.s;
        self.painter.circle_filled(centre, r * self.s, c);
    }
}

/// Where the scene sits on screen: the whole-number scale (in physical
/// pixels, so it stays crisp at any UI scale) that covers `screen`,
/// centred (edges are cropped rather than letterboxed). Returns the origin
/// and the size of one art pixel in points.
pub(crate) fn layout(screen: Rect, ppp: f32) -> (Pos2, f32) {
    let s = assets::cover_scale(screen.size(), vec2(W, H), ppp) / ppp;
    let origin = screen.center() - vec2(W, H) * s * 0.5;
    (assets::snap(origin, ppp), s)
}

/// Draws the scene. `t` is seconds; `look` is the pointer offset from the
/// centre in -1..1, used for a gentle parallax.
pub(crate) fn draw(painter: &Painter, screen: Rect, t: f32, look: Vec2) {
    let (origin, s) = layout(screen, painter.pixels_per_point());
    let c = Canvas { painter, origin, s };
    painter.rect_filled(screen, 0.0, NIGHT);
    sky(&c);
    stars(&c, t);
    sun(&c, t);
    clouds(&c, t, look);
    plane(&c, t);
    birds(&c, t);
    // The city stands still; only the pointer nudges it, for depth.
    skyline(&c, look.x * 4.0, 11, 10.0..30.0, SKY[3], false, t);
    skyline(&c, look.x * 9.0, 23, 18.0..44.0, SKY[1], true, t);
    parliament(&c, t);
    plaza(&c, t, look);
    traffic(&c, t);
}

/// Small flocks of birds flapping across the dusk sky, in silhouette. Each
/// flock is on screen for part of its loop, so the sky is sometimes empty.
fn birds(c: &Canvas, t: f32) {
    for flock in 0..3u32 {
        let speed = 9.0 + (h2(flock, 30) % 6) as f32;
        let span = W + 240.0;
        let dir = if flock % 2 == 0 { 1.0 } else { -1.0 };
        let base = (h2(flock, 31) % span as u32) as f32;
        let lead = (base + dir * t * speed).rem_euclid(span) - 40.0;
        let y0 = 34.0 + (h2(flock, 32) % 40) as f32;
        for b in 0..(3 + h2(flock, 33) % 3) {
            // A loose V: each bird trails the leader, alternately above and below.
            let back = b as f32 * 5.0 + (h2(flock * 8 + b, 34) % 3) as f32;
            let side = if b % 2 == 0 { 1.0 } else { -1.0 };
            let x = lead - dir * back;
            let y = y0 + side * (b as f32 * 1.5).round() + (h2(flock * 8 + b, 35) % 2) as f32;
            let up = ((t * 5.0) as u32 + b).is_multiple_of(2);
            let ink = art::CROWD;
            c.px(x, y, ink);
            c.px(x - 1.0, y - if up { 1.0 } else { 0.0 }, ink);
            c.px(x + 1.0, y - if up { 1.0 } else { 0.0 }, ink);
        }
    }
}

/// Now and then a plane crosses high up, its red light blinking.
fn plane(c: &Canvas, t: f32) {
    let span = W * 3.0;
    let x = (t * 14.0 + 120.0).rem_euclid(span) - 20.0;
    if x > W + 4.0 {
        return; // between crossings
    }
    let y = 8.0;
    c.rect(x, y, 4.0, 1.0, art::STAR);
    c.px(x + 1.0, y - 1.0, art::STAR);
    if ((t * 2.0) as u32).is_multiple_of(2) {
        c.px(x + 4.0, y, art::SUN_LOW);
    }
}

/// Cars driving both ways along the street past parliament's steps, lights
/// on for the evening.
fn traffic(c: &Canvas, t: f32) {
    for i in 0..4u32 {
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        let speed = 20.0 + (h2(i, 40) % 12) as f32;
        let span = W + 120.0;
        let base = (h2(i, 41) % span as u32) as f32;
        let x = (base + dir * t * speed).rem_euclid(span) - 20.0;
        // Rightward traffic in the far lane, leftward in the near one.
        let y = if dir > 0.0 { 134.0 } else { 136.0 };
        let body = art::STONE_DEEP;
        c.rect(x, y, 8.0, 2.0, body);
        c.rect(x + 2.0, y - 1.0, 4.0, 1.0, body);
        let (front, back) = if dir > 0.0 {
            (x + 7.0, x)
        } else {
            (x, x + 7.0)
        };
        c.px(front, y + 1.0, art::LAMP_LIGHT);
        c.px(back, y + 1.0, art::SUN_LOW);
    }
}

fn sky(c: &Canvas) {
    for (i, &top) in SKY_BANDS.iter().enumerate() {
        let bottom = SKY_BANDS.get(i + 1).copied().unwrap_or(GROUND);
        c.rect(0.0, top, W, bottom - top, SKY[i]);
        // A checkerboard dither row softens each band edge.
        if let Some(&next) = SKY.get(i + 1) {
            let y = bottom - 1.0;
            for x in (0..W as i32).step_by(2) {
                c.px(x as f32 + (y as i32 % 2) as f32, y, next);
            }
        }
    }
}

fn stars(c: &Canvas, t: f32) {
    for i in 0..70u32 {
        let x = (h2(i, 1) % W as u32) as f32;
        let y = (h2(i, 2) % 76) as f32;
        let phase = (h2(i, 3) % 100) as f32 / 100.0;
        let tick = (t * 1.3 + phase * 7.0) as u32;
        if h2(i, tick).is_multiple_of(6) {
            continue; // blinked off this beat
        }
        let bright = h2(i, 4).is_multiple_of(9);
        let col = if bright { PARCHMENT } else { art::STAR };
        c.px(x, y, col);
        if bright && h2(i, tick + 1).is_multiple_of(3) {
            // A little four-point sparkle.
            let dim = veil(PARCHMENT, 110);
            c.px(x - 1.0, y, dim);
            c.px(x + 1.0, y, dim);
            c.px(x, y - 1.0, dim);
            c.px(x, y + 1.0, dim);
        }
    }
}

/// A big setting sun behind the dome, its lower half cut by bands that
/// slowly scroll down.
fn sun(c: &Canvas, t: f32) {
    let (cx, cy, r) = (160.0, 104.0, 40.0);
    c.glow(cx, cy, r + 14.0, veil(art::SUN_HAZE, 14));
    c.glow(cx, cy, r + 6.0, veil(art::SUN_HAZE, 22));
    let scroll = (t * 3.0) % 8.0;
    let mut y = cy - r;
    while y < GROUND {
        let dy = y - cy + 0.5;
        let half = (r * r - dy * dy).max(0.0).sqrt().round();
        let below = y - cy;
        let gap = if below > 0.0 {
            ((below + scroll) % 8.0) < 1.0 + below / 12.0
        } else {
            false
        };
        if half > 0.0 && !gap {
            let k = ((y - (cy - r)) / (2.0 * r)).clamp(0.0, 1.0);
            let col = lerp(art::SUN_TOP, art::SUN_LOW, k);
            c.rect(cx - half, y, half * 2.0, 1.0, col);
        }
        y += 1.0;
    }
}

fn clouds(c: &Canvas, t: f32, look: Vec2) {
    for i in 0..5u32 {
        let span = W + 120.0;
        let speed = 2.0 + (h2(i, 9) % 5) as f32;
        let x = ((h2(i, 7) % span as u32) as f32 + t * speed + look.x * 3.0) % span - 60.0;
        let y = 20.0 + (h2(i, 8) % 60) as f32;
        let w = 30.0 + (h2(i, 10) % 40) as f32;
        let body = veil(art::CLOUD, 120);
        let lit = veil(art::CLOUD_LIT, 150);
        c.rect(x + w * 0.25, y - 2.0, w * 0.4, 2.0, body);
        c.rect(x, y, w, 2.0, body);
        c.rect(x + w * 0.1, y + 2.0, w * 0.85, 1.0, lit);
    }
}

/// A wrapping row of building silhouettes, shifted left by `offset` px.
fn skyline(
    c: &Canvas,
    offset: f32,
    seed: u32,
    heights: std::ops::Range<f32>,
    col: Color32,
    windows: bool,
    t: f32,
) {
    const PERIOD: f32 = 640.0;
    let off = offset.rem_euclid(PERIOD);
    let mut x = 0.0;
    let mut i = 0u32;
    while x < PERIOD {
        let w = 8.0 + (h2(seed, i) % 16) as f32;
        let ht = heights.start + (h2(seed + 1, i) % (heights.end - heights.start) as u32) as f32;
        for wrap in [0.0, PERIOD] {
            let sx = x - off + wrap;
            if sx + w < 0.0 || sx > W {
                continue;
            }
            let top = GROUND - ht;
            c.rect(sx, top, w, ht, col);
            // Rooftop details: an antenna or a stepped crown.
            match h2(seed + 2, i) % 4 {
                0 => c.rect(sx + w * 0.5, top - 4.0, 1.0, 4.0, col),
                1 => c.rect(sx + 2.0, top - 2.0, w - 4.0, 2.0, col),
                _ => {}
            }
            if windows {
                let flick = (t / 2.5) as u32;
                let mut wy = top + 3.0;
                while wy < GROUND - 4.0 {
                    let mut wx = sx + 2.0;
                    while wx < sx + w - 2.0 {
                        let key = h2(h2(seed, i), (wx - sx) as u32 * 64 + wy as u32);
                        if key.is_multiple_of(5) && !h2(key, flick + key % 7).is_multiple_of(9) {
                            c.px(wx, wy, art::WINDOW_LIT);
                        }
                        wx += 3.0;
                    }
                    wy += 4.0;
                }
            }
        }
        x += w + (h2(seed + 3, i) % 3) as f32;
        i += 1;
    }
}

fn parliament(c: &Canvas, t: f32) {
    let stone = art::STONE;
    let lit = art::STONE_LIT;
    let shade = art::STONE_SHADE;
    let deep = art::STONE_DEEP;
    let dome = art::DOME;
    let dome_lit = art::DOME_LIT;
    let warm = art::WINDOW_LIT;
    let cx = 160.0;

    // Wings with rows of lit windows.
    for side in [-1.0f32, 1.0] {
        let x0 = if side < 0.0 { cx - 96.0 } else { cx + 56.0 };
        c.rect(x0, 108.0, 40.0, 20.0, stone);
        c.rect(x0, 106.0, 40.0, 2.0, lit);
        c.rect(x0, 126.0, 40.0, 2.0, shade);
        for row in 0..2 {
            for col in 0..6 {
                let wx = x0 + 3.0 + col as f32 * 6.0;
                let wy = 111.0 + row as f32 * 7.0;
                let on = !h2(col + row * 8 + side as u32, (t / 4.0) as u32).is_multiple_of(4);
                c.rect(wx, wy, 3.0, 4.0, if on { warm } else { deep });
            }
        }
    }

    // Portico: podium, columns, entablature and pediment.
    c.rect(cx - 56.0, 100.0, 112.0, 28.0, deep);
    for i in 0..13 {
        let x = cx - 54.0 + i as f32 * 8.6;
        c.rect(x, 101.0, 4.0, 27.0, stone);
        c.rect(x, 101.0, 1.0, 27.0, lit);
        c.rect(x + 3.0, 101.0, 1.0, 27.0, shade);
    }
    // Lit doorway, breathing slightly.
    let breath = 0.75 + 0.25 * (t * 1.7).sin();
    c.glow(cx, 120.0, 10.0, veil(art::DOOR_GLOW, (40.0 * breath) as u8));
    c.rect(cx - 4.0, 112.0, 8.0, 16.0, warm);
    // Attic behind the pediment: the drum stands on it, so no sky shows
    // between the dome and the sloping roof.
    c.rect(cx - 26.0, 82.0, 52.0, 13.0, shade);
    c.rect(cx - 26.0, 82.0, 52.0, 1.0, stone);
    c.rect(cx - 60.0, 95.0, 120.0, 5.0, lit);
    c.rect(cx - 60.0, 99.0, 120.0, 1.0, shade);
    for row in 0..12 {
        let half = 58.0 - row as f32 * 4.8;
        let y = 94.0 - row as f32;
        c.rect(
            cx - half,
            y,
            half * 2.0,
            1.0,
            if row == 0 { shade } else { stone },
        );
    }

    // Drum and dome.
    c.rect(cx - 22.0, 70.0, 44.0, 13.0, stone);
    for i in 0..7 {
        c.rect(cx - 19.0 + i as f32 * 6.0, 72.0, 2.0, 10.0, lit);
    }
    c.rect(cx - 24.0, 69.0, 48.0, 2.0, lit);
    let r = 22.0;
    for row in 0..r as i32 {
        let dy = r - row as f32 - 0.5;
        let half = (r * r - dy * dy).sqrt().round();
        let y = 69.0 - r + row as f32;
        c.rect(cx - half, y, half * 2.0, 1.0, dome);
        // Highlight on the sun-facing side.
        c.rect(cx - half * 0.55, y, (half * 0.3).max(1.0), 1.0, dome_lit);
    }
    for rib in [-12.0, 0.0, 12.0] {
        c.rect(cx + rib, 52.0, 1.0, 17.0, art::DOME_RIB);
    }
    // Lantern and flagpole.
    c.rect(cx - 3.0, 41.0, 6.0, 7.0, lit);
    c.rect(cx - 2.0, 43.0, 4.0, 3.0, warm);
    c.rect(cx - 4.0, 40.0, 8.0, 1.0, shade);

    // Steps.
    for (i, w) in [124.0, 132.0, 140.0].iter().enumerate() {
        let y = 128.0 + i as f32 * 1.4;
        c.rect(
            cx - w / 2.0,
            y,
            *w,
            2.0,
            if i % 2 == 0 { lit } else { stone },
        );
    }
}

/// Calder's flag: teal, gold and teal, rippling in the wind.
fn flag(c: &Canvas, x0: f32, y0: f32, t: f32) {
    let teal = art::TEAL;
    let teal_dark = art::TEAL_DARK;
    let gold_dark = art::BRASS;
    let (fw, fh) = (22, 13);
    for col in 0..fw {
        let k = col as f32 / fw as f32;
        let phase = t * 4.0 - col as f32 * 0.45;
        let dy = (phase.sin() * 2.0 * k).round();
        let shaded = phase.cos() < -0.3;
        for row in 0..fh {
            let gold_band = (5..8).contains(&row);
            let col32 = match (gold_band, shaded) {
                (true, false) => GOLD,
                (true, true) => gold_dark,
                (false, false) => teal,
                (false, true) => teal_dark,
            };
            c.px(x0 + col as f32, y0 + row as f32 + dy, col32);
        }
    }
}

fn plaza(c: &Canvas, t: f32, look: Vec2) {
    c.rect(0.0, GROUND, W, H - GROUND, art::PLAZA);
    for (i, y) in [136.0, 141.0, 148.0, 157.0, 168.0].iter().enumerate() {
        let col = if i % 2 == 0 {
            art::PLAZA_SEAM
        } else {
            art::PLAZA_SEAM_DARK
        };
        c.rect(0.0, *y, W, 1.0, col);
    }

    // Reflecting pool with the sun shimmering on it.
    let (px0, pw, py, ph) = (96.0, 128.0, 140.0, 12.0);
    c.rect(px0, py, pw, ph, art::POOL);
    c.rect(px0, py, pw, 1.0, art::POOL_RIM);
    for row in 0..ph as i32 / 2 {
        let y = py + 2.0 + row as f32 * 2.0;
        let wob = ((t * 2.0 + row as f32 * 1.3).sin() * 3.0).round();
        let half = 18.0 - row as f32 * 2.5;
        c.rect(
            160.0 - half + wob,
            y,
            half * 2.0,
            1.0,
            lerp(GOLD, EMBER, row as f32 / 6.0),
        );
    }

    // Flags flying either side of the pool.
    for (i, x) in [92.0f32, 226.0].iter().enumerate() {
        c.rect(*x, 74.0, 1.0, 70.0, PARCHMENT);
        c.rect(x - 1.0, 73.0, 3.0, 1.0, GOLD);
        c.rect(x - 1.0, 143.0, 3.0, 2.0, art::IRON);
        flag(c, x + 1.0, 75.0, t + i as f32 * 0.7);
    }

    // Lamp posts with pulsing halos.
    for (i, x) in [36.0, 76.0, 244.0, 284.0].iter().enumerate() {
        let x = x + look.x * 2.0;
        let pulse = 0.8 + 0.2 * (t * 2.2 + i as f32).sin();
        c.glow(x + 1.0, 140.0, 9.0 * pulse, veil(art::LAMP_HALO, 22));
        c.glow(x + 1.0, 140.0, 4.0 * pulse, veil(art::LAMP_HALO, 40));
        c.rect(x, 141.0, 2.0, 18.0, art::IRON);
        c.rect(x - 1.0, 138.0, 4.0, 3.0, art::LAMP_LIGHT);
    }

    // Citizens crossing the square.
    for i in 0..7u32 {
        let dir = if h2(i, 20).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let speed = 6.0 + (h2(i, 21) % 8) as f32;
        let span = W + 20.0;
        let base = (h2(i, 22) % span as u32) as f32;
        let x = (base + dir * t * speed).rem_euclid(span) - 10.0;
        let y = 156.0 + (h2(i, 23) % 14) as f32;
        let ink = art::CROWD;
        c.rect(x, y - 6.0, 2.0, 2.0, ink);
        c.rect(x, y - 4.0, 2.0, 3.0, ink);
        let step = ((t * speed * 0.6) as u32).is_multiple_of(2);
        c.px(if step { x } else { x - 1.0 }, y - 1.0, ink);
        c.px(if step { x + 1.0 } else { x + 2.0 }, y - 1.0, ink);
    }
}

pub(super) fn lerp(a: Color32, b: Color32, k: f32) -> Color32 {
    mix(a, b, k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_covers_the_window_at_a_whole_number_scale() {
        for (w, ht) in [
            (1320.0, 820.0),
            (1000.0, 640.0),
            (1920.0, 1080.0),
            (1280.0, 800.0),
        ] {
            for ppp in [1.0, 1.5, 2.0] {
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, ht) / ppp);
                let (origin, s) = layout(screen, ppp);
                assert_eq!((s * ppp).fract(), 0.0, "{w}x{ht} @ {ppp}");
                let scene = Rect::from_min_size(origin, vec2(W, H) * s);
                assert!(scene.contains_rect(screen.shrink(1.0)), "{w}x{ht} @ {ppp}");
            }
        }
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(h2(3, 4), h2(3, 4));
        assert_ne!(h2(3, 4), h2(4, 3));
    }
}
