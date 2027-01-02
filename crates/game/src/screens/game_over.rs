//! The game-over card: how your time in office ended.

use super::compare;
use super::own_memoir::{self, Desk, Written};
use crate::lang;
use crate::portraits::Portraits;
use crate::profile::{News, Profile};
use crate::seeds::{self, Score};
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{
    BIG_BUTTON, TURNER, card, changes_row_in, decision_map, handover_verdict, history_books,
    page_turner, run_chart, section, split, truth_page, when,
};
use eframe::egui::{self, RichText};
use sim::recap::Defining;
use sim::{Ending, Game, Memoir, ScenarioResult};
use std::ops::Range;

/// The card's margin under its buttons, and a gap to the window's edge.
const CARD_FOOT: f32 = 36.0;

/// The Record page's chart when it has the page to itself, and how many games
/// the comparison lists.
const CHART: f32 = 260.0;
const COMPARED: usize = 6;

/// One page of the game-over card. The card shows one page at a time so it
/// fits the window without scrolling (#173).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverPage {
    Verdict,
    Score,
    Truth,
    History,
    Record,
    Legacy,
    Politics,
    Road,
}

impl OverPage {
    pub(crate) const ALL: [OverPage; 8] = [
        OverPage::Verdict,
        OverPage::Score,
        OverPage::Truth,
        OverPage::History,
        OverPage::Record,
        OverPage::Legacy,
        OverPage::Politics,
        OverPage::Road,
    ];

    fn label(self) -> &'static str {
        match self {
            OverPage::Verdict => lang::t("over.tab.verdict"),
            OverPage::Score => lang::t("over.tab.score"),
            OverPage::Truth => lang::t("over.tab.truth"),
            OverPage::History => lang::t("over.tab.history"),
            OverPage::Record => lang::t("over.tab.record"),
            OverPage::Legacy => lang::t("over.tab.legacy"),
            OverPage::Politics => lang::t("over.tab.politics"),
            OverPage::Road => lang::t("over.tab.road"),
        }
    }

    /// `--over-page verdict|score|truth|history|record|legacy|politics|road`, for
    /// screenshots.
    pub(crate) fn parse(s: &str) -> Option<OverPage> {
        Some(match s {
            "verdict" => OverPage::Verdict,
            "score" => OverPage::Score,
            "truth" => OverPage::Truth,
            "history" => OverPage::History,
            "record" => OverPage::Record,
            "legacy" => OverPage::Legacy,
            "politics" => OverPage::Politics,
            "road" | "map" => OverPage::Road,
            _ => return None,
        })
    }

    /// The pages this run has something to show on. "The truth" holds what
    /// you were told (once the briefing is lifted and someone shaded a
    /// figure) and which of the handover file's notes were right.
    fn shown(game: &Game, briefed: bool) -> Vec<OverPage> {
        let has_truth = !Truth::shown(game, briefed, (1, 1)).is_empty();
        let has_history = !sim::legacy::legacy(game).is_empty();
        let has_record = game.state.trend.len() > 1;
        Self::ALL
            .into_iter()
            .filter(|p| match p {
                OverPage::Truth => has_truth,
                OverPage::History => has_history,
                OverPage::Record => has_record,
                _ => true,
            })
            .collect()
    }
}

/// What the player asked for on the game-over card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OverChoice {
    Stay,
    /// Busy writing, so Enter doesn't leave.
    Writing,
    /// Your memoirs are out (#627).
    Published(Memoir),
    Title,
    /// Lead the opposition after a lost election (#205).
    Opposition,
    /// A new career in the country this one left, years later (#573).
    Country,
    /// Start the scenario (id) this game unlocked (#442).
    Scenario(String),
}

