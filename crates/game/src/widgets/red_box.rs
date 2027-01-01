//! The red box (#212): each turn opens with the leader's dispatch box on
//! the desk. The key turns, the latch flips, the lid lifts and the papers
//! slide out; then the dilemma folder takes their place.
//!
//! About a second long. A click or any key skips it, and reduced motion
//! and the classic layout leave it out. Presentation only: nothing here
//! touches the simulation.

use super::calendar::Art;
use crate::lang;
use crate::style::palette;
use eframe::egui::{self, Rect, Sense, vec2};

/// The art, in art pixels; scaled up by a whole number to fit the card.
const W: f32 = 160.0;
const H: f32 = 120.0;

/// Points per art pixel at most, so the box sits on the desk rather than
/// filling the window.
const MAX_SCALE: f32 = 4.0;

/// When each part of the show starts and ends, in seconds.
const KEY: (f64, f64) = (0.15, 0.4);
const LATCH: (f64, f64) = (0.4, 0.5);
const LID: (f64, f64) = (0.5, 0.75);
const PAPERS: (f64, f64) = (0.7, 1.05);
/// The show is over and the folder replaces it.
const DONE: f64 = 1.2;

/// How far `t` is through `(start, end)`, 0..1.
fn phase(t: f64, (start, end): (f64, f64)) -> f32 {
    ((t - start) / (end - start)).clamp(0.0, 1.0) as f32
}

/// Where the box has got to at `t` seconds.
#[derive(Debug, PartialEq)]
struct Moment {
    /// Quarter turns of the key: 0 (in the lock) to 2 (unlocked).
    key: u32,
    /// The hasp is up.
    unlatched: bool,
    /// How far open the lid is, 0..1, in pixel steps.
    lid: f32,
    /// How far out the papers are, 0..1.
    papers: f32,
    done: bool,
}

fn moment(t: f64) -> Moment {
    let ease = |x: f32| 1.0 - (1.0 - x) * (1.0 - x);
    Moment {
        key: (phase(t, KEY) * 2.0).round() as u32,
        unlatched: t >= LATCH.1,
        lid: (phase(t, LID) * 4.0).round() / 4.0,
        papers: ease(phase(t, PAPERS)),
        done: t >= DONE,
    }
}

fn fixed_key() -> egui::Id {
    egui::Id::unique("red_box_fixed_time")
}

/// Hold the box at `t` seconds (for screenshots).
pub(crate) fn fix_red_box_time(ctx: &egui::Context, t: f32) {
    crate::memory::sitting(ctx).set(fixed_key(), t);
}

/// Seconds into the show for the paper `paper`, or `None` when it is
/// skipped: screenshots without a fixed time and reduced motion go
/// straight to the folder.
fn show_time(ctx: &egui::Context, paper: egui::Id, still: bool, calm: bool) -> Option<f64> {
    if let Some(t) = crate::memory::sitting(ctx).get::<f32>(fixed_key()) {
        return Some(f64::from(t));
    }
    if still || calm {
        return None;
    }
    let now = ctx.input(|i| i.time);
    let start = crate::memory::game(ctx).get_or(paper, now);
    let t = now - start;
    if t < DONE {
        ctx.request_repaint();
    }
    Some(t)
}

/// Draws the box opening in the dilemma card's place, `width` points wide.
/// `paper` names the dilemma (turn and id) so each opens the box once;
/// the box stands on the desk, whose top edge is at screen y `desk`.
/// `skip` is any key this frame. True once it is over: show the folder.
/// Skipping it takes effect from the next frame, so the key that skipped the
/// box is used up here and can't also act on the paper behind it (#643).
pub(crate) fn red_box(
    ui: &mut egui::Ui,
    paper: egui::Id,
    width: f32,
    desk: f32,
    skip: bool,
    still: bool,
    calm: bool,
) -> bool {
    let Some(t) = show_time(ui.ctx(), paper, still, calm) else {
        return true;
    };
    let now = moment(t);
    if now.done {
        // Over (or skipped): draw nothing, so the folder has the panel to
        // itself. Drawing the box on above it pushed the folder off the
        // bottom of the window behind a scroll bar.
        return true;
    }
    let w = width.min(ui.available_width());
    // Down to the desk, or as much as the panel has.
    let room = (desk - ui.cursor().top()).min(ui.available_height());
    let h = room.max(160.0);
    let (full, click) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let painter = ui.painter_at(full);
    let ppp = painter.pixels_per_point();
    let s = ((full.width() / W).min(full.height() / H) * ppp)
        .floor()
        .clamp(1.0, MAX_SCALE * ppp)
        / ppp;
    // Centred, with the box's foot (art y FOOT) on the bottom edge.
    let at = egui::pos2(full.center().x - W * s * 0.5, full.bottom() - FOOT * s);
    let origin = crate::assets::snap(at, ppp);
    let c = Art {
        p: &painter,
        o: origin,
        s,
    };
    draw(&c, &now);
    if !still {
        c.text(
            W / 2.0,
            BY - LID_UP - 8.0,
            lang::t("red_box.skip"),
            5.0,
            palette().muted,
        );
    }
    if skip || click.clicked() {
        // Skipped: count the show as over so the folder stays.
        let over = ui.ctx().input(|i| i.time) - DONE;
        crate::memory::game(ui.ctx()).set(paper, over);
        ui.ctx().request_repaint();
    }
    false
}

