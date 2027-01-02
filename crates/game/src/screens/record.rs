//! "Your record" (#80), opened from the title menu: the endings you have
//! reached, a codex of the dilemmas you have met and your career in figures.
//! All of it comes from the player's `profile.json` (see `crate::profile`).

use super::privacy::button;
use crate::LeaderApp;
use crate::fit::ShowFit;
use crate::keys::{self, Action};
use crate::lang;
use crate::profile::{Career, Met, Profile};
use crate::style::{Menu, Type, TypeExt, large_text, menu_look, palette};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Key, RichText, Sense, pos2, vec2};
use sim::{Content, Dilemma, ScenarioResult};

/// The card's width, on windows with the room.
const WIDTH: f32 = 960.0;
/// Between columns and between rows of tiles.
const GAP: f32 = 10.0;
/// What the card needs above and below a tab: plaque, tabs, Back, margins.
const CHROME: f32 = 258.0;
/// The codex: dilemmas to a page, a row's height and the list's width.
const PER_PAGE: usize = 10;
const ROW: f32 = 34.0;
const ROW_GAP: f32 = 4.0;
const LIST: f32 = 440.0;
/// The codex list with its page buttons, and the details beside it.
const CODEX: f32 = PER_PAGE as f32 * (ROW + ROW_GAP) + ROW;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RecordTab {
    #[default]
    Endings,
    Dilemmas,
    Career,
    Compare,
}

impl RecordTab {
    const ALL: [RecordTab; 4] = [
        RecordTab::Endings,
        RecordTab::Dilemmas,
        RecordTab::Career,
        RecordTab::Compare,
    ];

    fn label(self) -> &'static str {
        match self {
            RecordTab::Endings => lang::t("record.tab.endings"),
            RecordTab::Dilemmas => lang::t("record.tab.dilemmas"),
            RecordTab::Career => lang::t("record.tab.career"),
            RecordTab::Compare => lang::t("record.tab.compare"),
        }
    }

    pub(crate) fn parse(s: &str) -> Option<RecordTab> {
        // Fixed names, read before the language is settled.
        Some(match s.to_ascii_lowercase().as_str() {
            "endings" => RecordTab::Endings,
            "dilemmas" => RecordTab::Dilemmas,
            "career" => RecordTab::Career,
            "compare" => RecordTab::Compare,
            _ => return None,
        })
    }

    /// The tab `by` places along, going round at the ends.
    fn step(self, by: usize) -> RecordTab {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(at + by) % Self::ALL.len()]
    }
}

/// Which tab is open, and the dilemma picked in the codex.
#[derive(Clone, Debug, Default)]
pub(crate) struct RecordState {
    tab: RecordTab,
    /// A place in [`codex_order`]; the first one you have met until you
    /// pick another.
    pick: Option<usize>,
}

impl RecordState {
    pub(crate) fn on(tab: RecordTab) -> Self {
        RecordState { tab, pick: None }
    }
}

