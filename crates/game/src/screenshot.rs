//! `--screenshot` support: capture a frame to PNG, then close the window.

use crate::LeaderApp;
use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// `--decision-map`: the game-over card opens on the decision map.
pub(crate) static MAP_FIRST: AtomicBool = AtomicBool::new(false);

pub(crate) fn map_first() -> bool {
    MAP_FIRST.load(Ordering::Relaxed)
}

/// `--compare`: the Record page opens on the comparison with other games.
pub(crate) static COMPARE: AtomicBool = AtomicBool::new(false);

/// `--over-page`: the page the game-over card opens on, as an index into
/// [`OverPage::ALL`](crate::screens::OverPage::ALL).
pub(crate) static OVER_PAGE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn over_page() -> crate::screens::OverPage {
    use crate::screens::OverPage;
    let i = OVER_PAGE.load(Ordering::Relaxed);
    OverPage::ALL.get(i).copied().unwrap_or(OverPage::Verdict)
}

/// `--report-page`: the page the turn report opens on, as an index into
/// [`ReportPage::ALL`](crate::widgets::ReportPage::ALL).
pub(crate) static REPORT_PAGE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn report_page() -> crate::widgets::ReportPage {
    use crate::widgets::ReportPage;
    let i = REPORT_PAGE.load(Ordering::Relaxed);
    ReportPage::ALL.get(i).copied().unwrap_or(ReportPage::Front)
}

impl LeaderApp {
    pub(crate) fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.args.screenshot.clone() else {
            return;
        };
        self.frames += 1;
        if self.shot_done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Let layout settle for a few frames first.
        if self.frames >= 5 && !self.shot_requested {
            self.shot_requested = true;
            // What scripts/smoke-test.sh and scripts/ui-walk.sh check for.
            if let crate::Screen::Error(e) = &self.screen {
                eprintln!("Error: game content failed to load: {e}");
            }
            for line in crate::fit::report() {
                eprintln!("{line}");
            }
            let done = Arc::clone(&self.shot_done);
            let repaint = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    match save_png(&path, &img) {
                        Ok(()) => println!("screenshot saved to {}", path.display()),
                        Err(e) => eprintln!("screenshot failed: {e}"),
                    }
                    done.store(true, Ordering::SeqCst);
                    repaint.request_repaint();
                }),
            ));
        }
        ctx.request_repaint();
    }
}

pub(crate) fn save_png(
    path: &std::path::Path,
    img: &egui::ColorImage,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header()?;
    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    w.write_image_data(&bytes)?;
    Ok(())
}
