//! The English lint (#79): counts the English still written in the
//! front-end's code instead of `content/lang/en.toml`, file by file, against
//! [`BASELINE`]. It works like the style lint: a count may only go down.
//!
//! A string literal counts when, without its `{placeholders}`, it holds a
//! word and either starts with a capital or has a space in it. That leaves
//! ids, keys and file names alone. It also misses a lone lower-case word:
//! give those a key too. Not counted:
//!
//! - tests, comments and attributes;
//! - what only a developer reads: `eprintln!`, `println!`, `panic!`,
//!   `.expect(…)`, the assert macros, `env!` and `env::var`;
//! - a line ending `// lang-ok: <reason>`, for a name that is the same in
//!   every language or words that are stored or sent, never shown.
//!
//! `LANG_LINT_ALL=1 cargo test -p game lang_lint` lists every finding.

use crate::style_lint::{item_end, sources};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Files still to move, with how many findings each has. Lower a count when
/// you move some; never raise it. Steps 2 and 3 of #79 empty this table.
const BASELINE: &[(&str, usize)] = &[
    ("assets.rs", 2),
    ("crash.rs", 7),
    ("fit.rs", 1),
    ("main.rs", 10),
    ("packs.rs", 2),
    ("pad.rs", 9),
    ("palette_css.rs", 3),
    ("save.rs", 4),
    ("screens/cabinet_room.rs", 64),
    ("screens/careers.rs", 21),
    ("screens/compare.rs", 15),
    ("screens/credits.rs", 4),
    ("screens/game.rs", 34),
    ("screens/game_over.rs", 72),
    ("screens/guide.rs", 9),
    ("screens/hardest.rs", 38),
    ("screens/inherit.rs", 28),
    ("screens/leader.rs", 19),
    ("screens/own_memoir.rs", 20),
    ("screens/packs.rs", 16),
    ("screens/pause.rs", 19),
    ("screens/privacy.rs", 34),
    ("screens/record.rs", 73),
    ("screens/seeds.rs", 15),
    ("telemetry.rs", 12),
    ("widgets/accounts.rs", 11),
    ("widgets/breaking.rs", 3),
    ("widgets/budget.rs", 9),
    ("widgets/bureau.rs", 12),
    ("widgets/byelection.rs", 3),
    ("widgets/cabinet.rs", 7),
    ("widgets/calendar.rs", 8),
    ("widgets/capital.rs", 12),
    ("widgets/coalition.rs", 14),
    ("widgets/crisis.rs", 29),
    ("widgets/danger.rs", 5),
    ("widgets/decision_map.rs", 16),
    ("widgets/dilemma.rs", 45),
    ("widgets/election_night.rs", 23),
    ("widgets/evening.rs", 8),
    ("widgets/handover.rs", 5),
    ("widgets/hemicycle.rs", 15),
    ("widgets/history_books.rs", 3),
    ("widgets/log.rs", 10),
    ("widgets/meters.rs", 29),
    ("widgets/ministries.rs", 7),
    ("widgets/mod.rs", 6),
    ("widgets/mood.rs", 2),
    ("widgets/mood_grid.rs", 8),
    ("widgets/polls.rs", 21),
    ("widgets/press_office.rs", 4),
    ("widgets/projects.rs", 27),
    ("widgets/question_time.rs", 14),
    ("widgets/red_box.rs", 3),
    ("widgets/report.rs", 70),
    ("widgets/reshuffle.rs", 19),
    ("widgets/resignation.rs", 16),
    ("widgets/results_map.rs", 10),
    ("widgets/run_chart.rs", 7),
    ("widgets/street.rs", 2),
    ("widgets/timeline.rs", 5),
    ("widgets/trend.rs", 6),
    ("widgets/voters.rs", 2),
];

/// Tools for developers, and the lints themselves.
const SKIP: &[&str] = &[
    "bin/golden_diff.rs",
    "expect.rs",
    "lang.rs",
    "lang_lint.rs",
    "style_lint.rs",
];

