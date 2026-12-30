//! Minister portraits: small pixel-art PNGs, drawn crisply at whole-number
//! scales, with a generated stand-in when an advisor has no art yet.
//!
//! Portraits are found by convention, `content/portraits/<advisor id>.png`,
//! so adding or replacing art needs no code or schema change. The build
//! also embeds them (see `assets`), so a missing file still draws. This is
//! presentation only: nothing here touches the simulation.

use crate::assets::{self, Art};
use crate::style::palette;
use eframe::egui::{self, Color32, Rect, Vec2};
use std::path::Path;

/// Native size of a portrait in pixels. Art is drawn at this size and
/// scaled up by whole numbers.
pub const NATIVE: u32 = 32;

/// Width of the figure inside a portrait, in art pixels: every portrait
/// leaves its outer columns clear, so a row of seated ministers can size
/// their heads by what is drawn rather than by the whole square (#391).
pub const FIGURE: u32 = 28;

/// The art key for an advisor's portrait.
pub fn key(id: &str) -> String {
    format!("portraits/{id}.png")
}

pub struct Portraits {
    art: Art,
}

impl Portraits {
    pub fn new(content_dir: Option<&Path>) -> Self {
        Self {
            art: Art::new(content_dir),
        }
    }

    /// Draws `id`'s portrait at the largest whole-number scale that fits in
    /// `max_points`, so pixels stay square and sharp. `faded` greys it out
    /// (e.g. after a resignation).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        name: &str,
        max_points: f32,
        faded: bool,
    ) -> egui::Response {
        let (rect, resp) = assets::allocate(ui, Vec2::splat(NATIVE as f32), max_points);
        let tint = if faded {
            crate::style::TINT_GONE
        } else {
            crate::style::TINT_NONE
        };
        self.paint(ui, rect, id, name, tint);
        resp.on_hover_text(name)
    }

    /// The pictures player packs bring (see [`Art::set_packs`]).
    pub fn set_packs(&mut self, art: std::collections::BTreeMap<String, std::path::PathBuf>) {
        self.art.set_packs(art);
    }

    /// Any piece of art by key (e.g. a dilemma picture), from the same
    /// cache as the portraits.
    pub fn texture(&mut self, ctx: &egui::Context, key: &str) -> Option<egui::TextureHandle> {
        self.art.texture(ctx, key)
    }

    /// Paints `id`'s portrait into `rect` (already snapped to whole-number
    /// pixels by the caller), tinted. Allocates no space.
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, id: &str, name: &str, tint: Color32) {
        match self.art.texture(ui.ctx(), &key(id)) {
            Some(tex) => assets::paint(ui, &tex, rect, tint),
            None => placeholder(ui, rect, id, name, tint != crate::style::TINT_NONE),
        }
    }
}

/// A coloured tile with initials, for advisors who have no art yet.
fn placeholder(ui: &egui::Ui, rect: Rect, id: &str, name: &str, faded: bool) {
    // FNV-1a: stable across runs and platforms, unlike the std hasher.
    let h = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    });
    let hue = (h % 360) as f32 / 360.0;
    let mut fill = crate::style::initials_tile(hue);
    if faded {
        fill = fill.gamma_multiply(0.4);
    }
    let p = ui.painter();
    p.rect_filled(rect, 0.0, fill);
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, palette().outline),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials(name),
        crate::style::pixel_font(rect.height() * 0.38),
        crate::style::palette().parchment,
    );
}

/// "Dr. Oskar Lind" → "OL"; titles ending in '.' are skipped.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| !w.ends_with('.'))
        .collect();
    match words.as_slice() {
        [] => "?".into(),
        [one] => one.chars().take(1).collect(),
        [first, .., last] => first.chars().take(1).chain(last.chars().take(1)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn content_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
    }

    /// The portrait id of everyone who can ever hold a cabinet seat (or be
    /// the player's leader): each
    /// seat's original minister and every successor in line for it, keyed
    /// the way the game looks them up.
    fn appointable() -> Vec<String> {
        let content =
            std::sync::Arc::new(sim::Content::load_dir(content_dir()).expect("content loads"));
        let game = sim::Game::new(content.clone(), 1);
        let mut ids = Vec::new();
        for a in &content.world.advisors {
            ids.push(a.id.clone());
            for i in 0..a.successors.len() {
                ids.push(game.candidate_portrait_id(&a.id, i));
            }
        }
        // And the heads offered for the player's own leader (#103).
        ids.extend(content.leader_choices.portraits.iter().cloned());
        ids
    }

    #[test]
    fn every_appointable_minister_has_a_portrait_at_native_size() {
        let dir = content_dir();
        for id in appointable() {
            let path = dir.join(key(&id));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let img =
                assets::decode_png(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(
                img.size,
                [NATIVE as usize, NATIVE as usize],
                "{} should be {NATIVE}x{NATIVE}",
                path.display()
            );
        }
    }

    /// The seats size heads by `FIGURE`, so no portrait may draw in the
    /// columns outside it: they could spill past the minister's seat.
    #[test]
    fn every_portrait_figure_fits_its_width() {
        let dir = content_dir();
        let margin = ((NATIVE - FIGURE) / 2) as usize;
        for id in appointable() {
            let path = dir.join(key(&id));
            let img = assets::decode_png(&std::fs::read(&path).unwrap()).unwrap();
            let [w, h] = img.size;
            for y in 0..h {
                for x in (0..margin).chain(w - margin..w) {
                    assert_eq!(
                        img.pixels[y * w + x].a(),
                        0,
                        "{} draws at ({x}, {y}), outside its {FIGURE}-pixel figure",
                        path.display()
                    );
                }
            }
        }
    }

    #[test]
    fn portraits_folder_has_no_orphans() {
        let dir = content_dir();
        let ids = appointable();
        for entry in std::fs::read_dir(dir.join("portraits")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "png") {
                let stem = path.file_stem().unwrap().to_string_lossy();
                assert!(
                    ids.iter().any(|id| *id == stem),
                    "{} matches no minister who can hold a seat",
                    path.display()
                );
            }
        }
    }

    /// No one in the cabinet, original or replacement, ever falls back to
    /// the initials tile: their art is in the binary even without the
    /// content folder.
    #[test]
    fn every_appointable_minister_portrait_is_embedded() {
        for id in appointable() {
            assert!(
                assets::embedded(&key(&id)).is_some(),
                "{} is not embedded in the binary",
                key(&id)
            );
        }
    }

    #[test]
    fn initials_skip_titles() {
        assert_eq!(initials("Dr. Oskar Lind"), "OL");
        assert_eq!(initials("Ines Moravec"), "IM");
        assert_eq!(initials("Cher"), "C");
        assert_eq!(initials(""), "?");
    }
}