/// The game-over card: the ending's headline, a row of page tabs, one page
/// and the way back to the title screen (or on, into opposition).
pub(crate) fn game_over_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    (briefed, news, profile, confirm, timed): (bool, Option<&News>, &Profile, bool, bool),
) -> OverChoice {
    let mut choice = OverChoice::Stay;
    card(ui, |ui| {
        let (title, body) = ending_text(game);
        ui.label(
            RichText::new(title)
                .ty(Type::Heading)
                .color(palette().accent),
        );
        ui.add_space(8.0);
        let pages = OverPage::shown(game, briefed);
        let id = ui.scope_id().with("over_page");
        let mut page = crate::memory::game(ui.ctx())
            .get::<OverPage>(id)
            .unwrap_or_else(crate::screenshot::over_page);
        if !pages.contains(&page) {
            page = OverPage::Verdict;
        }
        let labels: Vec<&str> = pages.iter().map(|p| p.label()).collect();
        let current = pages.iter().position(|p| *p == page).unwrap_or(0);
        if let Some(n) = crate::style::tab_strip(ui, &labels, current) {
            page = pages[n];
        }
        crate::memory::game(ui.ctx()).set(id, page);
        ui.add_space(6.0);
        let desk = match page {
            OverPage::History => own_memoir::desk(ui.ctx(), game, profile),
            _ => Desk::Books(None),
        };
        if desk == Desk::Writing {
            choice = match own_memoir::write(ui, game, confirm) {
                Written::Nothing => OverChoice::Writing,
                Written::Published(book) => OverChoice::Published(book),
            };
            return;
        }
        let election = &game.content.world.election;
        let offer = election
            .opposition
            .as_ref()
            .filter(|_| game.can_lead_opposition());
        // In large text, or under the comparison with your other games,
        // there is only room for it on hover.
        let pitch = offer
            .filter(|_| !crate::style::large_text() && page != OverPage::Record)
            .map(|o| RichText::new(o.offer.trim()).ty(Type::Body));
        match page {
            OverPage::Verdict => {
                leader_strip(ui, game, portraits);
                verdict(ui, game, &body, news);
            }
            OverPage::Score => seed_and_score(ui, game, profile),
            OverPage::Truth => truth(ui, game, briefed),
            OverPage::History => match &desk {
                Desk::Reviews(book) => own_memoir::reviews(ui, book, foot(ui, pitch.clone())),
                Desk::Books(Some(label)) => {
                    let below = foot(ui, pitch.clone()) + own_memoir::button_room(ui);
                    history_books(ui, game, below);
                    own_memoir::open_button(ui, label);
                }
                _ => history_books(ui, game, foot(ui, pitch.clone())),
            },
            OverPage::Record => record(ui, game, profile),
            OverPage::Legacy => defining(ui, game, timed, foot(ui, pitch.clone())),
            OverPage::Politics => politics(ui, game),
            OverPage::Road => decision_map(ui, game),
        }
        ui.add_space(10.0);
        if let Some(pitch) = pitch {
            ui.label(pitch);
            ui.add_space(4.0);
        }
        let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
        let country = super::Past::of(game).is_some();
        let next = news.and_then(|n| game.content.scenario_def(n.unlocked.first()?));
        // A third button leaves no room for the longer labels.
        let short =
            usize::from(offer.is_some()) + usize::from(country) + usize::from(next.is_some()) > 1;
        let mut ways = Vec::new();
        if let Some(o) = offer {
            let label = lang::t("over.way.opposition").to_string();
            ways.push((label, o.offer.trim().to_string(), OverChoice::Opposition));
        }
        let (label, tip) = match short {
            true => (lang::t("over.way.title").into(), enter.to_string()),
            false => (
                lang::fill("over.way.title_key", &[("key", &enter)]),
                String::new(),
            ),
        };
        ways.push((label, tip, OverChoice::Title));
        if country {
            let long = lang::t("over.way.country");
            let (label, tip) = match short {
                true => (
                    lang::t("over.way.country_short"),
                    lang::t("over.way.country_hint_short"),
                ),
                false => (long, lang::t("over.way.country_hint")),
            };
            ways.push((label.into(), tip.into(), OverChoice::Country));
        }
        if let Some(sc) = next {
            let label = lang::fill("over.way.play", &[("name", &sc.name)]);
            ways.push((label, String::new(), OverChoice::Scenario(sc.id.clone())));
        }
        if let Some(way) = ways_on(ui, ways) {
            choice = way;
        }
    });
    choice
}

