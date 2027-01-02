//! The hearing room (#727): the chair of the inquiry behind a long bench,
//! two clerks, a jug of water and the backs of the gallery's heads. Drawn in
//! art pixels like the office and the calendar, across whatever width the
//! card has.

use super::calendar::Art;
use super::red_box::crest;
use crate::assets;
use crate::style::art::{BRASS, GLASS_COOL, GLASS_SHINE, PAPER, PAPER_SHADE, TEAL, TEAL_DARK};
use crate::style::{mix, palette};
use eframe::egui::{self, Color32, Rect, Sense, vec2};

/// The scene's height in art pixels.
const H: f32 = 48.0;
/// Where the bench top is.
const BENCH: f32 = 30.0;
/// Half the bench's width.
const HALF: f32 = 76.0;

/// What the chair is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    /// Looking at you, waiting for an answer.
    Asking,
    /// Writing down what you said.
    Writing,
    /// Looking past you, at the clock.
    Doubting,
    /// Eyebrows up.
    Surprised,
    /// Holding up the sheet that proves you wrong.
    Proving,
}

/// The room, at the largest whole-number scale at most `tall` points high.
pub(super) fn hearing_room(ui: &mut egui::Ui, mood: Mood, tall: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let s = assets::whole_scale(H, tall, ppp) / ppp;
    let size = vec2(ui.available_width(), H * s);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let rect = Rect::from_min_size(assets::snap(rect.min, ppp), size);
    let p = ui.painter_at(rect);
    let w = (size.x / s).ceil();
    let c = Art {
        p: &p,
        o: rect.min,
        s,
    };
    let mid = (w / 2.0).round();
    wall(&c, w, mid);
    for (side, hair, robe) in [(-1.0, 1, 4), (1.0, 0, 0)] {
        let x = mid + side * 46.0;
        person(
            &c,
            x,
            palette().skin[if side < 0.0 { 1 } else { 3 }],
            palette().hair[hair],
            palette().clothes[robe],
            Mood::Writing,
        );
    }
    high_chair(&c, mid);
    let pal = palette();
    person(&c, mid, pal.skin[2], pal.hair[4], pal.outline, mood);
    // Gold-rimmed glasses, so the chair is known at a glance.
    let eyes = if mood == Mood::Writing { 19.0 } else { 17.0 };
    c.rect(mid - 4.0, eyes + 1.0, 3.0, 1.0, pal.gold);
    c.rect(mid + 1.0, eyes + 1.0, 3.0, 1.0, pal.gold);
    bench(&c, w, mid);
    on_the_bench(&c, mid, mood);
    gallery(&c, w, mid);
}

/// Panelling, a clock, and the flag either side of the bench.
fn wall(c: &Art, w: f32, mid: f32) {
    let pal = palette();
    c.rect(0.0, 0.0, w, H, pal.wall);
    c.rect(0.0, 0.0, w, 2.0, pal.wood_dark);
    let mut x = mid % 22.0;
    while x < w {
        c.rect(x, 2.0, 1.0, H - 2.0, pal.wall_dark);
        x += 22.0;
    }
    c.rect(0.0, 24.0, w, 1.0, pal.wall_dark);
    // The clock.
    let x = mid + 22.0;
    c.rect(x, 5.0, 10.0, 10.0, BRASS);
    c.rect(x + 1.0, 6.0, 8.0, 8.0, pal.parchment);
    c.rect(x + 4.0, 7.0, 1.0, 4.0, pal.ink);
    c.rect(x + 4.0, 10.0, 3.0, 1.0, pal.ink);
    for side in [-1.0, 1.0] {
        let x = mid + side * 94.0;
        c.rect(x, 4.0, 1.0, H - 4.0, BRASS);
        c.rect(x - 1.0, 3.0, 3.0, 2.0, pal.gold);
        c.rect(x + 1.0, 6.0, 13.0, 18.0, TEAL);
        c.rect(x + 5.0, 6.0, 2.0, 20.0, TEAL_DARK);
        c.rect(x + 11.0, 6.0, 2.0, 17.0, TEAL_DARK);
        c.rect(x + 1.0, 13.0, 13.0, 3.0, pal.gold);
    }
}

/// The tall leather chair behind the chair of the inquiry.
fn high_chair(c: &Art, x: f32) {
    let pal = palette();
    c.rect(x - 12.0, 5.0, 24.0, BENCH - 5.0, pal.wood_dark);
    c.rect(x - 11.0, 6.0, 22.0, BENCH - 6.0, pal.leather);
    for side in [-12.0, 10.0] {
        c.rect(x + side, 3.0, 2.0, 2.0, pal.gold);
    }
}

