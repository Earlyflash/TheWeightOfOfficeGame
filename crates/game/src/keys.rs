//! Keyboard play on the game screen, so a whole run works without a mouse
//! (Steam Deck's keyboard emulation included).
//!
//! `1`–`9` pick an option, the arrow keys (or `W`/`S`) move between them,
//! `Enter` or `Space` decides or continues, `Z` sleeps on it, `C` puts
//! it to cabinet, `X` spends political capital, `B` picks whose account to
//! believe, `N` asks that minister to put it in writing, `F` opens the crisis folder, and `Esc` opens the pause menu (handled there).
//!
//! The letter keys are the player's to change (#63): `W`, `S`, `Space`, `Z`,
//! `C`, `X`, `B`, `F` and `N` are only defaults, kept in [`Bindings`] in the settings. The arrows,
//! `Enter`, the number keys and `Esc` always work, so no binding can lock a
//! player out of the menus. A gamepad presses these same keys (`pad.rs`).

use crate::lang;
use eframe::egui::{self, InputState, Key, Modifiers};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const NUMBERS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// Something a key does, wherever the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    Up,
    Down,
    Confirm,
    Defer,
    Vote,
    Capital,
    Believe,
    Crisis,
    Write,
}

impl Action {
    pub(crate) const ALL: [Action; 9] = [
        Action::Up,
        Action::Down,
        Action::Confirm,
        Action::Defer,
        Action::Vote,
        Action::Capital,
        Action::Believe,
        Action::Crisis,
        Action::Write,
    ];

    pub(crate) fn label(self) -> &'static str {
        lang::t(match self {
            Action::Up => "keys.action.up",
            Action::Down => "keys.action.down",
            Action::Confirm => "keys.action.confirm",
            Action::Defer => "keys.action.defer",
            Action::Vote => "keys.action.vote",
            Action::Capital => "keys.action.capital",
            Action::Believe => "keys.action.believe",
            Action::Crisis => "keys.action.crisis",
            Action::Write => "keys.action.write",
        })
    }

    /// The key that always does this, whatever the binding.
    fn fixed(self) -> Option<Key> {
        match self {
            Action::Up => Some(Key::ArrowUp),
            Action::Down => Some(Key::ArrowDown),
            Action::Confirm => Some(Key::Enter),
            Action::Defer
            | Action::Vote
            | Action::Capital
            | Action::Believe
            | Action::Crisis
            | Action::Write => None,
        }
    }
}

/// The player's keys for each [`Action`], saved with the settings by key
/// name (`up = "W"`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Bindings {
    #[serde(with = "key_name")]
    pub up: Key,
    #[serde(with = "key_name")]
    pub down: Key,
    #[serde(with = "key_name")]
    pub confirm: Key,
    #[serde(with = "key_name")]
    pub defer: Key,
    #[serde(with = "key_name")]
    pub vote: Key,
    #[serde(with = "key_name")]
    pub capital: Key,
    #[serde(with = "key_name")]
    pub believe: Key,
    #[serde(with = "key_name")]
    pub crisis: Key,
    #[serde(with = "key_name")]
    pub write: Key,
}

impl Default for Bindings {
    fn default() -> Self {
        Bindings {
            up: Key::W,
            down: Key::S,
            confirm: Key::Space,
            defer: Key::Z,
            vote: Key::C,
            capital: Key::X,
            believe: Key::B,
            crisis: Key::F,
            write: Key::N,
        }
    }
}

/// Keys that can't be bound, because they always do their own job.
pub(crate) fn reserved(key: Key) -> bool {
    NUMBERS.contains(&key)
        || matches!(
            key,
            Key::Escape | Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Backspace
        )
}

impl Bindings {
    pub(crate) fn get(&self, action: Action) -> Key {
        match action {
            Action::Up => self.up,
            Action::Down => self.down,
            Action::Confirm => self.confirm,
            Action::Defer => self.defer,
            Action::Vote => self.vote,
            Action::Capital => self.capital,
            Action::Believe => self.believe,
            Action::Crisis => self.crisis,
            Action::Write => self.write,
        }
    }

    fn slot(&mut self, action: Action) -> &mut Key {
        match action {
            Action::Up => &mut self.up,
            Action::Down => &mut self.down,
            Action::Confirm => &mut self.confirm,
            Action::Defer => &mut self.defer,
            Action::Vote => &mut self.vote,
            Action::Capital => &mut self.capital,
            Action::Believe => &mut self.believe,
            Action::Crisis => &mut self.crisis,
            Action::Write => &mut self.write,
        }
    }

