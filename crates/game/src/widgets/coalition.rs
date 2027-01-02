//! "Form a government": the card after a hung parliament. Pick partners
//! (each with its price), govern alone as a minority, or walk away.

use super::{View, changes_row_in};
use crate::keys::Keys;
use crate::lang;
use crate::style::{self, Type, TypeExt, button_group_width, palette};
use eframe::egui::{self, Align, Layout, RichText, Stroke, Vec2};
use sim::{Game, Government};

/// Returns the government the player settled on, once they confirm it.
pub(crate) fn coalition_card(
    ui: &mut egui::Ui,
    game: &Game,
    view: View,
    keys: Keys,
) -> Option<Government> {
    let count = game.forming_government()?;
    let content = &game.content;
    let offers = game.coalition_offers();
    // Kept per game: a second game in the same sitting starts with nobody
    // picked and the cursor unset (#500).
    let key = egui::Id::unique(("forming", game.state.turn));
    let mut picked: Vec<String> = crate::memory::game(ui.ctx()).get(key).unwrap_or_default();
    let toggle = |picked: &mut Vec<String>, id: &str| {
        if let Some(i) = picked.iter().position(|p| p == id) {
            picked.remove(i);
        } else {
            picked.push(id.to_string());
        }
    };
    if let Some(o) = keys.number.and_then(|n| offers.get(n.wrapping_sub(1))) {
        toggle(&mut picked, &o.party);
    }
    // Up and down (or a pad) walk a cursor over the partners and then the
    // buttons; Enter acts on it. Until it moves, Enter signs.
    let minority = game.minority_possible() && content.world.election.forming.is_some();
    let rows = Rows {
        offers: offers.len(),
        minority,
    };
    let cursor_key = key.with("cursor");
    let mut cursor: Option<usize> = crate::memory::game(ui.ctx()).get(cursor_key).flatten();
    if keys.step != 0 {
        let all: Vec<usize> = (0..rows.len()).collect();
        let step = Keys {
            step: keys.step,
            ..Keys::default()
        };
        cursor = crate::keys::select(&all, cursor, step);
        crate::memory::game(ui.ctx()).set(cursor_key, cursor);
    }
    let row = cursor.map(|c| rows.row(c));
    if keys.confirm
        && let Some(Row::Offer(i)) = row
    {
        toggle(&mut picked, &offers[i].party);
    }
    let confirm_on = |r: Row| keys.confirm && row.is_none_or(|c| c == r);
    let mine = count.yours().seats;
    let seats = mine
        + offers
            .iter()
            .filter(|o| picked.contains(&o.party))
            .map(|o| o.seats)
            .sum::<u32>();
    let party = &content.world.election.party;
    let mut chosen = None;
    // Large text on a short window packs the card tighter still (#488).
    let tight = view.compact && crate::style::large_text();

    let margin = if view.compact { 14.0 } else { 28.0 };
    let key_hint = |ui: &mut egui::Ui| {
        ui.label(
            RichText::new(lang::fill(
                "coalition.hint",
                &[
                    ("last", &offers.len()),
                    (
                        "move",
                        &crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Move),
                    ),
                    (
                        "confirm",
                        &crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm),
                    ),
                    (
                        "menu",
                        &crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Back),
                    ),
                ],
            ))
            .ty(Type::Small)
            .color(palette().muted.gamma_multiply(0.8)),
        );
    };
    super::card_sized(ui, super::DILEMMA_WIDTH, margin, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang::t("coalition.title"))
                    .ty(Type::Heading)
                    .color(palette().accent),
            );
            // The keys go up beside the heading, a line less at the bottom.
            if tight {
                ui.with_layout(Layout::right_to_left(Align::Center), key_hint);
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(lang::fill(
                "coalition.about",
                &[
                    ("party", &party),
                    ("seats", &mine),
                    ("total", &count.total_seats),
                    ("needed", &count.majority),
                ],
            ))
            .ty(Type::Body),
        );
        ui.add_space(8.0);
        seat_bar(ui, mine, seats, count.majority, count.total_seats);
        ui.add_space(8.0);

        // Short windows set the offers two abreast, so the buttons under
        // them stay on screen (#480).
        let abreast = if view.compact { 2 } else { 1 };
        let mut offer = |ui: &mut egui::Ui, n: usize, o: &sim::Offer| {
            let on = picked.contains(&o.party);
            let stroke = if row == Some(Row::Offer(n)) {
                Stroke::new(3.0, palette().text)
            } else if on {
                Stroke::new(2.0, palette().accent)
            } else {
                Stroke::new(1.0, palette().muted.gamma_multiply(0.5))
            };
            let row = egui::Frame::new()
                .stroke(stroke)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let mut tick = on;
                        if crate::widgets::icons::checkbox(ui, &mut tick, "").changed() {
                            toggle(&mut picked, &o.party);
                        }
                        ui.label(
                            RichText::new(lang::fill(
                                "coalition.partner",
                                &[("n", &(n + 1)), ("party", &o.name), ("seats", &o.seats)],
                            ))
                            .ty(Type::Label)
                            .strong(),
                        );
                        if !o.willing {
                            ui.label(
                                RichText::new(lang::t("coalition.costs_more"))
                                    .ty(Type::Small)
                                    .color(palette().bad),
                            )
                            .on_hover_text(lang::t("coalition.costs_more_hint"));
                        }
                    });
                    // A seat in the deal names who would sit at your table (#385).
                    let ask = match &o.minister {
                        Some((name, role)) => lang::fill(
                            "coalition.minister",
                            &[
                                ("ask", &o.ask),
                                ("name", &name),
                                ("party", &o.name),
                                ("role", &role),
                            ],
                        ),
                        None => o.ask.clone(),
                    };
                    let size = if tight { Type::Small } else { Type::Body };
                    // Not justified, as columns set text: the gaps it opens
                    // between words are hard to read.
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.label(RichText::new(ask).ty(size));
                    });
                    changes_row_in(
                        ui,
                        content,
                        &o.effects,
                        view.hidden_stats,
                        (palette().good, palette().bad),
                    );
                });
            if row.response.interact(egui::Sense::click()).clicked() {
                toggle(&mut picked, &o.party);
            }
        };
        for (r, pair) in offers.chunks(abreast).enumerate() {
            if abreast == 1 {
                offer(ui, r, &pair[0]);
            } else {
                ui.columns(abreast, |cols| {
                    for (i, o) in pair.iter().enumerate() {
                        offer(&mut cols[i], r * abreast + i, o);
                    }
                });
            }
            ui.add_space(4.0);
        }

        ui.add_space(6.0);
        let names: Vec<&str> = offers
            .iter()
            .filter(|o| picked.contains(&o.party))
            .map(|o| o.name.as_str())
            .collect();
        let ready = !names.is_empty() && seats >= count.majority;
        // One width for the three, unless a deal's names need more (#495).
        let width = button_group_width(
            ui,
            &[
                lang::t("coalition.pick"),
                lang::t("coalition.alone"),
                lang::t("coalition.refuse"),
                lang::t("coalition.refuse_sure"),
            ],
        );
        let sized = |ui: &egui::Ui, b: egui::Button<'static>| {
            b.min_size(Vec2::new(width.min(ui.available_width()), 0.0))
        };
        let sign = |ui: &mut egui::Ui| {
            let label = if names.is_empty() {
                lang::t("coalition.pick").to_string()
            } else if ready {
                lang::fill(
                    "coalition.sign",
                    &[
                        ("parties", &names.join(lang::t("common.and_between"))),
                        ("seats", &seats),
                    ],
                )
            } else {
                lang::fill(
                    "coalition.short",
                    &[("seats", &seats), ("short", &(count.majority - seats))],
                )
            };
            let button = sized(ui, style::button(label))
                .fill(
                    palette()
                        .accent
                        .gamma_multiply(if ready { 0.35 } else { 0.1 }),
                )
                .stroke(Stroke::new(1.5, palette().accent))
                .selected(row == Some(Row::Sign));
            let clicked = ui.add_enabled(ready, button).clicked();
            (clicked || (ready && confirm_on(Row::Sign))).then(|| Government::Coalition {
                partners: picked.clone(),
            })
        };
        let alone = |ui: &mut egui::Ui| {
            let f = content.world.election.forming.as_ref()?;
            let ask = f.minority.ask.as_str();
            let button = sized(ui, style::button(lang::t("coalition.alone")))
                .selected(row == Some(Row::Minority));
            let clicked = ui.add(button).on_hover_text(ask).clicked();
            ui.label(RichText::new(ask).ty(Type::Small).color(palette().muted));
            centred(ui, key.with("minority-effects"), |ui| {
                changes_row_in(
                    ui,
                    content,
                    &f.minority.effects,
                    view.hidden_stats,
                    (palette().good, palette().bad),
                );
            });
            (clicked || (row == Some(Row::Minority) && keys.confirm))
                .then_some(Government::Minority)
        };
        let refuse = |ui: &mut egui::Ui| {
            let sure_key = key.with("refuse");
            let sure: bool = crate::memory::game(ui.ctx()).get(sure_key).unwrap_or(false);
            let text = if sure {
                lang::t("coalition.refuse_sure")
            } else {
                lang::t("coalition.refuse")
            };
            let button = sized(ui, style::button(text)).selected(row == Some(Row::Refuse));
            if !(ui.add(button).clicked() || (row == Some(Row::Refuse) && keys.confirm)) {
                return None;
            }
            if !sure {
                crate::memory::game(ui.ctx()).set(sure_key, true);
            }
            sure.then_some(Government::Opposition)
        };
        if tight && minority {
            // Signing and refusing on the left, governing alone and its
            // price on the right (#488).
            ui.columns(2, |cols| {
                let [left, right] = cols else { return };
                left.vertical_centered(|ui| {
                    chosen = sign(ui);
                    ui.add_space(4.0);
                    chosen = chosen.take().or(refuse(ui));
                });
                right.vertical_centered(|ui| chosen = chosen.take().or(alone(ui)));
            });
        } else {
            ui.vertical_centered(|ui| {
                chosen = sign(ui);
                if minority {
                    ui.add_space(8.0);
                    chosen = chosen.take().or(alone(ui));
                }
                ui.add_space(8.0);
                chosen = chosen.take().or(refuse(ui));
            });
        }
        if !tight {
            ui.add_space(4.0);
            ui.vertical_centered(key_hint);
        }
    });

    crate::memory::game(ui.ctx()).set(key, picked);
    chosen
}