/// Head and shoulders above the bench.
fn person(c: &Art, x: f32, skin: Color32, hair: Color32, robe: Color32, mood: Mood) {
    let pal = palette();
    let shade = mix(skin, pal.outline, 0.25);
    // Writing, the head is bent over the page.
    let y = if mood == Mood::Writing { 13.0 } else { 11.0 };
    c.rect(x - 10.0, 24.0, 20.0, BENCH - 24.0, robe);
    c.rect(x - 8.0, 23.0, 16.0, 1.0, robe);
    c.rect(x - 2.0, 22.0, 4.0, 4.0, pal.parchment);
    c.rect(x - 5.0, y, 10.0, 11.0, skin);
    c.rect(x - 4.0, y + 11.0, 8.0, 1.0, shade);
    c.rect(x - 6.0, y - 1.0, 12.0, 4.0, hair);
    c.rect(x - 6.0, y + 2.0, 1.0, 6.0, hair);
    c.rect(x + 5.0, y + 2.0, 1.0, 6.0, hair);
    let look = if mood == Mood::Doubting { 1.0 } else { 0.0 };
    c.rect(x - 3.0 + look, y + 6.0, 1.0, 1.0, pal.outline);
    c.rect(x + 2.0 + look, y + 6.0, 1.0, 1.0, pal.outline);
    if mood == Mood::Surprised {
        c.rect(x - 4.0, y + 4.0, 3.0, 1.0, pal.outline);
        c.rect(x + 1.0, y + 4.0, 3.0, 1.0, pal.outline);
        c.rect(x - 1.0, y + 8.0, 2.0, 2.0, shade);
    } else {
        c.rect(x - 2.0, y + 9.0, 4.0, 1.0, shade);
    }
}

/// The long bench, with Calder's crest on its front.
fn bench(c: &Art, w: f32, mid: f32) {
    let pal = palette();
    let (left, wide) = ((mid - HALF).max(0.0), (2.0 * HALF).min(w));
    c.rect(left, BENCH, wide, H - BENCH, pal.wood_dark);
    c.rect(
        left + 2.0,
        BENCH + 3.0,
        wide - 4.0,
        H - BENCH - 3.0,
        pal.wood,
    );
    for side in [-1.0, 1.0] {
        for n in [18.0, 46.0] {
            let x = mid + side * n - if side < 0.0 { 24.0 } else { 0.0 };
            c.rect(x, BENCH + 6.0, 24.0, 9.0, pal.wood_dark);
            c.rect(x + 1.0, BENCH + 7.0, 22.0, 7.0, pal.wood);
        }
    }
    c.rect(
        left - 2.0,
        BENCH,
        wide + 4.0,
        2.0,
        mix(pal.wood, pal.gold, 0.3),
    );
    crest(c, mid - 6.0, BENCH + 6.0);
}

/// The files, the water, and whatever is in the chair's hands.
fn on_the_bench(c: &Art, mid: f32, mood: Mood) {
    let pal = palette();
    for n in 0..4 {
        let off = (n % 2) as f32;
        let y = BENCH - 2.0 - 2.0 * n as f32;
        let sheet = if n % 2 == 0 { PAPER } else { PAPER_SHADE };
        c.rect(mid - 32.0 + off, y, 14.0, 2.0, sheet);
    }
    // The jug and a glass.
    c.rect(mid + 20.0, BENCH - 8.0, 6.0, 8.0, GLASS_SHINE);
    c.rect(mid + 21.0, BENCH - 5.0, 4.0, 4.0, GLASS_COOL);
    c.rect(mid + 26.0, BENCH - 6.0, 2.0, 1.0, GLASS_SHINE);
    c.rect(mid + 27.0, BENCH - 6.0, 1.0, 4.0, GLASS_SHINE);
    c.rect(mid + 30.0, BENCH - 4.0, 3.0, 4.0, GLASS_COOL);
    match mood {
        Mood::Writing => {
            c.rect(mid - 5.0, BENCH - 2.0, 9.0, 2.0, PAPER);
            c.rect(mid + 4.0, BENCH - 6.0, 1.0, 5.0, pal.gold);
        }
        Mood::Proving => {
            c.rect(mid + 7.0, BENCH - 13.0, 10.0, 13.0, pal.outline);
            c.rect(mid + 8.0, BENCH - 12.0, 8.0, 11.0, PAPER);
            for y in [10.0, 8.0, 6.0] {
                c.rect(mid + 9.0, BENCH - y, 6.0, 1.0, pal.ink_faded);
            }
            c.rect(mid + 9.0, BENCH - 4.0, 3.0, 1.0, pal.stamp);
            c.rect(mid + 6.0, BENCH - 5.0, 3.0, 3.0, pal.skin[2]);
        }
        _ => {}
    }
}

/// The gallery's heads, from behind, either side of the bench.
fn gallery(c: &Art, w: f32, mid: f32) {
    let pal = palette();
    let mut n = 0;
    let mut x = HALF + 12.0;
    while x < mid + 12.0 {
        for side in [-1.0, 1.0] {
            let at = mid + side * x;
            let y = H - 12.0 + (n % 3) as f32;
            let coat = mix(pal.clothes[n % pal.clothes.len()], pal.outline, 0.5);
            c.rect(at - 8.0, y + 9.0, 16.0, H - y - 9.0, coat);
            c.rect(at - 4.0, y, 8.0, 9.0, pal.hair[(n * 3 + 1) % 5]);
            n += 1;
        }
        x += 19.0;
    }
    c.rect(0.0, H - 1.0, w, 1.0, pal.wood_dark);
}
