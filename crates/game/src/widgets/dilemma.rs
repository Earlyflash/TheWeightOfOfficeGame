//! The dilemma card: briefing, options and ministers' advice.
//!
//! The dilemma is an opened cabinet folder on the desk, and each option a
//! paper slip in it; the one you pick gets a red rubber stamp.

use super::cabinet::{Line, cabinet_room};
use super::danger::SinkWarning;
use super::frame::{self, Kind, Pixel};
use super::icons::{ICON, Icon, icon_px, paint_icon};
use super::{View, advisor_name, changes_row_in};
use crate::assets::whole_scale;
use crate::keys::Keys;
use crate::lang;
use crate::portraits::{NATIVE, Portraits};
use crate::style::{Type, TypeExt};
use crate::style::{large_text, palette};
use eframe::egui::{self, Align, Align2, Layout, Pos2, RichText, Shape, Stroke};
use eframe::egui::{Rect, Vec2, epaint::TextShape};
use sim::content::{Choice, Effects, FACTION_BANDS, STAT_BANDS, Stance};
use sim::{CabinetVote, Game, Spend};

/// Widest the event picture may be drawn, in points: 48px art at 2x.
const PICTURE_WIDTH: f32 = 96.0;
/// The picture's width in the packed layout for short windows (#173).
const PICTURE_COMPACT: f32 = 64.0;

/// Below this window height, in points, a paper's longest memories are set a
/// size smaller in large text (#488).
const SHORT_WINDOW: f32 = 900.0;

/// What the player decided on the dilemma card.
pub(crate) enum Decision {
    /// Took this option (index into the dilemma's options), spending
    /// political capital on it or not.
    Choose(usize, Option<Spend>),
    /// "Sleep on it": put the dilemma off for now.
    Defer,
    /// Put it to a cabinet vote, which then binds the player.
    Vote,
    /// Believe this minister's account of the facts, or nobody's (#210).
    Back(Option<String>),
    /// Ask this minister to put their account in writing (#624).
    Write(String),
    /// An urgent dilemma's countdown ran out: events decide.
    TimeOut,
}

/// Returns the player's decision, once they have picked an option and
/// confirmed it, or chosen to sleep on it.
///
/// Every option is a compact row, so a five-option dilemma fits on a
/// 1280x720 screen without scrolling. Clicking a row selects it and brings
/// up that option's ministers beside the list (below it on narrow windows);
/// a second button commits the decision.
pub(crate) fn dilemma_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    view: View,
    keys: Keys,
) -> Option<Decision> {
    let d = game.current_dilemma()?;
    let content = &game.content;
    let options = game.available_options();
    // Remember the selection per dilemma (and turn, for repeatable ones).
    let key = selection_key(game);
    let mut selected: Option<usize> = crate::memory::game(ui.ctx()).get(key).flatten();
    // Once the cabinet has voted, only what carried is open.
    let vote = game.vote();
    let order: Vec<usize> = match vote {
        Some(v) => vec![v.option],
        None => options.iter().map(|&(i, _)| i).collect(),
    };
    selected = match vote {
        Some(v) => Some(v.option),
        None => crate::keys::select(&order, selected, keys),
    };
    let mut picked = None;
    // A narrow packed desk files the title on the tab instead (#173).
    let tab = if view.compact && view.narrow {
        title_tab(ui, game, &d.title)
    } else {
        let label = super::crisis::paper_tab(game)
            .unwrap_or_else(|| lang::fill("dilemma.tab", &[("n", &(game.state.turn + 1))]));
        Tab {
            label,
            tip: None,
            vote: vote_labels()[0],
        }
    };
    let body = |ui: &mut egui::Ui| {
        if super::breaking::breaking_news(ui, game, view) {
            picked = Some(Decision::TimeOut);
        }
        let briefer = d.advisor.as_deref().and_then(|a| content.advisor(a));
        // The event's picture beside its headline and briefer (#72). The
        // packed layout for short windows (#173) draws it smaller and beside
        // the briefing too, leaves the briefer to the room (they hand you
        // the floor in their own bubble), and drops the heading when
        // breaking news already printed it as the paper's headline or a
        // narrow desk filed it on the folder's tab.
        let picture = if view.compact {
            PICTURE_COMPACT
        } else {
            PICTURE_WIDTH
        };
        // The longest memories drop a size in large text on a short window
        // (#488); a full HD one has room for them.
        let short = ui.ctx().content_rect().height() < SHORT_WINDOW;
        let crowded = short && large_text() && game.briefing().len() > 4;
        let recalled = if crowded { Type::Caption } else { Type::Small };
        // So does a long briefing at the widest line spacing, squeezed
        // between the side panel and an open chronicle (#565).
        let squeezed = short
            && crate::style::line_spacing() == crate::style::LineSpacing::Wide
            && ui.available_width() < SQUEEZED_BELOW
            && wordy(game);
        let told = if squeezed { Type::Small } else { Type::Body };
        let briefing = |ui: &mut egui::Ui| {
            for (i, para) in paragraphs(game.briefing()).iter().enumerate() {
                if i == 0 {
                    ui.label(RichText::new(para).ty(told));
                } else {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(para)
                            .ty(recalled)
                            .italics()
                            .color(palette().echo),
                    );
                }
            }
        };
        ui.horizontal_top(|ui| {
            // A narrow packed desk gives the briefing the picture's width.
            if !(view.compact && view.narrow) {
                crate::pictures::show(ui, portraits, d, picture);
            }
            ui.vertical(|ui| {
                let on_tab =
                    view.compact && ((view.narrow && !view.classic) || game.urgent().is_some());
                if !on_tab {
                    ui.label(
                        RichText::new(&d.title)
                            .ty(Type::Heading)
                            .color(palette().accent),
                    );
                    ui.add_space(6.0);
                }
                if let Some(a) = briefer.filter(|_| !view.compact) {
                    ui.label(
                        RichText::new(lang::fill(
                            "dilemma.briefs",
                            &[("name", &game.minister_name(&a.id)), ("role", &a.role)],
                        ))
                        .color(palette().accent)
                        .strong(),
                    );
                }
                if view.compact {
                    briefing(ui);
                    not_to_be_told(ui, d);
                }
            });
        });
        if !view.compact {
            briefing(ui);
            not_to_be_told(ui, d);
        }
        let gap = if view.compact { 4.0 } else { 10.0 };
        ui.add_space(gap);
        let briefer_id = briefer.map(|a| a.id.as_str());
        let lines = match vote {
            Some(v) => vote_lines(game, &options, v),
            None => room_lines(game, &options, selected, briefer_id, view),
        };
        // Every option's speeches, so the room keeps one height for the
        // whole dilemma instead of jumping as the selection changes.
        let alternatives: Vec<_> = options
            .iter()
            .map(|&(i, _)| Some(i))
            .chain([None].into_iter().filter(|_| !game.accounts().is_empty()))
            .map(|i| room_lines(game, &options, i, briefer_id, view))
            .collect();
        cabinet_room(
            ui,
            game,
            portraits,
            &lines,
            &alternatives,
            view.hidden_stats,
            view.compact,
        );
        ui.add_space(gap);
        if let Some(d) = super::accounts::accounts_row(ui, game, keys, view.compact) {
            picked = Some(d);
        }
        option_list(ui, game, portraits, &options, view, &mut selected);
        // Nobody speaks for an option while the minister answers.
        if let Some(Decision::Write(_)) = picked {
            selected = None;
        }
        if let Some(v) = vote {
            selected = Some(v.option);
        }
        // A narrow packed desk puts Decide and Sleep on it up beside the
        // tab, a row less at the bottom (#173); the keys stay in the tips.
        let strip = crate::memory::sitting(ui.ctx()).get::<Rect>(tab_strip_id());
        let decided = match strip {
            Some(strip) if view.compact && view.narrow && !view.classic => {
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(strip)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                footer(&mut row, game, &options, selected, view, Some(tab.vote))
            }
            _ => footer(ui, game, &options, selected, view, None),
        };
        if let Some(d) = decided {
            picked = Some(d);
        }
        if keys.defer && game.can_defer() {
            picked = Some(Decision::Defer);
        }
        if keys.vote && game.can_put_to_cabinet() {
            picked = Some(Decision::Vote);
        }
    };
    if view.classic {
        super::card_sized(ui, super::DILEMMA_WIDTH, 28.0, body);
    } else {
        // The sheet's margin inside the folder: slimmer on short desks,
        // slimmest when the desk is narrow too (#173).
        let margin = match (view.compact, view.narrow) {
            (true, true) => 6.0,
            (true, false) => 12.0,
            _ => 20.0,
        };
        folder(ui, super::DILEMMA_WIDTH, &tab, margin, body);
    }
    // Enter takes the selected option, as the Decide button does.
    if picked.is_none() && keys.confirm {
        picked = selected
            .filter(|s| order.contains(s))
            .map(|s| Decision::Choose(s, None));
    }
    if let Some(s) = selected.filter(|_| keys.capital) {
        super::capital::cycle(ui.ctx(), game, s);
    }
    // Both ways of deciding spend what was set aside for the option.
    if let Some(Decision::Choose(option, spend)) = &mut picked {
        *spend = super::capital::chosen_spend(ui.ctx(), game, *option);
    }
    crate::memory::game(ui.ctx()).set(key, selected);
    picked
}

