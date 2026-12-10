//! The first-game guide (#60): short, skippable notes during a player's
//! first three quarters, each pointing at one thing, and the "How to play"
//! page on the title screen. The words live in `content/guide.toml`.

use super::title_scene::{GOLD, NIGHT, PARCHMENT};
use crate::fit::ShowFit;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::{Kind, Pixel, plaque};
use crate::{LeaderApp, Screen};
use eframe::egui::{self, Align2, Key, RichText, vec2};
use serde::Deserialize;
use std::path::Path;

const FILE: &str = "guide.toml";

/// The guide notes are kept to the first three quarters.
pub(crate) const LAST_TURN: u32 = 2;

/// What a note points at; it decides where on screen the note sits.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Point {
    Meters,
    Factions,
    Ministers,
    Vote,
    Chronicle,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Step {
    /// The quarter (0-based) from which this note may show.
    pub turn: u32,
    pub point: Point,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Section {
    pub heading: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Guide {
    #[serde(default)]
    pub step: Vec<Step>,
    #[serde(default)]
    pub how_to_play: Vec<Section>,
}

impl Guide {
    pub(crate) fn from_toml(text: &str) -> Result<Self, String> {
        let g: Guide = toml::from_str(text).map_err(|e| e.to_string())?;
        g.check()?;
        Ok(g)
    }

    /// The guide in the content folder, or an empty one (no notes, no page)
    /// if it is missing or broken.
    pub(crate) fn load(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else {
            return Guide::default();
        };
        match std::fs::read_to_string(dir.join(FILE)) {
            Ok(text) => Guide::from_toml(&text).unwrap_or_else(|e| {
                eprintln!("{FILE}: {e}; no guide this time");
                Guide::default()
            }),
            Err(_) => Guide::default(),
        }
    }

    /// Notes in turn order, within the first three quarters, all with words.
    fn check(&self) -> Result<(), String> {
        for (n, s) in self.step.iter().enumerate() {
            if s.turn > LAST_TURN {
                return Err(format!(
                    "step {}: turn {} is after quarter {}",
                    n + 1,
                    s.turn,
                    LAST_TURN + 1
                ));
            }
            if n > 0 && s.turn < self.step[n - 1].turn {
                return Err(format!("step {}: steps must be in turn order", n + 1));
            }
            if s.title.trim().is_empty() || s.text.trim().is_empty() {
                return Err(format!("step {}: needs a title and text", n + 1));
            }
        }
        for (n, s) in self.how_to_play.iter().enumerate() {
            if s.heading.trim().is_empty() || s.text.trim().is_empty() {
                return Err(format!("how_to_play {}: needs a heading and text", n + 1));
            }
        }
        Ok(())
    }
}

/// Where the player is in the guide during this run.
#[derive(Default)]
pub(crate) struct GuideState {
    /// Whether the guide runs this game.
    pub(crate) on: bool,
    /// The next note to show.
    pub(crate) step: usize,
}

impl LeaderApp {
    /// Start the guide for a game if the player hasn't seen it (automated
    /// runs only with `--guide`).
    pub(crate) fn start_guide(&mut self) {
        let wanted = match self.args.guide {
            Some(_) => true,
            None => !self.args.automated() && !self.settings.guide_seen,
        };
        self.guide_state = GuideState {
            on: wanted && !self.guide.step.is_empty(),
            step: self.args.guide.unwrap_or(0),
        };
    }

    /// The current note, if one is due, over the game screen.
    pub(crate) fn guide_note(&mut self, ctx: &egui::Context) {
        if !self.guide_state.on || !matches!(self.screen, Screen::Playing) {
            return;
        }
        let Some(game) = &self.game else {
            return;
        };
        let turn = game.state.turn;
        let total = self.guide.step.len();
        // Past the first three quarters (say, a continued game): done.
        let Some(step) = self.guide.step.get(self.guide_state.step).cloned() else {
            self.finish_guide();
            return;
        };
        if turn > LAST_TURN {
            self.finish_guide();
            return;
        }
        if step.turn > turn {
            return;
        }
        let screen = ctx.content_rect();
        // Placed over the cabinet room's edges, clear of the dilemma's
        // words and options.
        let (pivot, pos) = match step.point {
            Point::Meters => (Align2::LEFT_TOP, screen.left_top() + vec2(262.0, 240.0)),
            Point::Factions => (Align2::LEFT_TOP, screen.left_top() + vec2(262.0, 300.0)),
            Point::Ministers => (Align2::RIGHT_TOP, screen.right_top() + vec2(-16.0, 240.0)),
            Point::Vote | Point::Chronicle => {
                (Align2::RIGHT_TOP, screen.right_top() + vec2(-16.0, 56.0))
            }
        };
        let pointer = match step.point {
            Point::Meters | Point::Factions => "< ",
            Point::Vote | Point::Chronicle => "^ ",
            Point::Ministers => "v ",
        };
        let (mut next, mut skip) = (false, false);
        egui::Area::new(egui::Id::unique("first-game-guide"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Pixel::new(Kind::Panel)
                    .fill(crate::style::veil(crate::style::palette().night, 240))
                    .margin(12)
                    .show(ui, |ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{pointer}{}", step.title))
                                    .ty(Type::Label)
                                    .strong()
                                    .color(GOLD),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} of {total}",
                                            self.guide_state.step + 1
                                        ))
                                        .ty(Type::Caption)
                                        .color(palette().muted),
                                    );
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(step.text.trim()).color(PARCHMENT));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            next = ui.add(crate::style::button("Got it")).clicked();
                            skip = ui
                                .add(crate::style::button("Skip the guide"))
                                .on_hover_text("Turn the guide off. It won't come back.")
                                .clicked();
                        });
                    });
            });
        if self.args.screenshot.is_some() {
            return;
        }
        if skip {
            self.finish_guide();
        } else if next {
            self.advance_guide();
        }
    }

    /// Whether a guide note is on screen now (so Enter means "Got it").
    pub(crate) fn guide_due(&self) -> bool {
        let Some(game) = &self.game else {
            return false;
        };
        let turn = game.state.turn;
        self.guide_state.on
            && matches!(self.screen, Screen::Playing)
            && turn <= LAST_TURN
            && self
                .guide
                .step
                .get(self.guide_state.step)
                .is_some_and(|s| s.turn <= turn)
    }

    /// "Got it": on to the next note, or the guide is done.
    pub(crate) fn advance_guide(&mut self) {
        self.guide_state.step += 1;
        if self.guide_state.step >= self.guide.step.len() {
            self.finish_guide();
        }
    }

    /// The guide is over (finished or skipped): it won't come back.
    fn finish_guide(&mut self) {
        self.guide_state.on = false;
        if !self.settings.guide_seen {
            self.settings.guide_seen = true;
            self.store_settings();
        }
    }

    /// The "How to play" page from the title screen, in the title scene's
    /// pixel frame, wide enough to fit without scrolling (#173). Returns true
    /// when the player closes it.
    pub(crate) fn how_to_play_window(&mut self, ctx: &egui::Context) -> bool {
        const WIDTH: f32 = 720.0;
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let px = Pixel::new(Kind::Panel).fill(NIGHT).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("how-to-play-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.vertical_centered(|ui| plaque(ui, "HOW TO PLAY"));
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() - 170.0)
                    .show_fit(ui, "how to play", |ui| {
                        ui.set_width(WIDTH - 16.0);
                        for (n, s) in self.guide.how_to_play.iter().enumerate() {
                            if n > 0 {
                                ui.add_space(10.0);
                            }
                            ui.label(
                                RichText::new(&s.heading)
                                    .ty(Type::Label)
                                    .strong()
                                    .color(GOLD),
                            );
                            ui.label(RichText::new(s.text.trim()).color(PARCHMENT));
                        }
                    });
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    close |= ui.add(crate::style::button("Back")).clicked();
                });
            });
        px.bevel_on(ctx, &modal.response);
        close || modal.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_guide_parses_and_fits_three_quarters() {
        let dir = sim::find_content_dir().expect("content dir");
        let text = std::fs::read_to_string(dir.join(FILE)).expect("content/guide.toml");
        let g = Guide::from_toml(&text).unwrap();
        assert!(g.step.len() >= 4, "a note for each of the main things");
        assert!(!g.how_to_play.is_empty());
        for p in [
            Point::Meters,
            Point::Ministers,
            Point::Vote,
            Point::Chronicle,
        ] {
            assert!(g.step.iter().any(|s| s.point == p), "no note on {p:?}");
        }
    }

    #[test]
    fn rejects_late_or_unordered_or_empty_steps() {
        let late = "[[step]]\nturn = 3\npoint = \"meters\"\ntitle = \"a\"\ntext = \"b\"\n";
        assert!(Guide::from_toml(late).is_err());
        let unordered = "[[step]]\nturn = 1\npoint = \"meters\"\ntitle = \"a\"\ntext = \"b\"\n\
                         [[step]]\nturn = 0\npoint = \"vote\"\ntitle = \"a\"\ntext = \"b\"\n";
        assert!(Guide::from_toml(unordered).is_err());
        let empty = "[[step]]\nturn = 0\npoint = \"meters\"\ntitle = \" \"\ntext = \"b\"\n";
        assert!(Guide::from_toml(empty).is_err());
        let bad_point = "[[step]]\nturn = 0\npoint = \"moon\"\ntitle = \"a\"\ntext = \"b\"\n";
        assert!(Guide::from_toml(bad_point).is_err());
        assert!(Guide::load(None).step.is_empty());
    }
}
