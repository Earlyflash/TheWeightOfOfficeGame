//! The yearly budget (#203): on the first paper of each calendar year a
//! sheet with a slider for every policy, what each level does and why, and
//! what the whole budget adds to the meters over the year ahead. Shown only
//! while the policies are in play (`policies_enabled` in world.toml); the
//! rules are in `sim::policies`. A great project under way has its strip here
//! too (`super::projects`). Presentation only: the caller sets what the
//! player signs.

use super::frame::{EDGE, Kind, Pixel};
use super::icons::{self, Icon};
use super::{View, delta_text, trend};
use crate::keys::{self, Keys};
use crate::style::{LineSpacing, Type, TypeExt, large_text, line_spacing, palette};
use eframe::egui::{self, Key, Modifiers, Rect, RichText, Sense, Stroke, pos2, vec2};
use sim::content::{Effects, Reasons};
use sim::{Game, MeterDef, PolicyDef, PolicyLevel, ProjectMove};
use std::collections::BTreeSet;

/// Widest the sheet gets, normally and packed, and its two columns' gap.
const WIDTH: f32 = 860.0;
const WIDTH_PACKED: f32 = 1000.0;
const GAP: f32 = 20.0;
/// Inside a policy's box.
const PAD: f32 = 8.0;
/// The slider: its width and height, and its knob's width.
const TRACK: f32 = 180.0;
const TRACK_H: f32 = 22.0;
const KNOB: f32 = 12.0;
/// Meters side by side in "the year ahead".
const ACROSS: usize = 4;
/// Rooms shorter than this many points use the packed layout.
const SHORT_BELOW: f32 = 760.0;
/// The same, at the widest line spacing.
const SHORT_BELOW_WIDE: f32 = 900.0;
/// The height a great project's strip takes.
const STRIP: f32 = 90.0;
/// Windows shorter than this many points shrink the reasons in large text
/// once a great project has its strip.
const CROWDED_BELOW: f32 = 760.0;

/// The sheet while it is being filled in.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    year: u32,
    /// The level (from 0) each policy is set to, in content order.
    levels: Vec<usize>,
    /// What to do about the great project under way; `None` = go on as it is.
    project: Option<ProjectMove>,
    /// The policy the keys move, once a key has been used. One past the last
    /// policy is the great project.
    row: Option<usize>,
    /// Signed or left as it stands: off the desk until next year.
    done: bool,
}

fn draft_id() -> egui::Id {
    egui::Id::unique("budget-draft")
}

fn year(game: &Game) -> u32 {
    game.month() / 12
}

/// This year's sheet, starting from where the policies stand.
fn draft(ctx: &egui::Context, game: &Game) -> Draft {
    crate::memory::game(ctx)
        .get::<Draft>(draft_id())
        .filter(|d| d.year == year(game))
        .unwrap_or_else(|| Draft {
            year: year(game),
            levels: game
                .content
                .policies()
                .iter()
                .map(|p| game.policy_level(&p.id).unwrap_or(0))
                .collect(),
            project: None,
            row: None,
            done: false,
        })
}

/// Whether the budget is on the desk instead of the year's first paper.
pub(crate) fn budget_open(ctx: &egui::Context, game: &Game) -> bool {
    game.budget_due() && !draft(ctx, game).done
}

/// Leave this year's budget as it stands (automated runs, which only show
/// the sheet with `--budget`).
pub(crate) fn close_budget(ctx: &egui::Context, game: &Game) {
    let mut d = draft(ctx, game);
    d.done = true;
    crate::memory::game(ctx).set(draft_id(), d);
}

/// Start with policy `id`'s slider at `level`, counted from 1 (for
/// screenshots).
pub(crate) fn draft_budget(
    ctx: &egui::Context,
    game: &Game,
    id: &str,
    level: usize,
) -> Result<(), &'static str> {
    let policies = game.content.policies();
    let i = policies
        .iter()
        .position(|p| p.id == id)
        .ok_or("no such policy")?;
    if !(1..=policies[i].levels.len()).contains(&level) {
        return Err("no such level");
    }
    let mut d = draft(ctx, game);
    d.levels[i] = level - 1;
    crate::memory::game(ctx).set(draft_id(), d);
    Ok(())
}

