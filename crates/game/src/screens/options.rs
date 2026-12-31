//! The options screen: video, audio, gameplay, accessibility and key
//! settings on six tabs. Access has a page of its own behind it, for the
//! subjects a player would rather not meet (#625).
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

use super::title_buildings::TitleBuilding;
use crate::LeaderApp;
use crate::keys::{self, Action, Bindings};
use crate::settings::{RESOLUTIONS, UI_SCALES, WindowMode, step};
use crate::style::{BodyFont, Colours, LineSpacing, palette, set_colours};
use crate::style::{Type, TypeExt};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Align2, Key, Pos2, Rect, Sense, Vec2, pos2, vec2};

/// Width of the rows column.
const WIDTH: f32 = 640.0;
/// Width of the info panel to the right of the rows (#195), and the least
/// it narrows to on a small screen.
const INFO_W: f32 = 270.0;
const INFO_MIN_W: f32 = 220.0;
const INFO_GAP: f32 = 16.0;
/// The info panel is never shorter than this many rows, so it doesn't
/// change the window's height as focus moves on the shorter tabs.
const INFO_MIN_ROWS: usize = 6;
const ROW: f32 = 36.0;
/// Width of the value area on the right of a row.
const VALUE_W: f32 = 170.0;
const VOLUME_STEP: u8 = 10;
/// Space between two tabs on the strip (and after the last, for its shadow).
const TAB_GAP: f32 = 6.0;

/// Widths for tabs whose labels are `text` wide, filling `full` with a
/// `gap` after each: every tab gets its label plus the same padding, so a
/// long label has as much room around it as a short one.
fn tab_widths(text: &[f32], full: f32, gap: f32) -> Vec<f32> {
    let n = text.len() as f32;
    let pad = ((full - text.iter().sum::<f32>() - gap * n) / n).max(0.0);
    text.iter().map(|w| w + pad).collect()
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) enum Tab {
    #[default]
    Video,
    Audio,
    Gameplay,
    Access,
    Keys,
    Privacy,
    /// "Subjects to skip", opened from Access and not on the strip.
    Subjects,
}

