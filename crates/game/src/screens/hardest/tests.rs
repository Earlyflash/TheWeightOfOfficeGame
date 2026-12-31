use super::*;
use sim::{Content, Dilemma};
use std::sync::Arc;

fn game() -> Game {
    let content = Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap();
    Game::new(Arc::new(content), 3)
}

fn thought(d: &Dilemma) -> Thought {
    Thought {
        dilemma: d.id.clone(),
        title: d.title.clone(),
        text: d.text.trim().to_string(),
        options: d.options.iter().map(|o| o.label.clone()).collect(),
        choice: Some(d.options[0].label.clone()),
        seconds: 240.0,
        ..Thought::default()
    }
}

#[test]
fn a_card_says_what_was_on_the_paper() {
    let g = game();
    let open = |d: &&Dilemma| d.classified.is_none() && !d.followup_only;
    let d = g.content.dilemmas.iter().find(open).unwrap();
    // There is nothing to hide, whatever the tick box said last.
    let words = Card::of(&g, &thought(d), "  My brother farms. ", true).words();
    assert!(words.contains(&d.title) && words.contains(d.text.trim()));
    for (n, o) in d.options.iter().enumerate() {
        let mark = if n == 0 { " (my choice)" } else { "" };
        assert!(words.contains(&format!("- {}{mark}\n", o.label)));
    }
    assert!(words.contains("I spent 4 minutes on this one."));
    assert!(words.contains("Why it was hard: My brother farms.\n"));
    assert!(words.ends_with(&format!(
        "What would you have done?\n{}",
        g.content.world.game.title
    )));
}

#[test]
fn a_hidden_story_stays_hidden_until_the_box_is_unticked() {
    let g = game();
    let mut kinds = [0, 0];
    for d in &g.content.dilemmas {
        let secret = d.classified.is_some();
        if !secret && !d.followup_only {
            continue;
        }
        kinds[usize::from(secret)] += 1;
        let paper = thought(d);
        let card = Card::of(&g, &paper, "", true);
        assert_eq!((&card.date, &card.text), (&None, &None), "{}", d.id);
        assert!(card.options.is_empty(), "{}", d.id);
        let heading = match secret {
            true => "A secret I had to keep",
            false => "A decision from a longer story",
        };
        assert_eq!(card.heading, heading, "{}", d.id);
        let words = card.words();
        assert!(words.contains("Ask me what I did."));
        for told in [&d.title, &paper.text].into_iter().chain(&paper.options) {
            assert!(!words.contains(told.as_str()), "{}: {told}", d.id);
        }
        let told = Card::of(&g, &paper, "", false);
        assert_eq!(told.heading, d.title);
        assert_eq!(told.options.len(), d.options.len());
    }
    assert!(kinds.iter().all(|n| *n > 0), "{kinds:?}");
}

#[test]
fn it_is_asked_once_and_only_on_the_way_out() {
    let ctx = egui::Context::default();
    crate::memory::new_game(&ctx);
    use OverChoice::*;
    let ask = |timed, choice, confirm| ask_first(&ctx, timed, choice, confirm);
    // Nothing timed: the card works as it always has.
    assert_eq!(ask(false, Title, false), Title);
    assert_eq!(ask(false, Stay, true), Title);
    assert_eq!(ask(true, Stay, false), Stay);
    assert_eq!(ask(true, Writing, true), Writing);
    assert!(!is_open(&ctx));
    assert_eq!(ask(true, Country, false), Writing);
    assert!(is_open(&ctx));
    assert_eq!(state(&ctx).going, Some(Country));
    // The second time, straight on.
    assert_eq!(ask(true, Stay, true), Title);
    // And the next game asks again.
    crate::memory::new_game(&ctx);
    assert_eq!(ask(true, Title, false), Writing);
}

#[test]
fn a_new_card_never_replaces_an_old_one() {
    let dir = std::env::temp_dir().join(format!("leader-cards-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let img = egui::ColorImage::filled([4, 3], crate::style::TINT_NONE);
    let first = free_path(&dir, "seed-3-turn-5");
    let part = cut(&img, [1, 1, 9, 9]);
    assert_eq!(part.size, [3, 2], "never past the window's edge");
    write(&first, &part).unwrap();
    let second = free_path(&dir, "seed-3-turn-5");
    assert_eq!(first, dir.join("seed-3-turn-5.png"));
    assert_eq!(second, dir.join("seed-3-turn-5-2.png"));
    let _ = std::fs::remove_dir_all(&dir);
}
