//! Political capital (#81): the row of pips in the top bar, and the button
//! on the chosen option's slip that spends some of it.

use super::dilemma::selection_key;
use crate::style::palette;
use crate::style::{self, Type, TypeExt};
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Vec2};
use sim::content::Choice;
use sim::{Game, Spend};

/// One pip, and the gap to the next.
const PIP: Vec2 = Vec2::new(4.0, 12.0);
const GAP: f32 = 2.0;
/// Changes listed when you hover over the pips.
const RECENT: usize = 4;
/// Width of the menu's text.
const MENU: f32 = 300.0;

/// The top bar's pips: one per point you can hold, lit for those in hand.
pub(crate) fn capital_pips(ui: &mut egui::Ui, game: &Game) {
    let cfg = &game.content.world.capital;
    let width = cfg.max as f32 * (PIP.x + GAP) - GAP;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, PIP.y), Sense::hover());
    for n in 0..cfg.max {
        let at = rect.min + Vec2::new(n as f32 * (PIP.x + GAP), 0.0);
        let color = if n < game.capital() {
            palette().gold
        } else {
            palette().muted.gamma_multiply(0.3)
        };
        ui.painter()
            .rect_filled(Rect::from_min_size(at, PIP), 0.0, color);
    }
    let mut tip = vec![format!(
        "Political capital: {} of {}. Pick an option and press Capital to spend \
         some on softening it. Winning elections, popular quarters and kept \
         promises earn more.",
        game.capital(),
        cfg.max
    )];
    let recent = game.state.capital_log.iter().rev().take(RECENT);
    for (n, c) in recent.enumerate() {
        if n == 0 {
            tip.push(String::new());
        }
        tip.push(format!("{:+} {}", c.delta, c.why));
    }
    resp.on_hover_text(tip.join("\n"));
}

fn spend_id(game: &Game, option: usize) -> egui::Id {
    selection_key(game).with(("spend", option))
}

/// What the player has set aside to spend on `option`, while it can still
/// be paid for.
pub(super) fn chosen_spend(ctx: &egui::Context, game: &Game, option: usize) -> Option<Spend> {
    crate::memory::game(ctx)
        .get::<Option<Spend>>(spend_id(game, option))
        .flatten()
        .filter(|s| game.can_spend(option, *s))
}

/// Set (or clear) what to spend on `option` of the pending dilemma.
pub(crate) fn set_spend(ctx: &egui::Context, game: &Game, option: usize, spend: Option<Spend>) {
    let id = spend_id(game, option);
    crate::memory::game(ctx).set(id, spend);
}

/// What can be spent on `option` now.
pub(super) fn open_to(game: &Game, option: usize) -> Vec<Spend> {
    Spend::ALL
        .into_iter()
        .filter(|s| game.can_spend(option, *s))
        .collect()
}

/// The capital key: on to the next thing to spend on, then back to nothing.
pub(super) fn cycle(ctx: &egui::Context, game: &Game, option: usize) {
    let open = open_to(game, option);
    let next = match chosen_spend(ctx, game, option) {
        None => open.first(),
        Some(s) => open
            .iter()
            .position(|o| *o == s)
            .and_then(|i| open.get(i + 1)),
    };
    set_spend(ctx, game, option, next.copied());
}

/// The button's words on the slip: what is set aside, or just its name.
fn label(game: &Game, spend: Option<Spend>) -> String {
    match spend {
        None => "Capital".to_string(),
        Some(s) => {
            let on = match s {
                Spend::Cabinet => "Cabinet",
                Spend::Faction => "Voters",
            };
            format!("{on} -{}", game.capital_cost(s))
        }
    }
}