/// The buttons under every page: label, tip and what each is for. Side by
/// side, so the card fits at 150% in the largest text, and sharing out the
/// whole row, except for a button on its own.
fn ways_on(ui: &mut egui::Ui, ways: Vec<(String, String, OverChoice)>) -> Option<OverChoice> {
    let gap = ui.spacing().item_spacing.x;
    let count = ways.len() as f32;
    let labels: Vec<f32> = (ways.iter())
        .map(|w| crate::style::button_group_width(ui, &[&w.0]))
        .collect();
    let spare = ui.available_width() - labels.iter().sum::<f32>() - gap * (count - 1.0);
    // The longest labels trim the space inside the buttons a little.
    let pad = ui.spacing().button_padding.x;
    let trim = (-spare / (2.0 * count)).clamp(0.0, pad / 2.0);
    // Off the side of the card is as bad as off the bottom.
    crate::fit::note("game-over-buttons", -spare - 2.0 * count * trim);
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding.x -= trim;
        for ((label, tip, way), w) in ways.into_iter().zip(labels) {
            let mut button = egui::Button::new(RichText::new(label).ty(Type::Label))
                .wrap_mode(egui::TextWrapMode::Extend);
            let width = match count {
                1.0 => 260.0,
                _ => w - 2.0 * trim + (spare / count).max(0.0),
            };
            button = button.min_size(egui::vec2(width, BIG_BUTTON));
            let mut resp = ui.add(button);
            if !tip.is_empty() {
                resp = resp.on_hover_text(tip);
            }
            if resp.clicked() {
                chosen = Some(way);
            }
        }
    });
    chosen
}

/// How much of the window the card needs under its page: the offer to lead
/// the opposition, the buttons and the card's own edge.
fn foot(ui: &egui::Ui, pitch: Option<RichText>) -> f32 {
    let gap = ui.spacing().item_spacing.y;
    let pitch = pitch.map_or(0.0, |text| {
        let wrap = Some(egui::TextWrapMode::Wrap);
        let font = egui::FontSelection::Default;
        let galley = egui::WidgetText::from(text).into_galley(ui, wrap, ui.available_width(), font);
        galley.size().y + gap + 4.0
    });
    10.0 + pitch + BIG_BUTTON + CARD_FOOT
}

/// The ending's headline and the paragraph under it.
fn ending_text(game: &Game) -> (String, String) {
    let content = &game.content;
    let cfg = &content.world.game;
    match &game.state.ending {
        Some(Ending::Retired { terms }) => (
            lang::t("over.retired.title").to_string(),
            lang::fill(
                "over.retired.text",
                &[("terms", &terms), ("country", &cfg.country)],
            ),
        ),
        Some(Ending::LostElection { term, share }) => {
            let why = game
                .state
                .elections
                .last()
                .and_then(|el| el.count.as_ref())
                .map(|c| c.explain(content).join(" "))
                .unwrap_or_default();
            (
                lang::t("over.lost.title").to_string(),
                lang::fill(
                    "over.lost.text",
                    &[
                        ("term", &term),
                        ("share", &format!("{share:.1}")),
                        ("why", &why),
                    ],
                ),
            )
        }
        Some(Ending::CabinetCollapse { .. }) => {
            let names = game.resigned_names();
            (
                lang::t("over.cabinet.title").to_string(),
                lang::fill(
                    "over.cabinet.text",
                    &[
                        ("text", &content.world.cabinet.collapse_text),
                        ("names", &names.join(", ")),
                    ],
                ),
            )
        }
        Some(Ending::Collapse { text, .. }) => (lang::t("over.fallen").to_string(), text.clone()),
        Some(Ending::Opposition { seats, .. }) => {
            let text = content
                .world
                .election
                .opposition
                .as_ref()
                .map(|o| o.ending_text.trim().to_string())
                .unwrap_or_default();
            (
                lang::t("over.opposition.title").to_string(),
                lang::fill(
                    "over.opposition.text",
                    &[
                        ("party", &content.world.election.party),
                        ("seats", &seats),
                        ("text", &text),
                    ],
                ),
            )
        }
        Some(Ending::Scenario { quarters, result }) => (
            result.label().to_string(),
            lang::fill("over.scenario", &[("quarters", &quarters)]),
        ),
        None => ("…".into(), String::new()),
    }
}

