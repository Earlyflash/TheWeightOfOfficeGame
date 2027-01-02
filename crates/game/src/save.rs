//! Autosave: three slots, each holding one career (#357), in the platform's
//! data folder as `slot1.json` to `slot3.json`.
//!
//! - Linux: `$XDG_DATA_HOME/the-weight-of-office/` (default `~/.local/share/...`)
//! - Windows: `%APPDATA%\the-weight-of-office\`
//!
//! `LEADER_SAVE_DIR` overrides the folder (tests, screenshots). The sim does
//! the (de)serialising; this module only moves text to and from disk.

use crate::LeaderApp;
use crate::lang;
use sim::{Content, Game, Pack, SaveGame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const APP_DIR: &str = "the-weight-of-office";
/// The only save there was before the slots.
const OLD_FILE: &str = "autosave.json";
/// How many careers can be kept side by side.
pub(crate) const SLOTS: usize = 3;

/// What one slot holds.
#[derive(Debug, Default, PartialEq)]
pub(crate) enum SaveSlot {
    #[default]
    Empty,
    /// A save that can be resumed.
    Ready(Career),
    /// A save exists but can't be used, and why.
    Unusable(String),
}

/// A saved career in words, for the title menu and the Careers card.
#[derive(Debug, PartialEq)]
pub(crate) struct Career {
    /// The leader's full name, or "The President" for one without.
    pub(crate) name: String,
    /// The lines under it: party and date, then term and start.
    pub(crate) lines: [String; 2],
    /// One line for under "Continue".
    pub(crate) summary: String,
}

/// Every slot, and the one played last.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Careers {
    pub(crate) slots: [SaveSlot; SLOTS],
    /// The slot "Continue" resumes: the last played that can be resumed.
    pub(crate) latest: Option<usize>,
}

impl Careers {
    fn load(dir: &Path, content: &Arc<Content>, packs: &[Pack]) -> Careers {
        let slots = std::array::from_fn(|i| match read(&slot_path(dir, i), content, packs) {
            None => SaveSlot::Empty,
            Some(Ok(g)) if g.is_over() => SaveSlot::Empty,
            Some(Ok(g)) => SaveSlot::Ready(Career::of(&g)),
            Some(Err(e)) => SaveSlot::Unusable(e),
        });
        let latest = (0..SLOTS)
            .filter(|&i| matches!(slots[i], SaveSlot::Ready(_)))
            .max_by_key(|&i| played_at(&slot_path(dir, i)));
        Careers { slots, latest }
    }

    pub(crate) fn first_empty(&self) -> Option<usize> {
        self.slots.iter().position(|s| *s == SaveSlot::Empty)
    }

    pub(crate) fn any(&self) -> bool {
        self.slots.iter().any(|s| *s != SaveSlot::Empty)
    }

    /// The career "Continue" resumes.
    pub(crate) fn last_played(&self) -> Option<&Career> {
        match self.slots.get(self.latest?)? {
            SaveSlot::Ready(career) => Some(career),
            _ => None,
        }
    }

    /// Why no career can be resumed, when saves exist but none can.
    pub(crate) fn trouble(&self) -> Option<&str> {
        if self.latest.is_some() {
            return None;
        }
        self.slots.iter().find_map(|s| match s {
            SaveSlot::Unusable(why) => Some(why.as_str()),
            _ => None,
        })
    }
}

impl Career {
    fn of(g: &Game) -> Career {
        let leader = g.content.leader.as_ref();
        let named = leader.filter(|l| l.surname().is_some());
        let world = &g.content.world;
        let term = lang::fill(
            "careers.term",
            &[
                ("term", &g.term()),
                ("turn", &world.game.turn_label),
                ("n", &g.turn_in_term()),
            ],
        );
        let start = g.content.active_scenario().map_or(String::new(), |s| {
            format!(" · {} ({})", s.name, s.difficulty.label())
        });
        let start = match g.state.inheritance {
            Some(_) => format!(" · {}", crate::screens::old_country()),
            None => start,
        };
        let start = match g.uses_packs() {
            true => lang::fill("careers.with_packs", &[("start", &start)]),
            false => start,
        };
        let who = named.map_or(String::new(), |_| {
            format!("{} · ", g.content.leader_address())
        });
        Career {
            name: named.map_or(
                lang::fill("common.the_title", &[("title", &world.game.leader_title)]),
                |l| l.name.clone(),
            ),
            lines: [
                format!("{} · {}", world.election.party, g.date_label()),
                format!("{term}{start}"),
            ],
            summary: lang::fill(
                "careers.summary",
                &[("who", &who), ("term", &term), ("n", &g.decisions_taken())],
            ),
        }
    }
}

pub(crate) fn save_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("LEADER_SAVE_DIR") {
        return Some(PathBuf::from(d));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join(APP_DIR))
}

fn slot_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("slot{}.json", slot + 1))
}

