//! The title screen: an animated splash ("Press any key") that gives way to
//! the main menu, both over the pixel-art parliament in `title_scene`.
//! "Take the oath" leads to "Choose your start", where the player picks a
//! starting scenario by how hard it is, and on to "Your leader" (`leader.rs`).

use super::Past;
use super::careers::{CareersChoice, CareersState, Next};
use super::seeds::SeedsChoice;
use super::title_scene;
use crate::LeaderApp;
use crate::crash;
use crate::keys::{self, Action};
use crate::lang;
use crate::profile::Record;
use crate::style::palette;
use crate::style::{Type, TypeExt, pixel_font, section_text};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Color32, FontId, Key, RichText, Sense, Vec2, pos2, vec2};
use sim::{Difficulty, ScenarioResult, UnlockAt};
use std::path::Path;
use std::time::Duration;

/// Seconds the splash takes to fade into the menu.
const FADE: f64 = 0.35;
/// The animation time used for `--screenshot`, so shots are byte-stable.
pub(super) const SHOT_TIME: f64 = 6.0;
/// Width of the title menu's rows, inside its panel.
const ROW_WIDTH: f32 = 288.0;
/// Gap between Credits and Quit, which share the last row.
const ROW_GAP: f32 = 12.0;
/// Where a menu button's label starts, leaving room for the cursor.
const LABEL_INSET: f32 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum MenuItem {
    Continue,
    NewGame,
    Careers,
    Seeds,
    Packs,
    HowToPlay,
    Record,
    Options,
    Credits,
    Quit,
}

impl MenuItem {
    /// The row's label. With a career to continue, starting another is plainly
    /// "New game", so nobody mistakes it for carrying on.
    fn label(self, can_continue: bool) -> &'static str {
        lang::t(match self {
            MenuItem::Continue => "title.menu.continue",
            MenuItem::NewGame if can_continue => "title.menu.new_game",
            MenuItem::NewGame => "title.menu.take_the_oath",
            MenuItem::Careers => "title.menu.careers",
            MenuItem::Seeds => "title.menu.seeds",
            MenuItem::Packs => "title.menu.packs",
            MenuItem::HowToPlay => "title.menu.how_to_play",
            MenuItem::Record => "title.menu.record",
            MenuItem::Options => "title.menu.options",
            MenuItem::Credits => "title.menu.credits",
            MenuItem::Quit => "title.menu.quit",
        })
    }
}

