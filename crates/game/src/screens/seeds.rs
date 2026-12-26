//! "Play a seed" (#83), opened from the title menu: today's challenge, or a
//! seed someone gave you. Both lead on to the usual screens before a game.

use super::title::{long_date, menu_button};
use crate::LeaderApp;
use crate::keys::{self, Action};
use crate::seeds::{self, Pick};
use crate::style::{Type, TypeExt, palette, section_text};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Key, RichText, vec2};

const WIDTH: f32 = 640.0;
/// Digits in the largest seed there is.
const MAX_DIGITS: usize = 20;

/// What has been typed, and whether the keys are on that half of the card.
#[derive(Clone, Debug, Default)]
pub(crate) struct SeedsState {
    text: String,
    typing: bool,
}

/// What to do once the card has been shown.
pub(super) enum SeedsChoice {
    Stay,
    Close,
    Play(Pick),
}

impl LeaderApp {
    /// The "Play a seed" card.
    pub(super) fn seeds_window(&mut self, ctx: &egui::Context, t: f32) -> SeedsChoice {
        let (Some(c), Some(state)) = (self.content.clone(), self.title.seeds.as_mut()) else {
            return SeedsChoice::Close;
        };
        let pick = Pick::today();
        let date = pick.daily.clone().unwrap_or_default();
        let best = self.profile.daily.get(&date).copied();

        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let keys = keys::bindings(ctx);
        let confirm = ctx.input(|i| {
            if keys.pressed(i, Action::Down) || keys.pressed(i, Action::Up) {
                state.typing = !state.typing;
            }
            keys.pressed(i, Action::Confirm)
        });
        let mut today = confirm && !state.typing;
        let mut typed = confirm && state.typing;

        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("seeds-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                let body = |ui: &mut egui::Ui, text: String| {
                    let text = RichText::new(text).ty(Type::Body);
                    ui.label(text.color(palette().parchment));
                };
                ui.set_width(WIDTH.min(ctx.content_rect().width() - 80.0));
                ui.vertical_centered(|ui| plaque(ui, "PLAY A SEED"));
                ui.add_space(10.0);
                body(
                    ui,
                    "Every game grows from a number, its seed. The same start and seed \
                     give everyone the same country, without your unlocks, and the \
                     same choices lead to the same end."
                        .into(),
                );
                let width = ui.available_width();

                ui.add_space(14.0);
                ui.label(section_text("Today's challenge"));
                ui.add_space(4.0);
                let start = c.scenarios.get(seeds::daily_start(&c));
                let from = start.map_or(String::new(), |s| format!(", starting with \"{}\"", s.name));
                let day = long_date(&date).unwrap_or_else(|| date.clone());
                body(
                    ui,
                    format!(
                        "{day}: everyone gets the same country{from}. A new one comes at midnight UTC."
                    ),
                );
                let best = match best {
                    None => "Not played yet".to_string(),
                    Some(None) => "Started, but not finished yet".to_string(),
                    Some(Some(n)) => format!("Your best score today: {n}"),
                };
                ui.label(RichText::new(best).ty(Type::Body).color(palette().gold));
                ui.add_space(6.0);
                today |= menu_button(ui, "Play today's challenge", width, !state.typing, false, t)
                    .clicked();

                ui.add_space(18.0);
                ui.label(section_text("Enter a seed"));
                ui.add_space(4.0);
                let edit = egui::TextEdit::singleline(&mut state.text)
                    .font(Type::Body.font())
                    .text_color(palette().parchment)
                    .hint_text("The number from someone's game-over card")
                    .margin(egui::Margin::symmetric(10, 6))
                    .min_size(vec2(width, 36.0))
                    .desired_width(width)
                    .char_limit(MAX_DIGITS);
                let field = ui.add(edit);
                if field.changed() {
                    state.text.retain(|ch| ch.is_ascii_digit());
                }
                if field.clicked() {
                    state.typing = true;
                }
                match (state.typing, field.has_focus()) {
                    (true, false) => field.request_focus(),
                    (false, true) => field.surrender_focus(),
                    _ => {}
                }
                ui.add_space(8.0);
                let ready = state.text.parse::<u64>().is_ok();
                ui.add_enabled_ui(ready, |ui| {
                    let lit = state.typing && ready;
                    typed |=
                        menu_button(ui, "Next: choose your start", width, lit, false, t).clicked();
                });

                ui.add_space(14.0);
                let small = |ui: &mut egui::Ui, text: String| {
                    ui.label(RichText::new(text).ty(Type::Caption).color(palette().muted));
                };
                small(
                    ui,
                    "Your score is the terms you serve times your final share of the vote, \
                     times ten. To compare, play the same version of the game."
                        .into(),
                );
                ui.add_space(8.0);
                close |= crate::style::back_button(ui, false).clicked();
                ui.add_space(6.0);
                use crate::pad::{Prompt, prompt};
                ui.vertical_centered(|ui| {
                    small(
                        ui,
                        format!(
                            "{} to choose, {} to go on, {} to go back",
                            prompt(ctx, Prompt::Move),
                            prompt(ctx, Prompt::Confirm),
                            prompt(ctx, Prompt::Back)
                        ),
                    );
                });
            });
        px.bevel_on(ctx, &modal.response);
        // No scroll area here, so tell the UI walk if it spills.
        let spill = modal.response.rect.height() - ctx.content_rect().height();
        crate::fit::note("play a seed", spill);

        if today {
            return SeedsChoice::Play(pick);
        }
        if typed && let Ok(seed) = state.text.parse() {
            return SeedsChoice::Play(Pick { seed, daily: None });
        }
        if close || modal.should_close() {
            return SeedsChoice::Close;
        }
        SeedsChoice::Stay
    }

    /// On from the card: the challenge has its own start, so only the
    /// leader is left to choose; for any other seed the start is yours too.
    pub(super) fn play_seed(&mut self, pick: Pick) {
        let Some(c) = &self.content else { return };
        let choose = pick.daily.is_none() && !c.scenarios.is_empty();
        if !choose {
            self.title.scenario = seeds::daily_start(c);
        }
        self.title.pick = Some(pick);
        self.title.seeds = None;
        if choose {
            self.title.choosing = true;
        } else {
            self.open_leader();
        }
    }
}
