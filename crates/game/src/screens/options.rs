//! The options screen: video, audio, gameplay, accessibility and key
//! settings on five tabs.
//!
//! Opened from the title menu and from the pause menu. Every change applies
//! at once and is saved to `settings.toml` (see `crate::settings`), so it
//! survives a restart.
//!
//! Keys: up/down move between the tab strip, the rows and Back; left/right
//! switch tab on the strip or change the value on a row; Enter changes a
//! value or leaves from Back; Escape leaves (handled by the caller).
//!
//! On the Keys tab, Enter or a click on an action waits for the next key
//! and binds it (Escape cancels the wait; the callers leave Escape alone
//! while [`OptionsState::listening`] is set).

use crate::LeaderApp;
use crate::keys::{self, Action, Bindings};
use crate::settings::{RESOLUTIONS, UI_SCALES, WindowMode, step};
use crate::style::{BodyFont, Colours, LineSpacing, Palette, palette, set_colours};
use crate::style::{Type, TypeExt};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Color32, Key, Pos2, Rect, Sense, Vec2, pos2, vec2};

const GOLD: Color32 = Palette::STANDARD.gold;
const PARCHMENT: Color32 = Palette::STANDARD.parchment;
const NIGHT: Color32 = Palette::STANDARD.night;
const PLUM: Color32 = Palette::STANDARD.plum;
const WIDTH: f32 = 640.0;
const ROW: f32 = 36.0;
/// Width of the value area on the right of a row.
const VALUE_W: f32 = 170.0;
const VOLUME_STEP: u8 = 10;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) enum Tab {
    #[default]
    Video,
    Audio,
    Gameplay,
    Access,
    Keys,
    Privacy,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Video,
        Tab::Audio,
        Tab::Gameplay,
        Tab::Access,
        Tab::Keys,
        Tab::Privacy,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Video => "Video",
            Tab::Audio => "Audio",
            Tab::Gameplay => "Gameplay",
            Tab::Access => "Access",
            Tab::Keys => "Keys",
            Tab::Privacy => "Privacy",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Tab> {
        Tab::ALL
            .into_iter()
            .find(|t| t.label().eq_ignore_ascii_case(s))
    }

    fn rows(self) -> &'static [Row] {
        match self {
            Tab::Video => &[Row::Window, Row::Resolution, Row::UiScale, Row::Vsync],
            Tab::Audio => &[Row::Master, Row::Music, Row::Effects, Row::Voice, Row::Mute],
            Tab::Gameplay => &[
                Row::HiddenStats,
                Row::Briefed,
                Row::Estimates,
                Row::Chronicle,
                Row::Classic,
                Row::Timers,
            ],
            Tab::Access => &[
                Row::Colours,
                Row::Font,
                Row::LineSpacing,
                Row::ReducedMotion,
                Row::UiScale,
                Row::Timers,
            ],
            Tab::Keys => &[
                Row::Bind(Action::Up),
                Row::Bind(Action::Down),
                Row::Bind(Action::Confirm),
                Row::Bind(Action::Defer),
                Row::ResetKeys,
            ],
            Tab::Privacy => &[
                Row::SharePlay,
                Row::SendCrashes,
                Row::InstallId,
                Row::ResetId,
                Row::DeleteData,
                Row::WhatsSent,
                Row::WhatWeCollect,
            ],
        }
    }

    fn note(self) -> &'static str {
        match self {
            Tab::Video => "Saved as you change them. VSync applies on restart.",
            Tab::Audio => "Saved as you change them. Voice waits for narration.",
            Tab::Gameplay => "Saved as you change them.",
            Tab::Access => "Colour is never the only sign: arrows and words show it too.",
            Tab::Keys => "Arrows, Enter, 1-9, Esc and a gamepad always work as well.",
            Tab::Privacy => "Nothing is shared unless you say yes. Only released versions send.",
        }
    }
}

