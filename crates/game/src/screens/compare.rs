//! Your last games side by side (#82): bars for one figure at a time, and
//! two games' projected votes on one chart. It opens from the Record page
//! of the game-over card and is the "Compare" tab of "Your record".

use super::record::ending_name;
use super::title::long_date;
use crate::lang;
use crate::profile::{Profile, Run};
use crate::style::{Menu, Type, TypeExt, menu_look, palette};
use crate::widgets::{chart_chip, chart_grid};
use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2,
};
use sim::{Content, Game};

/// A game's row, and the gap under it.
const ROW: f32 = 30.0;
const ROW_GAP: f32 = 4.0;
pub(super) const ROW_STEP: f32 = ROW + ROW_GAP;
/// Between the bars and the chart.
const GUTTER: f32 = 16.0;
const PAD: f32 = 8.0;
const BAR: f32 = 10.0;
/// Beside the rows, a line from each game to the one it followed; games
/// linked across each other get a lane each.
const LANE: f32 = 12.0;
/// The furthest a decision can lean either way.
const LEAN_END: f32 = 3.0;

/// The figure the bars show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Measure {
    #[default]
    Vote,
    Months,
    Lean,
    /// A meter, by id.
    Meter(String),
}

impl Measure {
    /// Every figure there is, with its name.
    fn all(c: &Content) -> Vec<(Measure, String)> {
        let mut out = vec![
            (Measure::Vote, lang::t("compare.vote").to_string()),
            (Measure::Months, lang::t("compare.months").to_string()),
            (Measure::Lean, lang::t("compare.lean").to_string()),
        ];
        out.extend((c.meters()).map(|m| (Measure::Meter(m.id.clone()), m.name.clone())));
        out
    }

    /// Where the bar starts and ends, from 0 to 1, and the figure in words.
    /// `None` when the game has no such figure. `longest` is the most
    /// months of any game shown.
    fn bar(&self, run: &Run, longest: u32) -> Option<(f32, f32, String)> {
        match self {
            Measure::Vote => {
                let v = *run.vote.last()?;
                Some((0.0, v / 100.0, format!("{v:.1}%")))
            }
            Measure::Months => {
                let to = run.months as f32 / longest.max(1) as f32;
                Some((
                    0.0,
                    to,
                    lang::fill("compare.n_months", &[("n", &run.months)]),
                ))
            }
            Measure::Lean => {
                let l = run.lean.clamp(-LEAN_END, LEAN_END);
                let text = match l {
                    l if l <= -0.05 => lang::fill("compare.left", &[("n", &format!("{:.1}", -l))]),
                    l if l >= 0.05 => lang::fill("compare.right", &[("n", &format!("{l:.1}"))]),
                    _ => lang::t("compare.centre").to_string(),
                };
                Some((0.5, 0.5 + l / (2.0 * LEAN_END), text))
            }
            Measure::Meter(id) => {
                let v = *run.meters.get(id)?;
                Some((0.0, v as f32 / 100.0, v.to_string()))
            }
        }
    }
}

fn picks_key() -> egui::Id {
    egui::Id::unique("compared_runs")
}

/// The runs on the chart, by place in the profile: `this` game (or the
/// latest) and the one before it until the player picks others.
fn picks(ctx: &egui::Context, runs: usize, this: Option<usize>) -> Vec<usize> {
    let first = || {
        let one = this.or(runs.checked_sub(1));
        let other = (0..runs).rev().find(|n| Some(*n) != one);
        one.into_iter().chain(other).collect()
    };
    let kept: Option<Vec<usize>> = crate::memory::game(ctx).get(picks_key());
    kept.filter(|p| p.iter().all(|n| *n < runs))
        .unwrap_or_else(first)
}

/// Click a game on the chart to take it off, or another to put it on in
/// place of the second.
fn toggle(picks: &mut Vec<usize>, n: usize) {
    if let Some(at) = picks.iter().position(|p| *p == n) {
        picks.remove(at);
    } else {
        picks.truncate(1);
        picks.push(n);
    }
}

/// Move the second game on the chart along the list (newest first), past
/// the first one.
pub(super) fn step(ctx: &egui::Context, runs: usize, down: bool) {
    let mut p = picks(ctx, runs, None);
    if runs < 2 || p.is_empty() {
        return;
    }
    let mut n = p.get(1).copied().unwrap_or(p[0]);
    loop {
        n = (n + if down { runs - 1 } else { 1 }) % runs;
        if n != p[0] {
            break;
        }
    }
    p.truncate(1);
    p.push(n);
    crate::memory::game(ctx).set(picks_key(), p);
}

