//! Player packs (#628): dilemmas, street voices and pictures that players
//! write themselves, from folders outside `content/`. docs/PACKS.md is the
//! writers' guide.
//!
//! A pack only ever adds. Its ids and flags are loaded with the pack's own
//! id in front (`harbour__night_ferry`), so two packs can't collide, and it
//! may read the main game's flags but not set or clear them. Each pack is
//! checked by the game's own validator against the main content. One that
//! fails is left out as a [`Broken`], with what is wrong and in which file;
//! it never stops the rest from loading.
//!
//! Like a background, the choice of packs is made on the content a game
//! starts from ([`Content::with_packs`]) and kept in the game's state, its
//! saves and its replays. With no packs, nothing here changes the content,
//! its version or any seed.

use crate::classified::{SECRET_PREFIX, secret_flag};
use crate::content::{Content, Dilemma, DilemmaFile};
use crate::game::Game;
use crate::validate::{Issue, Severity, is_ident, validate};
use crate::voices::{Line, Voices};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

/// Between a pack's id and the ids and flags it defines. Neither may contain
/// it, so what belongs to a pack can always be told apart.
const JOIN: &str = "__";
/// The main game's flags that are named after someone or something start with
/// these and a `_`, so no pack may be called that.
const TAKEN: [&str; 10] = [
    "resigned",
    "sacked",
    "disloyal",
    "loyal",
    "partner",
    "was",
    "project",
    "inherited",
    "leaker",
    "secret",
];
const MAX_ID_CHARS: usize = 32;
const MAX_NAME_CHARS: usize = 40;
const MAX_VERSION_CHARS: usize = 16;
/// Nothing a dilemma counts is anywhere near this, and sums of it are safe.
const MAX_NUMBER: i64 = 1000;
const MAX_TOML_BYTES: u64 = 1024 * 1024;
const MAX_PNG_BYTES: u64 = 64 * 1024;
const MAX_FILES: usize = 500;
/// Pictures are drawn at this size (see docs/ART.md).
const PICTURE: [u32; 2] = [48, 32];

/// Lists of flags a dilemma sets or clears: only ever the pack's own.
const SETS: [&str; 2] = ["set_flags", "clear_flags"];
/// Lists of flags a dilemma reads: the pack's own or the main game's.
const READS: [&str; 3] = ["flags", "not_flags", "any_flags"];
/// A promise's flag, and the options that break it.
const PROMISE: &str = "flag";
const BREAKS: &str = "breaks";

/// `pack.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
}

/// A pack that loaded and passed every check.
#[derive(Debug, Clone)]
pub struct Pack {
    pub info: PackInfo,
    pub folder: PathBuf,
    /// With the pack's id in front of their ids and flags.
    pub dilemmas: Vec<Dilemma>,
    pub voices: Vec<Line>,
    /// Its pictures: what a dilemma's `image` says, and the file.
    pub art: BTreeMap<String, PathBuf>,
    /// Things worth the writer's attention that don't stop it from playing.
    pub warnings: Vec<Issue>,
}

/// A pack that was left out.
#[derive(Debug, Clone)]
pub struct Broken {
    pub folder: PathBuf,
    /// Its name, if `pack.toml` could be read.
    pub name: Option<String>,
    /// What is wrong, by file (`location`). Never empty.
    pub issues: Vec<Issue>,
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let folder = self.folder.file_name().unwrap_or_default();
        let name = (self.name.clone()).unwrap_or_else(|| folder.to_string_lossy().into());
        write!(f, "{name} can't be used.")?;
        if let Some(i) = self.issues.first() {
            write!(f, " {}: {}", i.location, i.message)?;
        }
        match self.issues.len() {
            0 | 1 => Ok(()),
            2 => write!(f, " (and 1 more problem)"),
            n => write!(f, " (and {} more problems)", n - 1),
        }
    }
}

/// What is in the packs folder.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// In id order.
    pub packs: Vec<Pack>,
    pub broken: Vec<Broken>,
}

