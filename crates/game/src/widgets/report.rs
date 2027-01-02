//! The report card shown after each choice: the next morning's front page.
//!
//! The choice is the lead story: the dilemma as the kicker, the option as
//! the headline, its `outcome` as the standfirst and each consequence's
//! `why` as a paragraph. Exact changes sit in a small "The numbers" box
//! (left out when stats are hidden). Delayed consequences and echoes of
//! earlier decisions run as follow-up stories, and the cabinet's mood as a
//! column, so the turn reads as news from the world rather than a readout.
//! Under the lead, two rival papers give their own headline on it (see
//! `sim::press`): friendly, neutral or harsh by their slant and the Press.

use super::frame::EDGE;
use super::{CARD_WIDTH, advisor_name, big_button, bullet, delta_text, short_role};
use crate::lang;
use crate::portraits::Portraits;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};
use sim::content::{Dilemma, Effects, Stance};
use sim::game::Consequence;
use sim::{ClueSource, Content, Game, TurnReport};

/// The paper's masthead. Fictional, like everything in Calder.
fn paper_name() -> &'static str {
    lang::t("report.masthead")
}
/// Width of the lead story's picture on a full-width page: twice its
/// native 48 pixels, as the dilemma card draws it.
const PICTURE_WIDTH: f32 = 96.0;
/// Widest the lead story's column gets beside "The numbers".
const SIDEBAR_WIDTH: f32 = 190.0;
/// Narrowest a newspaper column gets before the text runs in one column.
const COLUMN_MIN: f32 = 210.0;
/// What the paper needs under a page's story: the gap, the button row and
/// the sheet's bottom margin, with a little slack.
const BELOW_PAGE: f32 = 18.0 + 44.0 + 2.0 * 8.0 + 26.0 + 8.0;
/// Sheets with less room than this, in points, are short: 150% zoom on a
/// full HD monitor, but not 1280x800.
const SHORT_SHEET: f32 = 680.0;

/// Whether the page is set tight: a short sheet with relaxed or wide line
/// spacing has no room for the folio's own line or the rule over a section,
/// and sets its longer pieces a size down, so it fits without scrolling.
pub(super) fn tight(ui: &egui::Ui) -> bool {
    crate::style::line_spacing() != crate::style::LineSpacing::Normal
        && ui.clip_rect().height() < SHORT_SHEET
}

/// One page of the morning paper. The report shows one page at a time so it
/// fits the window without scrolling (#173): the front page with the lead
/// story, then the rival papers and the inside pages, and last the street
/// (#191), so the voices come after you've read the news and carry the real
/// Continue. Each page shows only when there is something on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReportPage {
    /// A minister's resignation letter (#381), before any of the news. Each
    /// letter has a page of its own, counted from 0 in the order they went,
    /// so several in one turn still fit the window (#644).
    Resignation(usize),
    Front,
    Memo,
    /// The note from the minister who settled a paper you left (#568), and
    /// from the second when you left two.
    Note,
    SecondNote,
    /// The inquiry into one of your decisions reports (#727): a front page
    /// of its own, ahead of the morning's.
    Inquiry,
    /// The by-election you just fought (#242).
    Byelection,
    Papers,
    Inside,
    /// Cabinet corridors and any new appointment (#420: split from Inside
    /// so neither needs a scrollbar).
    Cabinet,
    /// The appointment alone, when too many ministers have something to say
    /// for it to fit under them.
    Appointment,
    /// The small items and the talk that have nothing to do with your
    /// decision (#564), when large text or two papers' worth of them leaves
    /// no room for them on the papers' and the street's pages.
    Elsewhere,
    Street,
}

/// The most ministers' lines that leave room for an appointment under them.
const LINES_WITH_APPOINTMENT: usize = 4;
/// The same in large text.
const LINES_WITH_APPOINTMENT_LARGE: usize = 2;

/// What `--report-page` calls each letter's page. One for every seat at the
/// table, in case the whole cabinet walks out at once.
const LETTERS: [&str; 8] = [
    "resignation",
    "resignation-2",
    "resignation-3",
    "resignation-4",
    "resignation-5",
    "resignation-6",
    "resignation-7",
    "resignation-8",
];

impl ReportPage {
    pub(crate) const ALL: [ReportPage; 20] = [
        ReportPage::Resignation(0),
        ReportPage::Resignation(1),
        ReportPage::Resignation(2),
        ReportPage::Resignation(3),
        ReportPage::Resignation(4),
        ReportPage::Resignation(5),
        ReportPage::Resignation(6),
        ReportPage::Resignation(7),
        ReportPage::Inquiry,
        ReportPage::Front,
        ReportPage::Memo,
        ReportPage::Note,
        ReportPage::SecondNote,
        ReportPage::Byelection,
        ReportPage::Papers,
        ReportPage::Inside,
        ReportPage::Cabinet,
        ReportPage::Appointment,
        ReportPage::Elsewhere,
        ReportPage::Street,
    ];

    fn label(self) -> &'static str {
        match self {
            ReportPage::Resignation(_) => lang::t("report.page.resignation"),
            ReportPage::Front => lang::t("report.page.front"),
            ReportPage::Memo => lang::t("report.page.memo"),
            ReportPage::Note => lang::t("report.page.note"),
            ReportPage::SecondNote => lang::t("report.page.second_note"),
            ReportPage::Inquiry => lang::t("report.page.inquiry"),
            ReportPage::Byelection => lang::t("report.page.byelection"),
            ReportPage::Papers => lang::t("report.page.papers"),
            ReportPage::Street => lang::t("report.page.street"),
            ReportPage::Elsewhere => lang::t("report.page.elsewhere"),
            ReportPage::Inside => lang::t("report.page.inside"),
            ReportPage::Cabinet => lang::t("report.page.cabinet"),
            ReportPage::Appointment => lang::t("report.page.appointment"),
        }
    }

    /// What `--report-page` calls it, for screenshots.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ReportPage::Resignation(n) => LETTERS[n],
            ReportPage::Front => "front",
            ReportPage::Memo => "memo",
            ReportPage::Note => "note",
            ReportPage::SecondNote => "note-2",
            ReportPage::Inquiry => "inquiry",
            ReportPage::Byelection => "byelection",
            ReportPage::Papers => "papers",
            ReportPage::Street => "street",
            ReportPage::Elsewhere => "elsewhere",
            ReportPage::Inside => "inside",
            ReportPage::Cabinet => "cabinet",
            ReportPage::Appointment => "appointment",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<ReportPage> {
        Self::ALL.into_iter().find(|p| p.name() == s)
    }

    /// The pages this report has something to print on.
    pub(crate) fn shown(game: &Game, r: &TurnReport) -> Vec<ReportPage> {
        let inset = r.election.as_ref().is_some_and(|e| e.count.is_none());
        let apart = clues_apart(r);
        let from = |s: ClueSource| !apart && r.clues.iter().any(|c| c.source == s);
        let papers = !r.papers.is_empty() || inset || from(ClueSource::Paper);
        let street = !game.street_voices(r).is_empty() || from(ClueSource::Street);
        let inquiry = game.inquiry_found(&r.events).is_some();
        let inside = !r.callbacks.is_empty() || r.events.len() > usize::from(inquiry);
        let cabinet = !r.cabinet.is_empty() || !r.appointments.is_empty();
        let letters = r.cabinet.iter().filter(|c| c.resigned).count();
        Self::ALL
            .into_iter()
            .filter(|p| match p {
                ReportPage::Resignation(n) => *n < letters,
                ReportPage::Front => true,
                ReportPage::Memo => r.deputy.is_some(),
                ReportPage::Note => !r.delegated.is_empty(),
                ReportPage::SecondNote => r.delegated.len() > 1,
                ReportPage::Inquiry => inquiry,
                ReportPage::Byelection => r.byelection.is_some(),
                ReportPage::Papers => papers,
                ReportPage::Street => street,
                ReportPage::Elsewhere => apart && !r.clues.is_empty(),
                ReportPage::Inside => inside,
                ReportPage::Cabinet => cabinet,
                ReportPage::Appointment => appointment_apart(r),
            })
            .collect()
    }
}

/// Whether the small items and the talk have a page of their own: in large
/// text, or when two papers wait on the desk and both have something to
/// overhear (#566).
pub(super) fn clues_apart(r: &TurnReport) -> bool {
    let from = |s: ClueSource| r.clues.iter().filter(|c| c.source == s).count();
    crate::style::large_text() || from(ClueSource::Paper) > 1 || from(ClueSource::Street) > 1
}

