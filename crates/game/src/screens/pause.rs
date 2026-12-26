//! The pause menu: Escape during play opens it over a dimmed game.
//!
//! Resume, save, options (the same window as the title's, in `options`),
//! and the ways out (back to the title or to the desktop, each confirmed).
//! The game autosaves after every decision, so "Save game" is reassurance
//! rather than a necessity.

use crate::keys::{self, Action};
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::{Kind, Pixel, plaque};
use crate::{LeaderApp, Screen};
use eframe::egui::{self, Align2, Key, Modifiers, Sense, Vec2, pos2, vec2};

const WIDTH: f32 = 340.0;

/// Pause-menu state. Closed by default.
#[derive(Default)]
pub(crate) struct PauseState {
    pub(crate) open: bool,
    pub(crate) page: Page,
    focus: usize,
    /// What the last "Save game" press said, shown under the menu.
    note: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Page {
    #[default]
    Main,
    Options,
    /// Asking before leaving the game.
    Confirm(Leave),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Leave {
    Title,
    Desktop,
}

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Resume,
    Save,
    Options,
    ToTitle,
    Quit,
    Back,
    Confirm(Leave),
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::Resume => "Resume",
            Item::Save => "Save game",
            Item::Options => "Options",
            Item::ToTitle => "Return to title",
            Item::Quit => "Quit to desktop",
            Item::Back => "Back",
            Item::Confirm(Leave::Title) => "Yes, return to title",
            Item::Confirm(Leave::Desktop) => "Yes, quit",
        }
    }
}

fn items(page: Page) -> Vec<Item> {
    match page {
        Page::Main => vec![
            Item::Resume,
            Item::Save,
            Item::Options,
            Item::ToTitle,
            Item::Quit,
        ],
        Page::Options => vec![Item::Back],
        Page::Confirm(leave) => vec![Item::Confirm(leave), Item::Back],
    }
}

impl PauseState {
    pub(crate) fn open_at(&mut self, page: Page) {
        *self = PauseState {
            open: true,
            page,
            ..PauseState::default()
        };
    }

    fn go(&mut self, page: Page) {
        // Coming back to the main page, keep the cursor on what led away.
        self.focus = match (self.page, page) {
            (Page::Options, Page::Main) => 2,
            (Page::Confirm(Leave::Title), Page::Main) => 3,
            (Page::Confirm(Leave::Desktop), Page::Main) => 4,
            _ => 0,
        };
        self.page = page;
    }
}