/// On a secret briefing (#632): the stamp, why the reason can't be told, and
/// what the country sees instead.
fn not_to_be_told(ui: &mut egui::Ui, d: &sim::Dilemma) {
    let Some(s) = &d.classified else {
        return;
    };
    // In large text the whole marking would leave the lines too little width.
    let marking = if large_text() {
        lang::t("dilemma.secret.short")
    } else {
        lang::t("dilemma.secret.full")
    };
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        // Printed on the paper, not slanted like the stamp on a slip: a line
        // this long would run into the text around it.
        egui::Frame::new()
            .fill(palette().parchment)
            .stroke(Stroke::new(1.5, palette().stamp))
            .inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(marking)
                        .ty(Type::Label)
                        .color(palette().stamp),
                );
            });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(s.reason.trim()).ty(Type::Small));
            let sees = lang::fill("dilemma.secret.public", &[("story", &s.public.trim())]);
            ui.label(
                RichText::new(sees)
                    .ty(Type::Small)
                    .italics()
                    .color(palette().echo),
            );
        });
    });
}

/// Whether this paper recalls so much of your past that a short desk has to
/// pack it tighter (#480). Large text gets there a line sooner (#488).
fn long_memory(game: &Game) -> bool {
    game.briefing().len() > if large_text() { 2 } else { 3 }
}

/// A briefing this long (characters) runs to five lines in large text, which
/// a list of four options leaves no room for on a short desk.
const LONG_BRIEFING: usize = 340;
/// A paper narrower than this has the chronicle open beside it.
const SQUEEZED_BELOW: f32 = 800.0;

/// How many slips the paper holds, the ones closed to you included.
fn slips(game: &Game) -> usize {
    game.available_options().len() + game.closed_options().len()
}

/// Whether the briefing is long and so is the list of options (#565). What
/// is printed under a secret briefing counts too.
fn wordy(game: &Game) -> bool {
    let len = |t: &str| t.chars().count();
    let secret = (game.current_dilemma())
        .and_then(|d| d.classified.as_ref())
        .map_or(0, |s| len(&s.reason) + len(&s.public));
    let told = game.briefing().first().map_or(0, |t| len(t));
    slips(game) > 3 && told + secret > LONG_BRIEFING
}

/// Whether a long list of options ends with raiding your great project (#578).
fn raided(game: &Game) -> bool {
    let options = game.available_options();
    slips(game) > 3 && options.iter().any(|(_, o)| o.raids_project)
}

/// Whether a slip has a line about who you were before politics: an option
/// your past opens, or one it closes (#576).
fn past_shown(game: &Game) -> bool {
    let options = game.available_options();
    !game.closed_options().is_empty() || options.iter().any(|(_, c)| game.open_because(c).is_some())
}

/// Whether a short desk has to pack this paper tighter: it recalls a lot, a
/// full list of options has a line about your past, or in large text it has
/// the row for whose account you believe (#210), a long briefing over a long
/// list of options, an offer to raid your great project at the end of one,
/// a secret briefing's stamp and lines, or breaking news over a long list.
pub(crate) fn full_paper(game: &Game) -> bool {
    long_memory(game)
        || (past_shown(game) && slips(game) > if large_text() { 3 } else { 4 })
        || (large_text()
            && (!game.accounts().is_empty()
                || wordy(game)
                || raided(game)
                || (game.urgent().is_some() && slips(game) > 3)
                || game
                    .current_dilemma()
                    .is_some_and(|d| d.classified.is_some())))
}

/// The briefing and the lines that recall your past, two or more of those
/// run together as one paragraph, so that a paper with a long memory doesn't
/// push Decide off the window (#480).
fn paragraphs(mut briefing: Vec<String>) -> Vec<String> {
    if briefing.len() > 2 {
        let recalled = briefing.split_off(1).join(" ");
        briefing.push(recalled);
    }
    briefing
}