/// Whether the appointment has a page of its own.
fn appointment_apart(r: &TurnReport) -> bool {
    let most = if crate::style::large_text() {
        LINES_WITH_APPOINTMENT_LARGE
    } else {
        LINES_WITH_APPOINTMENT
    };
    !r.appointments.is_empty() && r.cabinet.len() > most
}

/// Returns true when the player clicks Continue on the last page (or
/// presses confirm there); on earlier pages both turn to the next page.
pub(crate) fn report_card(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    view: ReportView,
) -> bool {
    let confirm = view.confirm;
    let mut cont = false;
    let pages = ReportPage::shown(game, r);
    let id = page_id(game);
    let mut page = open_page(ui.ctx(), id);
    if !pages.contains(&page) {
        page = pages[0];
    }
    let at = pages.iter().position(|p| *p == page).unwrap_or(0);
    let front = matches!(page, ReportPage::Front | ReportPage::Inquiry);
    newspaper(ui, front, |ui| {
        // Every page of one paper is as tall as its tallest page, so the
        // buttons under it stay put as you turn the pages (#420).
        // Never padded past the window, though: a page that fits on its
        // own must not be pushed into a scrollbar by a taller one.
        let top = ui.cursor().top();
        let room = ui.clip_rect().bottom() - top - BELOW_PAGE;
        let tallest = tallest_page(ui, game, portraits, r, view, &pages, id).min(room);
        page_body(ui, game, portraits, r, view, &pages, page);
        let used = ui.cursor().top() - top;
        ui.add_space((tallest - used).max(0.0));
        ui.add_space(18.0);
        let next = pages.get(at + 1).copied();
        let prev = at.checked_sub(1).and_then(|i| pages.get(i)).copied();
        let label = if next.is_some() {
            lang::t("report.next.turn")
        } else if r.election.as_ref().is_some_and(|e| e.count.is_some()) {
            lang::t("report.next.election")
        } else if r.ending.is_some() {
            lang::t("report.next.verdict")
        } else {
            lang::t("report.next.done")
        };
        let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
        let label = &format!("{label} ({enter})");
        // The buttons keep the game's own dark look on the paper.
        let (back, forward) = page_buttons(ui, prev.is_some(), label);
        if forward || confirm {
            match next {
                Some(n) => page = n,
                None => cont = true,
            }
        } else if back && let Some(p) = prev {
            page = p;
        }
    });
    keep_page(ui.ctx(), id, page, cont);
    cont
}

/// Where the page the report is open at is kept (per game).
fn page_id(game: &Game) -> egui::Id {
    let s = &game.state;
    egui::Id::unique(("report_page", s.seed, s.turn, s.history.len()))
}

/// The page the report is open at: the front page when it is new.
fn open_page(ctx: &egui::Context, id: egui::Id) -> ReportPage {
    crate::memory::game(ctx)
        .get(id)
        .flatten()
        .unwrap_or_else(crate::screenshot::report_page)
}

/// Remember the page, or forget it once the paper is put down (`done`). The
/// coalition deal's paper has the same turn and history as the one before
/// it, and so does a second game on the same seed: both must start at the
/// front page, not where the last paper was left (#479).
fn keep_page(ctx: &egui::Context, id: egui::Id, page: ReportPage, done: bool) {
    crate::memory::game(ctx).set(id, (!done).then_some(page));
}

/// The masthead, folio and story of one page: everything above its buttons.
fn page_body(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    view: ReportView,
    pages: &[ReportPage],
    page: ReportPage,
) {
    let ReportView { hidden, still, .. } = view;
    // No tab row (#376): the pages come one at a time, in order, and a
    // folio says where you are in the paper: on its own line, or in the
    // inked band when the page is set tight.
    let at = pages.iter().position(|p| *p == page).unwrap_or(0);
    let in_band = tight(ui) && pages.len() > 1;
    let number = in_band.then(|| page_number(at, pages.len()));
    if page == ReportPage::Front {
        masthead(ui, game, r, number.as_deref());
        super::resignation::front_strap(ui, game, r);
    } else if page == ReportPage::Inquiry {
        masthead(ui, game, r, number.as_deref());
    } else {
        running_head(ui, game, r, number);
    }
    if pages.len() > 1 && !in_band {
        folio(ui, at, pages.len(), page.label());
        ui.add_space(6.0);
    }
    match page {
        ReportPage::Resignation(n) => {
            super::resignation::letter_page(ui, game, portraits, r, n);
        }
        ReportPage::Front => lead_story(ui, game, portraits, r, hidden),
        ReportPage::Memo => {
            if let Some(m) = &r.deputy {
                memo_page(ui, game, portraits, m, hidden);
            }
        }
        ReportPage::Note | ReportPage::SecondNote => {
            let n = usize::from(page == ReportPage::SecondNote);
            if let Some(m) = r.delegated.get(n) {
                memo_page(ui, game, portraits, m, hidden);
            }
        }
        ReportPage::Inquiry => {
            if let Some((finding, e)) = game.inquiry_found(&r.events) {
                super::hearing::inquiry_page(ui, game, finding, e, hidden);
            }
        }
        ReportPage::Byelection => {
            if let Some(b) = &r.byelection {
                page_rule(ui);
                super::byelection::byelection_page(ui, game, b);
            }
        }
        ReportPage::Papers => {
            morning_papers(ui, r);
            if !clues_apart(r) {
                other_news(ui, r);
            }
            if let Some(el) = &r.election
                && el.count.is_none()
            {
                // Old saves only: everything else gets election night
                // after the paper, full screen.
                ui.add_space(12.0);
                election_inset(ui, game, el);
            }
        }
        ReportPage::Street => super::street::street_page(ui, game, r, still),
        ReportPage::Elsewhere => {
            page_rule(ui);
            other_news(ui, r);
            super::street::overheard(ui, r);
        }
        ReportPage::Inside => follow_ups(ui, game, r, hidden),
        ReportPage::Cabinet => cabinet_column(ui, game, portraits, r, hidden),
        ReportPage::Appointment => {
            page_rule(ui);
            appointments(ui, game, portraits, r);
        }
    }
}

/// The height of the tallest page in this paper at this width, measured
/// once by laying every page out unseen and then remembered.
fn tallest_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    view: ReportView,
    pages: &[ReportPage],
    id: egui::Id,
) -> f32 {
    let width = ui.available_width();
    let key = id.with(("tallest", width.round() as i32, tight(ui)));
    if let Some(h) = crate::memory::game(ui.ctx()).get::<f32>(key) {
        return h;
    }
    let mut tallest: f32 = 0.0;
    let top = ui.cursor().top();
    for &p in pages {
        let mut probe = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("measure", p.name()))
                .max_rect(ui.available_rect_before_wrap())
                .layout(egui::Layout::top_down(egui::Align::Min))
                .invisible(),
        );
        probe.set_width(width);
        page_body(&mut probe, game, portraits, r, view, pages, p);
        // Measured to the cursor, as the shown page is, so the spacing
        // after the last line counts the same in both.
        tallest = tallest.max(probe.cursor().top() - top);
    }
    crate::memory::game(ui.ctx()).set(key, tallest);
    tallest
}

/// The short masthead over every page after the front (#420): the paper's
/// name and edition on an inked strip under a double rule, with the page
/// number in place of the issue number when it has no line of its own.
fn running_head(ui: &mut egui::Ui, game: &Game, r: &TurnReport, number: Option<String>) {
    rule(ui, true);
    ui.add_space(2.0);
    band(
        ui,
        paper_name(),
        &number.unwrap_or_else(|| lang::fill("report.number", &[("n", &game.state.turn.max(1))])),
        &edition(game, r),
    );
    ui.add_space(8.0);
}

/// "Page 2 of 4".
fn page_number(at: usize, of: usize) -> String {
    lang::fill("common.page", &[("n", &(at + 1)), ("of", &of)])
}

/// "Page 2 of 4 · The papers", small and faded at the top of the page, as a
/// paper prints its folio.
fn folio(ui: &mut egui::Ui, at: usize, of: usize, name: &str) {
    ui.label(
        RichText::new(format!("{} · {name}", page_number(at, of)))
            .ty(Type::Caption)
            .color(palette().ink_faded),
    );
}

