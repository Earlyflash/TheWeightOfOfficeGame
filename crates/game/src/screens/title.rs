//! The title screen: an animated splash ("Press any key") that gives way to
//! the main menu, both over the pixel-art parliament in `title_scene`.
//! "Take the oath" leads to "Choose your start", where the player picks a
//! starting scenario by how hard it is, and on to "Your leader" (`leader.rs`).

use super::title_scene;
use crate::LeaderApp;
use crate::crash;
use crate::keys::{self, Action};
use crate::save::SaveSlot;
use crate::style::palette;
use crate::style::{Type, TypeExt, pixel_font};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Color32, FontId, Key, RichText, Sense, Vec2, pos2, vec2};
use sim::Difficulty;
use std::path::Path;
use std::time::Duration;

/// Seconds the splash takes to fade into the menu.
const FADE: f64 = 0.35;
/// The animation time used for `--screenshot`, so shots are byte-stable.
const SHOT_TIME: f64 = 6.0;

#[derive(Clone, Copy, PartialEq)]
enum MenuItem {
    Continue,
    NewGame,
    HowToPlay,
    Options,
    Credits,
    Quit,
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
        if matches!(self.save_slot, SaveSlot::Ready(_)) {
            items.push(MenuItem::Continue);
        }
        items.extend([
            MenuItem::NewGame,
            MenuItem::HowToPlay,
            MenuItem::Options,
            MenuItem::Credits,
            MenuItem::Quit,
        ]);
        self.title.focus = self.title.focus.min(items.len() - 1);

