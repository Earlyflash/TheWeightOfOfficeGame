//! Your own memoirs (#627), on the History page of the game-over card: a
//! page for each chapter, then the reviews. The rules are in
//! `sim::own_memoir`; a published book is kept with the game in the
//! player's record.

use crate::lang;
use crate::profile::Profile;
use crate::style::{Type, TypeExt, palette};
use crate::widgets::{BIG_BUTTON, changes_row_in, page_turner, section, split, when};
use eframe::egui::{self, RichText, Vec2};
use sim::own_memoir::{Chapter, Review, Telling, chapters, publish};
use sim::{Game, Memoir};

/// The book being written.
#[derive(Clone, Default)]
struct Draft {
    /// On the card instead of the history books.
    open: bool,
    chapter: usize,
    told: Vec<Option<Telling>>,
}

/// What the History page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Desk {
    /// The history books, with a button to what comes next, if anything.
    Books(Option<&'static str>),
    Writing,
    Reviews(Memoir),
}

/// What the player did with it this frame.
pub(super) enum Written {
    Nothing,
    Published(Memoir),
}

fn draft_id() -> egui::Id {
    egui::Id::unique("own_memoir_draft")
}

fn book_id() -> egui::Id {
    egui::Id::unique("own_memoir_book")
}

/// The room [`open_button`] takes under the history books.
pub(super) fn button_room(ui: &egui::Ui) -> f32 {
    let line = Type::Label.size() + 2.0 * ui.spacing().button_padding.y;
    line.max(ui.spacing().interact_size.y) + 2.0 * ui.spacing().item_spacing.y + 8.0
}

/// Where the player is with their book.
pub(super) fn desk(ctx: &egui::Context, game: &Game, profile: &Profile) -> Desk {
    let store = crate::memory::game(ctx);
    let kept = || profile.run_of(game)?.memoir.clone();
    let book = store.get::<Memoir>(book_id()).or_else(kept);
    let draft = store.get::<Draft>(draft_id()).unwrap_or_default();
    match book {
        Some(book) if draft.open => Desk::Reviews(book),
        Some(_) => Desk::Books(Some(lang::t("memoir.read"))),
        None if chapters(game).is_empty() => Desk::Books(None),
        None if draft.open => Desk::Writing,
        None => Desk::Books(Some(lang::t("memoir.write"))),
    }
}

/// Opens the book, or puts it away, from the history books.
fn set_open(ctx: &egui::Context, open: bool) {
    let store = crate::memory::game(ctx);
    let draft = store.get::<Draft>(draft_id()).unwrap_or_default();
    store.set(draft_id(), Draft { open, ..draft });
}

/// The way in, under the history books.
pub(super) fn open_button(ui: &mut egui::Ui, label: &str) {
    ui.add_space(4.0);
    if ui.add(crate::style::button(label)).clicked() {
        set_open(ui.ctx(), true);
    }
}