impl LeaderApp {
    /// The "Your record" card. Returns true when it should close.
    pub(crate) fn record_window(&mut self, ctx: &egui::Context) -> bool {
        let (Some(content), Some(state)) = (self.content.clone(), self.title.record.as_mut())
        else {
            return true;
        };
        let profile = &self.profile;
        let still = self.args.screenshot.is_some();
        let order = codex_order(&content);
        let first_met = || {
            let met = |d: &&Dilemma| profile.dilemmas.contains_key(&d.id);
            order.iter().position(met).unwrap_or(0)
        };
        let mut pick = state.pick.unwrap_or_else(first_met);

        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let keys = keys::bindings(ctx);
        let mut moved = [false; 2];
        ctx.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                state.tab = state.tab.step(1);
            }
            if i.key_pressed(Key::ArrowLeft) {
                state.tab = state.tab.step(RecordTab::ALL.len() - 1);
            }
            if state.tab == RecordTab::Compare {
                moved = [Action::Down, Action::Up].map(|a| keys.pressed(i, a));
            }
            if state.tab == RecordTab::Dilemmas && !order.is_empty() {
                let last = order.len() - 1;
                if keys.pressed(i, Action::Down) {
                    pick = if pick == last { 0 } else { pick + 1 };
                }
                if keys.pressed(i, Action::Up) {
                    pick = pick.checked_sub(1).unwrap_or(last);
                }
                if i.key_pressed(Key::PageDown) {
                    pick = turn_page(pick, true, order.len()).unwrap_or(pick);
                }
                if i.key_pressed(Key::PageUp) {
                    pick = turn_page(pick, false, order.len()).unwrap_or(pick);
                }
            }
        });

        if moved[0] != moved[1] {
            super::compare::step(ctx, profile.runs.len(), moved[0]);
        }

        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("record-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                let screen = ctx.content_rect();
                ui.set_width(WIDTH.min(screen.width() - 80.0));
                ui.vertical_centered(|ui| plaque(ui, lang::t("record.title")));
                ui.add_space(10.0);
                let labels = RecordTab::ALL.map(RecordTab::label);
                let at = RecordTab::ALL.iter().position(|t| *t == state.tab);
                if let Some(n) = crate::style::tab_strip(ui, &labels, at.unwrap_or(0)) {
                    state.tab = RecordTab::ALL[n];
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(screen.height() - CHROME)
                    .show_fit(ui, "your-record", |ui| {
                        // One height for every tab, so the card stays put.
                        ui.set_min_height(CODEX + 28.0);
                        match state.tab {
                            RecordTab::Endings => endings_page(ui, &content, profile),
                            RecordTab::Dilemmas => {
                                codex_page(ui, &content, &order, profile, &mut pick, still);
                            }
                            RecordTab::Career => career_page(ui, profile),
                            RecordTab::Compare => compare_page(ui, &content, profile),
                        }
                    });
                ui.add_space(10.0);
                close |= crate::style::back_button(ui, false).clicked();
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    let pad = crate::pad::active(ui.ctx());
                    let arrows = if pad {
                        lang::t("keys.name.dpad")
                    } else {
                        lang::t("record.arrows")
                    };
                    let what = match state.tab {
                        RecordTab::Dilemmas => lang::t("record.change_dilemma"),
                        RecordTab::Compare if profile.runs.len() > 2 => {
                            lang::t("record.change_game")
                        }
                        _ => lang::t("record.change_tab"),
                    };
                    let back = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Back);
                    ui.label(
                        RichText::new(lang::fill(
                            "record.hint",
                            &[("keys", &arrows), ("change", &what), ("back", &back)],
                        ))
                        .ty(Type::Caption)
                        .color(palette().muted),
                    );
                });
            });
        px.bevel_on(ctx, &modal.response);
        state.pick = Some(pick);
        close || modal.should_close()
    }
}

/// "once", "twice", "3 times".
fn times(n: u32) -> String {
    match n {
        1 => lang::t("record.once").into(),
        2 => lang::t("record.twice").into(),
        n => lang::fill("record.times", &[("n", &n)]),
    }
}

/// `n` as a share of `of`, in whole per cent.
fn percent(n: u32, of: u32) -> u32 {
    (100.0 * n as f32 / of.max(1) as f32).round() as u32
}

/// A line over a tab: how much of it you have.
fn progress(ui: &mut egui::Ui, text: String) {
    ui.label(
        RichText::new(text)
            .ty(Type::Body)
            .color(palette().parchment),
    );
    ui.add_space(6.0);
}

// --- Endings -------------------------------------------------------------

/// One way a game can end.
struct EndingDef {
    /// The `Ending::cause`s it covers.
    causes: Vec<String>,
    name: String,
    about: String,
    good: bool,
}

impl EndingDef {
    /// How many of the player's games ended this way.
    fn reached(&self, profile: &Profile) -> u32 {
        let n = |c: &String| profile.endings.get(c).copied().unwrap_or(0);
        self.causes.iter().map(n).sum()
    }
}