        if self.title.leader.open {
            self.leader_screen(ui, &c, scene_time, shot);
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
                    title_scene::draw(painter, screen, scene_time as f32, Vec2::ZERO);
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
        let menu_live =
            menu_live && !self.title.options && !self.title.how_to_play && !self.title.credits;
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
                title_scene::draw(painter, screen, t, look);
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
                        "PRESS ANY KEY",
                        font,
                        fade(palette().gold, a),
                        a,
                    );
                }

                if menu > 0.0 {
                    ui.set_opacity(menu);
                    let slide = (1.0 - menu) * -24.0;
                    let width = 320.0;
                    let left = screen.left() + (screen.width() * 0.06).max(24.0) + slide;
                    let top = screen.top() + screen.height() * 0.38;
                    let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                        Pixel::new(Kind::Panel)
                            .fill(crate::style::veil(palette().night, 215))
                            .margin(12)
                            .show(ui, |ui| {
                                ui.set_width(width - 32.0);
                                for (n, item) in items.iter().enumerate() {
                                    let label = match item {
                                        MenuItem::Continue => "Continue",
                                        MenuItem::NewGame if items[0] == MenuItem::Continue => {
                                            "Take the oath (new game)"
                                        }
                                        MenuItem::NewGame => "Take the oath",
                                        MenuItem::HowToPlay => "How to play",
                                        MenuItem::Options => "Options",
                                        MenuItem::Credits => "Credits",
                                        MenuItem::Quit => "Quit",
                                    };
                                    let w = ui.available_width();
                                    let r =
                                        menu_button(ui, label, w, self.title.focus == n, true, t);
                                    if r.hovered() {
                                        self.title.focus = n;
                                    }
                                    if r.clicked() && menu_live {
                                        chosen = Some(*item);
                                    }
                                    if let (MenuItem::Continue, SaveSlot::Ready(summary)) =
                                        (item, &self.save_slot)
                                    {
                                        ui.label(
                                            RichText::new(summary)
                                                .ty(Type::Caption)
                                                .color(palette().muted),
                                        );
                                    }
                                    ui.add_space(4.0);
                                }
                                if let SaveSlot::Unusable(why) = &self.save_slot {
                                    ui.add_space(8.0);
                                    ui.label(RichText::new(why).color(palette().bad));
                                }
                                if let Some(log) = self.crashed.clone() {
                                    ui.add_space(8.0);
                                    crashed = crash_note(ui, &log);
                                }
                            });
                    });
                }

                painter.text(
                    screen.right_bottom() + vec2(-12.0, -10.0),
                    Align2::RIGHT_BOTTOM,
                    format!(
                        "{} · {} dilemmas loaded · prototype build",
                        crash::VERSION,
                        c.dilemmas.len()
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
            if self.options_window(&ctx) || escape {
                self.title.options = false;
                self.title.focus = position(&items, MenuItem::Options);
            }
        }

        if self.title.credits && self.credits_window(ui.ctx()) {
            self.title.credits = false;
            self.title.focus = position(&items, MenuItem::Credits);
        }

        if self.title.how_to_play && self.how_to_play_window(ui.ctx()) {
            self.title.how_to_play = false;
        }

        match chosen {
            Some(MenuItem::Continue) => {
                self.continue_game();
            }
            Some(MenuItem::NewGame) if c.scenarios.is_empty() => self.open_leader(),
            Some(MenuItem::NewGame) => self.title.choosing = true,
            Some(MenuItem::HowToPlay) => self.title.how_to_play = true,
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
    /// "Choose your start": the screen after "Take the oath", one card per
    /// starting scenario with how hard it is. Up/down picks, Enter goes on,
    /// Escape goes back to the menu.
    fn start_screen(&mut self, ui: &mut egui::Ui, c: &sim::Content, now: f64, shot: bool) {
        // Easiest first; ties keep the content's order.
        let mut shown: Vec<usize> = (0..c.scenarios.len()).collect();
        shown.sort_by_key(|&i| c.scenarios[i].difficulty);
        let mut at = shown
            .iter()
            .position(|&i| i == self.title.scenario)
            .unwrap_or(0);

        let (mut begin, mut back) = (false, false);
        let keys = keys::bindings(ui.ctx());
        ui.input(|i| {
            if keys.pressed(i, Action::Down) {
                at = (at + 1) % shown.len();
            }
            if keys.pressed(i, Action::Up) {
                at = (at + shown.len() - 1) % shown.len();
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
                title_scene::draw(painter, screen, t, Vec2::ZERO);
                painter.rect_filled(screen, 0.0, crate::style::shade(90));

                let width = 560.0_f32.min(screen.width() - 32.0);
                let left = screen.center().x - width / 2.0;
                let top = screen.top() + (screen.height() * 0.08).max(16.0);
                let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                    panel_frame().show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        // Full-width and centred, like every other menu card (#414).
                        ui.vertical_centered(|ui| plaque(ui, "CHOOSE YOUR START"));
                        start_blurb(ui, shown.get(at).map(|&i| &c.scenarios[i]));
                        ui.add_space(12.0);
                        for (n, &i) in shown.iter().enumerate() {
                            let r = start_card(ui, &c.scenarios[i], at == n, t);
                            if r.clicked() {
                                at = n;
                            }
                            if r.double_clicked() {
                                begin = true;
                            }
                            ui.add_space(8.0);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            // Side by side under the cards: no slide, so the
                            // pair keeps to the cards' edges (#461).
                            let w = (ui.available_width() - 12.0) / 2.0;
                            back |= menu_button(ui, "Back", w, false, false, t).clicked();
                            ui.add_space(4.0);
                            begin |=
                                menu_button(ui, "Next: your leader", w, true, false, t).clicked();
                        });
                        ui.label(
                            RichText::new({
                                use crate::pad::{Prompt, prompt};
                                let c = ui.ctx();
                                format!(
                                    "{} to choose, {} to go on, {} to go back",
                                    prompt(c, Prompt::Move),
                                    prompt(c, Prompt::Confirm),
                                    prompt(c, Prompt::Back)
                                )
                            })
                            .ty(Type::Caption)
                            .color(palette().muted),
                        );
                    });
                });
            });

        self.title.scenario = shown.get(at).copied().unwrap_or(0);
        if shot {
            return;
        }
        if back {
            self.title.choosing = false;
        } else if begin {
            self.title.choosing = false;
            self.open_leader();
        }
    }
}

fn position(items: &[MenuItem], item: MenuItem) -> usize {
    items.iter().position(|i| *i == item).unwrap_or(0)
}