    /// Bind `key` to `action`. A key already used by another action swaps
    /// over, so one key never does two things. Returns false (and changes
    /// nothing) for a reserved key.
    pub(crate) fn bind(&mut self, action: Action, key: Key) -> bool {
        if reserved(key) {
            return false;
        }
        let old = self.get(action);
        if let Some(other) = Action::ALL.into_iter().find(|&a| self.get(a) == key) {
            *self.slot(other) = old;
        }
        *self.slot(action) = key;
        true
    }

    /// Settings saved before an action existed give it its default key,
    /// which the player may have bound to something else since: move it to
    /// a free one, so one key never does two things.
    pub(crate) fn settle(&mut self) {
        let mut taken = vec![self.up, self.down, self.confirm, self.defer];
        for new in [
            &mut self.vote,
            &mut self.capital,
            &mut self.believe,
            &mut self.crisis,
            &mut self.write,
        ] {
            if taken.contains(new) {
                *new = [
                    Key::C,
                    Key::V,
                    Key::B,
                    Key::X,
                    Key::N,
                    Key::M,
                    Key::F,
                    Key::G,
                    Key::H,
                ]
                .into_iter()
                .find(|k| !taken.contains(k))
                .expect("nine keys can't all be taken by eight actions");
            }
            taken.push(*new);
        }
    }

    /// Whether `action`'s fixed or bound key went down this frame.
    pub(crate) fn pressed(&self, i: &InputState, action: Action) -> bool {
        action.fixed().is_some_and(|k| i.key_pressed(k)) || i.key_pressed(self.get(action))
    }

    /// Like [`Bindings::pressed`], but consumes the key so a focused button
    /// doesn't also fire. Both keys are consumed if both went down.
    fn consume(&self, i: &mut InputState, action: Action) -> bool {
        let fixed = action
            .fixed()
            .is_some_and(|k| i.consume_key(Modifiers::NONE, k));
        fixed | i.consume_key(Modifiers::NONE, self.get(action))
    }
}

/// The bindings in force, as set by [`set_bindings`].
pub(crate) fn bindings(ctx: &egui::Context) -> Bindings {
    crate::memory::sitting(ctx)
        .get(bindings_id())
        .unwrap_or_default()
}

/// Put `b` in force for every screen.
pub(crate) fn set_bindings(ctx: &egui::Context, b: Bindings) {
    crate::memory::sitting(ctx).set(bindings_id(), b);
}

fn bindings_id() -> egui::Id {
    egui::Id::unique("leader_key_bindings")
}

/// Keys are saved by their egui name ("W", "Space", "F5").
mod key_name {
    use super::*;

    pub fn serialize<S: Serializer>(key: &Key, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(key.name())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let name = String::deserialize(d)?;
        Key::from_name(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown key {name:?}"))) // lang-ok: printed
    }
}

/// The keys pressed this frame that the game screen acts on.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Keys {
    /// A number key: pick that option (1-based, as printed on its stub).
    pub number: Option<usize>,
    /// Up (-1) or down (+1) through the options.
    pub step: i32,
    /// Enter or the confirm key: decide, or continue past the paper.
    pub confirm: bool,
    /// The sleep-on-it key.
    pub defer: bool,
    /// The put-it-to-cabinet key.
    pub vote: bool,
    /// The spend-capital key.
    pub capital: bool,
    /// The believe-a-minister key.
    pub back: bool,
    /// The crisis-folder key.
    pub crisis: bool,
    /// The ask-for-it-in-writing key.
    pub write: bool,
}

impl Keys {
    /// Read (and consume, so a focused button doesn't also fire) this
    /// frame's keys.
    pub(crate) fn read(ctx: &egui::Context) -> Self {
        let b = bindings(ctx);
        ctx.input_mut(|i| {
            let number = NUMBERS
                .iter()
                .position(|&k| i.consume_key(Modifiers::NONE, k))
                .map(|n| n + 1);
            let up = b.consume(i, Action::Up);
            let down = b.consume(i, Action::Down);
            let confirm = b.consume(i, Action::Confirm);
            let defer = b.consume(i, Action::Defer);
            let vote = b.consume(i, Action::Vote);
            let capital = b.consume(i, Action::Capital);
            let back = b.consume(i, Action::Believe);
            let crisis = b.consume(i, Action::Crisis);
            let write = b.consume(i, Action::Write);
            Keys {
                number,
                step: i32::from(down) - i32::from(up),
                confirm,
                defer,
                vote,
                capital,
                back,
                crisis,
                write,
            }
        })
    }
}

