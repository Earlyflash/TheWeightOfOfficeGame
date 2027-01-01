//! "Your leader": the screen between "Choose your start" and the first
//! dilemma, where the player names their leader and party and picks
//! pronouns, an age and a portrait (#103), and who they were before (#575).
//! Only that last one changes how the game plays. Everything starts filled
//! in, so Enter goes straight on to the game.
//!
//! Every row works the same way: the arrows either side of it (or
//! left/right on the row in focus) go through what's on offer, so a gamepad
//! reaches everything; the two names can also be typed.

use super::title::{menu_button, panel_frame};
use super::title_scene;
use crate::LeaderApp;
use crate::assets;
use crate::keys::Keys;
use crate::lang;
use crate::portraits::{self, NATIVE};
use crate::style::{Type, TypeExt, palette};
use crate::widgets::plaque;
use eframe::egui::{self, Key, Modifiers, RichText, Sense, Vec2, pos2, vec2};
use sim::leader::{AGES, MAX_NAME, MAX_PARTY, allowed};
use sim::{Content, Leader, Pronouns};

/// The screen's state: what's been picked so far, kept for the next game
/// this session.
#[derive(Default)]
pub(crate) struct LeaderState {
    pub(crate) open: bool,
    draft: Option<Leader>,
    /// What they did before politics, by id. `None` = nothing that matters.
    pub(crate) background: Option<String>,
    row: usize,
    /// A name was being typed on the last frame, so the keys belong to it.
    typing: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Name,
    Party,
    Pronouns,
    Age,
    Before,
    Portrait,
}

const ROWS: [Row; 6] = [
    Row::Name,
    Row::Party,
    Row::Pronouns,
    Row::Age,
    Row::Before,
    Row::Portrait,
];
/// The gallery's place in [`ROWS`], after the rows beside the portrait.
const GALLERY: usize = ROWS.len() - 1;
const ROW_HEIGHT: f32 = 36.0;
/// Wide enough for an arrow button, padding and all.
const ARROW_WIDTH: f32 = 40.0;
const LABEL_WIDTH: f32 = 112.0;

impl Row {
    fn label(self) -> &'static str {
        match self {
            Row::Name => lang::t("leader.row.name"),
            Row::Party => lang::t("leader.row.party"),
            Row::Pronouns => lang::t("leader.row.pronouns"),
            Row::Age => lang::t("leader.row.age"),
            Row::Before => lang::t("leader.row.before"),
            Row::Portrait => lang::t("leader.row.portrait"),
        }
    }
}

/// The entry `by` places along from `now` in `list`, going round. Something
/// typed that isn't in the list counts as just before its start.
fn cycle<T: PartialEq + Clone>(list: &[T], now: &T, by: isize) -> T {
    let n = list.len() as isize;
    if n == 0 {
        return now.clone();
    }
    let at = match list.iter().position(|x| x == now) {
        Some(i) => i as isize + by,
        None if by > 0 => 0,
        None => n - 1,
    };
    list[at.rem_euclid(n) as usize].clone()
}

/// What the screen fills in: the leader, and who they were before.
struct Draft {
    leader: Leader,
    background: Option<String>,
    /// A shared seed, which everyone plays without a background.
    shared: bool,
}

fn change(d: &mut Draft, c: &Content, row: Row, by: isize) {
    let l = &mut d.leader;
    let offer = &c.leader_choices;
    match row {
        Row::Name => l.name = cycle(&offer.names, &l.name, by),
        Row::Party => l.party = cycle(&offer.parties, &l.party, by),
        Row::Pronouns => l.pronouns = cycle(&Pronouns::ALL, &l.pronouns, by),
        Row::Age => {
            l.age = l
                .age
                .saturating_add_signed(by as i32)
                .clamp(*AGES.start(), *AGES.end());
        }
        Row::Before if d.shared => {}
        Row::Before => {
            let ids = offer.background.iter().map(|b| Some(b.id.clone()));
            let list: Vec<_> = std::iter::once(None).chain(ids).collect();
            d.background = cycle(&list, &d.background, by);
        }
        Row::Portrait => l.portrait = cycle(&offer.portraits, &l.portrait, by),
    }
}

/// What the choices come to, or why the party's name won't do.
fn preview(c: &Content, l: &Leader) -> Result<String, String> {
    let l = l.tidy();
    if c.is_rival(&l.party) {
        return Err(lang::fill("leader.rival", &[("party", &l.party)]));
    }
    let party = match l.party.as_str() {
        "" => &c.world.election.party,
        p => p,
    };
    let title = &c.world.game.leader_title;
    Ok(match l.surname() {
        Some(s) => lang::fill(
            "leader.called",
            &[("title", &title), ("surname", &s), ("party", &party)],
        ),
        None => lang::fill(
            "leader.called_title",
            &[("title", &title), ("party", &party)],
        ),
    })
}