impl LeaderApp {
    pub(crate) fn title_screen(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.content.clone() else {
            return;
        };
        let shot = self.args.screenshot.is_some();
        // Reduced motion holds the scene still and drops the menu's fade.
        let calm = self.view.reduced_motion;
        let clock = ui.input(|i| i.time);
        let now = if shot { SHOT_TIME } else { clock };
        let scene_time = if shot || calm { SHOT_TIME } else { clock };
        if shot && !self.args.splash && self.title.menu_at.is_none() {
            self.title.menu_at = Some(f64::NEG_INFINITY);
        }
        if !shot && !calm {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        // Splash: any key, click or touch opens the menu.
        let pressed_any = ui.input(|i| {
            i.pointer.any_click()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if self.title.menu_at.is_none() && pressed_any {
            self.title.menu_at = Some(now);
        }
        let menu = self
            .title
            .menu_at
            .map(|at| {
                if calm {
                    1.0
                } else {
                    ((now - at) / FADE).clamp(0.0, 1.0) as f32
                }
            })
            .unwrap_or(0.0);
        // Ignore the key that opened the menu.
        let menu_live = self.title.menu_at.is_some_and(|at| at < now);

        let mut items = Vec::new();
        if self.careers.last_played().is_some() {
            items.push(MenuItem::Continue);
        }
        items.push(MenuItem::NewGame);
        if self.careers.any() {
            items.push(MenuItem::Careers);
        }
        items.extend([
            MenuItem::Seeds,
            MenuItem::Packs,
            MenuItem::HowToPlay,
            MenuItem::Record,
            MenuItem::Options,
            MenuItem::Credits,
            MenuItem::Quit,
        ]);
        self.title.focus = self.title.focus.min(items.len() - 1);

        if self.title.leader.open {
            self.leader_screen(ui, &c, scene_time, shot);
            return;
        }
        if self.title.inherit.open {
            self.inherit_screen(ui, &c, scene_time, shot);
            return;
        }
        if self.title.choosing {
            self.start_screen(ui, &c, scene_time, shot);
            return;
        }

        // First run: the telemetry consent card comes before the menu.
        if self.consent_due() {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let screen = ui.max_rect();
                    let painter = &ui.painter().clone();
                    title_scene::draw(
                        painter,
                        screen,
                        self.title_building(),
                        scene_time as f32,
                        Vec2::ZERO,
                    );
                    logo(
                        painter,
                        screen,
                        scene_time as f32,
                        &c.world.game.title,
                        &c.world.game.country,
                    );
                });
            self.consent_card(ui.ctx());
            return;
        }

        let mut chosen = None;
        let mut crashed = None;
        let menu_live = menu_live
            && !self.title.options
            && !self.title.how_to_play
            && !self.title.credits
            && self.title.record.is_none()
            && self.title.seeds.is_none()
            && self.title.packs.is_none()
            && self.title.careers.is_none();
        if menu_live {
            let keys = keys::bindings(ui.ctx());
            ui.input(|i| {
                if keys.pressed(i, Action::Down) {
                    self.title.focus = (self.title.focus + 1) % items.len();
                }
                if keys.pressed(i, Action::Up) {
                    self.title.focus = (self.title.focus + items.len() - 1) % items.len();
                }
                if keys.pressed(i, Action::Confirm) {
                    chosen = Some(items[self.title.focus]);
                }
            });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let screen = ui.max_rect();
                let t = scene_time as f32;
                let look = if shot || calm {
                    Vec2::ZERO
                } else {
                    ui.input(|i| i.pointer.hover_pos())
                        .map(|p| {
                            let d = (p - screen.center()) / (screen.size() * 0.5);
                            d.clamp(Vec2::splat(-1.0), Vec2::splat(1.0))
                        })
                        .unwrap_or(Vec2::ZERO)
                };
                let painter = &ui.painter().clone();
                title_scene::draw(painter, screen, self.title_building(), t, look);
                logo(
                    painter,
                    screen,
                    t,
                    &c.world.game.title,
                    &c.world.game.country,
                );

                // "Press any key", pulsing, fading out as the menu fades in.
                let pulse = 0.6 + 0.4 * (t * 3.0 + 1.6).sin();
                let a = (1.0 - menu) * pulse;
                if a > 0.01 {
                    let pos = pos2(screen.center().x, screen.top() + screen.height() * 0.9);
                    let font = Type::Heading.font();
                    shadowed(
                        painter,
                        pos,
                        lang::t("title.press_any_key"),
                        font,
                        fade(palette().gold, a),
                        a,
                    );
                }

                if menu > 0.0 {
                    ui.set_opacity(menu);
                    let slide = (1.0 - menu) * -24.0;
                    let width = ROW_WIDTH + 32.0;
                    let left = screen.left() + (screen.width() * 0.06).max(24.0) + slide;
                    // Higher when a long menu (a save, a crash note) needs
                    // the room, but never over the logo.
                    let tall = egui::Id::unique("title_menu_height");
                    let height = crate::memory::sitting(ui.ctx())
                        .get::<f32>(tall)
                        .unwrap_or(0.0);
                    let top = (screen.top() + screen.height() * 0.38)
                        .min(screen.bottom() - height - 16.0)
                        .max(screen.top() + screen.height() * 0.25);
                    let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                    let menu = ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                        Pixel::new(Kind::Panel)
                            .fill(crate::style::veil(palette().night, 215))
                            .margin(12)
                            .show(ui, |ui| {
                                ui.set_width(ROW_WIDTH);
                                let focus = &mut self.title.focus;
                                let mut row = |ui: &mut egui::Ui, n: usize, w: f32| {
                                    let item = items[n];
                                    let label = item.label(items[0] == MenuItem::Continue);
                                    let r = menu_button(ui, label, w, *focus == n, true, t);
                                    if r.hovered() {
                                        *focus = n;
                                    }
                                    if r.clicked() && menu_live {
                                        chosen = Some(item);
                                    }
                                };
                                let full = ui.available_width();
                                // Credits and Quit share the last row, so the
                                // menu fits a small window with careers saved.
                                let last = items.len() - 2;
                                // Every row there can be, in large text,
                                // needs the gaps between them too.
                                let gap = match crate::style::large_text() && last > 6 {
                                    true => 2.0,
                                    false => 4.0,
                                };
                                for (n, item) in items[..last].iter().enumerate() {
                                    row(ui, n, full);
                                    if let (MenuItem::Continue, Some(career)) =
                                        (item, self.careers.last_played())
                                    {
                                        ui.label(
                                            RichText::new(&career.summary)
                                                .ty(Type::Caption)
                                                .color(palette().muted),
                                        );
                                    }
                                    ui.add_space(gap);
                                }
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = ROW_GAP;
                                    row(ui, last, (full - ROW_GAP) / 2.0);
                                    row(ui, last + 1, (full - ROW_GAP) / 2.0);
                                });
                                ui.add_space(4.0);
                                if self.careers.trouble().is_some() {
                                    ui.add_space(8.0);
                                    let why = lang::t("title.save_trouble");
                                    ui.label(RichText::new(why).color(palette().bad));
                                }
                                if let Some(log) = self.crashed.clone() {
                                    ui.add_space(8.0);
                                    crashed = crash_note(ui, &log);
                                }
                            });
                    });
                    let menu = menu.response.rect;
                    crate::memory::sitting(ui.ctx()).set(tall, menu.height());
                    // No scroll area here, so tell the UI walk if it spills.
                    crate::fit::note("title menu", menu.bottom() - screen.bottom()); // lang-ok: for the UI walk
                }

                painter.text(
                    screen.right_bottom() + vec2(-12.0, -10.0),
                    Align2::RIGHT_BOTTOM,
                    lang::fill(
                        "title.footer",
                        &[("version", &crash::VERSION), ("count", &c.dilemmas.len())],
                    ),
                    Type::Caption.font(),
                    fade(palette().parchment, 0.55),
                );
            });

        if let Some(open) = crashed
            && let Some(log) = self.crashed.take()
        {
            let dir = log.parent().map(Path::to_path_buf).unwrap_or_default();
            if open {
                crash::open_folder(&dir);
            }
            crash::dismiss(&dir);
        }
        if self.title.options {
            let ctx = ui.ctx().clone();
            let escape = self.options.listening.is_none()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            if self.options_window(&ctx) || (escape && self.options.leave()) {
                self.title.options = false;
                self.title.focus = position(&items, MenuItem::Options);
            }
        }

        if self.title.credits && self.credits_window(ui.ctx()) {
            self.title.credits = false;
            self.title.focus = position(&items, MenuItem::Credits);
        }

        if self.title.record.is_some() && self.record_window(ui.ctx()) {
            self.title.record = None;
            self.title.focus = position(&items, MenuItem::Record);
        }

        if self.title.careers.is_some() {
            match self.careers_window(ui.ctx(), scene_time as f32) {
                CareersChoice::Stay => {}
                _ if shot => {}
                CareersChoice::Close => {
                    self.title.careers = None;
                    self.title.focus = position(&items, MenuItem::Careers);
                }
                CareersChoice::Continue(slot) => {
                    self.title.careers = None;
                    self.continue_game(slot);
                }
                CareersChoice::Begin(slot, next) => {
                    self.title.careers = None;
                    self.title.slot = Some(slot);
                    self.go_on(next);
                }
                CareersChoice::Delete(slot) => self.delete_career(slot),
            }
        }

        if self.title.seeds.is_some() {
            match self.seeds_window(ui.ctx(), scene_time as f32) {
                SeedsChoice::Stay => {}
                SeedsChoice::Close => {
                    self.title.seeds = None;
                    self.title.focus = position(&items, MenuItem::Seeds);
                }
                SeedsChoice::Play(_) if shot => {}
                SeedsChoice::Play(pick) => {
                    self.title.seeds = None;
                    self.begin(Next::Seed(pick));
                }
            }
        }

        if self.title.packs.is_some() && self.packs_window(ui.ctx()) {
            self.title.packs = None;
            self.title.focus = position(&items, MenuItem::Packs);
        }

        if self.title.how_to_play && self.how_to_play_window(ui.ctx()) {
            self.title.how_to_play = false;
        }

        match chosen {
            Some(MenuItem::Continue) => {
                if let Some(slot) = self.careers.latest {
                    self.continue_game(slot);
                }
            }
            Some(MenuItem::NewGame) => self.begin(Next::Office),
            Some(MenuItem::Careers) => {
                // A pack put back since may be all a career was missing.
                self.look_for_packs();
                self.title.careers = Some(Default::default());
            }
            Some(MenuItem::Packs) => {
                self.look_for_packs();
                self.title.packs = Some(Default::default());
            }
            Some(MenuItem::Seeds) => self.title.seeds = Some(Default::default()),
            Some(MenuItem::HowToPlay) => self.title.how_to_play = true,
            Some(MenuItem::Record) => self.title.record = Some(Default::default()),
            Some(MenuItem::Credits) => self.title.credits = true,
            Some(MenuItem::Options) => {
                self.options = Default::default();
                self.title.options = true;
            }
            Some(MenuItem::Quit) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
            None => {}
        }
    }
}

