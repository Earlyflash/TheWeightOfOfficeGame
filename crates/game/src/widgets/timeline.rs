//! The timeline strip at the top of the Chronicle (#73): the current term
//! as a row of quarters. Each decision shows its ministry's icon (picked by
//! the dilemma's tags), each "because of …" consequence a diamond with a
//! line drawn back to the decision behind it, each minister who left a red
//! mark, each paper of a long crisis a flag, and the term's election a ballot box at the end. Hover a quarter
//! for what happened in it. Presentation only: read from the game state.

use super::icons::{MARK_BALLOT, MARK_CRISIS, MARK_CROSS, MARK_DIAMOND, paint_mark};
use super::{ministry, when};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{
    self, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2, epaint::QuadraticBezierShape,
};
use sim::Game;

/// Room above the icons for the "because of" arcs.
const ARCS: f32 = 14.0;
/// The icon row.
const ICONS: f32 = 14.0;
/// The marker row: consequences and departures.
const MARKS: f32 = 9.0;
/// The quarter ticks along the bottom.
const TICKS: f32 = 7.0;
/// Height of the whole strip.
pub(crate) const HEIGHT: f32 = ARCS + ICONS + MARKS + TICKS;

/// One quarter of the term, as the strip draws it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Quarter {
    pub turn: u32,
    /// The ministry whose icon stands for the decision (see
    /// [`ministry_for`]), if a decision was taken this quarter.
    pub decision: Option<&'static str>,
    /// Turns of the decisions behind this quarter's delayed consequences.
    pub echoes: Vec<u32>,
    /// Ministers who resigned or were sacked this quarter.
    pub departures: u32,
    /// You decided a long crisis's paper this quarter too (#570).
    pub crisis: bool,
    /// The quarter has been played (or is being played now).
    pub reached: bool,
}

/// The ministry icon that stands for a dilemma with these tags: the first
/// tag that belongs to a ministry, or the wax seal.
pub(crate) fn ministry_for(tags: &[String]) -> &'static str {
    tags.iter()
        .find_map(|t| {
            Some(match t.as_str() {
                "economy" | "budget" | "tax" => "finance",
                "security" | "migration" | "military" => "interior",
                "labour" => "labour",
                "foreign" => "foreign",
                "health" => "health",
                "rural" | "environment" => "agriculture",
                "justice" | "rights" => "justice",
                "cabinet" | "politics" | "press" => "chief_of_staff",
                _ => return None,
            })
        })
        .unwrap_or("seal")
}

/// The current term's quarters, first to last, and the turn it began.
pub(crate) fn quarters(game: &Game) -> (u32, Vec<Quarter>) {
    let tpt = game.content.world.game.turns_per_term.max(1);
    let now = game.state.turn;
    let start = (now.min(tpt * game.content.world.game.terms.max(1) - 1) / tpt) * tpt;
    let mut out: Vec<Quarter> = (start..start + tpt)
        .map(|turn| Quarter {
            turn,
            reached: turn <= now,
            ..Quarter::default()
        })
        .collect();
    let cell = |turn: u32| turn.checked_sub(start).map(|i| i as usize);
    for o in &game.state.history {
        if let Some(q) = cell(o.turn).and_then(|i| out.get_mut(i)) {
            let tags = game
                .content
                .dilemma(&o.dilemma)
                .map_or(&[][..], |d| &d.tags[..]);
            // The icon is the quarter's ordinary paper; a flag marks the
            // crisis paper that came after it.
            let on_crisis = super::crisis::is_paper(game, &o.dilemma);
            q.crisis |= on_crisis;
            if !on_crisis || q.decision.is_none() {
                q.decision = Some(ministry_for(tags));
            }
        }
    }
    for e in &game.state.log {
        if let (Some(o), Some(q)) = (&e.origin, cell(e.turn).and_then(|i| out.get_mut(i))) {
            q.echoes.push(o.turn);
        }
    }
    // Resignations: the count at the start of each turn (the trend), and
    // the count now for the quarter being played.
    let trend = &game.state.trend;
    let at_start = |turn: u32| match trend.get(turn as usize) {
        Some(s) if turn <= now => s.resignations,
        _ => game.state.resigned.len() as u32,
    };
    for q in out.iter_mut().filter(|q| q.reached) {
        let after = if q.turn < now {
            at_start(q.turn + 1)
        } else {
            game.state.resigned.len() as u32
        };
        q.departures = after.saturating_sub(at_start(q.turn));
    }
    for s in game.state.sacked.iter().chain(&game.state.departed) {
        if let Some(q) = cell(s.turn).and_then(|i| out.get_mut(i)) {
            q.departures += 1;
        }
    }
    (start, out)
}