/// Every ending this content can reach, best first. Causes in `known` for
/// terms beyond the usual last one (a scenario's shorter terms) count as
/// losing in the last.
fn all_endings(c: &Content, known: &Profile) -> Vec<EndingDef> {
    let one = |cause: &str, name: &str, about: &str, good| EndingDef {
        causes: vec![cause.to_string()],
        name: name.to_string(),
        about: about.to_string(),
        good,
    };
    let terms = c.world.game.terms.max(1);
    let mut out = vec![one(
        "retired",
        lang::t("record.ending.retired.name"),
        lang::t("record.ending.retired.about"),
        true,
    )];
    if c.scenarios.iter().any(|s| s.goal.is_some()) {
        let (gold, met) = (ScenarioResult::Gold, ScenarioResult::Met);
        let cause = |r: ScenarioResult| format!("scenario:{}", r.as_str());
        out.extend([
            one(
                &cause(gold),
                lang::t("record.ending.gold.name"),
                lang::t("record.ending.gold.about"),
                true,
            ),
            one(
                &cause(met),
                lang::t("record.ending.met.name"),
                lang::t("record.ending.met.about"),
                true,
            ),
            one(
                &cause(ScenarioResult::Failed),
                lang::t("record.ending.failed.name"),
                lang::t("record.ending.failed.about"),
                false,
            ),
        ]);
    }
    for term in 1..=terms {
        let mut causes = vec![format!("lost_election:term{term}")];
        if term == terms {
            let later = |k: &&String| {
                k.strip_prefix("lost_election:term")
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| n > terms)
            };
            causes.extend(known.endings.keys().filter(later).cloned());
        }
        out.push(EndingDef {
            causes,
            name: lang::fill("record.ending.voted_out.name", &[("term", &term)]),
            about: match term {
                1 => lang::t("record.ending.voted_out.first").into(),
                _ => lang::t("record.ending.voted_out.later").into(),
            },
            good: false,
        });
    }
    let has_opposition = c.world.election.opposition.as_ref();
    if has_opposition.is_some_and(|o| c.dilemma(&o.dilemma).is_some()) {
        out.push(one(
            "opposition",
            lang::t("record.ending.opposition.name"),
            lang::t("record.ending.opposition.about"),
            false,
        ));
    }
    let meters = c.world.stats.iter().chain(&c.world.factions);
    for m in meters.filter(|m| m.fail_below.is_some() || m.fail_above.is_some()) {
        out.push(EndingDef {
            causes: vec![format!("collapse:{}", m.id)],
            name: lang::fill("record.ending.fallen", &[("meter", &m.name)]),
            about: first_sentence(&m.fail_text).to_string(),
            good: false,
        });
    }
    out.push(one(
        "cabinet_collapse",
        lang::t("record.ending.abandoned.name"),
        lang::t("record.ending.abandoned.about"),
        false,
    ));
    out
}

/// What the Endings tab calls the ending `cause`.
pub(super) fn ending_name(c: &Content, cause: &str) -> String {
    let mut known = Profile::default();
    known.endings.insert(cause.to_string(), 1);
    let ending = (all_endings(c, &known).into_iter()).find(|e| e.reached(&known) > 0);
    ending.map_or_else(|| lang::t("record.ending.other").to_string(), |e| e.name)
}

fn first_sentence(text: &str) -> &str {
    let text = text.trim();
    text.find(". ").map_or(text, |end| &text[..=end])
}

/// One tile of a grid: lines of (words, style, colour) and, at the right of
/// the first line, a mark with a word before it.
struct Tile {
    lines: Vec<(String, Type, egui::Color32)>,
    mark: Option<(String, Icon, egui::Color32)>,
}

impl Tile {
    fn plain(lines: Vec<(String, Type, egui::Color32)>) -> Tile {
        Tile { lines, mark: None }
    }
}

/// Inside a tile: its margin, the space between lines and the mark's size.
const PAD: f32 = 10.0;
const LINE_GAP: f32 = 4.0;
const MARK: f32 = 16.0;