impl Tab {
    /// The strip.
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
            Tab::Subjects => "Subjects",
        }
    }

    /// The tab lit on the strip.
    fn on_strip(self) -> Tab {
        match self {
            Tab::Subjects => Tab::Access,
            tab => tab,
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Tab> {
        (Tab::ALL.into_iter().chain([Tab::Subjects])).find(|t| t.label().eq_ignore_ascii_case(s))
    }

    fn rows(self) -> &'static [Row] {
        match self {
            Tab::Video => &[
                Row::Window,
                Row::Resolution,
                Row::UiScale,
                Row::Vsync,
                Row::TitleBuilding,
            ],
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
                Row::Subjects,
            ],
            Tab::Subjects => &SUBJECT_ROWS,
            Tab::Keys => &[
                Row::Bind(Action::Up),
                Row::Bind(Action::Down),
                Row::Bind(Action::Confirm),
                Row::Bind(Action::Defer),
                Row::Bind(Action::Vote),
                Row::Bind(Action::Capital),
                Row::Bind(Action::Believe),
                Row::Bind(Action::Write),
                Row::Bind(Action::Crisis),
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

    /// What the info panel says while the tab strip or Back has focus.
    fn about(self) -> &'static str {
        match self {
            Tab::Video => {
                "How the game's window sits on your screen, how big its text is, and what the title screen shows."
            }
            Tab::Audio => "How loud each kind of sound plays. Volumes run from 0 to 100.",
            Tab::Gameplay => {
                "How much of the country you see, and how the desk is laid out. \
                 None of these change the rules: they change what you're shown."
            }
            Tab::Access => {
                "Colours, fonts, spacing and motion to make the game easier to \
                 see, read and follow, and subjects to leave out."
            }
            Tab::Subjects => {
                "The game's papers are about real pain. Skip a subject and no paper \
                 about it will reach your desk. It applies to your next new game, \
                 not one already begun."
            }
            Tab::Keys => {
                "Which keys move up and down, choose, sleep on a decision, put it to cabinet, spend capital, believe a minister, ask for it in writing and open the crisis folder."
            }
            Tab::Privacy => {
                "What this copy of the game may send us, and how to see or delete \
                 it. Everything is off until you say yes. If you share how you \
                 play, totals across all players appear on the game's website."
            }
        }
    }

    fn note(self) -> &'static str {
        match self {
            Tab::Video => "Saved as you change them. VSync applies on restart.",
            Tab::Audio => "Saved as you change them. Voice needs its voice files.",
            Tab::Gameplay => "Saved as you change them.",
            Tab::Access => "Colour is never the only sign: arrows and words show it too.",
            Tab::Subjects => "For your next new game. Your choice never leaves this computer.",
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
    pub(crate) focus: usize,
    /// Waiting for a key to bind to this action.
    pub(crate) listening: Option<Action>,
    /// A line about the last privacy action, shown under the Privacy tab.
    status: Option<String>,
}

impl OptionsState {
    /// Back or Escape: from the subjects to the row on Access that opened
    /// them, and from anywhere else out of the options. Returns whether it
    /// was out.
    pub(crate) fn leave(&mut self) -> bool {
        if self.tab != Tab::Subjects {
            return true;
        }
        self.tab = Tab::Access;
        let rows = Tab::Access.rows();
        let opener = rows.iter().position(|r| *r == Row::Subjects);
        self.focus = opener.map_or(0, |n| n + 1);
        false
    }
}

/// One row for each `[[subjects]]` there can be.
const SUBJECT_ROWS: [Row; sim::subjects::MAX_SUBJECTS] = [
    Row::Subject(0),
    Row::Subject(1),
    Row::Subject(2),
    Row::Subject(3),
    Row::Subject(4),
    Row::Subject(5),
];

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Window,
    Resolution,
    UiScale,
    Vsync,
    TitleBuilding,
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
    /// Opens the page of subjects.
    Subjects,
    /// The nth subject in `world.toml`.
    Subject(usize),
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
            Row::TitleBuilding => "Title building",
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
            Row::Subjects => "Subjects to skip",
            // Named by the content: see `row_text`.
            Row::Subject(_) => "",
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

impl Row {
    /// One or two sentences for the info panel (#195): what the setting
    /// does and, for a toggle, what On and Off mean.
    fn about(self) -> &'static str {
        match self {
            Row::Window => {
                "Windowed sits among your other windows. Borderless fills the screen \
                 but switches away quickly. Fullscreen takes the whole display."
            }
            Row::Resolution => "The window's size in pixels. Only used in Windowed mode.",
            Row::UiScale => {
                "Makes all text and panels bigger or smaller. Larger sizes suit \
                 big or distant screens."
            }
            Row::Vsync => {
                "Matches drawing to your screen's refresh to stop tearing. Takes \
                 effect after a restart."
            }
            Row::TitleBuilding => {
                "Which of Calder's parliament buildings stands on the title screen. \
                 Random picks one each time you start the game."
            }
            Row::Master => "The volume of everything at once.",
            Row::Music => "The volume of the music.",
            Row::Effects => "The volume of clicks, paper, phones and other sounds.",
            Row::Voice => {
                "The volume of the voice that reads papers and outcomes aloud, if you \
                 have added the voice files."
            }
            Row::Mute => "On silences the game without losing your volume levels.",
            Row::HiddenStats => {
                "On: the country's meters show words and bands, as your ministers \
                 would put it. Off: exact numbers, an easier way to play."
            }
            Row::Briefed => {
                "On: the meters show what your ministers told you, which may be \
                 rosy or late. Off: they show the true state of the country."
            }
            Row::Estimates => {
                "On: each option shows its advisors' estimate of the immediate \
                 effects before you decide. Off: you decide on the arguments alone."
            }
            Row::Chronicle => {
                "On: a notebook beside the desk lists what has happened so far, \
                 including consequences still to come."
            }
            Row::Classic => {
                "On: a plain layout of panels without the office, desk and phone. \
                 Off: the full pixel-art office."
            }
            Row::Timers => {
                "On: breaking-news crises give you a countdown to decide. Off: \
                 take as long as you like."
            }
            Row::Colours => {
                "Standard, Colour-blind (safe for red-green colour blindness) or \
                 High contrast."
            }
            Row::ReducedMotion => "On: less animation, fading and movement on screen.",
            Row::Font => {
                "The font for running text: Hyperlegible, or OpenDyslexic for \
                 readers with dyslexia."
            }
            Row::LineSpacing => "More space between lines of running text.",
            Row::Subjects => {
                "The game deals with grief, violence and illness. Choose the subjects \
                 you would rather not meet, and your next new game leaves them out."
            }
            Row::Subject(_) => "",
            Row::Bind(_) => "Press Enter or click, then press the key you want for this.",
            Row::ResetKeys => "Puts every key back to how the game came.",
            Row::SharePlay => {
                "On: sends anonymous details of how games go, to balance the game. \
                 Totals across all players appear on the game's website. \
                 \"Exactly what we collect\" lists every field."
            }
            Row::SendCrashes => "On: sends a report if the game crashes, so it can be fixed.",
            Row::InstallId => {
                "A random ID for this copy of the game, not tied to you. It groups \
                 your reports together."
            }
            Row::ResetId => {
                "Gives this copy a new random ID, so new reports aren't linked to old ones."
            }
            Row::DeleteData => "Asks us to delete everything sent under this copy's ID.",
            Row::WhatsSent => "Shows the reports this copy has queued or sent.",
            Row::WhatWeCollect => "Opens the full list of what may be sent, and why.",
        }
    }
}

/// What a row shows on its right.
enum Value {
    Toggle(bool),
    /// Whether a subject is left out.
    Skipped(bool),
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
        let rows = self.options_rows();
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
                    .position(|t| *t == self.options.tab.on_strip())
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

        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let frame = px.frame();
        let modal = egui::Modal::new(egui::Id::unique("options-window"))
            .backdrop_color(crate::style::scrim())
            .frame(frame)
            .show(ctx, |ui| {
                // Narrow screens (large UI scale) squeeze both columns.
                let room = ui.ctx().content_rect().width() - 80.0;
                let full = (WIDTH + INFO_GAP + INFO_W).min(room);
                let info_w = (full * 0.3).clamp(INFO_MIN_W, INFO_W);
                let rows_w = full - INFO_GAP - info_w;
                ui.set_width(full);
                ui.vertical_centered(|ui| {
                    plaque(ui, "OPTIONS");
                });
                ui.add_space(12.0);

                // The tab strip.
                let (strip, _) = ui.allocate_exact_size(vec2(full, 34.0), Sense::hover());
                // Each tab is as wide as its label plus the same padding
                // as the others, so "Gameplay" isn't squeezed (#314).
                let text_w = Tab::ALL.map(|t| {
                    ui.painter()
                        .layout_no_wrap(
                            t.label().to_string(),
                            Type::Label.font(),
                            palette().parchment,
                        )
                        .size()
                        .x
                });
                let mut x = strip.left();
                for (n, (tab, w)) in Tab::ALL
                    .into_iter()
                    .zip(tab_widths(&text_w, full, TAB_GAP))
                    .enumerate()
                {
                    let r = Rect::from_min_size(pos2(x, strip.top()), vec2(w, strip.height()));
                    x += w + TAB_GAP;
                    let resp = ui.interact(r, ui.scope_id().with(("tab", n)), Sense::click());
                    if resp.clicked() {
                        tab_to = Some(tab);
                    }
                    let current = tab == self.options.tab.on_strip();
                    let lit = resp.hovered() || (current && self.options.focus == 0);
                    crate::style::tab_button(ui.painter(), r, tab.label(), current, lit);
                }
                ui.add_space(14.0);

                // As tall as the rows: each is ROW high, then 6 and the item gap.
                let n = rows.len().max(INFO_MIN_ROWS) as f32;
                let info_h = n * ROW + (n - 1.0) * (6.0 + ui.spacing().item_spacing.y);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = INFO_GAP;
                    ui.vertical(|ui| {
                        ui.set_width(rows_w);
                        for (n, &row) in rows.iter().enumerate() {
                            let value = self.option_value(row);
                            let enabled = row != Row::Resolution
                                || self.settings.window == WindowMode::Windowed;
                            let focused = self.options.focus == n + 1;
                            let (label, _) = self.row_text(row);
                            let resp = option_row(ui, label, &value, focused, enabled);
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
                    });
                    // What the focused row does; the tab's summary otherwise.
                    let (title, about) = match self.options.focus.checked_sub(1) {
                        Some(n) if n < rows.len() => self.row_text(rows[n]),
                        _ => (self.options.tab.label(), self.options.tab.about()),
                    };
                    info_panel(ui, title, about, vec2(info_w, info_h));
                });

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
                let resp = crate::style::back_button(ui, self.options.focus == last);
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
        back && self.options.leave()
    }

    /// The rows of the tab showing: as many subjects as the content has.
    fn options_rows(&self) -> &'static [Row] {
        let rows = self.options.tab.rows();
        let subjects = self.content.as_ref().map_or(0, |c| c.world.subjects.len());
        match self.options.tab {
            Tab::Subjects => &rows[..subjects.min(rows.len())],
            _ => rows,
        }
    }

    fn subject(&self, n: usize) -> Option<&sim::SubjectDef> {
        self.content.as_ref()?.world.subjects.get(n)
    }

    /// A row's label, and what the info panel says about it.
    fn row_text(&self, row: Row) -> (&str, &str) {
        match row {
            Row::Subject(n) => self.subject(n).map_or(("", ""), |s| (&s.name, &s.about)),
            _ => (row.label(), row.about()),
        }
    }

    fn option_value(&self, row: Row) -> Value {
        let s = &self.settings;
        let v = &self.view;
        match row {
            Row::Window => Value::Choice(s.window.label().into()),
            Row::Resolution => Value::Choice(format!("{} x {}", s.resolution[0], s.resolution[1])),
            Row::UiScale => Value::Choice(format!("{}%", s.ui_scale)),
            Row::Vsync => Value::Toggle(s.vsync),
            Row::TitleBuilding => Value::Choice(s.title_building.label().into()),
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
            Row::Subjects => Value::Button(match s.skip_subjects.is_empty() {
                true => "None",
                false => "Some",
            }),
            Row::Subject(n) => {
                let id = self.subject(n).map(|d| &d.id);
                Value::Skipped(id.is_some_and(|id| s.skip_subjects.contains(id)))
            }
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
        let subject = match row {
            Row::Subject(n) => self.subject(n).map(|d| d.id.clone()),
            _ => None,
        };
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
            Row::TitleBuilding => {
                s.title_building = cycle(&TitleBuilding::ALL, s.title_building, up, wrap);
            }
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
            Row::Subjects => {
                if wrap {
                    self.options.tab = Tab::Subjects;
                    self.options.focus = 1;
                }
                return;
            }
            Row::Subject(_) => {
                let Some(id) = subject else { return };
                if !s.skip_subjects.remove(&id) {
                    s.skip_subjects.insert(id);
                }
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
    use crate::style::{Menu, menu_look};
    let look = menu_look(if on { Menu::Lit } else { Menu::Rest });
    let (fill, border) = (look.fill, look.border);
    let ink = match (enabled, on) {
        (false, _) => palette().muted,
        (true, true) => palette().gold,
        (true, false) => palette().parchment,
    };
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
            Rect::from_center_size(m, Vec2::splat(8.0)),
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
    let area = value_rect(rect);
    match value {
        Value::Toggle(v) | Value::Skipped(v) => {
            let (word, col) = match (value, v) {
                (Value::Skipped(_), true) => ("SKIPPED", palette().gold),
                (Value::Skipped(_), false) => ("SHOWN", palette().muted),
                (_, true) => ("ON", palette().good),
                (_, false) => ("OFF", palette().muted),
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
            let arrows = if enabled && on {
                palette().gold
            } else {
                palette().muted
            };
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
                if enabled {
                    palette().parchment
                } else {
                    palette().muted
                },
            );
        }
        Value::Key(name, waiting) => {
            // The key as a keycap, or the prompt while waiting.
            let cap =
                Rect::from_center_size(area.center(), vec2(area.width() * 0.7, area.height()));
            let (fill, ink) = if *waiting {
                (palette().menu_lit, palette().gold)
            } else {
                (palette().menu_well, palette().parchment)
            };
            p.rect_filled(
                cap.translate(vec2(0.0, 3.0)),
                0.0,
                crate::style::drop_shadow(),
            );
            p.rect_filled(cap, 0.0, fill);
            p.rect_stroke(
                cap,
                0.0,
                egui::Stroke::new(
                    2.0,
                    if *waiting || on {
                        palette().gold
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
                if on {
                    palette().gold
                } else {
                    palette().parchment
                },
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
                        palette().gold
                    } else {
                        palette().menu_well
                    },
                );
            }
            p.text(
                pos2(area.right(), area.center().y),
                Align2::RIGHT_CENTER,
                format!("{level}"),
                Type::Label.font(),
                palette().parchment,
            );
        }
    }
    resp
}

/// The info panel to the right of the rows: the focused setting's name and
/// what it does.
fn info_panel(ui: &mut egui::Ui, title: &str, about: &str, size: Vec2) {
    let pal = palette();
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect.translate(vec2(4.0, 4.0)),
        0.0,
        crate::style::drop_shadow(),
    );
    p.rect_filled(rect, 0.0, pal.menu_well);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, pal.menu_edge),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(14.0);
    let builder = egui::UiBuilder::new()
        .max_rect(inner)
        .layout(egui::Layout::top_down(egui::Align::Min));
    ui.scope_builder(builder, |ui| {
        ui.set_width(inner.width());
        ui.label(
            egui::RichText::new(title)
                .ty(Type::Label)
                .color(palette().gold),
        );
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(about)
                    .ty(Type::Body)
                    .color(palette().parchment),
            )
            .wrap(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tabs fill the strip and every label gets the same padding (#314).
    #[test]
    fn tabs_pad_every_label_equally() {
        let text = [60.0, 140.0, 80.0];
        let w = tab_widths(&text, 480.0, 6.0);
        let total: f32 = w.iter().map(|w| w + 6.0).sum();
        assert!((total - 480.0).abs() < 0.01, "strip not filled: {total}");
        let pads: Vec<f32> = w.iter().zip(text).map(|(w, t)| w - t).collect();
        assert!(pads.iter().all(|p| (p - pads[0]).abs() < 0.01), "{pads:?}");
        assert!(pads[0] > 0.0);
        // Too little room squeezes padding to nothing, never below the label.
        assert_eq!(tab_widths(&text, 100.0, 6.0), text.to_vec());
    }

    /// Every row on every tab explains itself in the info panel (#195),
    /// briefly enough to fit it.
    #[test]
    fn every_row_and_tab_has_an_explanation() {
        let named = |r: &&Row| !matches!(r, Row::Subject(_)); // the validator has those
        for tab in Tab::ALL.into_iter().chain([Tab::Subjects]) {
            assert!(!tab.about().is_empty(), "{:?} has no summary", tab);
            for row in tab.rows().iter().filter(named) {
                let about = row.about();
                assert!(!about.is_empty(), "{} has no explanation", row.label());
                assert!(
                    about.len() <= 160,
                    "{} explanation is too long",
                    row.label()
                );
            }
        }
    }

    /// Back from the subjects goes to the row that opened them (#625).
    #[test]
    fn the_subjects_page_leads_back_to_access() {
        let mut o = OptionsState {
            tab: Tab::Subjects,
            focus: 3,
            ..Default::default()
        };
        assert!(!o.leave());
        assert!(o.tab == Tab::Access);
        assert!(Tab::Access.rows()[o.focus - 1] == Row::Subjects);
        assert!(o.leave());
        assert_eq!(Tab::parse("subjects"), Some(Tab::Subjects));
    }
}