/// The place in the profile of the game that just ended, if it is there.
pub(super) fn this_run(profile: &Profile, game: &Game) -> Option<usize> {
    profile.runs.iter().rposition(|r| r.is(game))
}

/// The chips that choose the figure, then a bar for each of the last
/// `rows` games beside the chart of the two picked. `this` is the game
/// just finished, when it is on show.
pub(super) fn compare(
    ui: &mut egui::Ui,
    c: &Content,
    profile: &Profile,
    this: Option<usize>,
    rows: usize,
) {
    let runs = &profile.runs;
    let ctx = ui.ctx().clone();
    let key = egui::Id::unique("compared_measure");
    let mut measure: Measure = crate::memory::sitting(&ctx).get(key).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        for (m, name) in Measure::all(c) {
            let on = m == measure;
            let ink = if on { palette().gold } else { palette().muted };
            if chart_chip(ui, &name, ink, on, egui::Role::RadioButton).clicked() {
                measure = m;
            }
        }
    });
    crate::memory::sitting(&ctx).set(key, measure.clone());
    ui.add_space(6.0);

    let shown: Vec<usize> = (0..runs.len()).rev().take(rows).collect();
    let mut on_chart = picks(&ctx, runs.len(), this);
    let size = vec2(ui.available_width(), rows as f32 * ROW_STEP);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let half = (area.width() - GUTTER) / 2.0;

    let longest = shown.iter().map(|n| runs[*n].months).max().unwrap_or(0);
    let bars: Vec<_> = (shown.iter())
        .map(|n| measure.bar(&runs[*n], longest))
        .collect();
    // One column of figures, as wide as the widest.
    let figure_w = (bars.iter().flatten())
        .map(|b| line(ui, &b.2, f32::INFINITY, palette().parchment).size().x)
        .fold(0.0, f32::max);
    // And one of names, up to half the row.
    let names: Vec<String> = (shown.iter())
        .map(|n| run_name(c, &runs[*n], this == Some(*n)))
        .collect();
    let name_w = (names.iter())
        .map(|n| line(ui, n, f32::INFINITY, palette().parchment).size().x)
        .fold(0.0, f32::max)
        .min(half / 2.0);
    let links = lanes(&links(profile, &shown));
    let gutter = links.iter().map(|l| l.2 + 1).max().unwrap_or(0) as f32 * LANE;
    for &(from, to, lane) in &links {
        let y = |at: usize| area.top() + at as f32 * ROW_STEP + ROW / 2.0;
        let rows = area.left() + gutter;
        let x = rows - (lane as f32 + 1.0) * LANE + 2.0;
        // Clear of a link that ends on the same row.
        let (top, bottom) = (y(from) + 4.0, y(to) - 4.0);
        let stroke = Stroke::new(2.0, palette().muted);
        let corners = [(rows, top), (x, top), (x, bottom), (rows, bottom)];
        let corners = corners.map(|(x, y)| pos2(x, y)).to_vec();
        ui.painter().add(egui::Shape::line(corners, stroke));
    }
    for (at, (n, bar)) in shown.iter().zip(&bars).enumerate() {
        let top = area.top() + at as f32 * ROW_STEP;
        let left = area.left() + gutter;
        let r = Rect::from_min_size(pos2(left, top), vec2(half - gutter, ROW));
        let pick = on_chart.iter().position(|p| p == n);
        let resp = row(ui, r, &names[at], bar.as_ref(), (name_w, figure_w), pick);
        let clicked = resp.clicked();
        resp.on_hover_ui(|ui| about(ui, c, &runs[*n]));
        if clicked {
            toggle(&mut on_chart, *n);
            crate::memory::game(&ctx).set(picks_key(), on_chart.clone());
        }
    }
    let right = Rect::from_min_max(pos2(area.right() - half, area.top()), area.max);
    vote_lines(ui, right, c, runs, &on_chart, this);
}

/// Which games in the list followed another there, as the places of the two
/// rows. The list is newest first, so the later game's comes first.
fn links(profile: &Profile, shown: &[usize]) -> Vec<(usize, usize)> {
    let place = |n: usize| shown.iter().position(|s| *s == n);
    (shown.iter().enumerate())
        .filter_map(|(at, n)| Some((at, place(profile.followed(*n)?)?)))
        .collect()
}

/// Each link with the first lane free all the way down it.
fn lanes(links: &[(usize, usize)]) -> Vec<(usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for &(from, to) in links {
        let taken = |lane| (out.iter()).any(|&(a, b, l)| l == lane && a < to && from < b);
        let lane = (0..).find(|l| !taken(*l)).unwrap_or(0);
        out.push((from, to, lane));
    }
    out
}

