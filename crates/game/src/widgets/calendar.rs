//! The calendar between turns (#104): a pixel-art wall calendar whose
//! pages flip from the month of the last decision to the month of the
//! next, over a strip of the whole term with the election month marked and
//! a countdown to it. Time passing, and the vote getting closer, made
//! visible.
//!
//! The clock counts months (#98): each turn moves it on a seeded random
//! gap, so the pages flip through however many months passed. Months
//! with an announced event (`in_months`) carry a pin on the term strip, and
//! months with a long crisis's paper a flag (#570).
//!
//! It plays for a few seconds and moves on by itself; a click, Enter or
//! Space moves on at once. Reduced motion skips the flipping and shows the
//! new month straight away. Presentation only: nothing here touches the
//! simulation.

use crate::lang;
use crate::style::{palette, pixel_font};
use eframe::egui::{self, Align2, Color32, Painter, Pos2, Rect, Sense, vec2};
use sim::Game;

use sim::calendar::MONTHS;
const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Seconds on the old page before the first flip.
const LEAD: f64 = 0.5;
/// Seconds per page flip.
const FLIP: f64 = 0.4;
/// Seconds on the new page before the game goes on by itself.
const HOLD: f64 = 2.6;

/// The art, in art pixels; scaled up by a whole number to fit the window.
const W: f32 = 250.0;
const H: f32 = 218.0;

#[cfg(test)]
use sim::calendar::date_label;

fn days_in(month: u32) -> u32 {
    DAYS[(month % 12) as usize]
}

/// Day of the week the month starts on, 0 = Monday. Year 1 opens on a
/// Monday; there are no leap years in Calder's calendar here.
fn first_weekday(month: u32) -> u32 {
    let before: u32 = (month / 12) * 365 + DAYS[..(month % 12) as usize].iter().sum::<u32>();
    before % 7
}

/// The term a turn is in, as months: its first month and the month after
/// its last (the election falls in the last month of the term).
fn term_months(game: &Game, turn: u32) -> (u32, u32) {
    let tpt = game.content.world.game.turns_per_term.max(1);
    let start = (turn / tpt) * tpt;
    (game.month_at(start), game.month_at(start + tpt))
}

/// Months from `month` to the election, held in the last month of the term
/// `turn` is in: 0 in the election month itself.
fn months_to_election(game: &Game, turn: u32, month: u32) -> u32 {
    term_months(game, turn).1.saturating_sub(month + 1)
}

/// Where the calendar has got to at `t` seconds: the page on top, how far
/// it has lifted (0..1), and whether the show is over.
#[derive(Debug, PartialEq)]
struct Moment {
    page: u32,
    lift: f32,
    done: bool,
}

fn length(flips: u32) -> f64 {
    LEAD + FLIP * f64::from(flips) + HOLD
}

fn moment(t: f64, flips: u32) -> Moment {
    let into = ((t - LEAD) / FLIP).max(0.0);
    let page = (into.floor() as u32).min(flips);
    let lift = if page < flips {
        into.fract() as f32
    } else {
        0.0
    };
    Moment {
        page,
        lift,
        done: t >= length(flips),
    }
}

/// How many pages have begun to turn at `t` seconds.
fn turns_begun(t: f64, flips: u32) -> u32 {
    if t < LEAD {
        0
    } else {
        (((t - LEAD) / FLIP).floor() as u32)
            .saturating_add(1)
            .min(flips)
    }
}

fn turned_key() -> egui::Id {
    egui::Id::unique("calendar_page_turned")
}

/// Note a page that began to turn since the last frame, for its sound. The
/// first frame only sets the count, so pages reduced motion skips over, or a
/// show held for a screenshot, make no sound.
fn note_turns(ctx: &egui::Context, from: u32, begun: u32) {
    let key = egui::Id::unique(("calendar_turns_begun", from));
    let store = crate::memory::game(ctx);
    if begun > store.get_or(key, begun) {
        store.set(turned_key(), true);
    }
    store.set(key, begun);
}

/// Whether a page of the calendar began to turn this frame. Asking clears it.
pub(crate) fn take_page_turned(ctx: &egui::Context) -> bool {
    crate::memory::game(ctx)
        .take::<bool>(turned_key())
        .unwrap_or_default()
}

fn fixed_key() -> egui::Id {
    egui::Id::unique("calendar_fixed_time")
}