const OK: &str = "// lang-ok:";

/// Calls whose text only a developer reads.
const QUIET: &[&str] = &[
    "#",
    "assert!",
    "assert_eq!",
    "assert_ne!",
    "debug_assert!",
    "env!",
    "eprintln!",
    "expect",
    "include_bytes!",
    "include_str!",
    "option_env!",
    "panic!",
    "println!",
    "unreachable!",
    "var",
    "var_os",
];

#[derive(Debug, PartialEq)]
struct Literal {
    line: usize,
    text: String,
    /// Inside one of the [`QUIET`] calls.
    quiet: bool,
}

/// The string literals in `src`, tests and comments left out.
fn literals(src: &str) -> Vec<Literal> {
    let lines: Vec<&str> = src.lines().collect();
    let mut test_lines = BTreeSet::new();
    for (i, l) in lines.iter().enumerate() {
        if l.trim_start().starts_with("#[cfg(test)]") {
            test_lines.extend(i + 1..=item_end(&lines, i));
        }
    }
    let c: Vec<char> = src.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut out = Vec::new();
    // Each open bracket, and whether it makes what is inside it quiet.
    let mut open: Vec<bool> = Vec::new();
    // The last name or macro read: what an opening bracket belongs to.
    let mut name = String::new();
    let (mut i, mut line) = (0, 1);
    while i < c.len() {
        let start = i;
        match c[i] {
            '/' if at(i + 1) == '/' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if at(i + 1) == '*' => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && at(i + 1) == '/') {
                    i += 1;
                }
                i += 2;
            }
            // 'x' and '\n' are characters; 'a alone is a lifetime.
            '\'' if at(i + 1) == '\\' => {
                i += 3;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if at(i + 2) == '\'' => i += 3,
            '"' => {
                // r"…" and r#"…"#.
                let before = c[..i].iter().rev();
                let hashes = before.take_while(|ch| **ch == '#').count();
                let raw = start.checked_sub(hashes + 1).map(at) == Some('r');
                i += 1;
                let mut text = String::new();
                while i < c.len() {
                    if raw {
                        let end = (1..=hashes).all(|n| at(i + n) == '#');
                        if c[i] == '"' && end {
                            i += hashes;
                            break;
                        }
                    } else if c[i] == '"' {
                        break;
                    } else if c[i] == '\\' {
                        text.push(' ');
                        i += 2;
                        continue;
                    }
                    text.push(c[i]);
                    i += 1;
                }
                i += 1;
                out.push(Literal {
                    line,
                    text,
                    quiet: open.iter().any(|q| *q),
                });
                name.clear();
            }
            ch if word(ch) => {
                while word(at(i)) {
                    i += 1;
                }
                name = c[start..i].iter().collect();
            }
            '!' | '#' => {
                // `name!(` and `#[`; `#![` too.
                if c[i] == '#' {
                    name.clear();
                }
                name.push(c[i]);
                if name == "#!" {
                    name.pop();
                }
                i += 1;
            }
            '(' | '[' | '{' => {
                open.push(QUIET.contains(&name.as_str()));
                name.clear();
                i += 1;
            }
            ')' | ']' | '}' => {
                open.pop();
                name.clear();
                i += 1;
            }
            ch => {
                if !ch.is_whitespace() {
                    name.clear();
                }
                i += 1;
            }
        }
        line += c[start..i.min(c.len())]
            .iter()
            .filter(|ch| **ch == '\n')
            .count();
    }
    out.retain(|l| !test_lines.contains(&l.line));
    out
}

/// Whether a literal reads as words for the player.
fn is_english(text: &str) -> bool {
    let mut plain = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth <= 0 => plain.push(c),
            _ => {}
        }
    }
    let mut words = plain.split(|c: char| !c.is_alphabetic());
    let capital = plain.trim_start().starts_with(char::is_uppercase);
    words.any(|w| w.chars().count() > 1)
        && !plain.contains('_')
        && (capital || plain.contains(char::is_whitespace))
}

