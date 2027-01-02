//! The dilemmas in another language (#79): files under
//! `content/lang/<code>/dilemmas/`, laid over the English. docs/CONTENT.md,
//! "Dilemmas in another language", is the translators' guide.
//!
//! A translated file has the shape of the English one, with other words in
//! it. It may leave out anything, which stays in English, and may repeat
//! anything that isn't words, so a copy of the English file is a good start;
//! but it can't change a rule. An entry that can't be used is reported and
//! left in English, never fatal.
//!
//! Nothing that affects play depends on the language: [`Content::version`]
//! stays the English one, and a decision is known by its English label
//! ([`Choice::key`]), so a save, a replay or a seed works in every language.

use crate::content::{Choice, Content, ContentError, Dilemma, collect_toml};
use crate::crisis::CrisisDef;
use crate::game::Origin;
use crate::validate::{Issue, Severity, validate};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The fields that are words. One that holds a table (`why`) has words for
/// each entry. Everything else is a rule, and the same in every language.
const WORDS: [&str; 19] = [
    "title",
    "text",
    "label",
    "description",
    "outcome",
    "why",
    "headline",
    "headline_left",
    "headline_right",
    "name",
    "by",
    "noticed",
    "truth",
    "reason",
    "public",
    "revealed",
    "open_to",
    "closed_to",
    "intro",
];
/// Words to look for in the text, so each language has its own list.
const LISTS: [&str; 1] = ["hush"];
/// Not kept with the rest, and no part of a translation.
const IGNORED: [&str; 1] = ["image"];

/// What was translated, as it is in English.
#[derive(Debug, Clone, Default)]
pub(crate) struct English {
    pub dilemmas: BTreeMap<String, Dilemma>,
    pub crises: BTreeMap<String, CrisisDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, rename = "unlock")]
    _unlock: Option<IgnoredAny>,
    #[serde(default)]
    dilemma: Vec<Map<String, Value>>,
    #[serde(default)]
    crisis: Vec<Map<String, Value>>,
}

impl Choice {
    /// What this option is called in the records, whatever the language: its
    /// label in English.
    pub fn key(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.label)
    }
}

impl Origin {
    /// The option taken, as [`Choice::key`] has it.
    pub fn key(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.choice)
    }
}

impl Dilemma {
    /// The option taken in `o`, a decision on this dilemma.
    pub fn taken(&self, o: &Origin) -> Option<&Choice> {
        self.options.iter().find(|c| c.key() == o.key())
    }
}

/// The languages with translated dilemmas in the content folder `dir`.
fn languages(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir.join("lang"))
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("dilemmas").is_dir())
        .filter_map(|p| Some(p.file_name()?.to_str()?.to_string()))
        .collect();
    out.sort();
    out
}

impl Content {
    /// This content with its dilemmas in language `code`, from the folder it
    /// was loaded from, and what was wrong with the translation. Apply it
    /// first, before packs, a scenario or a leader.
    pub fn in_language(&self, code: &str) -> (Content, Vec<Issue>) {
        let Some(root) = &self.root else {
            return (self.clone(), Vec::new());
        };
        let dir = root.join("lang").join(code).join("dilemmas");
        match read_all(&dir) {
            Ok(files) => self.translated(&files),
            Err(e) => (self.clone(), vec![error(&dir, e.to_string())]),
        }
    }