/// Where the selected option of the current dilemma is kept (per game).
pub(super) fn selection_key(game: &Game) -> egui::Id {
    let id = game.current_dilemma().map(|d| d.id.as_str());
    egui::Id::unique(("selected-option", id, game.state.turn))
}

/// The option of the current dilemma the player has open.
pub(crate) fn selected_option(ctx: &egui::Context, game: &Game) -> Option<usize> {
    crate::memory::game(ctx).get(selection_key(game)).flatten()
}

/// Select option `index` of the current dilemma (for `--select`).
pub(crate) fn select_option(ctx: &egui::Context, game: &Game, index: usize) {
    crate::memory::game(ctx).set(selection_key(game), Some(index));
}

/// Whether the option slips lie two abreast: a long memory in large text
/// leaves no height for a long list (#488).
fn two_abreast(game: &Game, view: View) -> bool {
    view.compact && large_text() && long_memory(game) && slips(game) > 3
}

/// The space above and below the words on a slip. In large text a packed
/// list with a line about your past gives up a little on every slip, which
/// pays for that line (#576).
fn slip_pad(game: &Game, view: View) -> i8 {
    match view.compact {
        false => 6,
        true if large_text() && past_shown(game) => 2,
        true => 3,
    }
}

/// Whether the Capital button goes up beside Decide on the folder's tab. On
/// a slip half the paper wide it would push the label onto a second line, so
/// it goes there when the tab leaves room for it (#550).
fn capital_on_tab(ui: &egui::Ui, game: &Game, view: View) -> bool {
    if !two_abreast(game, view) || !view.narrow || view.classic {
        return false;
    }
    let Some(strip) = crate::memory::sitting(ui.ctx()).get::<Rect>(tab_strip_id()) else {
        return false;
    };
    let capital = super::capital::widest_label(ui, game) + button_gaps(ui);
    tab_buttons(ui, game, vote_labels()[0]) + capital <= strip.width()
}

/// What the cabinet vote's button says, longest first: a long title on the
/// folder's tab leaves less room beside it (#605).
fn vote_labels() -> [&'static str; 3] {
    [
        lang::t("dilemma.vote.button"),
        lang::t("dilemma.vote.button_short"),
        lang::t("dilemma.vote.button_shortest"),
    ]
}

/// What a button takes up beyond its words: its padding and the gap after it.
fn button_gaps(ui: &egui::Ui) -> f32 {
    2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

/// The width of the buttons filed beside the folder's tab, with `vote` on
/// the cabinet's.
fn tab_buttons(ui: &egui::Ui, game: &Game, vote: &str) -> f32 {
    let mut words = vec![match game.vote() {
        Some(_) => lang::t("dilemma.carry_out"),
        None => lang::t("dilemma.decide"),
    }];
    if game.can_defer() {
        words.push(lang::t("dilemma.sleep"));
    }
    if game.can_put_to_cabinet() {
        words.push(vote);
    }
    words
        .iter()
        .map(|w| text_width(ui, w) + button_gaps(ui))
        .sum()
}

/// What the folder's tab says.
struct Tab {
    label: String,
    /// The whole title, shown on hover when the label had to cut it short.
    tip: Option<String>,
    /// The cabinet vote button's words, when the buttons sit beside the tab.
    vote: &'static str,
}

/// The paper's title on the folder's tab, fitted beside the buttons there
/// (#605). When they would meet, the paper's number goes first, then the
/// vote's button shortens, and only then does the title lose its last words.
fn title_tab(ui: &egui::Ui, game: &Game, title: &str) -> Tab {
    let width = ui.available_width().min(super::DILEMMA_WIDTH);
    let room = |vote| width - TAB_CHROME - tab_buttons(ui, game, vote);
    let fits = |label: &str, vote| text_width(ui, label) <= room(vote);
    let tab = |label: String, vote| Tab {
        label,
        tip: None,
        vote,
    };
    let numbered = lang::fill(
        "dilemma.tab_titled",
        &[("n", &(game.state.turn + 1)), ("title", &title)],
    );
    if fits(&numbered, vote_labels()[0]) {
        return tab(numbered, vote_labels()[0]);
    }
    if let Some(vote) = vote_labels().into_iter().find(|v| fits(title, v)) {
        return tab(title.to_string(), vote);
    }
    let vote = vote_labels()[vote_labels().len() - 1];
    let mut words: Vec<&str> = title.split(' ').collect();
    let cut = |words: &[&str]| format!("{}…", words.join(" ").trim_end_matches([',', ':']));
    while words.len() > 1 && !fits(&cut(&words), vote) {
        words.pop();
    }
    Tab {
        label: cut(&words),
        tip: Some(title.to_string()),
        vote,
    }
}

fn option_list(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    options: &[(usize, &Choice)],
    view: View,
    selected: &mut Option<usize>,
) {
    ui.scope(|ui| {
        // The packed layout sets the slips closer together (#343).
        if view.compact {
            // A line about your past is paid for between the slips too.
            let tight = slip_pad(game, view) < 3;
            ui.spacing_mut().item_spacing.y = if tight { 0.0 } else { 4.0 };
        }
        let abreast = if two_abreast(game, view) { 2 } else { 1 };
        let closed = game.closed_options();
        let count = options.len() + closed.len();
        let mut slip = |ui: &mut egui::Ui, n: usize| {
            // What your past closes comes last, without a number.
            let Some(&(i, c)) = options.get(n) else {
                let (c, reason) = closed[n - options.len()];
                closed_row(ui, game, (c, reason), view);
                return;
            };
            let on = *selected == Some(i);
            if option_row(ui, game, portraits, (i, c), n + 1, view, on) {
                *selected = Some(i);
            }
        };
        if abreast > 1 {
            ui.spacing_mut().item_spacing.y = 3.0;
            // Each column stacks on its own, so a slip whose label or
            // estimates wrap leaves no gap beside it (#550).
            ui.columns(abreast, |cols| {
                for n in 0..count {
                    slip(&mut cols[n % abreast], n);
                }
            });
            return;
        }
        for n in 0..count {
            slip(ui, n);
            if !view.compact {
                ui.add_space(6.0);
            }
        }
    });
}

/// Who speaks in the cabinet room: with an option selected, each minister
/// for or against it; before that, the briefing minister handing you the
/// floor (and, with "Ministers brief the numbers" on, their figures). When two
/// ministers disagree about the facts, they give their accounts instead.
fn room_lines<'a>(
    game: &'a Game,
    options: &[(usize, &'a Choice)],
    selected: Option<usize>,
    briefer: Option<&'a str>,
    view: View,
) -> Vec<Line<'a>> {
    let Some(&(_, c)) = selected.and_then(|s| options.iter().find(|(i, _)| *i == s)) else {
        if !game.accounts().is_empty() {
            return game.accounts().iter().map(|a| account(game, a)).collect();
        }
        return briefer
            .map(|id| {
                let (name, role) = advisor_name(game, id);
                Line {
                    advisor: id,
                    header: name.to_string(),
                    role: role.to_string(),
                    stance: None,
                    text: match figures(game, id, view).filter(|_| view.briefed) {
                        Some(f) => lang::fill("dilemma.floor_figures", &[("figures", &f)]),
                        None => lang::t("dilemma.floor").into(),
                    },
                    color: palette().accent,
                    ballot: false,
                }
            })
            .into_iter()
            .collect();
    };
    game.advice(c)
        .map(|a| {
            let (name, role) = advisor_name(game, &a.advisor);
            let (mark, color) = match a.stance {
                Stance::For => ((Icon::Tick, lang::t("dilemma.stance.for")), palette().good),
                Stance::Against => (
                    (Icon::Cross, lang::t("dilemma.stance.against")),
                    palette().bad,
                ),
            };
            Line {
                advisor: &a.advisor,
                header: name.to_string(),
                role: role.to_string(),
                stance: Some(mark),
                text: format!("“{}”", a.text),
                color,
                ballot: false,
            }
        })
        .collect()
}

/// A minister's account of the facts, in their own bubble, with what they
/// said if you asked for it in writing.
fn account<'a>(game: &'a Game, a: &'a sim::Account) -> Line<'a> {
    let (name, role) = advisor_name(game, &a.advisor);
    let note = game
        .note()
        .filter(|n| game.accounts()[n.account].advisor == a.advisor);
    let text = match note {
        Some(n) => lang::fill(
            "dilemma.in_writing",
            &[("account", &a.text), ("note", &n.text)],
        ),
        None => format!("“{}”", a.text),
    };
    Line {
        advisor: &a.advisor,
        header: name.to_string(),
        role: role.to_string(),
        stance: None,
        text,
        color: palette().accent,
        ballot: false,
    }
}

/// The cabinet's vote, said aloud: each minister who voted, over their seat,
/// by the number on the option's slip. Abstentions are counted under the
/// options instead.
fn vote_lines<'a>(
    game: &'a Game,
    options: &[(usize, &Choice)],
    vote: &'a CabinetVote,
) -> Vec<Line<'a>> {
    vote.ballots
        .iter()
        .filter_map(|(id, ballot)| {
            let n = options.iter().position(|(i, _)| Some(*i) == *ballot)?;
            let (name, role) = advisor_name(game, id);
            let carried = *ballot == Some(vote.option);
            Some(Line {
                advisor: id,
                header: name.to_string(),
                role: role.to_string(),
                stance: None,
                text: lang::fill("dilemma.vote.aye", &[("n", &(n + 1))]),
                color: if carried {
                    palette().good
                } else {
                    palette().accent
                },
                ballot: true,
            })
        })
        .collect()
}