/// Start with a choice made about the great project (for screenshots).
pub(crate) fn draft_project(ctx: &egui::Context, game: &Game, mv: ProjectMove) {
    let mut d = draft(ctx, game);
    d.project = Some(mv);
    crate::memory::game(ctx).set(draft_id(), d);
}

impl Draft {
    /// Move with the keys: up and down pick a policy, left and right (`side`)
    /// its level.
    fn steer(
        &mut self,
        policies: &[PolicyDef],
        project: &[Option<ProjectMove>],
        keys: Keys,
        side: i32,
    ) {
        let rows = policies.len() + usize::from(!project.is_empty());
        if rows == 0 {
            return;
        }
        let all: Vec<usize> = (0..rows).collect();
        self.row = keys::select(&all, self.row, keys);
        if side != 0 {
            let i = *self.row.get_or_insert(0);
            if i == policies.len() {
                let at = project.iter().position(|m| *m == self.project);
                let top = project.len() as i32 - 1;
                let to = (at.unwrap_or(0) as i32 + side).clamp(0, top);
                self.project = project[to as usize].clone();
                return;
            }
            let top = policies[i].levels.len() as i32 - 1;
            self.levels[i] = (self.levels[i] as i32 + side).clamp(0, top) as usize;
        }
    }

    /// The policies this sheet moves, and to which level.
    fn changes(&self, game: &Game) -> Vec<(String, usize)> {
        game.content
            .policies()
            .iter()
            .zip(&self.levels)
            .filter(|(p, l)| game.policy_level(&p.id) != Some(**l))
            .map(|(p, l)| (p.id.clone(), *l))
            .collect()
    }

    /// What this budget adds to each meter over about a year of turns: the
    /// policies, and what is done about the great project (#654).
    fn year_ahead(&self, game: &Game) -> Effects {
        let turns = (12 / game.content.world.game.months_per_turn.max(1)).max(1);
        let trial: Vec<(&str, usize)> = game
            .content
            .policies()
            .iter()
            .zip(&self.levels)
            .map(|(p, l)| (p.id.as_str(), *l))
            .collect();
        let mut all = game.policy_drift(turns, &trial);
        for (meter, d) in super::projects::year_effects(game, &self.project) {
            *all.entry(meter).or_default() += d;
        }
        all.retain(|_, d| *d != 0);
        all
    }
}

/// Every meter this year's sheet can move, whatever is picked on it.
fn touched(game: &Game) -> Vec<&MeterDef> {
    let levels = game.content.policies().iter().flat_map(|p| &p.levels);
    let mut ids: BTreeSet<String> = levels.flat_map(|l| l.drift.keys().cloned()).collect();
    for mv in super::projects::choices(game) {
        ids.extend(super::projects::year_effects(game, &mv).into_keys());
    }
    let meters = game.content.meters();
    meters.filter(|m| ids.contains(&m.id)).collect()
}

/// What the player signs.
#[derive(Debug, PartialEq)]
pub(crate) struct Signed {
    /// The policies to move (none, when they were left as they stand).
    pub levels: Vec<(String, usize)>,
    /// What to do about the great project, if anything.
    pub project: Option<ProjectMove>,
}