/// The player's leader (#103): portrait, name, party and age.
fn leader_strip(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits) {
    let Some(l) = &game.content.leader else {
        return;
    };
    let title = &game.content.world.game.leader_title;
    let name = if l.name.is_empty() {
        lang::fill("common.the_title", &[("title", &title)])
    } else {
        format!("{title} {}", l.name)
    };
    ui.horizontal(|ui| {
        portraits.show(ui, &l.portrait, &name, 64.0, false);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new(&name).ty(Type::Lead));
            ui.label(
                RichText::new(lang::fill(
                    "over.leader",
                    &[("party", &l.party), ("age", &l.age)],
                ))
                .ty(Type::Small)
                .color(palette().muted),
            );
        });
    });
    ui.add_space(8.0);
}

/// The first page: how it ended, how long you lasted and how each
/// election went.
fn verdict(ui: &mut egui::Ui, game: &Game, body: &str, news: Option<&News>) {
    ui.label(RichText::new(body).ty(Type::Body));
    if let Some(news) = news {
        ui.add_space(6.0);
        // A gold result fills the card, so large text leaves no room to
        // print these any larger.
        let size = match crate::style::line_spacing() {
            crate::style::LineSpacing::Wide => Type::Small,
            _ if crate::style::large_text() => Type::Body,
            _ => Type::Lead,
        };
        let best = lang::fill("over.new_best", &[("best", &news.best.label())]);
        icons::icon_label(ui, icons::medal(news.best), RichText::new(best), size);
        // One line for them all, so two unlocks still fit at the largest text.
        let names: Vec<String> = (news.unlocked.iter())
            .filter_map(|id| Some(game.content.scenario_def(id)?.name.clone()))
            .chain(news.rewards.iter().map(sim::Reward::label))
            .collect();
        if !names.is_empty() {
            let open = (Icon::Unlocked, palette().good);
            let text = lang::fill("title.start.unlocked", &[("what", &names.join(", "))]);
            icons::icon_label(ui, open, RichText::new(text), size);
        }
    }
    goal_result(ui, game);
    ui.add_space(12.0);
    ui.label(
        RichText::new(lang::fill(
            "over.summary",
            &[
                ("months", &game.month()),
                ("score", &Score::of(game).map_or(0, Score::points)),
                ("lean", &game.lean_label()),
            ],
        ))
        .color(palette().muted),
    );
    if let Some(packs) = crate::packs::played_with(game) {
        let text = lang::fill("over.with_packs", &[("packs", &packs)]);
        ui.label(RichText::new(text).color(palette().muted));
    }
    for el in &game.state.elections {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang::fill(
                    "over.election",
                    &[("term", &el.term), ("share", &format!("{:.1}", el.share))],
                ))
                .color(palette().muted),
            );
            let (icon, color, word) = if el.won {
                (Icon::Tick, palette().good, lang::t("over.won"))
            } else {
                (Icon::Cross, palette().bad, lang::t("over.lost_word"))
            };
            icons::icon(ui, icon, color, 16.0).on_hover_text(word);
        });
    }
}