/// The count, in words: "Carried with 2 of 3 votes. 5 ministers abstained."
fn vote_summary(vote: &CabinetVote) -> String {
    let count = if vote.unanimous() {
        lang::t("dilemma.vote.unanimous").to_string()
    } else if vote.tied {
        lang::t("dilemma.vote.tied").to_string()
    } else {
        lang::fill(
            "dilemma.vote.carried",
            &[("won", &vote.count(vote.option)), ("cast", &vote.cast())],
        )
    };
    match vote.ballots.len() - vote.cast() {
        0 => count,
        1 => lang::fill("dilemma.vote.one_abstained", &[("count", &count)]),
        n => lang::fill("dilemma.vote.abstained", &[("count", &count), ("n", &n)]),
    }
}

/// What `advisor` tells you about the meters on their brief this quarter,
/// in their own bubble: numbers, or words under hidden stats.
fn figures(game: &Game, advisor: &str, view: View) -> Option<String> {
    let w = &game.content.world;
    let said: Vec<String> = game
        .briefings_by(advisor)
        .iter()
        .filter_map(|b| {
            let (m, bands) = match w.stats.iter().find(|m| m.id == b.meter) {
                Some(m) => (m, &STAT_BANDS[..]),
                None => (
                    w.factions.iter().find(|m| m.id == b.meter)?,
                    &FACTION_BANDS[..],
                ),
            };
            Some(if view.hidden_stats {
                format!("{} {}", m.name, super::Band::of(m, b.reported, bands).word)
            } else {
                format!("{} {}", m.name, b.reported)
            })
        })
        .collect();
    (!said.is_empty()).then(|| lang::fill("dilemma.figures", &[("figures", &said.join(", "))]))
}

/// The row under the options: the keys on the left, and on the right
/// "Sleep on it" (when the dilemma can be put off) beside the button that
/// commits the selected option. One row of fixed height whether or not an
/// option is picked, so picking one never pushes the button off a short
/// screen (#343). Filed beside the folder's tab on a narrow desk, `on_tab`
/// says what the cabinet vote's button is called there; the keys are left
/// out and the buttons are slimmer to fit the tab's height. Returns the
/// decision once a button is clicked.
fn footer(
    ui: &mut egui::Ui,
    game: &Game,
    options: &[(usize, &Choice)],
    selected: Option<usize>,
    view: View,
    on_tab: Option<&str>,
) -> Option<Decision> {
    let hint = on_tab.is_none();
    let chosen = selected.and_then(|s| options.iter().find(|(i, _)| *i == s));
    let mut picked = None;
    if view.compact {
        ui.spacing_mut().button_padding.y = if hint { 4.0 } else { 1.0 };
    } else {
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if game.vote().is_some() {
                lang::t("dilemma.carry_out")
            } else {
                lang::t("dilemma.decide")
            };
            let button = egui::Button::new(RichText::new(label).ty(Type::Label).strong())
                .fill(palette().accent.gamma_multiply(0.35))
                .stroke(Stroke::new(1.5, palette().accent));
            let resp = ui.add_enabled(chosen.is_some(), button);
            match chosen {
                Some(&(index, c)) => {
                    let mut tip = c.label.clone();
                    if !c.description.is_empty() {
                        tip = format!("{tip}\n\n{}", c.description);
                    }
                    if resp.on_hover_text(tip).clicked() {
                        picked = Some(Decision::Choose(index, None));
                    }
                }
                None => {
                    resp.on_disabled_hover_text(lang::t("dilemma.pick_first"));
                }
            }
            if sleep_on_it(ui, game) {
                picked = Some(Decision::Defer);
            }
            if put_to_cabinet(ui, game, on_tab.unwrap_or(vote_labels()[0])) {
                picked = Some(Decision::Vote);
            }
            if let Some(&(index, c)) = chosen.filter(|_| !hint && capital_on_tab(ui, game, view))
                && let Some(rect) = super::capital::tab_button(ui, game, index)
            {
                super::capital::capital_menu(ui, game, (index, c), rect, view.estimates);
            }
            if hint {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let spend =
                        selected.is_some_and(|s| !super::capital::open_to(game, s).is_empty());
                    key_hint(ui, game, options.len(), chosen.is_some(), spend);
                });
            }
        });
    });
    picked
}