/// What the picked background means: its story, who starts warmer and cooler
/// to you for it, and the private aim the history books will judge.
fn before_words(c: &Content, d: &Draft) -> String {
    if d.shared {
        return lang::t("leader.before.shared").into();
    }
    let Some(b) = d.background.as_deref().and_then(|id| c.background_def(id)) else {
        return lang::t("leader.before.none_about").into();
    };
    let l = c.leanings(b);
    lang::fill(
        "leader.before.about",
        &[
            ("story", &b.story),
            ("warmer", &l.warmer.join(", ")),
            ("cooler", &l.cooler.join(", ")),
            ("aim", &b.private_aim()),
        ],
    )
}

impl LeaderApp {
    /// Open the screen, on the leader made last time or the default one.
    pub(crate) fn open_leader(&mut self) {
        let Some(c) = &self.content else { return };
        let s = &mut self.title.leader;
        s.draft
            .get_or_insert_with(|| c.leader_choices.default_leader());
        s.open = true;
        s.typing = false;
        s.row = 0;
    }

    pub(super) fn leader_screen(&mut self, ui: &mut egui::Ui, c: &Content, now: f64, shot: bool) {
        let shared = self.title.pick.is_some();
        let state = &mut self.title.leader;
        let mut d = Draft {
            leader: (state.draft.take()).unwrap_or_else(|| c.leader_choices.default_leader()),
            background: state.background.take(),
            shared,
        };
        let (mut begin, mut back) = (false, false);
        if !state.typing {
            // Taken before the widgets see them, so a focused button
            // doesn't act on the same key.
            let keys = Keys::read(ui.ctx());
            let (left, right, esc) = ui.input_mut(|i| {
                let mut hit = |k| i.consume_key(Modifiers::NONE, k);
                (
                    hit(Key::ArrowLeft),
                    hit(Key::ArrowRight),
                    hit(Key::Escape) | hit(Key::Backspace),
                )
            });
            let n = ROWS.len() as i32;
            state.row = (state.row as i32 + keys.step).rem_euclid(n) as usize;
            if left || right {
                change(&mut d, c, ROWS[state.row], if right { 1 } else { -1 });
            }
            begin = keys.confirm;
            back = esc;
        }
        let mut row = state.row;
        let mut typing = false;
        let mut blocked = false;
        let building = self.title_building();
        let faces = &mut self.portraits;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let screen = ui.max_rect();
                let t = now as f32;
                let painter = &ui.painter().clone();
                title_scene::draw(painter, screen, building, t, Vec2::ZERO);
                painter.rect_filled(screen, 0.0, crate::style::shade(90));

                // Wider in large text, so the words below take fewer lines.
                let widest = if crate::style::large_text() {
                    880.0
                } else {
                    720.0
                };
                let width = f32::min(widest, screen.width() - 32.0);
                let left = screen.center().x - width / 2.0;
                let top = screen.top() + (screen.height() * 0.04).max(16.0);
                let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                let card = ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                    panel_frame().show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        ui.vertical_centered(|ui| plaque(ui, lang::t("leader.title")));
                        ui.label(
                            RichText::new(lang::t("leader.about"))
                                .ty(Type::Body)
                                .color(palette().parchment),
                        );
                        ui.add_space(10.0);
                        ui.horizontal_top(|ui| {
                            let (rect, _) = assets::allocate(ui, Vec2::splat(NATIVE as f32), 160.0);
                            ui.painter().rect_filled(
                                rect,
                                0.0,
                                crate::style::veil(palette().plum, 255),
                            );
                            let l = &d.leader;
                            faces.paint(ui, rect, &l.portrait, &l.name, crate::style::TINT_NONE);
                            frame(ui, rect, palette().menu_edge);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                for (n, &r) in ROWS[..GALLERY].iter().enumerate() {
                                    let hit = value_row(ui, c, &mut d, r, row == n);
                                    if hit.touched {
                                        row = n;
                                    }
                                    typing |= hit.typing;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        before_box(ui, c, &d);
                        ui.add_space(6.0);
                        if gallery(ui, faces, c, &mut d.leader, row == GALLERY) {
                            row = GALLERY;
                        }
                        ui.add_space(8.0);
                        let (words, ink) = match preview(c, &d.leader) {
                            Ok(words) => (words, palette().gold),
                            Err(why) => {
                                blocked = true;
                                (why, palette().bad)
                            }
                        };
                        ui.label(RichText::new(words).ty(Type::Body).color(ink));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 12.0) / 2.0;
                            back |= menu_button(ui, lang::t("common.back"), w, false, false, t)
                                .clicked();
                            ui.add_space(4.0);
                            ui.add_enabled_ui(!blocked, |ui| {
                                begin |= menu_button(
                                    ui,
                                    lang::t("title.menu.take_the_oath"),
                                    w,
                                    !blocked,
                                    false,
                                    t,
                                )
                                .clicked();
                            });
                        });
                        ui.label(
                            RichText::new({
                                use crate::pad::{Prompt, prompt};
                                let c = ui.ctx();
                                lang::fill(
                                    "leader.hint",
                                    &[
                                        ("move", &prompt(c, Prompt::Move)),
                                        ("confirm", &prompt(c, Prompt::Confirm)),
                                        ("back", &prompt(c, Prompt::Back)),
                                    ],
                                )
                            })
                            .ty(Type::Caption)
                            .color(palette().muted),
                        );
                    });
                });
                // No scroll area here, so tell the UI walk if it spills.
                let bottom = card.response.rect.bottom();
                crate::fit::note("your-leader", bottom - screen.bottom());
            });

        let state = &mut self.title.leader;
        state.row = row;
        state.typing = typing;
        state.draft = Some(d.leader.clone());
        state.background = d.background;
        if shot {
            return;
        }
        if back {
            state.open = false;
            if self.title.pick.as_ref().is_some_and(|p| p.daily.is_some()) {
                // The daily challenge came straight from its own card.
                self.title.seeds = Some(Default::default());
            } else if self.title.inherit.past.is_some() {
                self.title.inherit.open = true;
            } else {
                // Straight back to the menu when there was no start to choose.
                self.title.choosing = !c.scenarios.is_empty();
            }
        } else if begin && !blocked {
            state.open = false;
            self.new_game(Some(&d.leader));
        }
    }
}

