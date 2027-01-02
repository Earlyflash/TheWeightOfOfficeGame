//! "The Calder you left" (#573): what a new career takes over from a
//! finished one. The page comes before "Your leader", on the way from the
//! game-over card or from "Choose your start". The rules are the sim's
//! (`sim::inheritance`).

use super::title::{menu_button, panel_frame};
use super::title_scene;
use crate::LeaderApp;
use crate::keys::{self, Action};
use crate::lang;
use crate::profile::Profile;
use crate::style::{Type, TypeExt, palette, section_text};
use crate::widgets::{Band, TURNER, page_turner, plaque};
use eframe::egui::{self, Galley, Key, RichText, Vec2, pos2, vec2};
use sim::content::STAT_BANDS;
use sim::{CarryKind, Content, Ending, Game, Inheritance, Pronouns, ScenarioResult};
use std::sync::Arc;

/// What the start is called in lists.
pub(crate) fn name() -> &'static str {
    lang::t("inherit.name")
}

const WIDTH: f32 = 940.0;
/// Between the two columns, and between the lines in one.
const GAP: f32 = 28.0;
const LINE_GAP: f32 = 6.0;
/// The mark beside a decision, and the room it takes.
const MARK: f32 = 6.0;
const INDENT: f32 = 16.0;
const FACE: f32 = 64.0;
/// The buttons, the hint and the card's edge, under the columns.
const FOOT: f32 = 124.0;

/// A finished career whose country can be taken over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Past {
    pub(crate) left: Inheritance,
    /// Its average lean.
    pub(crate) lean: f32,
}

/// Where the player is on the way back to an old country.
#[derive(Default)]
pub(crate) struct InheritState {
    /// The page is showing.
    pub(crate) open: bool,
    /// Its row is the one picked on "Choose your start".
    pub(crate) picked: bool,
    /// The career the new game follows, until that game starts.
    pub(crate) past: Option<Past>,
    page: usize,
}

impl Past {
    /// The country the game that just ended leaves behind.
    pub(crate) fn of(game: &Game) -> Option<Past> {
        game.content.world.inheritance.as_ref()?;
        Some(Past {
            left: Inheritance::of(game)?,
            lean: game.lean(),
        })
    }

    /// The one the player's last finished career left.
    pub(crate) fn last(c: &Content, profile: &Profile) -> Option<Past> {
        c.world.inheritance.as_ref()?;
        profile.runs.iter().rev().find_map(|r| {
            Some(Past {
                left: r.left.clone()?,
                lean: r.lean,
            })
        })
    }

    /// How the leader is remembered, in a sentence or two without the name.
    pub(crate) fn remembered(&self, c: &Content) -> String {
        let how = match &self.left.ending {
            Ending::Retired { terms: 1 } => lang::t("inherit.left.undefeated_one").into(),
            Ending::Retired { terms } => {
                lang::fill("inherit.left.undefeated", &[("terms", &terms)])
            }
            Ending::LostElection { term, share } => lang::fill(
                "inherit.left.voted_out",
                &[("term", &term), ("share", &format!("{share:.1}"))],
            ),
            Ending::Opposition { term, .. } => {
                lang::fill("inherit.left.opposition", &[("term", &term)])
            }
            Ending::CabinetCollapse { .. } => lang::t("inherit.left.abandoned").into(),
            Ending::Collapse { meter, .. } => {
                let name = c.meter(meter).map_or(meter.as_str(), |m| &m.name);
                lang::fill("inherit.left.forced_out", &[("meter", &name)])
            }
            Ending::Scenario { quarters, result } => {
                let goal = match result {
                    ScenarioResult::Failed => lang::t("inherit.left.unmet"),
                    _ => lang::t("inherit.left.met"),
                };
                lang::fill(
                    "inherit.left.scenario",
                    &[("quarters", &quarters), ("goal", &goal)],
                )
            }
        };
        let lean = sim::game::lean_label(self.lean).to_lowercase();
        let them = (self.left.leader.as_ref()).map_or(Pronouns::They, |l| l.pronouns);
        // The leader's pronouns go in last: both parts may ask for them.
        them.fill(&lang::fill(
            "inherit.left.remembered",
            &[("how", &how), ("them", &"{them}"), ("lean", &lean)],
        ))
    }
}

/// "President Mara Voss of the Civic Union", or "the last President" for
/// one without a name.
pub(crate) fn who_led(c: &Content, left: &Inheritance) -> String {
    let title = &c.world.game.leader_title;
    match left.leader.as_ref().filter(|l| !l.name.is_empty()) {
        Some(l) => {
            let party = match l.party.as_str() {
                "" => &c.world.election.party,
                p => p,
            };
            lang::fill(
                "inherit.who",
                &[("title", &title), ("name", &l.name), ("party", &party)],
            )
        }
        None => lang::fill("inherit.who_unnamed", &[("title", &title)]),
    }
}