/// A pack a game is played with, as its save and replay remember it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct PackRef {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Of its dilemmas, so a pack edited since is noticed.
    pub fingerprint: String,
}

/// Why a saved game's packs don't match the ones there now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    /// It was played with these, which aren't in use.
    Missing(Vec<PackRef>),
    /// These have been edited since.
    Changed(Vec<PackRef>),
    /// These are in use, and it was played without them.
    Extra(Vec<PackRef>),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |packs: &[PackRef]| {
            let names = packs
                .iter()
                .map(|p| format!("\"{}\" ({})", p.name, p.version));
            names.collect::<Vec<_>>().join(", ")
        };
        match self {
            PackError::Missing(p) => {
                let which = match p.len() {
                    1 => "a player pack that isn't",
                    _ => "player packs that aren't",
                };
                write!(f, "it needs {which} in the packs folder: {}", list(p))
            }
            PackError::Changed(p) => write!(
                f,
                "a player pack has changed since this game was played: {}. Put the old version back to go on",
                list(p)
            ),
            PackError::Extra(p) => {
                write!(
                    f,
                    "this game was played without the player pack {}",
                    list(p)
                )
            }
        }
    }
}

impl std::error::Error for PackError {}

impl Pack {
    pub fn as_ref(&self) -> PackRef {
        // FNV-1a, as for the content's own version.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for d in &self.dilemmas {
            for b in serde_json::to_string(d).unwrap_or_default().bytes() {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        PackRef {
            id: self.info.id.clone(),
            name: self.info.name.clone(),
            version: self.info.version.clone(),
            fingerprint: format!("{hash:016x}"),
        }
    }
}

impl Content {
    /// This content with `packs` added, in id order. Apply them first, before
    /// a scenario or a leader. With none it is the same content, with the
    /// same version.
    pub fn with_packs<'a>(&self, packs: impl IntoIterator<Item = &'a Pack>) -> Content {
        let packs: BTreeMap<&str, &Pack> = packs
            .into_iter()
            .map(|p| (p.info.id.as_str(), p))
            .filter(|(id, _)| self.packs.iter().all(|have| have.id != *id))
            .collect();
        let mut out = self.clone();
        if packs.is_empty() {
            return out;
        }
        for p in packs.into_values() {
            p.dilemmas.iter().for_each(|d| out.add_dilemma(d.clone()));
            out.voices.line.extend(p.voices.iter().cloned());
            out.art.extend(p.art.clone());
            out.packs.push(p.as_ref());
        }
        out.refresh_version();
        out
    }

    /// This content with the packs a saved game or replay was played with,
    /// from those `found` now, or why that can't be done.
    pub fn with_packs_of(&self, played: &[PackRef], found: &[Pack]) -> Result<Content, PackError> {
        let wanted = |p: &&Pack| played.iter().any(|w| w.id == p.info.id);
        let out = self.with_packs(found.iter().filter(wanted));
        same_packs(played, &out.packs)?;
        Ok(out)
    }
}

/// Whether a game `played` with some packs fits content that has `now`.
pub(crate) fn same_packs(played: &[PackRef], now: &[PackRef]) -> Result<(), PackError> {
    let without = |some: &[PackRef], others: &[PackRef]| -> Vec<PackRef> {
        let lacks = |p: &&PackRef| others.iter().all(|o| o.id != p.id);
        some.iter().filter(lacks).cloned().collect()
    };
    let missing = without(played, now);
    if !missing.is_empty() {
        return Err(PackError::Missing(missing));
    }
    let changed = |p: &&PackRef| {
        now.iter()
            .any(|n| n.id == p.id && n.fingerprint != p.fingerprint)
    };
    let changed: Vec<PackRef> = played.iter().filter(changed).cloned().collect();
    if !changed.is_empty() {
        return Err(PackError::Changed(changed));
    }
    match without(now, played) {
        extra if extra.is_empty() => Ok(()),
        extra => Err(PackError::Extra(extra)),
    }
}