/// The row under the page: the big forward button centred, with "Back"
/// beside it from the second page on. Returns (back, forward) clicks.
fn page_buttons(ui: &mut egui::Ui, has_back: bool, label: &str) -> (bool, bool) {
    const GAP: f32 = 12.0;
    let mut back = false;
    let mut forward = false;
    ui.visuals_mut().override_text_color = None;
    if !has_back {
        ui.vertical_centered(|ui| forward = big_button(ui, label).clicked());
        return (back, forward);
    }
    // Back sits to the left, with the same width kept free on the right, so
    // the forward button stays centred on every page.
    let back_w = crate::style::button_group_width(ui, &[lang::t("common.back")]);
    // big_button is at least 260 wide.
    let fwd_w = crate::style::button_group_width(ui, &[label]).max(260.0);
    let row = fwd_w + 2.0 * (back_w + GAP);
    let lead = ((ui.available_width() - row) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.add_space(lead);
        back = ui
            .add(crate::style::button(lang::t("common.back")).min_size(Vec2::new(back_w, 44.0)))
            .clicked();
        forward = big_button(ui, label).clicked();
    });
    (back, forward)
}

/// How the report is drawn this frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ReportView {
    /// Exact numbers are hidden.
    pub hidden: bool,
    /// No fades: screenshots and reduced motion.
    pub still: bool,
    /// The player pressed confirm (Enter or the pad) this frame.
    pub confirm: bool,
}

/// A sheet of newsprint, centred, with everything on it in ink. The front
/// page shows the fold it came through the door with; the shorter inside
/// pages don't, as a crease across a few lines would read as a stray rule.
fn newspaper(ui: &mut egui::Ui, folded: bool, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().min(CARD_WIDTH);
    ui.vertical_centered(|ui| {
        let sheet = super::Pixel::new(super::Kind::Paper)
            .fill(palette().newsprint)
            .margin(MARGIN as i8 - EDGE as i8)
            .show(ui, |ui| {
                // Held for the fold, so it is drawn under the ink.
                let fold = ui.painter().add(egui::Shape::Noop);
                ui.set_width((width - 2.0 * MARGIN - 2.0 * EDGE).max(0.0));
                ui.visuals_mut().override_text_color = Some(palette().ink);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
                fold
            });
        if folded {
            let shapes = fold_shapes(sheet.response.rect.shrink(EDGE));
            ui.painter().set(sheet.inner, egui::Shape::Vec(shapes));
        }
    });
}

/// The blank border between the sheet's edge and its print.
const MARGIN: f32 = 26.0;

/// How far the crease runs in from each edge of the sheet. Less than the
/// page margin, so it never reaches the print.
const CREASE: f32 = 14.0;

/// The crease where the paper was folded for the doormat (#377): a shaded
/// line with a lit line under it at the middle of each side, with a darker
/// nick at the very edge. It stays in the margins (#452): run across the
/// sheet, it read as a second rule and struck through the byline.
fn fold_shapes(sheet: egui::Rect) -> Vec<egui::Shape> {
    let y = sheet.center().y.round();
    let shade = crate::style::darken(palette().newsprint).gamma_multiply(0.35);
    let light = crate::style::lighten(palette().newsprint);
    let nick = 6.0;
    let mut shapes = Vec::new();
    for (edge, inward) in [(sheet.left(), 1.0), (sheet.right(), -1.0)] {
        let mut line = |len: f32, y: f32, colour| {
            let to = edge + inward * len;
            shapes.push(egui::Shape::hline(
                edge.min(to)..=edge.max(to),
                y,
                Stroke::new(1.0, colour),
            ));
        };
        line(CREASE, y, shade);
        line(CREASE, y + 1.0, light);
        line(nick, y, palette().ink_faded);
    }
    shapes
}

/// Set `items` in two newspaper columns with a thin rule between them,
/// splitting them where half the text has run (#377). On a narrow page
/// they run in one column.
fn columns<T>(
    ui: &mut egui::Ui,
    items: &[T],
    len: impl Fn(&T) -> usize,
    add: impl Fn(&mut egui::Ui, &T),
) {
    const GAP: f32 = 24.0;
    let col = (ui.available_width() - GAP) / 2.0;
    if items.len() < 2 || col < COLUMN_MIN {
        for it in items {
            add(ui, it);
        }
        return;
    }
    let split = column_split(&items.iter().map(&len).collect::<Vec<_>>());
    let (left, right) = items.split_at(split);
    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for half in [left, right] {
            ui.allocate_ui_with_layout(
                Vec2::new(col, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(col);
                    for it in half {
                        add(ui, it);
                    }
                },
            );
        }
    });
    let r = row.response.rect;
    let x = (r.left() + col + GAP / 2.0).round();
    ui.painter()
        .vline(x, r.y_range(), Stroke::new(1.0, palette().ink_faded));
}

/// Where to break a run of paragraphs of these lengths into two columns:
/// the first index whose paragraph starts past half the text, keeping at
/// least one paragraph in each column.
fn column_split(lens: &[usize]) -> usize {
    let total: usize = lens.iter().sum();
    let mut run = 0;
    for (i, l) in lens.iter().enumerate() {
        if i > 0 && 2 * run >= total {
            return i;
        }
        run += l;
    }
    lens.len().saturating_sub(1).max(1)
}

/// A printed rule across the column: `thick` for the masthead's double rule.
fn rule(ui: &mut egui::Ui, thick: bool) {
    let h = if thick { 6.0 } else { 3.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    if thick {
        p.hline(
            rect.x_range(),
            rect.top() + 1.0,
            Stroke::new(2.0, palette().ink),
        );
        p.hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(1.0, palette().ink),
        );
    } else {
        p.hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1.0, palette().ink_faded),
        );
    }
}

/// The double rule that opens a new section of the page.
pub(super) fn section_rule(ui: &mut egui::Ui) {
    ui.add_space(12.0);
    rule(ui, true);
}

/// A small heading in capitals, as a newspaper labels its columns.
pub(super) fn kicker(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.label(
        RichText::new(text.to_uppercase())
            .ty(Type::Label)
            .strong()
            .color(color),
    );
}

/// The front page's masthead (#192): a heavy double rule, the paper's name
/// in the pixel display face with a printed shadow between two Calder
/// crests, a second double rule, and an inked band carrying the edition,
/// the issue number and the paper's ear ("Independent since the founding ·
/// Two crowns"). The band drops the issue number, then the ear, when the
/// column is too narrow for them. A page number, when given, takes the
/// ear's place.
fn masthead(ui: &mut egui::Ui, game: &Game, r: &TurnReport, number: Option<&str>) {
    let pal = palette();
    rule(ui, true);
    ui.add_space(2.0);
    // The name, with a crest either side.
    let title = ui
        .painter()
        .layout_no_wrap(paper_name().to_string(), Type::Title.font(), pal.ink);
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), CREST_H * CREST_SCALE + 4.0),
        Sense::hover(),
    );
    let p = ui.painter_at(row);
    let at = row.center() - title.size() / 2.0;
    p.galley_with_override_text_color(at + Vec2::splat(2.0), title.clone(), pal.ink_faded);
    p.galley(at, title.clone(), pal.ink);
    let crest_w = CREST_W * CREST_SCALE;
    let gap = 18.0;
    if title.size().x + 2.0 * (crest_w + gap) <= row.width() {
        let y = row.top() + 2.0 + 4.0 * CREST_SCALE;
        for x in [
            row.center().x - title.size().x / 2.0 - gap - crest_w,
            row.center().x + title.size().x / 2.0 + gap,
        ] {
            let art = super::calendar::Art {
                p: &p,
                o: egui::pos2(x, y),
                s: CREST_SCALE,
            };
            super::red_box::crest(&art, 0.0, 0.0);
        }
    }
    ui.add_space(2.0);
    rule(ui, true);
    ui.add_space(2.0);
    band(
        ui,
        &edition(game, r),
        &lang::fill("report.number", &[("n", &game.state.turn.max(1))]),
        // The paper's ear: its boast and its price.
        number.unwrap_or(lang::t("report.ear")),
    );
    ui.add_space(8.0);
}

/// The crest's size in art pixels (crown included), and how many points
/// each art pixel takes on the masthead.
const CREST_W: f32 = 12.0;
const CREST_H: f32 = 18.0;
const CREST_SCALE: f32 = 2.0;

/// The inked strip under the masthead: newsprint-coloured caption text on
/// ink, the edition at the left, the ear at the right and the issue number
/// in the middle; the number is left out first, then the ear, when they
/// would not fit.
fn band(ui: &mut egui::Ui, edition: &str, issue: &str, ear: &str) {
    let pal = palette();
    let font = Type::Caption.font();
    let pad = 8.0;
    let lay = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_string(), font.clone(), pal.newsprint)
    };
    let (left, mid, right) = (lay(edition), lay(issue), lay(ear));
    let h = left.size().y + 6.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.ink);
    let y = rect.center().y;
    let w = rect.width() - 2.0 * pad;
    let (show_mid, show_right) = band_fits(w, left.size().x, mid.size().x, right.size().x);
    p.galley(
        egui::pos2(rect.left() + pad, y - left.size().y / 2.0),
        left,
        pal.newsprint,
    );
    if show_mid {
        p.galley(
            egui::pos2(rect.center().x - mid.size().x / 2.0, y - mid.size().y / 2.0),
            mid,
            pal.newsprint,
        );
    }
    if show_right {
        p.galley(
            egui::pos2(
                rect.right() - pad - right.size().x,
                y - right.size().y / 2.0,
            ),
            right,
            pal.newsprint,
        );
    }
}