/// The quiet words beside the buttons naming the keys, for playing without
/// a mouse.
fn key_hint(ui: &mut egui::Ui, game: &Game, options: usize, selected: bool, can_spend: bool) {
    use crate::pad::{Prompt, active, prompt};
    let ctx = ui.ctx().clone();
    if let Some(v) = game.vote() {
        let text = vote_summary(v);
        ui.add(egui::Label::new(RichText::new(text).ty(Type::Small)).wrap());
        return;
    }
    let mut parts = vec![if active(&ctx) {
        lang::fill("dilemma.keys.pick", &[("key", &prompt(&ctx, Prompt::Move))])
    } else {
        lang::fill("dilemma.keys.pick_number", &[("last", &options)])
    }];
    if selected {
        parts.push(lang::fill(
            "dilemma.keys.decide",
            &[("key", &prompt(&ctx, Prompt::Confirm))],
        ));
    }
    if game.can_defer() {
        parts.push(lang::fill(
            "dilemma.keys.sleep",
            &[("key", &prompt(&ctx, Prompt::Defer))],
        ));
    }
    if game.can_put_to_cabinet() {
        parts.push(lang::fill(
            "dilemma.keys.vote",
            &[("key", &prompt(&ctx, Prompt::Vote))],
        ));
    }
    if can_spend {
        parts.push(lang::fill(
            "dilemma.keys.capital",
            &[("key", &prompt(&ctx, Prompt::Capital))],
        ));
    } else {
        // One or the other: together they wrap at 1280 points wide.
        parts.push(lang::fill(
            "dilemma.keys.menu",
            &[("key", &prompt(&ctx, Prompt::Back))],
        ));
    }
    ui.add(
        egui::Label::new(
            RichText::new(parts.join(" · "))
                .ty(Type::Small)
                .color(palette().muted.gamma_multiply(0.8)),
        )
        .wrap(),
    );
}

/// A secondary pixel button beside Decide: the same pixel font, weight and
/// stroke, so they read as one row of buttons (#369); a muted fill keeps it
/// secondary.
fn quiet_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(text)
            .ty(Type::Label)
            .strong()
            .color(palette().muted),
    )
    .fill(palette().muted.gamma_multiply(0.12))
    .stroke(Stroke::new(1.5, palette().muted.gamma_multiply(0.7)))
}

/// "Treasury -3, Press -2": what a secondary button costs, for its tooltip.
fn price(game: &Game, cost: &Effects) -> String {
    let cost: Vec<String> = cost
        .iter()
        .map(|(k, v)| {
            let name = game
                .content
                .meter(k)
                .map_or(k.as_str(), |m| m.name.as_str());
            format!("{name} {v:+}")
        })
        .collect();
    cost.join(", ")
}

/// "Put it to cabinet" (#447), when a vote is open. Returns true when
/// clicked.
fn put_to_cabinet(ui: &mut egui::Ui, game: &Game, label: &str) -> bool {
    if !game.can_put_to_cabinet() {
        return false;
    }
    let left = match game.votes_left() {
        1 => lang::t("dilemma.vote.last").to_string(),
        n => lang::fill("dilemma.vote.left", &[("n", &n)]),
    };
    let hint = lang::fill(
        "dilemma.vote.about",
        &[
            (
                "cost",
                &price(game, &game.content.world.cabinet.vote_effects),
            ),
            ("left", &left),
        ],
    );
    ui.add(quiet_button(label)).on_hover_text(hint).clicked()
}

/// The secondary "Sleep on it" pixel button beside Decide, when the dilemma can be
/// put off. Returns true when clicked.
fn sleep_on_it(ui: &mut egui::Ui, game: &Game) -> bool {
    if !game.can_defer() {
        return false;
    }
    let cfg = &game.content.world.defer;
    let hint = lang::fill(
        "dilemma.sleep_about",
        &[("turns", &cfg.in_turns), ("cost", &price(game, &cfg.cost))],
    );
    ui.add(quiet_button(lang::t("dilemma.sleep")))
        .on_hover_text(hint)
        .clicked()
}