/// "The game crashed last time", under the menu, with a way to the log.
/// Returns `Some(true)` to open its folder, `Some(false)` to dismiss it.
fn crash_note(ui: &mut egui::Ui, log: &Path) -> Option<bool> {
    let name = log.file_name().map(|n| n.to_string_lossy().into_owned());
    ui.label(
        RichText::new("The game crashed last time. A crash log was saved:").color(palette().bad),
    );
    ui.label(
        RichText::new(name.unwrap_or_default())
            .ty(Type::Caption)
            .color(palette().muted),
    );
    if crash::was_sent(log) {
        ui.label(
            RichText::new("A crash report is being sent, so it can be fixed.")
                .ty(Type::Caption)
                .color(palette().muted),
        );
    }
    let mut choice = None;
    ui.horizontal(|ui| {
        if ui.add(crate::style::button("Open folder")).clicked() {
            choice = Some(true);
        }
        if ui.add(crate::style::button("Dismiss")).clicked() {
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

/// The words above the cards: what choosing a start means or, for a
/// scenario with a goal, the goal. Both take the same height, so the cards
/// stay put as you move between them.
fn start_blurb(ui: &mut egui::Ui, picked: Option<&sim::Scenario>) {
    const HOW_HARD: &str = "How hard should your first term be? This sets the Calder you inherit: \
         the money in the bank, the mood on the streets and how far your \
         cabinet trusts you. The rules stay the same.";
    let goal = picked.and_then(|sc| {
        let summary = sc.goal.as_ref()?.target.summary.trim();
        Some(match sc.quarters {
            Some(q) => format!("Your goal, in {q} quarters: {summary}"),
            None => format!("Your goal: {summary}"),
        })
    });
    let top = ui.cursor().top();
    let Some(goal) = goal else {
        ui.label(RichText::new(HOW_HARD).color(palette().parchment));
        return;
    };
    let usual = egui::WidgetText::from(HOW_HARD)
        .into_galley(ui, None, ui.available_width(), egui::FontSelection::Default)
        .size()
        .y;
    ui.label(RichText::new(goal).color(palette().gold));
    let used = ui.cursor().top() - top - ui.spacing().item_spacing.y;
    ui.add_space((usual - used).max(0.0));
}

/// One starting scenario: its name, a difficulty badge ("Hard" with three
/// pips) and its description saying what makes it so.
fn start_card(ui: &mut egui::Ui, sc: &sim::Scenario, focused: bool, t: f32) -> egui::Response {
    let width = ui.available_width();
    let pad = 14.0;
    let desc = ui.painter().layout(
        sc.description.clone(),
        Type::Small.font(),
        palette().parchment,
        width - 2.0 * pad - 26.0,
    );
    let height = pad + 22.0 + 6.0 + desc.size().y + pad;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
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
    if focused && (t * 2.5) as i32 % 2 == 0 {
        let m = pos2(rect.left() + pad + 4.0, rect.top() + pad + 11.0);
        p.rect_filled(
            egui::Rect::from_center_size(m, Vec2::splat(8.0)),
            0.0,
            palette().gold,
        );
    }
    p.text(
        pos2(x, rect.top() + pad),
        Align2::LEFT_TOP,
        &sc.name,
        Type::Label.font(),
        if focused {
            palette().gold
        } else {
            palette().parchment
        },
    );

    // Badge: "HARD ■■■", right-aligned on the name's line.
    let (pips, col) = match sc.difficulty {
        Difficulty::Easy => (1, palette().good),
        Difficulty::Normal => (2, palette().gold),
        Difficulty::Hard => (3, palette().bad),
    };
    let right = rect.right() - pad;
    let mid = rect.top() + pad + 11.0;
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
        sc.difficulty.label().to_uppercase(),
        Type::Label.font(),
        col,
    );

    p.galley(pos2(x, rect.top() + pad + 28.0), desc, palette().parchment);
    resp.on_hover_text(format!("{} difficulty", sc.difficulty.label()))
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
        pos2(rect.left() + 30.0, rect.center().y),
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
