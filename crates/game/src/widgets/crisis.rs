//! A long crisis (#569) between its papers: the folder pinned to the desk,
//! the window it opens with what you decided and what it cost, and which
//! turns the Chronicle and the calendar mark (#570). You hear how it stands
//! from the minister in charge, in words: its severity is never a number on
//! screen.

use super::frame::{Kind, Pixel};
use super::{changes_row_in, when};
use crate::fit::ShowFit;
use crate::lang;
use crate::pad::{Prompt, prompt};
use crate::portraits::Portraits;
use crate::style::{Type, TypeExt, large_text, palette};
use eframe::egui::{self, Color32, Pos2, Rangef, Rect, RichText, Sense, Vec2};
use sim::content::Effects;
use sim::game::LogEntry;
use sim::{CrisisDef, CrisisRun, Game, Heading};
use std::collections::BTreeSet;

/// The folder's margin around its words.
const PAD: Vec2 = Vec2::new(14.0, 6.0);
/// Between its title and the line below, and between it and the paper.
const LEADING: f32 = 3.0;
const GAP: f32 = 10.0;
/// The slim folder's margin, for a paper that fills the desk.
const SLIM: Vec2 = Vec2::new(10.0, 2.0);
/// Width of the window's text, and its minister's portrait.
const WIDTH: f32 = 560.0;
const WIDTH_LARGE: f32 = 800.0;
/// Height the window keeps for its title bar and the screen around it.
const CHROME: f32 = 110.0;
const PORTRAIT: f32 = 64.0;
/// Most reasons the minister gives at once.
const REASONS: usize = 2;

/// The tab of a crisis's paper, so it isn't taken for the turn's ordinary
/// one, which has the same number.
pub(super) fn paper_tab(game: &Game) -> Option<String> {
    let (def, run) = game.crisis().filter(|_| game.crisis_turn())?;
    Some(lang::fill(
        "crisis.tab",
        &[
            ("n", &(run.sittings.len() + 1)),
            ("of", &game.crisis_stages(def).len()),
        ],
    ))
}

/// Whether `dilemma` is a paper of a crisis this game has had.
pub(super) fn is_paper(game: &Game, dilemma: &str) -> bool {
    let mut had = game.state.crises.iter();
    had.any(|r| r.sittings.iter().any(|s| s.decision.dilemma == dilemma))
}

/// The title of the crisis `entry` is part of: your decision on one of its
/// papers, its start or its end.
pub(super) fn entry_of<'a>(game: &'a Game, entry: &LogEntry) -> Option<&'a str> {
    game.state.crises.iter().find_map(|run| {
        let def = game.content.crisis(&run.id)?;
        let decided = run
            .sittings
            .iter()
            .any(|s| s.decision.turn == entry.turn && s.decision.log_text() == entry.text);
        let ended = run
            .outcome
            .is_some_and(|how| def.end(how).text.trim() == entry.text);
        let ours = entry.origin.is_none() && (decided || ended || def.intro.trim() == entry.text);
        ours.then_some(def.title.as_str())
    })
}

/// The months with a crisis's paper: those you have decided, and the one
/// the running crisis brings next.
pub(super) fn months(game: &Game) -> BTreeSet<u32> {
    let decided = game.state.crises.iter().flat_map(|r| &r.sittings);
    let next = game.crisis().map(|(_, run)| next_turn(game, run));
    decided
        .map(|s| s.decision.turn)
        .chain(next)
        .map(|turn| game.month_at(turn))
        .collect()
}

/// The turn its next paper comes.
fn next_turn(game: &Game, run: &CrisisRun) -> u32 {
    run.due.max(game.state.turn)
}

/// Which way it is going, for the folder's label.
fn heading_word(h: Heading) -> &'static str {
    match h {
        Heading::Begun => lang::t("crisis.way.begun"),
        Heading::Better => lang::t("crisis.way.better"),
        Heading::Steady => lang::t("crisis.way.steady"),
        Heading::Worse => lang::t("crisis.way.worse"),
    }
}

