//! Reusable pieces of the game screen: side panels, cards and small helpers.

mod accounts;
mod breaking;
mod budget;
mod bureau;
mod byelection;
mod cabinet;
mod calendar;
mod capital;
mod coalition;
mod crisis;
mod danger;
mod decision_map;
mod dilemma;
mod election_night;
mod evening;
pub(crate) mod frame;
mod gauges;
mod handover;
mod hearing;
mod hearing_scene;
mod hemicycle;
mod history_books;
pub(crate) mod icons;
mod log;
mod meters;
mod ministries;
mod ministry;
mod mood;
mod mood_grid;
pub(crate) mod motion;
mod polls;
mod press_office;
mod projects;
mod question_time;
mod red_box;
mod report;
mod reshuffle;
mod resignation;
mod results_map;
mod run_chart;
mod street;
mod swingometer;
mod timeline;
mod trend;
mod voters;

pub(crate) use budget::{budget_card, budget_open, close_budget, draft_budget, draft_project};
pub(crate) use bureau::bulletin_section;
pub(crate) use cabinet::note_spare;
pub(crate) use calendar::{calendar, fix_calendar_time, take_page_turned};
pub(crate) use capital::{capital_pips, set_spend};
pub(crate) use coalition::coalition_card;
pub(crate) use crisis::{FolderPlace, crisis_folder, crisis_section, folder_room};
pub(crate) use decision_map::decision_map;
pub(crate) use dilemma::{Decision, dilemma_card, full_paper, select_option, selected_option};
pub(crate) use election_night::{election_night, verdict_shown};
pub(crate) use evening::{close_evening, evening_card, evening_open, pick_paper};
pub(crate) use frame::{Kind, Pixel, plaque};
pub(crate) use handover::{
    Handover, handover_card, handover_file, handover_verdict, take_handover_request, truth_page,
};
pub(crate) use hearing::{
    close_hearing, enter_hearing, hearing_card, hearing_open, pick_reply, testified,
};
pub(crate) use hemicycle::{fix_seat_progress, set_reduced_motion};
pub(crate) use history_books::{history_books, split};
pub(crate) use log::{log_panel, notebook_frame};
pub(crate) use meters::{MeterList, MetersAsk, meters_panel};
pub(crate) use ministries::{ministries_section, request_ministries, take_ministries_request};
pub(crate) use mood_grid::mood_grid;
pub(crate) use polls::polls_section;
pub(crate) use press_office::press_section;
pub(crate) use projects::{close_projects, pick_project, project_card, projects_open};
pub(crate) use question_time::{
    close_questions, pick_tone, question_answered, question_card, questions_open,
};
pub(crate) use red_box::{fix_red_box_time, red_box};
pub(crate) use report::{ReportPage, ReportView, clock, report_card, take_appoint_request};
pub(crate) use reshuffle::{ReshuffleAsk, preselect_sacking, reshuffle_section};
pub(crate) use run_chart::{chart_chip, chart_grid, run_chart};
pub(crate) use swingometer::{Outlook, SWING, swingometer};
pub(crate) use timeline::timeline;

use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText, Vec2};
use sim::MeterDef;
use sim::content::{Effects, MeterRef, band_index};
use sim::{Content, Game};

/// Space between a bullet's mark and its text.
const BULLET_GAP: f32 = 6.0;

pub(crate) fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(crate::style::section_text(title));
    ui.add_space(4.0);
}

/// One bullet point. The text sits in its own column beside the mark, so
/// the lines it wraps onto start under its first word.
pub(crate) fn bullet(ui: &mut egui::Ui, mark: RichText, text: RichText) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = BULLET_GAP;
        ui.label(mark);
        ui.add(egui::Label::new(text).wrap());
    });
}

pub(crate) fn short_role(role: &str) -> &str {
    role.strip_prefix("Minister of the ") // lang-ok: as the content writes roles
        .or_else(|| role.strip_prefix("Minister of ")) // lang-ok: as the content writes roles
        .unwrap_or(role)
}

