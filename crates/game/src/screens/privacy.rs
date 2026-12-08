//! Telemetry consent (#254): the first-run card that asks the two
//! questions, the in-game privacy page (`docs/PRIVACY.md`, built in) and
//! the "What's sent" view of the pending queue. The rules are in
//! `docs/TELEMETRY.md`: an explicit choice, nothing pre-selected, both
//! answers equally prominent, and nothing queued until both are answered.

use crate::LeaderApp;
use crate::keys::{self, Action};
use crate::style::{Palette, Type, TypeExt, palette};
use crate::telemetry::{self, Consent};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Color32, Key, Modifiers, RichText, Sense, vec2};

const GOLD: Color32 = Palette::STANDARD.gold;
const PARCHMENT: Color32 = Palette::STANDARD.parchment;
const NIGHT: Color32 = Palette::STANDARD.night;
const PLUM: Color32 = Palette::STANDARD.plum;
const CARD_W: f32 = 600.0;
const PAGE_W: f32 = 720.0;

/// What the consent card, the privacy page and "What's sent" are doing.
#[derive(Default)]
pub(crate) struct PrivacyState {
    /// The answers picked on the card so far (saved on Continue).
    pub(crate) draft: Consent,
    /// The card's keyboard focus: none until an arrow is pressed.
    focus: Option<usize>,
    /// The privacy page is open.
    pub(crate) page: bool,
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

fn row_of(slot: usize) -> usize {
    ROWS.iter().position(|r| r.contains(&slot)).unwrap_or(0)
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
        self.settings.send_crashes = consent.crashes;
        self.telemetry.set_consent(consent);
        self.store_settings();
    }

    /// The consent card, over the title scene. Its two questions must both
    /// be answered before Continue works.
    pub(crate) fn consent_card(&mut self, ctx: &egui::Context) {
        if self.privacy.overlay_open() {
            return;
        }
        let mut pick: Option<usize> = None;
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
                    let row = row_of(slot);
                    if left || right {
                        let r = ROWS[row];
                        let n = r.iter().position(|s| *s == slot).unwrap_or(0);
                        *f = Some(r[(n + 1) % r.len()]);
                    } else if down || up {
                        let to = if down {
                            (row + 1) % ROWS.len()
                        } else {
                            (row + ROWS.len() - 1) % ROWS.len()
                        };
                        let col = ROWS[row].iter().position(|s| *s == slot).unwrap_or(0);
                        *f = Some(ROWS[to][col.min(ROWS[to].len() - 1)]);
                    } else if k.pressed(i, Action::Confirm) {
                        pick = Some(slot);
                    }
                }
            }
        });

        let px = Pixel::new(Kind::Panel).fill(NIGHT).margin(22);
        let modal = egui::Modal::new(egui::Id::unique("consent-card"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(CARD_W);
                ui.vertical_centered(|ui| {
                    plaque(ui, "BEFORE YOU START");
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "Help shape the game: share the choices you make and how your \
                             games end. No names, no tracking, and you can see exactly \
                             what's sent.",
                        )
                        .ty(Type::Body)
                        .color(PARCHMENT),
                    );
                });
                ui.add_space(14.0);
                let draft = self.privacy.draft.clone();
                let focus = self.privacy.focus;
                pick = pick.or(question(
                    ui,
                    "Share how I play?",
                    "The choices you make, how your games end and the settings you \
                     play with. Never your name or anything you type.",
                    ["Share", "Don't share"],
                    draft.share,
                    focus,
                    0,
                ));
                ui.add_space(12.0);
                pick = pick.or(question(
                    ui,
                    "Send crash reports?",
                    "If the game crashes, what went wrong and where, so it can be fixed.",
                    ["Send", "Don't send"],
                    draft.crashes,
                    focus,
                    2,
                ));
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    let link = link_button(ui, "Exactly what we collect", focus == Some(4));
                    if link.clicked() {
                        pick = Some(4);
                    }
                    ui.add_space(12.0);
                    let go = button(
                        ui,
                        "Continue",
                        vec2(220.0, 42.0),
                        false,
                        focus == Some(5),
                        answered,
                    );
                    if go.clicked() {
                        pick = Some(5);
                    }
                    ui.add_space(8.0);
                    let hint = if answered {
                        "You can change these any time in Options → Privacy."
                    } else {
                        "Answer both to continue. You can change them any time in \
                         Options → Privacy."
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
            }
        } else if self.privacy.sent && (escape || self.whats_sent(ctx)) {
            self.privacy.sent = false;
        }
    }

    /// `docs/PRIVACY.md`, as built into this binary. Returns true on Back.
    fn privacy_page(&mut self, ctx: &egui::Context) -> bool {
        let mut back = false;
        let on_card = self.consent_due();
        let px = Pixel::new(Kind::Panel).fill(NIGHT).margin(20);
        let max_h = ctx.content_rect().height() - 120.0;
        let modal = egui::Modal::new(egui::Id::unique("privacy-page"))
            .backdrop_color(Color32::from_black_alpha(170))
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(PAGE_W);
                ui.vertical_centered(|ui| plaque(ui, "WHAT WE COLLECT"));
                ui.add_space(10.0);
                let reserve = if on_card { 190.0 } else { 70.0 };
                egui::ScrollArea::vertical()
                    .max_height((max_h - reserve).max(160.0))
                    .show(ui, |ui| {
                        ui.set_width(PAGE_W - 16.0);
                        markdown(ui, telemetry::PRIVACY_MD);
                    });
                ui.add_space(10.0);
                if on_card {
                    // Answer here too, without going back to the card.
                    let d = self.privacy.draft.clone();
                    let a =
                        mini_question(ui, "Share how I play?", ["Share", "Don't share"], d.share);
                    let b =
                        mini_question(ui, "Send crash reports?", ["Send", "Don't send"], d.crashes);
                    if let Some(v) = a {
                        self.privacy.draft.share = Some(v);
                    }
                    if let Some(v) = b {
                        self.privacy.draft.crashes = Some(v);
                    }
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    let w = (PAGE_W - 12.0) / 2.0;
                    if button(ui, "Open online", vec2(w, 40.0), false, false, true).clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(telemetry::PRIVACY_URL));
                    }
                    if button(ui, "Back", vec2(w, 40.0), false, false, true).clicked() {
                        back = true;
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
        let px = Pixel::new(Kind::Panel).fill(NIGHT).margin(20);
        let max_h = ctx.content_rect().height() - 200.0;
        let modal = egui::Modal::new(egui::Id::unique("whats-sent"))
            .backdrop_color(Color32::from_black_alpha(170))
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(PAGE_W);
                ui.vertical_centered(|ui| plaque(ui, "WHAT'S SENT"));
                ui.add_space(8.0);
                let note = if self.telemetry.available() {
                    "Waiting to be sent from this copy of the game. Your install \
                     secret is added only as it is sent, and never shown."
                } else {
                    "This version never sends anything: only released versions do."
                };
                ui.label(RichText::new(note).ty(Type::Small).color(palette().muted));
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(max_h.max(160.0))
                    .show(ui, |ui| {
                        ui.set_width(PAGE_W - 16.0);
                        ui.label(
                            RichText::new(text)
                                .font(crate::style::code_font())
                                .color(PARCHMENT),
                        );
                    });
                ui.add_space(10.0);
                if button(ui, "Back", vec2(PAGE_W, 40.0), false, false, true).clicked() {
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
    ui.label(RichText::new(heading).ty(Type::Label).color(GOLD));
    ui.label(RichText::new(sentence).ty(Type::Small).color(PARCHMENT));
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
            GOLD,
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
fn button(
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
    let on = enabled && (focused || resp.hovered());
    let p = ui.painter();
    let (fill, border, ink) = match (enabled, chosen, on) {
        (false, _, _) => (PLUM, Color32::from_rgb(60, 40, 70), palette().muted),
        (true, true, _) => (Color32::from_rgb(70, 46, 30), GOLD, GOLD),
        (true, false, true) => (Color32::from_rgb(58, 34, 80), GOLD, GOLD),
        (true, false, false) => (PLUM, Color32::from_rgb(74, 34, 87), PARCHMENT),
    };
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        Color32::from_black_alpha(140),
    );
    p.rect_filled(rect, 0.0, fill);
    let width = if focused && enabled { 3.0 } else { 2.0 };
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(width, border),
        egui::StrokeKind::Inside,
    );
    let label = if chosen {
        format!("✔ {text}")
    } else {
        text.to_string()
    };
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        Type::Label.font(),
        ink,
    );
    resp
}