fn frame(ui: &egui::Ui, rect: egui::Rect, ink: egui::Color32) {
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(2.0, ink),
        egui::StrokeKind::Outside,
    );
}

/// What the player did to a row this frame.
#[derive(Default)]
struct Hit {
    /// Clicked or typed in: the focus moves here.
    touched: bool,
    typing: bool,
}

/// A row's name, gold when in focus.
fn row_name(ui: &mut egui::Ui, row: Row, focused: bool) {
    let ink = if focused {
        palette().gold
    } else {
        palette().muted
    };
    ui.label(RichText::new(row.label()).ty(Type::Label).color(ink));
}

/// "NAME  < Rowan Hale >": a row's name, its value and an arrow either side.
/// Placed by hand, so the arrows line up whatever the value's own size.
fn value_row(ui: &mut egui::Ui, c: &Content, d: &mut Draft, row: Row, focused: bool) -> Hit {
    let mut hit = Hit::default();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let (name, rest) = rect.split_left_right_at_x(rect.left() + LABEL_WIDTH);
    let mut name = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(name)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row_name(&mut name, row, focused);

    let (less, rest) = rest.split_left_right_at_x(rest.left() + ARROW_WIDTH);
    let (value, more) = rest.split_left_right_at_x(rest.right() - ARROW_WIDTH);
    let value = value.shrink2(vec2(8.0, 0.0));
    for (at, text, by) in [(less, "<", -1), (more, ">", 1)] {
        // Nothing to change on a shared seed.
        if row == Row::Before && d.shared {
            continue;
        }
        let arrow = crate::style::button(text).min_size(at.size());
        if ui.put(at, arrow).clicked() {
            change(d, c, row, by);
            hit.touched = true;
        }
    }
    let mut field = |text: &mut String, max: usize| {
        let edit = egui::TextEdit::singleline(text)
            .font(Type::Body.font())
            .text_color(palette().parchment)
            .align(egui::Align2::CENTER_CENTER)
            .margin(egui::Margin::symmetric(8, 2))
            .min_size(value.size())
            .char_limit(max);
        let r = ui.put(value, edit);
        if r.changed() {
            text.retain(allowed);
        }
        hit.touched |= r.has_focus();
        hit.typing = r.has_focus();
    };
    let l = &mut d.leader;
    let text = match row {
        Row::Name => {
            field(&mut l.name, MAX_NAME);
            return hit;
        }
        Row::Party => {
            field(&mut l.party, MAX_PARTY);
            return hit;
        }
        Row::Pronouns => l.pronouns.label().to_string(),
        Row::Before => (d.background.as_deref())
            .filter(|_| !d.shared)
            .and_then(|id| c.background_def(id))
            .map_or(lang::t("leader.before.none"), |b| &b.name)
            .to_string(),
        _ => l.age.to_string(),
    };
    ui.painter().text(
        value.center(),
        egui::Align2::CENTER_CENTER,
        text,
        Type::Body.font(),
        palette().parchment,
    );
    hit
}

