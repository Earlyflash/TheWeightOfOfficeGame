//! Does every panel fit its screen? (#173) Each scroll area reports whether
//! its content is taller than the room it has, and screenshot runs print the
//! ones that overflow as `overflow: <panel> needs <N>px more` lines, which
//! `scripts/ui-walk.sh` turns into a failure. Players never see any of it.

use eframe::egui;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Panels overflowing on the latest frame they were drawn, by name.
static OVERFLOWS: Mutex<BTreeMap<&'static str, f32>> = Mutex::new(BTreeMap::new());

/// `ScrollArea::show`, noting whether the content needed the scrollbar.
pub(crate) trait ShowFit {
    fn show_fit<R>(
        self,
        ui: &mut egui::Ui,
        panel: &'static str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R>;
}

impl ShowFit for egui::ScrollArea {
    fn show_fit<R>(
        self,
        ui: &mut egui::Ui,
        panel: &'static str,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        let out = self.show(ui, add);
        note(panel, out.content_size.y - out.inner_rect.height());
        out
    }
}

pub(crate) fn note(panel: &'static str, short_by: f32) {
    if let Ok(mut map) = OVERFLOWS.lock() {
        if short_by > 1.0 {
            map.insert(panel, short_by);
        } else {
            map.remove(panel);
        }
    }
}

/// Forget panels from earlier screens, so only what's drawn now counts.
pub(crate) fn clear() {
    if let Ok(mut map) = OVERFLOWS.lock() {
        map.clear();
    }
}

/// The overflowing panels, as the lines a screenshot run prints.
pub(crate) fn report() -> Vec<String> {
    OVERFLOWS
        .lock()
        .map(|map| {
            map.iter()
                .map(|(panel, px)| format!("overflow: {panel} needs {px:.0}px more")) // lang-ok: read by the UI walk
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_panels_that_overflow_are_reported() {
        clear();
        note("fits", 0.5);
        note("desk", 120.4);
        assert_eq!(
            report(),
            vec!["overflow: desk needs 120px more".to_string()]
        );
        note("desk", 0.0);
        assert!(report().is_empty());
    }
}