/// Whether any game kept followed another that is.
pub(super) fn any_linked(profile: &Profile) -> bool {
    (0..profile.runs.len()).any(|n| profile.followed(n).is_some())
}

/// What to call a game in the list.
fn run_name(c: &Content, run: &Run, this: bool) -> String {
    if this {
        lang::t("compare.this_game").into()
    } else {
        ending_name(c, &run.ending)
    }
}

/// The colour of the first and the second game on the chart.
fn pick_colour(pick: usize) -> Color32 {
    [palette().gold, palette().echo][pick.min(1)]
}

/// One line of caption text, cut short with an ellipsis past `w`.
fn line(ui: &egui::Ui, text: &str, w: f32, ink: Color32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(RichText::new(text).ty(Type::Caption).color(ink)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        w,
        egui::FontSelection::Default,
    )
}

fn row(
    ui: &egui::Ui,
    r: Rect,
    name: &str,
    bar: Option<&(f32, f32, String)>,
    (name_w, figure_w): (f32, f32),
    pick: Option<usize>,
) -> egui::Response {
    let resp = ui.interact(
        r,
        ui.scope_id().with(("run", r.top() as i32)),
        Sense::click(),
    );
    let figure = bar.map_or(lang::t("compare.no_figure"), |b| b.2.as_str());
    resp.widget_info(|| {
        let label = format!("{name}, {figure}");
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, pick.is_some(), label)
    });
    let pal = palette();
    let look = menu_look(Menu::Rest);
    let p = ui.painter();
    p.rect_filled(r, 0.0, look.fill);
    let edge = match pick {
        Some(n) => pick_colour(n),
        None if resp.hovered() || resp.has_focus() => pal.parchment,
        None => look.border,
    };
    p.rect_stroke(r, 0.0, Stroke::new(2.0, edge), StrokeKind::Inside);

    let inside = r.shrink2(vec2(PAD, 0.0));
    let level = |g: &egui::Galley| r.center().y - g.size().y / 2.0;
    let g = line(ui, name, name_w, pal.parchment);
    p.galley(pos2(inside.left(), level(&g)), g, pal.parchment);

    let track = Rect::from_x_y_ranges(
        inside.left() + name_w + PAD..=inside.right() - figure_w - PAD,
        r.center().y - BAR / 2.0..=r.center().y + BAR / 2.0,
    );
    p.rect_filled(track, 0.0, pal.night);
    if let Some((from, to, figure)) = bar {
        let x = |v: f32| track.left() + track.width() * v.clamp(0.0, 1.0);
        let (a, b) = (x(from.min(*to)), x(from.max(*to)));
        let ink = pick.map_or(pal.muted, pick_colour);
        // Never thinner than a sliver, so "none" still shows where it is.
        let fill = Rect::from_x_y_ranges(a..=b.max(a + 2.0), track.y_range());
        p.rect_filled(fill, 0.0, ink);
        let g = line(ui, figure, f32::INFINITY, pal.parchment);
        let at = pos2(inside.right() - g.size().x, level(&g));
        p.galley(at, g, pal.parchment);
    }
    resp
}

/// A game in full, on hover.
fn about(ui: &mut egui::Ui, c: &Content, run: &Run) {
    let small = |text: String| RichText::new(text).ty(Type::Small);
    ui.label(small(ending_name(c, &run.ending)).strong());
    ui.label(small(day(run)));
    if let Some(sc) = run.scenario.as_ref().and_then(|id| c.scenario_def(id)) {
        ui.label(small(sc.name.clone()));
    }
    if let Some(began) = &run.began {
        let who = super::inherit::who_led(c, began);
        ui.label(small(lang::fill("compare.took_over", &[("who", &who)])));
    }
    ui.label(small(lang::fill("compare.seed", &[("n", &run.seed)])));
}

fn day(run: &Run) -> String {
    long_date(&run.date).unwrap_or_else(|| run.date.clone())
}