/// How the screen presents the numbers. Copied into the widgets each frame;
/// none of it touches the simulation.
#[derive(Clone, Copy, Default)]
pub(crate) struct View {
    /// Show each option's expected effects before choosing.
    pub estimates: bool,
    /// Words and rough bars instead of exact numbers.
    pub hidden_stats: bool,
    /// Show the chronicle (log of past events) on the right. Off by default:
    /// useful while developing, clutter in play.
    pub chronicle: bool,
    /// The pollsters' line is open: the phone on the desk was picked up.
    pub phone: bool,
    /// The in-tray on the desk is open: the dilemmas you slept on.
    pub tray: bool,
    /// The Ministries overview is open (#97): a name card was clicked.
    pub ministries: bool,
    /// The handover file is open again (#446), from the Ministries window.
    pub handover: bool,
    /// The statistics bureau's bulletin is open (#241), from the slip beside
    /// "The nation".
    pub bulletin: bool,
    /// The voters' mood by region is open (#234), from "Your voters".
    pub moods: bool,
    /// The running crisis's folder is open (#570), from the desk.
    pub crisis: bool,
    /// The classic layout: plain panels and cards instead of the pixel-art
    /// office, folder, notebook and gauges. Easier to read for some players.
    pub classic: bool,
    /// Ministers brief the numbers (#240): the meters and the briefing
    /// minister's bubble show what you were told, not the truth.
    pub briefed: bool,
    /// No countdown on breaking-news dilemmas (an accessibility option).
    pub no_timers: bool,
    /// The game is paused or the phone is up: countdowns stop.
    pub paused: bool,
    /// Skip arrival animations (set for `--screenshot`).
    pub still: bool,
    /// The player asked for reduced motion (#63): no spinning papers,
    /// fades or seat count, and a still title scene.
    pub reduced_motion: bool,
    /// The desk is too short for the full layout (#173): the dilemma packs
    /// tighter (smaller heads, no ministry icons, slimmer margins) so it
    /// fits without scrolling. Set per frame from the window's height.
    pub compact: bool,
    /// The packed desk is narrow too (the chronicle is open beside it): the
    /// paper's title and its Decide button move up beside the folder's tab
    /// and the briefing takes the event picture's width, so it still fits
    /// without scrolling (#173).
    pub narrow: bool,
}

impl View {
    /// Whether a window is open over the desk.
    pub(crate) fn window_open(&self) -> bool {
        self.phone
            || self.tray
            || self.ministries
            || self.bulletin
            || self.moods
            || self.crisis
            || self.handover
    }

    /// Shuts the windows that open over the desk.
    pub(crate) fn close_windows(&mut self) {
        self.phone = false;
        self.tray = false;
        self.ministries = false;
        self.bulletin = false;
        self.moods = false;
        self.crisis = false;
        self.handover = false;
    }
}

/// A meter reduced to a word: which of `count` bands it is in (0 = worst).
pub(crate) struct Band<'a> {
    pub word: &'a str,
    pub index: usize,
    pub count: usize,
}

