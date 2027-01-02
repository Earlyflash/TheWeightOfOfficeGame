//! "Player packs" (#628), opened from the title menu: the dilemma packs in
//! the player's `packs` folder, each with a tick box, and the broken ones
//! with what is wrong. What is ticked joins the next new game.

use crate::LeaderApp;
use crate::keys::{self, Action};
use crate::lang;
use crate::style::{Menu, Type, TypeExt, menu_look, menu_painter, palette};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Key, RichText, Sense, pos2, vec2};
use sim::Pack;
use sim::packs::Broken;
use std::sync::Arc;

const WIDTH: f32 = 680.0;
/// Packs on a page: as many as fit in the largest text.
const PER_PAGE: usize = 3;
/// Around the words in a row, and the column its tick box has.
const PAD: f32 = 8.0;
const MARK: f32 = 44.0;
/// Lines under a pack's name. Hovering shows the rest of what is wrong.
const LINES: usize = 2;

/// Where the keys are, and the page of packs showing.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PacksState {
    /// A pack, then "Open the packs folder", then "Back".
    row: usize,
    page: usize,
}

/// One line of the list.
enum Entry<'a> {
    Fine(&'a Pack, bool),
    Broken(&'a Broken),
}

impl LeaderApp {
    /// The "Player packs" card. Returns whether it was closed.
    pub(super) fn packs_window(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut state) = self.title.packs else {
            return true;
        };
        let on = |p: &Pack| self.args.use_packs || self.settings.packs.contains(&p.info.id);
        let found = &self.packs;
        let fine = found.packs.iter().map(|p| Entry::Fine(p, on(p)));
        let entries: Vec<Entry> = fine.chain(found.broken.iter().map(Entry::Broken)).collect();
        let (open_row, back_row) = (entries.len(), entries.len() + 1);

        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let keys = keys::bindings(ctx);
        let before = state.row;
        let confirm = ctx.input(|i| {
            if keys.pressed(i, Action::Down) {
                state.row = (state.row + 1) % (back_row + 1);
            }
            if keys.pressed(i, Action::Up) {
                state.row = (state.row + back_row) % (back_row + 1);
            }
            keys.pressed(i, Action::Confirm)
        });
        if state.row != before && state.row < entries.len() {
            state.page = state.row / PER_PAGE;
        }
        let mut clicked = confirm.then_some(state.row);

        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("packs-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(WIDTH.min(ctx.content_rect().width() - 80.0));
                let gap = if crate::style::large_text() {
                    6.0
                } else {
                    12.0
                };
                let body = |ui: &mut egui::Ui, text: &str| {
                    let text = RichText::new(text).ty(Type::Body);
                    ui.label(text.color(palette().parchment));
                };
                ui.vertical_centered(|ui| plaque(ui, lang::t("packs.title")));
                ui.add_space(gap);
                body(ui, lang::t("packs.about"));
                ui.add_space(gap);
                if entries.is_empty() {
                    body(ui, lang::t("packs.none"));
                    ui.add_space(gap);
                }
                if let Some(n) = list(ui, &entries, &mut state) {
                    state.row = n;
                    clicked = Some(n);
                }
                let small = |ui: &mut egui::Ui, text: String| {
                    ui.label(RichText::new(text).ty(Type::Small).color(palette().muted));
                };
                small(ui, lang::t("packs.rules").into());
                ui.add_space(8.0);
                if wide_button(ui, lang::t("packs.open"), state.row == open_row).clicked() {
                    clicked = Some(open_row);
                }
                ui.add_space(8.0);
                close |= crate::style::back_button(ui, state.row == back_row).clicked();
                ui.add_space(6.0);
                use crate::pad::{Prompt, prompt};
                let hint = lang::fill(
                    "common.choose_hint",
                    &[
                        ("move", &prompt(ctx, Prompt::Move)),
                        ("confirm", &prompt(ctx, Prompt::Confirm)),
                        ("back", &prompt(ctx, Prompt::Back)),
                    ],
                );
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(hint).ty(Type::Caption).color(palette().muted));
                });
            });
        px.bevel_on(ctx, &modal.response);
        // No scroll area here, so tell the UI walk if it spills.
        let spill = modal.response.rect.height() - ctx.content_rect().height();
        crate::fit::note("player-packs", spill);

        let picked = clicked.and_then(|n| match entries.get(n) {
            Some(Entry::Fine(p, _)) => Some(p.info.id.clone()),
            _ => None,
        });
        self.title.packs = Some(state);
        if let Some(id) = picked {
            if !self.settings.packs.remove(&id) {
                self.settings.packs.insert(id);
            }
            self.store_settings();
        }
        if clicked == Some(open_row)
            && let Some(dir) = crate::packs::folder()
        {
            match std::fs::create_dir_all(&dir) {
                Ok(()) => crate::crash::open_folder(&dir),
                Err(e) => eprintln!("could not make {}: {e}", dir.display()),
            }
        }
        // Back from putting a pack in the folder: look again.
        if ctx.input(|i| (i.events.iter()).any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            self.look_for_packs();
        }
        close || clicked == Some(back_row) || modal.should_close()
    }
}