/// When a save was last written; the oldest time there is if unknown.
fn played_at(path: &Path) -> SystemTime {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// The game saved in `path`, on `content` and those of `packs` it was played
/// with.
fn read(path: &Path, content: &Arc<Content>, packs: &[Pack]) -> Option<Result<Game, String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let save = SaveGame::from_json(&text).map_err(|e| e.to_string());
    Some(save.and_then(|s| {
        let content = match s.state.packs.is_empty() {
            true => Arc::clone(content),
            false => {
                let with = content.with_packs_of(&s.state.packs, packs);
                Arc::new(with.map_err(|e| e.to_string())?)
            }
        };
        Game::from_save(content, s).map_err(|e| e.to_string())
    }))
}

/// Move the single save of earlier versions into the first free slot. With
/// every slot taken it stays where it is: no career is ever written over.
fn migrate(dir: &Path) {
    let old = dir.join(OLD_FILE);
    if !old.exists() {
        return;
    }
    let free = (0..SLOTS).map(|i| slot_path(dir, i)).find(|p| !p.exists());
    if let Some(slot) = free
        && let Err(e) = std::fs::rename(&old, &slot)
    {
        eprintln!("moving {} to {} failed: {e}", old.display(), slot.display());
    }
}

impl LeaderApp {
    /// Saving is off for automated runs (`--autoplay` / `--screenshot`)
    /// unless `LEADER_SAVE_DIR` points them somewhere harmless.
    pub(crate) fn saving_enabled(&self) -> bool {
        !self.args.automated() || std::env::var_os("LEADER_SAVE_DIR").is_some()
    }

    /// Bring a save from before the slots along, once at startup.
    pub(crate) fn migrate_save(&self) {
        if self.saving_enabled()
            && let Some(dir) = save_dir()
        {
            migrate(&dir);
        }
    }

    /// Look at the save slots (for the title screen).
    pub(crate) fn refresh_careers(&mut self) {
        self.careers = match (&self.content, save_dir()) {
            (Some(content), Some(dir)) => Careers::load(&dir, content, &self.packs.packs),
            _ => Careers::default(),
        };
    }

    /// Resume the career in `slot`, if it can be.
    pub(crate) fn continue_game(&mut self, slot: usize) -> bool {
        let (Some(content), Some(dir)) = (&self.content, save_dir()) else {
            return false;
        };
        match read(&slot_path(&dir, slot), content, &self.packs.packs) {
            Some(Ok(g)) if !g.is_over() => {
                // Carrying on with the game just left keeps its screens as
                // they were, so a trip to the title can't reset a countdown.
                let same = self.slot == slot && self.game.is_some();
                self.slot = slot;
                // A new game begun and backed out of leaves nothing behind.
                self.title.slot = None;
                self.title.pick = None;
                self.title.inherit.past = None;
                self.telemetry.use_slot(slot);
                self.telemetry.game_resumed(&g);
                self.thinking = crate::thinking::Thinking::load(&dir, slot, &g);
                self.put_in_play(g);
                self.fresh_game = !same;
                self.news = None;
                self.recorded = None;
                self.screen = crate::Screen::Playing;
                self.start_guide();
                self.open_handover();
                true
            }
            _ => {
                self.refresh_careers();
                false
            }
        }
    }

    /// Delete the career in `slot`, for good.
    pub(crate) fn delete_career(&mut self, slot: usize) {
        if self.saving_enabled()
            && let Some(dir) = save_dir()
        {
            let path = slot_path(&dir, slot);
            if let Err(e) = std::fs::remove_file(&path) {
                eprintln!("deleting {} failed: {e}", path.display());
            }
            crate::thinking::remove(&dir, slot);
        }
        self.refresh_careers();
    }

    /// The slot a new game saves to: the one the player gave up for it,
    /// or else the first empty one. Automated runs always use the same.
    pub(crate) fn take_slot(&mut self) -> usize {
        if self.args.automated() {
            return self.args.slot.unwrap_or(0);
        }
        self.refresh_careers();
        // With none free the title screen has asked, so what is left is
        // the slot of the game that just ended.
        let picked = self.title.slot.take();
        picked
            .or_else(|| self.careers.first_empty())
            .unwrap_or(self.slot)
    }

