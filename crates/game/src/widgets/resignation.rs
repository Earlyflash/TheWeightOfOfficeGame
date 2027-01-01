//! The resignation page (#381): when a minister walks out, the morning
//! paper opens on their face and their letter before any of the news, so
//! the player feels the loss instead of finding it in a list. The letter is
//! in their own voice and names the decisions that drove them out: the one
//! that broke them, quoting what they warned at the time, and up to two
//! earlier ones they argued against.

use super::report::kicker;
use crate::lang;
use crate::portraits::Portraits;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, RichText};
use sim::content::Stance;
use sim::{Game, TurnReport};

/// Earlier decisions the letter names besides the last straw.
const EARLIER: usize = 2;
/// A confidence hit this size is content's way of pushing a minister out
/// (`confidence = { seat = -100 }` on a "sack them" option): their letter
/// answers a demand rather than announcing a walk-out.
const PUSHED: i32 = -100;

/// A letter of more characters than this is a long one.
const LONG_LETTER: usize = 360;

/// One minister who resigned this turn, as the page shows them.
pub(super) struct Departure {
    pub name: String,
    /// Their ministry's full title.
    pub role: String,
    pub face: String,
    pub letter: Vec<String>,
}

/// Who held `advisor`'s seat when they resigned, and their face: the seat
/// may already have a newcomer in it.
pub(super) fn who_left(game: &Game, r: &TurnReport, advisor: &str) -> (String, String) {
    match r.appointments.iter().find(|ap| ap.advisor == advisor) {
        Some(ap) => {
            let n = game.state.appointed.get(advisor).copied().unwrap_or(0);
            (
                ap.replaces.clone(),
                game.holder_portrait_id(advisor, n.saturating_sub(1)),
            )
        }
        None => (
            game.minister_name(advisor).to_string(),
            game.portrait_id(advisor),
        ),
    }
}

/// Everyone who resigned in this report, in the order they went.
pub(super) fn departures(game: &Game, r: &TurnReport) -> Vec<Departure> {
    let leader = &game.content.leader_address();
    r.cabinet
        .iter()
        .filter(|c| c.resigned)
        .map(|c| {
            let (name, face) = who_left(game, r, &c.advisor);
            let role = game
                .content
                .advisor(&c.advisor)
                .map_or_else(String::new, |a| a.role.clone());
            let warned = |o: &sim::game::Origin| -> Option<String> {
                let d = game.content.dilemma(&o.dilemma)?;
                let choice = d.options.iter().find(|x| x.label == o.choice)?;
                choice
                    .advice
                    .iter()
                    .find(|a| a.advisor == c.advisor && a.stance == Stance::Against)
                    .map(|a| a.text.trim().to_string())
            };
            let last = super::report::decision(game, r);
            let now = last.map(|o| (bare(&o.title), o.choice.as_str(), warned(o)));
            // Earlier warnings only from the minister who first held the
            // seat: the history doesn't say who sat in it before that.
            let installed = r.appointments.iter().any(|ap| ap.advisor == c.advisor);
            let held = game.state.appointed.get(&c.advisor).copied().unwrap_or(0);
            let first_holder = held <= u32::from(installed);
            let mut earlier: Vec<&str> = Vec::new();
            if first_holder {
                let older = game
                    .state
                    .history
                    .iter()
                    .rev()
                    .filter(|o| !o.deputy && !last.is_some_and(|l| std::ptr::eq(l, *o)));
                for o in older {
                    if earlier.len() == EARLIER {
                        break;
                    }
                    let title = bare(&o.title);
                    if warned(o).is_some()
                        && !earlier.contains(&title)
                        && Some(title) != now.as_ref().map(|n| n.0)
                    {
                        earlier.push(title);
                    }
                }
            }
            let letter = letter(leader, &role, c.delta <= PUSHED, now, &earlier);
            Departure {
                name,
                role,
                face,
                letter,
            }
        })
        .collect()
}

/// A dilemma's title as it reads mid-sentence: "Join the Bloc?" loses its
/// question mark, so "over Join the Bloc, and" doesn't stumble.
fn bare(title: &str) -> &str {
    title.trim().trim_end_matches(['?', '!', '.'])
}

