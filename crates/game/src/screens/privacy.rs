//! Telemetry consent (#254): the first-run card that asks the two
//! questions, the in-game privacy page (`docs/PRIVACY.md`, built in) and
//! the "What's sent" view of the pending queue. The rules are in
//! `docs/TELEMETRY.md`: an explicit choice, nothing pre-selected, both
//! answers equally prominent, and nothing queued until both are answered.

use crate::LeaderApp;
use crate::fit::ShowFit;
use crate::keys::{self, Action};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use crate::telemetry::{self, Consent};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{Kind, Pixel, bullet, plaque};
use eframe::egui::{self, Align2, Key, Modifiers, RichText, Sense, vec2};

const CARD_W: f32 = 600.0;
const PAGE_W: f32 = 720.0;
/// The tallest a page of the privacy text gets.
const PAGE_H: f32 = 520.0;
/// The most rows of a table shown together before it may break. Fewer when
/// the player's text size and spacing make a piece too tall for a page.
const TABLE_ROWS: usize = 4;

/// What the consent card, the privacy page and "What's sent" are doing.
#[derive(Default)]
pub(crate) struct PrivacyState {
    /// The answers picked on the card so far (saved on Continue).
    pub(crate) draft: Consent,
    /// The card's keyboard focus: none until an arrow is pressed.
    focus: Option<usize>,
    /// The privacy page is open.
    pub(crate) page: bool,
    /// The page of the privacy text showing (it's split so it never
    /// scrolls, #173).
    pub(crate) page_no: usize,
    /// "What's sent" is open.
    pub(crate) sent: bool,
    /// Show the card even though both questions are answered (`--consent`).
    pub(crate) force_card: bool,
}

impl PrivacyState {
    /// A page or view is open over everything else.
    pub(crate) fn overlay_open(&self) -> bool {
        self.page || self.sent
    }
}

/// The card's focus slots: Share, Don't share, Send, Don't send, the
/// "Exactly what we collect" link and Continue, by row.
const ROWS: [&[usize]; 4] = [&[0, 1], &[2, 3], &[4], &[5]];
/// The rows when only the play question is asked again.
const ROWS_AGAIN: [&[usize]; 3] = [&[0, 1], &[4], &[5]];

fn row_of(rows: &[&[usize]], slot: usize) -> usize {
    rows.iter().position(|r| r.contains(&slot)).unwrap_or(0)
}

impl LeaderApp {
    /// The first-run card is due: no answer yet to one of the questions.
    pub(crate) fn consent_due(&self) -> bool {
        self.privacy.force_card
            || (!self.args.automated()
                && !Consent {
                    share: self.settings.share_play,
                    crashes: self.settings.send_crashes,
                }
                .answered())
    }

    /// Only "Share how I play?" is open: the player answered both questions
    /// before its wording changed (see `settings::SHARE_TERMS`).
    fn asking_again(&self) -> bool {
        self.settings.share_play.is_none() && self.settings.send_crashes.is_some()
    }

    /// Keep the settings file's copy of the install ID in step with
    /// telemetry's (it changes after "Delete my data").
    pub(crate) fn sync_identity(&mut self) {
        let (id, _) = self.telemetry.identity_and_status();
        if self.telemetry.available() && id.id != self.settings.install_id {
            self.settings.install_id = id.id;
            self.settings.install_secret = id.secret;
            self.store_settings();
        }
    }

    /// Save new answers and pass them to telemetry.
    pub(crate) fn set_consent(&mut self, consent: Consent) {
        self.settings.share_play = consent.share;
        self.settings.share_terms = crate::settings::SHARE_TERMS;
        self.settings.send_crashes = consent.crashes;
        self.telemetry.set_consent(consent);
        self.store_settings();
    }