/// Hold the calendar at `t` seconds (for screenshots).
pub(crate) fn fix_calendar_time(ctx: &egui::Context, t: f32) {
    crate::memory::sitting(ctx).set(fixed_key(), t);
}

/// Seconds into the show: a fixed time for screenshots, the new page
/// straight away with reduced motion, otherwise the clock. The start is
/// remembered per game, so a second game in the same sitting flips from the
/// first page (#500).
fn show_time(ctx: &egui::Context, from: u32, total: f64, calm: bool) -> f64 {
    if let Some(t) = crate::memory::sitting(ctx).get::<f32>(fixed_key()) {
        return f64::from(t);
    }
    let key = egui::Id::unique(("calendar_start", from));
    let now = ctx.input(|i| i.time);
    let start = crate::memory::game(ctx).get_or(key, now);
    // Reduced motion: no flipping, only the hold on the new page.
    let t = now - start + if calm { total - HOLD } else { 0.0 };
    if t < total {
        ctx.request_repaint();
    }
    t
}

/// The whole window as the calendar, from turn `from` to the game's
/// current turn. `confirm` is Enter or Space this frame. `still` (a
/// screenshot) never moves on by itself. Returns true to move on.
pub(crate) fn calendar(
    ui: &mut egui::Ui,
    game: &Game,
    from: u32,
    confirm: bool,
    still: bool,
    calm: bool,
) -> bool {
    let to = game.state.turn.max(from);
    let (m0, m1) = (game.month_at(from), game.month_at(to));
    let flips = m1 - m0;
    let total = length(flips);
    let t = show_time(ui.ctx(), from, total, calm);
    let now = moment(t, flips);
    note_turns(ui.ctx(), from, turns_begun(t, flips));

    let full = ui.available_rect_before_wrap();
    let click = ui.allocate_rect(full, Sense::click()).clicked();
    let painter = ui.painter_at(full);
    painter.rect_filled(full, 0.0, palette().night);

    let ppp = painter.pixels_per_point();
    let s = ((full.width() / W).min(full.height() / H) * ppp)
        .floor()
        .max(1.0)
        / ppp;
    let origin = crate::assets::snap(full.center() - vec2(W, H) * s * 0.5, ppp);
    let c = Art {
        p: &painter,
        o: origin,
        s,
    };

    // The page on top, and the one under it while it lifts.
    let shown = m0 + now.page;
    let x = (W - PAGE_W) / 2.0;
    wall_calendar(&c, x, 8.0, shown + u32::from(now.lift > 0.0), 1.0);
    if now.lift > 0.0 {
        wall_calendar(&c, x, 8.0, shown, 1.0 - now.lift);
    }

    // The countdown, and what it means.
    // The countdown follows the pages as they flip.
    let left = months_to_election(game, to, shown);
    let tpt = game.content.world.game.turns_per_term.max(1);
    let new_term = to > 0 && to.is_multiple_of(tpt) && to > from;
    let line = match left {
        0 => lang::t("calendar.now").to_string(),
        1 => lang::t("calendar.one_month").to_string(),
        n => lang::fill("calendar.months", &[("n", &n)]),
    };
    let urgent = left <= 6;
    let colour = if urgent {
        palette().bad
    } else {
        palette().gold
    };
    c.text(W / 2.0, 136.0, &line, 9.0, colour);
    if new_term {
        c.text(
            W / 2.0,
            145.0,
            lang::t("calendar.new_term"),
            6.0,
            palette().muted,
        );
    }
    // What the flags on the strip below are.
    if let Some((def, _)) = game.crisis() {
        let y = if new_term { 152.0 } else { 147.0 };
        let half = c.text(W / 2.0 + 4.0, y, &def.title, 6.0, palette().parchment) / 2.0;
        flag(&c, W / 2.0 - half - 4.0, y - 3.0, palette().bad);
    }

    term_strip(&c, game, to, shown);

    if !still {
        c.text(
            W / 2.0,
            H - 3.0,
            &lang::fill(
                "calendar.hint",
                &[("key", &crate::pad::go_on_key(ui.ctx()))],
            ),
            5.0,
            palette().muted,
        );
    }
    confirm || click || (now.done && !still)
}

/// A painter in art pixels: `o` is the art's top-left, `s` points per art
/// pixel.
pub(super) struct Art<'a> {
    pub(super) p: &'a Painter,
    pub(super) o: Pos2,
    pub(super) s: f32,
}