/// The same in ink on the slim folder's pale paper. The words carry it without the colour.
fn heading_ink(h: Heading) -> Color32 {
    match h {
        Heading::Better => palette().ink_good,
        Heading::Worse => palette().ink_bad,
        Heading::Begun | Heading::Steady => palette().ink,
    }
}

/// How the minister in charge puts it: how bad it is, which way it is going
/// and what is moving it.
fn told(game: &Game, def: &CrisisDef, run: &CrisisRun) -> String {
    let (state, bad) = match run.severity {
        ..25 => (lang::t("crisis.state.over"), false),
        25..50 => (lang::t("crisis.state.contained"), false),
        50..75 => (lang::t("crisis.state.serious"), true),
        _ => (lang::t("crisis.state.losing"), true),
    };
    let values: &[lang::Value] = &[("state", &state)];
    let sentence = match def.heading(run) {
        Heading::Begun => lang::fill("crisis.told.begun", values),
        Heading::Better if bad => lang::fill("crisis.told.but_better", values),
        Heading::Better => lang::fill("crisis.told.and_better", values),
        Heading::Steady => lang::fill("crisis.told.steady", values),
        Heading::Worse if bad => lang::fill("crisis.told.and_worse", values),
        Heading::Worse => lang::fill("crisis.told.but_worse", values),
    };
    // Only reasons that go with the way it is going.
    let mut pushes = game.crisis_pushes();
    pushes.retain(|p| match def.heading(run) {
        Heading::Better => p.severity < 0,
        Heading::Worse => p.severity > 0,
        Heading::Begun | Heading::Steady => true,
    });
    pushes.sort_by_key(|p| std::cmp::Reverse(p.severity.abs()));
    let whys = pushes.iter().take(REASONS).map(|p| p.why.trim());
    std::iter::once(sentence.as_str())
        .chain(whys)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Everything your decisions on it have cost, meter by meter.
fn total(run: &CrisisRun) -> Effects {
    let mut sum = Effects::new();
    for (meter, cost) in run.sittings.iter().flat_map(|s| &s.costs) {
        *sum.entry(meter.clone()).or_default() -= cost;
    }
    sum
}

/// Where the desk has room for the folder, in points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FolderPlace {
    /// The foot of the paper, the top edge of the desk (0 without one) and
    /// the bottom of the window.
    pub paper: f32,
    pub desk: f32,
    pub bottom: f32,
    /// Between the telephone and the in-tray.
    pub across: Rangef,
    /// The middle of the paper.
    pub centre: f32,
}

impl FolderPlace {
    /// Where a folder `size` goes: below the paper, and on the desk rather
    /// than up on the wall. `None` if the paper leaves no room for it.
    fn fit(&self, size: Vec2) -> Option<Rect> {
        let top = (self.paper + GAP).max(self.desk - size.y / 2.0);
        (top + size.y + 2.0 <= self.bottom).then(|| self.at(top, size))
    }

    /// Hard against the bottom of the window, over the paper's edge.
    fn foot(&self, size: Vec2) -> Rect {
        self.at(self.bottom - size.y, size)
    }

    fn at(&self, top: f32, size: Vec2) -> Rect {
        let half = size.x / 2.0;
        let lo = self.across.min + half;
        let hi = (self.across.max - half).max(lo);
        let x = self.centre.clamp(lo, hi) - half;
        Rect::from_min_size(Pos2::new(x, top), size)
    }
}

/// The height the folder wants below the paper.
pub(crate) fn folder_room(ui: &egui::Ui, game: &Game) -> f32 {
    let Some((def, _)) = game.crisis() else {
        return 0.0;
    };
    let line = |ty: Type| {
        let font = ty.font();
        ui.painter()
            .layout_no_wrap(def.title.clone(), font, palette().ink)
            .size()
            .y
    };
    line(Type::Label) + LEADING + line(Type::Small) + 2.0 * PAD.y + GAP + 2.0
}

