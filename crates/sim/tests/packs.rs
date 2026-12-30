//! Player packs (#628): a good one can be drawn, a broken one is left out
//! with a message that says what to fix, none can reach the main game or
//! outside its own folder, and a game without any is the game it always was.

use sim::packs::{Broken, Found, find, load};
use sim::replay::Action;
use sim::validate::Severity;
use sim::{Content, Game, Pack, PackError, Replay, ReplayError, SaveError, SaveGame};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

static BASE: LazyLock<Content> = LazyLock::new(|| {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Content::load_dir(dir).expect("content loads")
});

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/example-pack")
}

/// A folder of packs that is deleted when the test is over.
struct Packs(PathBuf);

impl Packs {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sim-packs-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, file: &str, text: impl AsRef<[u8]>) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A pack called `id` with one dilemma file.
    fn pack(&self, id: &str, dilemmas: &str) -> PathBuf {
        self.write(&format!("{id}/pack.toml"), info(id));
        self.write(&format!("{id}/dilemmas/one.toml"), dilemmas);
        self.0.join(id)
    }

    fn find(&self) -> Found {
        find(&self.0, &BASE)
    }
}

impl Drop for Packs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn info(id: &str) -> String {
    format!("id = \"{id}\"\nname = \"The {id} pack\"\nauthor = \"A. Writer\"\nversion = \"1.0\"\n")
}

/// A dilemma that passes every check. `top` goes above its options, and
/// `option` in its first one.
fn dilemma(id: &str, top: &str, option: &str) -> String {
    format!(
        r#"
[[dilemma]]
id = "{id}"
title = "The Ferry"
text = "The night ferry loses money. It is also the only way home."
advisor = "finance"
weight = 1000
{top}
[[dilemma.options]]
label = "Keep it"
outcome = "It sails."
{option}
effects = {{ treasury = -3 }}
why = {{ treasury = "Fuel." }}
[[dilemma.options.advice]]
advisor = "finance"
stance = "against"
text = "Empty seats."
[[dilemma.options]]
label = "Stop it"
outcome = "It doesn't."
effects = {{ workers = -3 }}
why = {{ workers = "They walk." }}
[[dilemma.options.advice]]
advisor = "labour"
stance = "against"
text = "It is a long walk."
"#
    )
}

/// Everything wrong with a pack of one dilemma, a line each.
fn problems(test: &str, dilemmas: &str) -> String {
    let packs = Packs::new(test);
    said(&load(&packs.pack("mine", dilemmas), &BASE).unwrap_err())
}

fn said(b: &Broken) -> String {
    let lines = b
        .issues
        .iter()
        .map(|i| format!("{}: {}", i.location, i.message));
    lines.collect::<Vec<_>>().join("\n")
}

/// Play to the end, keeping the save after `at` decisions.
fn play(mut g: Game, at: usize) -> (Game, SaveGame) {
    let mut save = g.to_save();
    let mut steps = 0;
    while !g.is_over() {
        steps += 1;
        assert!(steps < 200, "never ends");
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let opts = g.available_options();
        let pick = opts[steps % opts.len()].0;
        g.choose(pick).expect("valid choice");
        if steps == at {
            save = g.to_save();
        }
    }
    (g, save)
}

fn json(g: &Game) -> String {
    serde_json::to_string(&g.state).unwrap()
}

#[test]
fn the_example_pack_in_the_guide_is_ready_to_play() {
    let p = load(&example(), &BASE).unwrap_or_else(|b| panic!("{}", said(&b)));
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert_eq!(p.info.name, "Harbour Tales");
    assert_eq!(p.dilemmas.len(), 2);
    assert_eq!(p.voices.len(), 3);
    let first = &p.dilemmas[0];
    assert_eq!(first.id, "harbour_tales__last_keepers");
    assert_eq!(
        first.options[0].followup.as_deref(),
        Some("harbour_tales__skerrow_fog")
    );
    assert_eq!(first.options[0].set_flags, ["harbour_tales__keepers_gone"]);
    assert_eq!(
        p.dilemmas[1].callbacks[0].requires.flags,
        ["harbour_tales__keepers_gone"]
    );
    let picture = &p.art[first.image.as_ref().unwrap()];
    assert!(picture.is_file());
}