/// Which tab is showing and what has keyboard focus: 0 is the tab strip,
/// then one per row, then Back.
#[derive(Default)]
pub(crate) struct OptionsState {
    pub(crate) tab: Tab,
    focus: usize,
    /// Waiting for a key to bind to this action.
    pub(crate) listening: Option<Action>,
    /// A line about the last privacy action, shown under the Privacy tab.
    status: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Window,
    Resolution,
    UiScale,
    Vsync,
    Master,
    Music,
    Effects,
    Voice,
    Mute,
    HiddenStats,
    Briefed,
    Estimates,
    Chronicle,
    Classic,
    Timers,
    Colours,
    ReducedMotion,
    Font,
    LineSpacing,
    Bind(Action),
    ResetKeys,
    SharePlay,
    SendCrashes,
    InstallId,
    ResetId,
    DeleteData,
    WhatsSent,
    WhatWeCollect,
}

impl Row {
    fn label(self) -> &'static str {
        match self {
            Row::Window => "Window mode",
            Row::Resolution => "Window size",
            Row::UiScale => "Text and UI size",
            Row::Vsync => "VSync",
            Row::Master => "Master volume",
            Row::Music => "Music",
            Row::Effects => "Effects",
            Row::Voice => "Voice",
            Row::Mute => "Mute all",
            Row::HiddenStats => "Hidden stats",
            Row::Briefed => "Ministers brief the numbers",
            Row::Estimates => "Advisor estimates",
            Row::Chronicle => "Chronicle",
            Row::Classic => "Classic layout",
            Row::Timers => "Countdown timers",
            Row::Colours => "Colours",
            Row::ReducedMotion => "Reduced motion",
            Row::Font => "Reading font",
            Row::LineSpacing => "Line spacing",
            Row::Bind(a) => a.label(),
            Row::ResetKeys => "Reset keys",
            Row::SharePlay => "Share how I play",
            Row::SendCrashes => "Send crash reports",
            Row::InstallId => "Install ID",
            Row::ResetId => "Reset my ID",
            Row::DeleteData => "Delete my data",
            Row::WhatsSent => "What's sent",
            Row::WhatWeCollect => "Exactly what we collect",
        }
    }
}

/// What a row shows on its right.
enum Value {
    Toggle(bool),
    Choice(String),
    Level(u8),
    /// A bound key's name, or a prompt while waiting for one.
    Key(String, bool),
    /// Something that happens on Enter or a click.
    Button(&'static str),
}

impl LeaderApp {
    /// Draw the options window. Returns true when the player chose Back.
    pub(crate) fn options_window(&mut self, ctx: &egui::Context) -> bool {
        let rows = self.options.tab.rows();
        let last = rows.len() + 1;
        self.options.focus = self.options.focus.min(last);
        let mut back = false;
        let mut change: Option<Change> = None;
        let mut tab_to: Option<Tab> = None;

        let keys = keys::bindings(ctx);
        if let Some(action) = self.options.listening {
            self.listen(ctx, action);
        }
        if self.options.tab == Tab::Privacy {
            self.sync_identity();
        }
        // The privacy page or "What's sent" is on top: leave the keys to it.
        let listening = self.options.listening.is_some() || self.privacy.overlay_open();
        ctx.input(|i| {
            if listening {
                return;
            }
            if keys.pressed(i, Action::Down) {
                self.options.focus = (self.options.focus + 1) % (last + 1);
            }
            if keys.pressed(i, Action::Up) {
                self.options.focus = (self.options.focus + last) % (last + 1);
            }
            let left = i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::A);
            let right = i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::D);
            let enter = keys.pressed(i, Action::Confirm);
            let f = self.options.focus;
            if f == 0 && (left || right) {
                let n = Tab::ALL
                    .iter()
                    .position(|t| *t == self.options.tab)
                    .unwrap_or(0);
                let n = if right { n + 1 } else { n + Tab::ALL.len() - 1 };
                tab_to = Some(Tab::ALL[n % Tab::ALL.len()]);
            } else if (1..last).contains(&f) {
                let row = rows[f - 1];
                if left || right {
                    change = Some(Change::Step {
                        row,
                        up: right,
                        wrap: false,
                    });
                } else if enter {
                    change = Some(Change::Step {
                        row,
                        up: true,
                        wrap: true,
                    });
                }
            } else if f == last && enter {
                back = true;
            }
        });

