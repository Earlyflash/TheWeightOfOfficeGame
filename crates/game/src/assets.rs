//! Shared pixel-art plumbing: every PNG the front-end draws goes through
//! here, so all art loads, filters and scales the same way.
//!
//! - **Loading.** Art is looked up by key, e.g. `portraits/finance.png`.
//!   A file at `content/<key>` wins (so players and modders can replace
//!   art); otherwise the copy embedded in the binary at build time is used
//!   (see `build.rs`). Missing art returns `None` and callers draw a
//!   stand-in.
//! - **Filtering.** Always nearest-neighbour: no blurry pixels.
//! - **Scaling.** Art is drawn at whole-number multiples of its native size
//!   in *physical* pixels, and snapped to the physical pixel grid, so it
//!   stays crisp at any UI scale or hi-DPI factor (100%, 150%, 200%, ...).
//!
//! The rules are written up for artists in `docs/ART.md`. Presentation
//! only: nothing here touches the simulation.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, TextureHandle, TextureOptions, Vec2};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

/// The embedded bytes for `key`, if the build found such a file.
pub fn embedded(key: &str) -> Option<&'static [u8]> {
    EMBEDDED
        .binary_search_by(|(k, _)| k.cmp(&key))
        .ok()
        .map(|i| EMBEDDED[i].1)
}

/// Loads and caches art as GPU textures.
pub struct Art {
    content_dir: Option<PathBuf>,
    /// Pictures from player packs (#628): their key, and the file.
    packs: BTreeMap<String, PathBuf>,
    /// `None` = looked for it and there is no usable image.
    cache: BTreeMap<String, Option<TextureHandle>>,
}

impl Art {
    pub fn new(content_dir: Option<&Path>) -> Self {
        Self {
            content_dir: content_dir.map(Path::to_path_buf),
            packs: BTreeMap::new(),
            cache: BTreeMap::new(),
        }
    }

    /// Use these pictures from player packs, and forget any from before:
    /// the files may have changed.
    pub fn set_packs(&mut self, packs: BTreeMap<String, PathBuf>) {
        for key in self.packs.keys().chain(packs.keys()) {
            self.cache.remove(key);
        }
        self.packs = packs;
    }

    /// Decodes `key` from disk or the embedded copy.
    pub fn image(&self, key: &str) -> Option<egui::ColorImage> {
        let shipped = || self.content_dir.as_ref().map(|d| d.join(key));
        if let Some(path) = self.packs.get(key).cloned().or_else(shipped)
            && path.is_file()
        {
            match std::fs::read(&path)
                .map_err(Into::into)
                .and_then(|b| decode_png(&b))
            {
                Ok(img) => return Some(img),
                Err(e) => eprintln!("art {}: {e}", path.display()),
            }
        }
        match decode_png(embedded(key)?) {
            Ok(img) => Some(img),
            Err(e) => {
                eprintln!("embedded art {key}: {e}");
                None
            }
        }
    }

    /// The texture for `key`, loaded once with nearest-neighbour filtering.
    pub fn texture(&mut self, ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
        if let Some(t) = self.cache.get(key) {
            return t.clone();
        }
        let tex = self
            .image(key)
            .map(|img| ctx.load_texture(key, img, TextureOptions::NEAREST));
        self.cache.insert(key.to_string(), tex.clone());
        tex
    }
}

/// The largest whole number of physical pixels per art pixel such that
/// `native` art pixels fit in `max_points` (never below 1).
pub fn whole_scale(native: f32, max_points: f32, ppp: f32) -> f32 {
    ((max_points * ppp) / native).floor().max(1.0)
}

/// The smallest whole number of physical pixels per art pixel such that a
/// `base`-sized canvas covers all of `screen` (edges are cropped rather
/// than letterboxed). Used for full-window scenes.
pub fn cover_scale(screen: Vec2, base: Vec2, ppp: f32) -> f32 {
    (screen.x * ppp / base.x)
        .max(screen.y * ppp / base.y)
        .ceil()
        .max(1.0)
}