impl LeaderApp {
    /// Escape handling and the menu itself. Call after the game screen so
    /// the menu draws on top.
    pub(crate) fn pause_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // While the Keys tab waits for a key, Escape cancels that instead.
        let waiting = self.options.listening.is_some();
        if !waiting && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if !self.pause.open {
                // The phone, in-tray and ministries windows are the inner
                // layer: close them first.
                if self.view.phone
                    || self.view.tray
                    || self.view.ministries
                    || self.view.bulletin
                    || self.view.handover
                {
                    self.view.phone = false;
                    self.view.tray = false;
                    self.view.ministries = false;
                    self.view.bulletin = false;
                    self.view.handover = false;
                } else {
                    self.pause.open_at(Page::Main);
                }
            } else if self.pause.page == Page::Main {
                self.pause.open = false;
            } else {
                self.pause.go(Page::Main);
            }
        }
        if !self.pause.open {
            return;
        }
        if self.pause.page == Page::Options {
            if self.options_window(&ctx) {
                self.pause.go(Page::Main);
            }
            return;
        }

        let list = items(self.pause.page);
        self.pause.focus = self.pause.focus.min(list.len() - 1);
        let mut chosen = None;
        let keys = keys::bindings(&ctx);
        ctx.input(|i| {
            if keys.pressed(i, Action::Down) {
                self.pause.focus = (self.pause.focus + 1) % list.len();
            }
            if keys.pressed(i, Action::Up) {
                self.pause.focus = (self.pause.focus + list.len() - 1) % list.len();
            }
            if keys.pressed(i, Action::Confirm) {
                chosen = Some(list[self.pause.focus]);
            }
        });

        let (title, blurb) = self.pause_heading();
        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let frame = px.frame();
        let modal = egui::Modal::new(egui::Id::unique("pause-menu"))
            .backdrop_color(crate::style::scrim())
            .frame(frame)
            .show(&ctx, |ui| {
                ui.set_width(WIDTH);
                ui.vertical_centered(|ui| {
                    plaque(ui, title);
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(blurb)
                            .ty(Type::Small)
                            .color(palette().muted),
                    );
                });
                ui.add_space(14.0);
                for (n, item) in list.iter().enumerate() {
                    let resp = menu_button(ui, item.label(), n == self.pause.focus);
                    if resp.hovered() {
                        self.pause.focus = n;
                    }
                    if resp.clicked() {
                        chosen = Some(*item);
                    }
                    ui.add_space(6.0);
                }
                if let Some(note) = &self.pause.note {
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(note)
                                .ty(Type::Small)
                                .color(palette().parchment),
                        );
                    });
                }
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new({
                            use crate::pad::{Prompt, prompt};
                            let c = ui.ctx();
                            format!(
                                "{} to go back · {} to choose",
                                prompt(c, Prompt::Back),
                                prompt(c, Prompt::Confirm)
                            )
                        })
                        .ty(Type::Caption)
                        .color(palette().muted),
                    );
                });
            });
        px.bevel_on(&ctx, &modal.response);

        if let Some(item) = chosen {
            self.pause_choose(&ctx, item);
        }
    }

    /// The menu's title and the line under it, for the current page.
    fn pause_heading(&self) -> (&'static str, String) {
        let game = self.game.as_ref();
        let over = game.is_none_or(|g| g.is_over());
        match self.pause.page {
            Page::Main => (
                "PAUSED",
                game.map(|g| {
                    format!(
                        "Term {}, {} {} · {} decisions taken",
                        g.term(),
                        g.content.world.game.turn_label,
                        g.turn_in_term(),
                        g.state.history.len()
                    )
                })
                .unwrap_or_default(),
            ),
            Page::Options => ("OPTIONS", String::new()),
            Page::Confirm(leave) => {
                let title = match leave {
                    Leave::Title => "RETURN TO TITLE?",
                    Leave::Desktop => "QUIT TO DESKTOP?",
                };
                let blurb = if over {
                    "This government's story is over."
                } else {
                    "Your game is saved. Continue it from the title screen."
                };
                (title, blurb.into())
            }
        }
    }

    fn pause_choose(&mut self, ctx: &egui::Context, item: Item) {
        match item {
            Item::Resume => self.pause.open = false,
            Item::Save => {
                let over = self.game.as_ref().is_none_or(|g| g.is_over());
                self.pause.note = Some(if over {
                    "The game is over; there is nothing to save.".into()
                } else if !self.saving_enabled() {
                    "Saving is off for automated runs.".into()
                } else {
                    self.autosave();
                    "Saved. It also saves after every decision.".into()
                });
            }
            Item::Options => {
                self.options = Default::default();
                self.pause.go(Page::Options);
            }
            Item::ToTitle => self.pause.go(Page::Confirm(Leave::Title)),
            Item::Quit => self.pause.go(Page::Confirm(Leave::Desktop)),
            Item::Back => self.pause.go(Page::Main),
            Item::Confirm(Leave::Title) => {
                self.autosave();
                self.pause = PauseState::default();
                self.view.phone = false;
                self.view.tray = false;
                self.view.ministries = false;
                self.view.bulletin = false;
                self.view.handover = false;
                self.screen = Screen::Title;
                self.refresh_careers();
                // Straight to the menu, not the "press any key" splash.
                self.title.menu_at = Some(ctx.input(|i| i.time) - 1.0);
                self.title.focus = 0;
            }
            Item::Confirm(Leave::Desktop) => {
                self.autosave();
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// A pixel-styled menu row, like the title menu's.
fn menu_button(ui: &mut egui::Ui, text: &str, focused: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let on = focused || resp.hovered();
    let p = ui.painter();
    use crate::style::{Menu, menu_look};
    let look = menu_look(if on { Menu::Lit } else { Menu::Rest });
    let (fill, border, ink) = (look.fill, look.border, look.ink);
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        crate::style::drop_shadow(),
    );
    p.rect_filled(rect, 0.0, fill);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, border),
        egui::StrokeKind::Inside,
    );
    if on {
        let m = pos2(rect.left() + 14.0, rect.center().y);
        p.rect_filled(
            egui::Rect::from_center_size(m, Vec2::splat(8.0)),
            0.0,
            palette().gold,
        );
    }
    p.text(
        pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        Type::Label.font(),
        ink,
    );
    resp
}