/// One option as a compact, clickable paper slip: its label, the expected effects
/// (with advisor estimates on) and the faces of the ministers for and
/// against. Returns true when clicked.
fn option_row(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    (index, c): (usize, &Choice),
    number: usize,
    view: View,
    selected: bool,
) -> bool {
    let content = &game.content;
    let vote = game.vote();
    let stroke = if selected {
        palette().stamp
    } else {
        palette().outline
    };
    let paper = if selected {
        palette().parchment
    } else {
        palette().parchment.gamma_multiply(0.9)
    };
    let spend = super::capital::chosen_spend(ui.ctx(), game, index).filter(|_| selected);
    let mut capital = None;
    let on_tab = capital_on_tab(ui, game, view);
    let estimates = |ui: &mut egui::Ui| {
        let ink = (palette().ink_good, palette().ink_bad);
        let fx = game.option_effects_with(c, spend);
        if !c.raids_project {
            changes_row_in(ui, content, &fx, view.hidden_stats, ink);
            return;
        }
        // It takes the great project's money (#578): the cost is the year.
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang::t("dilemma.project_year"))
                    .ty(Type::Caption)
                    .color(ink.1),
            );
            changes_row_in(ui, content, &fx, view.hidden_stats, ink);
        });
    };
    let stamp_word = match vote {
        Some(v) if v.tied => lang::t("dilemma.stamp.lot"),
        Some(_) => lang::t("dilemma.stamp.carried"),
        None => lang::t("dilemma.stamp.chosen"),
    };
    let mut squeezed = false;
    let pad = slip_pad(game, view);
    let frame = Pixel::new(Kind::Paper)
        .fill(paper)
        .outline(stroke)
        .margin(egui::Margin {
            left: STUB as i8 + 8,
            right: 10,
            top: pad,
            // Tight slips lose a pixel more below the words, where the
            // letters leave some air anyway.
            bottom: if pad < 3 { pad - 1 } else { pad },
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.visuals_mut().override_text_color = Some(palette().ink);
            // The faces sit at the top right, beside both the label and the
            // estimates, so they don't add a line of their own (#339).
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let spacing = ui.spacing().item_spacing;
                ui.spacing_mut().item_spacing.x = 2.0;
                let face = if view.compact { 20.0 } else { 26.0 };
                // A slip nobody voted for keeps the height its faces gave it.
                let mut face_h: f32 = 0.0;
                if vote.is_some() {
                    let ppp = ui.ctx().pixels_per_point();
                    let native = NATIVE as f32;
                    face_h = native * whole_scale(native, face, ppp) / ppp;
                }
                // Opponents rightmost, so the eye catches the cost first.
                for (stance, color) in [
                    (Stance::Against, palette().ink_bad),
                    (Stance::For, palette().ink_good),
                ] {
                    // After a cabinet vote, only the faces that voted for it.
                    let faces: Vec<&str> = match vote {
                        Some(v) if stance == Stance::For => v
                            .ballots
                            .iter()
                            .filter(|(_, b)| *b == Some(index))
                            .map(|(id, _)| id.as_str())
                            .collect(),
                        Some(_) => Vec::new(),
                        None => game
                            .advice(c)
                            .filter(|a| a.stance == stance)
                            .map(|a| a.advisor.as_str())
                            .collect(),
                    };
                    for id in &faces {
                        let (name, role) = advisor_name(game, id);
                        let face = portraits.show(ui, &game.portrait_id(id), name, face, false);
                        face_h = face_h.max(face.rect.height());
                        ui.painter().rect_stroke(
                            face.rect.expand(1.0),
                            2.0,
                            Stroke::new(1.5, color),
                            egui::StrokeKind::Outside,
                        );
                        let who: &[lang::Value] = &[("name", &name), ("role", &role)];
                        face.on_hover_text(match (vote, stance) {
                            (Some(_), _) => lang::fill("dilemma.face.voted", who),
                            (None, Stance::For) => lang::fill("dilemma.face.for", who),
                            (None, Stance::Against) => lang::fill("dilemma.face.against", who),
                        });
                    }
                    // A gap only after faces: with nobody against, the first
                    // face still ends where the other slips' do (#459).
                    if !faces.is_empty() {
                        ui.add_space(6.0);
                    }
                }
                if selected && !on_tab {
                    capital = super::capital::capital_button(ui, game, index, face_h);
                    if capital.is_some() {
                        ui.add_space(6.0);
                    }
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = spacing;
                    // Packed slips keep their lines close (#173).
                    if view.compact {
                        ui.spacing_mut().item_spacing.y = 2.0;
                    }
                    // A slip half the paper wide may be too narrow for the
                    // label and its stamp: the label wraps clear of the faces
                    // and the stub takes a tick instead (#488).
                    let label_w = text_width(ui, &c.label);
                    let stamp_w = if selected {
                        text_width(ui, stamp_word) + STAMP_PAD + ui.spacing().item_spacing.x
                    } else {
                        0.0
                    };
                    squeezed = label_w + stamp_w > ui.available_width();
                    // The label, its stamp and (packed) the warning that this
                    // could end the government and the estimates, on one line.
                    let line = |ui: &mut egui::Ui, warn: Option<&SinkWarning>, inline: bool| {
                        let label = egui::Label::new(
                            RichText::new(&c.label)
                                .ty(Type::Label)
                                .strong()
                                .color(palette().ink),
                        );
                        ui.add(if squeezed { label.wrap() } else { label });
                        if selected && !squeezed {
                            stamp(ui, stamp_word);
                        }
                        if let Some(warn) = warn {
                            ui.add_space(BESIDE);
                            warn.show(ui, palette().ink_bad);
                        }
                        if inline {
                            ui.add_space(BESIDE);
                            estimates(ui);
                        }
                    };
                    // The packed layout for short windows puts the estimates
                    // beside the label, a line per slip less, but only when
                    // they fit there: squeezed beside a long label they would
                    // wrap over more lines than they save (#173).
                    let inline = view.compact
                        && view.estimates
                        && one_line_width(ui, |ui| line(ui, None, true)) <= ui.available_width();
                    // So does the warning on a packed slip, in fewer words if
                    // it must: beside the label when nothing else is waiting
                    // for a line of its own, or else beside the estimates.
                    // Two warned slips would push Decide off a short window
                    // (#695).
                    let below = view.estimates && !inline;
                    let mut warn = SinkWarning::new(game, c, spend);
                    let mut beside = false;
                    if let Some(warn) = warn.as_mut().filter(|_| view.compact) {
                        let rest = if below {
                            one_line_width(ui, |ui| estimates(ui))
                        } else {
                            one_line_width(ui, |ui| line(ui, None, inline))
                        };
                        let gaps = BESIDE + 2.0 * ui.spacing().item_spacing.x;
                        let room = ui.available_width() - rest - gaps;
                        beside = warn.fit(room, |w| w.width(ui));
                    }
                    let on_label = warn.as_ref().filter(|_| beside && !below);
                    ui.horizontal(|ui| {
                        // A one-line slip centres its label on the faces.
                        if inline || !view.estimates {
                            ui.set_min_height(face_h);
                        }
                        line(ui, on_label, inline);
                    });
                    if let Some(warn) = warn.as_ref().filter(|_| !beside) {
                        // The label's line leaves air enough on a packed slip.
                        if view.compact {
                            ui.add_space(-ui.spacing().item_spacing.y);
                        }
                        warn.show(ui, palette().ink_bad);
                    }
                    // Picking a slip can push its estimates off the label's
                    // line. In a tight list they take over the line about
                    // your past, so the paper keeps its height (#576).
                    let crowded = selected && pad < 3 && below;
                    if let Some(reason) = game.open_because(c).filter(|_| !crowded) {
                        past_line(ui, reason);
                    }
                    match warn.as_ref().filter(|_| beside) {
                        Some(warn) if below => {
                            ui.horizontal(|ui| {
                                warn.show(ui, palette().ink_bad);
                                ui.add_space(BESIDE);
                                estimates(ui);
                            });
                        }
                        _ if below => estimates(ui),
                        _ => {}
                    }
                });
            });
        })
        .response;
    let mark = if selected && squeezed {
        Stub::Icon(Icon::Tick, palette().stamp)
    } else {
        Stub::Number(number)
    };
    tear_off_stub(ui.painter(), frame.rect, mark);
    let resp = ui.interact(frame.rect, frame.id.with("click"), egui::Sense::click());
    if resp.hovered() && !selected {
        ui.painter().rect_stroke(
            frame.rect,
            2.0,
            Stroke::new(1.5, palette().ink.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    let clicked = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    // Registered after the slip, so the button wins where they overlap.
    if let Some(rect) = capital {
        super::capital::capital_menu(ui, game, (index, c), rect, view.estimates);
    }
    clicked
}

/// The line on a slip that says what your past has to do with it (#575).
fn past_line(ui: &mut egui::Ui, reason: &str) {
    ui.label(
        RichText::new(reason)
            .ty(Type::Caption)
            .italics()
            .color(palette().ink),
    );
}

/// The slip of an option your past closes to you (#575): what it was, why
/// it isn't yours to take, and a padlock where its number would be.
fn closed_row(ui: &mut egui::Ui, game: &Game, (c, reason): (&Choice, &str), view: View) {
    let pad = slip_pad(game, view);
    let slip = Pixel::new(Kind::Paper)
        .fill(palette().manila)
        .outline(palette().outline)
        .margin(egui::Margin {
            left: STUB as i8 + 8,
            right: 10,
            top: pad,
            bottom: pad,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(&c.label).ty(Type::Label).color(palette().ink));
            past_line(ui, reason);
        })
        .response;
    let lock = Stub::Icon(Icon::Locked, palette().ink);
    tear_off_stub(ui.painter(), slip.rect, lock);
}

/// Where [`folder`] keeps the free wall beside its tab, for the frame it
/// is drawing.
fn tab_strip_id() -> egui::Id {
    egui::Id::unique("folder-tab-strip")
}

/// How wide `add` draws when nothing makes it wrap. Measured in an
/// invisible pass, so nothing is shown.
fn one_line_width(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let room = Rect::from_min_size(ui.cursor().min, Vec2::new(10_000.0, 1_000.0));
    let mut probe = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center))
            .sizing_pass()
            .invisible(),
    );
    add(&mut probe);
    probe.min_rect().width()
}

