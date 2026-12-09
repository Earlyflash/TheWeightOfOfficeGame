//! The main game screen: top bar, side panels and the central card.

use super::game_over::game_over_card;
use super::office_scene;
use super::outside;
use crate::daylight;
use crate::fit::ShowFit;
use crate::keys::Keys;
use crate::style::{ACCENT, palette};
use crate::style::{Type, TypeExt};
use crate::widgets::{
    CARD_WIDTH, DILEMMA_WIDTH, Decision, Outlook, View, YOUR_MARK, calendar, coalition_card,
    dilemma_card, election_night, log_panel, meters_panel, motion, notebook_frame, polls_section,
    press_section, red_box, report_card, reshuffle_section, swingometer, vote_word,
};
use crate::{LeaderApp, Screen};
use eframe::egui::{self, RichText};
use std::sync::Arc;

impl LeaderApp {
    pub(crate) fn game_screen(&mut self, ui: &mut egui::Ui, keys: Keys) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if let Screen::Calendar(from) = self.screen {
            let still = self.view.still;
            let calm = self.view.reduced_motion;
            let mut on = false;
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(palette().night))
                .show(ui, |ui| {
                    on = calendar(ui, game, from, keys.confirm, still, calm);
                });
            if on {
                self.screen = Screen::Playing;
            }
            return;
        }
        if matches!(self.screen, Screen::Election) {
            let over = game.is_over();
            let el = game.state.elections.last().cloned();
            let mut on = el.is_none();
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(palette().night).inner_margin(24))
                .show(ui, |ui| {
                    if let Some(el) = &el {
                        on = election_night(ui, game, el, keys.confirm, over);
                    }
                });
            if on {
                self.screen = if over {
                    Screen::Over
                } else {
                    after_turn(self.shown_turn, game)
                };
                self.autosave();
            }
            return;
        }
        let content = Arc::clone(&game.content);
        let cfg = &content.world.game;

        egui::Panel::top("top").show(ui, |ui| {
            crate::style::chrome_ui(ui);
            ui.add_space(6.0);
            // At large text sizes the bar doesn't fit on one line: the
            // settings and the vote outlook move to a second row.
            let narrow = ui.available_width() < TOP_BAR_ONE_ROW;
            let view = &mut self.view;
            let mut right = |ui: &mut egui::Ui| {
                ui.checkbox(&mut view.classic, "Classic").on_hover_text(
                    "Plain panels instead of the office, folder, notebook and gauges",
                );
                ui.checkbox(&mut view.chronicle, "Chronicle")
                    .on_hover_text("Show the log of past events on the right");
                ui.checkbox(&mut view.hidden_stats, "Hidden stats")
                    .on_hover_text("Words and rough bars instead of exact numbers");
                ui.checkbox(&mut view.estimates, "Advisor estimates");
                ui.separator();
                // Right to left: the words, then the swingometer.
                let now = game.projected_election(0.0);
                let outlook = Outlook::of(game);
                let hidden = view.hidden_stats;
                let (reading, needle) = if hidden {
                    let word = vote_word(game);
                    let needle = match word {
                        "ahead" => 0.8,
                        "behind" => 0.2,
                        _ => 0.5,
                    };
                    (word.to_string(), needle)
                } else {
                    (format!("{:.0}%", outlook.chance), outlook.needle())
                };
                let color = if outlook.chance >= 50.0 {
                    palette().good
                } else {
                    palette().bad
                };
                let mut why = vec![if hidden {
                    "Whether you would keep office if the country voted now, \
                     allowing for how far the vote could still swing."
                        .to_string()
                } else {
                    format!(
                        "{:.0}% chance of keeping office: the share of swings up to \
                         {:.0} points either way (the campaign plus {} {} still to \
                         play) in which you could govern. The needle shows {} seats \
                         against the {} needed; the line at the top is a majority.",
                        outlook.chance,
                        outlook.spread,
                        outlook.turns_left,
                        plural_turns(&cfg.turn_label, outlook.turns_left),
                        outlook.seats,
                        outlook.majority
                    )
                }];
                if !hidden {
                    why.push(String::new());
                    why.push(format!(
                        "If the election were held now: {:.1}% of the vote.",
                        now.yours().votes
                    ));
                    why.extend(now.explain(&game.content));
                }
                let promises = game.promises();
                if !promises.is_empty() {
                    why.push(String::new());
                    why.push("Your campaign promises (break one and its voters remember):".into());
                    why.extend(promises.iter().map(|p| format!("• {}", p.name)));
                }
                let why = why.join("\n");
                ui.label(
                    RichText::new(reading)
                        .chrome(Type::Body)
                        .strong()
                        .color(color),
                )
                .on_hover_text(&why);
                swingometer(ui, needle).on_hover_text(&why);
                ui.label(RichText::new("Re-election chance").chrome(Type::Body))
                    .on_hover_text(&why);
                ui.separator();
                // Spell it out on the first turn; after that the mark is enough.
                let party = &content.world.election.party;
                let text = if game.state.turn == 0 {
                    format!("{YOUR_MARK} Your party: {party}")
                } else {
                    format!("{YOUR_MARK} {party}")
                };
                ui.label(RichText::new(text).chrome(Type::Body).color(ACCENT))
                    .on_hover_text(format!("You lead the {party}."));
            };
            let rtl = egui::Layout::right_to_left(egui::Align::Center);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&cfg.title).ty(Type::Label).color(ACCENT));
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Term {} of {} · {}",
                        game.term().min(cfg.terms),
                        cfg.terms,
                        game.date_label()
                    ))
                    .chrome(Type::Body),
                )
                .on_hover_text(format!(
                    "{} {} of {} in this term",
                    cfg.turn_label,
                    game.turn_in_term(),
                    cfg.turns_per_term
                ));
                if !narrow {
                    ui.with_layout(rtl, &mut right);
                }
            });
            if narrow {
                ui.add_space(4.0);
                ui.horizontal(|ui| ui.with_layout(rtl, &mut right));
            }
            ui.add_space(6.0);
        });

        let view = View {
            // Countdowns stop while the game is paused, the phone is up or
            // you are leafing through the in-tray.
            paused: self.pause.open || self.view.phone || self.view.tray,
            ..self.view
        };
        if egui::Panel::left("meters")
            .exact_size(250.0)
            .show(ui, |ui| {
                meters_panel(ui, game, view.hidden_stats, view.classic, view.briefed)
            })
            .inner
        {
            self.view.phone = !self.view.phone;
        }

        if view.chronicle {
            let mut panel = egui::Panel::right("log").exact_size(280.0);
            if !view.classic {
                panel = panel.frame(notebook_frame());
            }
            panel.show(ui, |ui| {
                log_panel(ui, game, view.hidden_stats, !view.classic)
            });
        }

        let portraits = &mut self.portraits;
        let shown_turn = &mut self.shown_turn;
        let mut next: Option<Screen> = None;
        let mut phone = egui::Rect::NOTHING;
        let mut tray = egui::Rect::NOTHING;
        let mut desk_top = f32::INFINITY;
        egui::CentralPanel::default().show(ui, |ui| {
            // The dilemma card is wider than the report and game-over cards.
            let card = match self.screen {
                Screen::Playing => DILEMMA_WIDTH,
                _ => CARD_WIDTH,
            };
            // The hour this turn is played at lights the office (#213).
            let report = match &self.screen {
                Screen::Report(r) => Some(r.as_ref()),
                _ => None,
            };
            daylight::set(daylight::Light::of(game, report));
            // The classic layout has no office, so no phone to pick up.
            if !view.classic {
                let desk = office_scene::draw(
                    ui.painter(),
                    ui.clip_rect(),
                    card,
                    game.in_tray().len(),
                    outside::Outside::of(game),
                );
                phone = desk.phone;
                tray = desk.tray;
                desk_top = desk.top;
            }
            egui::ScrollArea::vertical().show_fit(ui, "main panel", |ui| {
                ui.add_space(10.0);
                match &self.screen {
                    Screen::Playing if game.forming_government().is_some() => {
                        let formed =
                            coalition_card(ui, game, view, keys).map(|g| game.form_government(g));
                        if let Some(Ok(report)) = formed {
                            next = Some(Screen::Report(Box::new(report)));
                        }
                    }
                    // Each new paper comes out of the red box first (#212).
                    Screen::Playing
                        if !view.classic
                            && !red_box(
                                ui,
                                paper_id(game),
                                DILEMMA_WIDTH,
                                desk_top,
                                keys != Keys::default() || any_key(ui.ctx()),
                                view.still,
                                view.reduced_motion,
                            ) => {}
                    Screen::Playing => {
                        *shown_turn = game.state.turn;
                        // On the classic desk, with no red box, a new paper
                        // fades in like a file put down in front of you (#62).
                        let decided = ui
                            .scope(|ui| {
                                if view.classic {
                                    let id = paper_id(game);
                                    ui.set_opacity(motion::arrival(ui.ctx(), "paper", id));
                                }
                                dilemma_card(ui, game, portraits, view, keys)
                            })
                            .inner
                            .map(|d| match d {
                                Decision::Choose(i) => game.choose(i),
                                Decision::Defer => game.defer(),
                                Decision::TimeOut => game.time_out(),
                            });
                        if let Some(Ok(report)) = decided {
                            next = Some(Screen::Report(Box::new(report)));
                        }
                    }
                    Screen::Report(report) => {
                        let card = report_card(
                            ui,
                            game,
                            portraits,
                            report,
                            view.hidden_stats,
                            view.still || view.reduced_motion,
                        );
                        let night = report.election.as_ref().is_some_and(|e| e.count.is_some());
                        if card || keys.confirm {
                            next = Some(if night {
                                Screen::Election
                            } else if game.is_over() {
                                Screen::Over
                            } else {
                                after_turn(*shown_turn, game)
                            });
                        }
                    }
                    Screen::Over if game_over_card(ui, game, view.briefed) | keys.confirm => {
                        next = Some(Screen::Title);
                    }
                    _ => {}
                }
            });
            // Registered after the card so it wins where the card's edge
            // overlaps the handset; only the part you can see matters.
            if phone.is_positive() {
                let line = ui
                    .interact(phone, egui::Id::unique("desk-phone"), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Ring the pollsters or the papers");
                if line.hovered() {
                    office_scene::highlight(ui.painter(), phone);
                }
                if line.clicked() {
                    self.view.phone = !self.view.phone;
                }
            }
            if tray.is_positive() {
                let waiting = game.in_tray().len();
                let hover = match waiting {
                    0 => "The in-tray: nothing put off".to_string(),
                    1 => "The in-tray: 1 paper you slept on".to_string(),
                    n => format!("The in-tray: {n} papers you slept on"),
                };
                let tray_line = ui
                    .interact(tray, egui::Id::unique("desk-tray"), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(hover);
                if tray_line.hovered() {
                    office_scene::highlight(ui.painter(), tray);
                }
                if tray_line.clicked() {
                    self.view.tray = !self.view.tray;
                }
            }
        });
        // Without the desk (classic layout) the window opens by the meters.
        let anchor = if phone.is_positive() {
            phone.left_top() + egui::vec2(0.0, -8.0)
        } else {
            ui.ctx().content_rect().left_bottom() + egui::vec2(260.0, -24.0)
        };

        // The pollsters' line: commission a poll and read the latest one.
        let mut open = self.view.phone;
        let mut asked = None;
        let mut pressed = None;
        let mut sacked = None;
        egui::Window::new("The phone")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(260.0)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .default_pos(anchor)
            .show(ui.ctx(), |ui| {
                asked = polls_section(ui, game);
                // Between dilemmas only: a move is made before the decision.
                if matches!(self.screen, Screen::Playing) {
                    ui.separator();
                    pressed = press_section(ui, game);
                    ui.separator();
                    sacked = reshuffle_section(ui, game);
                }
            });
        self.view.phone = open;

        // The in-tray: what you put off, and when it lands on the desk again.
        if tray.is_positive() {
            let mut open = self.view.tray;
            egui::Window::new("The in-tray")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(260.0)
                .pivot(egui::Align2::RIGHT_BOTTOM)
                .default_pos(tray.right_top() + egui::vec2(0.0, -8.0))
                .show(ui.ctx(), |ui| in_tray_section(ui, game));
            self.view.tray = open;
        } else {
            self.view.tray = false;
        }
        // Polls take no turn; save straight away so a reload can't reroll.
        let polled = asked.is_some_and(|tier| game.commission_poll(&tier).is_ok());
        let moved = pressed.is_some_and(|(m, p)| game.press_move(&m, &p).is_ok());
        let reshuffled = sacked.is_some_and(|id| game.reshuffle(&id).is_ok());
        if (polled || moved || reshuffled) && next.is_none() {
            self.autosave();
        }
        if let Some(s) = next {
            // A choice was made (or the game ended): keep the save current.
            let to_title = matches!(s, Screen::Title);
            self.screen = s;
            self.autosave();
            if to_title {
                self.refresh_save_slot();
            }
        }
    }
}