/// The running crisis's folder, on the desk below the paper: its name, its
/// stage and which way its minister says it is going. A paper that fills
/// the window leaves it one slim line. Returns whether it was clicked.
pub(crate) fn crisis_folder(ui: &mut egui::Ui, game: &Game, place: FolderPlace) -> bool {
    let Some((def, run)) = game.crisis() else {
        return false;
    };
    let ink = palette().ink;
    let heading = def.heading(run);
    let way = heading_word(heading);
    let n = run.sittings.len();
    let stages = game.crisis_stages(def);
    let stage = lang::fill("crisis.stage", &[("n", &(n + 1)), ("of", &stages.len())]);
    let name = stages.get(n).map_or("", |s| s.name.as_str());
    let who = game.minister_name(&def.advisor);
    let key = prompt(ui.ctx(), Prompt::Crisis);
    let lay = |text: String, ty: Type, color: Color32| {
        ui.painter().layout_no_wrap(text, ty.font(), color)
    };
    // The longest wording that fits between the telephone and the in-tray.
    let room = place.across.span() - 2.0 * PAD.x - 2.0 * GAP;
    let fitting = |words: Vec<String>, ty: Type, color: Color32| {
        let mut laid = words.into_iter().map(|w| lay(w, ty, color)).peekable();
        loop {
            let g = laid.next()?;
            if g.size().x <= room || laid.peek().is_none() {
                return Some(g);
            }
        }
    };
    let title = lay(def.title.to_uppercase(), Type::Label, ink);
    let line = fitting(
        vec![
            lang::fill(
                "crisis.folder.full",
                &[
                    ("stage", &stage),
                    ("name", &name),
                    ("who", &who),
                    ("way", &way),
                    ("key", &key),
                ],
            ),
            lang::fill(
                "crisis.folder.no_key",
                &[
                    ("stage", &stage),
                    ("name", &name),
                    ("who", &who),
                    ("way", &way),
                ],
            ),
            lang::fill(
                "crisis.folder.short",
                &[("stage", &stage), ("who", &who), ("way", &way)],
            ),
            format!("{stage}, {way}"),
        ],
        Type::Small,
        ink,
    );
    let slim = fitting(
        vec![
            lang::fill(
                "crisis.folder.slim",
                &[
                    ("title", &def.title),
                    ("stage", &stage),
                    ("way", &way),
                    ("key", &key),
                ],
            ),
            format!("{} · {stage}, {way}", def.title),
            format!("{stage}, {way}"),
        ],
        Type::Caption,
        heading_ink(heading),
    );
    let (Some(line), Some(slim)) = (line, slim) else {
        return false;
    };
    let size = Vec2::new(
        title.size().x.max(line.size().x),
        title.size().y + LEADING + line.size().y,
    ) + 2.0 * PAD;
    let ppp = ui.ctx().pixels_per_point();
    let full = place.fit(size);
    let rect = full.unwrap_or_else(|| place.foot(slim.size() + 2.0 * SLIM));
    let rect = Rect::from_min_size(crate::assets::snap(rect.min, ppp), rect.size());
    let r = ui
        .interact(rect, egui::Id::unique("crisis-folder"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(lang::fill(
            "crisis.folder.hint",
            &[("title", &def.title), ("key", &key)],
        ));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &def.title));
    let p = ui.painter();
    let paper = Pixel::new(Kind::Paper);
    if full.is_some() {
        p.extend(paper.shapes(rect));
        let centred = |g: &egui::Galley, y: f32| Pos2::new(rect.center().x - g.size().x / 2.0, y);
        let below = rect.min.y + PAD.y + title.size().y + LEADING;
        p.galley(centred(&title, rect.min.y + PAD.y), title.clone(), ink);
        p.galley(centred(&line, below), line.clone(), ink);
        // The brass pin that holds it to the desk.
        let px = (2.0 * ppp).round() / ppp;
        let pin = crate::assets::snap(rect.min + Vec2::splat(PAD.y), ppp);
        let head = Rect::from_min_size(pin, Vec2::splat(3.0 * px));
        p.rect_filled(
            head.translate(Vec2::splat(px / 2.0)),
            0.0,
            palette().outline,
        );
        p.rect_filled(head, 0.0, palette().stamp);
        p.rect_filled(
            Rect::from_min_size(pin, Vec2::splat(px)),
            0.0,
            palette().parchment,
        );
    } else {
        p.rect_filled(rect.expand(1.0), 0.0, palette().outline);
        p.rect_filled(rect, 0.0, palette().parchment);
        p.galley(rect.min + SLIM, slim, ink);
    }
    if r.hovered() || r.has_focus() {
        let edge = egui::Stroke::new(2.0, palette().gold);
        p.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Outside);
    }
    r.clicked()
}