/// The tile's lines wrapped to a tile `w` wide, and how tall that makes it.
fn lay_tile(ui: &egui::Ui, tile: &Tile, w: f32) -> (Vec<std::sync::Arc<egui::Galley>>, f32) {
    let galleys: Vec<_> = (tile.lines.iter().enumerate())
        .map(|(n, (text, ty, color))| {
            let beside = if n == 0 && tile.mark.is_some() {
                MARK + 8.0
            } else {
                0.0
            };
            egui::WidgetText::from(RichText::new(text).ty(*ty).color(*color)).into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                w - 2.0 * PAD - beside,
                egui::FontSelection::Default,
            )
        })
        .collect();
    let text: f32 = galleys.iter().map(|g| g.size().y + LINE_GAP).sum();
    (galleys, text - LINE_GAP + 2.0 * PAD)
}

/// A grid of equal tiles, `cols` across, each as tall as the tallest of
/// `sizes` needs (usually the tiles themselves).
fn grid(ui: &mut egui::Ui, cols: usize, tiles: &[Tile], sizes: &[Tile]) {
    let w = (ui.available_width() - GAP * (cols - 1) as f32) / cols as f32;
    let tall = sizes.iter().map(|t| lay_tile(ui, t, w).1);
    let h = tall.fold(0.0, f32::max);
    let rows = tiles.len().div_ceil(cols) as f32;
    let size = vec2(ui.available_width(), rows * (h + GAP) - GAP);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let look = menu_look(Menu::Rest);
    for (n, tile) in tiles.iter().enumerate() {
        let (row, col) = ((n / cols) as f32, (n % cols) as f32);
        let min = area.min + vec2(col * (w + GAP), row * (h + GAP));
        let r = egui::Rect::from_min_size(min, vec2(w, h));
        let mut words: Vec<&str> = tile.lines.iter().map(|l| l.0.as_str()).collect();
        words.extend(tile.mark.iter().map(|m| m.0.as_str()));
        ui.interact(r, ui.scope_id().with(("tile", n)), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.join(", ")));
        let p = ui.painter();
        p.rect_filled(r, 0.0, look.fill);
        p.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(2.0, look.border),
            egui::StrokeKind::Inside,
        );
        let mut at = min + vec2(PAD, PAD);
        for g in lay_tile(ui, tile, w).0 {
            let next = g.size().y + LINE_GAP;
            p.galley(at, g, look.ink);
            at.y += next;
        }
        if let Some((word, icon, color)) = &tile.mark {
            icons::paint_with_text(
                p,
                pos2(r.right() - PAD, r.top() + PAD),
                Align2::RIGHT_TOP,
                (*icon, *color),
                false,
                word.clone(),
                Type::Label.font(),
                palette().muted,
            );
        }
    }
}

fn endings_page(ui: &mut egui::Ui, c: &Content, profile: &Profile) {
    let pal = palette();
    let endings = all_endings(c, profile);
    let found = endings.iter().filter(|e| e.reached(profile) > 0).count();
    progress(
        ui,
        lang::fill(
            "record.endings_found",
            &[("n", &found), ("of", &endings.len())],
        ),
    );
    let tile = |e: &EndingDef, n: u32| {
        let (icon, color) = match (n, e.good) {
            (0, _) => (Icon::Locked, pal.muted),
            (_, true) => (Icon::Tick, pal.good),
            (_, false) => (Icon::Cross, pal.bad),
        };
        let lines = if n == 0 {
            vec![
                ("???".to_string(), Type::Label, pal.muted),
                (
                    lang::t("record.not_reached").to_string(),
                    Type::Small,
                    pal.muted,
                ),
            ]
        } else {
            vec![
                (e.name.clone(), Type::Label, pal.gold),
                (e.about.clone(), Type::Small, pal.parchment),
            ]
        };
        // Once needs no saying: the tile is open.
        let count = if n > 1 {
            format!("x{n}")
        } else {
            String::new()
        };
        Tile {
            lines,
            mark: Some((count, icon, color)),
        }
    };
    let shown: Vec<_> = (endings.iter())
        .map(|e| tile(e, e.reached(profile)))
        .collect();
    // Room for every ending's words, so finding one never moves the rest.
    let all: Vec<_> = endings.iter().map(|e| tile(e, 1)).collect();
    grid(ui, 3, &shown, &all);
}