/// One chapter, and the way to the next. `confirm` turns the page once the
/// chapter is told.
pub(super) fn write(ui: &mut egui::Ui, game: &Game, confirm: bool) -> Written {
    let chapters = chapters(game);
    let ctx = ui.ctx().clone();
    let store = crate::memory::game(&ctx);
    let mut draft = store.get::<Draft>(draft_id()).unwrap_or_default();
    draft.told.resize(chapters.len(), None);
    let n = draft.chapter.min(chapters.len() - 1);
    let chapter = &chapters[n];
    let told = &mut draft.told[n];

    let count = lang::fill(
        "memoir.chapter",
        &[("n", &(n + 1)), ("of", &chapters.len())],
    );
    section(ui, &count);
    let origin = &chapter.origin;
    ui.label(RichText::new(&origin.title).ty(Type::Lead));
    let chose = lang::fill(
        "common.you_chose",
        &[
            ("date", &when(game, origin.turn)),
            ("choice", &origin.choice),
        ],
    );
    ui.label(RichText::new(chose).ty(Type::Small));
    let pal = palette();
    if !chapter.changes.is_empty() {
        ui.label(
            RichText::new(lang::t("memoir.changes"))
                .ty(Type::Small)
                .color(pal.muted),
        );
        let inks = (pal.good, pal.bad);
        changes_row_in(ui, &game.content, &chapter.changes, false, inks);
    }
    ui.add_space(8.0);
    ways_to_tell(ui, chapter, told);
    ui.add_space(6.0);
    passage(ui, game, chapter, told.as_ref());
    ui.add_space(10.0);

    let last = n + 1 == chapters.len();
    let ready = told.is_some();
    let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
    let onward = if last {
        lang::t("memoir.publish")
    } else {
        lang::t("memoir.next")
    };
    let back = if n == 0 {
        lang::t("memoir.not_now")
    } else {
        lang::t("common.back")
    };
    let labels = [back.to_string(), format!("{onward} ({enter})")];
    let (went_back, mut went_on) = ui
        .horizontal(|ui| {
            let w = crate::style::button_group_width(ui, &[&labels[0], &labels[1]]).max(200.0);
            let button = |i: usize| {
                crate::style::button(labels[i].as_str()).min_size(Vec2::new(w, BIG_BUTTON))
            };
            let back = ui.add(button(0)).clicked();
            (back, ui.add_enabled(ready, button(1)).clicked())
        })
        .inner;
    went_on |= confirm && ready;
    if went_back {
        draft.open = n > 0;
        draft.chapter = n.saturating_sub(1);
    } else if went_on && !last {
        draft.chapter = n + 1;
    } else if went_on {
        let told: Option<Vec<Telling>> = draft.told.iter().cloned().collect();
        if let Some(book) = told.and_then(|t| publish(game, &t)) {
            store.set(book_id(), book.clone());
            store.set(draft_id(), draft);
            return Written::Published(book);
        }
    }
    store.set(draft_id(), draft);
    Written::Nothing
}

/// Stand by it, own it, or blame someone who was there.
fn ways_to_tell(ui: &mut egui::Ui, chapter: &Chapter, told: &mut Option<Telling>) {
    let blaming = matches!(told, Some(Telling::Blame(_)));
    // Whoever argued for it comes first.
    let first = chapter.table.first().map(|w| w.name.clone());
    let ways = [
        (lang::t("memoir.stand"), Some(Telling::Stand)),
        (lang::t("memoir.own"), Some(Telling::Own)),
        (lang::t("memoir.blame"), first.map(Telling::Blame)),
    ];
    let labels = ways.each_ref().map(|w| w.0);
    ui.horizontal(|ui| {
        let w = crate::style::button_group_width(ui, &labels);
        for (label, way) in ways {
            let on = match &way {
                Some(Telling::Blame(_)) => blaming,
                way => way.is_some() && *told == *way,
            };
            let button = crate::style::button(label)
                .selected(on)
                .min_size(Vec2::new(w, 0.0));
            let resp = ui
                .add_enabled(way.is_some(), button)
                .on_disabled_hover_text(lang::t("memoir.nobody"));
            if resp.clicked() && !on {
                *told = way;
            }
        }
    });
    // It keeps its room while it's hidden, so nothing under it moves.
    ui.scope(|ui| {
        if !blaming {
            ui.set_invisible();
        }
        ui.horizontal_wrapped(|ui| {
            for w in &chapter.table {
                let side = if w.warned {
                    lang::t("memoir.warned")
                } else {
                    lang::t("memoir.argued")
                };
                let way = Some(Telling::Blame(w.name.clone()));
                let button = crate::style::button(format!("{}: {side}", w.name));
                if ui.add(button.selected(*told == way)).clicked() {
                    *told = way;
                }
            }
        });
    });
}