#[test]
fn a_packs_dilemmas_come_up_and_the_street_talks_about_them() {
    let p = load(&example(), &BASE).unwrap();
    let c = Arc::new(BASE.with_packs([&p]));
    let (mut drawn, mut followed, mut heard) = (0, 0, false);
    for seed in 0..60 {
        let mut g = Game::new(Arc::clone(&c), seed);
        assert!(g.uses_packs());
        let mut steps = 0;
        while !g.is_over() {
            steps += 1;
            if g.forming_government().is_some() {
                g.form_government(g.default_government()).unwrap();
                continue;
            }
            let ours = g.state.current.as_deref() == Some("harbour_tales__last_keepers");
            let opts = g.available_options();
            let report = g.choose(opts[steps % opts.len()].0).unwrap();
            let voices = g.street_voices(&report);
            heard |= ours
                && voices
                    .iter()
                    .any(|v| ["Ivo", "Tilde"].contains(&&*v.line.name));
        }
        drawn += usize::from(g.state.seen.contains_key("harbour_tales__last_keepers"));
        followed += usize::from(g.state.seen.contains_key("harbour_tales__skerrow_fog"));
    }
    assert!(drawn > 5, "drawn in {drawn} of 60 games");
    assert!(followed > 0 && heard, "followed {followed}, heard {heard}");
}

#[test]
fn without_packs_everything_is_as_it_was() {
    let none: [&Pack; 0] = [];
    let same = BASE.with_packs(none);
    assert_eq!(same.version(), BASE.version());
    let p = load(&example(), &BASE).unwrap();
    assert_ne!(BASE.with_packs([&p]).version(), BASE.version());
    for seed in 0..5 {
        let (a, _) = play(Game::new(Arc::new(BASE.clone()), seed), 0);
        let (b, _) = play(Game::new(Arc::new(same.clone()), seed), 0);
        assert_eq!(json(&a), json(&b));
        assert!(!json(&a).contains("\"packs\""), "nothing about packs");
        assert!(!a.to_replay().unwrap().to_json().contains("\"packs\""));
    }
    // A folder that isn't there is a folder with no packs in it.
    let found = find(Path::new("/no/such/folder"), &BASE);
    assert!(found.packs.is_empty() && found.broken.is_empty());
}

#[test]
fn a_broken_pack_is_left_out_and_says_why() {
    let packs = Packs::new("broken");
    packs.pack("good", &dilemma("ferry", "", ""));
    packs.pack("half", "[[dilemma]]\nid = \"ferry\"\ntitel = \"Oops\"\n");
    packs.write("notes/readme.txt", "No pack.toml here.");
    packs.write("stray.txt", "Not a folder.");
    let found = packs.find();
    assert_eq!(found.packs.len(), 1);
    assert_eq!(found.packs[0].info.id, "good");
    let [half, notes] = &found.broken[..] else {
        panic!("{:?}", found.broken);
    };
    assert_eq!(half.name.as_deref(), Some("The half pack"));
    let msg = half.to_string();
    assert!(msg.starts_with("The half pack can't be used. dilemmas/one.toml:"));
    assert!(msg.contains("line 3") && msg.contains("titel"), "{msg}");
    assert!(notes.to_string().contains("pack.toml: is missing"));
    // The good one still plays.
    let (g, _) = play(Game::new(Arc::new(BASE.with_packs(&found.packs)), 1), 0);
    assert!(g.state.seen.contains_key("good__ferry"));
}

#[test]
fn the_games_own_checks_apply_in_the_writers_words() {
    let bad = dilemma("ferry", "", "").replace("treasury = -3", "tresury = -3");
    let msg = problems("checks", &bad);
    assert!(msg.contains("dilemmas/one.toml: dilemma 'ferry'"), "{msg}");
    assert!(msg.contains("tresury"), "{msg}");
    assert!(!msg.contains("mine__"), "{msg}");

    let packs = Packs::new("voice");
    let folder = packs.pack("mine", &dilemma("ferry", "", ""));
    let line = "[[line]]\nfaction = \"pirates\"\nmood = \"angry\"\nname = \"Bo\"\njob = \"cook\"\nplace = \"Selm\"\ntext = \"Arr.\"\n";
    packs.write("mine/voices.toml", line);
    let msg = said(&load(&folder, &BASE).unwrap_err());
    assert!(msg.contains("voices.toml: line 1 (Bo)"), "{msg}");
    assert!(msg.contains("pirates"), "{msg}");
}