/// Which of the band's middle and right items fit beside the left one in
/// `width`: the middle one is centred, so each side needs half the room.
fn band_fits(width: f32, left: f32, mid: f32, right: f32) -> (bool, bool) {
    const GAP: f32 = 16.0;
    let half = width / 2.0;
    let mid_ok = left + GAP + mid / 2.0 <= half;
    let both = mid_ok && right + GAP + mid / 2.0 <= half;
    if both {
        (true, true)
    } else if left + GAP + right <= width {
        (false, true)
    } else {
        (mid_ok, false)
    }
}

/// "April, Year 1 edition": the paper is dated to the month it is now, the
/// same month as the top bar, not the month the decision was taken in
/// (which can be several months earlier). A put-off dilemma still gets a
/// dated paper, as a late edition.
fn edition(game: &Game, r: &TurnReport) -> String {
    edition_label(&clock(game, Some(r)).1, r.deferred)
}

/// The term and date to show. The game has already moved on to the next
/// term when the last paper before an election is on the desk, but saying so
/// would give the result away, so until election night the clock stays in
/// the month of the vote (#479).
pub(crate) fn clock(game: &Game, report: Option<&TurnReport>) -> (u32, String) {
    let counting = report
        .and_then(|r| r.election.as_ref())
        .filter(|e| e.count.is_some());
    match counting {
        Some(e) if game.state.turn > 0 && game.turn_in_term() == 1 => (
            e.term,
            sim::calendar::date_label(game.month().saturating_sub(1)),
        ),
        _ => (game.term(), game.date_label()),
    }
}

fn edition_label(date: &str, deferred: bool) -> String {
    if deferred {
        lang::fill("report.late_edition", &[("date", &date)])
    } else {
        lang::fill("report.edition", &[("date", &date)])
    }
}

/// "March, Year 2".
fn dated(game: &Game, turn: u32) -> String {
    sim::calendar::date_label(game.month_at(turn))
}

/// The decision this report is about, unless the dilemma was put off.
pub(super) fn decision<'a>(game: &'a Game, r: &TurnReport) -> Option<&'a sim::game::Origin> {
    if r.deferred {
        None
    } else {
        // Your own decision, not the one your deputy took while you were
        // away (that one is on the memo page).
        game.state.history.iter().rev().find(|o| !o.deputy)
    }
}

/// The event's picture (#72, #378) beside the kicker and headline, then
/// the standfirst, a minister's quote and a paragraph per consequence,
/// with "The numbers" beside them when stats are shown.
fn lead_story(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    hidden: bool,
) {
    let content = &game.content;
    let deal = formed(game, r);
    let origin = decision(game, r).filter(|_| deal.is_none());
    let secret = origin.and_then(|o| Some((o, game.kept_from_public(o)?)));
    // A secret's page carries the paper's story and yours: large text packs it.
    let packed = tight(ui) || (secret.is_some() && crate::style::large_text());
    let (kick, head) = match (deal, secret, origin) {
        (Some(g), ..) => (
            lang::t("report.lead.after_election"),
            deal_headline(g).to_string(),
        ),
        // The Courier hasn't heard it all: it leads on what the public can see.
        (None, Some((_, c)), _) => (
            lang::t("report.lead.this_morning"),
            headline(c.headline.as_deref().unwrap_or("")),
        ),
        (None, None, Some(o)) => (o.title.as_str(), headline(&o.choice)),
        (None, None, None) => (
            lang::t("report.lead.held_over"),
            lang::t("report.lead.deferred").to_string(),
        ),
    };
    let heading = |ui: &mut egui::Ui| {
        kicker(ui, kick, palette().stamp);
        ui.label(
            RichText::new(head.as_str())
                .ty(Type::Heading)
                .strong()
                .color(palette().ink),
        );
    };
    match lead_dilemma(game, r).filter(|_| deal.is_none()) {
        Some(d) => {
            let width = if ui.available_width() >= 520.0 {
                PICTURE_WIDTH
            } else {
                PICTURE_WIDTH / 2.0
            };
            ui.horizontal_top(|ui| {
                crate::pictures::show(ui, portraits, d, width);
                ui.add_space(10.0);
                ui.vertical(|ui| heading(ui));
            });
        }
        None => heading(ui),
    }
    if r.escalated {
        ui.label(
            RichText::new(lang::t("report.lead.escalated"))
                .italics()
                .color(palette().ink_faded),
        );
    }
    let vote = |ui: &mut egui::Ui| {
        if let Some(v) = &r.vote {
            ui.label(
                RichText::new(vote_line(v))
                    .italics()
                    .color(palette().ink_faded),
            );
        }
    };
    if secret.is_none() {
        vote(ui);
    }
    // When packed, the note's own heading takes the byline's line.
    if secret.is_none() || !packed {
        ui.label(
            RichText::new(lang::t("report.byline"))
                .ty(Type::Caption)
                .italics()
                .color(palette().ink_faded),
        );
    }
    rule(ui, false);
    ui.add_space(4.0);
    if let Some((o, _)) = secret {
        // From here down it's a note to you, not the paper's story.
        kicker(
            ui,
            &lang::fill("report.lead.secret", &[("title", &o.title)]),
            palette().stamp,
        );
        vote(ui);
    }
    let paragraphs = reasons(&r.consequences);
    // No minister talks to the paper about a secret.
    let quote = origin
        .filter(|_| secret.is_none())
        .and_then(|o| lead_quote(game, o));
    let numbers = !hidden && !r.consequences.is_empty();
    // The standfirst runs across the page; the quote and the paragraphs
    // under it are set in columns.
    let mut story: Vec<(String, bool)> = Vec::new();
    if let Some(q) = &quote {
        story.push((q.clone(), true));
    }
    story.extend(paragraphs.iter().map(|p| (sentence(p), false)));
    let body = |ui: &mut egui::Ui| {
        let standfirst = if packed { Type::Body } else { Type::Lead };
        ui.label(RichText::new(&r.outcome).ty(standfirst));
        columns(
            ui,
            &story,
            |(t, _)| t.len(),
            |ui, (t, quoted)| {
                ui.add_space(4.0);
                let text = RichText::new(t).ty(Type::Small);
                ui.label(if *quoted { text.italics() } else { text });
            },
        );
    };
    if numbers && ui.available_width() > 3.0 * SIDEBAR_WIDTH {
        let gap = 18.0;
        let main = ui.available_width() - SIDEBAR_WIDTH - gap;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(main, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(main);
                    body(ui);
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(SIDEBAR_WIDTH, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| numbers_box(ui, content, r),
            );
        });
    } else {
        body(ui);
        if numbers {
            ui.add_space(8.0);
            numbers_box(ui, content, r);
        }
    }
}

/// How a decision put to cabinet was made (#447).
fn vote_line(v: &sim::CabinetVote) -> String {
    if v.unanimous() {
        lang::t("report.vote.unanimous").into()
    } else if v.tied {
        lang::t("report.vote.tied").into()
    } else {
        let (won, cast) = (v.count(v.option), v.cast());
        lang::fill("report.vote.carried", &[("won", &won), ("cast", &cast)])
    }
}

/// The government this report is about, when it follows a hung parliament
/// rather than a dilemma. Its paper leads on the deal, not on the last
/// decision before the election (#479).
fn formed<'a>(game: &'a Game, r: &TurnReport) -> Option<&'a sim::Government> {
    if !r.dilemma.is_empty() || r.deferred {
        return None;
    }
    let last = game
        .state
        .actions
        .iter()
        .rfind(|a| !matches!(a, sim::Action::Poll { .. }))?;
    match last {
        sim::Action::Form { government } => Some(government),
        _ => None,
    }
}

fn deal_headline(g: &sim::Government) -> &'static str {
    match g {
        sim::Government::Coalition { .. } => lang::t("report.deal.coalition"),
        sim::Government::Minority => lang::t("report.deal.minority"),
        sim::Government::Opposition => lang::t("report.deal.opposition"),
    }
}

/// Why a delayed consequence happened, under its follow-up story. The paper
/// never names a choice the public doesn't know the whole of (#483, #632),
/// so there it is a word to you instead.
fn because(game: &Game, o: &sim::game::Origin) -> String {
    let when = dated(game, o.turn);
    if game.kept_from_public(o).is_some() {
        lang::fill(
            "report.follow_up.between_us",
            &[("choice", &o.choice), ("when", &when)],
        )
    } else {
        lang::fill(
            "report.follow_up.because",
            &[("choice", &o.choice), ("when", &when)],
        )
    }
}