/// The option selected after `keys`, given the options on offer (their
/// indices into the dilemma, in display order) and the current selection.
/// A number picks that slip; up/down move one slip and wrap around, starting
/// from the top (or bottom) when nothing is selected yet.
pub(crate) fn select(options: &[usize], selected: Option<usize>, keys: Keys) -> Option<usize> {
    if let Some(n) = keys.number {
        return options.get(n - 1).copied().or(selected);
    }
    if keys.step == 0 || options.is_empty() {
        return selected;
    }
    let len = options.len() as i32;
    let at = selected.and_then(|s| options.iter().position(|&o| o == s));
    let next = match at {
        Some(p) => (p as i32 + keys.step).rem_euclid(len),
        None if keys.step > 0 => 0,
        None => len - 1,
    };
    Some(options[next as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(n: usize) -> Keys {
        Keys {
            number: Some(n),
            ..Keys::default()
        }
    }

    fn step(s: i32) -> Keys {
        Keys {
            step: s,
            ..Keys::default()
        }
    }

    #[test]
    fn numbers_pick_slips_in_display_order() {
        // Option 1 is locked, so the slips are options 0, 2 and 3.
        let opts = [0, 2, 3];
        assert_eq!(select(&opts, None, num(2)), Some(2));
        assert_eq!(select(&opts, None, num(3)), Some(3));
        // No fourth slip: keep what was selected.
        assert_eq!(select(&opts, Some(0), num(4)), Some(0));
        assert_eq!(select(&opts, None, num(4)), None);
    }

    #[test]
    fn arrows_move_and_wrap() {
        let opts = [0, 2, 3];
        assert_eq!(select(&opts, None, step(1)), Some(0));
        assert_eq!(select(&opts, None, step(-1)), Some(3));
        assert_eq!(select(&opts, Some(0), step(1)), Some(2));
        assert_eq!(select(&opts, Some(3), step(1)), Some(0));
        assert_eq!(select(&opts, Some(0), step(-1)), Some(3));
        assert_eq!(select(&opts, Some(2), Keys::default()), Some(2));
        assert_eq!(select(&[], None, step(1)), None);
    }

    #[test]
    fn binding_a_used_key_swaps_it() {
        let mut b = Bindings::default();
        assert!(b.bind(Action::Defer, Key::Q));
        assert_eq!(b.defer, Key::Q);
        // S was "down", so down takes up's old key.
        assert!(b.bind(Action::Up, Key::S));
        assert_eq!((b.up, b.down), (Key::S, Key::W));
        // Rebinding to the same key changes nothing.
        assert!(b.bind(Action::Up, Key::S));
        assert_eq!((b.up, b.down), (Key::S, Key::W));
    }

    #[test]
    fn a_new_action_gives_way_to_the_players_own_keys() {
        let mut b = Bindings {
            defer: Key::C,
            up: Key::V,
            ..Bindings::default()
        };
        b.settle();
        assert_eq!((b.defer, b.up, b.vote), (Key::C, Key::V, Key::B));
        // ...which was to be the believe key, so that moves on too.
        assert_eq!((b.capital, b.believe), (Key::X, Key::N));
        // ...and so does the in-writing key, from N.
        assert_eq!(b.write, Key::M);
        // The vote's stand-in key is taken too, by the time capital looks.
        let mut b = Bindings {
            defer: Key::X,
            ..Bindings::default()
        };
        b.settle();
        assert_eq!((b.defer, b.vote, b.capital), (Key::X, Key::C, Key::V));
        let mut b = Bindings::default();
        b.settle();
        assert_eq!(b, Bindings::default());
    }

    #[test]
    fn reserved_keys_cannot_be_bound() {
        let mut b = Bindings::default();
        for k in [Key::Escape, Key::Enter, Key::ArrowUp, Key::Num3] {
            assert!(!b.bind(Action::Confirm, k));
        }
        assert_eq!(b, Bindings::default());
    }
}