/// The box's front: left edge, top of the body, size.
const BX: f32 = 30.0;
const BY: f32 = 62.0;
const BW: f32 = 100.0;
const BH: f32 = 38.0;
/// The lid's front edge when shut, and how tall it stands when open.
const LID_H: f32 = 12.0;
const LID_UP: f32 = 34.0;
/// The bottom of the box, which stands on the desk.
const FOOT: f32 = BY + BH;

fn draw(c: &Art, now: &Moment) {
    let pal = palette();
    let (x, y) = (BX, BY);
    // Shadow on the desk.
    c.rect(
        x + 3.0,
        y + BH + 1.0,
        BW,
        3.0,
        pal.outline.gamma_multiply(0.5),
    );

    // The open lid stands up behind the box, its red leather lining showing.
    let up = (LID_UP * now.lid).round();
    if up > 0.0 {
        c.rect(x - 1.0, y - up - 1.0, BW + 2.0, up + 2.0, pal.outline);
        c.rect(x, y - up, BW, up, pal.stamp);
        if up > 6.0 {
            c.rect(x + 4.0, y - up + 3.0, BW - 8.0, up - 4.0, pal.leather);
        }
    }

    // The papers rise out of the box between lid and front.
    if now.papers > 0.0 {
        let rise = (52.0 * now.papers).round();
        let clip = Rect::from_min_max(c.at(0.0, 0.0), c.at(W, y + 4.0));
        let paper = Art {
            p: &c.p.with_clip_rect(clip.intersect(c.p.clip_rect())),
            o: c.o,
            s: c.s,
        };
        for (i, colour) in [pal.parchment, pal.newsprint, pal.manila]
            .into_iter()
            .enumerate()
        {
            let i = i as f32;
            let lag = (rise - 6.0 * i).max(0.0);
            let px = x + 12.0 + 4.0 * i;
            let py = y + 2.0 - lag;
            paper.rect(px - 1.0, py - 1.0, BW - 22.0, 60.0, pal.outline);
            paper.rect(px, py, BW - 24.0, 60.0, colour);
            if i < 2.0 {
                for line in 0..5 {
                    let ly = py + 8.0 + 6.0 * line as f32;
                    paper.rect(px + 6.0, ly, BW - 40.0, 1.0, pal.rule);
                }
            }
        }
        // The folder on top: tab, title and a stamp.
        let lag = (rise - 12.0).max(0.0);
        let (fx, fy) = (x + 20.0, y + 2.0 - lag);
        paper.rect(fx, fy - 4.0, 22.0, 5.0, pal.manila_dark);
        let mid = fx + (BW - 24.0) / 2.0;
        paper.text(mid, fy + 9.0, lang::t("red_box.papers"), 6.0, pal.ink);
        paper.rect(mid - 13.0, fy + 16.0, 26.0, 8.0, pal.stamp);
        paper.text(
            mid,
            fy + 20.0,
            lang::t("red_box.urgent"),
            5.0,
            pal.parchment,
        );
    }

    // The body: red leather, a darker plinth, brass corners.
    c.rect(x - 1.0, y - 1.0, BW + 2.0, BH + 2.0, pal.outline);
    c.rect(x, y, BW, BH, pal.stamp);
    c.rect(x, y + BH - 5.0, BW, 5.0, pal.leather);
    c.rect(x, y, BW, 1.0, pal.ember);
    for cx in [x, x + BW - 4.0] {
        c.rect(cx, y + BH - 4.0, 4.0, 4.0, pal.gold);
    }

    // The shut lid's front edge, with its handle on top.
    if up == 0.0 {
        c.rect(x - 1.0, y - LID_H - 1.0, BW + 2.0, LID_H + 1.0, pal.outline);
        c.rect(x, y - LID_H, BW, LID_H, pal.stamp);
        c.rect(x, y - LID_H, BW, 1.0, pal.ember);
        c.rect(x, y - 2.0, BW, 1.0, pal.leather);
        let hx = x + BW / 2.0 - 12.0;
        c.rect(hx, y - LID_H - 5.0, 24.0, 2.0, pal.outline);
        c.rect(hx, y - LID_H - 4.0, 2.0, 4.0, pal.outline);
        c.rect(hx + 22.0, y - LID_H - 4.0, 2.0, 4.0, pal.outline);
    }

    // The Calder crest, in gold on the front.
    crest(c, x + 16.0, y + 10.0);

    // The lock plate, the hasp over it and the key.
    let lx = x + BW / 2.0 - 7.0;
    let ly = y + 6.0;
    c.rect(lx - 1.0, ly - 1.0, 16.0, 16.0, pal.outline);
    c.rect(lx, ly, 14.0, 14.0, pal.gold);
    c.rect(lx + 6.0, ly + 5.0, 2.0, 5.0, pal.outline);
    if now.unlatched {
        // Flipped up against the lid (or gone with it).
        if up == 0.0 {
            c.rect(lx + 2.0, y - LID_H - 1.0, 10.0, 4.0, pal.gold);
        }
    } else {
        c.rect(lx + 2.0, y - 4.0, 10.0, 8.0, pal.outline);
        c.rect(lx + 3.0, y - 3.0, 8.0, 6.0, pal.gold);
    }
    // The key: its bow out to the side, then turning to stand upright.
    let (kx, ky) = (lx + 7.0, ly + 7.0);
    match now.key {
        0 => {
            c.rect(kx, ky - 1.0, 12.0, 2.0, pal.ember);
            c.rect(kx + 10.0, ky - 3.0, 6.0, 6.0, pal.ember);
        }
        1 => {
            for i in 0..4 {
                let i = i as f32;
                c.rect(kx + 2.0 * i, ky - 2.0 * i, 3.0, 3.0, pal.ember);
            }
            c.rect(kx + 8.0, ky - 12.0, 6.0, 6.0, pal.ember);
        }
        _ => {
            c.rect(kx - 1.0, ky - 12.0, 2.0, 12.0, pal.ember);
            c.rect(kx - 3.0, ky - 17.0, 6.0, 6.0, pal.ember);
        }
    }
}