impl LeaderApp {
    /// Towards a new game: straight on while a save slot is free, or by way
    /// of the Careers card to choose which career makes room.
    pub(super) fn begin(&mut self, next: Next) {
        self.title.slot = None;
        if self.careers.first_empty().is_some() {
            self.go_on(next);
        } else {
            self.title.careers = Some(CareersState::make_room(next));
        }
    }

    /// The screens before a new game, once it has a slot to go in.
    fn go_on(&mut self, next: Next) {
        self.title.pick = None;
        self.title.inherit.past = None;
        match next {
            Next::Country(past) => self.open_inheritance(*past),
            Next::Seed(pick) => self.play_seed(pick),
            Next::Office => match &self.content {
                Some(c) if !c.scenarios.is_empty() => self.title.choosing = true,
                _ => self.open_leader(),
            },
        }
    }

    /// "Choose your start": the screen after "Take the oath". A list of the
    /// starting scenarios beside what the picked one asks of you. Up/down picks, Enter goes on,
    /// Escape goes back to the menu.
    fn start_screen(&mut self, ui: &mut egui::Ui, c: &sim::Content, now: f64, shot: bool) {
        // Easiest first; ties keep the content's order.
        let mut shown: Vec<usize> = (0..c.scenarios.len()).collect();
        shown.sort_by_key(|&i| c.scenarios[i].difficulty);
        // Last of all, the country the player's last career left (#573).
        let past = Past::last(c, &self.profile);
        let old = past.as_ref().map(|p| old_country(c, p));
        let mut at = match old {
            Some(_) if self.title.inherit.picked => shown.len(),
            _ => (shown.iter())
                .position(|&i| i == self.title.scenario)
                .unwrap_or(0),
        };
        let mut entries: Vec<Start> = shown.iter().map(|&i| self.start(c, i)).collect();
        entries.extend(old.as_ref().map(|sc| Start {
            sc,
            record: None,
            locked_by: None,
            rewards: Default::default(),
            old: true,
        }));
        let count = entries.len();
        let row = start_row_height(count);

        let (mut begin, mut back) = (false, false);
        let keys = keys::bindings(ui.ctx());
        ui.input(|i| {
            if keys.pressed(i, Action::Down) {
                at = (at + 1) % count;
            }
            if keys.pressed(i, Action::Up) {
                at = (at + count - 1) % count;
            }
            begin |= keys.pressed(i, Action::Confirm);
            back |= i.key_pressed(Key::Escape) || i.key_pressed(Key::Backspace);
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let screen = ui.max_rect();
                let t = now as f32;
                let painter = &ui.painter().clone();
                title_scene::draw(painter, screen, self.title_building(), t, Vec2::ZERO);
                painter.rect_filled(screen, 0.0, crate::style::shade(90));

                let width = 940.0_f32.min(screen.width() - 32.0);
                let left = screen.center().x - width / 2.0;
                // Large text needs every line of the height.
                let large = crate::style::large_text();
                let (over, gap) = if large { (0.0, 4.0) } else { (0.04, 12.0) };
                let top = screen.top() + (screen.height() * over).max(16.0);
                let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                    let card = panel_frame().show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        // Full-width and centred, like every other menu card (#414).
                        ui.vertical_centered(|ui| plaque(ui, lang::t("title.start.title")));
                        ui.label(
                            RichText::new(lang::t("title.start.how_hard"))
                                .color(palette().parchment),
                        );
                        ui.add_space(gap);
                        let full = ui.available_width();
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = START_GAP;
                            ui.vertical(|ui| {
                                ui.set_width(START_LIST);
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for (n, e) in entries.iter().enumerate() {
                                    let r = start_row(ui, e, row, at == n, t);
                                    if r.clicked() {
                                        at = n;
                                    }
                                    begin |= r.double_clicked();
                                }
                            });
                            start_detail(ui, c, &entries, at, full - START_LIST - START_GAP);
                        });
                        ui.add_space(gap);
                        ui.horizontal(|ui| {
                            // Side by side under the cards: no slide, so the
                            // pair keeps to the cards' edges (#461).
                            let w = (ui.available_width() - 12.0) / 2.0;
                            back |= menu_button(ui, lang::t("common.back"), w, false, false, t)
                                .clicked();
                            ui.add_space(4.0);
                            let open = entries.get(at).is_none_or(|e| e.locked_by.is_none());
                            let next = match entries.get(at) {
                                Some(e) if e.old => lang::t("title.start.next_inherit"),
                                _ => lang::t("title.start.next_leader"),
                            };
                            ui.add_enabled_ui(open, |ui| {
                                begin |= menu_button(ui, next, w, open, false, t).clicked();
                            });
                        });
                        ui.label(
                            RichText::new({
                                use crate::pad::{Prompt, prompt};
                                let c = ui.ctx();
                                lang::fill(
                                    "common.choose_hint",
                                    &[
                                        ("move", &prompt(c, Prompt::Move)),
                                        ("confirm", &prompt(c, Prompt::Confirm)),
                                        ("back", &prompt(c, Prompt::Back)),
                                    ],
                                )
                            })
                            .ty(Type::Caption)
                            .color(palette().muted),
                        );
                        let notice =
                            RichText::new(lang::t("title.start.subjects")).ty(Type::Caption);
                        ui.label(notice.color(palette().parchment));
                    });
                    // No scroll area here, so tell the UI walk if it spills.
                    let bottom = card.response.rect.bottom();
                    crate::fit::note("choose your start", bottom - screen.bottom()); // lang-ok: for the UI walk
                });
            });

        let open = entries.get(at).is_none_or(|e| e.locked_by.is_none());
        // The old country isn't a scenario: the one picked before it stays.
        let picked = shown.get(at).copied();
        self.title.scenario = picked.unwrap_or(self.title.scenario);
        self.title.inherit.picked = picked.is_none();
        if shot {
            return;
        }
        if back {
            self.title.choosing = false;
        } else if begin && open {
            self.title.choosing = false;
            match past.filter(|_| picked.is_none()) {
                Some(past) => self.open_inheritance(past),
                None => self.open_leader(),
            }
        }
    }

    /// Scenario `i` as "Choose your start" shows it to this player.
    fn start<'a>(&'a self, c: &'a sim::Content, i: usize) -> Start<'a> {
        let sc = &c.scenarios[i];
        let by = sc.unlocked_by.as_deref().filter(|_| !self.can_start(sc));
        Start {
            sc,
            record: self.profile.record(&sc.id),
            locked_by: by.map(|id| c.scenario_def(id).map_or(id, |s| &s.name)),
            rewards: [UnlockAt::Met, UnlockAt::Gold].map(|at| {
                let scenario = sc.id.clone();
                c.rewards(&sim::unlocks::Key { scenario, at })
            }),
            old: false,
        }
    }
}