        let px = Pixel::new(Kind::Panel).fill(NIGHT).margin(20);
        let frame = px.frame();
        let modal = egui::Modal::new(egui::Id::unique("options-window"))
            .backdrop_color(Color32::from_black_alpha(170))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.vertical_centered(|ui| {
                    plaque(ui, "OPTIONS");
                });
                ui.add_space(12.0);

                // The tab strip.
                let (strip, _) = ui.allocate_exact_size(vec2(WIDTH, 34.0), Sense::hover());
                let tab_w = WIDTH / Tab::ALL.len() as f32;
                for (n, tab) in Tab::ALL.into_iter().enumerate() {
                    let r = Rect::from_min_size(
                        pos2(strip.left() + tab_w * n as f32, strip.top()),
                        vec2(tab_w - 6.0, strip.height()),
                    );
                    let resp = ui.interact(r, ui.scope_id().with(("tab", n)), Sense::click());
                    if resp.clicked() {
                        tab_to = Some(tab);
                    }
                    let current = tab == self.options.tab;
                    let lit = resp.hovered() || (current && self.options.focus == 0);
                    tab_button(ui.painter(), r, tab.label(), current, lit);
                }
                ui.add_space(14.0);

                for (n, &row) in rows.iter().enumerate() {
                    let value = self.option_value(row);
                    let enabled =
                        row != Row::Resolution || self.settings.window == WindowMode::Windowed;
                    let focused = self.options.focus == n + 1;
                    let resp = option_row(ui, row.label(), &value, focused, enabled);
                    if resp.hovered() {
                        self.options.focus = n + 1;
                    }
                    if resp.clicked()
                        && let Some(pos) = resp.interact_pointer_pos()
                    {
                        change = Some(click_change(row, &value, resp.rect, pos));
                    }
                    ui.add_space(6.0);
                }

                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    let status = self.telemetry.identity_and_status().1;
                    let note = match (self.options.tab, &self.options.status, &status) {
                        (Tab::Privacy, Some(s), _) | (Tab::Privacy, None, Some(s)) => s.clone(),
                        _ => self.options.tab.note().to_string(),
                    };
                    ui.label(
                        egui::RichText::new(note)
                            .ty(Type::Caption)
                            .color(palette().muted),
                    );
                });
                ui.add_space(10.0);
                let resp = back_button(ui, self.options.focus == last);
                if resp.hovered() {
                    self.options.focus = last;
                }
                if resp.clicked() {
                    back = true;
                }
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if self.options.listening.is_some() {
                            "Press the new key · Esc to cancel".to_string()
                        } else if crate::pad::active(ui.ctx()) {
                            "D-pad to change · B to go back".to_string()
                        } else {
                            "Arrows to change · Esc to go back".to_string()
                        })
                        .ty(Type::Caption)
                        .color(palette().muted),
                    );
                });
            });
        px.bevel_on(ctx, &modal.response);

        if let Some(tab) = tab_to {
            self.options.tab = tab;
            self.options.focus = 0;
        }
        match change {
            Some(Change::Step { row, up, wrap }) => self.change_option(ctx, row, up, wrap),
            Some(Change::Level(row, level)) => self.set_level(row, level),
            None => {}
        }
        back
    }

    fn option_value(&self, row: Row) -> Value {
        let s = &self.settings;
        let v = &self.view;
        match row {
            Row::Window => Value::Choice(s.window.label().into()),
            Row::Resolution => Value::Choice(format!("{} x {}", s.resolution[0], s.resolution[1])),
            Row::UiScale => Value::Choice(format!("{}%", s.ui_scale)),
            Row::Vsync => Value::Toggle(s.vsync),
            Row::Master => Value::Level(s.master),
            Row::Music => Value::Level(s.music),
            Row::Effects => Value::Level(s.effects),
            Row::Voice => Value::Level(s.voice),
            Row::Mute => Value::Toggle(s.muted),
            Row::HiddenStats => Value::Toggle(v.hidden_stats),
            Row::Briefed => Value::Toggle(v.briefed),
            Row::Estimates => Value::Toggle(v.estimates),
            Row::Chronicle => Value::Toggle(v.chronicle),
            Row::Classic => Value::Toggle(v.classic),
            Row::Timers => Value::Toggle(!v.no_timers),
            Row::Colours => Value::Choice(s.colours.label().into()),
            Row::ReducedMotion => Value::Toggle(v.reduced_motion),
            Row::Font => Value::Choice(s.font.label().into()),
            Row::LineSpacing => Value::Choice(s.line_spacing.label().into()),
            Row::Bind(a) => {
                let waiting = self.options.listening == Some(a);
                let text = if waiting {
                    "Press a key".to_string()
                } else {
                    s.keys.get(a).name().to_string()
                };
                Value::Key(text, waiting)
            }
            Row::ResetKeys => Value::Button("Defaults"),
            Row::SharePlay => Value::Toggle(s.share_play == Some(true)),
            Row::SendCrashes => Value::Toggle(s.send_crashes == Some(true)),
            Row::InstallId => {
                let short: String = s.install_id.chars().take(8).collect();
                let text = if short.is_empty() {
                    "none yet".into()
                } else {
                    format!("{short}…")
                };
                Value::Key(text, false)
            }
            Row::ResetId => Value::Button("Reset"),
            Row::DeleteData => Value::Button("Delete"),
            Row::WhatsSent => Value::Button("Show"),
            Row::WhatWeCollect => Value::Button("Read"),
        }
    }

    /// Change a row's value by one step, apply it and save.
    fn change_option(&mut self, ctx: &egui::Context, row: Row, up: bool, wrap: bool) {
        let s = &mut self.settings;
        let level = |v: &mut u8| {
            *v = if up {
                v.saturating_add(VOLUME_STEP).min(100)
            } else {
                v.saturating_sub(VOLUME_STEP)
            };
        };
        match row {
            Row::Window => {
                s.window = cycle(&WindowMode::ALL, s.window, up, wrap);
                apply_window(ctx, s.window, s.resolution);
            }
            Row::Resolution => {
                if s.window != WindowMode::Windowed {
                    return;
                }
                s.resolution = cycle(&RESOLUTIONS, s.resolution, up, wrap);
                apply_window(ctx, s.window, s.resolution);
            }
            Row::UiScale => {
                s.ui_scale = if wrap && s.ui_scale == UI_SCALES[UI_SCALES.len() - 1] {
                    UI_SCALES[0]
                } else {
                    step(&UI_SCALES, s.ui_scale, up)
                };
                ctx.set_zoom_factor(s.zoom());
            }
            Row::Vsync => s.vsync = !s.vsync,
            Row::Master => level(&mut s.master),
            Row::Music => level(&mut s.music),
            Row::Effects => level(&mut s.effects),
            Row::Voice => level(&mut s.voice),
            Row::Mute => s.muted = !s.muted,
            Row::HiddenStats => self.view.hidden_stats = !self.view.hidden_stats,
            Row::Briefed => self.view.briefed = !self.view.briefed,
            Row::Estimates => self.view.estimates = !self.view.estimates,
            Row::Chronicle => self.view.chronicle = !self.view.chronicle,
            Row::Classic => self.view.classic = !self.view.classic,
            Row::Timers => self.view.no_timers = !self.view.no_timers,
            Row::Colours => {
                s.colours = cycle(&Colours::ALL, s.colours, up, wrap);
                set_colours(ctx, s.colours);
            }
            Row::ReducedMotion => {
                self.view.reduced_motion = !self.view.reduced_motion;
                crate::widgets::set_reduced_motion(ctx, self.view.reduced_motion);
            }
            Row::Font => {
                s.font = cycle(&BodyFont::ALL, s.font, up, wrap);
                crate::style::set_body_font(ctx, s.font);
            }
            Row::LineSpacing => {
                s.line_spacing = cycle(&LineSpacing::ALL, s.line_spacing, up, wrap);
                crate::style::set_line_spacing(s.line_spacing);
            }
            Row::Bind(a) => {
                // Only Enter or a click starts the wait, not left/right.
                if wrap {
                    self.options.listening = Some(a);
                }
                return;
            }
            Row::ResetKeys => {
                if !wrap {
                    return;
                }
                s.keys = Bindings::default();
                keys::set_bindings(ctx, s.keys);
            }
            Row::SharePlay | Row::SendCrashes => {
                let mut c = crate::telemetry::Consent {
                    share: s.share_play,
                    crashes: s.send_crashes,
                };
                if row == Row::SharePlay {
                    c.share = Some(c.share != Some(true));
                } else {
                    c.crashes = Some(c.crashes != Some(true));
                }
                self.set_consent(c);
                return;
            }
            Row::InstallId => return,
            Row::ResetId | Row::DeleteData | Row::WhatsSent | Row::WhatWeCollect if !wrap => {
                return;
            }
            Row::ResetId => {
                let id = self.telemetry.reset_identity();
                self.options.status = Some("You have a new ID.".into());
                let s = &mut self.settings;
                s.install_id = id.id;
                s.install_secret = id.secret;
            }
            Row::DeleteData => {
                if self.telemetry.delete_my_data() {
                    self.options.status = None;
                    return;
                }
                // This build never sends, so there is nothing on a server:
                // a new ID is all there is to do.
                let id = self.telemetry.reset_identity();
                self.options.status = Some(
                    "This version never sends anything, so there was nothing to delete. You have a new ID."
                        .into(),
                );
                let s = &mut self.settings;
                s.install_id = id.id;
                s.install_secret = id.secret;
            }
            Row::WhatsSent => {
                self.privacy.sent = true;
                return;
            }
            Row::WhatWeCollect => {
                self.privacy.page = true;
                return;
            }
        }
        self.store_settings();
    }

    /// While waiting to bind `action`: take the first key pressed this
    /// frame. Escape cancels; a key that is always in use (the arrows,
    /// Enter, the numbers) is ignored and the wait goes on.
    fn listen(&mut self, ctx: &egui::Context, action: Action) {
        let pressed = ctx.input_mut(|i| {
            let key = i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            });
            if key.is_some() {
                i.events.retain(|e| !matches!(e, egui::Event::Key { .. }));
            }
            key
        });
        match pressed {
            Some(Key::Escape) => self.options.listening = None,
            Some(key) if self.settings.keys.bind(action, key) => {
                self.options.listening = None;
                keys::set_bindings(ctx, self.settings.keys);
                self.store_settings();
            }
            _ => {}
        }
    }

    /// Set a volume from a click on its bar.
    fn set_level(&mut self, row: Row, level: u8) {
        let s = &mut self.settings;
        match row {
            Row::Master => s.master = level,
            Row::Music => s.music = level,
            Row::Effects => s.effects = level,
            Row::Voice => s.voice = level,
            _ => return,
        }
        self.store_settings();
    }
}