    /// This content with the words in `files` (a name and its text) in place
    /// of the English, and what couldn't be used.
    pub fn translated(&self, files: &[(PathBuf, String)]) -> (Content, Vec<Issue>) {
        let mut out = self.clone();
        let mut english = English::default();
        let mut issues = Vec::new();
        for (path, text) in files {
            let mut report = |msg: String| issues.push(error(path, msg));
            let file: File = match toml::from_str(text) {
                Ok(f) => f,
                Err(e) => {
                    report(e.to_string());
                    continue;
                }
            };
            for new in &file.dilemma {
                let Some(id) = id_of(new, "dilemma", &mut report) else {
                    continue;
                };
                let Some(d) = out.dilemmas.iter_mut().find(|d| d.id == id) else {
                    report(format!("there is no dilemma '{id}' in English"));
                    continue;
                };
                if english.dilemmas.contains_key(id) {
                    report(format!("dilemma '{id}' is translated twice"));
                    continue;
                }
                let mut tell = |msg| report(format!("dilemma '{id}': {msg}"));
                let Some(mut words) = lay_over(d, new, &mut tell) else {
                    continue;
                };
                // None of these is serialised, so all are carried over.
                words.source.clone_from(&d.source);
                words.image.clone_from(&d.image);
                for (c, old) in words.options.iter_mut().zip(&d.options) {
                    c.english = Some(old.label.clone());
                }
                let old = std::mem::replace(d, words);
                english.dilemmas.insert(old.id.clone(), old);
            }
            for new in &file.crisis {
                let Some(id) = id_of(new, "crisis", &mut report) else {
                    continue;
                };
                let Some(c) = out.world.crisis.iter_mut().find(|c| c.id == id) else {
                    report(format!("there is no crisis '{id}' in English"));
                    continue;
                };
                if english.crises.contains_key(id) {
                    report(format!("crisis '{id}' is translated twice"));
                    continue;
                }
                let mut tell = |msg| report(format!("crisis '{id}': {msg}"));
                if let Some(words) = lay_over(c, new, &mut tell) {
                    let old = std::mem::replace(c, words);
                    english.crises.insert(old.id.clone(), old);
                }
            }
        }
        // The version is still that of the English.
        out.english = std::sync::Arc::new(english);
        (out, issues)
    }
}

/// Every translation in the content folder: what can't be used, and what the
/// validator says about the result that it doesn't say about the English
/// (`known`).
pub(crate) fn check(c: &Content, known: &[Issue]) -> Vec<Issue> {
    let Some(root) = &c.root else {
        return Vec::new();
    };
    let known: BTreeSet<(&str, &str)> = (known.iter())
        .map(|i| (i.location.as_str(), i.message.as_str()))
        .collect();
    let mut out = Vec::new();
    for code in languages(root) {
        let words = root.join("lang").join(format!("{code}.toml"));
        if !words.is_file() {
            let msg = format!("there is no lang/{code}.toml, so nobody can choose this language");
            out.push(error(&root.join("lang").join(&code), msg));
        }
        // Without its folder, so that this ends here.
        let (mut translated, issues) = c.in_language(&code);
        out.extend(issues);
        translated.root = None;
        let new = validate(&translated).into_iter().filter(|i| {
            let i = (i.location.as_str(), i.message.as_str());
            !known.contains(&i)
        });
        out.extend(new.map(|i| Issue {
            location: format!("lang/{code}: {}", i.location),
            ..i
        }));
    }
    out
}

fn read_all(dir: &Path) -> Result<Vec<(PathBuf, String)>, ContentError> {
    let mut paths = Vec::new();
    let fail = |file: &Path, e: std::io::Error| ContentError {
        file: file.to_path_buf(),
        message: e.to_string(),
    };
    collect_toml(dir, &mut paths).map_err(|e| fail(dir, e))?;
    paths.sort();
    (paths.into_iter())
        .map(|p| match std::fs::read_to_string(&p) {
            Ok(text) => Ok((p, text)),
            Err(e) => Err(fail(&p, e)),
        })
        .collect()
}

fn error(file: &Path, message: String) -> Issue {
    Issue {
        severity: Severity::Error,
        location: file.display().to_string(),
        message,
    }
}

fn id_of<'a>(
    new: &'a Map<String, Value>,
    kind: &str,
    report: &mut impl FnMut(String),
) -> Option<&'a str> {
    let id = new.get("id").and_then(Value::as_str);
    if id.is_none() {
        report(format!("a {kind} has no id"));
    }
    id
}

