//! "Which one was hardest for you?" (#699): asked once on the way out of the
//! game-over card, about the decisions the player spent longest on (see
//! `thinking.rs`), and the card they can save or copy to show a friend.
//! Nothing here is posted or sent, or says what came of a decision.

use super::game_over::OverChoice;
use crate::keys::Keys;
use crate::lang;
use crate::style::{Type, TypeExt, palette};
use crate::thinking::{Thinking, Thought};
use crate::widgets::frame::{Kind, Pixel};
use crate::widgets::icons::{self, Icon};
use crate::widgets::{CARD_WIDTH, DILEMMA_WIDTH, card, card_sized};
use eframe::egui::{self, Rect, RichText, Vec2, vec2};
use sim::Game;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The longest reason that can be given, in characters.
const MAX_WHY: usize = 140;
/// The outer card's margin.
const MARGIN: f32 = 20.0;

/// Where the player is with it.
#[derive(Clone, Default)]
struct State {
    asked: bool,
    open: bool,
    /// On the card rather than the question.
    on_card: bool,
    /// Which of the papers was hardest.
    pick: Option<usize>,
    why: String,
    typing: bool,
    /// "Don't give the story away" is off.
    tell: bool,
    /// The control Enter presses on the card, counted back from "Done".
    focus: usize,
    /// Where they were going when the question came up.
    going: Option<OverChoice>,
    /// What came of the last button pressed.
    note: Option<Result<String, String>>,
    shot: Option<Shot>,
}

/// A picture of the card on its way from the window.
#[derive(Clone)]
struct Shot {
    /// Where to save it; copied when there is nowhere.
    to: Option<PathBuf>,
    /// The card's place in the window, in pixels: x, y, width, height.
    at: [usize; 4],
    got: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

fn id() -> egui::Id {
    egui::Id::unique("hardest_decision")
}

fn state(ctx: &egui::Context) -> State {
    crate::memory::game(ctx).get(id()).unwrap_or_default()
}

pub(super) fn is_open(ctx: &egui::Context) -> bool {
    state(ctx).open
}

fn open(ctx: &egui::Context, going: Option<OverChoice>) {
    let new = State {
        asked: true,
        open: true,
        on_card: false,
        going,
        note: None,
        ..state(ctx)
    };
    crate::memory::game(ctx).set(id(), new);
}

/// The way in from the Legacy page, at the end of the row its heading is on:
/// the page is long, with no height to spare for a row of its own.
pub(super) fn open_button(ui: &mut egui::Ui) {
    let right = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(right, |ui| {
        if (ui.add(crate::style::button(lang::t("hardest.open")))).clicked() {
            open(ui.ctx(), None);
        }
    });
}

/// What the player asked for on the game-over card, or a stop at the
/// question the first time they leave it. `timed`: there is something to ask
/// about.
pub(super) fn ask_first(
    ctx: &egui::Context,
    timed: bool,
    choice: OverChoice,
    confirm: bool,
) -> OverChoice {
    let choice = match choice {
        OverChoice::Stay if confirm => OverChoice::Title,
        choice => choice,
    };
    let leaving = !matches!(
        choice,
        OverChoice::Stay | OverChoice::Writing | OverChoice::Published(_)
    );
    if leaving && timed && !state(ctx).asked {
        open(ctx, Some(choice));
        return OverChoice::Writing;
    }
    choice
}

/// The question, then the card. Returns where to go once they are done:
/// `Stay` is back to the game-over card.
pub(super) fn page(
    ui: &mut egui::Ui,
    game: &Game,
    papers: &[Thought],
    keys: Keys,
) -> Option<OverChoice> {
    let ctx = ui.ctx().clone();
    let mut st = state(&ctx);
    st.pick = st.pick.filter(|&n| n < papers.len());
    let done = match st.pick.filter(|_| st.on_card) {
        Some(n) => show_card(ui, game, &papers[n], keys, &mut st),
        None => ask(ui, game, papers, keys, &mut st),
    };
    let gone = (done || papers.is_empty()).then(|| {
        st.open = false;
        st.going.take().unwrap_or(OverChoice::Stay)
    });
    crate::memory::game(&ctx).set(id(), st);
    gone
}

fn date(game: &Game, turn: u32) -> String {
    sim::calendar::date_label(game.month_at(turn))
}

/// The question: the papers, and why. True for "Not now".
fn ask(ui: &mut egui::Ui, game: &Game, papers: &[Thought], keys: Keys, st: &mut State) -> bool {
    let mut left = false;
    // Space confirms like Enter, but not when it is typed into the reason.
    let text = |e: &egui::Event| matches!(e, egui::Event::Text(_));
    let typed = st.typing && ui.input(|i| i.events.iter().any(text));
    let confirm = keys.confirm && !typed;
    // Nor are digits typed there picks.
    if !st.typing {
        let all: Vec<usize> = (0..papers.len()).collect();
        let pick = crate::keys::select(&all, st.pick, keys);
        choose(st, pick);
    }
    card(ui, |ui| {
        let title = RichText::new(lang::t("hardest.title")).ty(Type::Heading);
        ui.label(title.color(palette().accent));
        ui.add_space(4.0);
        let intro = match papers.len() {
            1 => lang::t("hardest.one").to_string(),
            n => lang::fill("hardest.many", &[("decisions", &number(n))]),
        };
        ui.label(RichText::new(intro).ty(Type::Body));
        ui.add_space(8.0);
        for (n, paper) in papers.iter().enumerate() {
            if slip(ui, game, paper, st.pick == Some(n)) {
                choose(st, Some(n));
            }
            ui.add_space(4.0);
        }
        ui.add_space(6.0);
        ui.label(crate::style::section_text(lang::t("hardest.why")));
        let edit = egui::TextEdit::singleline(&mut st.why)
            .font(Type::Body.font())
            .text_color(palette().parchment)
            .hint_text(lang::t("hardest.why_hint"))
            .margin(egui::Margin::symmetric(10, 6))
            .desired_width(f32::INFINITY)
            .char_limit(MAX_WHY);
        st.typing = ui.add(edit).has_focus();
        ui.add_space(10.0);
        let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
        let labels = [
            lang::t("hardest.not_now").to_string(),
            lang::fill("hardest.make", &[("key", &enter)]),
        ];
        let ready = st.pick.is_some();
        ui.horizontal(|ui| {
            let w = crate::style::button_group_width(ui, &[&labels[0], &labels[1]]);
            let size = vec2(w, crate::widgets::BIG_BUTTON);
            let button = |i: usize| crate::style::button(labels[i].as_str()).min_size(size);
            left = ui.add(button(0)).clicked();
            let on = ui
                .add_enabled(ready, button(1))
                .on_disabled_hover_text(lang::t("hardest.pick_first"));
            if on.clicked() || (ready && confirm) {
                st.on_card = true;
                st.typing = false;
                st.focus = 0;
                st.note = None;
            }
        });
    });
    left
}

/// Pick a paper. The tick box starts on for each.
fn choose(st: &mut State, pick: Option<usize>) {
    if st.pick != pick {
        st.pick = pick;
        st.tell = false;
    }
}

fn number(n: usize) -> &'static str {
    match n {
        2 => lang::t("hardest.two"),
        _ => lang::t("hardest.three"),
    }
}