    /// Write the current game to its slot, or clear the slot if it's over.
    /// Failures are reported on stderr but never interrupt play.
    pub(crate) fn autosave(&mut self) {
        if !self.saving_enabled() {
            return;
        }
        let (Some(game), Some(dir)) = (&self.game, save_dir()) else {
            return;
        };
        let path = slot_path(&dir, self.slot);
        if game.is_over() {
            crate::replay::write_last_game(game, &dir);
            let _ = std::fs::remove_file(&path);
            // The last decision's time is still wanted, for this sitting.
            self.thinking.catch_up(game);
            crate::thinking::remove(&dir, self.slot);
            self.record_result();
            return;
        }
        let result = (|| {
            std::fs::create_dir_all(&dir)?;
            // Write then rename, so a crash mid-write never leaves a
            // half-written save behind.
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, game.to_save().to_json())?;
            std::fs::rename(&tmp, &path)
        })();
        if let Err(e) = result {
            eprintln!("autosave to {} failed: {e}", path.display());
        }
        self.keep_thinking();
    }

    /// Write how long each decision has taken beside the save, with the time
    /// so far on the one under way.
    pub(crate) fn keep_thinking(&mut self) {
        if let (true, Some(game), Some(dir)) = (self.saving_enabled(), &self.game, save_dir())
            && !game.is_over()
        {
            self.thinking.catch_up(game);
            self.thinking.save(&dir, self.slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn content() -> Arc<Content> {
        let dir = sim::find_content_dir().expect("content");
        Arc::new(Content::load_dir(dir).expect("loads"))
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("leader-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn json(c: &Arc<Content>, seed: u64) -> String {
        Game::new(Arc::clone(c), seed).to_save().to_json()
    }

    fn seed_in(dir: &Path, slot: usize, c: &Arc<Content>) -> u64 {
        let game = read(&slot_path(dir, slot), c, &[]).expect("a save");
        game.expect("resumes").state.seed
    }

    #[test]
    fn an_old_autosave_becomes_slot_one() {
        let (c, dir) = (content(), folder("migrate"));
        std::fs::write(dir.join(OLD_FILE), json(&c, 7)).unwrap();
        migrate(&dir);
        assert!(!dir.join(OLD_FILE).exists());
        let careers = Careers::load(&dir, &c, &[]);
        assert_eq!(careers.latest, Some(0));
        assert_eq!(careers.first_empty(), Some(1));
        assert_eq!(seed_in(&dir, 0, &c), 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrating_never_writes_over_a_career() {
        let (c, dir) = (content(), folder("migrate-full"));
        for i in 0..SLOTS {
            std::fs::write(slot_path(&dir, i), json(&c, i as u64 + 1)).unwrap();
        }
        std::fs::write(dir.join(OLD_FILE), json(&c, 9)).unwrap();
        migrate(&dir);
        assert!(dir.join(OLD_FILE).exists());
        for i in 0..SLOTS {
            assert_eq!(seed_in(&dir, i, &c), i as u64 + 1);
        }
        // Once a slot is free, the old save moves in there.
        std::fs::remove_file(slot_path(&dir, 1)).unwrap();
        migrate(&dir);
        assert_eq!(seed_in(&dir, 1, &c), 9);
        assert!(!dir.join(OLD_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn continue_resumes_the_career_played_last() {
        let (c, dir) = (content(), folder("latest"));
        let now = SystemTime::now();
        for (slot, ago) in [(0, 30), (1, 10), (2, 20)] {
            let path = slot_path(&dir, slot);
            std::fs::write(&path, json(&c, slot as u64)).unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(now - Duration::from_secs(ago)).unwrap();
        }
        assert_eq!(Careers::load(&dir, &c, &[]).latest, Some(1));
        // A save that can't be read keeps its slot, but isn't continued.
        std::fs::write(slot_path(&dir, 1), "{").unwrap();
        let careers = Careers::load(&dir, &c, &[]);
        assert_eq!(careers.latest, Some(2));
        assert_eq!(careers.first_empty(), None);
        assert!(matches!(careers.slots[1], SaveSlot::Unusable(_)));
        assert_eq!(careers.trouble(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_career_with_a_pack_needs_it_back() {
        let (c, dir) = (content(), folder("packs"));
        let pack = crate::packs::tests::example(&c);
        let with = Arc::new(c.with_packs([&pack]));
        std::fs::write(slot_path(&dir, 0), json(&with, 7)).unwrap();
        let careers = Careers::load(&dir, &c, std::slice::from_ref(&pack));
        let SaveSlot::Ready(career) = &careers.slots[0] else {
            panic!("{:?}", careers.slots[0]);
        };
        assert!(career.lines[1].contains("player packs"));
        // Taken out of the folder, the slot says which one it was.
        let careers = Careers::load(&dir, &c, &[]);
        assert_eq!(careers.latest, None);
        let why = careers.trouble().expect("a reason");
        assert!(why.contains(&pack.info.name), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_career_names_its_leader_party_date_and_start() {
        let c = content();
        let sc = c.scenarios.first().expect("a scenario").clone();
        let leader = c.leader_choices.default_leader();
        let c = c.with_scenario(&sc.id).unwrap().with_leader(&leader);
        let g = Game::new(Arc::new(c), 3);
        let career = Career::of(&g);
        assert_eq!(career.name, leader.name);
        assert!(career.lines[0].contains(&leader.party));
        assert!(career.lines[0].contains(&g.date_label()));
        assert!(career.lines[1].contains(&sc.name));
        assert!(career.lines[1].contains(sc.difficulty.label()));
    }
}