/// Centres a row of small widgets, by its width on the last frame.
fn centred(ui: &mut egui::Ui, id: egui::Id, add: impl FnOnce(&mut egui::Ui)) {
    let last: f32 = crate::memory::game(ui.ctx()).get(id).unwrap_or(0.0);
    let room = ui.available_width();
    let used = ui
        .horizontal(|ui| {
            ui.add_space(((room - last) / 2.0).max(0.0));
            ui.scope(add).response.rect.width()
        })
        .inner;
    if (used - last).abs() > 0.5 {
        crate::memory::game(ui.ctx()).set(id, used);
        ui.ctx().request_repaint();
    }
}

/// What the cursor can rest on, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Offer(usize),
    Sign,
    Minority,
    Refuse,
}

/// The card's rows: every offer, Sign, Minority when it is on offer, and
/// Refuse.
#[derive(Clone, Copy)]
struct Rows {
    offers: usize,
    minority: bool,
}

impl Rows {
    fn len(self) -> usize {
        self.offers + 2 + usize::from(self.minority)
    }

    fn row(self, n: usize) -> Row {
        match n.checked_sub(self.offers) {
            None => Row::Offer(n),
            Some(0) => Row::Sign,
            Some(1) if self.minority => Row::Minority,
            Some(_) => Row::Refuse,
        }
    }
}

