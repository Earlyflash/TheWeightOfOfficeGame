//! The credits page, opened from the title menu (#64). The words live in
//! `content/credits.toml`; the simulation never sees them.

use crate::LeaderApp;
use crate::fit::ShowFit;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::{Kind, Pixel, plaque};
use eframe::egui::{self, Key, RichText};
use serde::Deserialize;
use std::path::Path;

const FILE: &str = "credits.toml";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Section {
    pub title: String,
    pub names: Vec<String>,
    /// An optional line under the names, e.g. a licence.
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Credits {
    #[serde(default)]
    pub section: Vec<Section>,
}

impl Credits {
    // lang-ok: errors in the file, for whoever edits it
    pub(crate) fn from_toml(text: &str) -> Result<Self, String> {
        let c: Credits = toml::from_str(text).map_err(|e| e.to_string())?;
        for (n, s) in c.section.iter().enumerate() {
            if s.title.trim().is_empty() {
                return Err(format!("section {}: no title", n + 1));
            }
            if s.names.is_empty() || s.names.iter().any(|n| n.trim().is_empty()) {
                return Err(format!("section {:?}: names must not be empty", s.title));
            }
        }
        Ok(c)
    }

    /// The credits in the content folder, or none (the page says so).
    pub(crate) fn load(dir: Option<&Path>) -> Self {
        let Some(text) = dir.and_then(|d| std::fs::read_to_string(d.join(FILE)).ok()) else {
            return Credits::default();
        };
        Credits::from_toml(&text).unwrap_or_else(|e| {
            eprintln!("{FILE}: {e}; no credits this time");
            Credits::default()
        })
    }
}

/// The credits card's width: two columns of sections side by side.
const WIDTH: f32 = 760.0;

impl LeaderApp {
    /// The credits card, in the title scene's pixel frame. Its sections sit
    /// in two columns so it fits without scrolling (#173). Returns true when
    /// it should close.
    pub(crate) fn credits_window(&mut self, ctx: &egui::Context) -> bool {
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let px = Pixel::new(Kind::Panel).fill(palette().night).margin(20);
        let modal = egui::Modal::new(egui::Id::unique("credits-card"))
            .backdrop_color(crate::style::scrim())
            .frame(px.frame())
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.vertical_centered(|ui| plaque(ui, lang::t("credits.title")));
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() - 190.0)
                    .show_fit(ui, "credits", |ui| {
                        let sections = &self.credits.section;
                        if sections.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(lang::t("credits.none"))
                                        .color(palette().parchment),
                                );
                            });
                        }
                        let half = sections.len().div_ceil(2);
                        ui.columns(2, |cols| {
                            for (i, (col, part)) in cols
                                .iter_mut()
                                .zip(sections.chunks(half.max(1)))
                                .enumerate()
                            {
                                col.vertical_centered(|ui| {
                                    for s in part {
                                        section(ui, s);
                                    }
                                    // The version closes the first column,
                                    // which has room to spare, rather than
                                    // a row under both (#289).
                                    if i == 0 {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(crate::crash::VERSION)
                                                .ty(Type::Caption)
                                                .color(palette().muted),
                                        );
                                    }
                                });
                            }
                        });
                    });
                ui.add_space(8.0);
                close |= crate::style::back_button(ui, false).clicked();
            });
        px.bevel_on(ctx, &modal.response);
        close || modal.should_close()
    }
}

/// One section: its title, its names and its note.
fn section(ui: &mut egui::Ui, s: &Section) {
    ui.label(
        RichText::new(&s.title)
            .ty(Type::Label)
            .color(palette().gold),
    );
    for name in &s.names {
        ui.add(egui::Label::new(RichText::new(name).color(palette().parchment)).wrap());
    }
    if !s.note.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(s.note.trim())
                    .ty(Type::Caption)
                    .color(palette().muted),
            )
            .wrap(),
        );
    }
    ui.add_space(12.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_credits_parse() {
        let dir = sim::find_content_dir().expect("content dir");
        let text = std::fs::read_to_string(dir.join(FILE)).expect("content/credits.toml");
        let c = Credits::from_toml(&text).unwrap();
        assert!(c.section.len() >= 2);
        // Every bundled font is credited.
        let all = c
            .section
            .iter()
            .flat_map(|s| s.names.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        for font in ["Silkscreen", "Atkinson Hyperlegible", "OpenDyslexic"] {
            assert!(all.contains(font), "{font} is not credited");
        }
    }

    #[test]
    fn empty_sections_are_refused() {
        assert!(Credits::from_toml("[[section]]\ntitle = \"x\"\nnames = []").is_err());
        assert!(Credits::from_toml("[[section]]\ntitle = \" \"\nnames = [\"a\"]").is_err());
        assert!(Credits::from_toml("[[section]]\ntitle = \"x\"\nnames = [\"a\"]").is_ok());
    }
}