// --- The codex -----------------------------------------------------------

/// The storyline a dilemma belongs to, from its `arc:` tag: "Dirty money".
fn arc(d: &Dilemma) -> Option<String> {
    let id = d.tags.iter().find_map(|t| t.strip_prefix("arc:"))?;
    let words = id.replace('_', " ");
    let mut letters = words.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

/// Every dilemma, storyline by storyline, then those that stand alone.
fn codex_order(c: &Content) -> Vec<&Dilemma> {
    let mut all: Vec<&Dilemma> = c.dilemmas.iter().collect();
    all.sort_by_cached_key(|d| {
        let arc = arc(d);
        (arc.is_none(), arc)
    });
    all
}

/// The first dilemma on the next or previous page, if there is one.
fn turn_page(pick: usize, on: bool, len: usize) -> Option<usize> {
    let page = pick / PER_PAGE;
    let to = if on { page + 1 } else { page.checked_sub(1)? };
    (to * PER_PAGE < len).then_some(to * PER_PAGE)
}

fn codex_page(
    ui: &mut egui::Ui,
    c: &Content,
    order: &[&Dilemma],
    profile: &Profile,
    pick: &mut usize,
    still: bool,
) {
    if order.is_empty() {
        return;
    }
    *pick = (*pick).min(order.len() - 1);
    let met = |d: &Dilemma| profile.dilemmas.get(&d.id);
    let count = order.iter().filter(|d| met(d).is_some()).count();
    progress(
        ui,
        lang::fill(
            "record.codex.met",
            &[("n", &count), ("of", &c.dilemmas.len())],
        ),
    );
    let full = ui.available_width();
    if still {
        // The UI walk checks every title, not just this page's.
        let widest = order.iter().map(|d| {
            let title = egui::WidgetText::from(RichText::new(&d.title).ty(Type::Body));
            let wrap = Some(egui::TextWrapMode::Extend);
            title
                .into_galley(ui, wrap, f32::INFINITY, egui::FontSelection::Default)
                .size()
                .x
        });
        let spill = widest.fold(0.0, f32::max) - (LIST - 24.0);
        crate::fit::note("dilemma-titles", spill);
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.vertical(|ui| {
            ui.set_width(LIST);
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let page = *pick / PER_PAGE;
            let start = page * PER_PAGE;
            for n in start..start + PER_PAGE {
                match order.get(n) {
                    Some(d) => {
                        if codex_row(ui, d, met(d).is_some(), n == *pick).clicked() {
                            *pick = n;
                        }
                    }
                    // Keep the page buttons still on a short last page.
                    None => {
                        ui.allocate_exact_size(vec2(LIST, ROW), Sense::hover());
                    }
                }
            }
            page_buttons(ui, pick, order.len());
        });
        let width = full - LIST - GAP;
        let d = order[*pick];
        codex_detail(ui, d, met(d), vec2(width, CODEX), still.then_some(order));
    });
}

/// "Previous", the page number and "Next", under the list: the same buttons
/// as on "What we collect", greyed out where there is no page to turn to.
fn page_buttons(ui: &mut egui::Ui, pick: &mut usize, len: usize) {
    let size = vec2(120.0, ROW);
    let (back, on) = (turn_page(*pick, false, len), turn_page(*pick, true, len));
    let row = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let previous = button(
                ui,
                lang::t("common.previous"),
                size,
                false,
                false,
                back.is_some(),
            );
            ui.add_space(LIST - 2.0 * size.x);
            let next = button(ui, lang::t("common.next"), size, false, false, on.is_some());
            if previous.clicked() {
                *pick = back.unwrap_or(*pick);
            }
            if next.clicked() {
                *pick = on.unwrap_or(*pick);
            }
        })
        .response
        .rect;
    ui.painter().text(
        row.center(),
        Align2::CENTER_CENTER,
        lang::fill(
            "common.page",
            &[
                ("n", &(*pick / PER_PAGE + 1)),
                ("of", &len.div_ceil(PER_PAGE)),
            ],
        ),
        Type::Small.font(),
        palette().muted,
    );
}