#[test]
fn two_packs_can_use_the_same_names() {
    let packs = Packs::new("same");
    let text = dilemma("ferry", "", "set_flags = [\"sailing\"]")
        + &dilemma("dock", "requires = { flags = [\"sailing\"] }", "");
    packs.pack("east", &text);
    packs.pack("west", &text);
    let found = packs.find();
    assert!(found.broken.is_empty(), "{:?}", found.broken);
    // Whatever order they are given in.
    let c = BASE.with_packs(found.packs.iter().rev());
    assert_eq!(c.version(), BASE.with_packs(&found.packs).version());
    let east = c.dilemma("east__dock").unwrap();
    let west = c.dilemma("west__dock").unwrap();
    assert_eq!(east.requires.flags, ["east__sailing"]);
    assert_eq!(west.requires.flags, ["west__sailing"]);

    // But not the same id.
    packs.write("west/pack.toml", info("east"));
    let found = packs.find();
    assert_eq!((found.packs.len(), found.broken.len()), (1, 1));
    assert!(found.broken[0].to_string().contains("already has the id"));
}

#[test]
fn a_pack_reads_the_main_games_flags_but_never_sets_them() {
    let packs = Packs::new("reads");
    let reads = "requires = { flags = [\"blanket_pardon\"], not_flags = [\"resigned_finance\"] }";
    let p = load(&packs.pack("mine", &dilemma("ferry", reads, "")), &BASE).unwrap();
    assert_eq!(p.dilemmas[0].requires.flags, ["blanket_pardon"]);
    assert_eq!(p.dilemmas[0].requires.not_flags, ["resigned_finance"]);

    for (option, wrong) in [
        ("set_flags = [\"blanket_pardon\"]", "belongs to the main"),
        ("clear_flags = [\"blanket_pardon\"]", "belongs to the main"),
        ("set_flags = [\"bureau_captured\"]", "belongs to the main"),
        ("set_flags = [\"loyal_finance\"]", "belongs to the main"),
        ("breaks = [\"promise_no_tax\"]", "belongs to the main"),
        ("set_flags = [\"east__sailing\"]", "snake_case"),
        ("clear_flags = [\"sailing\"]", "nothing in this pack sets"),
        (
            "requires = { any_flags = [\"sailing\"] }",
            "nothing sets flag",
        ),
        (
            "followup = \"ledger_inquiry\"",
            "not a dilemma in this pack",
        ),
        ("lean = 1_000_000", "too big"),
    ] {
        let msg = problems("sets", &dilemma("ferry", "", option));
        assert!(msg.contains(wrong), "{option}: {msg}");
        assert!(msg.contains("dilemma 'ferry'"), "{option}: {msg}");
    }
}

#[test]
fn a_pack_can_ask_whether_its_own_secret_is_still_kept() {
    let packs = Packs::new("secret");
    let classified = r#"
[dilemma.classified]
reason = "The harbour master would lose his job."
public = "The country hears only that the ferry is under review."
hush = ["harbour master"]
revealed = "It comes out that the harbour master had warned you."
comes_out = { in_turns = 2, chance = 0.5 }
"#;
    let kept = r#"
headline = "Ferry under review"
headline_left = "Islanders wait on the ferry"
headline_right = "The ferry's bill is read again"
unexplained = { text = "People ask why.", effects = { press = -1 }, why = { press = "No reason given." } }
comes_out = { text = "Now they know.", effects = { press = 1 } }
"#;
    let ferry = dilemma("ferry", classified, kept).replace(
        "outcome = \"It doesn't.\"",
        &format!("outcome = \"It doesn't.\"{kept}"),
    );
    let dock = dilemma("dock", "requires = { flags = [\"secret_ferry\"] }", "");
    let p = load(&packs.pack("mine", &(ferry + &dock)), &BASE);
    let p = p.unwrap_or_else(|b| panic!("{}", said(&b)));
    assert_eq!(p.dilemmas[1].requires.flags, ["secret_mine__ferry"]);
}