    /// The consent card, over the title scene. Its two questions must both
    /// be answered before Continue works. A player who answered them under
    /// older wording is asked only the one that changed.
    pub(crate) fn consent_card(&mut self, ctx: &egui::Context) {
        if self.privacy.overlay_open() {
            return;
        }
        let mut pick: Option<usize> = None;
        let again = self.asking_again();
        if again {
            self.privacy.draft.crashes = self.settings.send_crashes;
        }
        let rows: &[&[usize]] = if again { &ROWS_AGAIN } else { &ROWS };
        let answered = self.privacy.draft.answered();
        let k = keys::bindings(ctx);
        ctx.input(|i| {
            let left = i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::A);
            let right = i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::D);
            let down = k.pressed(i, Action::Down);
            let up = k.pressed(i, Action::Up);
            let f = &mut self.privacy.focus;
            match *f {
                None if left || right || up || down => *f = Some(0),
                None => {}
                Some(slot) => {
                    let row = row_of(rows, slot);
                    if left || right {
                        let r = rows[row];
                        let n = r.iter().position(|s| *s == slot).unwrap_or(0);
                        *f = Some(r[(n + 1) % r.len()]);
                    } else if down || up {
                        let to = if down {
                            (row + 1) % rows.len()
                        } else {
                            (row + rows.len() - 1) % rows.len()
                        };
                        let col = rows[row].iter().position(|s| *s == slot).unwrap_or(0);
                        *f = Some(rows[to][col.min(rows[to].len() - 1)]);
                    } else if k.pressed(i, Action::Confirm) {
                        pick = Some(slot);
                    }
                }
            }
        });

        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(22);
        let modal = egui::Modal::new(egui::Id::unique("consent-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(CARD_W);
                ui.vertical_centered(|ui| {
                    plaque(ui, lang::t("privacy.title"));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if again {
                            lang::t("privacy.again")
                        } else {
                            lang::t("privacy.about")
                        })
                        .ty(Type::Body)
                        .color(palette().parchment),
                    );
                });
                ui.add_space(14.0);
                let draft = self.privacy.draft.clone();
                let focus = self.privacy.focus;
                pick = pick.or(question(
                    ui,
                    lang::t("privacy.play.ask"),
                    lang::t("privacy.play.about"),
                    [lang::t("privacy.play.yes"), lang::t("privacy.play.no")],
                    draft.share,
                    focus,
                    0,
                ));
                if !again {
                    ui.add_space(12.0);
                    pick = pick.or(question(
                        ui,
                        lang::t("privacy.crashes.ask"),
                        lang::t("privacy.crashes.about"),
                        [
                            lang::t("privacy.crashes.yes"),
                            lang::t("privacy.crashes.no"),
                        ],
                        draft.crashes,
                        focus,
                        2,
                    ));
                }
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    let link = link_button(ui, lang::t("privacy.what"), focus == Some(4));
                    if link.clicked() {
                        pick = Some(4);
                    }
                    ui.add_space(12.0);
                    let go = button(
                        ui,
                        lang::t("privacy.go_on"),
                        vec2(220.0, 42.0),
                        false,
                        focus == Some(5),
                        answered,
                    );
                    if go.clicked() {
                        pick = Some(5);
                    }
                    ui.add_space(8.0);
                    let hint = if again {
                        lang::t("privacy.change_this")
                    } else if answered {
                        lang::t("privacy.change_these")
                    } else {
                        lang::t("privacy.answer_both")
                    };
                    ui.label(RichText::new(hint).ty(Type::Caption).color(palette().muted));
                });
            });
        px.bevel_on(ctx, &modal.response);

        match pick {
            Some(0) => self.privacy.draft.share = Some(true),
            Some(1) => self.privacy.draft.share = Some(false),
            Some(2) => self.privacy.draft.crashes = Some(true),
            Some(3) => self.privacy.draft.crashes = Some(false),
            Some(4) => self.privacy.page = true,
            Some(5) if answered => {
                let consent = self.privacy.draft.clone();
                self.privacy.force_card = false;
                self.set_consent(consent);
            }
            _ => {}
        }
    }

    /// The privacy page and "What's sent", over whatever else is showing.
    /// Escape closes them (taken at the start of the frame, see `ui`).
    pub(crate) fn privacy_overlays(&mut self, ctx: &egui::Context, escape: bool) {
        if self.privacy.page {
            if escape || self.privacy_page(ctx) {
                self.privacy.page = false;
                self.privacy.page_no = 0;
            }
        } else if self.privacy.sent && (escape || self.whats_sent(ctx)) {
            self.privacy.sent = false;
        }
    }

    /// `docs/PRIVACY.md`, as built into this binary, a page at a time so
    /// it never scrolls (#173). Returns true on Back.
    fn privacy_page(&mut self, ctx: &egui::Context) -> bool {
        let mut back = false;
        let on_card = self.consent_due();
        let again = self.asking_again();
        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let max_h = ctx.content_rect().height() - 120.0;
        let (prev_key, next_key) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp),
                i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::PageDown),
            )
        });
        let modal = egui::Modal::new(egui::Id::unique("privacy-page"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(PAGE_W);
                ui.vertical_centered(|ui| plaque(ui, lang::t("privacy.page_title")));
                ui.add_space(4.0);
                let reserve = if on_card { 210.0 } else { 80.0 };
                // A page is never taller than PAGE_H, so the page breaks
                // don't move as the modal settles on its size.
                let room = (max_h - reserve).clamp(160.0, PAGE_H);
                let (blocks, chunks, heights) = pieces_that_fit(room - 8.0, |rows, loose| {
                    let blocks = split_tables(parse(telemetry::PRIVACY_MD), rows);
                    let chunks = chunks(&blocks, loose);
                    let heights: Vec<f32> = chunks
                        .iter()
                        .enumerate()
                        .map(|(n, c)| {
                            measure(ui, (rows, loose, n), PAGE_W - 16.0, &blocks[c.clone()])
                        })
                        .collect();
                    (blocks, chunks, heights)
                });
                let pages = paginate(&heights, room - 8.0);
                let last = pages.len().saturating_sub(1);
                let p = &mut self.privacy.page_no;
                if prev_key {
                    *p = p.saturating_sub(1);
                }
                if next_key {
                    *p = (*p + 1).min(last);
                }
                *p = (*p).min(last);
                let page_no = *p;
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(lang::fill(
                            "common.page",
                            &[("n", &(page_no + 1)), ("of", &pages.len())],
                        ))
                        .ty(Type::Caption)
                        .color(palette().muted),
                    );
                });
                ui.add_space(6.0);
                let shown = pages.get(page_no).cloned().unwrap_or(0..0);
                let out = egui::ScrollArea::vertical().max_height(room).show_fit(
                    ui,
                    "privacy-card",
                    |ui| {
                        ui.set_width(PAGE_W - 16.0);
                        // Together, so a table split into pieces reads as
                        // one table on the page.
                        if let (Some(first), Some(last)) =
                            (chunks[shown.clone()].first(), chunks[shown].last())
                        {
                            markdown_blocks(ui, &blocks[first.start..last.end]);
                        }
                    },
                );
                // Every page must fit, not just the one showing.
                let shown_short = out.content_size.y - out.inner_rect.height();
                let worst = pages
                    .iter()
                    .map(|pg| heights[pg.clone()].iter().sum::<f32>() - room)
                    .fold(shown_short, f32::max);
                crate::fit::note("privacy-card", worst);
                ui.add_space(10.0);
                if on_card {
                    // Answer here too, without going back to the card.
                    let d = self.privacy.draft.clone();
                    let a = mini_question(
                        ui,
                        lang::t("privacy.play.ask"),
                        [lang::t("privacy.play.yes"), lang::t("privacy.play.no")],
                        d.share,
                    );
                    let b = if again {
                        None
                    } else {
                        mini_question(
                            ui,
                            lang::t("privacy.crashes.ask"),
                            [
                                lang::t("privacy.crashes.yes"),
                                lang::t("privacy.crashes.no"),
                            ],
                            d.crashes,
                        )
                    };
                    if let Some(v) = a {
                        self.privacy.draft.share = Some(v);
                    }
                    if let Some(v) = b {
                        self.privacy.draft.crashes = Some(v);
                    }
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    let w = (PAGE_W - 3.0 * ui.spacing().item_spacing.x) / 4.0;
                    let size = vec2(w, 40.0);
                    if button(
                        ui,
                        lang::t("common.previous"),
                        size,
                        false,
                        false,
                        page_no > 0,
                    )
                    .clicked()
                    {
                        self.privacy.page_no = page_no.saturating_sub(1);
                    }
                    if button(ui, lang::t("privacy.online"), size, false, false, true).clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(telemetry::PRIVACY_URL));
                    }
                    if button(ui, lang::t("common.back"), size, false, false, true).clicked() {
                        back = true;
                    }
                    if button(
                        ui,
                        lang::t("common.next"),
                        size,
                        false,
                        false,
                        page_no < last,
                    )
                    .clicked()
                    {
                        self.privacy.page_no = (page_no + 1).min(last);
                    }
                });
            });
        px.bevel_on(ctx, &modal.response);
        back
    }

    /// Everything waiting to be sent, exactly as it will go. True on Back.
    fn whats_sent(&mut self, ctx: &egui::Context) -> bool {
        let mut back = false;
        let text = self.telemetry.pending();
        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let max_h = ctx.content_rect().height() - 200.0;
        let modal = egui::Modal::new(egui::Id::unique("whats-sent"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(PAGE_W);
                ui.vertical_centered(|ui| plaque(ui, lang::t("privacy.sent_title")));
                ui.add_space(8.0);
                let note = if self.telemetry.available() {
                    lang::t("privacy.waiting")
                } else {
                    lang::t("privacy.never_sends")
                };
                ui.label(RichText::new(note).ty(Type::Small).color(palette().muted));
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(max_h.max(160.0))
                    .show_fit(ui, "privacy-page", |ui| {
                        ui.set_width(PAGE_W - 16.0);
                        ui.label(
                            RichText::new(text)
                                .font(crate::style::code_font())
                                .color(palette().parchment),
                        );
                    });
                ui.add_space(10.0);
                if crate::style::back_button(ui, false).clicked() {
                    back = true;
                }
            });
        px.bevel_on(ctx, &modal.response);
        back
    }
}