/// One paper to pick, true when it is.
fn slip(ui: &mut egui::Ui, game: &Game, paper: &Thought, on: bool) -> bool {
    let pal = palette();
    let (fill, outline) = match on {
        true => (pal.parchment, pal.stamp),
        false => (pal.manila, pal.outline),
    };
    let quiet = if on { pal.ink_faded } else { pal.ink_aside };
    let frame = Pixel::new(Kind::Paper).fill(fill).outline(outline).flat();
    let shown = frame.margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(&paper.title).ty(Type::Lead).color(pal.ink));
        let chose = paper.choice.as_deref().unwrap_or_default();
        let line = lang::fill(
            "common.you_chose",
            &[("date", &date(game, paper.turn)), ("choice", &chose)],
        );
        ui.label(RichText::new(line).ty(Type::Small).color(pal.ink));
        let time = lang::fill("hardest.spent", &[("time", &paper.time())]);
        ui.label(RichText::new(time).ty(Type::Small).color(quiet));
    });
    let id = ui.scope_id().with(("hardest", paper.turn, &paper.dilemma));
    let hit = ui.interact(shown.response.rect, id, egui::Sense::click());
    let label = &paper.title;
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// How much of a story a paper gives away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Story {
    /// Any player may meet it.
    None,
    /// It only comes up later in a longer story.
    Long,
    /// A secret briefing.
    Secret,
}

impl Story {
    fn of(game: &Game, dilemma: &str) -> Story {
        match game.content.dilemma(dilemma) {
            Some(d) if d.classified.is_some() => Story::Secret,
            Some(d) if d.followup_only => Story::Long,
            _ => Story::None,
        }
    }
}

/// The words on the card.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    heading: String,
    date: Option<String>,
    text: Option<String>,
    /// Every option, and whether it was the one taken.
    options: Vec<(String, bool)>,
    time: String,
    why: Option<String>,
    closing: &'static str,
    game: String,
}