/// The dilemma the front page leads on: the one decided, or the one put
/// off. Reports from older saves carry no id, so fall back to the history.
fn lead_dilemma<'a>(game: &'a Game, r: &TurnReport) -> Option<&'a Dilemma> {
    let id = if r.dilemma.is_empty() {
        decision(game, r)?.dilemma.as_str()
    } else {
        r.dilemma.as_str()
    };
    game.content.dilemma(id)
}

/// A minister's words on the decision, as the paper quotes them (#378):
/// whoever backed it, or failing that whoever warned against it. Only
/// ministers still in the cabinet are quoted, so a seat's new holder is
/// never handed their predecessor's line.
fn lead_quote(game: &Game, o: &sim::game::Origin) -> Option<String> {
    let d = game.content.dilemma(&o.dilemma)?;
    let c = d.taken(o)?;
    let said = |stance: Stance| {
        c.advice
            .iter()
            .find(|a| a.stance == stance && game.in_cabinet(&a.advisor))
    };
    let a = said(Stance::For).or_else(|| said(Stance::Against))?;
    let role = game
        .content
        .advisor(&a.advisor)
        .map_or("", |x| x.role.as_str());
    Some(quote_line(
        &a.text,
        a.stance,
        game.minister_name(&a.advisor),
        role,
    ))
}

/// “Ring-fence the shares and sign,” said Ana Brel, the Minister of
/// Finance. A quote's closing full stop becomes the comma before "said".
fn quote_line(text: &str, stance: Stance, name: &str, role: &str) -> String {
    let t = text.trim();
    let t = t
        .strip_suffix('.')
        .map_or(t.to_string(), |s| format!("{s},"));
    let quote: &[lang::Value] = &[("quote", &t), ("name", &name)];
    let whole: &[lang::Value] = &[("quote", &t), ("name", &name), ("role", &role)];
    match (stance, role.is_empty()) {
        (Stance::For, true) => lang::fill("report.quote.said", quote),
        (Stance::Against, true) => lang::fill("report.quote.warned", quote),
        (Stance::For, false) => lang::fill("report.quote.said_role", whole),
        (Stance::Against, false) => lang::fill("report.quote.warned_role", whole),
    }
}

/// Widest the portrait beside a minister's note gets.
const MEMO_FACE: f32 = 64.0;

/// The note on the desk from whoever decided for you, your deputy while you
/// were away or the minister whose paper you left: in their voice, then what
/// they decided and what it did.
fn memo_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    m: &sim::DeputyMemo,
    hidden: bool,
) {
    let tight = tight(ui);
    ui.horizontal_top(|ui| {
        // Not after a resignation tonight: the seat has a new face.
        if !tight && game.minister_name(&m.advisor) == m.name {
            portraits.show(ui, &game.portrait_id(&m.advisor), &m.name, MEMO_FACE, false);
            ui.add_space(6.0);
        }
        ui.vertical(|ui| {
            kicker(ui, &m.heading, palette().stamp);
            ui.label(
                RichText::new(lang::fill("report.memo_from", &[("name", &m.name)]))
                    .ty(Type::Heading)
                    .strong()
                    .color(palette().ink),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("“{}”", m.memo))
                    .ty(if tight { Type::Body } else { Type::Lead })
                    .italics(),
            );
        });
    });
    ui.add_space(10.0);
    rule(ui, false);
    ui.add_space(4.0);
    kicker(ui, &m.dilemma, palette().ink);
    ui.label(
        RichText::new(headline(&m.choice))
            .ty(Type::Body)
            .strong()
            .color(palette().ink),
    );
    // What it did, as one paragraph rather than a line per effect, so the
    // note fits with large fonts and wide spacing (#289).
    let mut story = m.outcome.trim().to_string();
    for why in reasons(&m.consequences) {
        story.push(' ');
        story.push_str(&sentence(why));
    }
    ui.label(RichText::new(story.trim_start()).ty(Type::Small));
    tally(ui, &game.content, &m.changes, hidden);
}

/// Why things moved, each reason once: a change to your record can move
/// several voter types for the same one.
fn reasons(consequences: &[Consequence]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for c in consequences {
        let why = c.why.trim();
        if !why.is_empty() && !out.contains(&why) {
            out.push(why);
        }
    }
    out
}

/// "What the papers say": each rival paper's front page on the decision,
/// side by side, or stacked on a narrow window.
fn morning_papers(ui: &mut egui::Ui, r: &TurnReport) {
    if r.papers.is_empty() {
        return;
    }
    if !tight(ui) {
        ui.add_space(12.0);
        rule(ui, true);
        ui.add_space(2.0);
    }
    kicker(ui, lang::t("report.papers"), palette().ink);
    ui.add_space(4.0);
    let gap = 14.0;
    let n = r.papers.len() as f32;
    let side_by_side = ui.available_width() > 1.5 * SIDEBAR_WIDTH * n;
    let width = if side_by_side {
        (ui.available_width() - gap * (n - 1.0)) / n
    } else {
        ui.available_width()
    };
    let layout = if side_by_side {
        egui::Layout::left_to_right(egui::Align::Min)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    };
    ui.with_layout(layout, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for p in &r.papers {
            ui.allocate_ui_with_layout(
                Vec2::new(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| front_page(ui, p, width),
            );
        }
    });
}

/// Small items that have nothing to do with your decision. They bear on the
/// next one (#564), but the paper doesn't say so, and nor does the game.
fn other_news(ui: &mut egui::Ui, r: &TurnReport) {
    let news = r.clues.iter().filter(|c| c.source == ClueSource::Paper);
    for (n, c) in news.enumerate() {
        if n == 0 {
            ui.add_space(if tight(ui) { 4.0 } else { 12.0 });
            kicker(ui, lang::t("report.also"), palette().ink);
        }
        ui.label(
            RichText::new(c.text.trim())
                .ty(Type::Small)
                .color(palette().ink),
        );
    }
}

/// One paper's front page in miniature: masthead, motto, its take, headline
/// and the opening of its article.
fn front_page(ui: &mut egui::Ui, p: &sim::press::FrontPage, width: f32) {
    use sim::press::Tone;
    const PAD: f32 = 10.0;
    let (take, color) = match p.tone {
        Tone::Friendly => (lang::t("report.tone.friendly"), palette().ink_good),
        Tone::Neutral => (lang::t("report.tone.neutral"), palette().ink_faded),
        Tone::Harsh => (lang::t("report.tone.harsh"), palette().ink_bad),
    };
    egui::Frame::new()
        .stroke(Stroke::new(1.0, palette().ink_faded))
        .inner_margin(PAD)
        .show(ui, |ui| {
            ui.set_width((width - 2.0 * PAD - 2.0).max(0.0));
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(p.paper.to_uppercase())
                        .ty(Type::Label)
                        .strong()
                        .color(palette().ink),
                );
                if !p.motto.is_empty() {
                    ui.label(
                        RichText::new(&p.motto)
                            .ty(Type::Caption)
                            .italics()
                            .color(palette().ink_faded),
                    );
                }
            });
            rule(ui, false);
            kicker(ui, take, color);
            ui.label(
                RichText::new(&p.headline)
                    .ty(Type::Label)
                    .strong()
                    .color(palette().ink),
            );
            if !p.opening.is_empty() {
                ui.label(
                    RichText::new(&p.opening)
                        .ty(Type::Small)
                        .color(palette().ink),
                );
            }
        });
}

/// An option label as a headline: "Ration water" stays as it is, with the
/// first letter capitalised and no trailing full stop.
fn headline(choice: &str) -> String {
    let t = choice.trim().trim_end_matches('.');
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// A `why` as a printed sentence: capitalised and ending in one full stop.
/// A line whose own stop sits inside its closing quote needs no other.
fn sentence(why: &str) -> String {
    let mut s = headline(why);
    let words = s.trim_end_matches(['"', '”', '\'', '’']);
    if !words.is_empty() && !words.ends_with(['.', '!', '?', '…']) {
        s.push('.');
    }
    s
}

/// The boxed "The numbers" panel: every consequence's meter and change.
fn numbers_box(ui: &mut egui::Ui, content: &Content, r: &TurnReport) {
    egui::Frame::new()
        .stroke(Stroke::new(1.5, palette().ink))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            kicker(ui, lang::t("report.numbers"), palette().ink);
            rule(ui, false);
            for c in &r.consequences {
                let name = meter_name(content, &c.meter);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).ty(Type::Small));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:+}", c.delta))
                                .ty(Type::Small)
                                .strong()
                                .color(ink_for(c.delta)),
                        );
                    });
                });
            }
        });
}