/// Take Escape for an open privacy page or view, before anything else
/// sees it.
pub(crate) fn take_escape(ctx: &egui::Context, open: bool) -> bool {
    open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// One question on the card: a heading, a sentence and two equal buttons.
/// Returns the focus slot clicked, if any.
fn question(
    ui: &mut egui::Ui,
    heading: &str,
    sentence: &str,
    labels: [&str; 2],
    answer: Option<bool>,
    focus: Option<usize>,
    first: usize,
) -> Option<usize> {
    let mut out = None;
    ui.label(RichText::new(heading).ty(Type::Label).color(palette().gold));
    ui.label(
        RichText::new(sentence)
            .ty(Type::Small)
            .color(palette().parchment),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let w = (CARD_W - 12.0) / 2.0;
        for (n, label) in labels.into_iter().enumerate() {
            let chosen = answer == Some(n == 0);
            let focused = focus == Some(first + n);
            if button(ui, label, vec2(w, 42.0), chosen, focused, true).clicked() {
                out = Some(first + n);
            }
        }
    });
    out
}

/// A one-line version for the bottom of the privacy page.
fn mini_question(
    ui: &mut egui::Ui,
    heading: &str,
    labels: [&str; 2],
    answer: Option<bool>,
) -> Option<bool> {
    let mut out = None;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(240.0, 36.0), Sense::hover());
        ui.painter().text(
            r.left_center(),
            Align2::LEFT_CENTER,
            heading,
            Type::Label.font(),
            palette().gold,
        );
        let w = (PAGE_W - 240.0 - 24.0) / 2.0;
        for (n, label) in labels.into_iter().enumerate() {
            let chosen = answer == Some(n == 0);
            if button(ui, label, vec2(w, 36.0), chosen, false, true).clicked() {
                out = Some(n == 0);
            }
        }
    });
    out
}