/// The country a finished career left, worded like the starts it is listed
/// with.
fn old_country(c: &sim::Content, past: &Past) -> sim::Scenario {
    let years = c.world.inheritance.as_ref().map_or(0, |cfg| cfg.years);
    let years = super::inherit::count(years);
    let who = super::inherit::who_led(c, &past.left);
    sim::Scenario {
        name: super::old_country().into(),
        description: lang::fill(
            "title.start.old_country",
            &[
                ("years", &years),
                ("who", &who),
                ("remembered", &past.remembered(c)),
            ],
        ),
        ..Default::default()
    }
}

fn position(items: &[MenuItem], item: MenuItem) -> usize {
    items.iter().position(|i| *i == item).unwrap_or(0)
}

/// "The game crashed last time", under the menu, with a way to the log.
/// Returns `Some(true)` to open its folder, `Some(false)` to dismiss it.
fn crash_note(ui: &mut egui::Ui, log: &Path) -> Option<bool> {
    let name = log.file_name().map(|n| n.to_string_lossy().into_owned());
    ui.label(RichText::new(lang::t("title.crash.note")).color(palette().bad));
    ui.label(
        RichText::new(name.unwrap_or_default())
            .ty(Type::Caption)
            .color(palette().muted),
    );
    if crash::was_sent(log) {
        ui.label(
            RichText::new(lang::t("title.crash.sent"))
                .ty(Type::Caption)
                .color(palette().muted),
        );
    }
    let mut choice = None;
    ui.horizontal(|ui| {
        if ui
            .add(crate::style::button(lang::t("title.crash.open_folder")))
            .clicked()
        {
            choice = Some(true);
        }
        if ui
            .add(crate::style::button(lang::t("title.crash.dismiss")))
            .clicked()
        {
            choice = Some(false);
        }
    });
    choice
}