/// The strip's inks: the notebook's, or the classic panel's.
struct Inks {
    ink: Color32,
    faded: Color32,
    echo: Color32,
    bad: Color32,
    now: Color32,
    /// The notebook's paper, laid over its ruled lines behind the strip.
    paper: Option<Color32>,
}

fn inks(notebook: bool) -> Inks {
    let p = palette();
    if notebook {
        Inks {
            ink: p.ink,
            faded: p.ink_faded,
            echo: p.ink_echo,
            bad: p.ink_bad,
            now: p.stamp,
            paper: Some(p.parchment),
        }
    } else {
        Inks {
            ink: p.text,
            faded: p.muted,
            echo: palette().echo,
            bad: p.bad,
            now: p.accent,
            paper: None,
        }
    }
}

/// Draws the strip across the panel and handles hovering it.
pub(crate) fn timeline(ui: &mut egui::Ui, game: &Game, notebook: bool) {
    let (start, qs) = quarters(game);
    let ink = inks(notebook);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let ppp = ui.ctx().pixels_per_point();
    let cw = width / qs.len().max(1) as f32;
    let centre = |i: usize| rect.min.x + (i as f32 + 0.5) * cw;
    let icon_top = rect.min.y + ARCS;
    let marks_y = icon_top + ICONS + MARKS / 2.0;
    let ticks_top = icon_top + ICONS + MARKS;
    let hovered = resp
        .hover_pos()
        .map(|p| (((p.x - rect.min.x) / cw) as usize).min(qs.len().saturating_sub(1)));

    if let Some(paper) = ink.paper {
        painter.rect_filled(rect.expand2(Vec2::new(2.0, 3.0)), 0.0, paper);
    }

    // The baseline, its quarter ticks, and the quarter being played.
    let base = rect.max.y - 1.0;
    painter.hline(rect.x_range(), base, Stroke::new(1.0, ink.faded));
    for (i, q) in qs.iter().enumerate() {
        let x = centre(i);
        let colour = if q.reached { ink.ink } else { ink.faded };
        painter.vline(x, ticks_top + 2.0..=base, Stroke::new(1.0, colour));
        if q.turn == game.state.turn {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(x, base), Vec2::new(cw - 2.0, 3.0)),
                0.0,
                ink.now,
            );
        }
        if hovered == Some(i) {
            painter.rect_stroke(
                Rect::from_min_max(
                    Pos2::new(x - cw / 2.0 + 0.5, icon_top - 1.0),
                    Pos2::new(x + cw / 2.0 - 0.5, base - 1.0),
                ),
                0.0,
                Stroke::new(1.0, ink.ink),
                egui::StrokeKind::Inside,
            );
        }
    }

    // "Because of" arcs, from each consequence back to its decision (or
    // to the left edge when the decision was in an earlier term).
    for (i, q) in qs.iter().enumerate() {
        for &cause in &q.echoes {
            let to = Pos2::new(centre(i), icon_top - 1.0);
            let from = match cause.checked_sub(start) {
                Some(c) => Pos2::new(centre(c as usize), icon_top - 1.0),
                None => Pos2::new(rect.min.x, icon_top - 1.0),
            };
            let lift = ((to.x - from.x).abs() / 3.0).clamp(4.0, ARCS * 1.6);
            let mid = Pos2::new((from.x + to.x) / 2.0, icon_top - 1.0 - lift);
            painter.add(Shape::QuadraticBezier(
                QuadraticBezierShape::from_points_stroke(
                    [from, mid, to],
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(1.0, ink.echo),
                ),
            ));
        }
    }

    // Decision icons, consequence diamonds and departures.
    // Whole device pixels per art pixel, so the icons stay crisp.
    let px = (((cw - 4.0).min(ICONS) / ministry::ICON as f32 * ppp).floor() / ppp).max(1.0 / ppp);
    let size = px * ministry::ICON as f32;
    for (i, q) in qs.iter().enumerate() {
        let x = centre(i);
        if let Some(m) = q.decision {
            let at = Pos2::new(x - size / 2.0, icon_top + (ICONS - size) / 2.0);
            ministry::paint_icon_crisp(&painter, m, at, px, ppp);
        }
        let marks = q.echoes.len().min(2) + (q.departures as usize).min(2) + usize::from(q.crisis);
        let mut mx = x - (marks as f32 - 1.0) * 3.5;
        for _ in 0..q.echoes.len().min(2) {
            paint_mark(
                &painter,
                MARK_DIAMOND,
                ink.echo,
                Pos2::new(mx, marks_y),
                ppp,
            );
            mx += 7.0;
        }
        for _ in 0..(q.departures as usize).min(2) {
            paint_mark(&painter, MARK_CROSS, ink.bad, Pos2::new(mx, marks_y), ppp);
            mx += 7.0;
        }
        if q.crisis {
            paint_mark(&painter, MARK_CRISIS, ink.now, Pos2::new(mx, marks_y), ppp);
        }
    }

    // The election at the end of the term: a ballot box.
    if let Some(last) = qs.len().checked_sub(1) {
        let colour = if qs[last].reached { ink.ink } else { ink.faded };
        paint_mark(
            &painter,
            MARK_BALLOT,
            colour,
            Pos2::new(centre(last), marks_y),
            ppp,
        );
    }

    if let Some(i) = hovered {
        resp.on_hover_ui_at_pointer(|ui| quarter_detail(ui, game, &qs[i], i, qs.len()));
    }
}