/// The letter's paragraphs, salutation first. `now` is the decision on
/// the table when they went (its title, the option taken and what this
/// minister warned about it, if they did); `earlier` the titles of older
/// decisions they argued against, newest first. `pushed`: the decision
/// itself put them out, so the letter answers it.
fn letter(
    leader: &str,
    role: &str,
    pushed: bool,
    now: Option<(&str, &str, Option<String>)>,
    earlier: &[&str],
) -> Vec<String> {
    let mut out = vec![format!("{leader},")];
    let post = if role.is_empty() {
        lang::t("resignation.my_post")
    } else {
        role
    };
    if pushed {
        out.push(lang::fill("resignation.pushed", &[("post", &post)]));
    } else {
        out.push(lang::fill("resignation.resign", &[("post", &post)]));
    }
    out.push(match now {
        Some((title, choice, Some(warning))) if pushed => lang::fill(
            "resignation.now.pushed_warned",
            &[
                ("title", &title),
                ("choice", &choice),
                ("warning", &warning),
            ],
        ),
        Some((title, choice, None)) if pushed => lang::fill(
            "resignation.now.pushed",
            &[("title", &title), ("choice", &choice)],
        ),
        Some((title, choice, Some(warning))) => lang::fill(
            "resignation.now.warned",
            &[
                ("title", &title),
                ("warning", &warning),
                ("choice", &choice),
            ],
        ),
        Some((title, choice, None)) => lang::fill(
            "resignation.now.decision",
            &[("title", &title), ("choice", &choice)],
        ),
        None => lang::t("resignation.now.course").into(),
    });
    match earlier {
        [] => {}
        [one] => out.push(lang::fill("resignation.earlier.one", &[("title", &one)])),
        [rest @ .., last] => out.push(lang::fill(
            "resignation.earlier.many",
            &[("titles", &rest.join(", ")), ("last", &last)],
        )),
    }
    out.push(lang::t("resignation.regret").into());
    out
}

/// The page itself: a stamped kicker, the minister's portrait large beside
/// their name, then their letter, signed. Page `n` is the letter of the
/// nth minister to go: one each, so long letters never share a page (#644).
pub(super) fn letter_page(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    r: &TurnReport,
    n: usize,
) {
    // A page set tight has room for less of a portrait.
    let tight = super::report::tight(ui);
    if let Some(d) = departures(game, r).get(n) {
        // The longest letters are set a size down in large text, so the
        // button under them stays in the window.
        let long = d.letter.iter().map(|p| p.chars().count()).sum::<usize>() > LONG_LETTER;
        let small = long && crate::style::large_text();
        let face = if tight || small { 96.0 } else { 128.0 };
        let text = if small { Type::Small } else { Type::Body };
        kicker(ui, lang::t("report.page.resignation"), palette().stamp);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            portraits.show(ui, &d.face, &d.name, face, false);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&d.name)
                        .ty(Type::Heading)
                        .strong()
                        .color(palette().ink),
                );
                if !d.role.is_empty() {
                    ui.label(
                        RichText::new(&d.role)
                            .ty(Type::Label)
                            .color(palette().ink_faded),
                    );
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(lang::t("resignation.has_left"))
                        .ty(if tight { Type::Small } else { Type::Body })
                        .color(palette().ink_bad),
                );
            });
        });
        ui.add_space(8.0);
        let signature = RichText::new(format!("\u{2014} {}", d.name))
            .ty(Type::Lead)
            .color(palette().ink);
        let sign = |ui: &mut egui::Ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(signature.clone());
            });
        };
        let Some((closing, body)) = d.letter.split_last() else {
            sign(ui);
            return;
        };
        for p in body {
            ui.label(RichText::new(p).ty(text).italics());
            ui.add_space(4.0);
        }
        // The signature goes beside the closing line when both fit on one
        // row, a line less for large fonts and wide spacing (#289).
        let width = |ui: &egui::Ui, text: &str, ty: Type| {
            let color = palette().ink;
            ui.painter()
                .layout_no_wrap(text.to_owned(), ty.font(), color)
                .size()
                .x
        };
        let fits = width(ui, closing, text)
            + 24.0
            + width(ui, &format!("\u{2014} {}", d.name), Type::Lead)
            <= ui.available_width();
        let closing = RichText::new(closing).ty(text).italics();
        if fits {
            ui.horizontal(|ui| {
                ui.label(closing);
                sign(ui);
            });
        } else {
            ui.label(closing);
            ui.add_space(4.0);
            sign(ui);
        }
    }
}