/// The budget on the desk. Returns what was decided once it is signed.
pub(crate) fn budget_card(
    ui: &mut egui::Ui,
    game: &Game,
    view: View,
    keys: Keys,
) -> Option<Signed> {
    let ctx = ui.ctx().clone();
    let policies = game.content.policies();
    let mut d = draft(&ctx, game);
    if !view.paused {
        let side = ctx.input_mut(|i| {
            i32::from(i.consume_key(Modifiers::NONE, Key::ArrowRight))
                - i32::from(i.consume_key(Modifiers::NONE, Key::ArrowLeft))
        });
        d.steer(policies, &super::projects::choices(game), keys, side);
    }
    // A great project's strip takes the room of the asides on a short window.
    let strip = game.project().is_some();
    let height = ctx.content_rect().height() - if strip { STRIP } else { 0.0 };
    let tight = height < SHORT_BELOW || line_spacing() != LineSpacing::Normal;
    // Large text on a short window: a wider sheet, with the asides left to
    // the hover text.
    let room = match line_spacing() {
        LineSpacing::Wide => SHORT_BELOW_WIDE,
        _ => SHORT_BELOW,
    };
    let packed = if large_text() {
        height < room
    } else {
        strip && ctx.content_rect().height() < SHORT_BELOW
    };
    // The widest text, or large text on the shortest window: smaller reasons,
    // too.
    let crowded = strip
        && packed
        && match line_spacing() {
            LineSpacing::Wide => true,
            _ => large_text() && ctx.content_rect().height() < CROWDED_BELOW,
        };
    let ty = if crowded { Type::Caption } else { Type::Small };
    let widest = if packed { WIDTH_PACKED } else { WIDTH };
    let mut signed = keys.confirm;
    ui.vertical_centered(|ui| {
        let margin = if tight { 10.0 } else { 18.0 };
        let width = ui.available_width().min(widest) - 2.0 * (margin + EDGE) - 8.0;
        Pixel::new(Kind::Paper).margin(margin as i8).show(ui, |ui| {
            ui.set_width(width);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                let plain = ui.visuals().override_text_color;
                ui.visuals_mut().override_text_color = Some(palette().ink);
                ui.spacing_mut().item_spacing.y = if tight { 2.0 } else { 4.0 };
                let title = format!("The budget, Year {}", d.year + 1);
                ui.label(RichText::new(title).ty(Type::Heading));
                if !crowded {
                    ui.label(
                        RichText::new(
                            "Once a year you may move each policy. What you sign is felt within \
                         the year and stands until you change it.",
                        )
                        .ty(Type::Small),
                    );
                }
                ui.add_space(if tight { 2.0 } else { 8.0 });
                let column = (width - GAP) / 2.0;
                for from in (0..policies.len()).step_by(2) {
                    let row = from..policies.len().min(from + 2);
                    // Neighbours are as tall as the wordiest level of either,
                    // so the sheet never jumps while a slider moves.
                    let tallest = policies[row.clone()]
                        .iter()
                        .flat_map(|p| &p.levels)
                        .map(|l| reasons_height(ui, game, l, column - 2.0 * PAD, ty))
                        .fold(0.0, f32::max);
                    let about = policies[row.clone()]
                        .iter()
                        .map(|p| text_height(ui, &p.description, Type::Caption, column - 2.0 * PAD))
                        .fold(0.0, f32::max);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for i in row {
                            let size = vec2(column, tallest);
                            let about = (!packed).then_some(about);
                            policy_box(ui, game, i, &mut d, (size, ty), about);
                        }
                    });
                    ui.add_space(if tight { 4.0 } else { 10.0 });
                }
                let lit = d.row == Some(policies.len());
                let hidden = view.hidden_stats;
                if let Some(mv) = super::projects::strip(ui, game, &d.project, lit, width, hidden) {
                    d.project = mv;
                    d.row = Some(policies.len());
                }
                year_ahead(ui, game, &d, view.hidden_stats, width, packed);
                ui.add_space(if tight { 4.0 } else { 12.0 });
                ui.visuals_mut().override_text_color = plain;
                let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
                let label = if d.changes(game).is_empty() && d.project.is_none() {
                    format!("Leave it as it stands ({enter})")
                } else {
                    format!("Sign the budget ({enter})")
                };
                ui.vertical_centered(|ui| signed |= super::big_button(ui, &label).clicked());
            });
        });
    });
    d.done = signed;
    let changes = signed.then(|| Signed {
        levels: d.changes(game),
        project: d.project.clone(),
    });
    crate::memory::game(&ctx).set(draft_id(), d);
    changes
}