/// A small shield: Calder's crest, a crowned shield quartered in gold.
pub(super) fn crest(c: &Art, x: f32, y: f32) {
    let pal = palette();
    c.rect(x, y, 12.0, 10.0, pal.gold);
    c.rect(x + 2.0, y + 10.0, 8.0, 2.0, pal.gold);
    c.rect(x + 4.0, y + 12.0, 4.0, 2.0, pal.gold);
    c.rect(x + 1.0, y + 1.0, 10.0, 9.0, pal.outline);
    c.rect(x + 2.0, y + 2.0, 8.0, 3.0, pal.ember);
    c.rect(x + 2.0, y + 5.0, 8.0, 5.0, pal.leather);
    c.rect(x + 5.0, y + 2.0, 2.0, 8.0, pal.gold);
    c.rect(x + 2.0, y - 3.0, 2.0, 3.0, pal.gold);
    c.rect(x + 5.0, y - 4.0, 2.0, 4.0, pal.gold);
    c.rect(x + 8.0, y - 3.0, 2.0, 3.0, pal.gold);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_opens_in_order() {
        let shut = moment(0.0);
        assert_eq!(
            shut,
            Moment {
                key: 0,
                unlatched: false,
                lid: 0.0,
                papers: 0.0,
                done: false
            }
        );
        let turned = moment(KEY.1);
        assert_eq!((turned.key, turned.unlatched, turned.lid), (2, false, 0.0));
        let latched = moment(LATCH.1);
        assert!(latched.unlatched && latched.lid == 0.0);
        let open = moment(LID.1);
        assert_eq!(open.lid, 1.0);
        let out = moment(PAPERS.1);
        assert!(out.papers >= 1.0 && !out.done);
        assert!(moment(DONE).done);
    }

    /// Once the show is over the box takes no room, or the folder drawn
    /// after it would be pushed below the window (v0.0.6 tester report).
    #[test]
    fn a_finished_box_takes_no_room() {
        let ctx = egui::Context::default();
        let paper = egui::Id::unique("paper");
        let mut used = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            fix_red_box_time(ui.ctx(), DONE as f32 + 0.5);
            let top = ui.cursor().top();
            assert!(red_box(ui, paper, 400.0, 600.0, false, false, false));
            used = Some(ui.cursor().top() - top);
        });
        out.textures_delta.clear();
        assert_eq!(used, Some(0.0));
    }

    #[test]
    fn about_a_second_long() {
        assert!((0.8..=1.5).contains(&DONE));
    }

    #[test]
    fn a_second_game_opens_its_red_box_again() {
        let ctx = egui::Context::default();
        let paper = egui::Id::unique("the same dilemma on the same turn");
        let at = |time: f64| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut t = None;
            let mut out = ctx.run_ui(input, |ui| t = show_time(ui.ctx(), paper, false, false));
            out.textures_delta.clear();
            t.expect("the box is not skipped")
        };
        assert_eq!(at(100.0), 0.0);
        assert!(moment(at(100.0 + DONE)).done);
        // Same sitting, same paper, another game: the box is shut again.
        crate::memory::new_game(&ctx);
        assert_eq!(at(500.0), 0.0);
        assert!(!moment(at(500.0)).done);
    }
}