/// "Also today: Ines Moravec quits as Minister of Finance." under the
/// masthead, so the front page carries the news the letter broke.
pub(super) fn front_strap(ui: &mut egui::Ui, game: &Game, r: &TurnReport) {
    let gone = departures(game, r);
    if gone.is_empty() {
        return;
    }
    let names: Vec<String> = gone
        .iter()
        .map(|d| {
            if d.role.is_empty() {
                lang::fill("resignation.quits", &[("name", &d.name)])
            } else {
                lang::fill(
                    "resignation.quits_post",
                    &[("name", &d.name), ("role", &d.role)],
                )
            }
        })
        .collect();
    ui.label(
        RichText::new(lang::fill(
            "resignation.also",
            &[("who", &names.join("; "))],
        ))
        .ty(Type::Small)
        .strong()
        .color(palette().ink_bad),
    );
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_letter_names_what_drove_them_out() {
        let l = letter(
            "President",
            "Minister of Finance",
            false,
            Some((
                "The Bond Auction",
                "Print the money",
                Some("This will cost us.".into()),
            )),
            &["Pension Day", "The Docks"],
        );
        assert_eq!(l[0], "President,");
        assert!(l[1].contains("resign as Minister of Finance"), "{}", l[1]);
        assert!(l[2].contains("The Bond Auction"), "{}", l[2]);
        assert!(l[2].contains("This will cost us."), "{}", l[2]);
        assert!(l[2].contains("Print the money"), "{}", l[2]);
        assert!(l[3].contains("Pension Day and The Docks"), "{}", l[3]);
        assert_eq!(l.last().unwrap(), "I leave with regret, but I leave.");
    }

    #[test]
    fn the_letter_reads_without_a_warning_or_a_decision() {
        let quiet = letter("President", "", false, Some(("Floods", "Wait", None)), &[]);
        assert!(quiet[1].contains("my post in your cabinet"));
        assert!(quiet[2].contains("Your decision on Floods"));
        assert_eq!(quiet.len(), 4);
        let none = letter("President", "Minister of Health", false, None, &["Strike"]);
        assert!(none[2].contains("course this government"));
        assert!(none[3].contains("over Strike,"), "{}", none[3]);
    }

    #[test]
    fn titles_lose_their_end_punctuation() {
        assert_eq!(bare("Join the Bloc?"), "Join the Bloc");
        assert_eq!(bare("The Docks"), "The Docks");
    }

    #[test]
    fn a_pushed_minister_answers_the_demand() {
        let l = letter(
            "President",
            "Foreign Minister",
            true,
            Some(("Husband", "Sack her", None)),
            &[],
        );
        assert!(
            l[1].contains("asked for my resignation as Foreign Minister"),
            "{}",
            l[1]
        );
        assert!(
            l[2].contains("you chose \u{201c}Sack her\u{201d}"),
            "{}",
            l[2]
        );
        assert!(!l[2].contains("stand behind"), "{}", l[2]);
    }

    fn game(seed: u64) -> Game {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let content = sim::Content::load_dir(&dir).expect("content loads");
        Game::new(std::sync::Arc::new(content), seed)
    }

    /// Every resignation a run of play throws up gets a letter that names
    /// the leader, the ministry and at least one decision.
    #[test]
    fn resignations_in_play_get_a_full_letter() {
        let mut found = 0;
        for seed in 0..40u64 {
            let mut g = game(seed);
            for step in 0..40usize {
                if g.is_over() || g.forming_government().is_some() {
                    break;
                }
                let opts = g.available_options();
                let Ok(r) = g.choose(opts[step % opts.len()].0) else {
                    break;
                };
                for d in departures(&g, &r) {
                    found += 1;
                    assert!(!d.name.is_empty());
                    assert!(d.letter[0].starts_with("President"), "{:?}", d.letter);
                    assert!(d.letter[1].contains(&d.role), "{:?}", d.letter);
                    assert!(d.letter[2].contains("decision on") || d.letter[2].starts_with("On "));
                }
            }
        }
        assert!(found > 0, "no resignation in 40 seeds of play");
    }
}