/// How the game went, quarter by quarter, or beside your other games (#82)
/// once there are any.
fn record(ui: &mut egui::Ui, game: &Game, profile: &Profile) {
    let this = compare::this_run(profile, game);
    if this.is_none() || profile.runs.len() < 2 {
        run_chart(ui, game, CHART);
        return;
    }
    let id = egui::Id::unique("over_compare");
    let mut beside = crate::memory::game(ui.ctx())
        .get(id)
        .unwrap_or_else(|| crate::screenshot::COMPARE.load(std::sync::atomic::Ordering::Relaxed));
    if beside {
        compare::compare(ui, &game.content, profile, this, COMPARED);
    } else {
        // As tall as the comparison, so the button stays put.
        run_chart(ui, game, COMPARED as f32 * compare::ROW_STEP);
    }
    ui.add_space(4.0);
    let names = [lang::t("over.compare"), lang::t("over.this_game")];
    let w = crate::style::button_group_width(ui, &names);
    let button = crate::style::button(names[usize::from(beside)]);
    if ui.add(button.min_size(egui::vec2(w, 0.0))).clicked() {
        beside = !beside;
        crate::memory::game(ui.ctx()).set(id, beside);
    }
}

/// The second page (#83): the score and where it came from, a daily
/// challenge's best, and the seed to pass on.
fn seed_and_score(ui: &mut egui::Ui, game: &Game, profile: &Profile) {
    let Some(score) = Score::of(game) else { return };
    let body = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).ty(Type::Body));
    };
    section(ui, lang::t("over.score.title"));
    ui.label(
        RichText::new(score.points().to_string())
            .ty(Type::Heading)
            .color(palette().gold),
    );
    let share = match game.state.elections.last() {
        Some(_) => lang::t("over.score.of_vote"),
        None => lang::t("over.score.in_polls"),
    };
    let terms = (score.terms * 100.0).round() / 100.0;
    body(
        ui,
        lang::fill(
            "over.score.sum",
            &[
                ("terms", &terms),
                ("votes", &format!("{:.1}", score.share)),
                ("share", &share),
            ],
        ),
    );
    if let Some(date) = seeds::daily_of(profile, game) {
        let day = super::title::long_date(date).unwrap_or_else(|| date.to_string());
        let best = profile.daily.get(date).copied().flatten();
        let best = best.map_or(String::new(), |n| {
            lang::fill("over.score.daily_best", &[("n", &n)])
        });
        body(
            ui,
            lang::fill("over.score.daily", &[("day", &day), ("best", &best)]),
        );
    }
    if game.skips_subjects() {
        let why = lang::t("over.score.skipped");
        body(ui, why.into());
    }

    ui.add_space(12.0);
    section(ui, lang::t("over.score.seed"));
    let seed = game.state.seed.to_string();
    // As tall as the button, so the number sits level with it.
    let row = egui::vec2(ui.available_width(), 36.0);
    let level = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(row, level, |ui| {
        ui.label(RichText::new(&seed).ty(Type::Lead).color(palette().gold));
        ui.add_space(8.0);
        // The button says so for a moment after a copy.
        let copied = egui::Id::unique("seed_copied");
        let now = ui.input(|i| i.time);
        let until = crate::memory::game(ui.ctx())
            .get::<f64>(copied)
            .unwrap_or(0.0);
        let label = if now < until {
            lang::t("over.score.copied")
        } else {
            lang::t("over.score.copy")
        };
        if ui.add(crate::style::button(label)).clicked() {
            ui.ctx().copy_text(seed.clone());
            crate::memory::game(ui.ctx()).set(copied, now + 2.0);
            ui.ctx().request_repaint_after_secs(2.0);
        }
    });
    // An inherited country isn't in the seed.
    if game.state.inheritance.is_some() {
        let why = lang::t("over.score.inherited");
        body(ui, why.into());
        return;
    }
    if let Some(packs) = crate::packs::played_with(game) {
        let why = lang::fill("over.score.packs", &[("packs", &packs)]);
        body(ui, why);
        return;
    }
    let start = game.content.active_scenario();
    let start = start.map_or(String::new(), |s| {
        lang::fill("over.score.with_start", &[("name", &s.name)])
    });
    body(ui, lang::fill("over.score.others", &[("start", &start)]));
    // A picked seed starts without extras, so it wouldn't be this game.
    if game.has_extras() {
        body(ui, lang::t("over.score.extras").into());
    }
}