fn codex_row(ui: &mut egui::Ui, d: &Dilemma, met: bool, picked: bool) -> egui::Response {
    let pal = palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(LIST, ROW), Sense::click());
    let arc = arc(d);
    let name = if met { d.title.as_str() } else { "???" };
    resp.widget_info(|| {
        let label = match &arc {
            Some(a) => format!("{name}, {a}"),
            None => name.to_string(),
        };
        egui::WidgetInfo::selected(egui::Role::Button, true, picked, label)
    });
    let look = menu_look(match (picked, resp.hovered()) {
        (true, _) => Menu::Lit,
        (false, true) => Menu::Hover,
        (false, false) => Menu::Rest,
    });
    let p = ui.painter();
    p.rect_filled(rect, 0.0, look.fill);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, look.border),
        egui::StrokeKind::Inside,
    );
    let ink = match (picked, met) {
        (true, _) => pal.gold,
        (false, true) => pal.parchment,
        (false, false) => pal.muted,
    };
    let mid = rect.center().y;
    p.text(
        pos2(rect.left() + 12.0, mid),
        Align2::LEFT_CENTER,
        name,
        Type::Body.font(),
        ink,
    );
    // A met dilemma's storyline is in its details.
    if let Some(arc) = arc.filter(|_| !met) {
        p.text(
            pos2(rect.right() - 12.0, mid),
            Align2::RIGHT_CENTER,
            arc,
            Type::Small.font(),
            pal.muted,
        );
    }
    resp
}

/// The picked dilemma: how often it came up and what you did about it. An
/// unmet one gives away only its storyline. With `check`, tell the UI walk
/// if any of these dilemmas would spill, whichever is showing.
fn codex_detail(
    ui: &mut egui::Ui,
    d: &Dilemma,
    met: Option<&Met>,
    size: egui::Vec2,
    check: Option<&[&Dilemma]>,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let look = menu_look(Menu::Rest);
    ui.painter().rect_filled(rect, 0.0, look.fill);
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, look.border),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(PAD);
    let at = |id: &str, max| {
        egui::UiBuilder::new()
            .id_salt(("codex", id.to_string()))
            .max_rect(max)
            .layout(egui::Layout::top_down(egui::Align::LEFT))
    };
    ui.scope_builder(at(&d.id, inner), |ui| detail(ui, d, met));
    if let Some(all) = check {
        let mut worst = 0.0_f32;
        for d in all {
            let every = Met {
                games: 1,
                picks: d.options.iter().map(|o| (o.key().to_string(), 1)).collect(),
            };
            let hidden = at(&format!("measure-{}", d.id), inner)
                .sizing_pass()
                .invisible();
            let mut child = ui.new_child(hidden);
            child.set_width(inner.width());
            detail(&mut child, d, Some(&every));
            worst = worst.max(child.min_rect().height() - inner.height());
        }
        crate::fit::note("dilemma-codex", worst);
    }
}

/// The width of the "100%" beside an option.
const SHARE: f32 = 60.0;