/// The packs on this page, and the page buttons if there are more. Returns
/// the one clicked.
fn list(ui: &mut egui::Ui, entries: &[Entry], state: &mut PacksState) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    let pages = entries.len().div_ceil(PER_PAGE);
    state.page = state.page.min(pages - 1);
    let width = ui.available_width();
    let words: Vec<_> = entries.iter().map(|e| e.words(ui, width)).collect();
    // Every row is as tall as the fullest one, on any page.
    let tall = |r: &Vec<Arc<egui::Galley>>| r.iter().map(|g| g.size().y).sum::<f32>();
    let height = words.iter().map(tall).fold(0.0, f32::max) + 2.0 * PAD;
    let mut clicked = None;
    let start = state.page * PER_PAGE;
    let shown = if pages > 1 { PER_PAGE } else { entries.len() };
    for n in start..start + shown {
        let (Some(entry), Some(galleys)) = (entries.get(n), words.get(n)) else {
            // Keep the buttons still on a short last page.
            ui.allocate_exact_size(vec2(width, height), Sense::hover());
            ui.add_space(6.0);
            continue;
        };
        if entry.row(ui, galleys, vec2(width, height), state.row == n) {
            clicked = Some(n);
        }
        ui.add_space(6.0);
    }
    if pages > 1 {
        ui.horizontal(|ui| {
            let w = crate::style::button_group_width(
                ui,
                &[lang::t("common.previous"), lang::t("common.next")],
            );
            let mut turn = |ui: &mut egui::Ui, label: &str, to: Option<usize>| {
                let button = crate::style::button(label).min_size(vec2(w, 0.0));
                if ui.add_enabled(to.is_some(), button).clicked() {
                    state.page = to.unwrap_or(state.page);
                    state.row = state.page * PER_PAGE;
                }
            };
            let page = start / PER_PAGE;
            turn(ui, lang::t("common.previous"), page.checked_sub(1));
            turn(
                ui,
                lang::t("common.next"),
                Some(page + 1).filter(|p| *p < pages),
            );
            let at = lang::fill("common.page", &[("n", &(page + 1)), ("of", &pages)]);
            ui.label(RichText::new(at).ty(Type::Small).color(palette().muted));
        });
    }
    ui.add_space(6.0);
    clicked
}

