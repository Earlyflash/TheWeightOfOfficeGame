//! "Careers" (#357), opened from the title menu: the three save slots, to
//! resume, start or delete a career. When all three are taken, a new game
//! comes here first to ask which career makes room for it.

use super::title::menu_button;
use crate::LeaderApp;
use crate::keys::{self, Action};
use crate::lang;
use crate::save::{SLOTS, SaveSlot};
use crate::seeds::Pick;
use crate::style::{Menu, Type, TypeExt, menu_look, menu_painter, palette};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Key, RichText, Sense, pos2, vec2};
use std::sync::Arc;

const WIDTH: f32 = 680.0;
/// The "Delete" button beside a career, and the gap before it.
const DELETE: f32 = 116.0;
const GAP: f32 = 10.0;
/// Around the words in a row, and the column its number has.
const PAD: f32 = 12.0;
const NUMBER: f32 = 44.0;
/// Lines of why a career can't be continued: three such rows have to fit.
const WHY_LINES: usize = 3;

/// The new game waiting for a slot.
#[derive(Clone, Debug)]
pub(super) enum Next {
    /// "Take the oath".
    Office,
    /// From "Play a seed".
    Seed(Pick),
    /// Back to the country a finished career left (#573).
    Country(Box<super::Past>),
}

/// Where the keys are on the card, and what it is asking.
#[derive(Clone, Debug, Default)]
pub(crate) struct CareersState {
    /// A slot, or [`SLOTS`] for "Back".
    row: usize,
    /// On the row's "Delete" button rather than the career.
    delete: bool,
    /// "Are you sure?" about this row, and whether the keys are on yes.
    sure: Option<bool>,
    /// The new game to make room for, if that is why the card is open.
    next: Option<Next>,
}

/// What to do once the card has been shown.
pub(super) enum CareersChoice {
    Stay,
    Close,
    Continue(usize),
    Begin(usize, Next),
    Delete(usize),
}

impl CareersState {
    /// Every slot is taken: choose one for `next`.
    pub(super) fn make_room(next: Next) -> Self {
        CareersState {
            next: Some(next),
            ..Default::default()
        }
    }

    /// `--careers new|delete`.
    pub(crate) fn parse(page: &str) -> Option<Self> {
        match page {
            "new" => Some(Self::make_room(Next::Office)),
            "delete" => Some(CareersState {
                delete: true,
                sure: Some(false),
                ..Default::default()
            }),
            _ => None,
        }
    }
}