/// The next (or previous) entry of `all` after `now`. Without `wrap` it
/// stops at the ends.
fn cycle<T: Copy + PartialEq>(all: &[T], now: T, up: bool, wrap: bool) -> T {
    let n = all.iter().position(|x| *x == now).unwrap_or(0);
    let len = all.len();
    let next = if up {
        if n + 1 < len {
            n + 1
        } else if wrap {
            0
        } else {
            n
        }
    } else if n > 0 {
        n - 1
    } else if wrap {
        len - 1
    } else {
        0
    };
    all[next]
}

/// Tell the window about a new mode or size.
fn apply_window(ctx: &egui::Context, mode: WindowMode, size: [u32; 2]) {
    use egui::ViewportCommand as V;
    match mode {
        WindowMode::Windowed => {
            ctx.send_viewport_cmd(V::Fullscreen(false));
            ctx.send_viewport_cmd(V::Decorations(true));
            ctx.send_viewport_cmd(V::Maximized(false));
            ctx.send_viewport_cmd(V::InnerSize(vec2(size[0] as f32, size[1] as f32)));
        }
        WindowMode::Borderless => {
            ctx.send_viewport_cmd(V::Fullscreen(false));
            ctx.send_viewport_cmd(V::Decorations(false));
            ctx.send_viewport_cmd(V::Maximized(true));
        }
        WindowMode::Fullscreen => ctx.send_viewport_cmd(V::Fullscreen(true)),
    }
}

