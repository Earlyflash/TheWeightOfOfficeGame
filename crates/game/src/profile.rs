//! The player's record across games: their best result in each scenario
//! (#442), which decides what "Choose your start" has unlocked. Kept in a
//! small `profile.json` next to the save. The sim never sees it.
//!
//! Automated runs neither read nor write it unless `LEADER_SAVE_DIR` points
//! them somewhere harmless, like the settings.

use crate::LeaderApp;
use serde::{Deserialize, Serialize};
use sim::{Scenario, ScenarioResult};
use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "profile.json";

/// Everything in the file. Missing keys take their defaults, so new ones
/// never break an old profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    /// Scenario id -> how it went.
    scenarios: BTreeMap<String, Record>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub(crate) best: ScenarioResult,
    /// The day the goal was first met (UTC, `YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_beaten: Option<String>,
}

/// What a finished game added to the profile, for the game-over card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct News {
    pub(crate) best: ScenarioResult,
    /// Ids of the scenarios it opened, in picker order.
    pub(crate) unlocked: Vec<String>,
}

impl Profile {
    /// The profile in `dir`, or an empty one. A file that can't be read as
    /// one is set aside rather than overwritten by the next result.
    pub(crate) fn load_from(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Profile::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            let aside = path.with_extension("json.bad");
            eprintln!("{FILE}: {e}; starting afresh, old file kept as {aside:?}");
            let _ = std::fs::rename(&path, aside);
            Profile::default()
        })
    }

    pub(crate) fn save_to(&self, dir: &Path) {
        let result = serde_json::to_string_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                std::fs::create_dir_all(dir)?;
                // Write then rename, so a crash never leaves half a file.
                let path = dir.join(FILE);
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, text)?;
                std::fs::rename(&tmp, &path)
            });
        if let Err(e) = result {
            eprintln!("could not save {FILE}: {e}");
        }
    }

    pub(crate) fn record(&self, id: &str) -> Option<&Record> {
        self.scenarios.get(id)
    }

    /// Whether the player has earned the right to start `sc`.
    pub(crate) fn unlocked(&self, sc: &Scenario) -> bool {
        sc.unlocked(|id| self.record(id).map(|r| r.best))
    }

    /// Note how scenario `id` went. Returns what's new when that beats the
    /// player's best; a missed goal is remembered but is never news.
    pub(crate) fn finish(
        &mut self,
        scenarios: &[Scenario],
        id: &str,
        result: ScenarioResult,
        today: &str,
    ) -> Option<News> {
        if self.record(id).is_some_and(|r| r.best >= result) {
            return None;
        }
        let shut: Vec<&Scenario> = scenarios.iter().filter(|s| !self.unlocked(s)).collect();
        let beaten = result > ScenarioResult::Failed;
        let first = self.record(id).and_then(|r| r.first_beaten.clone());
        let record = Record {
            best: result,
            first_beaten: first.or_else(|| beaten.then(|| today.to_string())),
        };
        self.scenarios.insert(id.to_string(), record);
        beaten.then(|| News {
            best: result,
            unlocked: shut
                .into_iter()
                .filter(|s| self.unlocked(s))
                .map(|s| s.id.clone())
                .collect(),
        })
    }
}

impl LeaderApp {
    /// Read the profile at startup.
    pub(crate) fn load_profile(&mut self) {
        if self.saving_enabled()
            && let Some(dir) = crate::save::save_dir()
        {
            self.profile = Profile::load_from(&dir);
        }
    }

    /// Whether `sc` can be started from "Choose your start".
    pub(crate) fn can_start(&self, sc: &Scenario) -> bool {
        self.args.unlock_all || self.profile.unlocked(sc)
    }

    /// The game just ended: keep its scenario's result if it is the
    /// player's best. Safe to call again for the same game.
    pub(crate) fn record_result(&mut self) {
        let (Some(game), Some(dir)) = (&self.game, crate::save::save_dir()) else {
            return;
        };
        let (Some(result), Some(sc)) = (game.scenario_result(), game.content.active_scenario())
        else {
            return;
        };
        let before = self.profile.clone();
        let today = crate::telemetry::today();
        let news = self
            .profile
            .finish(&game.content.scenarios, &sc.id, result, &today);
        if news.is_some() {
            self.news = news;
        }
        if self.profile != before {
            self.profile.save_to(&dir);
        }
    }

    /// Straight into scenario `id` with the leader who just finished.
    pub(crate) fn play_scenario(&mut self, id: &str) {
        let found = self
            .content
            .as_ref()
            .and_then(|c| c.scenarios.iter().position(|s| s.id == id));
        let Some(i) = found else { return };
        self.title.scenario = i;
        let leader = self.game.as_ref().and_then(|g| g.content.leader.clone());
        self.new_game(leader.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ScenarioResult::{Failed, Gold, Met};
    use sim::UnlockAt;

    fn ladder() -> Vec<Scenario> {
        let rung = |id: &str, by: Option<&str>, unlock| Scenario {
            id: id.into(),
            unlocked_by: by.map(str::to_string),
            unlock,
            ..Scenario::default()
        };
        vec![
            rung("a", None, UnlockAt::Met),
            rung("b", Some("a"), UnlockAt::Met),
            rung("c", Some("a"), UnlockAt::Gold),
        ]
    }

    #[test]
    fn only_a_better_result_is_news() {
        let l = ladder();
        let mut p = Profile::default();
        assert!(p.unlocked(&l[0]) && !p.unlocked(&l[1]) && !p.unlocked(&l[2]));

        assert_eq!(p.finish(&l, "a", Failed, "2026-12-01"), None);
        assert_eq!(p.record("a").unwrap().first_beaten, None);
        assert!(!p.unlocked(&l[1]));

        let news = p.finish(&l, "a", Met, "2026-12-02").unwrap();
        assert_eq!((news.best, news.unlocked), (Met, vec!["b".to_string()]));
        assert_eq!(p.finish(&l, "a", Met, "2026-12-03"), None);
        assert_eq!(p.finish(&l, "a", Failed, "2026-12-03"), None);

        let news = p.finish(&l, "a", Gold, "2026-12-04").unwrap();
        assert_eq!((news.best, news.unlocked), (Gold, vec!["c".to_string()]));
        let r = p.record("a").unwrap();
        assert_eq!(r.best, Gold);
        assert_eq!(r.first_beaten.as_deref(), Some("2026-12-02"));
    }

    #[test]
    fn an_unlock_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("leader-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let l = ladder();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        let mut p = Profile::default();
        p.finish(&l, "a", Met, "2026-12-02");
        p.save_to(&dir);
        let back = Profile::load_from(&dir);
        assert_eq!(back, p);
        assert!(back.unlocked(&l[1]));

        // A file from a later build with more in it still loads; a broken
        // one is kept aside.
        std::fs::write(dir.join(FILE), r#"{"endings": ["x"]}"#).unwrap();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        std::fs::write(dir.join(FILE), "{").unwrap();
        assert_eq!(Profile::load_from(&dir), Profile::default());
        assert!(dir.join("profile.json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