pub(super) fn panel_frame() -> Pixel {
    Pixel::new(Kind::Panel)
        .fill(crate::style::veil(palette().night, 230))
        .margin(16)
}

/// "Choose your start": the list's width, and the gap to the details.
const START_LIST: f32 = 400.0;
const START_GAP: f32 = 16.0;

/// A starting scenario and where this player stands with it.
struct Start<'a> {
    sc: &'a sim::Scenario,
    record: Option<&'a Record>,
    /// The name of the scenario to beat first, while this one is locked.
    locked_by: Option<&'a str>,
    /// What meeting its goal adds to later games, and what gold adds (#444).
    rewards: [Vec<sim::Reward>; 2],
    /// Not a scenario but the country your last career left (#573), which
    /// has no difficulty of its own.
    old: bool,
}

/// One line or paragraph of the details: the space above it, a mark to set
/// beside it, and the words.
struct Line {
    gap: f32,
    icon: Option<(Icon, Color32)>,
    text: RichText,
}

impl Start<'_> {
    /// The mark at the end of its row: a padlock, a medal or nothing yet.
    fn mark(&self) -> Option<(Icon, Color32)> {
        if self.locked_by.is_some() {
            return Some((Icon::Locked, palette().muted));
        }
        self.record
            .filter(|r| r.best > ScenarioResult::Failed)
            .map(|r| icons::medal(r.best))
    }

    /// "Unlocks: a new minister", or who it was once it's won.
    fn reward_lines(&self) -> impl Iterator<Item = Line> {
        let pal = palette();
        let best = self.record.map(|r| r.best);
        let kinds = [UnlockAt::Met, UnlockAt::Gold];
        (kinds.into_iter().zip(&self.rewards))
            .filter(|(_, rewards)| !rewards.is_empty())
            .map(move |(at, rewards)| {
                let won = best.is_some_and(|b| b >= at.result());
                let what = |r| {
                    if won {
                        sim::Reward::label(r)
                    } else {
                        r.teaser()
                    }
                };
                let what: Vec<String> = rewards.iter().map(what).collect();
                let (icon, head) = match (won, at) {
                    (true, _) => ((Icon::Unlocked, pal.good), "title.start.unlocked"),
                    (false, UnlockAt::Met) => ((Icon::Locked, pal.muted), "title.start.unlocks"),
                    (false, UnlockAt::Gold) => {
                        ((Icon::Locked, pal.muted), "title.start.gold_unlocks")
                    }
                };
                Line {
                    gap: 8.0,
                    icon: Some(icon),
                    text: RichText::new(lang::fill(head, &[("what", &what.join(", "))]))
                        .ty(Type::Body)
                        .color(pal.parchment),
                }
            })
    }

    /// The details beside the list, top to bottom.
    fn lines(&self, terms: u32) -> Vec<Line> {
        let pal = palette();
        let line = |gap, text: RichText| Line {
            gap,
            icon: None,
            text,
        };
        let sc = self.sc;
        let length = match sc.quarters {
            Some(q) => lang::fill("title.start.quarters", &[("quarters", &q)]),
            None => lang::fill("title.start.terms", &[("terms", &terms)]),
        };
        let about = match self.old {
            true => lang::fill("title.start.old_about", &[("length", &length)]),
            false => lang::fill(
                "title.start.about",
                &[("level", &level(sc.difficulty)), ("length", &length)],
            ),
        };
        let mut out = vec![
            line(
                0.0,
                RichText::new(&sc.name)
                    .ty(Type::Heading)
                    .color(pal.parchment),
            ),
            line(4.0, RichText::new(about).ty(Type::Small).color(pal.muted)),
            line(
                8.0,
                RichText::new(&sc.description)
                    .ty(Type::Body)
                    .color(pal.parchment),
            ),
        ];
        let mut target = |heading: &str, summary: &str| {
            out.push(line(12.0, section_text(heading)));
            let text = RichText::new(summary.trim()).ty(Type::Body);
            out.push(line(4.0, text.color(pal.gold)));
        };
        if let Some(goal) = &sc.goal {
            target(lang::t("title.start.goal"), &goal.target.summary);
            if let Some(gold) = &goal.gold {
                target(lang::t("title.start.for_gold"), &gold.summary);
            }
        }
        let (text, color) = match (self.locked_by, self.record) {
            (Some(by), _) => {
                let how = match sc.unlock {
                    UnlockAt::Met => "title.start.beat",
                    UnlockAt::Gold => "title.start.win_gold",
                };
                (lang::fill(how, &[("start", &by)]), pal.parchment)
            }
            (None, Some(r)) => {
                let best = match r.best {
                    ScenarioResult::Failed => "title.start.best.failed",
                    ScenarioResult::Met => "title.start.best.met",
                    ScenarioResult::Gold => "title.start.best.gold",
                };
                let since = r.first_beaten.as_deref().and_then(long_date);
                let since = since.map_or(String::new(), |d| {
                    lang::fill("title.start.first_beaten", &[("date", &d)])
                });
                (format!("{}{since}", lang::t(best)), pal.parchment)
            }
            (None, None) if sc.goal.is_some() => {
                (lang::t("title.start.not_played").into(), pal.muted)
            }
            (None, None) => return out,
        };
        out.extend(self.reward_lines());
        out.push(Line {
            gap: 14.0,
            icon: self.mark(),
            text: RichText::new(text).ty(Type::Body).color(color),
        });
        out
    }
}