/// A scenario's goal, which conditions held, and the gold target once the
/// goal is met. Losing office early fails the goal whatever the figures
/// say, so then only the goal itself is shown.
fn goal_result(ui: &mut egui::Ui, game: &Game) {
    let (Some(goal), Some(result)) = (game.content.goal(), game.scenario_result()) else {
        return;
    };
    ui.add_space(10.0);
    section(ui, lang::t("over.goal.title"));
    ui.label(RichText::new(goal.target.summary.trim()).ty(Type::Body));
    if !matches!(game.state.ending, Some(Ending::Scenario { .. })) {
        ui.label(
            RichText::new(lang::fill(
                "over.goal.stay",
                &[
                    ("result", &result.label()),
                    ("quarters", &game.content.last_turn()),
                ],
            ))
            .ty(Type::Body)
            .color(palette().bad),
        );
        return;
    }
    goal_checks(ui, game, false);
    if let Some(gold) = goal
        .gold
        .as_ref()
        .filter(|_| result != ScenarioResult::Failed)
    {
        ui.add_space(6.0);
        section(ui, lang::t("over.goal.gold"));
        ui.label(RichText::new(gold.summary.trim()).ty(Type::Body));
        goal_checks(ui, game, true);
    }
}

/// The goal's conditions (or its gold target's), ticked or crossed.
fn goal_checks(ui: &mut egui::Ui, game: &Game, gold: bool) {
    for c in game.goal_checks().iter().filter(|c| c.gold == gold) {
        let (icon, color) = if c.met {
            (Icon::Tick, palette().good)
        } else {
            (Icon::Cross, palette().bad)
        };
        icons::icon_label(ui, (icon, color), RichText::new(&c.text), Type::Small);
    }
}

/// The parts of the truth page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Truth {
    /// The handover file's notes against the ministers as they were (#446):
    /// a page of them, counted from 0.
    Handover(usize),
    /// With `briefed` on, the truth about your ministers' figures, in pages
    /// like the notes.
    Figures(usize),
}

impl Truth {
    /// The parts this run has, with room for `(notes, figures)`
    /// lines on a page.
    fn shown(game: &Game, briefed: bool, (notes, figures): (usize, usize)) -> Vec<Truth> {
        let pages = game.dossier().len().div_ceil(notes);
        let mut out: Vec<Truth> = (0..pages).map(Truth::Handover).collect();
        if briefed {
            let pages = game.briefing_reveal().len().div_ceil(figures);
            out.extend((0..pages).map(Truth::Figures));
        }
        out
    }

    fn label(self) -> String {
        let (name, page) = match self {
            Truth::Handover(page) => (lang::t("over.truth.ministers"), page),
            Truth::Figures(page) => (lang::t("over.truth.figures"), page),
        };
        match page {
            0 => name.to_string(),
            _ => format!("{name} {}", page + 1),
        }
    }
}

/// What was really going on: the handover file's verdict and the shaded
/// figures, one tab each, or two where the text is large.
fn truth(ui: &mut egui::Ui, game: &Game, briefed: bool) {
    let room = truth_page(ui);
    let each = room.1;
    let parts = Truth::shown(game, briefed, room);
    let id = ui.scope_id().with("truth_tab");
    let mut tab = crate::memory::game(ui.ctx()).get::<usize>(id).unwrap_or(0);
    if parts.len() > 1 {
        let labels: Vec<String> = parts.iter().map(|p| p.label()).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        if let Some(n) = crate::style::tab_strip(ui, &labels, tab) {
            tab = n;
        }
        crate::memory::game(ui.ctx()).set(id, tab);
        ui.add_space(6.0);
    }
    match parts.get(tab).or(parts.first()) {
        Some(Truth::Handover(page)) => handover_verdict(ui, game, *page),
        Some(Truth::Figures(page)) => {
            for line in game.briefing_reveal().iter().skip(page * each).take(each) {
                ui.label(RichText::new(line).ty(Type::Body));
            }
        }
        None => {}
    }
}

/// A decision on the Legacy page, or part of one with more consequences than
/// a page can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    decision: usize,
    echoes: Range<usize>,
}