fn english(src: &str) -> Vec<Literal> {
    let lines: Vec<&str> = src.lines().collect();
    let mut found = literals(src);
    found.retain(|l| !l.quiet && is_english(&l.text) && !lines[l.line - 1].contains(OK));
    found
}

/// Every source file the lint reads, by name with forward slashes.
fn files() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    for rel in sources(&src) {
        let parts = rel.components().map(|c| c.as_os_str().to_string_lossy());
        let name = parts.collect::<Vec<_>>().join("/");
        if !SKIP.contains(&name.as_str()) && !name.ends_with("tests.rs") {
            let text = std::fs::read_to_string(src.join(&rel)).expect("read source");
            out.push((name, text));
        }
    }
    out
}

#[test]
fn the_english_left_in_the_code_only_goes_down() {
    let baseline: BTreeMap<&str, usize> = BASELINE.iter().copied().collect();
    let list_all = std::env::var_os("LANG_LINT_ALL").is_some();
    let mut problems = String::new();
    let files = files();
    for (name, text) in &files {
        let found = english(text);
        let allowed = baseline.get(name.as_str()).copied().unwrap_or(0);
        let n = found.len();
        if n > allowed || (list_all && n > 0) {
            problems += &format!("{name}: {n} pieces of English, {allowed} allowed:\n");
            for l in found {
                problems += &format!("  {name}:{}: {:?}\n", l.line, l.text);
            }
        } else if n < allowed {
            problems += &format!("{name}: lower its BASELINE count from {allowed} to {n}\n");
        }
    }
    for (name, n) in BASELINE {
        if *n == 0 || !files.iter().any(|(f, _)| f == name) {
            problems += &format!("{name}: remove it from BASELINE\n");
        }
    }
    assert!(
        problems.is_empty(),
        "words the player sees belong in content/lang/en.toml, shown with lang::t \
         (see the top of crates/game/src/lang_lint.rs):\n\n{problems}"
    );
}

/// Every key the code names is in en.toml, and nothing there is unused.
#[test]
fn keys_in_the_code_and_in_english_match() {
    let english = crate::lang::english_keys();
    let tables: BTreeSet<&str> = english.iter().filter_map(|k| k.split('.').next()).collect();
    let mut used = BTreeSet::new();
    for (name, text) in files() {
        for l in literals(&text) {
            let key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._".contains(c);
            let Some((table, _)) = l.text.split_once('.') else {
                continue;
            };
            if tables.contains(table) && l.text.chars().all(key) && !l.text.ends_with(".toml") {
                let there = english.contains(&l.text);
                assert!(there, "{name}:{}: {:?} is not in en.toml", l.line, l.text);
                used.insert(l.text);
            }
        }
    }
    let unused: Vec<_> = english.difference(&used).collect();
    assert!(unused.is_empty(), "no code uses these keys: {unused:?}");
}

#[test]
fn the_lint_tells_words_from_code() {
    let bad = r##"
        ui.label("Back");
        let a = format!("{} to go", n);
        let b = "a long \"line\" \
                 that goes on"; let c = 'x';
        fn f<'a>(x: &'a str) { g("Two words") }
        let d = r#"Raw "words" too"#;
        let e = '"'; h("After a quote");
    "##;
    let lines: Vec<_> = english(bad).into_iter().map(|l| l.line).collect();
    assert_eq!(lines, [2, 3, 4, 6, 7, 8]);

    let good = r##"
        // "In a comment"
        /* "And another" */
        #[serde(rename = "Some Name")]
        t("title.menu.quit"); art("portraits/finance.png"); id("options-window");
        eprintln!("Error: {}", format!("no such {x}"));
        x.expect("Should be there");
        let size = format!("{} x {}", w, h);
        let name = "OpenDyslexic"; // lang-ok: a font's name
        var("LEADER_SAVE_DIR");
        #[cfg(test)]
        mod tests {
            const T: &str = "In a test";
        }
    "##;
    assert_eq!(english(good), []);
}