/// Rounds a point to the nearest physical pixel.
pub fn snap(p: Pos2, ppp: f32) -> Pos2 {
    egui::pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp)
}

/// Allocates space for `native`-pixel art drawn at the largest whole-number
/// scale that fits in `max_points`, snapped to the pixel grid. Returns the
/// rect to paint into and the hover response.
pub fn allocate(ui: &mut egui::Ui, native: Vec2, max_points: f32) -> (Rect, egui::Response) {
    let ppp = ui.ctx().pixels_per_point();
    let scale = whole_scale(native.x.max(native.y), max_points, ppp);
    let size = native * scale / ppp;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    (Rect::from_min_size(snap(rect.min, ppp), size), resp)
}

/// Paints a whole texture into `rect`, tinted.
pub fn paint(ui: &egui::Ui, tex: &TextureHandle, rect: Rect, tint: Color32) {
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), rect, uv, tint);
}

/// Decodes a PNG into an egui image (any 8-bit colour type).
pub fn decode_png(bytes: &[u8]) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = dec.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?]; // lang-ok: a log line
    let info = reader.next_frame(&mut buf)?;
    let bytes = &buf[..info.buffer_size()];
    let size = [info.width as usize, info.height as usize];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::GrayscaleAlpha => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[l, a]| [l, l, l, a])
            .collect(),
        other => return Err(format!("unsupported colour type {other:?}").into()), // lang-ok: a log line
    };
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_list_is_sorted_and_unique() {
        assert!(EMBEDDED.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn every_embedded_file_decodes() {
        for (key, bytes) in EMBEDDED {
            decode_png(bytes).unwrap_or_else(|e| panic!("{key}: {e}"));
        }
    }

    #[test]
    fn whole_scale_is_an_integer_number_of_physical_pixels() {
        // 32px art in a 96-point box at 100%, 150% and 200% UI scale.
        assert_eq!(whole_scale(32.0, 96.0, 1.0), 3.0);
        assert_eq!(whole_scale(32.0, 96.0, 1.5), 4.0);
        assert_eq!(whole_scale(32.0, 96.0, 2.0), 6.0);
        // Too small a box still draws at 1x rather than vanishing.
        assert_eq!(whole_scale(32.0, 8.0, 1.0), 1.0);
    }

    #[test]
    fn cover_scale_covers_the_screen() {
        let base = Vec2::new(320.0, 180.0);
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for screen in [Vec2::new(1320.0, 820.0), Vec2::new(1000.0, 640.0)] {
                let s = cover_scale(screen, base, ppp);
                assert_eq!(s.fract(), 0.0);
                assert!(base.x * s >= screen.x * ppp && base.y * s >= screen.y * ppp);
            }
        }
    }

    #[test]
    fn snap_lands_on_physical_pixels() {
        let p = snap(egui::pos2(10.3, 7.77), 1.5);
        assert_eq!((p.x * 1.5).fract(), 0.0);
        assert_eq!((p.y * 1.5).fract(), 0.0);
    }

    #[test]
    fn content_folder_overrides_embedded_art() {
        let dir = std::env::temp_dir().join(format!("leader-art-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("portraits")).unwrap();
        // A 1x1 opaque red PNG.
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 1, 1);
            enc.set_color(png::ColorType::Rgba);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255, 0, 0, 255]).unwrap();
        }
        std::fs::write(dir.join("portraits/finance.png"), &png).unwrap();
        let art = Art::new(Some(&dir));
        assert_eq!(art.image("portraits/finance.png").unwrap().size, [1, 1]);
        // Without the override the embedded 32x32 portrait is used.
        let art = Art::new(None);
        assert_eq!(art.image("portraits/finance.png").unwrap().size, [32, 32]);
        assert!(art.image("portraits/nobody.png").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