impl Card {
    /// `hide`: don't give the story away.
    fn of(game: &Game, paper: &Thought, why: &str, hide: bool) -> Card {
        let why = why.trim();
        let story = match hide {
            true => Story::of(game, &paper.dilemma),
            false => Story::None,
        };
        let told = story == Story::None;
        let option = |o: &String| (o.clone(), Some(o) == paper.choice.as_ref());
        Card {
            heading: match story {
                Story::None => paper.title.clone(),
                Story::Long => lang::t("hardest.card.long_story").into(),
                Story::Secret => lang::t("hardest.card.secret").into(),
            },
            date: told.then(|| date(game, paper.turn)),
            text: told.then(|| paper.text.clone()),
            options: match told {
                true => paper.options.iter().map(option).collect(),
                false => Vec::new(),
            },
            time: lang::fill("hardest.card.spent", &[("time", &paper.time())]),
            why: (!why.is_empty()).then(|| lang::fill("hardest.card.why", &[("why", &why)])),
            closing: match told {
                true => lang::t("hardest.card.ask"),
                false => lang::t("hardest.card.ask_secret"),
            },
            game: game.content.world.game.title.clone(),
        }
    }

    /// The same words, to paste into a message.
    fn words(&self) -> String {
        let mut out = vec![format!("{}: {}", lang::t("hardest.card.top"), self.heading)];
        out.extend(self.date.clone());
        if let Some(text) = &self.text {
            out.push(format!("\n{text}\n"));
        }
        for (label, mine) in &self.options {
            out.push(format!("- {}", option_words(label, *mine)));
        }
        out.push(format!("\n{}", self.time));
        out.extend(self.why.clone());
        out.push(format!("\n{}\n{}", self.closing, self.game));
        out.join("\n")
    }

    /// Print it `width` wide with its text set in `ty`. Returns its place.
    fn print(&self, ui: &mut egui::Ui, ty: Type, width: f32) -> Rect {
        let pal = palette();
        let small = if ty == Type::Caption { ty } else { Type::Small };
        let gap = if ty == Type::Body { 6.0 } else { 3.0 };
        let paper = Pixel::new(Kind::Paper).fill(pal.parchment).flat();
        let shown = paper
            .margin(egui::Margin::symmetric(18, 12))
            .show(ui, |ui| {
                ui.set_width(width - 44.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(lang::t("hardest.card.top"))
                        .ty(Type::Label)
                        .color(pal.ink_faded),
                );
                let heading = RichText::new(&self.heading).ty(Type::Heading);
                ui.label(heading.color(pal.stamp));
                if let Some(date) = &self.date {
                    ui.label(RichText::new(date).ty(small).color(pal.ink_faded));
                }
                for text in self.text.iter().flat_map(|t| t.split("\n\n")) {
                    ui.add_space(gap);
                    ui.label(RichText::new(text).ty(ty).color(pal.ink));
                }
                if !self.options.is_empty() {
                    ui.add_space(gap);
                }
                for (label, mine) in &self.options {
                    let (icon, ink) = match mine {
                        true => (Icon::BoxTicked, pal.stamp),
                        false => (Icon::Box, pal.ink),
                    };
                    let text = RichText::new(option_words(label, *mine)).color(ink);
                    icons::icon_label(ui, (icon, pal.parchment), text, ty);
                }
                ui.add_space(gap);
                ui.label(RichText::new(&self.time).ty(ty).color(pal.ink));
                if let Some(why) = &self.why {
                    ui.label(RichText::new(why).ty(ty).color(pal.ink));
                }
                ui.add_space(gap);
                ui.label(RichText::new(self.closing).ty(Type::Label).color(pal.ink));
                ui.label(RichText::new(&self.game).ty(small).color(pal.ink_faded));
            });
        shown.response.rect
    }

    /// How tall it would print.
    fn height(&self, ui: &mut egui::Ui, ty: Type, width: f32) -> f32 {
        let at = Rect::from_min_size(ui.cursor().min, vec2(width, f32::INFINITY));
        let probe = egui::UiBuilder::new().max_rect(at).invisible();
        let layout = egui::Layout::top_down(egui::Align::Min);
        self.print(&mut ui.new_child(probe.layout(layout)), ty, width)
            .height()
    }
}

/// An option on the card, marked if it is the one taken.
fn option_words(label: &str, mine: bool) -> String {
    match mine {
        true => lang::fill("hardest.card.mine", &[("option", &label)]),
        false => label.to_string(),
    }
}

/// What a control on the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Tell,
    Save,
    CopyPicture,
    CopyText,
    Back,
    Done,
}

