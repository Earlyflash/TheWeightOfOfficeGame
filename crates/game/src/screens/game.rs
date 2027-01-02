//! The main game screen: top bar, side panels and the central card.

use super::game_over::{OverChoice, game_over_card};
use super::hardest;
use super::office_scene;
use super::outside;
use super::scenery;
use crate::daylight;
use crate::fit::ShowFit;
use crate::keys::Keys;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::{
    CARD_WIDTH, DILEMMA_WIDTH, Decision, MetersAsk, Outlook, ReportView, ReshuffleAsk, View,
    calendar, coalition_card, dilemma_card, election_night, log_panel, meters_panel, motion,
    notebook_frame, polls_section, press_section, red_box, report_card, reshuffle_section,
    swingometer, vote_word, vote_word_look, your_mark,
};
use crate::{LeaderApp, Screen};
use eframe::egui::{self, RichText};
use std::sync::Arc;

impl LeaderApp {
    pub(crate) fn game_screen(&mut self, ui: &mut egui::Ui, mut keys: Keys) {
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
        // The crisis folder (#570) opens and shuts from the keyboard, and
        // while it is open the keys don't reach the paper under it.
        let on_file = matches!(self.screen, Screen::Playing) && game.crisis().is_some();
        if !on_file {
            self.view.crisis = false;
        } else if self.view.crisis {
            self.view.crisis = !keys.crisis && !keys.confirm;
            keys = Keys::default();
        } else if keys.crisis {
            self.view.crisis = true;
        }
        let content = Arc::clone(&game.content);
        let cfg = &content.world.game;

        // Outside the classic layout the bar is a wooden strip with a brass
        // rail and the column a leather blotter (#184).
        let dressed = !self.view.classic;
        let mut top = egui::Panel::top("top");
        if dressed {
            top = top.frame(scenery::top_bar_frame(ui.style()));
        }
        let window_h = ui.ctx().content_rect().height();
        let ppp = ui.ctx().pixels_per_point();
        let bar = top.show(ui, |ui| {
            // A slot under the widgets for the strip, filled in once the
            // bar's height is known.
            let slot = (ui.layer_id(), ui.painter().add(egui::Shape::Noop));
            crate::style::chrome_ui(ui);
            ui.add_space(6.0);
            // When the bar doesn't fit on one line (a long date late in a
            // run) the "Re-election chance" words drop first; if it still
            // doesn't fit (large text, a narrow window) the menu button and the
            // vote outlook move to a second row. Their widths are measured
            // on the previous frame (#299).
            let right_id = egui::Id::unique("top-bar-right-width");
            let measured: Option<TopBarWidths> = crate::memory::sitting(ui.ctx()).get(right_id);
            let narrow_id = egui::Id::unique("top-bar-two-rows");
            let was_narrow = crate::memory::sitting(ui.ctx())
                .get(narrow_id)
                .unwrap_or(false);
            let full_width = ui.available_width();
            let view = &mut self.view;
            let over = matches!(self.screen, Screen::Over);
            let mut open_menu = false;
            let mut right = |ui: &mut egui::Ui, compact: bool| -> f32 {
                // The view settings (classic, chronicle, hidden stats,
                // estimates) live in Options; this opens the pause menu
                // for mouse players, as Esc does (#190).
                // Every item centres on the swingometer's height, so the
                // reading placed before it sits on the same line as the
                // words placed after it (#374).
                ui.set_min_height(crate::widgets::SWING.y);
                // Slim padding keeps the bar as tall as the text beside it.
                let menu = ui.scope(|ui| {
                    ui.spacing_mut().button_padding.y = 0.0;
                    ui.add(crate::style::button(lang::t("desk.top.menu")))
                });
                if menu
                    .inner
                    .on_hover_text(lang::t("desk.top.menu_hint"))
                    .clicked()
                {
                    open_menu = true;
                }
                ui.separator();
                // Once the game is over there is no re-election left to win
                // (#641). The final report still shows it: hiding it there
                // would give the ending away.
                let words = if over {
                    0.0
                } else {
                    let words = reelection_chance(ui, game, view.hidden_stats, compact);
                    ui.separator();
                    words
                };
                if content.world.capital.max > 0 {
                    crate::widgets::capital_pips(ui, game);
                    ui.separator();
                }
                // Spell it out on the first turn; after that the mark is enough.
                let party = &content.world.election.party;
                let text = if game.state.turn == 0 {
                    lang::fill("desk.top.your_party", &[("party", &party)])
                } else {
                    party.clone()
                };
                let hover = match content.leader.as_ref().filter(|l| !l.name.is_empty()) {
                    Some(l) => lang::fill(
                        "desk.top.you_are",
                        &[
                            ("title", &content.world.game.leader_title),
                            ("name", &l.name),
                            ("party", &party),
                        ],
                    ),
                    None => lang::fill("desk.top.you_lead", &[("party", &party)]),
                };
                // Right to left: the label first puts the star before it.
                ui.label(
                    RichText::new(text.to_uppercase())
                        .chrome(Type::Label)
                        .color(palette().accent),
                )
                .on_hover_text(&hover);
                your_mark(ui, palette().accent, Type::Label).on_hover_text(hover);
                words
            };
            let rtl = egui::Layout::right_to_left(egui::Align::Center);
            let mut draw_right = |ui: &mut egui::Ui, compact: bool| {
                let (width, words) = ui
                    .with_layout(rtl, |ui| {
                        let words = right(ui, compact);
                        (ui.min_rect().width(), words)
                    })
                    .inner;
                // Compact leaves the words out, so keep their last width. A
                // finished game has none to leave out.
                let compact = compact && !over;
                let words = match (compact, measured) {
                    (true, Some(m)) => m.words,
                    _ => words,
                };
                let now = TopBarWidths {
                    full: if compact { width + words } else { width },
                    words,
                };
                if measured.is_none_or(|m| !m.same(now)) {
                    crate::memory::sitting(ui.ctx()).set(right_id, now);
                    ui.ctx().request_repaint();
                }
            };
            let narrow = ui
                .horizontal(|ui| {
                    // As tall as the right-hand group from the start, or
                    // the title and date centre on a shorter row and sit
                    // above it (#591). On two rows they need no more room.
                    if !was_narrow {
                        ui.set_min_height(crate::widgets::SWING.y);
                    }
                    ui.label(
                        RichText::new(&cfg.title)
                            .ty(Type::Label)
                            .color(palette().accent),
                    );
                    ui.separator();
                    // Before election night, the date must not give it away.
                    let report = match &self.screen {
                        Screen::Report(r) => Some(r.as_ref()),
                        _ => None,
                    };
                    let (term, date) = crate::widgets::clock(game, report);
                    ui.label(
                        RichText::new(
                            format!("{} · {date}", clock_label(game, term)).to_uppercase(),
                        )
                        .chrome(Type::Label),
                    )
                    .on_hover_text(clock_hint(game));
                    let layout = top_bar_layout(ui.available_width(), full_width, measured);
                    match layout {
                        TopBar::OneRow => draw_right(ui, false),
                        TopBar::Compact => draw_right(ui, true),
                        TopBar::TwoRows => {}
                    }
                    layout == TopBar::TwoRows
                })
                .inner;
            if narrow != was_narrow {
                crate::memory::sitting(ui.ctx()).set(narrow_id, narrow);
                ui.ctx().request_repaint();
            }
            if narrow {
                ui.add_space(4.0);
                ui.horizontal(|ui| draw_right(ui, false));
            }
            ui.add_space(6.0);
            (slot, open_menu)
        });
        let ((layer, idx), open_menu) = bar.inner;
        if open_menu {
            self.pause.open_at(super::Page::Main);
        }
        if dressed {
            let strip = scenery::top_bar(bar.response.rect, window_h, ppp);
            ui.ctx()
                .layer_painter(layer)
                .with_clip_rect(bar.response.rect)
                .set(idx, strip);
        }

        let view = View {
            // Countdowns stop while the game is paused, the phone is up or
            // you are leafing through the in-tray.
            paused: self.pause.open || self.view.window_open(),
            ..self.view
        };
        let mut meters = egui::Panel::left("meters");
        if dressed {
            let frame = scenery::blotter_frame(ui.style(), window_h, ppp);
            // The edging grows with the window, so a tall one widens the
            // column rather than squeezing its widest row.
            let width = (METERS_ROOM + frame.inner_margin.sum().x).max(METERS);
            meters = meters.exact_size(width).frame(frame);
        } else {
            meters = meters.exact_size(METERS);
        }
        let column = meters.show(ui, |ui| {
            let slot = (ui.layer_id(), ui.painter().add(egui::Shape::Noop));
            // Not by `game.is_over()`: the final report must not give the
            // ending away.
            let over = matches!(self.screen, Screen::Over);
            let ask = meters_panel(
                ui,
                game,
                view.hidden_stats,
                view.classic,
                view.briefed,
                over,
            );
            (slot, ask)
        });
        let ((layer, idx), ask) = column.inner;
        if dressed {
            let leather = scenery::blotter(column.response.rect, window_h, ppp);
            ui.ctx()
                .layer_painter(layer)
                .with_clip_rect(column.response.rect)
                .set(idx, leather);
        }
        match ask {
            Some(MetersAsk::Phone) => self.view.phone = !self.view.phone,
            Some(MetersAsk::Bulletin) => self.view.bulletin = !self.view.bulletin,
            Some(MetersAsk::Moods) => self.view.moods = !self.view.moods,
            None => {}
        }

        if view.chronicle {
            // Narrower on a narrow window (1280 points wide, or 150% zoom),
            // so the paper keeps room for the cabinet with large fonts (#289).
            let narrow = ui.ctx().content_rect().width() < NARROW_WINDOW;
            let width = if narrow { CHRONICLE_NARROW } else { CHRONICLE };
            let mut panel = egui::Panel::right("log").exact_size(width);
            if !view.classic {
                panel = panel.frame(notebook_frame());
            }
            panel.show(ui, |ui| {
                log_panel(ui, game, view.hidden_stats, !view.classic)
            });
        }

        let portraits = &mut self.portraits;
        let seen = (
            self.view.briefed,
            self.news.as_ref(),
            &self.profile,
            keys.confirm,
            matches!(self.screen, Screen::Over) && !self.thinking.hardest().is_empty(),
        );
        let thinking = &mut self.thinking;
        let shown_turn = &mut self.shown_turn;
        let handover = &mut self.handover;
        let mut next: Option<Screen> = None;
        let mut play_next: Option<String> = None;
        let mut old_country = false;
        let mut book = None;
        let mut appointed = false;
        let mut voted = false;
        let mut backed = false;
        let mut wrote = false;
        let mut budgeted = false;
        let mut opened = false;
        let mut answered = false;
        let mut phone = egui::Rect::NOTHING;
        let mut tray = egui::Rect::NOTHING;
        let mut desk_top = f32::INFINITY;
        egui::CentralPanel::default().show(ui, |ui| {
            // Short windows (1280x800, or 150% zoom) get the packed layout,
            // so the whole paper fits without scrolling (#173).
            // Large text over a paper with a long memory fills a full HD
            // window too (#488).
            let full_paper = crate::widgets::full_paper(game);
            let limit = if full_paper && crate::style::large_text() {
                COMPACT_BELOW_LARGE
            } else {
                COMPACT_BELOW
            };
            let compact = ui.available_height() < limit;
            let view = View {
                compact,
                // Wide line spacing makes the briefing and speeches so tall
                // that a short desk needs the tighter packing too (#289), as
                // does a paper that recalls a lot of your past (#480) or holds two
                // accounts of the facts (#210).
                narrow: compact
                    && (ui.available_width() < NARROW_BELOW
                        || crate::style::line_spacing() == crate::style::LineSpacing::Wide
                        || full_paper),
                ..view
            };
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
            // The crisis folder stays away while the red box is still open.
            let mut on_desk = on_file && game.forming_government().is_none();
            let main = egui::ScrollArea::vertical().show_fit(ui, "main-panel", |ui| {
                ui.add_space(if view.compact { 2.0 } else { 10.0 });
                match &mut self.screen {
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
                            ) =>
                    {
                        on_desk = false;
                    }
                    // The first box holds the notes on your ministers (#446).
                    Screen::Playing if handover.due(game) => {
                        crate::widgets::handover_card(ui, game, portraits, keys.confirm, handover);
                    }
                    // The year's budget comes before its first paper (#203).
                    Screen::Playing if crate::widgets::budget_open(ui.ctx(), game) => {
                        if let Some(signed) = crate::widgets::budget_card(ui, game, view, keys) {
                            for (id, level) in signed.levels {
                                budgeted |= game.set_policy(&id, level).is_ok();
                            }
                            if let Some(mv) = signed.project {
                                budgeted |= game.move_project(mv).is_ok();
                            }
                        }
                    }
                    // Once a career, the great projects (#578).
                    Screen::Playing if crate::widgets::projects_open(ui.ctx(), game) => {
                        let answer = crate::widgets::project_card(ui, game, portraits, view, keys);
                        if let Some(mv) = answer {
                            budgeted |= game.move_project(mv).is_ok();
                        }
                    }
                    // The opposition's questions, before the paper (#208).
                    Screen::Playing if crate::widgets::questions_open(ui.ctx(), game) => {
                        *shown_turn = game.state.turn;
                        let tone = crate::widgets::question_card(ui, game, portraits, view, keys);
                        if let Some(Ok(a)) = tone.map(|t| game.answer(t)) {
                            crate::widgets::question_answered(ui.ctx(), a);
                            answered = true;
                        }
                    }
                    // The inquiry sits, before the paper too (#727).
                    Screen::Playing if crate::widgets::hearing_open(ui.ctx(), game) => {
                        *shown_turn = game.state.turn;
                        let reply = crate::widgets::hearing_card(ui, game, portraits, view, keys);
                        if let Some(Ok(t)) = reply.map(|r| game.testify(r)) {
                            crate::widgets::testified(ui.ctx(), game, t);
                            answered = true;
                        }
                    }
                    // More papers than time: open one of them first (#568).
                    Screen::Playing if crate::widgets::evening_open(ui.ctx(), game) => {
                        *shown_turn = game.state.turn;
                        let open = crate::widgets::evening_card(ui, game, portraits, view, keys);
                        if let Some(id) = open
                            && game.open_paper(&id).is_ok()
                        {
                            crate::widgets::close_evening(ui.ctx(), game);
                            opened = true;
                        }
                    }
                    Screen::Playing => {
                        *shown_turn = game.state.turn;
                        // On the classic desk, with no red box, a new paper
                        // fades in like a file put down in front of you (#62).
                        let decided = ui
                            .scope(|ui| {
                                if view.classic {
                                    let id = crate::memory::game(ui.ctx()).id(paper_id(game));
                                    ui.set_opacity(motion::arrival(ui.ctx(), "paper", id));
                                }
                                dilemma_card(ui, game, portraits, view, keys)
                            })
                            .inner
                            .and_then(|d| match d {
                                Decision::Choose(i, spend) => Some(game.choose_spending(i, spend)),
                                Decision::Defer => Some(game.defer()),
                                Decision::TimeOut => {
                                    thinking.lapse(game);
                                    Some(game.time_out())
                                }
                                // Free to change until you decide.
                                Decision::Back(who) => {
                                    backed = game.back(who.as_deref()).is_ok();
                                    None
                                }
                                // Their answer goes in their bubble.
                                Decision::Write(who) => {
                                    wrote = game.ask_in_writing(&who).is_ok();
                                    None
                                }
                                // The paper stays on the desk, showing how
                                // they voted, until you carry it out.
                                Decision::Vote => {
                                    voted = game.put_to_cabinet().is_ok();
                                    None
                                }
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
                            ReportView {
                                hidden: view.hidden_stats,
                                still: view.still || view.reduced_motion,
                                confirm: keys.confirm,
                            },
                        );
                        // "Appoint instead" on the appointment card (#67).
                        if let Some((seat, pick)) = crate::widgets::take_appoint_request(ui.ctx())
                            && let Ok(ap) = game.appoint_instead(&seat, pick)
                        {
                            if let Some(old) =
                                report.appointments.iter_mut().find(|a| a.advisor == seat)
                            {
                                *old = ap;
                            }
                            appointed = true;
                        }
                        let night = report.election.as_ref().is_some_and(|e| e.count.is_some());
                        if card {
                            next = Some(if night {
                                Screen::Election
                            } else if game.is_over() {
                                Screen::Over
                            } else {
                                after_turn(*shown_turn, game)
                            });
                        }
                    }
                    Screen::Over if hardest::is_open(ui.ctx()) => {
                        let papers = thinking.hardest();
                        match hardest::page(ui, game, &papers, keys) {
                            // On to where they were going when it asked.
                            Some(OverChoice::Scenario(id)) => play_next = Some(id),
                            Some(OverChoice::Country) => old_country = true,
                            Some(OverChoice::Title) => next = Some(Screen::Title),
                            Some(OverChoice::Opposition) if game.lead_opposition().is_ok() => {
                                next = Some(Screen::Playing);
                            }
                            _ => {}
                        }
                    }
                    Screen::Over => {
                        let choice = game_over_card(ui, game, portraits, seen);
                        let timed = seen.4;
                        match hardest::ask_first(ui.ctx(), timed, choice, keys.confirm) {
                            OverChoice::Scenario(id) => play_next = Some(id),
                            OverChoice::Country => old_country = true,
                            OverChoice::Published(b) => book = Some(b),
                            OverChoice::Writing => {}
                            OverChoice::Opposition if game.lead_opposition().is_ok() => {
                                next = Some(Screen::Playing);
                            }
                            OverChoice::Title => next = Some(Screen::Title),
                            _ if keys.confirm => next = Some(Screen::Title),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            });
            // The cabinet's portraits grow into whatever height is left (#193).
            let spare = main.inner_rect.height() - main.content_size.y;
            // They leave room for the crisis folder below the paper (#570).
            let room = if on_desk {
                crate::widgets::folder_room(ui, game)
            } else {
                0.0
            };
            crate::widgets::note_spare(ui.ctx(), spare - room);
            // Registered after the card so it wins where the card's edge
            // overlaps the handset; only the part you can see matters.
            if phone.is_positive() {
                let line = ui
                    .interact(phone, egui::Id::unique("desk-phone"), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(lang::t("desk.phone.hint"));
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
                    0 => lang::t("desk.tray.none").to_string(),
                    1 => lang::t("desk.tray.one").to_string(),
                    n => lang::fill("desk.tray.many", &[("n", &n)]),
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
            if on_desk {
                let paper = main.inner_rect.top() + main.content_size.y;
                let mut across = main.inner_rect.x_range();
                if phone.is_positive() {
                    across.min = phone.right();
                    across.max = tray.left();
                }
                let place = crate::widgets::FolderPlace {
                    paper: paper.min(main.inner_rect.bottom()),
                    desk: if view.classic { 0.0 } else { desk_top },
                    bottom: ui.clip_rect().bottom(),
                    across,
                    centre: main.inner_rect.center().x,
                };
                if crate::widgets::crisis_folder(ui, game, place) {
                    self.view.crisis = !self.view.crisis;
                }
            }
        });
        // Without the desk (classic layout) the window opens by the meters.
        let anchor = if phone.is_positive() {
            phone.left_top() + egui::vec2(0.0, -8.0)
        } else {
            ui.ctx().content_rect().left_bottom() + egui::vec2(260.0, -24.0)
        };
        // The phone and in-tray open over the desk, never over the top bar:
        // the date and re-election chance stay readable while you use them.
        let mut below_bar = ui.ctx().content_rect();
        below_bar.min.y = bar.response.rect.bottom();

        // The pollsters' line: commission a poll and read the latest one.
        let mut open = self.view.phone;
        let mut asked = None;
        let mut pressed = None;
        let mut sacked = None;
        let window = egui::Window::new(lang::t("desk.phone.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(260.0)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .default_pos(anchor)
            .constrain_to(below_bar)
            .show(ui.ctx(), |ui| {
                // Two columns, so a poll's results never push the rest of
                // the window off a short screen.
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(POLLS_COLUMN);
                        asked = polls_section(ui, game);
                    });
                    // Between dilemmas only: a move is made before the decision.
                    if matches!(self.screen, Screen::Playing) {
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(PHONE_COLUMN);
                            pressed = press_section(ui, game);
                            ui.separator();
                            sacked = reshuffle_section(ui, game);
                        });
                    }
                });
            });
        note_window("phone-window", window, below_bar);
        self.view.phone = open;

        // The in-tray: what you put off, and when it lands on the desk again.
        if tray.is_positive() {
            let mut open = self.view.tray;
            egui::Window::new(lang::t("desk.tray.title"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(260.0)
                .pivot(egui::Align2::RIGHT_BOTTOM)
                .default_pos(tray.right_top() + egui::vec2(0.0, -8.0))
                .constrain_to(below_bar)
                .show(ui.ctx(), |ui| in_tray_section(ui, game));
            self.view.tray = open;
        } else {
            self.view.tray = false;
        }
        // The statistics bureau's bulletin (#241), beside the slip it opens
        // from.
        let mut open = self.view.bulletin;
        egui::Window::new(lang::t("bureau.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(column.response.rect.right_top() + egui::vec2(8.0, 8.0))
            .constrain_to(below_bar)
            .show(ui.ctx(), |ui| {
                crate::widgets::bulletin_section(ui, game, self.view.briefed);
            });
        self.view.bulletin = open;
        // The voters' mood by region (#234), beside the ring it opens from.
        let mut open = self.view.moods;
        let window = egui::Window::new(lang::t("desk.moods"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(column.response.rect.right_center() + egui::vec2(8.0, 0.0))
            .constrain_to(below_bar)
            .show(ui.ctx(), |ui| {
                let (hidden, briefed) = (self.view.hidden_stats, self.view.briefed);
                crate::widgets::mood_grid(ui, game, hidden, briefed);
            });
        note_window("mood-window", window, below_bar);
        self.view.moods = open;
        // The running crisis (#570), opened from its folder on the desk.
        let mut open = self.view.crisis;
        egui::Window::new(lang::t("crisis.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                crate::widgets::crisis_section(ui, game, &mut self.portraits, view.hidden_stats);
            });
        self.view.crisis = open;
        // The Ministries overview (#97), opened from a name card.
        if crate::widgets::take_ministries_request(ui.ctx()) {
            self.view.ministries = true;
        }
        let mut open = self.view.ministries;
        egui::Window::new(lang::t("ministries.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| crate::widgets::ministries_section(ui, game));
        self.view.ministries = open;
        // The handover file again (#446), from the Ministries window, which
        // it replaces.
        if crate::widgets::take_handover_request(ui.ctx()) {
            self.view.ministries = false;
            self.view.handover = true;
        }
        let mut open = self.view.handover;
        let portraits = &mut self.portraits;
        egui::Window::new(lang::t("handover.window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                let room = ui.ctx().content_rect().size() - egui::vec2(80.0, 80.0);
                ui.set_width(room.x.min(FILE_WIDTH));
                egui::ScrollArea::vertical()
                    .max_height(room.y)
                    .min_scrolled_height(room.y)
                    .show_fit(ui, "handover-file", |ui| {
                        ui.vertical_centered(|ui| {
                            crate::widgets::handover_file(ui, game, portraits, None, |_| {});
                        });
                    });
            });
        self.view.handover = open;
        // Polls, votes and signed notes take no turn; save straight away so a
        // reload can't reroll or undo them.
        let polled = asked.is_some_and(|(tier, by)| game.commission_poll_by(&tier, by).is_ok());
        let moved = pressed.is_some_and(|(m, p)| game.press_move(&m, &p).is_ok());
        let reshuffled = sacked.is_some_and(|ask| match ask {
            ReshuffleAsk::Sack(id, pick) => game.reshuffle_to(&id, Some(pick)).is_ok(),
            ReshuffleAsk::Swap(a, b) => game.swap(&a, &b).is_ok(),
        });
        if (polled
            || moved
            || reshuffled
            || appointed
            || voted
            || backed
            || wrote
            || budgeted
            || opened
            || answered)
            && next.is_none()
        {
            self.autosave();
        }
        if let Some(book) = book {
            self.keep_memoir(book);
        }
        if old_country {
            self.return_to_country();
            return;
        }
        if let Some(id) = play_next {
            self.play_scenario(&id);
            return;
        }
        if let Some(s) = next {
            // A choice was made (or the game ended): keep the save current.
            let to_title = matches!(s, Screen::Title);
            self.screen = s;
            self.autosave();
            if to_title {
                self.refresh_careers();
            }
        }
    }
}

/// Tells the UI walk when a window is too tall for the `room` it opens in: a
/// window is cut off rather than scrolled, so no scroll area reports it.
fn note_window<R>(name: &'static str, window: Option<egui::InnerResponse<R>>, room: egui::Rect) {
    if let Some(w) = window {
        crate::fit::note(name, w.response.rect.height() - room.height());
    }
}

/// The in-tray window's contents: each put-off dilemma and when it is back.
fn in_tray_section(ui: &mut egui::Ui, game: &sim::Game) {
    let tray = game.in_tray();
    if tray.is_empty() {
        ui.label(lang::t("desk.tray.empty"));
        return;
    }
    ui.label(lang::t("desk.tray.about"));
    ui.add_space(4.0);
    let label = &game.content.world.game.turn_label;
    for (d, due) in tray {
        let when = match due.saturating_sub(game.state.turn) {
            0 => lang::t("desk.tray.due_now").to_string(),
            n => lang::fill(
                "desk.tray.due",
                &[("n", &n), ("turns", &plural_turns(label, n))],
            ),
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

/// Names the paper on the desk, so the red box opens once for each. An
/// evening's papers come out of it together.
fn paper_id(game: &sim::Game) -> egui::Id {
    let papers = game.papers();
    let id = papers.first().map_or("", |d| d.id.as_str());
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

/// Widths of the phone window's two columns: the pollsters, with room for
/// the ways to break a poll down side by side, then the press and reshuffle.
const POLLS_COLUMN: f32 = 384.0;
const PHONE_COLUMN: f32 = 312.0;
/// Below this width (in points) the top bar takes two rows.
const TOP_BAR_ONE_ROW: f32 = 1200.0;
/// Below this desk height, in points, the dilemma paper uses its packed
/// layout (#173). 1280x800 and 150% zoom are under it; 1920x1080 is not.
const COMPACT_BELOW: f32 = 900.0;
/// The same for large text over a paper that recalls a lot of your past,
/// which needs packing at 1920x1080 as well (#488).
const COMPACT_BELOW_LARGE: f32 = 1100.0;
/// The nation panel's least width, and the room its widest row (the "Ring
/// the pollsters" button) needs inside the blotter's edging.
const METERS: f32 = 250.0;
const METERS_ROOM: f32 = 222.0;
/// Widest the handover file's window gets.
const FILE_WIDTH: f32 = 950.0;
/// The Chronicle's width, and its width on windows narrower than
/// `NARROW_WINDOW` points.
const CHRONICLE: f32 = 280.0;
const CHRONICLE_NARROW: f32 = 225.0;
const NARROW_WINDOW: f32 = 1400.0;
/// Below this desk width, in points, a packed paper also moves its title
/// into the folder's tab (#173): the chronicle open at 1280x800 or 150%,
/// or any short desk with wide line spacing (#289).
const NARROW_BELOW: f32 = 800.0;
/// The least space kept between the date and the party label (#299).
const TOP_BAR_GAP: f32 = 24.0;

/// The top bar's re-election outlook, laid out right to left: the reading,
/// the swingometer and, unless `compact`, the "Re-election chance" words.
/// Returns the words' width.
fn reelection_chance(ui: &mut egui::Ui, game: &sim::Game, hidden: bool, compact: bool) -> f32 {
    let cfg = &game.content.world.game;
    // Right to left: the words, then the swingometer.
    let now = game.projected_election(0.0);
    let outlook = Outlook::of(game);
    let (reading, needle, color) = if hidden {
        // Needle and colour both come from the word, so neither
        // gives away which side of 50% the hidden chance is on.
        let word = vote_word(game);
        let (needle, color) = vote_word_look(word);
        (word.label().to_string(), needle, color)
    } else {
        let color = if outlook.chance >= 50.0 {
            palette().good
        } else {
            palette().bad
        };
        let reading = format!("{:.0}%", outlook.chance);
        (reading, outlook.needle(), color)
    };
    let mut why = vec![if hidden {
        lang::t("desk.reelection.hidden").to_string()
    } else {
        lang::fill(
            "desk.reelection.about",
            &[
                ("chance", &format!("{:.0}", outlook.chance)),
                ("spread", &format!("{:.0}", outlook.spread)),
                ("left", &outlook.turns_left),
                ("turns", &plural_turns(&cfg.turn_label, outlook.turns_left)),
                ("seats", &outlook.seats),
                ("needed", &outlook.majority),
            ],
        )
    }];
    if !hidden {
        why.push(String::new());
        why.push(lang::fill(
            "desk.reelection.now",
            &[("votes", &format!("{:.1}", now.yours().votes))],
        ));
        why.extend(now.explain(&game.content));
    }
    let promises = game.promises();
    if !promises.is_empty() {
        why.push(String::new());
        why.push(lang::t("desk.reelection.promises").into());
        why.extend(promises.iter().map(|p| format!("• {}", p.name)));
    }
    let why = why.join("\n");
    ui.label(
        RichText::new(reading.to_uppercase())
            .chrome(Type::Label)
            .color(color),
    )
    .on_hover_text(&why);
    swingometer(ui, needle).on_hover_text(&why);
    let before = ui.min_rect().width();
    if !compact {
        ui.label(RichText::new(lang::t("desk.reelection.title")).chrome(Type::Label))
            .on_hover_text(&why);
    }
    ui.min_rect().width() - before
}

/// The measured widths of the top bar's right-hand group (menu button, vote
/// outlook, party): all of it, and the "Re-election chance" words alone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TopBarWidths {
    full: f32,
    words: f32,
}

impl TopBarWidths {
    fn same(self, other: Self) -> bool {
        (self.full - other.full).abs() < 0.5 && (self.words - other.words).abs() < 0.5
    }
}

/// How the top bar lays out its right-hand group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopBar {
    /// Everything on one row.
    OneRow,
    /// One row without the "Re-election chance" words (the gauge keeps
    /// its hover text).
    Compact,
    /// The group moves to a second row.
    TwoRows,
}

/// Picks the top bar's layout: `room` is what the title and date leave on
/// the first row, `full` the whole bar, `measured` the group's widths from
/// the previous frame. Before the first measurement the bar's width decides.
fn top_bar_layout(room: f32, full: f32, measured: Option<TopBarWidths>) -> TopBar {
    match measured {
        Some(m) if m.full + TOP_BAR_GAP <= room => TopBar::OneRow,
        Some(m) if m.full - m.words + TOP_BAR_GAP <= room => TopBar::Compact,
        Some(_) => TopBar::TwoRows,
        None if full < TOP_BAR_ONE_ROW => TopBar::TwoRows,
        None => TopBar::OneRow,
    }
}

/// Where you are in the game: "Term 1 of 2", or "Quarter 3 of 8" in a
/// scenario with a goal. `term` is the one to show, from
/// [`crate::widgets::clock`].
fn clock_label(game: &sim::Game, term: u32) -> String {
    let cfg = &game.content.world.game;
    if game.content.goal().is_some() {
        let last = game.content.last_turn();
        let now = (game.state.turn + 1).min(last);
        lang::fill("desk.clock.quarter", &[("now", &now), ("last", &last)])
    } else {
        lang::fill(
            "desk.clock.term",
            &[("term", &term.min(cfg.terms)), ("terms", &cfg.terms)],
        )
    }
}

/// The clock's tooltip: the scenario's goal, or the quarter of the term.
fn clock_hint(game: &sim::Game) -> String {
    let cfg = &game.content.world.game;
    match game.content.goal() {
        Some(g) => match &g.gold {
            Some(gold) => lang::fill(
                "desk.clock.goal_and_gold",
                &[("goal", &g.target.summary), ("gold", &gold.summary)],
            ),
            None => lang::fill("desk.clock.goal", &[("goal", &g.target.summary)]),
        },
        None => lang::fill(
            "desk.clock.turn",
            &[
                ("turn", &cfg.turn_label),
                ("n", &game.turn_in_term()),
                ("of", &cfg.turns_per_term),
            ],
        ),
    }
}

#[cfg(test)]
mod top_bar_tests {
    use super::*;

    #[test]
    fn a_long_date_drops_the_words_before_wrapping() {
        let m = Some(TopBarWidths {
            full: 700.0,
            words: 140.0,
        });
        assert_eq!(top_bar_layout(800.0, 1280.0, m), TopBar::OneRow);
        // A later, longer date leaves less room: the words go first.
        assert_eq!(top_bar_layout(710.0, 1280.0, m), TopBar::Compact);
        // Large text or a narrow window: a second row.
        assert_eq!(top_bar_layout(500.0, 1280.0, m), TopBar::TwoRows);
        // Before anything is measured, the bar's width decides.
        assert_eq!(top_bar_layout(900.0, 1100.0, None), TopBar::TwoRows);
        assert_eq!(top_bar_layout(900.0, 1300.0, None), TopBar::OneRow);
    }
}