/// Room on the slip for the button, drawn there; [`capital_menu`] makes it
/// work once the slip itself has taken its clicks. `None` when there is
/// nothing to spend on. It sits half-way up a row `height` tall, the faces
/// beside it.
pub(super) fn capital_button(
    ui: &mut egui::Ui,
    game: &Game,
    option: usize,
    height: f32,
) -> Option<Rect> {
    if open_to(game, option).is_empty() {
        return None;
    }
    let spend = chosen_spend(ui.ctx(), game, option);
    let ink = palette().ink;
    let galley =
        ui.painter()
            .layout_no_wrap(label(game, spend).to_uppercase(), Type::Label.font(), ink);
    let size = galley.size() + Vec2::new(12.0, 4.0);
    let room = Vec2::new(size.x, size.y.max(height));
    let (room, _) = ui.allocate_exact_size(room, Sense::hover());
    let rect = Rect::from_center_size(room.center(), size);
    let fill = if spend.is_some() {
        palette().gold
    } else {
        palette().manila_dark.gamma_multiply(0.35)
    };
    ui.painter().rect(
        rect,
        0.0,
        fill,
        Stroke::new(1.5, ink),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, ink);
    Some(rect)
}

/// The same button up beside Decide on the folder's tab, for slips too
/// narrow to hold it (#550), in the look of the buttons there.
pub(super) fn tab_button(ui: &mut egui::Ui, game: &Game, option: usize) -> Option<Rect> {
    if open_to(game, option).is_empty() {
        return None;
    }
    let spend = chosen_spend(ui.ctx(), game, option);
    let text = RichText::new(label(game, spend)).ty(Type::Label).strong();
    let (text, fill, edge) = if spend.is_some() {
        (text.color(palette().ink), palette().gold, palette().gold)
    } else {
        (
            text.color(palette().muted),
            palette().muted.gamma_multiply(0.12),
            palette().muted.gamma_multiply(0.7),
        )
    };
    let button = egui::Button::new(text)
        .fill(fill)
        .stroke(Stroke::new(1.5, edge))
        .sense(Sense::hover());
    Some(ui.add(button).rect)
}

/// The width of the button's longest words, so it keeps its place whatever
/// is set aside.
pub(super) fn widest_label(ui: &egui::Ui, game: &Game) -> f32 {
    [None, Some(Spend::Cabinet), Some(Spend::Faction)]
        .map(|s| super::dilemma::text_width(ui, &label(game, s)))
        .into_iter()
        .fold(0.0, f32::max)
}

/// The menu under the slip's button: the two ways to spend, and what each
/// does. `named` says which voters are hit hardest (with estimates on).
pub(super) fn capital_menu(
    ui: &mut egui::Ui,
    game: &Game,
    (option, c): (usize, &Choice),
    rect: Rect,
    named: bool,
) {
    let id = spend_id(game, option);
    let resp = ui
        .interact(rect, id.with("button"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            0.0,
            Stroke::new(1.5, palette().stamp),
            egui::StrokeKind::Outside,
        );
    }
    let now = chosen_spend(ui.ctx(), game, option);
    let menu = egui::Popup::menu(&resp)
        .width(MENU)
        .layout(egui::Layout::top_down(egui::Align::Min))
        .style(egui::style::StyleModifier::default());
    menu.show(|ui| {
        ui.set_width(MENU);
        ui.label(style::section_text("SPEND CAPITAL"));
        let words = |s: Spend| {
            let name = match s {
                Spend::Cabinet => "Calm the cabinet",
                Spend::Faction => "Shield the voters",
            };
            format!("{name}: {}", game.capital_cost(s))
        };
        let names = Spend::ALL.map(words);
        let width = style::button_group_width(ui, &[&names[0], &names[1]]);
        let button = |text: String| style::button(text).min_size(Vec2::new(width, 0.0));
        for spend in open_to(game, option) {
            let does = match spend {
                Spend::Cabinet => "Ministers lose only half as much confidence.".to_string(),
                Spend::Faction => {
                    let who = game.worst_hit(c).filter(|_| named);
                    let who = who.map_or("the voters it hurts most", |f| f.name.as_str());
                    format!("Halves the blow to {who}.")
                }
            };
            let on = now == Some(spend);
            if ui.add(button(words(spend)).selected(on)).clicked() {
                set_spend(ui.ctx(), game, option, Some(spend));
            }
            ui.label(RichText::new(does).ty(Type::Small));
        }
        if now.is_some() && ui.add(button("Keep it".to_string())).clicked() {
            set_spend(ui.ctx(), game, option, None);
        }
    });
    if !egui::Popup::is_any_open(ui.ctx()) {
        resp.on_hover_text(format!(
            "Spend political capital to soften this option. You have {}.",
            game.capital()
        ));
    }
}