/// One policy: what it is, its slider, and what the level picked does.
/// `size` is the box's width and its reasons' height; `about` the height
/// kept for its description, or `None` to leave that to the hover text.
fn policy_box(
    ui: &mut egui::Ui,
    game: &Game,
    i: usize,
    d: &mut Draft,
    (size, ty): (egui::Vec2, Type),
    about: Option<f32>,
) {
    let p = &game.content.policies()[i];
    let inner = size.x - 2.0 * PAD;
    let gap = ui.spacing().item_spacing.y;
    let lit = d.row == Some(i);
    let edge = if lit {
        palette().ink
    } else {
        palette().manila_dark
    };
    let stands = game.policy_level(&p.id).unwrap_or(0);
    egui::Frame::NONE
        .stroke(Stroke::new(EDGE, edge))
        .inner_margin(PAD - EDGE)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner);
                ui.spacing_mut().item_spacing = vec2(10.0, gap);
                ui.label(RichText::new(&p.name).ty(Type::Label))
                    .on_hover_text(&p.description);
                if let Some(tall) = about {
                    ui.allocate_ui(vec2(inner, tall), |ui| {
                        ui.set_min_size(vec2(inner, tall));
                        ui.label(
                            RichText::new(&p.description)
                                .ty(Type::Caption)
                                .color(palette().ink_aside),
                        );
                    });
                }
                ui.horizontal(|ui| {
                    if let Some(level) = slider(ui, p, d.levels[i], stands) {
                        d.levels[i] = level;
                        d.row = Some(i);
                    }
                    let level = &p.levels[d.levels[i]].name;
                    ui.label(RichText::new(level).ty(Type::Label));
                });
                ui.allocate_ui(vec2(inner, size.y), |ui| {
                    ui.set_min_size(vec2(inner, size.y));
                    let level = &p.levels[d.levels[i]];
                    reasons(ui, &effect_lines(game, &level.drift, &level.why), ty);
                });
            });
        });
}

/// What some effects do to each meter, and why, in content words.
pub(super) fn effect_lines<'a>(
    game: &'a Game,
    effects: &Effects,
    why: &Reasons,
) -> Vec<(&'a MeterDef, i32, String)> {
    effects
        .iter()
        .filter_map(|(id, change)| {
            let m = game.content.meter(id)?;
            let why = why.get(id).map_or("", String::as_str);
            Some((m, *change, format!("{}: {why}", m.name)))
        })
        .collect()
}

const NEUTRAL: &str = "It moves nothing by itself.";

/// Those lines, each with its arrow.
pub(super) fn reasons(ui: &mut egui::Ui, lines: &[(&MeterDef, i32, String)], ty: Type) {
    if lines.is_empty() {
        ui.label(RichText::new(NEUTRAL).ty(ty).color(palette().ink_aside));
    }
    for (m, change, text) in lines {
        let mark = (arrow(*change), ink(m, *change));
        icons::icon_label(ui, mark, RichText::new(text), ty);
    }
}

/// How tall `text` is in `ty`, wrapped to `width`.
pub(super) fn text_height(ui: &egui::Ui, text: &str, ty: Type, width: f32) -> f32 {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), ty.font(), palette().ink, width);
    job.sections[0].format.line_height = ty.line_height();
    ui.painter().layout_job(job).size().y
}

/// How tall [`reasons`] is for `level` in `width`.
fn reasons_height(ui: &egui::Ui, game: &Game, level: &PolicyLevel, width: f32, ty: Type) -> f32 {
    // icon_label's mark and the gap after it.
    let ppp = ui.ctx().pixels_per_point();
    let mark =
        icons::ICON as f32 * icons::icon_px(ty.size() * 0.8, ppp) + (ty.size() * 0.3).round();
    let tall = |text: &str, width: f32| text_height(ui, text, ty, width);
    let lines = effect_lines(game, &level.drift, &level.why);
    if lines.is_empty() {
        return tall(NEUTRAL, width);
    }
    let gaps = (lines.len() - 1) as f32 * ui.spacing().item_spacing.y;
    let text: f32 = lines.iter().map(|(.., t)| tall(t, width - mark)).sum();
    text + gaps
}

pub(super) fn arrow(change: i32) -> Icon {
    if change < 0 { Icon::Down } else { Icon::Up }
}