/// The open folder: how it stands in its minister's words, then each stage
/// you have decided and its price.
pub(crate) fn crisis_section(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    hidden: bool,
) {
    let Some((def, run)) = game.crisis() else {
        return;
    };
    let screen = ui.ctx().content_rect();
    let width = if large_text() { WIDTH_LARGE } else { WIDTH };
    ui.set_width(width.min(screen.width() - 80.0));
    ui.label(crate::style::section_text(&def.title.to_uppercase()));
    ui.add_space(4.0);
    let seat = &def.advisor;
    let who = game.minister_name(seat);
    let role = game.content.advisor(seat).map_or("", |a| a.role.as_str());
    let gone = !game.in_cabinet(seat);
    ui.horizontal_top(|ui| {
        portraits.show(ui, &game.portrait_id(seat), who, PORTRAIT, gone);
        ui.vertical(|ui| {
            let by = if gone {
                lang::fill("ministries.seat_empty", &[("role", &role)])
            } else {
                format!("{who} · {role}")
            };
            ui.label(RichText::new(by).ty(Type::Small).color(palette().accent));
            let said = told(game, def, run);
            ui.label(RichText::new(format!("“{said}”")).italics());
        });
    });
    ui.add_space(4.0);
    let n = run.sittings.len();
    let stages = game.crisis_stages(def);
    let next = stages.get(n).map_or("", |s| s.name.as_str());
    let comes = if game.crisis_turn() {
        lang::t("crisis.paper.now").to_string()
    } else if next_turn(game, run) == game.state.turn {
        lang::t("crisis.paper.next").to_string()
    } else {
        let month = game.month_at(next_turn(game, run));
        lang::fill(
            "crisis.paper.due",
            &[("date", &sim::calendar::date_label(month))],
        )
    };
    let of = stages.len();
    ui.label(
        RichText::new(lang::fill(
            "crisis.stage_next",
            &[
                ("n", &(n + 1)),
                ("of", &of),
                ("next", &next),
                ("comes", &comes),
            ],
        ))
        .ty(Type::Small),
    );
    ui.add_space(4.0);
    ui.separator();
    if n == 0 {
        ui.label(lang::t("crisis.nothing_yet"));
        return;
    }
    let inks = (palette().good, palette().bad);
    let cost = |ui: &mut egui::Ui, fx: &Effects| {
        if fx.is_empty() {
            let free = RichText::new(lang::t("crisis.free")).ty(Type::Caption);
            ui.label(free.color(palette().muted));
        } else {
            changes_row_in(ui, &game.content, fx, hidden, inks);
        }
    };
    let max = (screen.height() - CHROME - ui.min_rect().height()).max(120.0);
    egui::ScrollArea::vertical()
        .max_height(max)
        .min_scrolled_height(max)
        .show_fit(ui, "crisis-folder", |ui| {
            for (s, stage) in run.sittings.iter().zip(&stages) {
                // The price goes beside the stage, so six of them still fit.
                ui.horizontal(|ui| {
                    let date = when(game, s.decision.turn);
                    ui.label(
                        RichText::new(format!("{} · {date}", stage.name))
                            .ty(Type::Caption)
                            .color(palette().muted),
                    );
                    let paid = s.costs.iter().map(|(k, v)| (k.clone(), -v)).collect();
                    cost(ui, &paid);
                });
                ui.label(&s.decision.choice);
                ui.add_space(4.0);
            }
            ui.separator();
            ui.label(
                RichText::new(lang::t("crisis.cost"))
                    .ty(Type::Small)
                    .strong(),
            );
            cost(ui, &total(run));
        });
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::sync::Arc;

    /// A game with the fixture crisis, which starts on its second turn.
    pub(in crate::widgets) fn game(seed: u64) -> Game {
        let dir = sim::find_content_dir().expect("content");
        let c = sim::Content::load_dir(dir).expect("loads");
        // One paper a turn, so its turns fall where the tests expect.
        let c = c.with_evenings(false);
        let c = c.with_file(crate::CRISIS_FIXTURE).expect("parses");
        Game::new(Arc::new(c), seed)
    }

    #[test]
    fn the_fixture_is_valid() {
        let g = game(3);
        let wrong: Vec<_> = sim::validate::validate(&g.content)
            .into_iter()
            .filter(|i| i.severity == sim::validate::Severity::Error)
            .map(|i| format!("{}: {}", i.location, i.message))
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn a_game_without_a_crisis_shows_nothing() {
        let g = game(3);
        assert!(g.crisis().is_none());
        assert_eq!(paper_tab(&g), None);
        assert!(months(&g).is_empty());
        assert!(!g.state.log.iter().any(|e| entry_of(&g, e).is_some()));
    }

    #[test]
    fn crisis_turns_are_marked_and_costs_add_up() {
        let mut g = game(3);
        g.choose(0).expect("choose");
        g.choose(0).expect("choose");
        assert_eq!(paper_tab(&g).as_deref(), Some("CRISIS PAPER · 1 OF 6"));
        // Its start is in the chronicle under its name.
        let named = |g: &Game| {
            g.state
                .log
                .iter()
                .filter(|e| entry_of(g, e).is_some())
                .count()
        };
        assert_eq!(named(&g), 1);
        assert_eq!(months(&g).len(), 1);
        g.choose(0).expect("choose");
        assert_eq!(paper_tab(&g), None);
        assert_eq!(named(&g), 2);
        // The month decided, and the one that brings the next paper.
        let want = BTreeSet::from([g.month_at(1), g.month_at(2)]);
        assert_eq!(months(&g), want);
        g.choose(0).expect("choose");
        g.choose(0).expect("choose");
        let (_, run) = g.crisis().expect("running");
        assert_eq!(run.sittings.len(), 2);
        assert_eq!(total(run)["treasury"], -run.spent("treasury"));
        assert!(is_paper(&g, &run.sittings[0].decision.dilemma));
    }

    #[test]
    fn the_folder_keeps_off_the_paper_until_there_is_no_room() {
        let size = Vec2::new(400.0, 40.0);
        let place = FolderPlace {
            paper: 680.0,
            desk: 740.0,
            bottom: 800.0,
            across: Rangef::new(400.0, 1100.0),
            centre: 765.0,
        };
        let r = place.fit(size).expect("room");
        assert!(r.top() >= 690.0 && r.bottom() <= 800.0 && r.bottom() > 740.0);
        // A paper that ends high up doesn't leave the folder on the wall.
        let high = FolderPlace {
            paper: 300.0,
            ..place
        };
        assert_eq!(high.fit(size).map(|r| r.center().y), Some(740.0));
        // A full desk: no room but the foot of the window.
        let full = FolderPlace {
            paper: 780.0,
            ..place
        };
        assert_eq!(full.fit(size), None);
        assert_eq!(full.foot(Vec2::new(300.0, 20.0)).bottom(), 800.0);
        // Never over the telephone.
        let aside = FolderPlace {
            centre: 420.0,
            ..place
        };
        assert_eq!(aside.foot(size).left(), 400.0);
    }
}