/// Small numbers in words.
pub(super) fn count(n: u32) -> String {
    let words = [
        lang::t("common.count.one"),
        lang::t("common.count.two"),
        lang::t("common.count.three"),
        lang::t("common.count.four"),
        lang::t("common.count.five"),
        lang::t("common.count.six"),
        lang::t("common.count.seven"),
        lang::t("common.count.eight"),
        lang::t("common.count.nine"),
        lang::t("common.count.ten"),
    ];
    (n.checked_sub(1).and_then(|i| words.get(i as usize)))
        .map_or_else(|| n.to_string(), |w| w.to_string())
}

/// `text` with its first letter a capital.
pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// What the new leader finds in the treasury, in words when the figures
/// are hidden.
fn treasury(c: &Content, left: &Inheritance, hidden: bool) -> Option<String> {
    let cfg = c.world.inheritance.as_ref()?;
    let m = c.meter("treasury")?;
    let now = cfg.start(m, left.values.get(&m.id).copied().unwrap_or(m.start));
    let amount = if hidden {
        capital(Band::of(m, now, &STAT_BANDS).word)
    } else {
        now.to_string()
    };
    let beside = match now.cmp(&m.start) {
        std::cmp::Ordering::Less => lang::t("inherit.treasury.less"),
        std::cmp::Ordering::Equal => lang::t("inherit.treasury.same"),
        std::cmp::Ordering::Greater => lang::t("inherit.treasury.more"),
    };
    Some(lang::fill(
        "inherit.treasury.about",
        &[("amount", &amount), ("compared", &beside)],
    ))
}

/// A line of a column: a heading, or words with or without a mark.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Heading(&'static str),
    Plain(String),
    Decision(String),
}

/// The page's two columns: the laws, then the treasury and what was left
/// unfinished.
fn columns(c: &Content, left: &Inheritance, hidden: bool) -> [Vec<Line>; 2] {
    let of = |kind: CarryKind, none: &str| {
        let standing = (c.world.inheritance.iter()).flat_map(|cfg| left.standing(cfg));
        let mut lines: Vec<Line> = standing
            .filter(|d| d.kind == kind)
            .map(|d| Line::Decision(d.text.clone()))
            .collect();
        if lines.is_empty() {
            lines.push(Line::Plain(none.to_string()));
        }
        lines
    };
    let mut laws = vec![Line::Heading(lang::t("inherit.laws"))];
    laws.extend(of(CarryKind::Law, lang::t("inherit.no_laws")));
    let mut rest = Vec::new();
    if let Some(t) = treasury(c, left, hidden) {
        rest.extend([
            Line::Heading(lang::t("inherit.treasury.title")),
            Line::Plain(t),
        ]);
    }
    rest.push(Line::Heading(lang::t("inherit.unfinished")));
    rest.extend(of(
        CarryKind::Unfinished,
        lang::t("inherit.nothing_unfinished"),
    ));
    [laws, rest]
}

/// A column laid out: each line's words, how far in they start, and the
/// height the line takes.
struct Laid {
    lines: Vec<(Arc<Galley>, f32, f32)>,
    pages: Vec<std::ops::Range<usize>>,
}

impl Laid {
    fn new(ui: &egui::Ui, lines: &[Line], size: Type, width: f32, room: f32) -> Laid {
        let lines: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(n, l)| {
                let (text, indent) = match l {
                    Line::Heading(h) => (section_text(h), 0.0),
                    Line::Plain(t) => (RichText::new(t).ty(size), 0.0),
                    Line::Decision(t) => (RichText::new(t).ty(size), INDENT),
                };
                let text = match l {
                    Line::Heading(_) => text,
                    _ => text.color(palette().parchment),
                };
                let galley = egui::WidgetText::from(text).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Wrap),
                    width - indent,
                    egui::FontSelection::Default,
                );
                // A heading further down stands clear of what's above it.
                let above = match l {
                    Line::Heading(_) if n > 0 => 10.0,
                    _ => 0.0,
                };
                let height = above + galley.size().y + LINE_GAP;
                (galley, indent, height)
            })
            .collect();
        let heights: Vec<f32> = lines.iter().map(|l| l.2).collect();
        let pages = super::privacy::paginate(&heights, room);
        Laid { lines, pages }
    }

    /// The height of its tallest page.
    fn height(&self) -> f32 {
        let page = |r: &std::ops::Range<usize>| self.lines[r.clone()].iter().map(|l| l.2).sum();
        self.pages.iter().map(page).fold(0.0, f32::max)
    }

    fn paint(&self, ui: &egui::Ui, page: usize, top: egui::Pos2) {
        let Some(range) = self.pages.get(page) else {
            return;
        };
        let mut y = top.y;
        for (galley, indent, height) in &self.lines[range.clone()] {
            y += height;
            let at = pos2(top.x + indent, y - LINE_GAP - galley.size().y);
            if *indent > 0.0 {
                // Level with the first line, however far it wraps.
                let line = galley.rows.first().map_or(0.0, |r| r.height());
                let mark = pos2(top.x + MARK, at.y + line / 2.0);
                let mark = egui::Rect::from_center_size(mark, Vec2::splat(MARK));
                ui.painter().rect_filled(mark, 0.0, palette().gold);
            }
            ui.painter()
                .galley(at, Arc::clone(galley), palette().parchment);
        }
    }

    fn read_out(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|l| l.0.text())
    }
}