fn detail(ui: &mut egui::Ui, d: &Dilemma, met: Option<&Met>) {
    let pal = palette();
    // Large text brings its own space between lines, so the gaps can shrink:
    // the longest dilemmas need the room (#623).
    let gap = if large_text() {
        ui.spacing_mut().item_spacing.y = 2.0;
        4.0
    } else {
        8.0
    };
    let say = |ui: &mut egui::Ui, text: String, ty: Type, color| {
        ui.add(egui::Label::new(RichText::new(text).ty(ty).color(color)).wrap());
    };
    let title = if met.is_some() {
        d.title.as_str()
    } else {
        "???"
    };
    say(ui, title.to_string(), Type::Heading, pal.gold);
    let story = match arc(d) {
        Some(a) => lang::fill("record.codex.story", &[("name", &a)]),
        None => lang::t("record.codex.alone").to_string(),
    };
    say(ui, story, Type::Small, pal.muted);
    ui.add_space(gap);
    let Some(met) = met else {
        let text = lang::t("record.codex.not_met").to_string();
        say(ui, text, Type::Body, pal.parchment);
        return;
    };
    let games = match met.games {
        1 => lang::t("record.codex.one_game").to_string(),
        n => lang::fill("record.codex.games", &[("n", &n)]),
    };
    say(ui, games, Type::Body, pal.parchment);
    ui.add_space(gap);
    // In the order the options are offered.
    let picked: Vec<(&str, u32)> = d
        .options
        .iter()
        .filter_map(|o| Some((o.label.as_str(), *met.picks.get(o.key())?)))
        .collect();
    if picked.is_empty() {
        let text = lang::t("record.codex.never_decided").to_string();
        say(ui, text, Type::Body, pal.muted);
        return;
    }
    ui.label(crate::style::section_text(lang::t("record.codex.chose")));
    ui.add_space(2.0);
    for (label, n) in &picked {
        // The share in a column of its own, the option wrapping beside it.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let share = format!("{}%", percent(*n, met.games));
            let font = Type::Body.font();
            let gold = pal.gold;
            let galley = ui.painter().layout_no_wrap(share, font, gold);
            let (r, _) = ui.allocate_exact_size(vec2(SHARE, galley.size().y), Sense::hover());
            ui.painter().galley(r.min, galley, gold);
            say(ui, label.to_string(), Type::Body, pal.parchment);
        });
    }
    let left = d.options.len() - picked.len();
    if left > 0 {
        let text = match left {
            1 => lang::t("record.codex.one_unpicked").to_string(),
            n => lang::fill("record.codex.unpicked", &[("n", &n)]),
        };
        say(ui, text, Type::Small, pal.muted);
    }
}

// --- Compare -------------------------------------------------------------

fn compare_page(ui: &mut egui::Ui, c: &Content, profile: &Profile) {
    let text = match profile.runs.len() {
        0 => lang::t("record.compare.none").to_string(),
        1 => lang::t("record.compare.one").to_string(),
        n => lang::fill("record.compare.many", &[("n", &n)]),
    };
    let text = match super::compare::any_linked(profile) {
        true => lang::fill("record.compare.linked", &[("text", &text)]),
        false => text,
    };
    progress(ui, text);
    if !profile.runs.is_empty() {
        super::compare::compare(ui, c, profile, None, crate::profile::RUNS);
    }
}

// --- Career --------------------------------------------------------------

/// How many of your books the Career page has room for.
const BOOKS: usize = 2;

fn career_page(ui: &mut egui::Ui, profile: &Profile) {
    let career = &profile.career;
    let pal = palette();
    if career.played == 0 {
        progress(ui, lang::t("record.career.none").into());
    } else {
        progress(ui, lang::t("record.career.about").into());
    }
    let shown: Vec<_> = career_figures(career)
        .into_iter()
        .map(|(name, value, note)| {
            Tile::plain(vec![
                (name.to_string(), Type::Label, pal.muted),
                (value, Type::Heading, pal.gold),
                (note, Type::Small, pal.parchment),
            ])
        })
        .collect();
    grid(ui, 3, &shown, &shown);
    // Your own books (#627), newest first.
    let mut books = (profile.runs.iter().rev())
        .filter_map(|r| r.memoir.as_ref())
        .take(if crate::style::large_text() { 1 } else { BOOKS })
        .peekable();
    if books.peek().is_some() {
        ui.add_space(10.0);
        crate::widgets::section(ui, lang::t("memoir.title"));
    }
    for book in books {
        let title = RichText::new(format!("\"{}\"", book.title)).ty(Type::Label);
        ui.label(title.color(pal.gold));
        ui.label(
            RichText::new(lang::fill("record.career.book", &[("line", &book.line)]))
                .ty(Type::Small),
        );
    }
}