/// The gap between the things that share a line on a packed slip.
const BESIDE: f32 = 12.0;

/// Width of the numbered tear-off stub at the left of each option slip.
const STUB: f32 = 30.0;

/// How much wider the stamp is than its word: its border and slant.
const STAMP_PAD: f32 = 22.0;

/// The width of `text` as a slip's label, on one line.
pub(super) fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), Type::Label.font(), palette().ink)
        .size()
        .x
}

/// What a slip's stub shows: its number, a tick in stamp ink when it is
/// chosen and has no room for the stamp, or a padlock when it is closed.
#[derive(Clone, Copy)]
enum Stub {
    Number(usize),
    Icon(Icon, egui::Color32),
}

/// The slip's stub, cut off by a perforated line.
fn tear_off_stub(painter: &egui::Painter, slip: Rect, mark: Stub) {
    let x = slip.min.x + STUB;
    let mut y = slip.min.y + 3.0;
    while y < slip.max.y - 3.0 {
        let end = (y + 3.0).min(slip.max.y - 3.0);
        painter.line_segment(
            [Pos2::new(x, y), Pos2::new(x, end)],
            Stroke::new(1.0, palette().manila_dark),
        );
        y += 6.0;
    }
    let centre = Pos2::new(slip.min.x + STUB / 2.0, slip.center().y);
    let number = match mark {
        Stub::Number(n) => n,
        Stub::Icon(icon, ink) => {
            let ppp = painter.ctx().pixels_per_point();
            let px = icon_px(16.0, ppp);
            let at = centre - Vec2::splat(ICON as f32 * px / 2.0);
            paint_icon(painter, icon, ink, at, px, ppp);
            return;
        }
    };
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        number.to_string(),
        Type::Small.font(),
        palette().ink.gamma_multiply(0.7),
    );
}

/// A red rubber stamp, slightly askew, laid inline after the slip's label.
fn stamp(ui: &mut egui::Ui, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), Type::Label.font(), palette().stamp);
    let size = galley.size() + Vec2::new(STAMP_PAD - 8.0, 6.0);
    // Only as tall as the label it sits beside: the stamp's border may
    // overhang the line, so picking an option doesn't grow its slip (#343).
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(size.x + 8.0, galley.size().y),
        egui::Sense::hover(),
    );
    let centre = rect.center();
    let angle: f32 = -0.08;
    let (sin, cos) = angle.sin_cos();
    let turn = |v: Vec2| centre + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    let half = size / 2.0;
    let corners = [
        Vec2::new(-half.x, -half.y),
        Vec2::new(half.x, -half.y),
        Vec2::new(half.x, half.y),
        Vec2::new(-half.x, half.y),
    ]
    .map(turn);
    let ink = palette().stamp.gamma_multiply(0.85);
    ui.painter()
        .add(Shape::closed_line(corners.to_vec(), Stroke::new(2.0, ink)));
    let text_pos = turn(-galley.size() / 2.0);
    ui.painter()
        .add(TextShape::new(text_pos, galley, ink).with_angle(angle));
}

/// The folder's border around its sheet.
const EDGE: i8 = 12;
/// How far in the folder's tab starts.
const TAB_INSET: f32 = 18.0;
/// The tab's width beyond its words.
const TAB_PAD: f32 = 28.0;
/// The wall between the tab and the buttons beside it.
const TAB_GAP: f32 = 12.0;
/// Everything across the folder's top but the tab's words and the buttons.
const TAB_CHROME: f32 = TAB_INSET + TAB_PAD + TAB_GAP + EDGE as f32;