/// The projected vote of the picked games, turn by turn, with a line under
/// the chart to say which is which.
fn vote_lines(
    ui: &egui::Ui,
    r: Rect,
    c: &Content,
    runs: &[Run],
    picks: &[usize],
    this: Option<usize>,
) {
    let pal = palette();
    let p = ui.painter();
    let font = Type::Caption.font();
    let key_h = line(ui, "Ag", f32::INFINITY, pal.parchment).size().y + 2.0; // lang-ok: the tallest letters, to measure
    let chart = r.with_max_y(r.bottom() - 2.0 * key_h - ROW_GAP);
    let area = chart_grid(p, chart);
    let turns = (picks.iter().map(|n| runs[*n].vote.len()))
        .max()
        .unwrap_or(0);
    let last = turns.saturating_sub(1).max(1) as f32;
    let x_of = |i: usize| area.left() + area.width() * i as f32 / last;
    p.text(
        pos2(area.left(), chart.top()),
        Align2::LEFT_TOP,
        lang::t("chart.vote"),
        font.clone(),
        pal.parchment,
    );
    let term = c.world.game.turns_per_term.max(1) as usize;
    for t in (0..turns.max(1)).step_by(term) {
        let x = x_of(t);
        if t > 0 {
            p.vline(
                x,
                area.y_range(),
                Stroke::new(1.5, pal.parchment.gamma_multiply(0.35)),
            );
        }
        // No room for the name of a term that ends as it begins.
        if t == 0 || x + 48.0 < area.right() {
            p.text(
                pos2(x, area.bottom() + 4.0),
                Align2::LEFT_TOP,
                lang::fill("chart.term", &[("n", &(t / term + 1))]),
                font.clone(),
                pal.muted,
            );
        }
    }
    if picks.is_empty() {
        p.text(
            area.center(),
            Align2::CENTER_CENTER,
            lang::t("compare.click"),
            font,
            pal.parchment,
        );
    }
    for (at, n) in picks.iter().enumerate().rev() {
        let pts: Vec<Pos2> = (runs[*n].vote.iter().enumerate())
            .map(|(i, v)| pos2(x_of(i), area.bottom() - area.height() * v / 100.0))
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(3.0, pick_colour(at))));
    }
    for (at, n) in picks.iter().enumerate() {
        let y = chart.bottom() + ROW_GAP + at as f32 * key_h;
        let dash = Rect::from_min_size(pos2(area.left(), y + key_h / 2.0 - 2.0), vec2(12.0, 4.0));
        p.rect_filled(dash, 0.0, pick_colour(at));
        let name = run_name(c, &runs[*n], this == Some(*n));
        let date = day(&runs[*n]);
        // The year is on the row's hover, and too long for large text.
        let date = date.rsplit_once(' ').map_or(date.as_str(), |(d, _)| d);
        let text = format!("{name} · {date}");
        let left = dash.right() + PAD;
        let g = line(ui, &text, area.right() - left, pal.parchment);
        p.galley(pos2(left, y), g, pal.parchment);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Run {
        Run {
            vote: vec![50.0, 41.26],
            months: 18,
            lean: -1.5,
            meters: [("economy".to_string(), 62)].into(),
            ..Run::default()
        }
    }

    #[test]
    fn bars_show_each_figure_to_scale() {
        let bar = |m: Measure| m.bar(&run(), 36);
        assert_eq!(bar(Measure::Months), Some((0.0, 0.5, "18 months".into())));
        assert_eq!(bar(Measure::Lean), Some((0.5, 0.25, "1.5 left".into())));
        assert_eq!(bar(Measure::Vote).unwrap().2, "41.3%");
        let economy = Measure::Meter("economy".into());
        assert_eq!(bar(economy), Some((0.0, 0.62, "62".into())));
        assert_eq!(bar(Measure::Meter("gone".into())), None);
    }

    #[test]
    fn links_that_cross_get_a_lane_each() {
        assert_eq!(lanes(&[(0, 1), (1, 2)]), [(0, 1, 0), (1, 2, 0)]);
        assert_eq!(
            lanes(&[(0, 2), (1, 3), (3, 4)]),
            [(0, 2, 0), (1, 3, 1), (3, 4, 0)]
        );
    }

    #[test]
    fn two_games_at_most_on_the_chart() {
        let ctx = egui::Context::default();
        assert!(picks(&ctx, 0, None).is_empty());
        assert_eq!(picks(&ctx, 1, None), [0]);
        assert_eq!(picks(&ctx, 4, None), [3, 2]);
        assert_eq!(picks(&ctx, 4, Some(2)), [2, 3]);

        let mut p = vec![3, 2];
        toggle(&mut p, 0);
        assert_eq!(p, [3, 0]);
        toggle(&mut p, 3);
        assert_eq!(p, [0]);
        toggle(&mut p, 1);
        assert_eq!(p, [0, 1]);
    }

    #[test]
    fn stepping_goes_round_past_the_first_game() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for _ in 0..3 {
            step(&ctx, 3, true);
            seen.push(picks(&ctx, 3, None));
        }
        assert_eq!(seen, [[2, 0], [2, 1], [2, 0]]);
        step(&ctx, 3, false);
        assert_eq!(picks(&ctx, 3, None), [2, 1]);
        step(&egui::Context::default(), 1, true);
    }
}