fn meter_name<'a>(content: &'a Content, id: &'a str) -> &'a str {
    content.meter(id).map(|m| m.name.as_str()).unwrap_or(id)
}

fn ink_for(delta: i32) -> Color32 {
    if delta >= 0 {
        palette().ink_good
    } else {
        palette().ink_bad
    }
}

/// A one-line tally of a story's effects, in ink: "Treasury −3 · Unions +2",
/// or with hidden stats the pixel arrows from the icon sheet.
fn tally(ui: &mut egui::Ui, content: &Content, fx: &Effects, hidden: bool) {
    super::changes_row_in(
        ui,
        content,
        fx,
        hidden,
        (palette().ink_good, palette().ink_bad),
    );
}

/// Whether what `add` sets would run off the page from here, measured out
/// of sight.
pub(super) fn runs_off(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) -> bool {
    let at = ui.cursor().min;
    let room = ui.clip_rect().bottom() - at.y - BELOW_PAGE;
    let page = egui::Rect::from_min_size(at, Vec2::new(ui.available_width(), 10_000.0));
    let mut probe = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(page)
            .layout(egui::Layout::top_down(egui::Align::Min))
            .invisible(),
    );
    add(&mut probe);
    probe.min_rect().height() > room
}

/// The inside page's stories, set a size down on a busy evening that would
/// run off the page.
fn follow_ups(ui: &mut egui::Ui, game: &Game, r: &TurnReport, hidden: bool) {
    let small = runs_off(ui, "stories-measure", |ui| {
        stories(ui, game, r, hidden, false);
    });
    ui.scope(|ui| stories(ui, game, r, hidden, small));
}

/// Echoes of earlier decisions and delayed consequences, as follow-ups, and
/// anything else that happened this quarter, in brief; `small` sets it all
/// a size down.
fn stories(ui: &mut egui::Ui, game: &Game, r: &TurnReport, hidden: bool, small: bool) {
    let content = &game.content;
    // The inquiry's report has a page of its own.
    let found = game.inquiry_found(&r.events).map(|(_, e)| e);
    let (later, other): (Vec<_>, Vec<_>) = (r.events.iter())
        .filter(|e| !found.is_some_and(|f| std::ptr::eq(f, *e)))
        .partition(|e| e.origin.is_some());
    if r.callbacks.is_empty() && later.is_empty() && other.is_empty() {
        return;
    }
    let (story, aside, gap) = if small {
        ui.spacing_mut().item_spacing.y = 1.0;
        (Type::Small, Type::Caption, 3.0)
    } else {
        ui.add_space(12.0);
        rule(ui, true);
        (Type::Body, Type::Small, 6.0)
    };
    for cb in &r.callbacks {
        ui.add_space(gap);
        kicker(ui, lang::t("report.follow_up.title"), palette().stamp);
        ui.label(
            RichText::new(sentence(&cb.text))
                .ty(story)
                .strong()
                .color(palette().ink),
        );
        tally(ui, content, &cb.changes, hidden);
    }
    for e in later {
        ui.add_space(gap);
        let Some(o) = &e.origin else { continue };
        kicker(
            ui,
            &lang::fill("report.follow_up.about", &[("title", &o.title)]),
            palette().stamp,
        );
        ui.label(
            RichText::new(sentence(&e.text))
                .ty(story)
                .strong()
                .color(palette().ink),
        );
        ui.label(
            RichText::new(because(game, o))
                .ty(Type::Caption)
                .italics()
                .color(palette().ink_faded),
        );
        for p in &e.proven_right {
            let who = short_role(&p.role);
            ui.label(
                RichText::new(format!("{who} ({}): “{}”", p.name, p.quote))
                    .ty(Type::Caption)
                    .italics()
                    .color(palette().ink_faded),
            );
        }
        tally(ui, content, &e.changes, hidden);
    }
    if !other.is_empty() {
        ui.add_space(gap);
        kicker(ui, lang::t("report.in_brief"), palette().ink);
        for e in other {
            bullet(
                ui,
                RichText::new("•").ty(aside),
                RichText::new(&e.text).ty(aside),
            );
            tally(ui, content, &e.changes, hidden);
        }
    }
}

/// How the ministers took it, and anyone new at the table, set a size down
/// when so many have something to say that they would run off the page.
fn cabinet_column(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    hidden: bool,
) {
    let small = tight(ui)
        || runs_off(ui, "cabinet-measure", |ui| {
            cabinet_lines(ui, game, portraits, r, hidden, false);
        });
    ui.scope(|ui| cabinet_lines(ui, game, portraits, r, hidden, small));
}

fn cabinet_lines(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    hidden: bool,
    small: bool,
) {
    if r.cabinet.is_empty() && r.appointments.is_empty() {
        return;
    }
    let content = &game.content;
    let set = |text: RichText| if small { text.ty(Type::Small) } else { text };
    page_rule(ui);
    if small {
        ui.spacing_mut().item_spacing.y = 2.0;
    }
    kicker(ui, lang::t("report.page.cabinet"), palette().ink);
    for (i, c) in r.cabinet.iter().enumerate() {
        let (_, role) = advisor_name(game, &c.advisor);
        // A resigning minister may already have been replaced.
        let (name, face) = if c.resigned {
            super::resignation::who_left(game, r, &c.advisor)
        } else {
            (
                game.minister_name(&c.advisor).to_string(),
                game.portrait_id(&c.advisor),
            )
        };
        let name = name.as_str();
        if c.resigned {
            ui.horizontal(|ui| {
                portraits.show(ui, &face, name, 32.0, true);
                ui.label(
                    set(RichText::new(lang::fill(
                        "report.cabinet.resigned",
                        &[("name", &name), ("role", &role)],
                    )))
                    .color(palette().ink_bad),
                );
            });
            continue;
        }
        let kind = reaction(c.delta, content.world.cabinet.sidelined);
        let color = match kind {
            Reaction::Heard => palette().ink_good,
            Reaction::PassedOver => palette().ink_faded,
            Reaction::Overruled => palette().ink_bad,
        };
        let pick = game.state.turn as usize + i;
        let said = content
            .advisor(&c.advisor)
            .and_then(|a| reaction_line(&a.reactions, kind, pick))
            .map_or_else(
                || kind.fallback().to_string(),
                |l| format!("\u{201c}{l}\u{201d}"),
            );
        let resign = content.world.cabinet.resign_below;
        let band = super::mood::mood(game.confidence(&c.advisor), resign);
        ui.horizontal(|ui| {
            portraits.show(ui, &face, name, 32.0, false);
            // Their mood now, as the cabinet room's badge (#44).
            let ppp = ui.ctx().pixels_per_point();
            let px = (2.0 * ppp).round().max(1.0) / ppp;
            let side = super::mood::MOOD as f32 * px;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            super::mood::paint_mood(ui.painter(), band, rect.min, px, ppp);
            // What they say to you, wrapping beside the face; the exact
            // change in confidence only when the numbers are shown.
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    set(RichText::new(format!("{name}, {role}:")))
                        .strong()
                        .color(color),
                );
                ui.label(set(RichText::new(said)).italics().color(palette().ink));
                if !hidden {
                    ui.label(
                        RichText::new(lang::fill(
                            "report.cabinet.confidence",
                            &[("change", &delta_text(c.delta))],
                        ))
                        .ty(Type::Caption)
                        .color(palette().ink_faded),
                    );
                }
            });
        });
    }
    if !appointment_apart(r) {
        appointments(ui, game, portraits, r);
    }
}

/// The rule over a page's first story, left out when it is set tight.
fn page_rule(ui: &mut egui::Ui) {
    if !tight(ui) {
        ui.add_space(12.0);
        rule(ui, true);
        ui.add_space(4.0);
    }
}

/// Anyone new at the cabinet table, and who else you could have.
fn appointments(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits, r: &TurnReport) {
    let small = tight(ui);
    let set = |text: RichText| if small { text.ty(Type::Small) } else { text };
    for ap in &r.appointments {
        ui.add_space(8.0);
        kicker(
            ui,
            &lang::fill("report.appointment.title", &[("role", &ap.role)]),
            palette().stamp,
        );
        ui.horizontal(|ui| {
            portraits.show(ui, &game.portrait_id(&ap.advisor), &ap.name, 48.0, false);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&ap.name)
                        .ty(Type::Label)
                        .strong()
                        .color(palette().ink),
                );
                ui.label(set(RichText::new(&ap.bio)).italics());
                ui.label(
                    RichText::new(if tight(ui) {
                        lang::fill(
                            "report.appointment.replaces_short",
                            &[("name", &ap.replaces)],
                        )
                    } else {
                        lang::fill("report.appointment.replaces", &[("name", &ap.replaces)])
                    })
                    .ty(Type::Caption)
                    .color(palette().ink_faded),
                );
            });
        });
        appointment_choice(ui, game, portraits, &ap.advisor);
    }
}