/// The tooltip for one quarter: its date and what the Chronicle says about
/// it, or what is still to come.
fn quarter_detail(ui: &mut egui::Ui, game: &Game, q: &Quarter, i: usize, n: usize) {
    ui.set_max_width(260.0);
    ui.label(
        RichText::new(lang::fill(
            "timeline.quarter",
            &[("n", &(i + 1)), ("of", &n), ("date", &when(game, q.turn))],
        ))
        .ty(Type::Small)
        .strong(),
    );
    if !q.reached {
        ui.label(
            RichText::new(lang::t("timeline.to_come"))
                .ty(Type::Caption)
                .italics(),
        );
    }
    for e in game.state.log.iter().filter(|e| e.turn == q.turn) {
        if let Some(crisis) = super::crisis::entry_of(game, e) {
            ui.label(
                RichText::new(lang::fill("timeline.crisis", &[("title", &crisis)]))
                    .ty(Type::Caption)
                    .strong(),
            );
        }
        ui.label(RichText::new(&e.text).ty(Type::Caption));
        if let Some(o) = &e.origin {
            super::icons::icon_label(
                ui,
                (super::icons::Icon::Echo, palette().echo),
                RichText::new(lang::fill(
                    "timeline.because",
                    &[("cause", &o.cause()), ("date", &when(game, o.turn))],
                ))
                .italics()
                .color(palette().echo),
                Type::Caption,
            );
        }
    }
    if i + 1 == n {
        ui.label(
            RichText::new(lang::fill(
                "timeline.election",
                &[("date", &sim::calendar::date_label(game.election_month()))],
            ))
            .ty(Type::Caption)
            .italics(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn game() -> Game {
        let dir = sim::find_content_dir().expect("content");
        Game::new(Arc::new(sim::Content::load_dir(dir).expect("loads")), 3)
    }

    #[test]
    fn tags_pick_a_ministry() {
        let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(ministry_for(&tags(&["arc:selm", "health"])), "health");
        assert_eq!(ministry_for(&tags(&["economy", "rural"])), "finance");
        assert_eq!(ministry_for(&tags(&["arc:wilk"])), "seal");
        assert_eq!(ministry_for(&[]), "seal");
    }

    #[test]
    fn a_crisis_turn_keeps_the_ordinary_icon_and_adds_a_flag() {
        let mut g = crate::widgets::crisis::tests::game(3);
        while g.state.history.len() < 5 {
            g.choose(0).expect("choose");
        }
        let (_, qs) = quarters(&g);
        // Turn 0 has one paper; turns 1 and 2 have the crisis's as well.
        assert_eq!(
            [0, 1, 2, 3].map(|t| qs[t].crisis),
            [false, true, true, false]
        );
        let tags =
            |o: &sim::game::Origin| g.content.dilemma(&o.dilemma).expect("known").tags.clone();
        assert_eq!(
            qs[1].decision,
            Some(ministry_for(&tags(&g.state.history[1])))
        );
    }

    #[test]
    fn a_term_of_decisions_fills_the_strip() {
        let mut g = game();
        let tpt = g.content.world.game.turns_per_term;
        let (start, qs) = quarters(&g);
        assert_eq!((start, qs.len()), (0, tpt as usize));
        assert!(qs[0].reached && !qs[1].reached);
        assert!(qs.iter().all(|q| q.decision.is_none()));
        for _ in 0..tpt - 1 {
            if g.is_over() || g.choose(0).is_err() {
                break;
            }
        }
        let (start, qs) = quarters(&g);
        assert_eq!(start, 0);
        // Every decision taken this term has a quarter with an icon.
        for o in &g.state.history {
            assert!(qs[o.turn as usize].decision.is_some(), "turn {}", o.turn);
        }
        // Every consequence points back at an earlier quarter.
        for q in &qs {
            assert!(q.echoes.iter().all(|&c| c <= q.turn));
        }
        // Departures match the cabinet's own record.
        let left: u32 = qs.iter().map(|q| q.departures).sum();
        assert_eq!(
            left as usize,
            g.state.resigned.len() + g.state.sacked.len() + g.state.departed.len(),
            "departures"
        );
    }
}
