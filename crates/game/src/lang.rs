//! Every word the front-end shows, looked up by key so it can be
//! translated (#79). The English lives in `content/lang/en.toml`; another
//! language is a file beside it, `content/lang/<code>.toml`, with the same
//! keys. How to write one: `docs/CONTENT.md`, "Interface text".
//!
//! - [`t`] gives the words for a key: `t("title.menu.quit")`.
//! - [`fill`] gives them with their `{placeholders}` filled in.
//!
//! The English is built into the game, so words never go missing with the
//! `content/` folder; the folder's own `en.toml` wins where it differs.
//! A key a translation leaves out, or gets wrong, falls back to English.
//!
//! Nothing may call these before [`start`], or the language is settled as
//! English: parse arguments by fixed names, not by what a label says.
//! `lang_lint.rs` fails on English written in the code. What the simulation
//! writes (dilemmas, scenarios) is translated apart from this.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::path::Path;
use std::sync::OnceLock;

const ENGLISH: &str = include_str!("../../../content/lang/en.toml");
/// A made-up language for screenshots and tests (`--lang test`).
const TEST: &str = include_str!("../fixtures/lang/test.toml");

/// The words in use, settled once at the start of a run.
static WORDS: OnceLock<Words> = OnceLock::new();

/// Words by key, such as `title.menu.quit`.
type Entries = BTreeMap<String, String>;