/// A difficulty by name: "Easy", "Normal" or "Hard".
fn level(d: Difficulty) -> &'static str {
    lang::t(match d {
        Difficulty::Easy => "title.start.level.easy",
        Difficulty::Normal => "title.start.level.normal",
        Difficulty::Hard => "title.start.level.hard",
    })
}

/// `2026-12-23` as "23 December 2026".
pub(super) fn long_date(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "date.month.january",
        "date.month.february",
        "date.month.march",
        "date.month.april",
        "date.month.may",
        "date.month.june",
        "date.month.july",
        "date.month.august",
        "date.month.september",
        "date.month.october",
        "date.month.november",
        "date.month.december",
    ];
    let mut parts = date.split('-').map(|p| p.parse::<usize>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let month = lang::t(MONTHS.get(m.checked_sub(1)?)?);
    Some(lang::fill(
        "date.long",
        &[("day", &d), ("month", &month), ("year", &y)],
    ))
}

/// The picked scenario's details, on an inset as tall as the longest of
/// them needs, so nothing moves as you go through the list.
fn start_detail(ui: &mut egui::Ui, c: &sim::Content, entries: &[Start], at: usize, width: f32) {
    const PAD: f32 = 16.0;
    const ICON: f32 = 24.0;
    let terms = c.world.game.terms;
    // Lays the lines out from `top` and returns their full height.
    let lay = |ui: &egui::Ui, e: &Start, top: Option<egui::Pos2>| -> f32 {
        let mut y = 0.0;
        for l in e.lines(terms) {
            y += l.gap;
            let indent = if l.icon.is_some() { ICON } else { 0.0 };
            let galley = egui::WidgetText::from(l.text).into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                width - 2.0 * PAD - indent,
                egui::FontSelection::Default,
            );
            let height = galley.size().y;
            if let Some(top) = top {
                if let Some((icon, color)) = l.icon {
                    let ppp = ui.ctx().pixels_per_point();
                    let px = icons::icon_px(16.0, ppp);
                    // Centred on the first line, however far it wraps.
                    let line = galley.rows.first().map_or(height, |r| r.height());
                    let up = (line - icons::ICON as f32 * px) / 2.0;
                    icons::paint_icon(ui.painter(), icon, color, top + vec2(0.0, y + up), px, ppp);
                }
                ui.painter()
                    .galley(top + vec2(indent, y), galley, palette().parchment);
            }
            y += height;
        }
        y
    };
    let tallest = entries.iter().map(|e| lay(ui, e, None)).fold(0.0, f32::max);
    let rows = entries.len() as f32 * (start_row_height(entries.len()) + 6.0) - 6.0;
    let height = (tallest + 2.0 * PAD).max(rows);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let look = crate::style::menu_look(crate::style::Menu::Rest);
    ui.painter().rect_filled(rect, 0.0, look.fill);
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, look.border),
        egui::StrokeKind::Inside,
    );
    if let Some(e) = entries.get(at) {
        lay(ui, e, Some(rect.min + Vec2::splat(PAD)));
    }
}