/// An opened manila folder: a labelled tab and back cover around the dark
/// sheet that holds the dilemma.
fn folder(
    ui: &mut egui::Ui,
    max_width: f32,
    tab: &Tab,
    sheet_margin: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    const TAB_H: f32 = 24.0;
    let width = ui.available_width().min(max_width);
    let galley = ui
        .painter()
        .layout_no_wrap(tab.label.clone(), Type::Label.font(), palette().ink);
    ui.vertical_centered(|ui| {
        let back = ui.painter().add(Shape::Noop);
        // The wall beside the tab, for what the paper files up there.
        let left = ui.max_rect().center().x - width / 2.0;
        let top = ui.cursor().min.y;
        let strip = Rect::from_min_max(
            Pos2::new(left + TAB_INSET + galley.size().x + TAB_PAD + TAB_GAP, top),
            Pos2::new(left + width - f32::from(EDGE), top + TAB_H),
        );
        crate::memory::sitting(ui.ctx()).set(tab_strip_id(), strip);
        let outer = egui::Frame::new()
            .inner_margin(egui::Margin {
                left: EDGE,
                right: EDGE,
                top: EDGE + TAB_H as i8,
                bottom: EDGE,
            })
            .show(ui, |ui| {
                Pixel::new(Kind::Panel)
                    .fill(palette().card)
                    .margin(sheet_margin as i8 - frame::EDGE as i8)
                    .flat()
                    .show(ui, |ui| {
                        let inner = width - 2.0 * (EDGE as f32 + sheet_margin + frame::EDGE);
                        ui.set_width(inner.max(0.0));
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
                    });
            })
            .response
            .rect;
        let painter = ui.painter();
        let tab_rect = Rect::from_min_size(
            outer.min + Vec2::new(TAB_INSET, 0.0),
            Vec2::new(galley.size().x + TAB_PAD, TAB_H + 6.0),
        );
        let body = Rect::from_min_max(outer.min + Vec2::new(0.0, TAB_H), outer.max);
        let paper = Pixel::new(Kind::Paper);
        let mut shapes = paper.flat().shapes(tab_rect);
        shapes.extend(paper.shapes(body));
        // Open the folder's top edge where the tab joins it.
        let join = 2.0 * frame::EDGE;
        shapes.push(Shape::rect_filled(
            Rect::from_min_max(
                Pos2::new(tab_rect.min.x + join, body.min.y - 1.0),
                Pos2::new(tab_rect.max.x - join, body.min.y + join),
            ),
            0.0,
            paper.fill,
        ));
        let label = tab_rect.min + Vec2::new(14.0, (TAB_H - galley.size().y) / 2.0 + 1.0);
        shapes.push(Shape::galley(label, galley, palette().ink));
        painter.set(back, Shape::Vec(shapes));
        if let Some(tip) = &tab.tip {
            ui.interact(
                tab_rect,
                ui.scope_id().with("tab-title"),
                egui::Sense::hover(),
            )
            .on_hover_text(tip);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_about_the_past_share_one_paragraph() {
        let p = |n: usize| paragraphs((0..n).map(|i| format!("Line {i}.")).collect());
        assert_eq!(p(1), ["Line 0."]);
        assert_eq!(p(2), ["Line 0.", "Line 1."]);
        assert_eq!(p(4), ["Line 0.", "Line 1. Line 2. Line 3."]);
    }

    /// The words drawn in `shapes` and where, once each shape is unpacked.
    fn words(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| words(s, out)),
            Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
            _ => {}
        }
    }

    /// #605: the folder's tab and the buttons beside it never meet, whatever
    /// the paper is called and whichever buttons it has.
    #[test]
    fn no_title_on_the_tab_runs_under_the_buttons() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let mut portraits = Portraits::new(None);
        let view = View {
            compact: true,
            narrow: true,
            still: true,
            ..View::default()
        };
        let paper = |id: &str| {
            let mut game = Game::new(content.clone(), 1);
            // Two digits: the widest number, and late enough for every button.
            game.state.turn = 20;
            game.state.current = Some(id.to_string());
            game
        };
        // A 1280-point window (alone or as 1080p at 150%) with both side
        // panels open leaves the paper 792 points, the narrowest in the UI
        // walk; 560 is about the smallest window's.
        for (width, whole) in [(792.0, true), (1000.0, true), (560.0, false)] {
            let input = || egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0))),
                ..Default::default()
            };
            // Every title leaves room for its paper's own buttons.
            let mut tightest: Vec<(f32, &str)> = Vec::new();
            let mut out = ctx.run_ui(input(), |ui| {
                tightest.clear();
                for d in &content.dilemmas {
                    let game = paper(&d.id);
                    let tab = title_tab(ui, &game, &d.title);
                    if whole {
                        assert!(tab.label.contains(&d.title), "{} at {width}", tab.label);
                    }
                    let spare = width
                        - TAB_CHROME
                        - text_width(ui, &tab.label)
                        - tab_buttons(ui, &game, tab.vote);
                    assert!(spare >= 0.0, "{} at {width}: {spare}", tab.label);
                    tightest.push((spare, &d.id));
                }
            });
            out.textures_delta.clear();
            // Drawing takes far longer, so draw only the closest calls, to
            // check that the sums above are what reaches the screen.
            tightest.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, id) in tightest.into_iter().take(3) {
                let game = paper(id);
                let mut label = String::new();
                let mut out = ctx.run_ui(input(), |ui| {
                    let title = &game.current_dilemma().expect("a paper").title;
                    label = title_tab(ui, &game, title).label;
                    dilemma_card(ui, &game, &mut portraits, view, Keys::default());
                });
                out.textures_delta.clear();
                let mut drawn = Vec::new();
                out.shapes.iter().for_each(|s| words(&s.shape, &mut drawn));
                drawn.retain(|(_, r)| r.top() < 30.0);
                let (_, tab) = drawn.iter().find(|(t, _)| *t == label).expect("a tab");
                let end = tab.right() + TAB_PAD / 2.0;
                let pad = ctx.global_style().spacing.button_padding.x;
                let mut buttons = 0;
                for (button, r) in drawn.iter().filter(|(t, _)| *t != label) {
                    buttons += 1;
                    assert!(
                        end <= r.left() - pad,
                        "{label} runs under {button} at {width}"
                    );
                }
                assert!(buttons > 0, "{id} has no buttons by its tab");
            }
        }
    }

    #[test]
    fn a_second_game_starts_with_no_option_picked() {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let mut portraits = Portraits::new(None);
        let mut press = |game: &Game, keys: Keys| {
            let mut picked = None;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                picked = dilemma_card(ui, game, &mut portraits, View::default(), keys);
            });
            out.textures_delta.clear();
            matches!(picked, Some(Decision::Choose(..)))
        };
        let down = Keys {
            step: 1,
            ..Keys::default()
        };
        let confirm = Keys {
            confirm: true,
            ..Keys::default()
        };
        let first = Game::new(content.clone(), 1);
        assert!(!press(&first, down));
        assert!(press(&first, confirm));
        // The same dilemma on the same turn of another game: Enter has
        // nothing to decide.
        crate::memory::new_game(&ctx);
        assert!(!press(&Game::new(content, 1), confirm));
    }
}