/// Cuts the decisions into parts no taller than `room`. Each is given as the
/// height of its own lines and of each consequence. Later parts repeat the
/// decision's lines, so every page says what its consequences come from.
fn parts(decisions: &[(f32, Vec<f32>)], room: f32) -> Vec<Part> {
    let mut out = Vec::new();
    for (decision, (head, echoes)) in decisions.iter().enumerate() {
        let mut from = 0;
        let mut height = *head;
        for (n, echo) in echoes.iter().enumerate() {
            if height + echo > room && n > from {
                out.push(Part {
                    decision,
                    echoes: from..n,
                });
                (from, height) = (n, *head);
            }
            height += echo;
        }
        out.push(Part {
            decision,
            echoes: from..echoes.len(),
        });
    }
    out
}

/// How tall `add` is on the card, with the gap under it, without showing it.
fn height_of(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let space = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(ui.available_width(), f32::INFINITY),
    );
    let mut probe = ui.new_child(egui::UiBuilder::new().max_rect(space).invisible());
    add(&mut probe);
    probe.min_rect().height() + ui.spacing().item_spacing.y
}

/// The legacy recap, first half: the decisions that moved the country most
/// and what came of them, over as many pages as the window needs. `timed`:
/// some were timed, so one was the hardest. `below` is the height the card
/// needs under the list, down to the bottom of the window.
fn defining(ui: &mut egui::Ui, game: &Game, timed: bool, below: f32) {
    let r = sim::recap::recap(game);
    let heading = lang::t("over.legacy.title");
    if timed {
        ui.horizontal(|ui| {
            section(ui, heading);
            super::hardest::open_button(ui);
        });
    } else {
        section(ui, heading);
    }

    let room = ui.clip_rect().bottom() - ui.cursor().top() - below;
    let decisions: Vec<(f32, Vec<f32>)> = (r.defining.iter())
        .map(|d| {
            let head = height_of(ui, |ui| decision(ui, game, d, 0..0));
            let echoes = (0..d.echoes.len())
                .map(|n| height_of(ui, |ui| decision(ui, game, d, n..n + 1)) - head)
                .collect();
            (head, echoes)
        })
        .collect();
    let all: f32 = (decisions.iter())
        .map(|(head, echoes)| head + echoes.iter().sum::<f32>())
        .sum();
    // Whole decisions if they fit on one page, or else with room for the
    // page buttons.
    let most = if all <= room { room } else { room - TURNER };
    let parts = parts(&decisions, most);
    let heights: Vec<f32> = (parts.iter())
        .map(|p| {
            let (head, echoes) = &decisions[p.decision];
            head + echoes[p.echoes.clone()].iter().sum::<f32>()
        })
        .collect();
    let pages = split(&heights, room);
    let tallest = (pages.iter())
        .map(|p| heights[p.clone()].iter().sum::<f32>())
        .fold(0.0, f32::max);
    let turner = if pages.len() > 1 { TURNER } else { 0.0 };
    crate::fit::note("legacy-pages", tallest + turner - room);

    let id = egui::Id::unique("legacy_page");
    let mut page = crate::memory::game(ui.ctx())
        .get::<usize>(id)
        .unwrap_or(0)
        .min(pages.len() - 1);
    let top = ui.cursor().top();
    for p in &parts[pages[page].clone()] {
        decision(ui, game, &r.defining[p.decision], p.echoes.clone());
    }
    if pages.len() > 1 {
        // As tall as the longest page, so the buttons stay put.
        ui.add_space((top + tallest - ui.cursor().top()).max(0.0));
        page = page_turner(
            ui,
            [lang::t("common.previous"), lang::t("common.next")],
            page,
            pages.len(),
        );
        crate::memory::game(ui.ctx()).set(id, page);
    }
}