/// The card and what can be done with it. True for "Done".
fn show_card(ui: &mut egui::Ui, game: &Game, paper: &Thought, keys: Keys, st: &mut State) -> bool {
    let ctx = ui.ctx().clone();
    develop(&ctx, st);
    let secret = Story::of(game, &paper.dilemma) != Story::None;
    let words = Card::of(game, paper, &st.why, secret && !st.tell);
    let mut controls = vec![
        Press::Save,
        Press::CopyPicture,
        Press::CopyText,
        Press::Back,
        Press::Done,
    ];
    if secret {
        controls.insert(0, Press::Tell);
    }
    // The arrows move along the controls, and Enter presses one.
    let count = controls.len() as i32;
    st.focus = (st.focus as i32 - keys.step).rem_euclid(count) as usize;
    let lit = controls[controls.len() - 1 - st.focus];
    let mut pressed = keys.confirm.then_some(lit);

    // A long paper gets a wider card, then smaller print, to stay on one
    // screen: the picture is only what the window shows.
    let foot_id = egui::Id::unique("hardest_card_foot");
    let foot: f32 = crate::memory::game(&ctx).get(foot_id).unwrap_or(90.0);
    let sides = 2.0 * (MARGIN + crate::widgets::frame::EDGE);
    let bottom = ui.clip_rect().bottom();
    let room = bottom - ui.cursor().top() - sides - foot - SHADOW;
    let wide = ui.available_width().min(DILEMMA_WIDTH);
    let normal = wide.min(CARD_WIDTH);
    let sizes = [
        (normal, Type::Body),
        (wide, Type::Body),
        (wide, Type::Small),
        (wide, Type::Caption),
    ];
    let fits = |(w, ty): &(f32, Type)| words.height(ui, *ty, w - sides) <= room;
    let fitting = sizes.into_iter().find(fits);
    let (width, ty) = fitting.unwrap_or(sizes[3]);

    let mut place = Rect::NOTHING;
    card_sized(ui, width, MARGIN, |ui| {
        place = words.print(ui, ty, width - sides);
        let top = ui.cursor().top();
        ui.add_space(4.0);
        let (note, ink) = match &st.note {
            Some(Ok(note)) => (note.as_str(), palette().good),
            Some(Err(note)) => (note.as_str(), palette().bad),
            // Until something is pressed.
            None => (lang::t("hardest.card.private"), palette().muted),
        };
        ui.label(RichText::new(note).ty(Type::Caption).color(ink));
        if secret {
            let mut hide = !st.tell;
            let text = RichText::new(lang::t("hardest.card.hide")).ty(Type::Body);
            let text = match lit == Press::Tell {
                true => text.color(palette().gold),
                false => text,
            };
            if icons::checkbox(ui, &mut hide, text).changed() {
                pressed = Some(Press::Tell);
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut button = |ui: &mut egui::Ui, on: bool, label: &str, press: Press| {
                let button = crate::style::button(label).selected(lit == press);
                let resp = ui.add_enabled(on, button.min_size(Vec2::new(0.0, 36.0)));
                let resp = resp.on_disabled_hover_text(lang::t("hardest.card.too_small"));
                if resp.clicked() {
                    pressed = Some(press);
                }
            };
            let whole = fitting.is_some();
            button(ui, whole, lang::t("hardest.card.save"), Press::Save);
            button(
                ui,
                whole,
                lang::t("hardest.card.copy_picture"),
                Press::CopyPicture,
            );
            button(ui, true, lang::t("hardest.card.copy_text"), Press::CopyText);
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| {
                button(ui, true, lang::t("hardest.card.done"), Press::Done);
                button(ui, true, lang::t("common.back"), Press::Back);
            });
        });
        let used = ui.min_rect().bottom() - top;
        if (used - foot).abs() > 0.5 {
            crate::memory::game(&ctx).set(foot_id, used);
            ctx.request_repaint();
        }
    });

    match pressed {
        Some(Press::Tell) => {
            st.tell = !st.tell;
            st.note = None;
        }
        Some(Press::Save | Press::CopyPicture) if fitting.is_none() => {}
        Some(Press::Save) => match crate::save::save_dir() {
            Some(dir) => {
                let name = format!("seed-{}-turn-{}", game.state.seed, paper.turn + 1);
                snap(&ctx, st, place, Some(free_path(&dir.join("cards"), &name)));
            }
            None => st.note = Some(Err(lang::t("hardest.card.no_folder").into())),
        },
        Some(Press::CopyPicture) => snap(&ctx, st, place, None),
        Some(Press::CopyText) => {
            ctx.copy_text(words.words());
            st.note = Some(Ok(lang::t("hardest.card.copied_text").into()));
        }
        Some(Press::Back) => st.on_card = false,
        Some(Press::Done) => return true,
        None => {}
    }
    false
}