/// How a minister took the decision, by their change in confidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reaction {
    Heard,
    Overruled,
    PassedOver,
}

impl Reaction {
    /// Said for a seat with no lines of its own (e.g. a coalition
    /// partner's minister).
    fn fallback(self) -> &'static str {
        match self {
            Reaction::Heard => lang::t("report.cabinet.heard"),
            Reaction::Overruled => lang::t("report.cabinet.overruled"),
            Reaction::PassedOver => lang::t("report.cabinet.passed_over"),
        }
    }
}

fn reaction(delta: i32, sidelined: i32) -> Reaction {
    if delta >= 0 {
        Reaction::Heard
    } else if delta == -sidelined {
        Reaction::PassedOver
    } else {
        Reaction::Overruled
    }
}

/// One of the seat's lines for `kind`, chosen by `pick` so it changes from
/// turn to turn and seat to seat without any randomness.
fn reaction_line(r: &sim::content::Reactions, kind: Reaction, pick: usize) -> Option<&str> {
    let pool = match kind {
        Reaction::Heard => &r.heard,
        Reaction::Overruled => &r.overruled,
        Reaction::PassedOver => &r.passed_over,
    };
    (!pool.is_empty()).then(|| pool[pick % pool.len()].as_str())
}

/// Where the report keeps a request to appoint someone else, until the
/// screen acts on it.
fn appoint_request_id() -> egui::Id {
    egui::Id::unique("appoint-instead")
}

/// The seat and successor (index into its `successors`) the player asked
/// to appoint instead, since the last call.
pub(crate) fn take_appoint_request(ctx: &egui::Context) -> Option<(String, usize)> {
    crate::memory::game(ctx).take::<(String, usize)>(appoint_request_id())
}

/// The appointment card's other half: while the seat a resignation just
/// filled is still open, the others in line, each with one button to bring
/// them in instead. The button carries the name, so a single alternative
/// reads as one choice (keep the newcomer, or swap), not a second newcomer.
fn appointment_choice(ui: &mut egui::Ui, game: &Game, portraits: &mut Portraits, advisor: &str) {
    if !game.can_appoint(advisor) {
        return;
    }
    let in_line = game.candidates(advisor);
    if in_line.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new(in_line_caption(game.minister_name(advisor), in_line.len()))
            .ty(Type::Caption)
            .color(palette().ink_faded),
    );
    for (i, s) in in_line {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let face = game.candidate_portrait_id(advisor, i);
            portraits.show(ui, &face, &s.name, 32.0, false);
            ui.vertical(|ui| {
                // The button keeps the game's own dark look on the paper.
                let b = ui
                    .scope(|ui| {
                        ui.visuals_mut().override_text_color = None;
                        ui.add(crate::style::button(lang::fill(
                            "report.appointment.instead",
                            &[("name", &s.name)],
                        )))
                    })
                    .inner
                    .on_hover_text(lang::fill(
                        "report.appointment.instead_hint",
                        &[("name", &s.name)],
                    ));
                ui.label(RichText::new(s.blurb()).ty(Type::Caption).italics());
                if b.clicked() {
                    let ask = (advisor.to_string(), i);
                    crate::memory::game(ui.ctx()).set(appoint_request_id(), ask);
                }
            });
        });
    }
}

/// The line above the others in line: says plainly that the newcomer is
/// already in post and how many alternatives there are (#382).
fn in_line_caption(newcomer: &str, others: usize) -> String {
    let who = if others == 1 {
        lang::t("report.appointment.one_other").to_string()
    } else {
        lang::fill("report.appointment.others", &[("n", &others)])
    };
    lang::fill(
        "report.appointment.about",
        &[("name", &newcomer), ("others", &who)],
    )
}