/// [`before_words`], in a box as tall as the longest of them, so that going
/// through the backgrounds moves nothing below.
fn before_box(ui: &mut egui::Ui, c: &Content, d: &Draft) {
    let width = ui.available_width();
    let lay = |words: String| {
        ui.painter()
            .layout(words, Type::Small.font(), palette().parchment, width)
    };
    let ids = (c.leader_choices.background.iter()).map(|b| b.id.clone());
    let tallest = ids
        .map(|id| {
            let other = Draft {
                leader: d.leader.clone(),
                background: Some(id),
                shared: false,
            };
            lay(before_words(c, &other)).size().y
        })
        .fold(0.0, f32::max);
    let galley = lay(before_words(c, d));
    let (rect, _) = ui.allocate_exact_size(vec2(width, tallest), Sense::hover());
    ui.painter().galley(rect.min, galley, palette().parchment);
}

/// Every portrait on offer in one row, the picked one framed in gold.
/// Returns whether one was clicked.
fn gallery(
    ui: &mut egui::Ui,
    faces: &mut portraits::Portraits,
    c: &Content,
    l: &mut Leader,
    focused: bool,
) -> bool {
    let mut clicked = false;
    row_name(ui, Row::Portrait, focused);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let list = &c.leader_choices.portraits;
        let cell = ui.available_width() / list.len().max(1) as f32;
        for id in list {
            let (slot, resp) = ui.allocate_exact_size(vec2(cell, 68.0), Sense::click());
            let ppp = ui.ctx().pixels_per_point();
            let side = NATIVE as f32 * assets::whole_scale(NATIVE as f32, 64.0, ppp) / ppp;
            let min = assets::snap(slot.center() - Vec2::splat(side / 2.0), ppp);
            let rect = egui::Rect::from_min_size(min, Vec2::splat(side));
            let on = *id == l.portrait;
            let fill = if on || resp.hovered() {
                palette().menu_lit
            } else {
                palette().plum
            };
            ui.painter().rect_filled(rect, 0.0, fill);
            faces.paint(ui, rect, id, "", crate::style::TINT_NONE);
            let ink = if on {
                palette().gold
            } else {
                palette().menu_edge
            };
            frame(ui, rect, ink);
            if resp.clicked() {
                l.portrait.clone_from(id);
                clicked = true;
            }
        }
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        Content::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")).unwrap()
    }

    fn draft(c: &Content) -> Draft {
        Draft {
            leader: c.leader_choices.default_leader(),
            background: None,
            shared: false,
        }
    }

    #[test]
    fn the_arrows_go_round_what_is_on_offer() {
        let list = ["a", "b", "c"];
        assert_eq!(cycle(&list, &"c", 1), "a");
        assert_eq!(cycle(&list, &"a", -1), "c");
        // Typed names step onto the list from either end.
        assert_eq!(cycle(&list, &"typed", 1), "a");
        assert_eq!(cycle(&list, &"typed", -1), "c");
        assert_eq!(cycle(&[], &"x", 1), "x");
    }

    #[test]
    fn age_stops_at_its_limits() {
        let c = content();
        let mut d = draft(&c);
        d.leader.age = *AGES.end();
        change(&mut d, &c, Row::Age, 1);
        assert_eq!(d.leader.age, *AGES.end());
        change(&mut d, &c, Row::Age, -1);
        assert_eq!(d.leader.age, *AGES.end() - 1);
    }

    #[test]
    fn who_you_were_goes_round_but_not_on_a_shared_seed() {
        let c = content();
        let mut d = draft(&c);
        let plain = before_words(&c, &d);
        let n = c.leader_choices.background.len();
        for i in 0..n {
            change(&mut d, &c, Row::Before, 1);
            let b = &c.leader_choices.background[i];
            assert_eq!(d.background.as_ref(), Some(&b.id));
            assert!(before_words(&c, &d).starts_with(&b.story));
        }
        change(&mut d, &c, Row::Before, 1);
        assert_eq!(d.background, None);
        assert_eq!(before_words(&c, &d), plain);
        d.shared = true;
        change(&mut d, &c, Row::Before, 1);
        assert_eq!(d.background, None);
    }

    #[test]
    fn the_preview_names_you_or_says_why_not() {
        let c = content();
        let mut l = c.leader_choices.default_leader();
        assert_eq!(
            preview(&c, &l).unwrap(),
            "The papers will call you President Hale, of the Civic Union."
        );
        l.name.clear();
        l.party.clear();
        assert_eq!(
            preview(&c, &l).unwrap(),
            "The papers will call you the President, of the Civic Union."
        );
        l.party = c.world.election.parties[0].name.to_lowercase();
        assert!(preview(&c, &l).is_err());
    }
}