/// A pixel button. `chosen` marks a picked answer (a tick and gold); both
/// answers look alike until then.
pub(super) fn button(
    ui: &mut egui::Ui,
    text: &str,
    size: egui::Vec2,
    chosen: bool,
    focused: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, chosen, text));
    let on = enabled && (focused || resp.hovered());
    use crate::style::{Menu, menu_look, menu_painter};
    let state = match (enabled, chosen, on) {
        (false, _, _) => Menu::Disabled,
        (true, true, _) => Menu::Chosen,
        (true, false, true) => Menu::Lit,
        (true, false, false) => Menu::Rest,
    };
    let (look, p) = (menu_look(state), &menu_painter(ui, state));
    let (fill, border, ink) = (look.fill, look.border, look.ink);
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        crate::style::drop_shadow(),
    );
    p.rect_filled(rect, 0.0, fill);
    let width = if focused && enabled { 3.0 } else { 2.0 };
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(width, border),
        egui::StrokeKind::Inside,
    );
    if chosen {
        icons::paint_with_text(
            p,
            rect.center(),
            Align2::CENTER_CENTER,
            (Icon::Tick, ink),
            true,
            text.to_string(),
            Type::Label.font(),
            ink,
        );
    } else {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            Type::Label.font(),
            ink,
        );
    }
    resp
}

