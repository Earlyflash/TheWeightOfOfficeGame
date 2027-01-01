//! Warnings when a meter is one typical bad decision from its fail line
//! (#218). The sim decides what is in danger (`Game::in_danger`,
//! `Game::would_sink`); this only draws it, with no numbers, so it reads
//! the same with hidden stats.

use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText, Stroke};
use sim::{Game, MeterDef};

/// The size of the warning triangle.
const WARN_ICON: f32 = 16.0;

/// A small pixel warning triangle with an exclamation mark, inline.
fn warn_icon(ui: &mut egui::Ui, color: egui::Color32) {
    super::icons::icon(ui, super::icons::Icon::Warn, color, WARN_ICON);
}

/// A red frame around a gauge or bar whose meter is in danger.
pub(crate) fn danger_outline(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect.expand(2.0),
        3.0,
        Stroke::new(2.0, palette().bad),
        egui::StrokeKind::Outside,
    );
}

/// The minister's warning for one meter in danger: their line in quotes and
/// who said it, or a plain line when the meter has none (or the minister
/// has gone and nobody holds the seat). A `brief` one is the quote's first
/// sentence alone; its tip has the rest, for when several share the panel.
pub(crate) fn danger_note(ui: &mut egui::Ui, game: &Game, m: &MeterDef, brief: bool) {
    let speaker = m
        .danger_advisor
        .as_deref()
        .filter(|a| game.in_cabinet(a) && !m.danger_text.trim().is_empty());
    let quote = m.danger_text.trim();
    let byline = speaker.map(|a| {
        let role = game.content.advisor(a).map_or("", |d| d.role.as_str());
        format!("— {}, {role}", game.minister_name(a))
    });
    let mut tip = format!(
        "{}\n\nOne more typical blow could cross the line. Options that would are marked.",
        m.fail_text.trim()
    );
    if let Some(byline) = byline.as_ref().filter(|_| brief) {
        tip = format!("“{quote}”\n{byline}\n\n{tip}");
    }
    ui.horizontal_top(|ui| {
        warn_icon(ui, palette().bad);
        ui.vertical(|ui| match &byline {
            Some(byline) => {
                let words = if brief { first_sentence(quote) } else { quote };
                ui.label(
                    RichText::new(format!("“{words}”"))
                        .ty(Type::Small)
                        .color(palette().bad),
                );
                if !brief {
                    ui.label(
                        RichText::new(byline)
                            .ty(Type::Caption)
                            .color(palette().muted),
                    );
                }
            }
            None => {
                ui.label(
                    RichText::new(format!(
                        "{} is one bad decision from bringing the government down.",
                        m.name
                    ))
                    .ty(Type::Small)
                    .color(palette().bad),
                );
            }
        });
    })
    .response
    .on_hover_text(tip);
    ui.add_space(4.0);
}

/// `text` up to the end of its first sentence.
fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |end| &text[..=end])
}

/// The warning on an option slip whose effects would cross a fail line:
/// "Could bring the government down (Treasury)", in the slip's ink.
pub(crate) struct SinkWarning {
    meters: String,
    /// Say it in fewer words, to fit beside something else on a packed slip.
    short: bool,
}

impl SinkWarning {
    /// The warning option `c` needs, if any. `spend` is the political capital
    /// set aside for it.
    pub(crate) fn new(
        game: &Game,
        c: &sim::content::Choice,
        spend: Option<sim::Spend>,
    ) -> Option<Self> {
        let sinks = game.would_sink_with(c, spend);
        let names: Vec<&str> = sinks.iter().map(|m| m.name.as_str()).collect();
        (!names.is_empty()).then(|| Self {
            meters: names.join(", "),
            short: false,
        })
    }

    fn words(&self) -> String {
        let what = if self.short { "you" } else { "the government" };
        format!("Could bring {what} down ({})", self.meters)
    }

    /// Word it to fit in `room`, in full if that fits and short if not.
    /// False, and worded in full, when neither does.
    pub(crate) fn fit(&mut self, room: f32, width: impl Fn(&Self) -> f32) -> bool {
        for short in [false, true] {
            self.short = short;
            if width(self) <= room {
                return true;
            }
        }
        self.short = false;
        false
    }

    /// How wide [`Self::show`] draws it on one line.
    pub(crate) fn width(&self, ui: &egui::Ui) -> f32 {
        let words = egui::WidgetText::from(self.text()).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            Type::Small.font(),
        );
        let ppp = ui.ctx().pixels_per_point();
        let icon = super::icons::ICON as f32 * super::icons::icon_px(WARN_ICON, ppp);
        icon + ui.spacing().item_spacing.x + words.size().x
    }

    fn text(&self) -> RichText {
        RichText::new(self.words()).ty(Type::Small).strong()
    }

    pub(crate) fn show(&self, ui: &mut egui::Ui, ink: egui::Color32) {
        ui.horizontal(|ui| {
            warn_icon(ui, ink);
            ui.label(self.text().color(ink));
        })
        .response
        .on_hover_text(
            "Your ministers warn that this would cross a line the government cannot survive.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{SinkWarning, first_sentence};

    #[test]
    fn a_brief_warning_is_its_first_sentence() {
        assert_eq!(first_sentence("No more. One hit."), "No more.");
        assert_eq!(first_sentence("Only one here."), "Only one here.");
    }

    #[test]
    fn a_warning_shortens_only_when_it_has_to() {
        let mut w = SinkWarning {
            meters: "Treasury".into(),
            short: false,
        };
        let letters = |w: &SinkWarning| w.words().len() as f32;
        let full = "Could bring the government down (Treasury)";
        assert!(w.fit(42.0, letters));
        assert_eq!(w.words(), full);
        assert!(w.fit(41.0, letters));
        assert_eq!(w.words(), "Could bring you down (Treasury)");
        assert!(!w.fit(10.0, letters));
        assert_eq!(w.words(), full);
    }
}