/// Good or bad news for the meter, in the ink its arrows are drawn in.
pub(super) fn ink(m: &MeterDef, change: i32) -> egui::Color32 {
    if trend::good_news(m, change) {
        palette().ink_good
    } else {
        palette().ink_bad
    }
}

/// The same for words, which need a darker ink on this tan paper (#659).
fn word_ink(m: &MeterDef, change: i32) -> egui::Color32 {
    if trend::good_news(m, change) {
        palette().tan_good
    } else {
        palette().tan_bad
    }
}

/// The stepped slider: a notch per level, a hollow mark where the policy
/// stands now and a knob at `at`. Returns the level it was moved to.
fn slider(ui: &mut egui::Ui, p: &PolicyDef, at: usize, stands: usize) -> Option<usize> {
    // Not a Tab stop: the arrow keys work it (see `Draft::steer`), and a
    // focused widget would take them to move the focus.
    let (rect, r) = ui.allocate_exact_size(vec2(TRACK, TRACK_H), Sense::CLICK | Sense::DRAG);
    let r = r
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(
            p.levels
                .iter()
                .map(|l| l.name.as_str())
                .collect::<Vec<_>>()
                .join(" · "),
        );
    let top = p.levels.len() - 1;
    let (x0, x1) = (rect.left() + KNOB / 2.0, rect.right() - KNOB / 2.0);
    let step = (x1 - x0) / top.max(1) as f32;
    let moved = r
        .interact_pointer_pos()
        .filter(|_| r.clicked() || r.dragged())
        .map(|pos| nearest(pos.x - x0, step, top))
        .filter(|l| *l != at);
    let at = moved.unwrap_or(at);
    r.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), (at + 1) as f64, &p.name));
    let c = palette();
    let paint = ui.painter();
    let y = rect.center().y.round();
    let bar = |x: f32, w: f32, h: f32| Rect::from_center_size(pos2(x.round(), y), vec2(w, h));
    paint.rect_filled(
        Rect::from_x_y_ranges(x0..=x1, y - 2.0..=y + 2.0),
        0.0,
        c.ink_aside,
    );
    for i in 0..=top {
        paint.rect_filled(bar(x0 + step * i as f32, 2.0, 12.0), 0.0, c.ink_aside);
    }
    let here = bar(x0 + step * stands as f32, KNOB, 16.0);
    paint.rect_filled(here, 0.0, c.manila);
    paint.rect_stroke(
        here,
        0.0,
        Stroke::new(2.0, c.ink_aside),
        egui::StrokeKind::Inside,
    );
    let knob = bar(x0 + step * at as f32, KNOB, TRACK_H - 2.0);
    let fill = if r.hovered() || r.dragged() {
        c.gold
    } else {
        c.accent
    };
    paint.rect_filled(knob, 0.0, fill);
    paint.rect_stroke(
        knob,
        0.0,
        Stroke::new(2.0, c.outline),
        egui::StrokeKind::Inside,
    );
    moved
}

/// The level whose notch is nearest `x`, counted from the first notch.
fn nearest(x: f32, step: f32, top: usize) -> usize {
    ((x / step).round().max(0.0) as usize).min(top)
}

/// What the whole budget adds to every meter it can move, whichever levels
/// and project choice are picked, so the rows stay put.
fn year_ahead(ui: &mut egui::Ui, game: &Game, d: &Draft, hidden: bool, width: f32, packed: bool) {
    const WHAT: &str = "What this budget adds, on top of everything else that happens.";
    ui.label(
        RichText::new("THE YEAR AHEAD")
            .ty(Type::Label)
            .color(palette().ink_aside),
    )
    .on_hover_text(WHAT);
    if !packed {
        ui.label(RichText::new(WHAT).ty(Type::Small));
    }
    let ahead = d.year_ahead(game);
    let cell = width / ACROSS as f32;
    let line = Type::Body.line_height().unwrap_or(Type::Body.size() * 1.4);
    for row in touched(game).chunks(ACROSS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for m in row {
                let change = ahead.get(&m.id).copied().unwrap_or(0);
                ui.allocate_ui_with_layout(
                    vec2(cell, line),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(cell);
                        ui.label(RichText::new(&m.name).ty(Type::Body));
                        ui.add_space(6.0);
                        projection(ui, m, change, hidden, Type::Body);
                    },
                );
            }
        });
    }
}