/// Underlined gold text that behaves like a button.
fn link_button(ui: &mut egui::Ui, text: &str, focused: bool) -> egui::Response {
    let font = Type::Body.font();
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), font, palette().gold);
    let size = galley.size() + vec2(16.0, 10.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let on = focused || resp.hovered();
    let p = ui.painter();
    if on {
        p.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, palette().gold),
            egui::StrokeKind::Inside,
        );
    }
    let pos = rect.center() - galley.size() / 2.0;
    let under = pos.y + galley.size().y;
    p.galley(pos, galley.clone(), palette().gold);
    p.line_segment(
        [
            egui::pos2(pos.x, under),
            egui::pos2(pos.x + galley.size().x, under),
        ],
        egui::Stroke::new(1.0, palette().gold),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A piece of the privacy page.
#[derive(Debug, PartialEq)]
pub(crate) enum Block {
    Heading(u8, String),
    Para(String),
    Bullet(String),
    /// Rows of cells; the first is the header.
    Table(Vec<Vec<String>>),
}

/// Just enough Markdown for `docs/PRIVACY.md`: headings, paragraphs,
/// bullets and tables. Emphasis and code marks are dropped.
pub(crate) fn parse(md: &str) -> Vec<Block> {
    let clean = |s: &str| s.replace("**", "").replace('`', "").trim().to_string();
    let mut out: Vec<Block> = Vec::new();
    let mut para = String::new();
    let mut table: Vec<Vec<String>> = Vec::new();
    let flush = |out: &mut Vec<Block>, para: &mut String, table: &mut Vec<Vec<String>>| {
        if !para.is_empty() {
            out.push(Block::Para(clean(para)));
            para.clear();
        }
        if !table.is_empty() {
            out.push(Block::Table(std::mem::take(table)));
        }
    };
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with('|') {
            if !para.is_empty() {
                out.push(Block::Para(clean(&para)));
                para.clear();
            }
            let cells: Vec<String> = t.trim_matches('|').split('|').map(&clean).collect();
            if !cells
                .iter()
                .all(|c| c.chars().all(|ch| ch == '-' || ch == ':'))
            {
                table.push(cells);
            }
            continue;
        }
        if t.is_empty() {
            flush(&mut out, &mut para, &mut table);
        } else if let Some(h) = t.strip_prefix('#') {
            flush(&mut out, &mut para, &mut table);
            let level = 1 + h.chars().take_while(|c| *c == '#').count() as u8;
            out.push(Block::Heading(level, clean(h.trim_start_matches('#'))));
        } else if let Some(b) = t.strip_prefix("- ") {
            flush(&mut out, &mut para, &mut table);
            out.push(Block::Bullet(clean(b)));
        } else if matches!(out.last(), Some(Block::Bullet(_)))
            && para.is_empty()
            && line.starts_with("  ")
        {
            // A bullet's continuation line.
            if let Some(Block::Bullet(b)) = out.last_mut() {
                b.push(' ');
                b.push_str(&clean(t));
            }
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(t);
        }
    }
    flush(&mut out, &mut para, &mut table);
    out
}

