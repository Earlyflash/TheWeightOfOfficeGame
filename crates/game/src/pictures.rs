//! Dilemma pictures (#72): a small pixel-art scene at the top of each
//! dilemma card, so every event has something to look at.
//!
//! Which picture: the dilemma's own `image` if it has one, else
//! `events/<tag>.png` for the first of its tags with art, else
//! `events/default.png`. Art is 48x32 and lives in `content/events/`
//! (embedded at build time like portraits; see `assets`). Presentation
//! only: nothing here touches the simulation.

use crate::assets;
use crate::portraits::Portraits;
use eframe::egui::{self, Vec2};
use sim::content::Dilemma;

/// Native size of a dilemma picture in pixels.
pub const NATIVE: Vec2 = Vec2::new(48.0, 32.0);

/// The fallback picture for dilemmas whose tags have no art.
pub const DEFAULT: &str = "events/default.png";

/// The art key to draw for `d`, given which keys exist.
pub fn key_for(d: &Dilemma, mut exists: impl FnMut(&str) -> bool) -> String {
    d.image
        .iter()
        .cloned()
        .chain(d.tags.iter().map(|t| format!("events/{t}.png")))
        .find(|k| exists(k))
        .unwrap_or_else(|| DEFAULT.to_string())
}

/// Draws `d`'s picture at the largest whole-number scale whose width fits
/// in `max_width` points. Draws nothing if even the default is missing.
pub fn show(ui: &mut egui::Ui, portraits: &mut Portraits, d: &Dilemma, max_width: f32) {
    let ctx = ui.ctx().clone();
    let key = key_for(d, |k| portraits.texture(&ctx, k).is_some());
    let Some(tex) = portraits.texture(&ctx, &key) else {
        return;
    };
    let (rect, resp) = assets::allocate(ui, NATIVE, max_width);
    assets::paint(ui, &tex, rect, crate::style::TINT_NONE);
    resp.on_hover_text(&d.title);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    fn content_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
    }

    fn event_pngs() -> Vec<PathBuf> {
        let mut out: Vec<_> = std::fs::read_dir(content_dir().join("events"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn every_picture_is_48x32_and_embedded() {
        for path in event_pngs() {
            let bytes = std::fs::read(&path).unwrap();
            let img = assets::decode_png(&bytes).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            assert_eq!(img.size, [48, 32], "{} should be 48x32", path.display());
            let key = format!("events/{}", path.file_name().unwrap().to_string_lossy());
            assert!(assets::embedded(&key).is_some(), "{key} is not embedded");
        }
    }

    #[test]
    fn events_folder_has_no_orphans() {
        let content = sim::Content::load_dir(content_dir()).expect("content loads");
        let mut used: BTreeSet<String> = [DEFAULT.to_string()].into();
        for d in &content.dilemmas {
            used.extend(d.image.iter().cloned());
            used.extend(d.tags.iter().map(|t| format!("events/{t}.png")));
        }
        for path in event_pngs() {
            let key = format!("events/{}", path.file_name().unwrap().to_string_lossy());
            assert!(used.contains(&key), "{key} matches no dilemma tag or image");
        }
    }

    #[test]
    fn every_dilemma_gets_a_picture_and_most_get_their_own_tag() {
        let content = sim::Content::load_dir(content_dir()).expect("content loads");
        let exists = |k: &str| assets::embedded(k).is_some();
        assert!(exists(DEFAULT));
        let defaulted = content
            .dilemmas
            .iter()
            .filter(|d| key_for(d, exists) == DEFAULT)
            .count();
        // The tag set should cover the bulk of the deck.
        assert!(
            defaulted * 4 < content.dilemmas.len(),
            "{defaulted} of {} dilemmas fall back to the default picture",
            content.dilemmas.len()
        );
    }

    #[test]
    fn own_image_beats_tags_and_unknown_tags_fall_back() {
        let content = sim::Content::load_dir(content_dir()).expect("content loads");
        let mut d = content.dilemmas[0].clone();
        d.image = None;
        d.tags = vec!["nothing".into(), "economy".into()];
        let exists = |k: &str| k == "events/economy.png" || k == "events/mine.png";
        assert_eq!(key_for(&d, exists), "events/economy.png");
        d.image = Some("events/mine.png".into());
        assert_eq!(key_for(&d, exists), "events/mine.png");
        d.tags.clear();
        d.image = None;
        assert_eq!(key_for(&d, exists), DEFAULT);
    }
}