impl Game {
    /// Whether this game has player packs in it, so it isn't the game
    /// everyone else plays.
    pub fn uses_packs(&self) -> bool {
        !self.state.packs.is_empty()
    }
}

/// Every pack in `dir`, one folder each, checked against `base` (the main
/// content, without packs). No such folder = no packs.
pub fn find(dir: &Path, base: &Content) -> Found {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.is_dir() && !hidden(p))
        .collect();
    folders.sort();
    let mut found = Found::default();
    if folders.is_empty() {
        return found;
    }
    let main = Main::of(base);
    for folder in folders {
        match main.load(&folder) {
            Err(broken) => found.broken.push(broken),
            Ok(p) => match found.packs.iter().find(|x| x.info.id == p.info.id) {
                None => found.packs.push(p),
                Some(first) => {
                    let msg = format!(
                        "another pack, \"{}\", already has the id '{}'",
                        first.info.name, p.info.id
                    );
                    found.broken.push(Broken {
                        folder,
                        name: Some(p.info.name),
                        issues: vec![error("pack.toml", msg)],
                    });
                }
            },
        }
    }
    found.packs.sort_by(|a, b| a.info.id.cmp(&b.info.id));
    found
}

/// The pack in `folder`, checked against `base` (the main content, without
/// packs).
pub fn load(folder: &Path, base: &Content) -> Result<Pack, Broken> {
    Main::of(base).load(folder)
}

fn hidden(p: &Path) -> bool {
    p.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

fn error(file: &str, message: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Error,
        location: file.into(),
        message: message.into(),
    }
}

/// The main content, and what checking a pack against it needs.
struct Main<'a> {
    content: &'a Content,
    flags: BTreeSet<String>,
    /// What the validator says about it without any pack.
    known: BTreeSet<(String, String)>,
}

impl<'a> Main<'a> {
    fn of(content: &'a Content) -> Self {
        let mut flags = BTreeSet::new();
        for json in [
            serde_json::to_value(&content.world),
            serde_json::to_value(&content.dilemmas),
            serde_json::to_value(&content.scenarios),
        ] {
            note_flags(&json.unwrap_or_default(), false, &mut flags);
        }
        let known = validate(content)
            .into_iter()
            .map(|i| (i.location, i.message))
            .collect();
        Self {
            content,
            flags,
            known,
        }
    }

