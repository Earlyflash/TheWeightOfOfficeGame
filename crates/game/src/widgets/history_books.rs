//! "History will judge" on the game-over card: three rival accounts of your
//! time in office. An account too long for the window is split over pages,
//! so it never needs scrolling (#519).

use super::{TURNER, page_turner};
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use eframe::egui::{self, RichText};
use sim::Game;
use sim::legacy::Account;
use std::ops::Range;

/// Space under each paragraph, on top of the usual gap between labels.
const PARA_GAP: f32 = 4.0;

/// The accounts, one tab each. The chosen tab and page are screen state;
/// nothing touches the sim. `below` is the height the card needs under the
/// text, down to the bottom of the window.
pub(crate) fn history_books(ui: &mut egui::Ui, game: &Game, below: f32) {
    let accounts = sim::legacy::legacy(game);
    if accounts.is_empty() {
        return;
    }
    let id = ui.scope_id().with("history_tab");
    let mut tab = crate::memory::game(ui.ctx()).get::<usize>(id).unwrap_or(0);
    let labels: Vec<&str> = accounts.iter().map(|a| a.title.as_str()).collect();
    if let Some(n) = crate::style::tab_strip(ui, &labels, tab) {
        tab = n;
    }
    crate::memory::game(ui.ctx()).set(id, tab);
    let Some(a) = accounts.get(tab) else {
        return;
    };
    ui.add_space(6.0);
    ui.label(RichText::new(&a.byline).italics().color(palette().muted));
    ui.add_space(4.0);

    let room = ui.clip_rect().bottom() - ui.cursor().top() - below;
    // Every account must fit, not just the one showing.
    let paged: Vec<_> = accounts
        .iter()
        .map(|a| {
            let heights = heights(ui, a);
            (split(&heights, room), heights)
        })
        .collect();
    let tallest = |(pages, heights): &(Vec<Range<usize>>, Vec<f32>)| {
        let page = |p: &Range<usize>| heights[p.clone()].iter().sum::<f32>();
        let turner = if pages.len() > 1 { TURNER } else { 0.0 };
        pages.iter().map(page).fold(0.0, f32::max) + turner
    };
    let worst = paged.iter().map(&tallest).fold(0.0, f32::max);
    crate::fit::note("history-books", worst - room);

    let pages = &paged[tab].0;
    let key = id.with(("page", tab));
    let mut page = crate::memory::game(ui.ctx())
        .get::<usize>(key)
        .unwrap_or(0)
        .min(pages.len() - 1);
    let top = ui.cursor().top();
    for p in &a.paragraphs[pages[page].clone()] {
        ui.label(RichText::new(p).ty(Type::Small));
        ui.add_space(PARA_GAP);
    }
    if pages.len() > 1 {
        // As tall as the longest page, so the buttons stay put.
        let left = top + tallest(&paged[tab]) - TURNER - ui.cursor().top();
        ui.add_space(left.max(0.0));
        page = page_turner(
            ui,
            [lang::t("common.previous"), lang::t("common.next")],
            page,
            pages.len(),
        );
        crate::memory::game(ui.ctx()).set(key, page);
    }
}

/// How tall each paragraph is on the card, with the gap under it.
fn heights(ui: &egui::Ui, a: &Account) -> Vec<f32> {
    let gap = ui.spacing().item_spacing.y + PARA_GAP;
    let height = |p: &String| {
        egui::WidgetText::from(RichText::new(p).ty(Type::Small))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                ui.available_width(),
                egui::FontSelection::Default,
            )
            .size()
            .y
    };
    a.paragraphs.iter().map(|p| height(p) + gap).collect()
}

/// The paragraphs on each page: all on one if they fit in `room`, or else
/// as few pages as leave room for the page buttons, evenly filled.
pub(crate) fn split(heights: &[f32], room: f32) -> Vec<Range<usize>> {
    if heights.iter().sum::<f32>() <= room {
        return std::iter::once(0..heights.len()).collect();
    }
    let room = room - TURNER;
    let pages = crate::screens::paginate(heights, room);
    // The lowest page that needs no more pages than that. It is the height
    // of some run of paragraphs, so those are the only ones to try.
    let mut runs: Vec<f32> = (0..heights.len())
        .flat_map(|from| (from + 1..=heights.len()).map(move |to| from..to))
        .map(|run| heights[run].iter().sum())
        .filter(|h| *h <= room)
        .collect();
    runs.sort_by(f32::total_cmp);
    runs.into_iter()
        .filter(|h| heights.iter().all(|one| one <= h))
        .map(|h| crate::screens::paginate(heights, h))
        .find(|p| p.len() == pages.len())
        .unwrap_or(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_that_fits_stays_on_one_page() {
        let pages = split(&[40.0; 6], 240.0);
        assert_eq!((pages.len(), &pages[0]), (1, &(0..6)));
    }

    #[test]
    fn a_long_account_fills_its_pages_evenly() {
        // Four would fit on the first page, but three and three read better.
        assert_eq!(split(&[40.0; 6], 160.0 + TURNER), [0..3, 3..6]);
        assert_eq!(split(&[40.0; 6], 80.0 + TURNER), [0..2, 2..4, 4..6]);
    }

    #[test]
    fn the_page_buttons_have_room_too() {
        let heights = [50.0, 90.0, 30.0, 70.0, 60.0, 20.0];
        let room = 200.0;
        let pages = split(&heights, room);
        assert_eq!(pages.first().map(|p| p.start), Some(0));
        assert_eq!(pages.last().map(|p| p.end), Some(heights.len()));
        for p in &pages {
            assert!(heights[p.clone()].iter().sum::<f32>() <= room - TURNER);
        }
    }

    #[test]
    fn a_paragraph_taller_than_the_room_still_shows() {
        assert_eq!(split(&[30.0, 500.0, 30.0], 100.0), [0..1, 1..2, 2..3]);
    }
}