/// The outer card's shadow and a gap to the window's edge.
const SHADOW: f32 = 18.0;

/// `name.png` in `dir`, or `name-2.png` and so on: no card is written over.
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let numbered = (2..).map(|n| dir.join(format!("{name}-{n}.png")));
    std::iter::once(dir.join(format!("{name}.png")))
        .chain(numbered)
        .find(|p| !p.exists())
        .expect("a free name")
}

/// Ask the window for a picture of itself, to cut the card out of.
fn snap(ctx: &egui::Context, st: &mut State, place: Rect, to: Option<PathBuf>) {
    let px = |v: f32| (v * ctx.pixels_per_point()).round().max(0.0) as usize;
    let (x, y) = (px(place.left()), px(place.top()));
    let at = [x, y, px(place.right()) - x, px(place.bottom()) - y];
    let got = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&got);
    let repaint = ctx.clone();
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
        egui::ScreenshotCallback::new(move |img| {
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(img);
            }
            repaint.request_repaint();
        }),
    ));
    st.shot = Some(Shot { to, at, got });
}

/// Once the picture is in, save or copy it.
fn develop(ctx: &egui::Context, st: &mut State) {
    let Some(shot) = &st.shot else { return };
    let Some(img) = shot.got.lock().ok().and_then(|mut got| got.take()) else {
        return;
    };
    let picture = cut(&img, shot.at);
    st.note = Some(match &shot.to {
        None => {
            ctx.copy_image(picture);
            Ok(lang::t("hardest.card.copied_picture").into())
        }
        Some(path) => match write(path, &picture) {
            Ok(()) => Ok(lang::fill(
                "hardest.card.saved",
                &[("path", &path.display())],
            )),
            Err(e) => Err(lang::fill("hardest.card.not_saved", &[("why", &e)])),
        },
    });
    st.shot = None;
}

fn cut(img: &egui::ColorImage, [x, y, w, h]: [usize; 4]) -> egui::ColorImage {
    let (x, y) = (x.min(img.width()), y.min(img.height()));
    let size = [w.min(img.width() - x), h.min(img.height() - y)];
    img.region_by_pixels([x, y], size)
}

fn write(path: &Path, img: &egui::ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::screenshot::save_png(path, img)
}

/// `--hardest`: what to open, with invented times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HardestShot {
    /// The Legacy page, with its button.
    Legacy,
    /// The question, nothing picked yet.
    Ask,
    /// The question, answered.
    Pick,
    /// The card of the wordiest paper anyone may meet.
    Card,
    /// A secret briefing's card, not giving it away.
    Secret,
    /// The same for a later part of a story.
    Story,
}

/// A reason for screenshots, as long as one can be.
const WHY: &str = "Whichever way I went, somebody who had trusted me was going to pay for it, and I still don't know if I picked the right people to let down."; // lang-ok: only for screenshots

impl HardestShot {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "legacy" => HardestShot::Legacy,
            "ask" => HardestShot::Ask,
            "pick" => HardestShot::Pick,
            "card" => HardestShot::Card,
            "secret" => HardestShot::Secret,
            "story" => HardestShot::Story,
            _ => return None,
        })
    }

    /// Open it on the game-over card.
    pub(crate) fn set(
        self,
        ctx: &egui::Context,
        game: &Game,
        thinking: &mut Thinking,
    ) -> Result<(), &'static str> {
        thinking.catch_up(game);
        let wanted = match self {
            HardestShot::Card => Some(Story::None),
            HardestShot::Secret => Some(Story::Secret),
            HardestShot::Story => Some(Story::Long),
            _ => None,
        };
        if let Some(story) = wanted
            && !thinking.favour(|t| match Story::of(game, &t.dilemma) == story {
                true => t.words,
                false => 0,
            })
        {
            return Err("no decision like that in this game"); // lang-ok: read on the command line
        }
        if thinking.hardest().is_empty() {
            return Err("no decisions were timed"); // lang-ok: read on the command line
        }
        // The question is still to come on the way out.
        if self == HardestShot::Legacy {
            return Ok(());
        }
        let picked = self != HardestShot::Ask;
        let st = State {
            asked: true,
            open: true,
            on_card: wanted.is_some(),
            pick: picked.then_some(0),
            why: if picked { WHY.into() } else { String::new() },
            ..State::default()
        };
        crate::memory::game(ctx).set(id(), st);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