impl Art<'_> {
    pub(super) fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    pub(super) fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        self.p.rect_filled(
            Rect::from_min_size(self.at(x, y), vec2(w, h) * self.s),
            0.0,
            c,
        );
    }
    /// Text centred on (`x`, `y`). Returns its width in art pixels.
    pub(super) fn text(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) -> f32 {
        let drawn = self.p.text(
            self.at(x, y),
            Align2::CENTER_CENTER,
            s,
            pixel_font(size * self.s),
            c,
        );
        drawn.width() / self.s
    }
}

const PAGE_W: f32 = 104.0;
const PAGE_H: f32 = 104.0;

/// The wall calendar at (`x`, `y`) open on `month`. `shown` is how much of
/// the page (0..1, from the top) is still hanging down: below 1 it is
/// lifting over the binding, its back showing as it curls.
fn wall_calendar(c: &Art, x: f32, y: f32, month: u32, shown: f32) {
    let pal = palette();
    let top = y + 10.0;
    if shown >= 1.0 {
        // The pages behind, and the nail and binding over them.
        c.rect(x + 2.0, top + 2.0, PAGE_W, PAGE_H + 3.0, pal.outline);
        c.rect(x + 1.0, top + PAGE_H, PAGE_W - 2.0, 2.0, pal.manila_dark);
        c.rect(x + 2.0, top + PAGE_H + 2.0, PAGE_W - 4.0, 1.0, pal.manila);
    }
    // Pixel steps: the page lifts a few art pixels at a time.
    let h = (PAGE_H * shown / 4.0).round() * 4.0;
    if h > 0.0 {
        let clip = Rect::from_min_size(c.at(x, top), vec2(PAGE_W, h) * c.s);
        let page = Art {
            p: &c.p.with_clip_rect(clip.intersect(c.p.clip_rect())),
            o: c.o,
            s: c.s,
        };
        page_face(&page, x, top, month);
        if shown < 1.0 {
            // The curl: the back of the page, rolling up toward the rings.
            let curl = (10.0 * (1.0 - shown)).round().clamp(3.0, 10.0);
            let shadow = pal.outline.gamma_multiply(0.45);
            c.rect(x + 1.0, top + h + curl, PAGE_W - 2.0, 3.0, shadow);
            c.rect(x - 1.0, top + h, PAGE_W + 2.0, curl + 1.0, pal.outline);
            c.rect(x, top + h, PAGE_W, curl, pal.manila);
            c.rect(x, top + h, PAGE_W, 1.0, pal.gold);
            c.rect(x, top + h + curl - 2.0, PAGE_W, 2.0, pal.manila_dark);
        }
    }
    // The binding and its rings, always on top.
    c.rect(x - 2.0, y + 4.0, PAGE_W + 4.0, 7.0, pal.outline);
    c.rect(x - 1.0, y + 5.0, PAGE_W + 2.0, 5.0, pal.leather);
    c.rect(x - 1.0, y + 5.0, PAGE_W + 2.0, 1.0, pal.ember);
    for rx in [x + 18.0, x + PAGE_W / 2.0 - 2.0, x + PAGE_W - 22.0] {
        c.rect(rx, y, 4.0, 9.0, pal.outline);
        c.rect(rx + 1.0, y + 1.0, 2.0, 7.0, pal.gold);
    }
}

/// One month's page: a red header with the month and year, then the days.
fn page_face(c: &Art, x: f32, y: f32, month: u32) {
    let pal = palette();
    c.rect(x, y, PAGE_W, PAGE_H, pal.outline);
    c.rect(x + 1.0, y, PAGE_W - 2.0, PAGE_H - 1.0, pal.parchment);
    c.rect(x + 1.0, y, PAGE_W - 2.0, 22.0, pal.stamp);
    c.rect(x + 1.0, y + 21.0, PAGE_W - 2.0, 1.0, pal.outline);
    c.text(
        x + PAGE_W / 2.0,
        y + 9.0,
        MONTHS[(month % 12) as usize],
        10.0,
        pal.parchment,
    );
    c.text(
        x + PAGE_W / 2.0,
        y + 18.0,
        &lang::fill("calendar.year", &[("n", &(month / 12 + 1))]),
        5.0,
        pal.gold,
    );
    let (cell_w, cell_h) = (14.0, 11.0);
    let gx = x + (PAGE_W - 7.0 * cell_w) / 2.0;
    let gy = y + 26.0;
    for (i, d) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        let colour = if i == 6 { pal.stamp } else { pal.ink_faded };
        c.text(gx + cell_w * (i as f32 + 0.5), gy + 3.0, d, 5.0, colour);
    }
    c.rect(gx, gy + 7.0, 7.0 * cell_w, 1.0, pal.rule);
    let first = first_weekday(month);
    for day in 0..days_in(month) {
        let slot = first + day;
        let (col, row) = (slot % 7, slot / 7);
        let cx = gx + cell_w * (col as f32 + 0.5);
        let cy = gy + 13.0 + cell_h * row as f32;
        let colour = if col == 6 { pal.stamp } else { pal.ink };
        c.text(cx, cy, &(day + 1).to_string(), 5.0, colour);
    }
}