/// A meter's projected change: arrows for its rough size, or the number.
pub(super) fn projection(ui: &mut egui::Ui, m: &MeterDef, change: i32, hidden: bool, ty: Type) {
    if change == 0 {
        ui.label(RichText::new("–").ty(ty).color(palette().ink_aside));
    } else if hidden {
        let (icon, n) = trend::arrows(change, true);
        for _ in 0..n {
            icons::icon(
                ui,
                icon.unwrap_or(Icon::Up),
                ink(m, change),
                ty.size() * 0.8,
            );
        }
    } else {
        let text = RichText::new(delta_text(change)).ty(ty);
        ui.label(text.color(word_ink(m, change)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Content;
    use std::sync::Arc;

    fn game(on: bool) -> Game {
        let dir = sim::find_content_dir().expect("content dir");
        let content = Content::load_dir(dir).expect("content loads");
        Game::new(Arc::new(content.with_policies(on)), 3)
    }

    #[test]
    fn it_opens_the_year_until_signed_and_never_when_switched_off() {
        let ctx = egui::Context::default();
        assert!(!budget_open(&ctx, &game(false)));
        let mut g = game(true);
        assert!(budget_open(&ctx, &g));
        // Left as it stands: the sheet goes away though nothing changed.
        let mut d = draft(&ctx, &g);
        d.done = true;
        crate::memory::game(&ctx).set(draft_id(), d);
        assert!(g.budget_due() && !budget_open(&ctx, &g));
        // Next year there is another one.
        for _ in 0..12 {
            if g.month() >= 12 {
                break;
            }
            g.choose(0).unwrap();
        }
        assert!(budget_open(&ctx, &g));
        // And a second game in the sitting starts with its own.
        crate::memory::new_game(&ctx);
        assert!(budget_open(&ctx, &game(true)));
    }

    #[test]
    fn the_keys_move_the_sliders_and_stop_at_the_ends() {
        let ctx = egui::Context::default();
        let g = game(true);
        let policies = g.content.policies();
        let mut d = draft(&ctx, &g);
        assert!(d.changes(&g).is_empty());
        let none = Keys::default();
        d.steer(policies, &[], none, 0);
        assert_eq!(d.row, None);
        d.steer(policies, &[], none, 1);
        assert_eq!((d.row, d.levels[0]), (Some(0), 3));
        for _ in 0..9 {
            d.steer(policies, &[], none, 1);
        }
        assert_eq!(d.levels[0], policies[0].levels.len() - 1);
        let down = Keys { step: 1, ..none };
        d.steer(policies, &[], down, -1);
        assert_eq!((d.row, d.levels[1]), (Some(1), 1));
        // Below the policies, the great project's choices.
        let moves = [None, Some(ProjectMove::Pause), Some(ProjectMove::Cancel)];
        let mut p = d.clone();
        p.row = Some(policies.len());
        p.steer(policies, &moves, none, 1);
        assert_eq!(p.project, Some(ProjectMove::Pause));
        assert_eq!(p.levels, d.levels);
        let want = vec![("tax".to_string(), 4), ("welfare".to_string(), 1)];
        assert_eq!(d.changes(&g), want);
        let year = |id: &str, level: usize| {
            let p = policies.iter().find(|p| p.id == id).unwrap();
            let l = &p.levels[level];
            l.drift["treasury"] * (4 / l.drift_every) as i32
        };
        let treasury = year("tax", 4) + year("welfare", 1);
        assert_eq!(d.year_ahead(&g).get("treasury"), Some(&treasury));
    }

    /// "The year ahead" used to leave out the great project on the same sheet
    /// (#654).
    #[test]
    fn the_year_ahead_counts_the_great_project() {
        let ctx = egui::Context::default();
        let projects = game(true).content.projects().to_vec();
        assert!(!projects.is_empty());
        let mut seen = BTreeSet::new();
        for def in projects {
            crate::memory::new_game(&ctx);
            let mut g = game(true);
            let project = def.id.clone();
            g.move_project(ProjectMove::Start { project }).unwrap();
            let mut paused = false;
            // Two sheets: one with the project under way, one with it paused.
            for _ in 0..2 {
                let year = g.month() / 12;
                while g.month() / 12 == year {
                    g.choose(0).unwrap();
                }
                let mut d = draft(&ctx, &g);
                let turns = 12 / g.content.world.game.months_per_turn;
                let policies = g.policy_drift(turns, &[]);
                let rows: Vec<&str> = touched(&g).iter().map(|m| m.id.as_str()).collect();
                for mv in super::super::projects::choices(&g) {
                    let want = match &mv {
                        Some(ProjectMove::Cancel) => &def.cancelled.effects,
                        Some(ProjectMove::Pause) => &def.paused.effects,
                        None if paused => &def.paused.effects,
                        _ => &def.cost,
                    };
                    seen.insert(format!("{mv:?}"));
                    d.project = mv;
                    let ahead = d.year_ahead(&g);
                    let at = |fx: &Effects, id: &str| fx.get(id).copied().unwrap_or(0);
                    for m in g.content.meters() {
                        let sum = at(&policies, &m.id) + at(want, &m.id);
                        assert_eq!(at(&ahead, &m.id), sum, "{}: {}", def.id, m.id);
                        let shown = rows.contains(&m.id.as_str());
                        assert!(shown || at(want, &m.id) == 0, "{} not listed", m.id);
                    }
                }
                if !paused {
                    g.move_project(ProjectMove::Pause).unwrap();
                    paused = true;
                }
            }
        }
        // Pay, Pause, Protect, Start again and Cancel.
        assert_eq!(seen.len(), 5, "{seen:?}");
    }

    /// Enter during the red box used to skip it and sign the budget behind it,
    /// before the player had seen it (#643).
    #[test]
    fn the_enter_that_skips_the_red_box_does_not_sign_the_budget() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(crate::style::BodyFont::default()));
        let g = game(true);
        let paper = egui::Id::unique("paper");
        // One frame of the desk, laid out as the game screen does it: the
        // year's budget waits for the red box.
        let frame = |time: f64, enter: bool| {
            let mut input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1280.0, 800.0),
                )),
                ..Default::default()
            };
            if enter {
                input.events.push(egui::Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
            let (mut shown, mut signed) = (false, false);
            let mut out = ctx.run_ui(input, |ui| {
                let keys = Keys::read(ui.ctx());
                let skip = keys != Keys::default();
                if super::super::red_box(ui, paper, 700.0, 700.0, skip, false, false) {
                    shown = true;
                    signed = budget_card(ui, &g, View::default(), keys).is_some();
                }
            });
            out.textures_delta.clear();
            (shown, signed)
        };
        assert_eq!(frame(10.0, false), (false, false));
        assert_eq!(frame(10.1, true), (false, false), "the box uses up Enter");
        assert_eq!(frame(10.2, false), (true, false), "the budget, unsigned");
        assert!(budget_open(&ctx, &g));
        assert_eq!(frame(10.3, true), (true, true), "a second Enter signs it");
        assert!(!budget_open(&ctx, &g));
    }

    #[test]
    fn a_draft_for_screenshots_is_checked() {
        let ctx = egui::Context::default();
        let g = game(true);
        assert!(draft_budget(&ctx, &g, "tax", 5).is_ok());
        assert_eq!(draft(&ctx, &g).levels[0], 4);
        assert!(draft_budget(&ctx, &g, "tax", 6).is_err());
        assert!(draft_budget(&ctx, &g, "tax", 0).is_err());
        assert!(draft_budget(&ctx, &g, "typo", 1).is_err());
    }

    #[test]
    fn a_click_picks_the_nearest_notch() {
        assert_eq!(nearest(-5.0, 40.0, 4), 0);
        assert_eq!(nearest(59.0, 40.0, 4), 1);
        assert_eq!(nearest(61.0, 40.0, 4), 2);
        assert_eq!(nearest(500.0, 40.0, 4), 4);
    }
}