/// The in-tray window's contents: each put-off dilemma and when it is back.
fn in_tray_section(ui: &mut egui::Ui, game: &sim::Game) {
    let tray = game.in_tray();
    if tray.is_empty() {
        ui.label("Nothing here. Papers you sleep on wait in this tray until they come back.");
        return;
    }
    ui.label(
        "Papers you slept on. Each comes back with its losses grown, and can't be put off again.",
    );
    ui.add_space(4.0);
    let label = &game.content.world.game.turn_label;
    for (d, due) in tray {
        let when = match due.saturating_sub(game.state.turn) {
            0 => "back any time now".to_string(),
            n => format!("back in {n} {}", plural_turns(label, n)),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&d.title).strong());
            ui.label(RichText::new(format!("({when})")).weak());
        });
    }
}

/// Where the game goes once a turn's paper has been read: the calendar
/// when the clock has moved since the last dilemma, else straight on.
fn after_turn(shown: u32, game: &sim::Game) -> Screen {
    if game.state.turn > shown {
        Screen::Calendar(shown)
    } else {
        Screen::Playing
    }
}

/// Names the paper on the desk, so the red box opens once for each.
fn paper_id(game: &sim::Game) -> egui::Id {
    let id = game.current_dilemma().map(|d| d.id.as_str()).unwrap_or("");
    egui::Id::unique(("red_box", game.state.turn, id))
}

/// Any key but Esc (the pause menu) pressed this frame.
fn any_key(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, .. } if *key != egui::Key::Escape)
        })
    })
}

/// "quarter" or "quarters" from the content's turn label.
fn plural_turns(label: &str, n: u32) -> String {
    let word = label.to_lowercase();
    if n == 1 { word } else { format!("{word}s") }
}

/// Below this width (in points) the top bar takes two rows.
const TOP_BAR_ONE_ROW: f32 = 1200.0;