/// Your seats, your partners' on top, and a mark at the majority line.
fn seat_bar(ui: &mut egui::Ui, mine: u32, with: u32, majority: u32, total: u32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), egui::Sense::hover());
    let p = ui.painter();
    let x = |s: u32| rect.left() + rect.width() * s as f32 / total.max(1) as f32;
    p.rect_filled(rect, 0.0, palette().muted.gamma_multiply(0.25));
    let ours = egui::Rect::from_min_max(rect.min, egui::pos2(x(mine), rect.bottom()));
    p.rect_filled(ours, 0.0, palette().accent);
    let theirs = egui::Rect::from_min_max(
        egui::pos2(x(mine), rect.top()),
        egui::pos2(x(with.min(total)), rect.bottom()),
    );
    p.rect_filled(theirs, 0.0, palette().accent.gamma_multiply(0.5));
    let m = x(majority);
    let line_color = if with >= majority {
        palette().good
    } else {
        palette().bad
    };
    p.line_segment(
        [
            egui::pos2(m, rect.top() - 3.0),
            egui::pos2(m, rect.bottom() + 3.0),
        ],
        Stroke::new(2.0, line_color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_run_offers_then_buttons() {
        let r = Rows {
            offers: 2,
            minority: true,
        };
        assert_eq!(r.len(), 5);
        let all: Vec<Row> = (0..r.len()).map(|n| r.row(n)).collect();
        assert_eq!(
            all,
            [
                Row::Offer(0),
                Row::Offer(1),
                Row::Sign,
                Row::Minority,
                Row::Refuse
            ]
        );
        let r = Rows {
            offers: 1,
            minority: false,
        };
        assert_eq!(r.len(), 3);
        assert_eq!(r.row(2), Row::Refuse);
    }
    #[test]
    fn a_second_game_forms_its_government_from_a_clean_card() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let press = |game: &Game, keys: Keys| {
            let mut chosen = None;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                chosen = coalition_card(ui, game, View::default(), keys);
            });
            out.textures_delta.clear();
            chosen
        };
        let number = |n: usize| Keys {
            number: Some(n),
            ..Keys::default()
        };
        let up = Keys {
            step: -1,
            ..Keys::default()
        };
        let confirm = Keys {
            confirm: true,
            ..Keys::default()
        };
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let hung = |seed: u64| {
            let mut g = Game::new(content.clone(), seed);
            while !g.is_over() && g.forming_government().is_none() && g.state.turn < 13 {
                g.choose(0).expect("choice");
            }
            g.forming_government().is_some().then_some(g)
        };
        let (seed, first) = (0..40)
            .find_map(|seed| Some((seed, hung(seed)?)))
            .expect("a seed reaches a hung parliament");
        // The same hung parliament on the same turn, in other games.
        let another = || {
            crate::memory::new_game(&ctx);
            hung(seed).expect("the same path again")
        };

        // Every partner picked: Enter signs.
        for n in 1..=first.coalition_offers().len() {
            assert_eq!(press(&first, number(n)), None);
        }
        assert!(matches!(
            press(&first, confirm),
            Some(Government::Coalition { .. })
        ));
        // The next game has nobody picked, so Enter has nothing to sign.
        let second = another();
        assert_eq!(press(&second, confirm), None);

        // Up from the top lands on Refuse, which asks twice.
        press(&second, up);
        assert_eq!(press(&second, confirm), None);
        assert_eq!(press(&second, confirm), Some(Government::Opposition));
        // The cursor and the first ask don't carry over either.
        let third = another();
        assert_eq!(press(&third, confirm), None);
        press(&third, up);
        assert_eq!(press(&third, confirm), None);
    }
}