impl<'a> Band<'a> {
    pub fn of(m: &'a MeterDef, value: i32, defaults: &'a [&'a str]) -> Self {
        let count = if m.bands.is_empty() {
            defaults.len()
        } else {
            m.bands.len()
        };
        Band {
            word: m.band(value, defaults),
            index: band_index(value, m.band_floor(), m.max, count),
            count,
        }
    }
}

/// A meter close enough to its fail line (or to empty) to need attention.
pub(crate) fn in_danger(value: i32, fail: Option<i32>) -> bool {
    fail.is_some_and(|f| value - f < 15) || value < 25
}

/// Hover text for a meter: what it is, then what it does to the game.
pub(crate) fn meter_tip(m: &MeterDef, effect: &str) -> String {
    let mut tip = m.description.trim().to_string();
    let rule = match (m.fail_below, m.fail_above) {
        (Some(f), _) => lang::fill("meters.fails_below", &[("limit", &f)]),
        (None, Some(f)) => lang::fill("meters.fails_above", &[("limit", &f)]),
        (None, None) => String::new(),
    };
    for line in [effect, rule.as_str()] {
        if !line.is_empty() {
            tip.push_str("\n\n");
            tip.push_str(line);
        }
    }
    tip
}

/// A meter's fill (0..1), its label and its colour, from its value or, with
/// hidden stats, its band.
fn meter_reading(
    value: i32,
    max: i32,
    fail: Option<i32>,
    band: Option<&Band>,
) -> (f32, String, egui::Color32) {
    match band {
        Some(b) => {
            let color = if b.index == 0 {
                palette().bad
            } else if b.index + 1 == b.count {
                palette().good
            } else {
                palette().accent
            };
            let frac = (b.index + 1) as f32 / b.count.max(1) as f32;
            (frac, b.word.to_string(), color)
        }
        None => {
            let danger = in_danger(value, fail);
            let color = if danger {
                palette().bad
            } else if value >= 60 {
                palette().good
            } else {
                palette().accent
            };
            let frac = (value as f32 / max.max(1) as f32).clamp(0.0, 1.0);
            (frac, value.to_string(), color)
        }
    }
}

pub(crate) fn meter_bar(
    ui: &mut egui::Ui,
    name: &str,
    value: i32,
    max: i32,
    fail: Option<i32>,
    desc: &str,
    band: Option<Band>,
) {
    ui.label(name);
    meter_fill(ui, name, value, max, fail, desc, band);
    ui.add_space(3.0);
}

/// The bar of a [`meter_bar`] on its own. `name` tells its animation from
/// the other bars'.
pub(crate) fn meter_fill(
    ui: &mut egui::Ui,
    name: &str,
    value: i32,
    max: i32,
    fail: Option<i32>,
    desc: &str,
    band: Option<Band>,
) {
    let (frac, text, color) = meter_reading(value, max, fail, band.as_ref());
    // The bar glides to its new length and flashes the change (#62).
    let id = egui::Id::unique(("meter_bar", name));
    let frac = motion::glide(ui.ctx(), id, frac);
    // Tall enough for the word inside, whatever the reading font (#481).
    let font = Type::Caption.font();
    let word = ui.painter().layout_no_wrap(text.clone(), font, color);
    let bar = ui
        .add(
            egui::ProgressBar::new(frac)
                .text(RichText::new(text).ty(Type::Caption))
                .fill(color.gamma_multiply(0.8))
                .desired_height(word.size().y.max(12.0)),
        )
        .on_hover_text(desc);
    if let Some((change, age)) = motion::change(ui.ctx(), id, value)
        && ui.is_rect_visible(bar.rect)
    {
        motion::paint_change(ui, bar.rect, change, age, band.is_some());
    }
}

/// "Mar Y2": the month a turn fell in, short.
pub(crate) fn when(game: &Game, turn: u32) -> String {
    let m = game.month_at(turn);
    format!(
        "{} Y{}",
        &sim::calendar::MONTHS[(m % 12) as usize][..3],
        m / 12 + 1
    )
}

/// The name of whoever holds `id`'s seat now (a successor after a
/// resignation), and the ministry's short role.
pub(crate) fn advisor_name<'a>(game: &'a Game, id: &'a str) -> (&'a str, &'a str) {
    let role = game.content.advisor(id).map_or("", |a| short_role(&a.role));
    (game.minister_name(id), role)
}

/// A change to a meter as a signed number: `+5`. With hidden stats show
/// pixel arrows instead (`trend::arrows`).
pub(crate) fn delta_text(v: i32) -> String {
    format!("{v:+}")
}

/// The re-election outlook without the exact projection.
pub(crate) fn vote_word(game: &sim::Game) -> VoteWord {
    if game.projected_election(-3.0).won {
        VoteWord::Ahead
    } else if !game.projected_election(3.0).won {
        VoteWord::Behind
    } else {
        VoteWord::Close
    }
}

/// What [`vote_word`] can say.
#[derive(Clone, Copy)]
pub(crate) enum VoteWord {
    Ahead,
    Behind,
    Close,
}

impl VoteWord {
    pub(crate) fn label(self) -> &'static str {
        match self {
            VoteWord::Ahead => lang::t("desk.reelection.word.ahead"),
            VoteWord::Behind => lang::t("desk.reelection.word.behind"),
            VoteWord::Close => lang::t("desk.reelection.word.close"),
        }
    }
}

/// Where the swingometer's needle rests for a [`VoteWord`], and its colour.
pub(crate) fn vote_word_look(word: VoteWord) -> (f32, egui::Color32) {
    match word {
        VoteWord::Ahead => (0.8, palette().good),
        VoteWord::Behind => (0.2, palette().bad),
        VoteWord::Close => (0.5, palette().gold),
    }
}

/// Marks the player's own party wherever parties are listed: the pixel
/// star from the icon sheet, no taller than `ty`'s text.
pub(crate) fn your_mark(ui: &mut egui::Ui, color: egui::Color32, ty: Type) -> egui::Response {
    icons::icon(ui, icons::Icon::Star, color, ty.size())
}