#[derive(Debug)]
struct Words(BTreeMap<String, &'static str>);

/// The words for `key`. The tests check that every key in the code exists.
pub(crate) fn t(key: &'static str) -> &'static str {
    let words = WORDS.get_or_init(Words::english);
    words.0.get(key).copied().unwrap_or(key)
}

/// A placeholder's name and what to put there.
pub(crate) type Value<'a> = (&'a str, &'a dyn Display);

/// The words for `key` with each `{name}` in them replaced.
pub(crate) fn fill(key: &'static str, values: &[Value]) -> String {
    substitute(t(key), values)
}

/// Settle the language for this run: `code` over the English in the content
/// folder, over the English built in. Problems are printed, never fatal.
pub(crate) fn start(content: Option<&Path>, code: Option<&str>) {
    let read = |code: &str| {
        // A code is a file name, never a path.
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let file = format!("{code}.toml");
        let path = content.filter(|_| code.chars().all(plain))?;
        std::fs::read_to_string(path.join("lang").join(file)).ok()
    };
    let mut words = Words::english();
    if let Some(text) = read("en") {
        report("en", &words.lay_over(&text));
    }
    if let Some(code) = code.filter(|c| *c != "en") {
        let text = match code {
            "test" => Some(TEST.to_string()),
            _ => read(code),
        };
        match text {
            Some(text) => {
                report(code, &words.lay_over(&text));
                if cfg!(debug_assertions) {
                    let missing = words.missing(&text);
                    if !missing.is_empty() {
                        eprintln!("lang {code}: still in English: {}", missing.join(", "));
                    }
                }
            }
            None => eprintln!("lang {code}: no content/lang/{code}.toml; using English"),
        }
    }
    if WORDS.set(words).is_err() {
        eprintln!("lang: words were shown before the language was settled");
    }
}

fn report(code: &str, problems: &[String]) {
    for p in problems {
        eprintln!("lang {code}: {p}");
    }
}

impl Words {
    fn english() -> Self {
        let entries = parse(ENGLISH).expect("en.toml is checked by the tests");
        Words((entries.into_iter().map(|(k, v)| (k, keep(v)))).collect())
    }

    /// Use a language file's words in place of these. An entry that can't be
    /// used is left as it was; returns what was wrong with each.
    fn lay_over(&mut self, text: &str) -> Vec<String> {
        let entries = match parse(text) {
            Ok(entries) => entries,
            Err(e) => return vec![e],
        };
        let mut problems = Vec::new();
        for (key, new) in entries {
            let Some(old) = self.0.get_mut(&key) else {
                problems.push(format!("{key}: no such key in English"));
                continue;
            };
            if new.trim().is_empty() {
                problems.push(format!("{key}: empty"));
            } else if placeholders(&new) != placeholders(old) {
                problems.push(format!("{key}: needs the same {{placeholders}} as {old:?}"));
            } else {
                *old = keep(new);
            }
        }
        problems
    }

    /// The keys a language file leaves out.
    fn missing(&self, text: &str) -> Vec<&str> {
        let there = parse(text).unwrap_or_default();
        let keys = self.0.keys().map(String::as_str);
        keys.filter(|k| !there.contains_key(*k)).collect()
    }
}

/// Words last as long as the game does.
fn keep(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// A language file's tables flattened: `[title.menu] quit` is
/// `title.menu.quit`.
fn parse(text: &str) -> Result<Entries, String> {
    fn walk(at: &str, table: toml::Table, out: &mut Entries) -> Result<(), String> {
        for (name, value) in table {
            let key = match at {
                "" => name,
                _ => format!("{at}.{name}"),
            };
            match value {
                toml::Value::String(s) => {
                    out.insert(key, s);
                }
                toml::Value::Table(inner) => walk(&key, inner, out)?,
                _ => return Err(format!("{key}: must be text")),
            }
        }
        Ok(())
    }
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut out = Entries::new();
    walk("", table, &mut out)?;
    Ok(out)
}

/// `text` split at its first placeholder: what is before it, its name and
/// what follows.
fn next_placeholder(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}

fn placeholders(mut text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    while let Some((_, name, after)) = next_placeholder(text) {
        out.insert(name);
        text = after;
    }
    out
}

/// One pass, so a value with braces in it (a name a player typed) is left
/// alone.
fn substitute(mut text: &str, values: &[Value]) -> String {
    let mut out = String::with_capacity(text.len());
    while let Some((before, name, after)) = next_placeholder(text) {
        out += before;
        match values.iter().find(|(n, _)| *n == name) {
            Some((_, v)) => out += &v.to_string(),
            None => {
                debug_assert!(false, "no value for {{{name}}}");
                out += &format!("{{{name}}}");
            }
        }
        text = after;
    }
    out + text
}

#[cfg(test)]
pub(crate) fn english_keys() -> BTreeSet<String> {
    parse(ENGLISH)
        .expect("en.toml parses")
        .into_keys()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{BodyFont, Type, fonts};
    use eframe::egui;

    #[test]
    fn english_is_complete_and_every_translation_matches_it() {
        for (key, text) in parse(ENGLISH).unwrap() {
            assert!(!text.trim().is_empty(), "{key} is empty");
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/lang");
        let mut files = vec![("test".to_string(), TEST.to_string())];
        for entry in std::fs::read_dir(dir).expect("content/lang exists") {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            files.push((path.display().to_string(), text));
        }
        assert!(files.len() > 1, "no en.toml");
        for (name, text) in files {
            let problems = Words::english().lay_over(&text);
            assert!(problems.is_empty(), "{name}: {problems:#?}");
        }
    }

    #[test]
    fn a_translation_falls_back_to_english() {
        let mut w = Words::english();
        let text = r#"
            [title.menu]
            quit = "Sortir"
            options = " "
            nonsense = "?"
            [title]
            footer = "{version} only"
        "#;
        let problems = w.lay_over(text);
        assert_eq!(w.0["title.menu.quit"], "Sortir");
        assert_eq!(w.0["title.menu.options"], "Options");
        assert!(w.0["title.footer"].contains("{count}"));
        let about: Vec<_> = problems.iter().map(|p| p.split(':').next()).collect();
        assert_eq!(
            about,
            [
                Some("title.footer"),
                Some("title.menu.nonsense"),
                Some("title.menu.options")
            ]
        );
        assert!(!w.missing(text).contains(&"title.menu.quit"));
        assert!(w.missing(text).contains(&"title.menu.credits"));
        // A file that isn't a language changes nothing.
        assert_eq!(w.lay_over("[title").len(), 1);
        assert_eq!(w.lay_over("title = 3").len(), 1);
        assert_eq!(w.0["title.menu.quit"], "Sortir");
    }

    #[test]
    fn placeholders_are_filled_once_and_in_any_order() {
        let text = "{b} before {a}, {b}";
        let got = substitute(text, &[("a", &"{b}"), ("b", &2)]);
        assert_eq!(got, "2 before {b}, 2");
        assert_eq!(substitute("no {end", &[]), "no {end");
    }

    /// The fonts draw the letters European languages add to English.
    #[test]
    fn fonts_cover_accented_letters() {
        let letters =
            "ÀÂÄÅÆÇÉÈÊËÍÎÏÑÓÔÖØŒÙÚÛÜßàâäåæçéèêëíîïñóôöøœùúûüÿ¿¡«»ĄĆĘŁŃŚŹŻąćęłńśźżČŘŠŽčřšžĞİŞğış";
        for body in [BodyFont::Readable, BodyFont::Dyslexic] {
            let mut f = egui::epaint::text::Fonts::new(Default::default(), fonts(body));
            for ty in [Type::Label, Type::Body] {
                for c in letters.chars() {
                    let has = f.with_pixels_per_point(1.0).has_glyph(&ty.font(), c);
                    assert!(has, "{body:?} {ty:?} has no {c}");
                }
            }
        }
    }
}