const START_ROW: f32 = 44.0;
/// How many rows of that height the smallest window has room for; more
/// share the same room.
const START_ROWS: f32 = 8.0;

fn start_row_height(rows: usize) -> f32 {
    (((START_ROW + 6.0) * START_ROWS / rows as f32).floor() - 6.0).min(START_ROW)
}

/// One starting scenario in the list: its name, a difficulty badge ("HARD"
/// with three pips) and a padlock or the medal won there.
fn start_row(ui: &mut egui::Ui, e: &Start, height: f32, focused: bool, t: f32) -> egui::Response {
    let sc = e.sc;
    let pad = 14.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let state = match (e.locked_by, e.record) {
        (Some(_), _) => lang::t("title.start.state.locked"),
        (None, Some(r)) => lang::t(match r.best {
            ScenarioResult::Failed => "title.start.state.failed",
            ScenarioResult::Met => "title.start.state.met",
            ScenarioResult::Gold => "title.start.state.gold",
        }),
        (None, None) => lang::t("title.start.state.not_beaten"),
    };
    resp.widget_info(|| {
        let label = match e.old {
            true => sc.name.clone(),
            false => format!("{}, {}, {state}", sc.name, level(sc.difficulty)),
        };
        egui::WidgetInfo::selected(egui::Role::Button, true, focused, label)
    });
    let on = focused || resp.hovered();
    let p = ui.painter();
    use crate::style::{Menu, menu_look};
    let look = menu_look(if focused {
        Menu::Lit
    } else if on {
        Menu::Hover
    } else {
        Menu::Rest
    });
    let (fill, border) = (look.fill, look.border);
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
    let x = rect.left() + pad + 26.0;
    let mid = rect.center().y;
    if focused && (t * 2.5) as i32 % 2 == 0 {
        let m = pos2(rect.left() + pad + 4.0, mid);
        p.rect_filled(
            egui::Rect::from_center_size(m, Vec2::splat(8.0)),
            0.0,
            palette().gold,
        );
    }
    p.text(
        pos2(x, mid),
        Align2::LEFT_CENTER,
        &sc.name,
        Type::Label.font(),
        match (focused, e.locked_by) {
            (true, _) => palette().gold,
            (false, None) => palette().parchment,
            (false, Some(_)) => palette().muted,
        },
    );

    // The mark's column is kept even when empty, so the badges line up.
    if let Some((icon, color)) = e.mark() {
        let ppp = ui.ctx().pixels_per_point();
        let px = icons::icon_px(16.0, ppp);
        let side = icons::ICON as f32 * px;
        let min = pos2(rect.right() - pad - side, mid - side / 2.0);
        icons::paint_icon(p, icon, color, min, px, ppp);
    }

    if e.old {
        return resp;
    }

    // Badge: "HARD ■■■", right-aligned beside it.
    let (pips, col) = match sc.difficulty {
        Difficulty::Easy => (1, palette().good),
        Difficulty::Normal => (2, palette().gold),
        Difficulty::Hard => (3, palette().bad),
    };
    let right = rect.right() - pad - 28.0;
    for n in 0..3 {
        let c = pos2(right - 5.0 - n as f32 * 14.0, mid);
        let r = egui::Rect::from_center_size(c, Vec2::splat(10.0));
        if 3 - n <= pips {
            p.rect_filled(r, 0.0, col);
        } else {
            p.rect_stroke(
                r,
                0.0,
                egui::Stroke::new(1.5, fade(col, 0.5)),
                egui::StrokeKind::Inside,
            );
        }
    }
    p.text(
        pos2(right - 46.0, mid),
        Align2::RIGHT_CENTER,
        level(sc.difficulty).to_uppercase(),
        Type::Label.font(),
        col,
    );
    resp.on_hover_text(lang::fill(
        "title.start.difficulty",
        &[("level", &level(sc.difficulty))],
    ))
}