/// A crisis flag, five art pixels square, its top left at (`x`, `y`).
fn flag(c: &Art, x: f32, y: f32, colour: Color32) {
    c.rect(x, y, 1.0, 6.0, palette().parchment);
    c.rect(x + 1.0, y, 4.0, 1.0, colour);
    c.rect(x + 1.0, y + 1.0, 5.0, 1.0, colour);
    c.rect(x + 1.0, y + 2.0, 4.0, 1.0, colour);
}

/// The term laid out a year to a row: months gone are crossed off, this
/// month is lit, and the election month carries the ballot.
fn term_strip(c: &Art, game: &Game, to: u32, shown: u32) {
    let pal = palette();
    let (start, end) = term_months(game, to);
    let (tile, gap) = (12.0, 3.0);
    let label_w = 30.0;
    let row_w = 12.0 * (tile + gap) - gap;
    let x0 = (W - row_w - label_w) / 2.0 + label_w;
    let y0 = 162.0;
    for (i, name) in MONTHS.iter().enumerate() {
        let initial = &name[..1];
        c.text(
            x0 + (tile + gap) * i as f32 + tile / 2.0,
            y0 - 4.0,
            initial,
            5.0,
            pal.muted,
        );
    }
    let pinned: Vec<u32> = game.upcoming().iter().map(|u| u.month).collect();
    let crisis = super::crisis::months(game);
    let first_year = start / 12;
    for m in start..end {
        let row = (m / 12 - first_year) as f32;
        let col = (m % 12) as f32;
        let x = x0 + col * (tile + gap);
        let y = y0 + row * (tile + gap);
        if m % 12 == 0 {
            c.text(
                x0 - label_w / 2.0 - 2.0,
                y + tile / 2.0,
                &lang::fill("calendar.year", &[("n", &(m / 12 + 1))]),
                5.0,
                pal.muted,
            );
        }
        let election = m + 1 == end;
        let fill = if m == shown {
            pal.gold
        } else if election {
            pal.stamp
        } else if m < shown {
            pal.manila_dark
        } else {
            pal.plum
        };
        c.rect(x, y, tile, tile, pal.outline);
        c.rect(x + 1.0, y + 1.0, tile - 2.0, tile - 2.0, fill);
        if m < shown {
            // Crossed off.
            for k in 2..10 {
                c.rect(x + k as f32, y + k as f32, 1.0, 1.0, pal.ink);
                c.rect(x + 11.0 - k as f32, y + k as f32, 1.0, 1.0, pal.ink);
            }
        }
        if crisis.contains(&m) {
            // A long crisis's paper: a flag in the other corner.
            c.rect(x + 1.0, y + 1.0, 8.0, 7.0, pal.outline);
            flag(c, x + 2.0, y + 1.0, pal.bad);
        }
        if m > shown && pinned.contains(&m) {
            // Something announced lands this month: a pin in the corner.
            c.rect(x + 7.0, y + 1.0, 4.0, 4.0, pal.outline);
            c.rect(x + 8.0, y + 2.0, 2.0, 2.0, pal.gold);
        }
        if election {
            // A ballot paper with its cross, and the word beside the row.
            c.rect(x + 3.0, y + 2.0, 6.0, 8.0, pal.parchment);
            c.rect(x + 4.0, y + 4.0, 1.0, 1.0, pal.ink);
            c.rect(x + 5.0, y + 5.0, 1.0, 1.0, pal.ink);
            c.rect(x + 6.0, y + 6.0, 1.0, 1.0, pal.ink);
            c.rect(x + 6.0, y + 4.0, 1.0, 1.0, pal.ink);
            c.rect(x + 4.0, y + 6.0, 1.0, 1.0, pal.ink);
            c.text(
                x + tile + 17.0,
                y + tile / 2.0,
                lang::t("calendar.election"),
                5.0,
                pal.bad,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_dates() {
        assert_eq!(date_label(0), "January, Year 1");
        assert_eq!(date_label(15), "April, Year 2");
        assert_eq!(date_label(35), "December, Year 3");
    }

    #[test]
    fn weekdays_follow_on() {
        assert_eq!(first_weekday(0), 0);
        // 31 days of January: February starts three days later.
        assert_eq!(first_weekday(1), 3);
        // A 365-day year moves the weekday on by one.
        assert_eq!(first_weekday(12), 1);
    }

    #[test]
    fn the_show_flips_then_holds() {
        assert_eq!(
            moment(0.0, 3),
            Moment {
                page: 0,
                lift: 0.0,
                done: false
            }
        );
        let mid = moment(LEAD + FLIP * 1.5, 3);
        assert_eq!(mid.page, 1);
        assert!((mid.lift - 0.5).abs() < 1e-3);
        let end = moment(LEAD + FLIP * 3.0 + 0.1, 3);
        assert_eq!((end.page, end.lift, end.done), (3, 0.0, false));
        assert!(moment(length(3), 3).done);
    }

    #[test]
    fn countdown_to_the_vote() {
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let tpt = content.world.game.turns_per_term;
        let game = Game::new(content, 1);
        let per = game.content.world.game.months_per_turn;
        let left = |turn| months_to_election(&game, turn, game.month_at(turn));
        // January of the first year to December of the last.
        assert_eq!(left(0), tpt * per - 1);
        assert!(left(tpt - 1) < game.content.world.game.month_gap[1]);
        // The second term counts down afresh.
        assert_eq!(left(tpt), tpt * per - 1);
        // The election month is the vote itself, and the Chronicle's date
        // for it is the same month.
        let vote = game.election_month();
        assert_eq!(date_label(vote), "December, Year 3");
        assert_eq!(months_to_election(&game, 0, vote), 0);
        assert_eq!(months_to_election(&game, 0, vote - 4), 4);
    }

    /// Play the whole show at 60 frames a second and count the page sounds.
    fn sounds(flips: u32, calm: bool) -> u32 {
        let ctx = egui::Context::default();
        let total = length(flips);
        let mut heard = 0;
        for frame in 0..(total * 60.0) as u32 {
            let input = egui::RawInput {
                time: Some(10.0 + f64::from(frame) / 60.0),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let t = show_time(ui.ctx(), 0, total, calm);
                note_turns(ui.ctx(), 0, turns_begun(t, flips));
                heard += u32::from(take_page_turned(ui.ctx()));
            });
            out.textures_delta.clear();
        }
        heard
    }

    #[test]
    fn each_month_that_turns_is_heard_once() {
        for flips in 0..=5 {
            assert_eq!(sounds(flips, false), flips);
            // Reduced motion turns no pages, so there is nothing to hear.
            assert_eq!(sounds(flips, true), 0);
        }
    }

    #[test]
    fn a_page_is_heard_as_it_starts_to_lift() {
        assert_eq!(turns_begun(LEAD - 0.01, 3), 0);
        assert_eq!(turns_begun(LEAD + 0.01, 3), 1);
        assert_eq!(turns_begun(LEAD + FLIP * 1.5, 3), 2);
        assert_eq!(turns_begun(length(3), 3), 3);
        // `--calendar` with no time holds the last page.
        assert_eq!(turns_begun(f64::from(f32::MAX), 3), 3);
    }

    #[test]
    fn a_second_game_flips_its_calendar_from_the_start() {
        let ctx = egui::Context::default();
        let at = |time: f64, from: u32| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut t = None;
            let mut out = ctx.run_ui(input, |ui| {
                t = Some(show_time(ui.ctx(), from, 5.0, false));
            });
            out.textures_delta.clear();
            t.expect("the frame ran")
        };
        assert_eq!(at(100.0, 0), 0.0);
        assert_eq!(at(104.0, 0), 4.0);
        // Same sitting, same turn, another game: from the first page again.
        crate::memory::new_game(&ctx);
        assert_eq!(at(500.0, 0), 0.0);
        assert_eq!(at(502.0, 0), 2.0);
        // So does the next turn in that game.
        assert_eq!(at(600.0, 1), 0.0);
    }
}