/// The career figures: name, value and a line about it.
fn career_figures(c: &Career) -> Vec<(&'static str, String, String)> {
    let none = || lang::t("record.career.no_figure").to_string();
    let (lean, lean_note) = match c.average_lean() {
        Some(l) => {
            let side = match l {
                l if l <= -0.05 => {
                    lang::fill("record.career.left", &[("n", &format!("{:.1}", -l))])
                }
                l if l >= 0.05 => lang::fill("record.career.right", &[("n", &format!("{l:.1}"))]),
                _ => lang::t("record.career.middle").to_string(),
            };
            (sim::game::lean_label(l).to_string(), side)
        }
        None => (none(), lang::t("record.career.lean_about").to_string()),
    };
    let (minister, walked) = match c.most_resigned() {
        Some((name, n)) => (
            name.to_string(),
            lang::fill("record.career.walked", &[("times", &times(n))]),
        ),
        None => (none(), lang::t("record.career.no_walkouts").to_string()),
    };
    vec![
        (
            lang::t("record.career.played"),
            c.played.to_string(),
            lang::t("record.career.played_about").into(),
        ),
        (
            lang::t("record.career.won"),
            c.won.to_string(),
            match c.played {
                0 => lang::t("record.career.won_about").into(),
                n => lang::fill("record.career.won_share", &[("share", &percent(c.won, n))]),
            },
        ),
        (
            lang::t("record.career.decisions"),
            c.decisions.to_string(),
            lang::t("record.career.decisions_about").into(),
        ),
        (lang::t("record.career.lean"), lean, lean_note),
        (lang::t("record.career.resigned"), minister, walked),
        (
            lang::t("record.career.vote"),
            c.best_vote.map_or_else(none, |v| format!("{v:.1}%")),
            lang::t("record.career.vote_about").into(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap()
    }

    #[test]
    fn every_ending_the_content_can_reach_has_a_place() {
        let c = content();
        let mut p = Profile::default();
        for cause in [
            "retired",
            "cabinet_collapse",
            "opposition",
            "scenario:failed",
            "scenario:met",
            "scenario:gold",
            "lost_election:term1",
            "lost_election:term2",
            "lost_election:term5",
        ] {
            p.endings.insert(cause.into(), 1);
        }
        for m in c.world.stats.iter().chain(&c.world.factions) {
            if m.fail_below.is_some() || m.fail_above.is_some() {
                p.endings.insert(format!("collapse:{}", m.id), 1);
            }
        }
        let all = all_endings(&c, &p);
        assert!(all.iter().all(|e| e.reached(&p) > 0));
        let counted: u32 = all.iter().map(|e| e.reached(&p)).sum();
        assert_eq!(counted, p.endings.values().sum::<u32>());
        assert!(all.iter().all(|e| !e.about.is_empty()));
    }

    #[test]
    fn the_codex_lists_every_dilemma_once_and_arcs_together() {
        let c = content();
        let order = codex_order(&c);
        assert_eq!(order.len(), c.dilemmas.len());
        let mut arcs: Vec<_> = order.iter().map(|d| arc(d)).collect();
        assert!(arcs.last().unwrap().is_none(), "loners go last");
        arcs.dedup();
        let runs = arcs.len();
        arcs.sort();
        arcs.dedup();
        assert_eq!(arcs.len(), runs, "a storyline is split up");
    }

    #[test]
    fn pages_stop_at_the_ends() {
        assert_eq!(turn_page(3, true, 25), Some(10));
        assert_eq!(turn_page(24, false, 25), Some(10));
        assert_eq!(turn_page(24, true, 25), None);
        assert_eq!(turn_page(3, false, 25), None);
        assert_eq!(turn_page(3, true, 10), None);
    }

    #[test]
    fn career_figures_read_well() {
        let figures = career_figures(&Career::default());
        assert!(figures.iter().any(|f| f.1 == "None yet"));
        let c = Career {
            played: 3,
            won: 1,
            decisions: 10,
            lean: -8,
            best_vote: Some(41.26),
            ..Career::default()
        };
        let text = format!("{:?}", career_figures(&c));
        for want in ["33% of", "Centre-left", "0.8 to the left", "41.3%"] {
            assert!(text.contains(want), "{want} not in {text}");
        }
        assert_eq!(
            (times(1), times(2), times(3)),
            ("once".into(), "twice".into(), "3 times".into())
        );
    }
}