/// A row of meter changes in the given (good, bad) colours, e.g. ink on a
/// paper slip.
pub(crate) fn changes_row_in(
    ui: &mut egui::Ui,
    content: &Content,
    fx: &Effects,
    hidden: bool,
    (good, bad): (egui::Color32, egui::Color32),
) {
    if fx.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (k, v) in fx {
            // Your record is something people say, never a number.
            if matches!(content.meter_ref(k), Some(MeterRef::Record(_))) {
                continue;
            }
            let name = content.meter(k).map(|m| m.name.as_str()).unwrap_or(k);
            let color = if *v >= 0 { good } else { bad };
            if !hidden {
                // Factions get the pixel pawn; it would read as an arrow
                // next to the hidden-stats arrows, so only here.
                if matches!(content.meter_ref(k), Some(MeterRef::Faction(_))) {
                    let gap = ui.spacing().item_spacing.x;
                    ui.spacing_mut().item_spacing.x = 3.0;
                    icons::icon(ui, icons::Icon::Pawn, color, 10.0);
                    ui.spacing_mut().item_spacing.x = gap;
                }
                ui.label(
                    RichText::new(format!("{name} {}", delta_text(*v)))
                        .ty(Type::Caption)
                        .color(color),
                );
                continue;
            }
            // Hidden stats: the name, then pixel arrows for direction and
            // rough size, set close together.
            // egui adds the spacing after each widget as it is placed, so
            // tighten it for the name and all but the last arrow.
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.label(RichText::new(name).ty(Type::Caption).color(color));
            match trend::arrows(*v, true) {
                (Some(icon), n) => {
                    for k in 0..n {
                        if k + 1 == n {
                            ui.spacing_mut().item_spacing.x = gap;
                        }
                        icons::icon(ui, icon, color, 10.0);
                    }
                }
                (None, _) => {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.label(RichText::new("–").ty(Type::Caption).color(color));
                }
            }
        }
    });
}

/// Widest a report or game-over card gets.
pub(crate) const CARD_WIDTH: f32 = 720.0;
/// Widest the dilemma card gets: it holds the whole cabinet.
pub(crate) const DILEMMA_WIDTH: f32 = 1000.0;

pub(crate) fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    card_sized(ui, CARD_WIDTH, 28.0, add);
}

/// A centred card at most `max_width` wide with `margin` inside.
pub(crate) fn card_sized(
    ui: &mut egui::Ui,
    max_width: f32,
    margin: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let width = ui.available_width().min(max_width);
    ui.vertical_centered(|ui| {
        let m = margin as i8 - frame::EDGE as i8;
        Pixel::new(Kind::Panel)
            .fill(palette().card)
            .margin(m)
            .show(ui, |ui| {
                ui.set_width((width - 2.0 * margin - 2.0 * frame::EDGE).max(0.0));
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
            });
    });
}

/// Height of [`page_turner`], with the gap above it.
pub(crate) const TURNER: f32 = 36.0;

/// The buttons under a page of the game-over card, named `[back, on]`, with
/// the page number between them. Returns the page to show next.
pub(crate) fn page_turner(ui: &mut egui::Ui, names: [&str; 2], page: usize, pages: usize) -> usize {
    let mut to = page;
    ui.horizontal(|ui| {
        let w = crate::style::button_group_width(ui, &names);
        let button = |name| crate::style::button(name).min_size(Vec2::new(w, 0.0));
        if ui.add_enabled(page > 0, button(names[0])).clicked() {
            to = page - 1;
        }
        ui.label(
            RichText::new(lang::fill(
                "common.page",
                &[("n", &(page + 1)), ("of", &pages)],
            ))
            .ty(Type::Caption)
            .color(palette().muted),
        );
        if ui.add_enabled(page + 1 < pages, button(names[1])).clicked() {
            to = page + 1;
        }
    });
    to
}

/// Height of a [`big_button`].
pub(crate) const BIG_BUTTON: f32 = 44.0;

pub(crate) fn big_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // At least 260 wide, wider when the label needs it: never wrapped onto
    // two lines (#301).
    ui.add(
        egui::Button::new(RichText::new(text).ty(Type::Label))
            .wrap_mode(egui::TextWrapMode::Extend)
            .min_size(Vec2::new(260.0, BIG_BUTTON)),
    )
}
