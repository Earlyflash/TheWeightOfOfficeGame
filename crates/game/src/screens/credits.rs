//! The credits page, opened from the title menu (#64). The words live in
//! `content/credits.toml`; the simulation never sees them.

use super::title_scene::{GOLD, PARCHMENT};
use crate::LeaderApp;
use crate::fit::ShowFit;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Align2, Key, RichText, vec2};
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

impl LeaderApp {
    /// The credits window. Returns true when it should close.
    pub(crate) fn credits_window(&mut self, ctx: &egui::Context) -> bool {
        let mut open = true;
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        egui::Window::new(RichText::new("Credits").color(GOLD))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() - 160.0)
                    .show_fit(ui, "credits", |ui| {
                        ui.vertical_centered(|ui| {
                            if self.credits.section.is_empty() {
                                ui.label(RichText::new("No credits found.").color(PARCHMENT));
                            }
                            for s in &self.credits.section {
                                ui.label(RichText::new(&s.title).ty(Type::Label).color(GOLD));
                                for name in &s.names {
                                    ui.label(RichText::new(name).color(PARCHMENT));
                                }
                                if !s.note.is_empty() {
                                    ui.label(
                                        RichText::new(s.note.trim())
                                            .ty(Type::Caption)
                                            .color(palette().muted),
                                    );
                                }
                                ui.add_space(12.0);
                            }
                            ui.label(
                                RichText::new(crate::crash::VERSION)
                                    .ty(Type::Caption)
                                    .color(palette().muted),
                            );
                        });
                    });
                ui.add_space(4.0);
                close |= ui.add(crate::style::button("Back")).clicked();
            });
        close || !open
    }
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