/// A change asked for by a key or click.
enum Change {
    /// One step up (`true`) or down; `wrap` lets Enter or a click cycle past
    /// the last choice back to the first.
    Step { row: Row, up: bool, wrap: bool },
    /// A volume set directly by clicking its bar.
    Level(Row, u8),
}

/// What a click at `pos` on a row means: on a volume bar, the level under
/// the pointer; on the left half of a choice, one step back; anywhere else,
/// one step on, wrapping.
fn click_change(row: Row, value: &Value, rect: Rect, pos: Pos2) -> Change {
    let area = value_rect(rect);
    let bar = level_bar(area);
    match value {
        Value::Level(_) if bar.expand(4.0).contains(pos) => {
            let level = ((pos.x - bar.left()) / bar.width() * 10.0)
                .ceil()
                .clamp(0.0, 10.0);
            Change::Level(row, level as u8 * VOLUME_STEP)
        }
        Value::Choice(_) if area.contains(pos) && pos.x < area.center().x => Change::Step {
            row,
            up: false,
            wrap: false,
        },
        _ => Change::Step {
            row,
            up: true,
            wrap: true,
        },
    }
}

/// The ten-block bar of a volume row.
fn level_bar(area: Rect) -> Rect {
    Rect::from_min_max(area.min, pos2(area.right() - 40.0, area.max.y))
}