#[test]
fn a_pack_only_adds_dilemmas_voices_and_pictures() {
    let crisis = "[[crisis]]\nid = \"c\"\n";
    assert!(problems("crisis", crisis).starts_with("dilemmas/one.toml"));
    let locked = dilemma("ferry", "unlock = \"the_border\"", "");
    assert!(problems("unlock", &locked).contains("can't use `unlock`"));

    let packs = Packs::new("world");
    let folder = packs.pack("mine", &dilemma("ferry", "", ""));
    packs.write("mine/world.toml", "");
    assert!(said(&load(&folder, &BASE).unwrap_err()).starts_with("world.toml"));
    std::fs::remove_file(folder.join("world.toml")).unwrap();

    // Not a voice about one of the game's own dilemmas, which would replace
    // what people say there.
    let line = "[[line]]\ndilemma = \"ledger_convictions\"\nfaction = \"workers\"\nname = \"Bo\"\njob = \"cook\"\nplace = \"Selm\"\ntext = \"Hm.\"\n";
    packs.write("mine/voices.toml", line);
    let msg = said(&load(&folder, &BASE).unwrap_err());
    assert!(msg.contains("not a dilemma in this pack"), "{msg}");
}

#[test]
fn names_that_could_pass_for_the_games_own_are_refused() {
    for id in [
        "Mine",
        "my__pack",
        "mine_",
        "inherited",
        "project_canal",
        "secret",
        "",
    ] {
        let packs = Packs::new("names");
        packs.write("p/pack.toml", info(id));
        packs.write("p/dilemmas/one.toml", dilemma("ferry", "", ""));
        let msg = said(&load(&packs.0.join("p"), &BASE).unwrap_err());
        assert!(msg.starts_with("pack.toml: id"), "{id}: {msg}");
    }
    let c = serde_json::to_string(&BASE.dilemmas).unwrap();
    assert!(!c.contains("__"), "no name in the game looks like a pack's");
}

#[test]
fn pictures_must_be_the_packs_own_and_the_right_size() {
    for image in [
        "../secret.png",
        "events/../../secret.png",
        "/etc/secret.png",
        "events\\\\..\\\\secret.png",
        "events/missing.png",
    ] {
        let text = dilemma("ferry", &format!("image = \"{image}\""), "");
        let msg = problems("image", &text);
        assert!(msg.contains("picture") || msg.contains("must be"), "{msg}");
    }
    let packs = Packs::new("png");
    let folder = packs.pack(
        "mine",
        &dilemma("ferry", "image = \"events/default.png\"", ""),
    );
    // The main game's, unless the pack has one of the same name.
    let p = load(&folder, &BASE).unwrap();
    assert_eq!(p.dilemmas[0].image.as_deref(), Some("events/default.png"));
    let mut png = std::fs::read(example().join("events/lighthouse.png")).unwrap();
    packs.write("mine/events/default.png", &png);
    let p = load(&folder, &BASE).unwrap();
    let image = p.dilemmas[0].image.as_deref();
    assert_eq!(image, Some("packs/mine/events/default.png"));
    png[19] = 200; // the width
    packs.write("mine/events/default.png", &png);
    let msg = said(&load(&folder, &BASE).unwrap_err());
    assert!(msg.contains("events/default.png: must be exactly 48 by 32"));
    packs.write("mine/events/default.png", "not a picture");
    let msg = said(&load(&folder, &BASE).unwrap_err());
    assert!(msg.contains("isn't a PNG"), "{msg}");
}

#[cfg(unix)]
#[test]
fn links_out_of_the_pack_are_refused() {
    let packs = Packs::new("links");
    let folder = packs.pack("mine", &dilemma("ferry", "", ""));
    packs.write("elsewhere/two.toml", dilemma("dock", "", ""));
    for (from, to) in [
        ("elsewhere/two.toml", "dilemmas/two.toml"),
        ("elsewhere", "dilemmas/more"),
        ("elsewhere", "events"),
        ("elsewhere/two.toml", "voices.toml"),
    ] {
        let link = folder.join(to);
        std::os::unix::fs::symlink(packs.0.join(from), &link).unwrap();
        let msg = said(&load(&folder, &BASE).unwrap_err());
        assert!(msg.starts_with(to) && msg.contains("is a link"), "{msg}");
        std::fs::remove_file(link).unwrap();
    }
    assert!(load(&folder, &BASE).is_ok());
}