/// What you write, or a prompt until you have picked. As tall as the longest
/// it could be.
fn passage(ui: &mut egui::Ui, game: &Game, chapter: &Chapter, told: Option<&Telling>) {
    let blame = chapter.table.iter().map(|w| Telling::Blame(w.name.clone()));
    let tall = [Telling::Stand, Telling::Own]
        .into_iter()
        .chain(blame)
        .map(|t| RichText::new(chapter.passage(&game.content, &t)).italics())
        .map(|text| height(ui, text.ty(Type::Body)))
        .fold(0.0, f32::max);
    let top = ui.cursor().top();
    let text = match told {
        Some(t) => RichText::new(chapter.passage(&game.content, t)).italics(),
        None => RichText::new(lang::t("memoir.how")).color(palette().muted),
    };
    ui.label(text.ty(Type::Body));
    ui.add_space((top + tall - ui.min_rect().bottom()).max(0.0));
}

fn height(ui: &egui::Ui, text: RichText) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            ui.available_width(),
            egui::FontSelection::Default,
        )
        .size()
        .y
}

/// Space above each review.
const REVIEW_GAP: f32 = 6.0;

/// The finished book and what they made of it, over as few pages as it takes
/// to fit. `below` is the height the card needs under it.
pub(super) fn reviews(ui: &mut egui::Ui, book: &Memoir, below: f32) {
    section(ui, lang::t("memoir.title"));
    let title = RichText::new(format!("\"{}\"", book.title)).ty(Type::Heading);
    ui.label(title.color(palette().gold));

    let gap = ui.spacing().item_spacing.y;
    let by = |r: &Review| RichText::new(&r.by).ty(Type::Label).color(palette().muted);
    let text = |r: &Review| RichText::new(&r.text).ty(Type::Body);
    let heights: Vec<f32> = (book.reviews.iter())
        .map(|r| REVIEW_GAP + height(ui, by(r)) + height(ui, text(r)) + 2.0 * gap)
        .collect();
    let room = ui.clip_rect().bottom() - ui.cursor().top() - below - button_room(ui);
    let pages = split(&heights, room);
    let id = egui::Id::unique("own_memoir_reviews");
    let ctx = ui.ctx().clone();
    let store = crate::memory::game(&ctx);
    let page = store.get::<usize>(id).unwrap_or(0).min(pages.len() - 1);
    for r in &book.reviews[pages[page].clone()] {
        ui.add_space(REVIEW_GAP);
        ui.label(by(r));
        ui.label(text(r));
    }
    ui.add_space(REVIEW_GAP);
    if pages.len() > 1 {
        let to = page_turner(
            ui,
            [lang::t("common.previous"), lang::t("common.next")],
            page,
            pages.len(),
        );
        store.set(id, to);
    }
    if ui
        .add(crate::style::button(lang::t("memoir.back")))
        .clicked()
    {
        set_open(&ctx, false);
    }
}

/// A book for screenshots and invented past games: a warner blamed, one
/// decision stood by, one owned.
pub(crate) fn sample(game: &Game) -> Vec<Telling> {
    let tell = |(n, c): (usize, Chapter)| match n {
        0 => (c.table.last()).map_or(Telling::Own, |w| Telling::Blame(w.name.clone())),
        1 => Telling::Stand,
        _ => Telling::Own,
    };
    chapters(game).into_iter().enumerate().map(tell).collect()
}

/// `--memoirs`: what the History page opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoirShot {
    /// The first chapter, not told yet.
    Write,
    /// The first chapter, blaming someone.
    Blame,
    Reviews,
}

impl MemoirShot {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "write" => MemoirShot::Write,
            "blame" => MemoirShot::Blame,
            "reviews" => MemoirShot::Reviews,
            _ => return None,
        })
    }

    /// Open the book there.
    pub(crate) fn set(self, ctx: &egui::Context, game: &Game) {
        let store = crate::memory::game(ctx);
        let told = sample(game);
        if self == MemoirShot::Reviews
            && let Some(book) = publish(game, &told)
        {
            store.set(book_id(), book);
        }
        let told = match self {
            MemoirShot::Write => Vec::new(),
            _ => told.into_iter().map(Some).collect(),
        };
        let draft = Draft {
            open: true,
            chapter: 0,
            told,
        };
        store.set(draft_id(), draft);
    }
}