/// The privacy text in pieces that stay together on a page: a heading
/// with what follows it, or an event's sentence with its table. Each is a
/// range of `blocks`. `loose` also breaks a section between its bullets and
/// before its tables and later paragraphs, for text too large to keep it whole.
pub(crate) fn chunks(blocks: &[Block], loose: bool) -> Vec<std::ops::Range<usize>> {
    let mut starts = vec![0];
    for i in 1..blocks.len() {
        let after_heading = matches!(blocks[i - 1], Block::Heading(..));
        let new = match &blocks[i] {
            Block::Heading(..) => !after_heading,
            // The rest of a long table, split by `split_tables`.
            Block::Table(_) => {
                matches!(blocks[i - 1], Block::Table(_)) || (loose && !after_heading)
            }
            Block::Para(_) => {
                !after_heading && (loose || matches!(blocks.get(i + 1), Some(Block::Table(_))))
            }
            Block::Bullet(_) => loose && matches!(blocks[i - 1], Block::Bullet(_)),
        };
        if new {
            starts.push(i);
        }
    }
    let mut out: Vec<_> = starts.windows(2).map(|w| w[0]..w[1]).collect();
    if let Some(&s) = starts.last()
        && s < blocks.len()
    {
        out.push(s..blocks.len());
    }
    out
}

/// Split tables longer than `rows` rows into pieces, each with the header
/// row again, so a page break can fall inside a long table.
pub(crate) fn split_tables(blocks: Vec<Block>, rows: usize) -> Vec<Block> {
    let mut out = Vec::new();
    for b in blocks {
        match b {
            Block::Table(t) if t.len() > rows + 1 => {
                let (head, body) = t.split_first().expect("a table has a header");
                for part in body.chunks(rows.max(1)) {
                    let mut piece = vec![head.clone()];
                    piece.extend(part.iter().cloned());
                    out.push(Block::Table(piece));
                }
            }
            b => out.push(b),
        }
    }
    out
}

/// The privacy text's blocks, its pieces and how tall each piece is.
type Pieces = (Vec<Block>, Vec<std::ops::Range<usize>>, Vec<f32>);

/// Break the text so every piece is within `room`: whole sections and
/// `TABLE_ROWS` rows of a table together if they fit. If the text is too
/// large for that, sections may break between bullets, paragraphs and tables, with
/// as many table rows together as fit. `lay_out` takes the rows and whether
/// sections may break.
fn pieces_that_fit(room: f32, mut lay_out: impl FnMut(usize, bool) -> Pieces) -> Pieces {
    let mut pieces = lay_out(TABLE_ROWS, false);
    for rows in (1..=TABLE_ROWS).rev() {
        if pieces.2.iter().all(|h| *h <= room) {
            break;
        }
        pieces = lay_out(rows, true);
    }
    pieces
}

/// Pack pieces of the given heights into pages of `room`, in order. Each
/// page is a range of pieces; a piece taller than `room` gets a page alone.
pub(crate) fn paginate(heights: &[f32], room: f32) -> Vec<std::ops::Range<usize>> {
    let mut pages = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, h) in heights.iter().enumerate() {
        if i > start && used + h > room {
            pages.push(start..i);
            start = i;
            used = 0.0;
        }
        used += h;
    }
    if start < heights.len() || pages.is_empty() {
        pages.push(start..heights.len());
    }
    pages
}

/// How tall these blocks are at this width, laid out where nobody sees.
fn measure(ui: &mut egui::Ui, n: (usize, bool, usize), width: f32, blocks: &[Block]) -> f32 {
    let rect = egui::Rect::from_min_size(ui.cursor().min, vec2(width, f32::INFINITY));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("privacy-measure", n))
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::LEFT))
            .sizing_pass()
            .invisible(),
    );
    child.set_width(width);
    markdown_blocks(&mut child, blocks);
    child.min_rect().height() + child.spacing().item_spacing.y
}

