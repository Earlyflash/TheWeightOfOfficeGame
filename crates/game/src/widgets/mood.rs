//! A minister's mood as a small pixel-art badge beside their portrait:
//! a heart when loyal, a plain face when onside, a grey cloud when uneasy
//! and a thundercloud with lightning on the brink of resigning. The bands
//! are the same four words the hidden-stats meters use, so the badge never
//! says more than the numbers would. Presentation only.

use crate::assets;
use crate::lang;
use crate::style::palette;
use eframe::egui::{Color32, Painter, Pos2, Rect, vec2};
use sim::content::{CABINET_BANDS, band_index};

/// Badge size in art pixels (square).
pub(crate) const MOOD: usize = 10;

type Grid = [&'static str; MOOD];

const STORM: Grid = [
    "....ooo...",
    "..oodddoo.",
    ".odddddddo",
    "oddddddddo",
    "oddddddddo",
    ".oooyyooo.",
    "...yy.....",
    "....yy....",
    "...yy.....",
    "..y.......",
];
const CLOUD: Grid = [
    "..........",
    "..........",
    "....ooo...",
    "..oosssoo.",
    ".ossssssso",
    "osssssssso",
    "osssssssso",
    ".oooooooo.",
    "..........",
    "..........",
];
const FACE: Grid = [
    "...oooo...",
    "..oyyyyo..",
    ".oyyyyyyo.",
    "oyyoyyoyyo",
    "oyyyyyyyyo",
    "oyyyyyyyyo",
    "oyyooooyyo",
    ".oyyyyyyo.",
    "..oyyyyo..",
    "...oooo...",
];
const HEART: Grid = [
    "..oo..oo..",
    ".orroorro.",
    "orwrrrrrro",
    "orwrrrrrro",
    "orrrrrrrro",
    ".orrrrrro.",
    "..orrrro..",
    "...orro...",
    "....oo....",
    "..........",
];

/// Which of the four moods `confidence` falls in, worst first: an index
/// into `CABINET_BANDS`.
pub(crate) fn mood(confidence: i32, resign_below: i32) -> usize {
    band_index(confidence, resign_below, 100, CABINET_BANDS.len())
}

fn grid(mood: usize) -> &'static Grid {
    match mood {
        0 => &STORM,
        1 => &CLOUD,
        2 => &FACE,
        _ => &HEART,
    }
}

fn color(c: u8) -> Option<Color32> {
    Some(match c {
        b'o' => palette().outline,
        b'y' => palette().gold,
        b'r' => palette().icon_red,
        b'w' => palette().icon_white,
        b's' => palette().icon_light,
        b'd' => palette().icon_dark,
        _ => return None,
    })
}

/// Paints the badge for `mood` with its top-left at `at`, each art pixel
/// `px` points square, and returns the area it covers.
pub(crate) fn paint_mood(painter: &Painter, mood: usize, at: Pos2, px: f32, ppp: f32) -> Rect {
    let at = assets::snap(at, ppp);
    for (y, row) in grid(mood).iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            if let Some(c) = color(c) {
                let min = at + vec2(x as f32 * px, y as f32 * px);
                painter.rect_filled(Rect::from_min_size(min, vec2(px, px)), 0.0, c);
            }
        }
    }
    Rect::from_min_size(at, vec2(MOOD as f32 * px, MOOD as f32 * px))
}

/// What hovering the badge says: the mood in words, plus the exact
/// confidence unless the player hides the numbers.
pub(crate) fn mood_tip(name: &str, confidence: i32, resign_below: i32, hidden: bool) -> String {
    let word = CABINET_BANDS[mood(confidence, resign_below)];
    if hidden {
        lang::fill("cabinet.mood", &[("name", &name), ("word", &word)])
    } else {
        lang::fill(
            "cabinet.mood_exact",
            &[
                ("name", &name),
                ("word", &word),
                ("confidence", &confidence),
                ("limit", &resign_below),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_are_square_and_use_known_colours() {
        for m in 0..CABINET_BANDS.len() {
            for row in grid(m) {
                assert_eq!(row.len(), MOOD);
                assert!(row.bytes().all(|c| c == b'.' || color(c).is_some()));
            }
        }
    }

    #[test]
    fn moods_run_from_storm_to_heart() {
        assert_eq!(mood(10, 20), 0, "at or below the line is the storm");
        assert_eq!(mood(20, 20), 0);
        assert_eq!(mood(45, 20), 1);
        assert_eq!(mood(65, 20), 2);
        assert_eq!(mood(100, 20), 3);
        assert_eq!(grid(3), &HEART);
        assert_eq!(grid(0), &STORM);
    }

    #[test]
    fn hidden_stats_keep_the_number_out_of_the_tip() {
        assert!(!mood_tip("Ada", 62, 20, true).contains("62"));
        assert!(mood_tip("Ada", 62, 20, false).contains("62"));
    }
}