fn value_rect(row: Rect) -> Rect {
    Rect::from_min_max(
        pos2(row.right() - VALUE_W - 12.0, row.top() + 6.0),
        pos2(row.right() - 12.0, row.bottom() - 6.0),
    )
}

fn tab_button(p: &egui::Painter, r: Rect, text: &str, current: bool, lit: bool) {
    let (fill, border, ink) = match (current, lit) {
        (true, true) => (Color32::from_rgb(58, 34, 80), GOLD, GOLD),
        (true, false) => (Color32::from_rgb(58, 34, 80), GOLD, PARCHMENT),
        (false, true) => (PLUM, GOLD, GOLD),
        (false, false) => (PLUM, Color32::from_rgb(74, 34, 87), palette().muted),
    };
    p.rect_filled(
        r.translate(vec2(3.0, 3.0)),
        0.0,
        Color32::from_black_alpha(140),
    );
    p.rect_filled(r, 0.0, fill);
    p.rect_stroke(
        r,
        0.0,
        egui::Stroke::new(2.0, border),
        egui::StrokeKind::Inside,
    );
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        Type::Label.font(),
        ink,
    );
}

fn option_row(
    ui: &mut egui::Ui,
    text: &str,
    value: &Value,
    focused: bool,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let on = focused || resp.hovered();
    let p = ui.painter();
    let (fill, border) = if on {
        (Color32::from_rgb(58, 34, 80), GOLD)
    } else {
        (PLUM, Color32::from_rgb(74, 34, 87))
    };
    let ink = match (enabled, on) {
        (false, _) => palette().muted,
        (true, true) => GOLD,
        (true, false) => PARCHMENT,
    };
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        Color32::from_black_alpha(140),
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
        p.rect_filled(Rect::from_center_size(m, Vec2::splat(8.0)), 0.0, GOLD);
    }
    p.text(
        pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        Type::Label.font(),
        ink,
    );
    let area = value_rect(rect);
    match value {
        Value::Toggle(v) => {
            let (word, col) = if *v {
                ("ON", palette().good)
            } else {
                ("OFF", palette().muted)
            };
            p.text(
                pos2(area.right(), area.center().y),
                Align2::RIGHT_CENTER,
                word,
                Type::Label.font(),
                col,
            );
        }
        Value::Choice(s) => {
            let arrows = if enabled && on { GOLD } else { palette().muted };
            p.text(
                pos2(area.left(), area.center().y),
                Align2::LEFT_CENTER,
                "<",
                Type::Label.font(),
                arrows,
            );
            p.text(
                pos2(area.right(), area.center().y),
                Align2::RIGHT_CENTER,
                ">",
                Type::Label.font(),
                arrows,
            );
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                s,
                Type::Label.font(),
                if enabled { PARCHMENT } else { palette().muted },
            );
        }
        Value::Key(name, waiting) => {
            // The key as a keycap, or the prompt while waiting.
            let cap =
                Rect::from_center_size(area.center(), vec2(area.width() * 0.7, area.height()));
            let (fill, ink) = if *waiting {
                (Color32::from_rgb(58, 34, 80), GOLD)
            } else {
                (Color32::from_rgb(40, 24, 56), PARCHMENT)
            };
            p.rect_filled(
                cap.translate(vec2(0.0, 3.0)),
                0.0,
                Color32::from_black_alpha(140),
            );
            p.rect_filled(cap, 0.0, fill);
            p.rect_stroke(
                cap,
                0.0,
                egui::Stroke::new(
                    2.0,
                    if *waiting || on {
                        GOLD
                    } else {
                        palette().muted
                    },
                ),
                egui::StrokeKind::Inside,
            );
            p.text(
                cap.center(),
                Align2::CENTER_CENTER,
                name,
                Type::Label.font(),
                ink,
            );
        }
        Value::Button(text) => {
            p.text(
                pos2(area.right(), area.center().y),
                Align2::RIGHT_CENTER,
                *text,
                Type::Label.font(),
                if on { GOLD } else { PARCHMENT },
            );
        }
        Value::Level(level) => {
            // Ten chunky pixel blocks and the number.
            let bar = level_bar(area);
            let gap = 3.0;
            let w = (bar.width() - gap * 9.0) / 10.0;
            for n in 0..10u8 {
                let x = bar.left() + n as f32 * (w + gap);
                let block =
                    Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(w, bar.height() - 8.0));
                let lit = n < level / VOLUME_STEP;
                p.rect_filled(
                    block,
                    0.0,
                    if lit {
                        GOLD
                    } else {
                        Color32::from_rgb(40, 24, 56)
                    },
                );
            }
            p.text(
                pos2(area.right(), area.center().y),
                Align2::RIGHT_CENTER,
                format!("{level}"),
                Type::Label.font(),
                PARCHMENT,
            );
        }
    }
    resp
}

fn back_button(ui: &mut egui::Ui, focused: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let on = focused || resp.hovered();
    let p = ui.painter();
    let (fill, border, ink) = if on {
        (Color32::from_rgb(58, 34, 80), GOLD, GOLD)
    } else {
        (PLUM, Color32::from_rgb(74, 34, 87), PARCHMENT)
    };
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        Color32::from_black_alpha(140),
    );
    p.rect_filled(rect, 0.0, fill);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, border),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Back",
        Type::Label.font(),
        ink,
    );
    resp
}