/// Draw some of the page. Pieces of one split table that land together are
/// joined up again, with a single header row.
fn markdown_blocks(ui: &mut egui::Ui, blocks: &[Block]) {
    for (n, block) in blocks.iter().enumerate() {
        match block {
            // The window's plaque already says it.
            Block::Heading(1, _) => {}
            Block::Heading(_, h) => {
                ui.add_space(8.0);
                ui.label(RichText::new(h).ty(Type::Label).color(palette().gold));
                ui.add_space(2.0);
            }
            Block::Para(p) => {
                ui.label(RichText::new(p).ty(Type::Body).color(palette().parchment));
                ui.add_space(6.0);
            }
            Block::Bullet(b) => {
                bullet(
                    ui,
                    RichText::new("•").ty(Type::Body).color(palette().gold),
                    RichText::new(b).ty(Type::Body).color(palette().parchment),
                );
            }
            Block::Table(rows) => {
                let cols = rows.first().map(Vec::len).unwrap_or(1).max(1);
                let shares: &[f32] = match cols {
                    3 => &[0.14, 0.5, 0.36],
                    4 => &[0.2, 0.32, 0.2, 0.28],
                    _ => &[],
                };
                let gap = 10.0;
                let total = ui.available_width() - gap * cols as f32;
                let is_table = |b: Option<&Block>| matches!(b, Some(Block::Table(_)));
                let joined = n > 0 && is_table(blocks.get(n - 1));
                for (r, row) in rows.iter().enumerate().skip(joined as usize) {
                    let top = ui.cursor().top();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (c, cell) in row.iter().enumerate() {
                            let w = total * shares.get(c).copied().unwrap_or(1.0 / cols as f32);
                            let text = RichText::new(cell).ty(Type::Small);
                            let text = match (r, c) {
                                (0, _) => text.color(palette().gold),
                                (_, 0) => {
                                    text.color(palette().gold).font(crate::style::code_font())
                                }
                                _ => text.color(palette().parchment),
                            };
                            ui.allocate_ui_with_layout(
                                vec2(w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_width(w);
                                    ui.add(egui::Label::new(text).wrap());
                                },
                            );
                        }
                    });
                    let bottom = ui.cursor().top();
                    let line_y = bottom - 2.0;
                    let x = ui.max_rect().x_range();
                    if bottom > top {
                        ui.painter()
                            .hline(x, line_y, egui::Stroke::new(1.0, palette().menu_edge));
                    }
                    ui.add_space(2.0);
                }
                if !is_table(blocks.get(n + 1)) {
                    ui.add_space(8.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything a card draws for one frame, as (fill, edge) of its boxes.
    fn boxes(add: impl FnMut(&mut egui::Ui)) -> Vec<(egui::Color32, egui::Color32)> {
        let ctx = egui::Context::default();
        crate::style::setup_style(&ctx);
        let mut add = add;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        out.textures_delta.clear();
        let rects = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) => Some((r.fill, r.stroke.color)),
            _ => None,
        });
        rects.collect()
    }

    #[test]
    fn switched_off_buttons_match_the_title_screens_and_look_dimmer() {
        let size = vec2(200.0, 44.0);
        let ours = |enabled| {
            boxes(|ui| {
                button(ui, "Go", size, false, false, enabled);
            })
        };
        let title = |enabled| {
            boxes(|ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    super::super::title::menu_button(ui, "Go", 200.0, false, false, 0.0);
                });
            })
        };
        // The shadow, the fill and the edge.
        assert_eq!(ours(true).len(), 3);
        assert_eq!(ours(true), title(true));
        assert_eq!(ours(false), title(false));
        for (off, on) in ours(false).iter().zip(ours(true)) {
            assert!(off.0.a() < on.0.a() || off.1.a() < on.1.a());
        }
    }

    #[test]
    fn reads_the_privacy_pages_markdown() {
        let b = parse(
            "# Title\n\nSome **bold** text\nover two lines.\n\n- a `key`\n  more\n- b\n\n\
             | A | B |\n|---|---|\n| `x` | y |\n",
        );
        assert_eq!(
            b,
            vec![
                Block::Heading(1, "Title".into()),
                Block::Para("Some bold text over two lines.".into()),
                Block::Bullet("a key more".into()),
                Block::Bullet("b".into()),
                Block::Table(vec![
                    vec!["A".into(), "B".into()],
                    vec!["x".into(), "y".into()]
                ]),
            ]
        );
    }

    #[test]
    fn the_shipped_page_has_its_sections() {
        let blocks = parse(telemetry::PRIVACY_MD);
        let headings: Vec<&str> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading(_, h) => Some(h.as_str()),
                _ => None,
            })
            .collect();
        for h in [
            "Who collects it, and why",
            "What we never collect",
            "Your IDs",
            "Where it's kept, and for how long",
            "Your controls",
        ] {
            assert!(headings.contains(&h), "PRIVACY.md has no {h:?}");
        }
        assert!(blocks.iter().any(|b| matches!(b, Block::Table(_))));
    }

    #[test]
    fn pages_keep_headings_with_their_text_and_split_long_tables() {
        let t = |n: usize| Block::Table(vec![vec!["h".into()]; n + 1]);
        let blocks = split_tables(
            vec![
                Block::Heading(2, "a".into()),
                Block::Para("x".into()),
                Block::Para("intro".into()),
                t(7),
                Block::Heading(2, "b".into()),
                Block::Bullet("y".into()),
            ],
            5,
        );
        // The 7-row table became 5 + 2 rows, each with its header.
        assert_eq!(blocks.len(), 7);
        assert_eq!(blocks[3], t(5));
        assert_eq!(blocks[4], t(2));
        // Heading + para | intro + table | rest of table | heading + bullet.
        assert_eq!(chunks(&blocks, false), vec![0..2, 2..4, 4..5, 5..7]);
    }

    #[test]
    fn pages_pack_in_order_and_a_tall_piece_gets_its_own() {
        assert_eq!(
            paginate(&[100.0, 200.0, 150.0, 80.0], 300.0),
            vec![0..2, 2..4]
        );
        assert_eq!(paginate(&[400.0, 50.0], 300.0), vec![0..1, 1..2]);
        assert_eq!(paginate(&[], 300.0), vec![0..0]);
    }

    #[test]
    fn large_text_breaks_the_page_into_smaller_pieces() {
        // Pretend every row is `h` tall, plus a header row.
        let at = |h: f32| {
            let mut tried = Vec::new();
            pieces_that_fit(100.0, |rows, loose| {
                tried.push((rows, loose));
                (Vec::new(), Vec::new(), vec![h * (rows + 1) as f32])
            });
            tried
        };
        assert_eq!(at(20.0), vec![(4, false)]);
        assert_eq!(at(25.0), vec![(4, false), (4, true), (3, true)]);
        // Nothing fits: stop at one row rather than looping.
        assert_eq!(at(500.0).last(), Some(&(1, true)));
    }

    #[test]
    fn loose_pieces_break_between_bullets_but_keep_introductions() {
        let blocks = [
            Block::Heading(2, "a".into()),
            Block::Para("intro".into()),
            Block::Bullet("x".into()),
            Block::Bullet("y".into()),
            Block::Para("after".into()),
            Block::Table(vec![vec!["h".into()]; 2]),
        ];
        assert_eq!(chunks(&blocks, false), vec![0..4, 4..6]);
        assert_eq!(chunks(&blocks, true), vec![0..3, 3..4, 4..5, 5..6]);
    }

    #[test]
    fn every_piece_of_the_shipped_page_is_short() {
        let blocks = split_tables(parse(telemetry::PRIVACY_MD), TABLE_ROWS);
        let pieces = chunks(&blocks, false);
        assert_eq!(pieces.first().map(|r| r.start), Some(0));
        assert_eq!(pieces.last().map(|r| r.end), Some(blocks.len()));
        assert!(pieces.windows(2).all(|w| w[0].end == w[1].start));
        for r in pieces {
            let rows: usize = blocks[r]
                .iter()
                .map(|b| match b {
                    Block::Table(t) => t.len(),
                    _ => 1,
                })
                .sum();
            assert!(
                rows <= TABLE_ROWS + 4,
                "a piece of {rows} rows won't fit a page"
            );
        }
    }

    #[test]
    fn arrows_reach_every_slot() {
        for slot in 0..6 {
            assert!(ROWS[row_of(&ROWS, slot)].contains(&slot));
        }
    }
}