impl LeaderApp {
    /// The Careers card: the slots, or "are you sure?" about one of them.
    pub(super) fn careers_window(&mut self, ctx: &egui::Context, t: f32) -> CareersChoice {
        let Some(mut state) = self.title.careers.take() else {
            return CareersChoice::Close;
        };
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("careers-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(WIDTH.min(ctx.content_rect().width() - 80.0));
                match state.sure {
                    Some(yes) => self.sure_page(ui, &mut state, yes, escape, t),
                    None => self.slots_page(ui, &mut state, escape),
                }
            });
        px.bevel_on(ctx, &modal.response);
        // No scroll area here, so tell the UI walk if it spills.
        let spill = modal.response.rect.height() - ctx.content_rect().height();
        crate::fit::note("careers", spill);
        self.title.careers = Some(state);
        modal.inner
    }

    /// The three slots, with "Back" below.
    fn slots_page(
        &self,
        ui: &mut egui::Ui,
        state: &mut CareersState,
        escape: bool,
    ) -> CareersChoice {
        let slots = &self.careers.slots;
        let room = state.next.is_some();
        // While making room every career can be given up, and none deleted.
        let can_delete = |i: usize| !room && slots.get(i).is_some_and(|s| *s != SaveSlot::Empty);
        let opens = |i: usize| room || !matches!(slots.get(i), Some(SaveSlot::Unusable(_)));

        let keys = keys::bindings(ui.ctx());
        let mut confirm = false;
        ui.input(|i| {
            if keys.pressed(i, Action::Down) {
                state.row = (state.row + 1) % (SLOTS + 1);
            }
            if keys.pressed(i, Action::Up) {
                state.row = (state.row + SLOTS) % (SLOTS + 1);
            }
            if i.key_pressed(Key::ArrowRight) {
                state.delete = true;
            }
            if i.key_pressed(Key::ArrowLeft) {
                state.delete = false;
            }
            confirm = keys.pressed(i, Action::Confirm);
        });
        // A save that can't be resumed has only its "Delete" to land on.
        let on_delete = can_delete(state.row) && (state.delete || !opens(state.row));

        let (title, blurb) = if room {
            (lang::t("careers.choose"), lang::t("careers.choose_about"))
        } else {
            (lang::t("careers.title"), lang::t("careers.about"))
        };
        ui.vertical_centered(|ui| plaque(ui, title));
        ui.add_space(10.0);
        let blurb = RichText::new(blurb).ty(Type::Body);
        ui.label(blurb.color(palette().parchment));
        ui.add_space(12.0);

        let full = ui.available_width();
        let width = if room { full } else { full - DELETE - GAP };
        let words: Vec<_> = slots.iter().map(|s| row_text(ui, s, width)).collect();
        // Every row is as tall as the fullest one.
        let tall = |r: &Vec<Arc<egui::Galley>>| r.iter().map(|g| g.size().y).sum::<f32>();
        let height = words.iter().map(tall).fold(56.0, f32::max) + 2.0 * PAD;
        let (mut opened, mut deleted) = (None, None);
        for (i, galleys) in words.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                let lit = state.row == i;
                let sense = if opens(i) {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (rect, resp) = ui.allocate_exact_size(vec2(width, height), sense);
                resp.widget_info(|| {
                    let text: Vec<&str> = galleys.iter().map(|g| g.text()).collect();
                    let label = lang::fill(
                        "careers.slot",
                        &[("n", &(i + 1)), ("text", &text.join(", "))],
                    );
                    egui::WidgetInfo::selected(egui::Role::Button, opens(i), lit, label)
                });
                let look = match (lit && !on_delete, opens(i)) {
                    (_, false) => Menu::Disabled,
                    (true, _) => Menu::Lit,
                    _ if resp.hovered() => Menu::Hover,
                    _ => Menu::Rest,
                };
                let ink = boxed(ui, rect, look);
                // A slot that can't be opened fades like any switched-off
                // button, but the reason under its name stays readable.
                let faded = menu_painter(ui, look);
                let number = pos2(rect.left() + NUMBER / 2.0, rect.center().y);
                let (centre, font) = (Align2::CENTER_CENTER, Type::Label.font());
                faded.text(number, centre, (i + 1).to_string(), font.clone(), ink);
                let mut at = pos2(rect.left() + NUMBER, rect.center().y - tall(&galleys) / 2.0);
                for (n, g) in galleys.into_iter().enumerate() {
                    let (ink, p) = match n {
                        0 => (ink, &faded),
                        _ => (palette().parchment, ui.painter()),
                    };
                    let down = g.size().y;
                    p.galley(at, g, ink);
                    at.y += down;
                }
                if resp.clicked() {
                    (state.row, state.delete) = (i, false);
                    opened = Some(i);
                }
                if can_delete(i) {
                    let (rect, resp) = ui.allocate_exact_size(vec2(DELETE, height), Sense::click());
                    let on = (lit && on_delete) || resp.hovered();
                    let ink = boxed(ui, rect, if on { Menu::Lit } else { Menu::Rest });
                    ui.painter()
                        .text(rect.center(), centre, lang::t("careers.delete"), font, ink);
                    resp.widget_info(|| {
                        let label = lang::fill("careers.delete_slot", &[("n", &(i + 1))]);
                        egui::WidgetInfo::labeled(egui::Role::Button, true, label)
                    });
                    if resp.clicked() {
                        (state.row, state.delete) = (i, true);
                        deleted = Some(i);
                    }
                }
            });
            ui.add_space(6.0);
        }
        ui.add_space(8.0);
        let mut close = escape;
        close |= crate::style::back_button(ui, state.row == SLOTS).clicked();
        ui.add_space(6.0);
        use crate::pad::{Prompt, prompt};
        let c = ui.ctx();
        let aside = if room {
            ""
        } else {
            lang::t("careers.delete_hint")
        };
        let hint = lang::fill(
            "careers.hint",
            &[
                ("move", &prompt(c, Prompt::Move)),
                ("delete", &aside),
                ("confirm", &prompt(c, Prompt::Confirm)),
                ("back", &prompt(c, Prompt::Back)),
            ],
        );
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(hint).ty(Type::Caption).color(palette().muted));
        });

        if confirm {
            match state.row {
                SLOTS => close = true,
                row if on_delete => deleted = Some(row),
                row => opened = Some(row),
            }
        }
        if close {
            return CareersChoice::Close;
        }
        if deleted.is_some() {
            state.delete = true;
            state.sure = Some(false);
        } else if let Some(i) = opened {
            match (&slots[i], &state.next) {
                (SaveSlot::Empty, next) => {
                    return CareersChoice::Begin(i, next.clone().unwrap_or(Next::Office));
                }
                (_, Some(_)) => state.sure = Some(false),
                (_, None) => return CareersChoice::Continue(i),
            }
        }
        CareersChoice::Stay
    }

    /// "Are you sure?" before the picked career is lost.
    fn sure_page(
        &self,
        ui: &mut egui::Ui,
        state: &mut CareersState,
        mut yes: bool,
        escape: bool,
        t: f32,
    ) -> CareersChoice {
        let slot = state.row.min(SLOTS - 1);
        let keys = keys::bindings(ui.ctx());
        let mut confirm = false;
        ui.input(|i| {
            if keys.pressed(i, Action::Down) || keys.pressed(i, Action::Up) {
                yes = !yes;
            }
            confirm = keys.pressed(i, Action::Confirm);
        });
        let (title, act, lost) = match state.next {
            Some(_) => (
                lang::t("careers.replace.title"),
                lang::t("careers.replace.yes"),
                lang::t("careers.replace.lost"),
            ),
            None => (
                lang::t("careers.remove.title"),
                lang::t("careers.remove.yes"),
                lang::t("careers.remove.lost"),
            ),
        };
        ui.vertical_centered(|ui| plaque(ui, title));
        ui.add_space(12.0);
        let width = ui.available_width();
        for g in row_text(ui, &self.careers.slots[slot], width) {
            ui.label(g);
        }
        ui.add_space(12.0);
        let lost = RichText::new(lang::fill("careers.record_kept", &[("lost", &lost)]));
        ui.label(lost.ty(Type::Body).color(palette().parchment));
        ui.add_space(14.0);
        let keep = menu_button(ui, lang::t("careers.keep"), width, !yes, false, t).clicked();
        ui.add_space(4.0);
        let lose = menu_button(ui, act, width, yes, false, t).clicked();
        ui.add_space(8.0);

        state.sure = Some(yes);
        if keep || escape || (confirm && !yes) {
            state.sure = None;
        } else if lose || confirm {
            state.sure = None;
            return match state.next.clone() {
                Some(next) => CareersChoice::Begin(slot, next),
                None => CareersChoice::Delete(slot),
            };
        }
        CareersChoice::Stay
    }
}