    /// Whether the main game has a flag of this name.
    fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(flag) || is_taken(flag)
    }

    fn load(&self, folder: &Path) -> Result<Pack, Broken> {
        let mut broken = Broken {
            folder: folder.to_path_buf(),
            name: None,
            issues: Vec::new(),
        };
        let files = match files_in(folder) {
            Ok(f) => f,
            Err(issue) => {
                broken.issues.push(issue);
                return Err(broken);
            }
        };
        let info: PackInfo = match read_info(folder, &files) {
            Ok(i) => i,
            Err(issue) => {
                broken.issues.push(issue);
                return Err(broken);
            }
        };
        broken.name = Some(info.name.clone());
        broken.issues.extend(check_info(&info));
        if !broken.issues.is_empty() {
            return Err(broken);
        }
        self.read(folder, info, &files).map_err(|issues| {
            broken.issues = issues;
            broken
        })
    }

    fn read(&self, folder: &Path, info: PackInfo, files: &[String]) -> Result<Pack, Vec<Issue>> {
        let mut issues = Vec::new();
        let mut art = BTreeMap::new();
        let mut papers: Vec<(&str, Table)> = Vec::new();
        let mut voices = Table::new();
        for file in files {
            let path = folder.join(file);
            let done = if file.starts_with("dilemmas/") {
                parse::<DilemmaFile>(&path).map(|t| papers.push((file, t)))
            } else if file == "voices.toml" {
                parse::<Voices>(&path).map(|t| voices = t)
            } else if file.starts_with("events/") {
                check_picture(&path).map(|()| {
                    art.insert(format!("packs/{}/{file}", info.id), path);
                })
            } else {
                Ok(())
            };
            if let Err(m) = done {
                issues.push(error(file, m));
            }
        }
        if papers.is_empty() && voices.is_empty() && issues.is_empty() {
            let msg = "there are no dilemmas or voices in this pack";
            issues.push(error("pack.toml", msg));
        }
        if !issues.is_empty() {
            return Err(issues);
        }

        // Everything the pack defines, before any of it is renamed.
        let mut own = Own {
            pack: &info.id,
            main: self,
            ids: BTreeSet::new(),
            flags: BTreeSet::new(),
            art: &art,
        };
        for (_, t) in &papers {
            for d in dilemmas(t) {
                own.ids.extend(text_of(d.get("id")));
                own.note(d);
            }
        }
        let mut out = Vec::new();
        for (file, mut t) in papers {
            let mut problems = Vec::new();
            own.rename_file(&mut t, &mut problems);
            match t.try_into::<DilemmaFile>() {
                Ok(f) => out.extend(f.into_dilemmas().map(|mut d| {
                    d.source = file.into();
                    d
                })),
                Err(e) => problems.push(e.message().to_string()),
            }
            issues.extend(problems.into_iter().map(|m| error(file, m)));
        }
        let mut problems = Vec::new();
        own.rename_voices(&mut voices, &mut problems);
        let lines = match voices.try_into::<Voices>() {
            Ok(v) => v.line,
            Err(e) => {
                problems.push(e.message().to_string());
                Vec::new()
            }
        };
        issues.extend(problems.into_iter().map(|m| error("voices.toml", m)));
        if !issues.is_empty() {
            return Err(issues);
        }
        let mut pack = Pack {
            info,
            folder: folder.to_path_buf(),
            dilemmas: out,
            voices: lines,
            art,
            warnings: Vec::new(),
        };
        let (errors, warnings) = self.validate(&pack);
        if !errors.is_empty() {
            return Err(errors);
        }
        pack.warnings = warnings;
        Ok(pack)
    }

    /// What the game's validator says about `pack` that it doesn't say
    /// without it, in the writer's own names: errors, then warnings.
    fn validate(&self, pack: &Pack) -> (Vec<Issue>, Vec<Issue>) {
        let prefix = format!("{}{JOIN}", pack.info.id);
        let before = self.content.voices.line.len();
        validate(&self.content.with_packs([pack]))
            .into_iter()
            .filter(|i| {
                !self
                    .known
                    .contains(&(i.location.clone(), i.message.clone()))
            })
            .map(|i| {
                let about = |d: &&Dilemma| {
                    i.location.contains(&format!("'{}'", d.id))
                        || i.message.contains(&format!("'{}'", d.id))
                };
                let (file, place) = if let Some(rest) = i.location.strip_prefix("voices line ") {
                    let (n, who) = rest.split_once(' ').unwrap_or((rest, ""));
                    let n = n.parse::<usize>().unwrap_or(0).saturating_sub(before);
                    ("voices.toml".to_string(), format!("line {n} {who}"))
                } else if let Some(d) = pack.dilemmas.iter().find(about) {
                    let file = d.source.display().to_string();
                    let place = i.location.replace(&format!(" ({file})"), "");
                    (file, place)
                } else {
                    ("dilemmas".to_string(), i.location)
                };
                Issue {
                    severity: i.severity,
                    location: file,
                    message: format!("{place}: {}", i.message).replace(&prefix, ""),
                }
            })
            .partition(|i| i.severity == Severity::Error)
    }
}

/// What one pack defines, for telling its names from the main game's.
struct Own<'a> {
    pack: &'a str,
    main: &'a Main<'a>,
    ids: BTreeSet<String>,
    flags: BTreeSet<String>,
    art: &'a BTreeMap<String, PathBuf>,
}