/// One decision, what it did on the day and some of what came of it.
fn decision(ui: &mut egui::Ui, game: &Game, d: &Defining, echoes: Range<usize>) {
    let pal = palette();
    let inks = (pal.good, pal.bad);
    let o = &d.origin;
    let more = if echoes.start > 0 {
        lang::t("over.legacy.continued")
    } else {
        ""
    };
    ui.label(
        RichText::new(format!(
            "{}  {} — {}{more}",
            when(game, o.turn),
            o.cause(),
            o.choice
        ))
        .ty(Type::Body),
    );
    ui.indent(("defining", o.turn, &o.dilemma), |ui| {
        changes_row_in(ui, &game.content, &d.immediate, false, inks);
        for (turn, text, fx) in &d.echoes[echoes] {
            ui.label(
                RichText::new(lang::fill(
                    "over.legacy.because",
                    &[("date", &when(game, *turn)), ("what", &text)],
                ))
                .ty(Type::Caption)
                .color(pal.echo),
            );
            changes_row_in(ui, &game.content, fx, false, inks);
        }
    });
}

/// The legacy recap, second half: the press's slant, the walk-outs, the
/// roads not taken and every decision you made.
fn politics(ui: &mut egui::Ui, game: &Game) {
    let r = sim::recap::recap(game);
    let pal = palette();
    section(ui, lang::t("over.politics.title"));
    ui.label(
        RichText::new(lang::fill(
            "over.politics.lean",
            &[("lean", &game.lean_label().to_lowercase())],
        ))
        .ty(Type::Small),
    );
    if let Some(p) = r.press {
        let cost: &[lang::Value] = &[("n", &p.quarters), ("cost", &-p.total)];
        let text = match p.quarters {
            1 => lang::fill("over.politics.press_one", cost),
            _ => lang::fill("over.politics.press", cost),
        };
        ui.label(RichText::new(text).ty(Type::Small));
    }

    if !r.resignations.is_empty() {
        ui.add_space(10.0);
        section(ui, lang::t("over.politics.walked"));
        for w in &r.resignations {
            let text = match &w.over {
                Some(o) => lang::fill(
                    "over.politics.resigned_over",
                    &[
                        ("name", &w.name),
                        ("title", &o.title),
                        ("choice", &o.choice),
                    ],
                ),
                None => lang::fill("over.politics.resigned", &[("name", &w.name)]),
            };
            ui.label(RichText::new(text).ty(Type::Small));
        }
    }

    if r.unseen > 0 {
        ui.add_space(10.0);
        section(ui, lang::t("over.politics.roads"));
        let mut line = lang::fill(
            "over.politics.unseen",
            &[("n", &r.unseen), ("of", &r.total)],
        );
        if let Some(t) = &r.missed_example {
            line.push_str(&lang::fill("over.politics.never_faced", &[("title", &t)]));
        }
        ui.label(RichText::new(line).ty(Type::Small).color(pal.muted));
    }

    if game.state.history.len() > r.defining.len() {
        ui.add_space(6.0);
        egui::CollapsingHeader::new(crate::style::section_text(&lang::fill(
            "over.politics.every",
            &[("n", &game.state.history.len())],
        )))
        .id_salt("every_decision")
        .icon(crate::widgets::icons::fold_icon)
        .show(ui, |ui| {
            for o in &game.state.history {
                ui.label(
                    RichText::new(format!(
                        "{}  {} — {}",
                        when(game, o.turn),
                        o.cause(),
                        o.choice
                    ))
                    .ty(Type::Caption),
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(decision: usize, echoes: Range<usize>) -> Part {
        Part { decision, echoes }
    }

    #[test]
    fn a_decision_that_fits_stays_whole() {
        let list = [(40.0, vec![30.0, 30.0]), (40.0, vec![])];
        assert_eq!(parts(&list, 100.0), [part(0, 0..2), part(1, 0..0)]);
    }

    #[test]
    fn a_long_decision_is_cut_between_consequences_and_keeps_them_all() {
        let list = [(40.0, vec![30.0; 5])];
        assert_eq!(
            parts(&list, 100.0),
            [part(0, 0..2), part(0, 2..4), part(0, 4..5)]
        );
        // One too tall for any page still shows, on its own.
        let list = [(40.0, vec![90.0, 30.0])];
        assert_eq!(parts(&list, 100.0), [part(0, 0..1), part(0, 1..2)]);
    }
}