/// Underlined gold text that behaves like a button.
fn link_button(ui: &mut egui::Ui, text: &str, focused: bool) -> egui::Response {
    let font = Type::Body.font();
    let galley = ui.painter().layout_no_wrap(text.into(), font, GOLD);
    let size = galley.size() + vec2(16.0, 10.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let on = focused || resp.hovered();
    let p = ui.painter();
    if on {
        p.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, GOLD),
            egui::StrokeKind::Inside,
        );
    }
    let pos = rect.center() - galley.size() / 2.0;
    let under = pos.y + galley.size().y;
    p.galley(pos, galley.clone(), GOLD);
    p.line_segment(
        [
            egui::pos2(pos.x, under),
            egui::pos2(pos.x + galley.size().x, under),
        ],
        egui::Stroke::new(1.0, GOLD),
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

/// Draw the page.
fn markdown(ui: &mut egui::Ui, md: &str) {
    for (n, block) in parse(md).into_iter().enumerate() {
        match block {
            // The window's plaque already says it.
            Block::Heading(1, _) => {}
            Block::Heading(_, h) => {
                ui.add_space(8.0);
                ui.label(RichText::new(h).ty(Type::Label).color(GOLD));
                ui.add_space(2.0);
            }
            Block::Para(p) => {
                ui.label(RichText::new(p).ty(Type::Body).color(PARCHMENT));
                ui.add_space(6.0);
            }
            Block::Bullet(b) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("•").color(GOLD));
                    ui.label(RichText::new(b).ty(Type::Body).color(PARCHMENT));
                });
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
                for (r, row) in rows.iter().enumerate() {
                    let top = ui.cursor().top();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (c, cell) in row.iter().enumerate() {
                            let w = total * shares.get(c).copied().unwrap_or(1.0 / cols as f32);
                            let text = RichText::new(cell).ty(Type::Small);
                            let text = match (r, c) {
                                (0, _) => text.color(GOLD),
                                (_, 0) => text.color(GOLD).font(crate::style::code_font()),
                                _ => text.color(PARCHMENT),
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
                        ui.painter().hline(
                            x,
                            line_y,
                            egui::Stroke::new(1.0, Color32::from_rgb(60, 40, 76)),
                        );
                    }
                    ui.add_space(2.0);
                    let _ = n;
                }
                ui.add_space(8.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn arrows_reach_every_slot() {
        for slot in 0..6 {
            assert!(ROWS[row_of(slot)].contains(&slot));
        }
    }
}