/// The game title as a chunky outlined logo with a hard drop shadow,
/// bobbing gently, and the country beneath it in spaced capitals.
fn logo(painter: &egui::Painter, screen: egui::Rect, t: f32, title: &str, country: &str) {
    let size = (screen.width() * 0.052).clamp(40.0, 88.0);
    let bob = (t * 1.2).sin() * 3.0;
    let pos = pos2(
        screen.center().x,
        screen.top() + screen.height() * 0.055 + bob,
    );
    let font = pixel_font(size);
    let text = title.to_uppercase();
    let stroke = (size / 16.0).round().max(2.0);
    let draw = |offset: Vec2, col: Color32| {
        painter.text(pos + offset, Align2::CENTER_TOP, &text, font.clone(), col);
    };
    draw(vec2(0.0, stroke * 2.5), palette().night);
    for dx in [-1.0, 0.0, 1.0] {
        for dy in [-1.0, 0.0, 1.0] {
            draw(vec2(dx, dy) * stroke, palette().plum);
        }
    }
    draw(vec2(0.0, stroke * 0.5), palette().ember);
    draw(Vec2::ZERO, palette().gold);

    let spaced: String = country
        .to_uppercase()
        .chars()
        .flat_map(|ch| [ch, ' '])
        .collect();
    let sub = pos2(pos.x, pos.y + size * 1.25);
    shadowed(
        painter,
        sub,
        spaced.trim_end(),
        crate::style::body_font((size * 0.24).max(14.0)),
        palette().parchment,
        1.0,
    );
}

fn shadowed(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    font: FontId,
    col: Color32,
    a: f32,
) {
    painter.text(
        pos + vec2(2.0, 2.0),
        Align2::CENTER_TOP,
        text,
        font.clone(),
        fade(palette().night, a),
    );
    painter.text(pos, Align2::CENTER_TOP, text, font, col);
}

/// A pixel-styled menu button that lifts and lights up when focused.
pub(super) fn menu_button(
    ui: &mut egui::Ui,
    text: &str,
    width: f32,
    focused: bool,
    slides: bool,
    t: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let on = focused || resp.hovered();
    let rect = if on && slides {
        rect.translate(vec2(6.0, -1.0))
    } else {
        rect
    };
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
        // A blinking pixel cursor.
        if (t * 2.5) as i32 % 2 == 0 {
            let m = pos2(rect.left() + 14.0, rect.center().y);
            p.rect_filled(
                egui::Rect::from_center_size(m, Vec2::splat(8.0)),
                0.0,
                palette().gold,
            );
        }
    }
    p.text(
        pos2(rect.left() + LABEL_INSET, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        Type::Label.font(),
        ink,
    );
    resp
}

fn fade(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (a.clamp(0.0, 1.0) * c.a() as f32) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{BodyFont, fonts};

    #[test]
    fn every_menu_label_has_room_inside_its_button() {
        use MenuItem::*;
        let mut f = egui::epaint::text::Fonts::new(Default::default(), fonts(BodyFont::Readable));
        let half = (ROW_WIDTH - ROW_GAP) / 2.0;
        for (item, button) in [
            (Continue, ROW_WIDTH),
            (NewGame, ROW_WIDTH),
            (Careers, ROW_WIDTH),
            (Seeds, ROW_WIDTH),
            (HowToPlay, ROW_WIDTH),
            (Record, ROW_WIDTH),
            (Options, ROW_WIDTH),
            (Credits, half),
            (Quit, half),
        ] {
            for can_continue in [false, true] {
                let label = item.label(can_continue);
                let text = f.with_pixels_per_point(1.0).layout_no_wrap(
                    label.into(),
                    Type::Label.font(),
                    palette().text,
                );
                let clear = button - LABEL_INSET - text.size().x;
                assert!(clear >= 16.0, "{label:?} ends {clear}px from the edge");
            }
        }
    }
}