/// `old` with the words of `new`.
fn lay_over<T: Serialize + DeserializeOwned>(
    old: &T,
    new: &Map<String, Value>,
    report: &mut impl FnMut(String),
) -> Option<T> {
    let made = serde_json::to_value(old).and_then(|mut v| {
        if let Value::Object(fields) = &mut v {
            lay_table(fields, new, "", false, report);
        }
        serde_json::from_value(v)
    });
    made.map_err(|e| report(e.to_string())).ok()
}

/// Put the words of `new` in `old`, a table at `at`. `words`: every entry of
/// it is words.
fn lay_table(
    old: &mut Map<String, Value>,
    new: &Map<String, Value>,
    at: &str,
    words: bool,
    report: &mut impl FnMut(String),
) {
    for (name, new) in new {
        let at = match at {
            "" => name.clone(),
            _ => format!("{at}.{name}"),
        };
        if IGNORED.contains(&name.as_str()) {
            continue;
        }
        let Some(old) = old.get_mut(name) else {
            report(format!("{at}: the English has no such entry"));
            continue;
        };
        if LISTS.contains(&name.as_str()) {
            let said = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
            match new.as_array() {
                Some(list) if !list.is_empty() && list.iter().all(said) => *old = new.clone(),
                _ => report(format!("{at}: must be a list of words")),
            }
            continue;
        }
        lay(
            old,
            new,
            &at,
            words || WORDS.contains(&name.as_str()),
            report,
        );
    }
}

fn lay(old: &mut Value, new: &Value, at: &str, words: bool, report: &mut impl FnMut(String)) {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => lay_table(old, new, at, words, report),
        (Value::Array(old), Value::Array(new)) => {
            if old.len() != new.len() {
                report(format!(
                    "{at}: has {} entries and the English has {}",
                    new.len(),
                    old.len()
                ));
                return;
            }
            for (n, (old, new)) in old.iter_mut().zip(new).enumerate() {
                lay(old, new, &format!("{at}.{}", n + 1), false, report);
            }
        }
        (Value::String(old), Value::String(new)) if words => {
            let allowed = placeholders(old);
            if let Some(p) = placeholders(new).difference(&allowed).next() {
                report(format!("{at}: {{{p}}} isn't in the English"));
            } else if new.trim().is_empty() && !old.trim().is_empty() {
                report(format!("{at}: empty"));
            } else {
                old.clone_from(new);
            }
        }
        (old, new) => {
            if !same(old, new) {
                report(format!("{at}: must be {old}, as in English"));
            }
        }
    }
}

/// Whether two values that aren't words are the same. Fractions are kept
/// less exactly than they are written.
fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a as f32 == b as f32,
        _ => a == b,
    }
}

fn placeholders(mut text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    while let Some((_, rest)) = text.split_once('{') {
        let Some((name, after)) = rest.split_once('}') else {
            break;
        };
        out.insert(name.to_string());
        text = after;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new field with words in it has to be added to [`WORDS`], or it
    /// could never be translated.
    #[test]
    fn every_sentence_can_be_translated() {
        fn walk(v: &Value, at: &str, words: bool) {
            match v {
                Value::String(s) => {
                    assert!(words || !s.contains(' '), "{at} isn't in WORDS: {s:?}")
                }
                Value::Array(a) => a.iter().for_each(|v| walk(v, at, false)),
                Value::Object(o) => {
                    for (k, v) in o.iter().filter(|(k, _)| !LISTS.contains(&k.as_str())) {
                        walk(v, k, words || WORDS.contains(&k.as_str()));
                    }
                }
                _ => {}
            }
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let c = Content::load_dir(dir).expect("content loads");
        walk(
            &serde_json::to_value(&c.dilemmas).unwrap(),
            "dilemmas",
            false,
        );
        walk(
            &serde_json::to_value(&c.world.crisis).unwrap(),
            "crises",
            false,
        );
    }
}