impl Entry<'_> {
    /// Its words, line by line: the name, then who made it or what is wrong.
    fn words(&self, ui: &egui::Ui, width: f32) -> Vec<Arc<egui::Galley>> {
        let pal = palette();
        let small = |s: String| RichText::new(s).ty(Type::Small).color(pal.parchment);
        let (name, under) = match self {
            Entry::Fine(p, _) => {
                let i = &p.info;
                let holds = [
                    count(
                        p.dilemmas.len(),
                        "packs.holds.dilemma",
                        "packs.holds.dilemmas",
                    ),
                    count(p.voices.len(), "packs.holds.voice", "packs.holds.voices"),
                ];
                let holds: Vec<String> = holds.into_iter().flatten().collect();
                let about = lang::fill(
                    "packs.by",
                    &[
                        ("author", &i.author),
                        ("version", &i.version),
                        ("holds", &holds.join(lang::t("common.and_between"))),
                    ],
                );
                (i.name.clone(), about)
            }
            Entry::Broken(b) => {
                let folder = b.folder.file_name().unwrap_or_default();
                let name = (b.name.clone()).unwrap_or_else(|| folder.to_string_lossy().into());
                (name, lang::fill("packs.broken", &[("why", &why(b))]))
            }
        };
        let name = RichText::new(name).ty(Type::Label);
        let room = width - MARK - PAD;
        [(name, 1), (small(under), LINES)]
            .into_iter()
            .map(|(text, lines)| {
                let text = egui::WidgetText::from(text);
                let mut job = Arc::unwrap_or_clone(text.into_layout_job(
                    ui.style(),
                    egui::FontSelection::Default,
                    egui::Align::Min,
                ));
                job.wrap.max_width = room;
                job.wrap.max_rows = lines;
                ui.painter().layout_job(job)
            })
            .collect()
    }

    /// Draw it. Returns whether it was clicked; a broken one can't be.
    fn row(
        &self,
        ui: &mut egui::Ui,
        words: &[Arc<egui::Galley>],
        size: egui::Vec2,
        lit: bool,
    ) -> bool {
        let sense = match self {
            Entry::Fine(..) => Sense::click(),
            Entry::Broken(_) => Sense::hover(),
        };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        let state = match self {
            _ if lit => Menu::Lit,
            Entry::Broken(_) => Menu::Disabled,
            _ if resp.hovered() => Menu::Hover,
            _ => Menu::Rest,
        };
        boxed(ui, rect, state);
        let ink = menu_look(state).ink;
        let (icon, color) = match self {
            Entry::Fine(_, true) => (Icon::BoxTicked, palette().good),
            Entry::Fine(_, false) => (Icon::Box, ink),
            Entry::Broken(_) => (Icon::Warn, palette().bad),
        };
        let ppp = ui.ctx().pixels_per_point();
        let px = icons::icon_px(20.0, ppp);
        let side = 8.0 * px;
        let mark = pos2(
            rect.left() + (MARK - side) / 2.0,
            rect.center().y - side / 2.0,
        );
        icons::paint_icon(ui.painter(), icon, color, mark, px, ppp);
        let tall: f32 = words.iter().map(|g| g.size().y).sum();
        let mut at = pos2(rect.left() + MARK, rect.center().y - tall / 2.0);
        for (n, g) in words.iter().enumerate() {
            let ink = if n == 0 { ink } else { palette().parchment };
            ui.painter().galley(at, Arc::clone(g), ink);
            at.y += g.size().y;
        }
        let clicked = resp.clicked();
        resp.widget_info(|| {
            let label: Vec<&str> = words.iter().map(|g| g.text()).collect();
            let (usable, on) = match self {
                Entry::Fine(_, on) => (true, *on),
                Entry::Broken(_) => (false, false),
            };
            egui::WidgetInfo::selected(egui::Role::CheckBox, usable, on, label.join(", "))
        });
        if let Entry::Broken(b) = self {
            resp.on_hover_text(why(b));
        }
        clicked
    }
}

/// What is wrong with a broken pack: each file and its problem.
fn why(b: &Broken) -> String {
    let each = b
        .issues
        .iter()
        .map(|i| format!("{}: {}.", i.location, i.message.trim_end_matches('.')));
    each.collect::<Vec<_>>().join(" ")
}

/// "3 dilemmas", or nothing for none. `one` and `many` are keys.
fn count(n: usize, one: &'static str, many: &'static str) -> Option<String> {
    match n {
        0 => None,
        1 => Some(lang::t(one).to_string()),
        _ => Some(lang::fill(many, &[("n", &n)])),
    }
}

/// A menu box with its hard shadow, as on the Careers card.
fn boxed(ui: &egui::Ui, rect: egui::Rect, state: Menu) {
    let look = menu_look(state);
    let p = menu_painter(ui, state);
    let shadow = rect.translate(vec2(4.0, 4.0));
    p.rect_filled(shadow, 0.0, crate::style::drop_shadow());
    p.rect_filled(rect, 0.0, look.fill);
    let edge = egui::Stroke::new(2.0, look.border);
    p.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
}

/// A full-width menu button the height of "Back" below it.
fn wide_button(ui: &mut egui::Ui, text: &str, focused: bool) -> egui::Response {
    let size = vec2(ui.available_width(), 40.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let state = match focused || resp.hovered() {
        true => Menu::Lit,
        false => Menu::Rest,
    };
    boxed(ui, rect, state);
    let ink = menu_look(state).ink;
    let (centre, font) = (Align2::CENTER_CENTER, Type::Label.font());
    ui.painter().text(rect.center(), centre, text, font, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}