impl Own<'_> {
    /// Collect the flags that `t` or anything in it sets.
    fn note(&mut self, t: &Table) {
        for (k, v) in t {
            match v {
                Value::String(s) if k == PROMISE => {
                    self.flags.insert(s.clone());
                }
                Value::Array(a) if k == "set_flags" => {
                    self.flags.extend(a.iter().filter_map(|x| text_of(Some(x))));
                }
                Value::Array(a) => a
                    .iter()
                    .filter_map(Value::as_table)
                    .for_each(|t| self.note(t)),
                Value::Table(t) => self.note(t),
                _ => {}
            }
        }
    }

    fn prefixed(&self, name: &str) -> String {
        format!("{}{JOIN}{name}", self.pack)
    }

    fn rename_file(&self, t: &mut Table, problems: &mut Vec<String>) {
        if t.contains_key("crisis") {
            problems.push("a pack can't add a [[crisis]], only dilemmas".into());
        }
        if t.contains_key("unlock") {
            problems.push("a pack can't use `unlock`".into());
        }
        let Some(Value::Array(list)) = t.get_mut("dilemma") else {
            return;
        };
        for d in list.iter_mut().filter_map(Value::as_table_mut) {
            let id = text_of(d.get("id")).unwrap_or_default();
            let mut wrong = Vec::new();
            if !own_name(&id) {
                wrong.push(format!("the id must be snake_case, without '{JOIN}'"));
            }
            if d.contains_key("unlock") {
                wrong.push("a pack can't use `unlock`".into());
            }
            d.insert("id".into(), self.prefixed(&id).into());
            if let Some(image) = text_of(d.get("image")) {
                match self.picture(&image) {
                    Ok(key) => {
                        d.insert("image".into(), key.into());
                    }
                    Err(m) => wrong.push(m),
                }
            }
            self.rename(d, &mut wrong);
            problems.extend(wrong.into_iter().map(|m| format!("dilemma '{id}': {m}")));
        }
    }

    fn rename_voices(&self, t: &mut Table, problems: &mut Vec<String>) {
        let Some(Value::Array(list)) = t.get_mut("line") else {
            return;
        };
        for (i, l) in list.iter_mut().filter_map(Value::as_table_mut).enumerate() {
            let mut wrong = Vec::new();
            if let Some(id) = text_of(l.get("dilemma")) {
                if self.ids.contains(&id) {
                    l.insert("dilemma".into(), self.prefixed(&id).into());
                } else {
                    wrong.push(format!("'{id}' is not a dilemma in this pack"));
                }
            }
            self.rename(l, &mut wrong);
            problems.extend(wrong.into_iter().map(|m| format!("line {}: {m}", i + 1)));
        }
    }

    /// The `image` of one of the pack's pictures, or of the main game's.
    fn picture(&self, image: &str) -> Result<String, String> {
        if !image.starts_with("events/") || image.contains("..") || image.contains('\\') {
            return Err(format!(
                "image '{image}' must be a PNG in the pack's events/ folder"
            ));
        }
        let key = format!("packs/{}/{image}", self.pack);
        if self.art.contains_key(&key) {
            return Ok(key);
        }
        let shared = self.main.content.root.as_ref().map(|r| r.join(image));
        match shared.is_some_and(|p| p.is_file()) {
            true => Ok(image.to_string()),
            false => Err(format!("there is no picture '{image}'")),
        }
    }

    /// Put the pack's id in front of the names it defines, everywhere in
    /// `t`, and note what a pack can't do.
    fn rename(&self, t: &mut Table, problems: &mut Vec<String>) {
        for (k, v) in t.iter_mut() {
            let key = k.as_str();
            match v {
                Value::Integer(n) if n.unsigned_abs() > MAX_NUMBER as u64 => {
                    problems.push(format!(
                        "{key} = {n} is too big (at most {MAX_NUMBER} either way)"
                    ));
                }
                Value::String(s) if key == PROMISE => match self.set(s) {
                    Ok(name) => *s = name,
                    Err(m) => problems.push(m),
                },
                Value::String(s) if key == "followup" => {
                    if self.ids.contains(s) {
                        *s = self.prefixed(s);
                    } else {
                        problems.push(format!("followup '{s}' is not a dilemma in this pack"));
                    }
                }
                Value::Array(a) => {
                    for x in a {
                        match x {
                            Value::Table(t) => self.rename(t, problems),
                            Value::String(s) => {
                                let name = if SETS.contains(&key) || key == BREAKS {
                                    self.set(s)
                                } else if READS.contains(&key) {
                                    self.read(s)
                                } else {
                                    continue;
                                };
                                match name {
                                    Ok(name) => *s = name,
                                    Err(m) => problems.push(m),
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Value::Table(t) => self.rename(t, problems),
                _ => {}
            }
        }
    }

    /// The full name of a flag the pack sets, clears or breaks.
    fn set(&self, flag: &str) -> Result<String, String> {
        if self.main.has_flag(flag) {
            return Err(format!(
                "flag '{flag}' belongs to the main game: a pack can read it, not change it"
            ));
        }
        if !own_name(flag) {
            return Err(format!(
                "flag '{flag}' must be snake_case, without '{JOIN}'"
            ));
        }
        if !self.flags.contains(flag) {
            return Err(format!("nothing in this pack sets flag '{flag}'"));
        }
        Ok(self.prefixed(flag))
    }

    /// The full name of a flag the pack reads.
    fn read(&self, flag: &str) -> Result<String, String> {
        // Set by the game while the reason behind a dilemma is a secret.
        if let Some(id) = flag.strip_prefix(SECRET_PREFIX)
            && self.ids.contains(id)
        {
            return Ok(secret_flag(&self.prefixed(id)));
        }
        if self.main.has_flag(flag) {
            return Ok(flag.to_string());
        }
        if self.flags.contains(flag) {
            return Ok(self.prefixed(flag));
        }
        Err(format!(
            "nothing sets flag '{flag}', in this pack or the main game"
        ))
    }
}

fn own_name(name: &str) -> bool {
    is_ident(name) && !name.contains(JOIN)
}

/// Whether `name` starts like the flags the main game names after people.
fn is_taken(name: &str) -> bool {
    TAKEN.iter().any(|t| {
        name.strip_prefix(t)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    })
}

fn text_of(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_string)
}

fn dilemmas(t: &Table) -> impl Iterator<Item = &Table> {
    let list = t.get("dilemma").and_then(Value::as_array);
    list.into_iter().flatten().filter_map(Value::as_table)
}

/// Every string under a key with "flag" in its name.
fn note_flags(v: &serde_json::Value, under: bool, out: &mut BTreeSet<String>) {
    match v {
        serde_json::Value::String(s) if under => {
            out.insert(s.clone());
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| note_flags(x, under, out)),
        serde_json::Value::Object(o) => o
            .iter()
            .for_each(|(k, x)| note_flags(x, k.contains("flag"), out)),
        _ => {}
    }
}

/// The files in `folder` that a pack is made of, with `/` between folders,
/// in order. Links are refused: they could lead out of the pack.
fn files_in(folder: &Path) -> Result<Vec<String>, Issue> {
    fn walk(root: &Path, at: &str, out: &mut Vec<String>) -> Result<(), Issue> {
        let failed = |e: std::io::Error| {
            let place = if at.is_empty() { "the folder" } else { at };
            error(place, format!("can't be read ({e})"))
        };
        for entry in std::fs::read_dir(root.join(at)).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let file = match at {
                "" => name.clone(),
                _ => format!("{at}/{name}"),
            };
            if name.starts_with('.') {
                continue;
            }
            // Doesn't follow a link, so a link is neither of these.
            let kind = entry.file_type().map_err(failed)?;
            let is = |ext: &str| name.to_lowercase().ends_with(ext);
            let wanted = match at.split('/').next().unwrap_or_default() {
                "" if kind.is_dir() => name == "dilemmas" || name == "events",
                "" => {
                    let ours = name == "pack.toml" || name == "voices.toml";
                    if is(".toml") && !ours {
                        let msg = "a pack has only pack.toml, voices.toml, and files in dilemmas/ and events/";
                        return Err(error(&file, msg));
                    }
                    ours || name == "dilemmas" || name == "events"
                }
                "dilemmas" => kind.is_dir() || is(".toml"),
                _ => kind.is_dir() || is(".png"),
            };
            if kind.is_symlink() && (wanted || !at.is_empty()) {
                let msg = "is a link; a pack can only use files of its own";
                return Err(error(&file, msg));
            }
            if !wanted {
                continue;
            }
            if kind.is_dir() {
                walk(root, &file, out)?;
            } else if kind.is_file() {
                out.push(file);
            }
            if out.len() > MAX_FILES {
                let msg = format!("there are more than {MAX_FILES} files in this pack");
                return Err(error("the folder", msg));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(folder, "", &mut out)?;
    out.sort();
    Ok(out)
}

fn read_info(folder: &Path, files: &[String]) -> Result<PackInfo, Issue> {
    if !files.iter().any(|f| f == "pack.toml") {
        let msg = "is missing: it gives the pack's id, name, author and version";
        return Err(error("pack.toml", msg));
    }
    let table = parse::<PackInfo>(&folder.join("pack.toml"));
    table
        .and_then(|t| t.try_into().map_err(|e| e.message().to_string()))
        .map_err(|m| error("pack.toml", m))
}

fn check_info(info: &PackInfo) -> Vec<Issue> {
    let mut wrong = Vec::new();
    let id = &info.id;
    if !own_name(id) || id.ends_with('_') || id.len() > MAX_ID_CHARS {
        wrong.push(format!(
            "id '{id}' must be snake_case, without '{JOIN}', and at most {MAX_ID_CHARS} characters"
        ));
    } else if is_taken(id) {
        wrong.push(format!("id '{id}' is a name the game uses; pick another"));
    }
    for (what, text, max) in [
        ("name", &info.name, MAX_NAME_CHARS),
        ("author", &info.author, MAX_NAME_CHARS),
        ("version", &info.version, MAX_VERSION_CHARS),
    ] {
        let n = text.trim().chars().count();
        if n == 0 || n > max || text.chars().any(char::is_control) {
            wrong.push(format!("{what} must be one line of 1 to {max} characters"));
        }
    }
    let issues = wrong.into_iter().map(|m| error("pack.toml", m));
    issues.collect()
}

/// `path` as a table, once it has parsed as a `T`: that finds mistakes while
/// they can still be told by line.
fn parse<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Table, String> {
    let text = String::from_utf8(read(path, MAX_TOML_BYTES)?)
        .map_err(|_| "isn't plain text (UTF-8)".to_string())?;
    toml::from_str::<T>(&text).map_err(|e| e.to_string().trim_end().to_string())?;
    toml::from_str(&text).map_err(|e| e.message().to_string())
}

fn read(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| format!("can't be read ({e})");
    if std::fs::metadata(path).map_err(failed)?.len() > max {
        return Err(format!("is too big (at most {} KB)", max / 1024));
    }
    std::fs::read(path).map_err(failed)
}

/// A PNG of the size every dilemma picture has.
fn check_picture(path: &Path) -> Result<(), String> {
    let bytes = read(path, MAX_PNG_BYTES)?;
    // Signature, then the header chunk: length, "IHDR", width, height.
    let side = |at: usize| {
        let b = bytes.get(at..at + 4)?;
        Some(u32::from_be_bytes(b.try_into().ok()?))
    };
    let [w, h] = PICTURE;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.get(12..16) != Some(b"IHDR") {
        return Err("isn't a PNG picture".into());
    }
    if (side(16), side(20)) != (Some(w), Some(h)) {
        return Err(format!("must be exactly {w} by {h} pixels"));
    }
    Ok(())
}