impl LeaderApp {
    /// Open the page on the career in `past`.
    pub(super) fn open_inheritance(&mut self, past: Past) {
        self.title.choosing = false;
        self.title.inherit = InheritState {
            open: true,
            picked: true,
            past: Some(past),
            page: 0,
        };
    }

    /// From the game-over card back to the title, and on to the country
    /// this career left.
    pub(super) fn return_to_country(&mut self) {
        let Some(past) = self.game.as_ref().and_then(Past::of) else {
            return;
        };
        self.screen = crate::Screen::Title;
        self.title.menu_at.get_or_insert(f64::NEG_INFINITY);
        self.refresh_careers();
        self.begin(super::careers::Next::Country(Box::new(past)));
    }

    pub(super) fn inherit_screen(&mut self, ui: &mut egui::Ui, c: &Content, now: f64, shot: bool) {
        let (Some(past), Some(cfg)) = (self.title.inherit.past.clone(), &c.world.inheritance)
        else {
            self.title.inherit = InheritState::default();
            return;
        };
        let (mut begin, mut back) = (false, false);
        let mut turn = 0;
        let keys = keys::bindings(ui.ctx());
        ui.input(|i| {
            begin = keys.pressed(i, Action::Confirm);
            back = i.key_pressed(Key::Escape) || i.key_pressed(Key::Backspace);
            turn += i32::from(i.key_pressed(Key::ArrowRight));
            turn -= i32::from(i.key_pressed(Key::ArrowLeft));
        });
        let text = columns(c, &past.left, self.view.hidden_stats);
        let building = self.title_building();
        let page = &mut self.title.inherit.page;
        let faces = &mut self.portraits;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let screen = ui.max_rect();
                let t = now as f32;
                let painter = &ui.painter().clone();
                title_scene::draw(painter, screen, building, t, Vec2::ZERO);
                painter.rect_filled(screen, 0.0, crate::style::shade(90));

                let width = WIDTH.min(screen.width() - 32.0);
                let left = screen.center().x - width / 2.0;
                let top = screen.top() + (screen.height() * 0.06).max(16.0);
                let panel = egui::Rect::from_min_size(pos2(left, top), vec2(width, 10.0));
                let card = ui.scope_builder(egui::UiBuilder::new().max_rect(panel), |ui| {
                    panel_frame().show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        ui.vertical_centered(|ui| plaque(ui, &name().to_uppercase()));
                        let intro =
                            lang::fill("inherit.about", &[("years", &capital(&count(cfg.years)))]);
                        ui.label(
                            RichText::new(intro)
                                .ty(Type::Body)
                                .color(palette().parchment),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if let Some(l) = &past.left.leader {
                                faces.show(ui, &l.portrait, &l.name, FACE, false);
                                ui.add_space(4.0);
                            }
                            ui.vertical(|ui| {
                                let who = capital(&who_led(c, &past.left));
                                ui.label(RichText::new(who).ty(Type::Lead).color(palette().gold));
                                let how = RichText::new(past.remembered(c)).ty(Type::Body);
                                ui.label(how.color(palette().parchment));
                            });
                        });
                        ui.add_space(12.0);

                        let full = ui.available_width();
                        let column = (full - GAP) / 2.0;
                        let room = screen.bottom() - ui.cursor().top() - FOOT;
                        let lay = |ui: &egui::Ui, size, room| {
                            let [a, b] = &text;
                            [a, b].map(|l| Laid::new(ui, l, size, column, room))
                        };
                        // Smaller print before a second page.
                        let mut laid = lay(ui, Type::Body, room);
                        if laid.iter().any(|l| l.pages.len() > 1) {
                            laid = lay(ui, Type::Small, room);
                        }
                        let mut pages = laid.iter().map(|l| l.pages.len()).max().unwrap_or(1);
                        if pages > 1 {
                            laid = lay(ui, Type::Small, room - TURNER);
                            pages = laid.iter().map(|l| l.pages.len()).max().unwrap_or(1);
                        }
                        *page = page.saturating_add_signed(turn as isize).min(pages - 1);
                        let height = laid.iter().map(Laid::height).fold(0.0, f32::max);
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(full, height), egui::Sense::hover());
                        resp.widget_info(|| {
                            let words: Vec<&str> = laid.iter().flat_map(Laid::read_out).collect();
                            egui::WidgetInfo::labeled(egui::Role::Label, true, words.join("\n"))
                        });
                        for (n, l) in laid.iter().enumerate() {
                            let x = rect.left() + n as f32 * (column + GAP);
                            l.paint(ui, *page, pos2(x, rect.top()));
                        }
                        if pages > 1 {
                            *page = page_turner(
                                ui,
                                [lang::t("inherit.page_back"), lang::t("inherit.page_on")],
                                *page,
                                pages,
                            );
                        }

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 12.0) / 2.0;
                            back |= menu_button(ui, lang::t("common.back"), w, false, false, t)
                                .clicked();
                            ui.add_space(4.0);
                            begin |= menu_button(
                                ui,
                                lang::t("title.start.next_leader"),
                                w,
                                true,
                                false,
                                t,
                            )
                            .clicked();
                        });
                        use crate::pad::{Prompt, prompt};
                        let aside = if pages > 1 {
                            lang::t("inherit.turn_hint")
                        } else {
                            ""
                        };
                        let hint = lang::fill(
                            "inherit.hint",
                            &[
                                ("turn", &aside),
                                ("confirm", &prompt(ui.ctx(), Prompt::Confirm)),
                                ("back", &prompt(ui.ctx(), Prompt::Back)),
                            ],
                        );
                        let hint = RichText::new(hint).ty(Type::Caption);
                        ui.label(hint.color(palette().muted));
                    });
                });
                // No scroll area here, so tell the UI walk if it spills.
                let bottom = card.response.rect.bottom();
                crate::fit::note("what-you-inherit", bottom - screen.bottom());
            });

        if shot {
            return;
        }
        if back {
            self.title.inherit.open = false;
            self.title.inherit.past = None;
            self.title.choosing = !c.scenarios.is_empty();
        } else if begin {
            self.title.inherit.open = false;
            self.open_leader();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        Content::load_dir(sim::find_content_dir().expect("content")).expect("loads")
    }

    fn past(c: &Content, ending: Ending, carried: &[&str], treasury: i32) -> Past {
        Past {
            left: Inheritance {
                leader: Some(c.leader_choices.default_leader()),
                ending,
                values: [("treasury".to_string(), treasury)].into(),
                carried: carried.iter().map(|f| f.to_string()).collect(),
                memoir: None,
            },
            lean: -1.0,
        }
    }

    #[test]
    fn the_columns_tell_laws_from_unfinished_business() {
        let c = content();
        let retired = Ending::Retired { terms: 2 };
        let p = past(&c, retired.clone(), &["oskel_dam", "imf_program"], 0);
        let [laws, rest] = columns(&c, &p.left, true);
        let said = |lines: &[Line], word: &str| {
            let hit = |l: &Line| matches!(l, Line::Decision(t) if t.contains(word));
            lines.iter().any(hit)
        };
        assert!(said(&laws, "Oskel") && !said(&laws, "loan"));
        assert!(said(&rest, "loan") && !said(&rest, "Oskel"));

        let [laws, rest] = columns(&c, &past(&c, retired, &[], 0).left, true);
        assert!(matches!(laws.as_slice(), [_, Line::Plain(_)]));
        assert!(matches!(rest.last(), Some(Line::Plain(_))));
    }

    #[test]
    fn hidden_stats_keep_the_treasury_figure_off_the_page() {
        let c = content();
        for left in [0, 40, 100] {
            let p = past(&c, Ending::Retired { terms: 2 }, &[], left);
            let digits = |hidden| {
                let text = treasury(&c, &p.left, hidden).unwrap();
                text.contains(|ch: char| ch.is_ascii_digit())
            };
            assert!(!digits(true) && digits(false));
        }
    }

    #[test]
    fn every_ending_is_remembered() {
        let c = content();
        let endings = [
            Ending::Retired { terms: 2 },
            Ending::LostElection {
                term: 1,
                share: 31.2,
            },
            Ending::Opposition { term: 1, seats: 40 },
            Ending::CabinetCollapse { resigned: vec![] },
            Ending::Collapse {
                meter: "treasury".into(),
                text: String::new(),
            },
            Ending::Scenario {
                quarters: 8,
                result: ScenarioResult::Met,
            },
        ];
        for e in endings {
            let text = past(&c, e, &[], 40).remembered(&c);
            assert!(!text.contains('{'), "{text}");
            assert!(text.ends_with("down as centre-left."), "{text}");
        }
    }
}