/// A slot's words, line by line: who, then when and where they started.
fn row_text(ui: &egui::Ui, slot: &SaveSlot, width: f32) -> Vec<Arc<egui::Galley>> {
    let pal = palette();
    let small = |s: String| RichText::new(s).ty(Type::Small).color(pal.muted);
    let name = |s: &str| RichText::new(s).ty(Type::Label);
    let lines = match slot {
        SaveSlot::Empty => vec![
            name(lang::t("careers.empty")),
            small(lang::t("careers.empty_about").into()),
        ],
        SaveSlot::Ready(c) => vec![
            name(&c.name),
            small(c.lines[0].clone()),
            small(c.lines[1].clone()),
        ],
        SaveSlot::Unusable(why) => {
            vec![
                name(lang::t("careers.unusable")),
                small(lang::fill("careers.reason", &[("why", &why)])),
            ]
        }
    };
    let room = width - NUMBER - PAD;
    lines
        .into_iter()
        .map(|l| {
            let (font, align) = (egui::FontSelection::Default, egui::Align::Min);
            let text = egui::WidgetText::from(l).into_layout_job(ui.style(), font, align);
            let mut job = Arc::unwrap_or_clone(text);
            job.wrap.max_width = room;
            job.wrap.max_rows = WHY_LINES;
            ui.painter().layout_job(job)
        })
        .collect()
}

/// A menu box with its hard shadow; returns the ink for words on it.
fn boxed(ui: &egui::Ui, rect: egui::Rect, state: Menu) -> egui::Color32 {
    let look = menu_look(state);
    let p = menu_painter(ui, state);
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        crate::style::drop_shadow(),
    );
    p.rect_filled(rect, 0.0, look.fill);
    let edge = egui::Stroke::new(2.0, look.border);
    p.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
    look.ink
}