/// The election's headline set into the page, for saves from before seat
/// counts (`super::election_night` shows the rest, full screen).
fn election_inset(ui: &mut egui::Ui, game: &Game, el: &sim::game::ElectionResult) {
    let content = &game.content;
    super::Pixel::new(super::Kind::Panel)
        .fill(palette().card)
        .margin(12)
        .flat()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.visuals_mut().override_text_color = None;
            let (msg, color) = if el.won {
                (lang::t("report.election.won"), palette().good)
            } else {
                (lang::t("report.election.lost"), palette().bad)
            };
            ui.label(
                RichText::new(lang::fill(
                    "report.election.day",
                    &[
                        ("party", &content.world.election.party),
                        ("share", &format!("{:.1}", el.share)),
                        ("result", &msg),
                    ],
                ))
                .ty(Type::Heading)
                .color(color),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crease_stays_in_the_margins() {
        let sheet = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), Vec2::new(700.0, 500.0));
        let print = sheet.shrink(MARGIN - EDGE);
        let shapes = fold_shapes(sheet);
        assert!(!shapes.is_empty());
        for s in shapes {
            let egui::Shape::LineSegment { points, .. } = s else {
                panic!("the crease is made of lines");
            };
            let (a, b) = (points[0].x, points[1].x);
            assert!(sheet.x_range().contains(a) && sheet.x_range().contains(b));
            assert!(a.max(b) < print.left() || a.min(b) > print.right());
        }
    }

    #[test]
    fn reactions_follow_the_confidence_change() {
        assert_eq!(reaction(3, 2), Reaction::Heard);
        assert_eq!(reaction(-2, 2), Reaction::PassedOver);
        assert_eq!(reaction(-5, 2), Reaction::Overruled);
        let r = sim::content::Reactions {
            heard: vec!["a".into(), "b".into()],
            overruled: vec![],
            passed_over: vec!["c".into()],
        };
        assert_eq!(reaction_line(&r, Reaction::Heard, 3), Some("b"));
        assert_eq!(reaction_line(&r, Reaction::PassedOver, 7), Some("c"));
        assert_eq!(reaction_line(&r, Reaction::Overruled, 0), None);
    }

    #[test]
    fn columns_split_at_half_the_text() {
        assert_eq!(super::column_split(&[10, 10, 10, 10]), 2);
        assert_eq!(super::column_split(&[50, 10, 10]), 1);
        assert_eq!(super::column_split(&[5, 5, 50]), 2);
        assert_eq!(super::column_split(&[1, 1]), 1);
    }

    #[test]
    fn in_line_caption_counts_the_alternatives() {
        let one = in_line_caption("Bram Oduya", 1);
        assert!(one.starts_with("Bram Oduya takes the seat"), "{one}");
        assert!(one.contains("one other name is in line"), "{one}");
        assert!(in_line_caption("Bram Oduya", 3).contains("3 others are in line"));
    }

    fn game(seed: u64) -> Game {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = sim::Content::load_dir(&dir).expect("content loads");
        Game::new(std::sync::Arc::new(content), seed)
    }

    #[test]
    fn quotes_read_like_a_news_story() {
        assert_eq!(
            quote_line(
                "Ring-fence the shares and sign.",
                Stance::For,
                "Ana Brel",
                "Minister of Finance"
            ),
            "“Ring-fence the shares and sign,” said Ana Brel, the Minister of Finance."
        );
        assert_eq!(
            quote_line(
                "Nobody else can close it?",
                Stance::Against,
                "Mira Castell",
                ""
            ),
            "“Nobody else can close it?” warned Mira Castell."
        );
    }

    /// Every outcome makes at least two sentences of article prose on the
    /// front page (#378): its standfirst and a minister's quote.
    #[test]
    fn every_option_has_a_standfirst_and_someone_to_quote() {
        let g = game(1);
        for d in &g.content.dilemmas {
            for c in &d.options {
                let who = format!("{} / {}", d.id, c.label);
                assert!(!c.outcome.trim().is_empty(), "{who}: no outcome");
                assert!(!c.advice.is_empty(), "{who}: no minister to quote");
            }
        }
    }

    /// Every front page has a picture and a quote, whether the dilemma was
    /// decided or put off (#378).
    #[test]
    fn every_front_page_has_a_picture() {
        for seed in 1..4 {
            let mut g = game(seed);
            for turn in 0..12 {
                // A hung parliament puts a deal on the desk, not a dilemma.
                if g.is_over() || g.forming_government().is_some() {
                    break;
                }
                let r = if turn == 1 && g.can_defer() {
                    g.defer().expect("defers")
                } else {
                    let opt = g.available_options()[0].0;
                    g.choose(opt).expect("chooses")
                };
                let d = lead_dilemma(&g, &r).expect("front page has a dilemma for its picture");
                assert_eq!(d.id, r.dilemma);
                if let Some(o) = decision(&g, &r) {
                    assert_eq!(o.dilemma, r.dilemma);
                }
            }
        }
    }

    #[test]
    fn a_follow_up_never_calls_a_secret_the_governments_choice() {
        let g = game(1);
        let origin = |dilemma: &str, choice: &str| sim::game::Origin {
            turn: 1,
            dilemma: dilemma.into(),
            title: String::new(),
            choice: choice.into(),
            english: None,
            deputy: false,
            by: None,
        };
        let paid = origin("ransom_note", "Pay quietly");
        assert!(g.kept_from_public(&paid).is_some());
        assert!(because(&g, &paid).starts_with("Between us:"));
        let refused = origin("ransom_note", "Refuse and rebuild");
        assert!(g.kept_from_public(&refused).is_none());
        assert!(because(&g, &refused).contains("the government's choice"));
    }

    #[test]
    fn report_pages_parse_and_keep_their_order() {
        let (letters, news) = ReportPage::ALL.split_at(LETTERS.len());
        // Every resignation comes before any of the news (#381).
        for (n, p) in letters.iter().enumerate() {
            assert_eq!(*p, ReportPage::Resignation(n));
            assert_eq!(ReportPage::parse(LETTERS[n]), Some(*p));
        }
        for (i, p) in news.iter().enumerate() {
            let name = [
                "inquiry",
                "front",
                "memo",
                "note",
                "note-2",
                "byelection",
                "papers",
                "inside",
                "cabinet",
                "appointment",
                "elsewhere",
                "street",
            ][i];
            assert_eq!(ReportPage::parse(name), Some(*p));
        }
        // An inquiry's report is a front page of its own, ahead of the
        // morning's (#727).
        assert_eq!(news[..2], [ReportPage::Inquiry, ReportPage::Front]);
        // The street is the last page, after the news (#191).
        assert_eq!(ReportPage::ALL.last(), Some(&ReportPage::Street));
        assert_eq!(ReportPage::parse("back"), None);
    }

    #[test]
    fn every_minister_who_goes_gets_a_page_for_their_letter() {
        let g = game(1);
        let seats = g.content.world.advisors.len();
        assert!(seats <= LETTERS.len(), "{seats} seats need as many pages");
        let gone = |advisor: &str, resigned| sim::game::CabinetReaction {
            advisor: advisor.into(),
            delta: -9,
            resigned,
        };
        let r = TurnReport {
            cabinet: vec![
                gone("finance", true),
                gone("labour", false),
                gone("interior", true),
            ],
            ..Default::default()
        };
        let pages = ReportPage::shown(&g, &r);
        let first = [
            ReportPage::Resignation(0),
            ReportPage::Resignation(1),
            ReportPage::Front,
        ];
        assert_eq!(pages[..3], first);
    }

    #[test]
    fn an_appointment_moves_to_its_own_page_when_the_corridors_are_full() {
        let mut r = TurnReport::default();
        r.appointments.push(sim::game::Appointment {
            advisor: "finance".into(),
            name: "Hal Rennick".into(),
            role: "Minister of Finance".into(),
            bio: String::new(),
            replaces: "Ines Moravec".into(),
        });
        let line = sim::game::CabinetReaction {
            advisor: "labour".into(),
            delta: 5,
            resigned: false,
        };
        r.cabinet = vec![line.clone(); LINES_WITH_APPOINTMENT];
        assert!(!appointment_apart(&r));
        r.cabinet.push(line);
        assert!(appointment_apart(&r));
        r.appointments.clear();
        assert!(!appointment_apart(&r));
    }

    #[test]
    fn two_papers_worth_of_talk_gets_its_own_page() {
        let g = game(1);
        let clue = |source| sim::Clue {
            source,
            text: "Talk.".into(),
            by: String::new(),
            noticed: "the talk".into(),
        };
        let mut r = TurnReport {
            clues: vec![clue(ClueSource::Paper), clue(ClueSource::Street)],
            ..Default::default()
        };
        assert!(!clues_apart(&r));
        assert!(!ReportPage::shown(&g, &r).contains(&ReportPage::Elsewhere));
        r.clues.push(clue(ClueSource::Street));
        assert!(clues_apart(&r));
        assert!(ReportPage::shown(&g, &r).contains(&ReportPage::Elsewhere));
    }

    #[test]
    fn the_masthead_band_drops_what_will_not_fit() {
        assert_eq!(band_fits(600.0, 120.0, 40.0, 240.0), (true, true));
        // Too narrow for all three: the ear keeps its place, the number goes.
        assert_eq!(band_fits(420.0, 120.0, 40.0, 240.0), (false, true));
        // Too narrow even for the ear.
        assert_eq!(band_fits(340.0, 120.0, 40.0, 240.0), (true, false));
        assert_eq!(band_fits(150.0, 120.0, 40.0, 240.0), (false, false));
    }

    #[test]
    fn edition_is_dated_to_the_month_it_is_now() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = sim::Content::load_dir(&dir).expect("content loads");
        let mut g = Game::new(std::sync::Arc::new(content), 3);
        // After a decision the turn moves on, so the month now is later than
        // the month the decision was taken in. The paper follows the top bar.
        g.state.turn = 3;
        assert_ne!(g.month_at(2), g.month());
        let r = TurnReport::default();
        assert_eq!(edition(&g, &r), format!("{} edition", g.date_label()));
        assert_eq!(
            edition_label("April, Year 1", true),
            "April, Year 1 · late edition"
        );
    }

    #[test]
    fn headlines_and_sentences_read_as_print() {
        assert_eq!(headline("ration water to farms."), "Ration water to farms");
        assert_eq!(
            sentence("farmers lose a harvest"),
            "Farmers lose a harvest."
        );
        assert_eq!(sentence("Is this fair?"), "Is this fair?");
        assert_eq!(sentence(""), "");
        // A stop inside the closing quote is enough (#453)...
        for s in [
            "'It forgot.'",
            "'Why us?'",
            "“No!”",
            "‘Enough.’",
            "\"Quite.\"",
        ] {
            assert_eq!(sentence(s), s);
        }
        assert_eq!(sentence("'It forgot.'."), "'It forgot.'");
        // ...and a quote without one still gets it.
        assert_eq!(sentence("'Death panels'"), "'Death panels'.");
        assert_eq!(sentence("it is the voters'"), "It is the voters'.");
    }

    #[test]
    fn the_paper_before_election_night_keeps_the_result_to_itself() {
        // Not every game lasts until its first election, so look for one.
        for seed in 0..40 {
            let mut g = game(seed);
            for _ in 0..g.content.world.game.turns_per_term {
                if g.is_over() {
                    break;
                }
                let r = g.choose(0).expect("choice");
                let Some(el) = r.election.as_ref().filter(|e| e.count.is_some()) else {
                    continue;
                };
                let (term, date) = clock(&g, Some(&r));
                assert_eq!((term, el.term), (1, 1));
                assert_eq!(date, "December, Year 3");
                assert_eq!(edition(&g, &r), "December, Year 3 edition");
                // Once the night is over the clock moves on.
                assert_eq!(clock(&g, None).1, g.date_label());
                return;
            }
        }
        panic!("no seed reached an election");
    }

    #[test]
    fn a_new_paper_opens_on_the_front_page() {
        let ctx = egui::Context::default();
        let id = page_id(&game(3));
        keep_page(&ctx, id, ReportPage::Street, false);
        assert_eq!(open_page(&ctx, id), ReportPage::Street);
        // Put down: the next paper with the same turn starts at the front.
        keep_page(&ctx, id, ReportPage::Street, true);
        assert_eq!(open_page(&ctx, id), crate::screenshot::report_page());
        assert_ne!(id, page_id(&game(4)));
    }

    #[test]
    fn the_paper_after_a_hung_parliament_leads_on_the_deal() {
        let mut seen = false;
        for seed in 0..40 {
            let mut g = game(seed);
            while !g.is_over() && g.forming_government().is_none() && g.state.turn < 13 {
                let r = g.choose(0).expect("choice");
                assert!(formed(&g, &r).is_none());
            }
            if g.forming_government().is_none() || !g.minority_possible() {
                continue;
            }
            let r = g.form_government(sim::Government::Minority).expect("forms");
            assert_eq!(formed(&g, &r), Some(&sim::Government::Minority));
            seen = true;
            break;
        }
        assert!(seen, "no seed reached a hung parliament");
    }
}