#[test]
fn saves_and_replays_know_their_packs() {
    let packs = Packs::new("saves");
    packs.pack("east", &dilemma("ferry", "", ""));
    packs.pack("west", &dilemma("dock", "", ""));
    let found = packs.find().packs;
    let east = &found[..1];
    let c = Arc::new(BASE.with_packs(east));
    let (g, save) = play(Game::new(Arc::clone(&c), 4), 6);
    let save = || SaveGame::from_json(&save.to_json()).unwrap();
    let replay = Replay::from_json(&g.to_replay().unwrap().to_json()).unwrap();
    assert!(
        replay
            .actions
            .iter()
            .any(|a| matches!(a, Action::Choose { dilemma, .. } if dilemma == "east__ferry"))
    );

    // Every pack is there: only the ones it was played with are used.
    let again = BASE.with_packs_of(&save().state.packs, &found).unwrap();
    assert_eq!(again.version(), c.version());
    let again = Arc::new(again);
    let resumed = Game::from_save(Arc::clone(&again), save()).unwrap();
    assert!(resumed.uses_packs());
    assert_eq!(json(&replay.run(again).unwrap()), json(&g));

    // It is missing.
    let plain = Arc::new(BASE.clone());
    let e = Game::from_save(Arc::clone(&plain), save()).err().unwrap();
    assert!(matches!(e, SaveError::Packs(PackError::Missing(_))));
    assert!(e.to_string().contains("\"The east pack\" (1.0)"), "{e}");
    let e = replay.start(Arc::clone(&plain)).err().unwrap();
    assert!(matches!(e, ReplayError::Packs(PackError::Missing(_))));
    let e = BASE.with_packs_of(&replay.packs, &found[1..]).unwrap_err();
    assert!(matches!(e, PackError::Missing(_)));

    // It has been edited.
    packs.pack("east", &dilemma("ferry", "", "lean = 2"));
    let edited = packs.find().packs;
    let e = BASE.with_packs_of(&replay.packs, &edited).unwrap_err();
    assert!(matches!(e, PackError::Changed(_)));
    assert!(e.to_string().contains("has changed"), "{e}");

    // The other way round: an ordinary save with a pack switched on.
    let ordinary = Game::new(plain, 4).to_save();
    let e = Game::from_save(c, ordinary).err().unwrap();
    assert!(matches!(e, SaveError::Packs(PackError::Extra(_))));
}

#[test]
fn a_scenario_keeps_the_packs() {
    let p = load(&example(), &BASE).unwrap();
    let c = Arc::new(BASE.with_packs([&p]));
    let on = Arc::new(c.with_scenario(&BASE.scenarios[0].id).unwrap());
    let g = Game::new(on, 2);
    assert!(g.uses_packs());
    assert!(Game::from_save(c, g.to_save()).is_ok());
}

/// The loader puts the pack's id in front of every flag, by the name of the
/// field it is in. A new field that holds flags has to be added there.
#[test]
fn every_field_that_holds_flags_is_one_the_loader_knows() {
    fn look(v: &serde_json::Value, out: &mut std::collections::BTreeSet<String>) {
        match v {
            serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| {
                if k.contains("flag") {
                    out.insert(k.clone());
                }
                look(v, out);
            }),
            serde_json::Value::Array(a) => a.iter().for_each(|v| look(v, out)),
            _ => {}
        }
    }
    let mut found = std::collections::BTreeSet::new();
    look(&serde_json::to_value(&BASE.dilemmas).unwrap(), &mut found);
    look(&serde_json::to_value(&BASE.voices).unwrap(), &mut found);
    let known = [
        "any_flags",
        "clear_flags",
        "flag",
        "flags",
        "not_flags",
        "set_flags",
    ];
    assert!(found.iter().map(String::as_str).eq(known), "{found:?}");
    // Nothing here is an error in the shipped game, so any is a pack's own.
    let issues = sim::validate::validate(&BASE);
    assert!(issues.iter().all(|i| i.severity != Severity::Error));
}
