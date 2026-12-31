//! How long the player spent on each decision (#699), so the end of a game
//! can ask which one was hardest. It runs whatever the player said about
//! telemetry, has nothing to do with telemetry's own timings, and never
//! leaves the computer: each save slot has its file, `thinking-1.json` to
//! `thinking-3.json`, beside the save.
//!
//! A paper's clock runs while it is open in front of the player, and adds up
//! over polls, cabinet votes, notes in writing and quarters slept on. The
//! words shown are kept too, since they can depend on the day.

use serde::{Deserialize, Serialize};
use sim::Game;
use std::path::{Path, PathBuf};

/// After this many seconds with no mouse, key or gamepad input, the player
/// has left the desk…
const AWAY_AFTER: f32 = 120.0;
/// …and only this much of the quiet spell counts.
const AWAY_COUNTS: f32 = 30.0;
/// The most one decision can count for.
const CAP: f32 = 900.0;
/// How fast the paper is taken to be read, in words a second, so long
/// papers don't win by default.
const READING: f32 = 200.0 / 60.0;
/// How many decisions the player picks the hardest from.
const ASKED: usize = 3;

/// One paper: what was on it and how long it was thought about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Thought {
    pub(crate) turn: u32,
    pub(crate) dilemma: String,
    pub(crate) title: String,
    /// The briefing as shown, a blank line between paragraphs.
    pub(crate) text: String,
    /// The labels of the options on offer.
    pub(crate) options: Vec<String>,
    /// The one taken, once it has been.
    pub(crate) choice: Option<String>,
    pub(crate) words: usize,
    pub(crate) seconds: f32,
    /// The options opened (their indices into the dilemma's), so the
    /// ministers' lines that were shown count as reading.
    #[serde(default)]
    pub(crate) opened: Vec<usize>,
}

impl Thought {
    /// The time left once the paper had been read.
    fn beyond_reading(&self) -> f32 {
        (self.seconds - self.words as f32 / READING).max(0.0)
    }

    /// "4 minutes", or "40 seconds" under a minute.
    pub(crate) fn time(&self) -> String {
        let (n, unit) = match self.seconds.round() as u32 {
            s @ 0..60 => (s, "second"),
            s => ((s + 30) / 60, "minute"),
        };
        let s = if n == 1 { "" } else { "s" };
        format!("{n} {unit}{s}")
    }

    /// Copy what is on the paper now.
    fn look(&mut self, game: &Game, selected: Option<usize>) {
        let Some(d) = game.current_dilemma() else {
            return;
        };
        if let Some(n) = selected.filter(|n| !self.opened.contains(n)) {
            self.opened.push(n);
        }
        let options = game.available_options();
        self.turn = game.state.turn;
        self.title = d.title.clone();
        self.text = game.briefing().join("\n\n");
        self.options = options.iter().map(|(_, c)| c.label.clone()).collect();
        let count = |text: &str| text.split_whitespace().count();
        let mut words = count(&self.text);
        words += self.options.iter().map(|o| count(o)).sum::<usize>();
        words += (game.accounts().iter())
            .map(|a| count(&a.text))
            .sum::<usize>();
        words += (d.classified.as_ref()).map_or(0, |s| count(&s.reason) + count(&s.public));
        for (_, c) in options.iter().filter(|(i, _)| self.opened.contains(i)) {
            words += game.advice(c).map(|a| count(&a.text)).sum::<usize>();
        }
        self.words = words;
    }
}

/// One frame, as the clock sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// Seconds since the last frame.
    pub(crate) dt: f32,
    /// The paper was open, in a focused window, all that time.
    pub(crate) reading: bool,
    /// The player moved, clicked or pressed something.
    pub(crate) touched: bool,
    /// The option open on the paper.
    pub(crate) selected: Option<usize>,
}

/// What is kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    seed: u64,
    decided: Vec<Thought>,
    /// Papers not decided yet: the one on the desk and any slept on.
    open: Vec<Thought>,
}

/// The clock for the game being played.
#[derive(Debug, Default)]
pub(crate) struct Thinking {
    kept: Kept,
    /// How much of `GameState::history` has been looked at.
    seen: usize,
    /// The paper the clock is on.
    on: Option<String>,
    /// Seconds since the player last touched anything, not yet added.
    spell: f32,
    /// What the paper was last copied for: turn, actions so far, option open.
    looked: Option<(u32, usize, Option<usize>)>,
}

fn path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("thinking-{}.json", slot + 1))
}

/// Forget the times kept for the career in `slot`.
pub(crate) fn remove(dir: &Path, slot: usize) {
    let _ = std::fs::remove_file(path(dir, slot));
}

impl Thinking {
    /// A game starts, or one with no times kept is picked up.
    pub(crate) fn start(game: &Game) -> Thinking {
        Thinking {
            kept: Kept {
                seed: game.state.seed,
                ..Kept::default()
            },
            seen: game.state.history.len(),
            ..Thinking::default()
        }
    }

    /// The times kept in `dir` for `slot`, as far as they are this game's. A
    /// missing, broken or foreign file means no times.
    pub(crate) fn load(dir: &Path, slot: usize, game: &Game) -> Thinking {
        let mut thinking = Thinking::start(game);
        let kept = std::fs::read_to_string(path(dir, slot))
            .ok()
            .and_then(|t| serde_json::from_str::<Kept>(&t).ok());
        let Some(mut kept) = kept.filter(|k| k.seed == game.state.seed) else {
            return thinking;
        };
        let st = &game.state;
        kept.decided.retain(|t| {
            (st.history.iter()).any(|o| {
                !o.deputy
                    && o.turn == t.turn
                    && o.dilemma == t.dilemma
                    && Some(&o.choice) == t.choice.as_ref()
            })
        });
        kept.open.retain(|t| {
            st.current.as_ref() == Some(&t.dilemma) || st.deferred.contains(&t.dilemma)
        });
        thinking.kept = kept;
        thinking
    }

    /// Write the times beside the save, the decision under way included.
    pub(crate) fn save(&mut self, dir: &Path, slot: usize) {
        self.settle();
        let path = path(dir, slot);
        let result = (|| {
            std::fs::create_dir_all(dir)?;
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_string(&self.kept)?)?;
            std::fs::rename(&tmp, &path)
        })();
        if let Err(e) = result {
            eprintln!("saving {} failed: {e}", path.display());
        }
    }

    /// Add the quiet spell so far to the paper it was spent on.
    fn settle(&mut self) {
        let spell = std::mem::take(&mut self.spell);
        let counts = if spell > AWAY_AFTER {
            AWAY_COUNTS
        } else {
            spell
        };
        let paper = self.kept.open.iter_mut();
        if let Some(t) = paper
            .into_iter()
            .find(|t| Some(&t.dilemma) == self.on.as_ref())
        {
            t.seconds = (t.seconds + counts).min(CAP);
        }
    }

    /// File the decisions taken since the last look. Those a deputy or a
    /// minister took aren't the player's.
    pub(crate) fn catch_up(&mut self, game: &Game) {
        let history = &game.state.history;
        if history.len() == self.seen {
            return;
        }
        self.settle();
        for o in history.iter().skip(self.seen) {
            let open = &mut self.kept.open;
            let Some(n) = open.iter().position(|t| t.dilemma == o.dilemma) else {
                continue;
            };
            let paper = open.remove(n);
            if !o.deputy {
                self.kept.decided.push(Thought {
                    turn: o.turn,
                    choice: Some(o.choice.clone()),
                    ..paper
                });
            }
        }
        self.seen = history.len();
        self.on = None;
    }

    /// Every frame of a game.
    pub(crate) fn tick(&mut self, game: &Game, now: Moment) {
        self.catch_up(game);
        let current = game.current_dilemma().filter(|_| now.reading);
        let Some(d) = current else {
            self.settle();
            return;
        };
        if self.on.as_ref() != Some(&d.id) {
            self.settle();
            self.on = Some(d.id.clone());
            self.looked = None;
        }
        self.look(game, now.selected);
        self.spell += now.dt;
        if now.touched {
            self.settle();
        }
    }

    /// Copy the paper on the desk, if anything on it may have changed.
    fn look(&mut self, game: &Game, selected: Option<usize>) {
        let Some(d) = game.current_dilemma() else {
            return;
        };
        let key = (game.state.turn, game.state.actions.len(), selected);
        if self.looked == Some(key) {
            return;
        }
        self.looked = Some(key);
        let open = &mut self.kept.open;
        let n = open.iter().position(|t| t.dilemma == d.id);
        let n = n.unwrap_or_else(|| {
            open.push(Thought {
                dilemma: d.id.clone(),
                ..Thought::default()
            });
            open.len() - 1
        });
        open[n].look(game, selected);
    }

    /// The countdown on the paper ran out, so events decided, not the player.
    pub(crate) fn lapse(&mut self, game: &Game) {
        let current = game.state.current.as_ref();
        self.kept.open.retain(|t| Some(&t.dilemma) != current);
        self.on = None;
        self.spell = 0.0;
        self.looked = None;
    }

    /// The decisions thought about longest, longest first, going by the time
    /// left once the paper was read. The earlier one goes first on a tie.
    pub(crate) fn hardest(&self) -> Vec<Thought> {
        let mut all: Vec<&Thought> = (self.kept.decided.iter())
            .filter(|t| t.seconds >= 1.0)
            .collect();
        all.sort_by(|a, b| {
            let by_time = b.beyond_reading().total_cmp(&a.beyond_reading());
            by_time.then(a.turn.cmp(&b.turn))
        });
        all.into_iter().take(ASKED).cloned().collect()
    }

    /// `--hardest`: invent the time spent on the paper autoplay is about to
    /// decide.
    pub(crate) fn invent(&mut self, game: &Game, seconds: f32) {
        self.catch_up(game);
        self.on = game.state.current.clone();
        self.looked = None;
        self.look(game, None);
        self.spell = 0.0;
        if let Some(t) = (self.kept.open.iter_mut()).find(|t| Some(&t.dilemma) == self.on.as_ref())
        {
            t.seconds = seconds;
        }
    }

    /// `--hardest`: make the decision that scores highest the hardest.
    /// Returns false when none scores.
    pub(crate) fn favour(&mut self, score: impl Fn(&Thought) -> usize) -> bool {
        let all = &mut self.kept.decided;
        let best = (0..all.len()).max_by_key(|&i| score(&all[i]));
        let Some(best) = best.filter(|&i| score(&all[i]) > 0) else {
            return false;
        };
        for t in all.iter_mut() {
            t.seconds = t.seconds.min(150.0);
        }
        all[best].seconds = all[best].words as f32 / READING + 160.0;
        true
    }
}

#[cfg(test)]
mod tests;
