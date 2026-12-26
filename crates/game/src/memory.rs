//! Where screens keep small state between frames: the option picked, the
//! page open, when a show started. It all lives in egui's memory, which
//! lasts as long as the window is open, so it has to say whose it is:
//!
//! - [`game`]: belongs to the game being played. A new game starts without
//!   it, whatever the key ([`new_game`]). Most screen state is this.
//! - [`sitting`]: belongs to the player or the window, and outlives a game:
//!   settings, key bindings, fixed times for screenshots, measured layout.
//!
//! Screens reaching into egui's memory directly is how one game's state
//! kept turning up in the next (#475, #500, #503), so the test below fails
//! on any use of it outside this file.

use eframe::egui::{self, Id};
use std::any::Any;

/// What can be kept: egui's own rule for its memory.
pub(crate) trait Kept: 'static + Any + Clone + Send + Sync {}
impl<T: 'static + Any + Clone + Send + Sync> Kept for T {}

/// A view of egui's memory: this game's, or the sitting's.
pub(crate) struct Store<'a> {
    ctx: &'a egui::Context,
    /// Which game of the sitting this is, for state that belongs to it.
    game: Option<u64>,
}

fn game_key() -> Id {
    Id::unique("game_of_the_sitting")
}

/// State that belongs to the game being played.
pub(crate) fn game(ctx: &egui::Context) -> Store<'_> {
    let game = sitting(ctx).get(game_key()).unwrap_or(0);
    Store {
        ctx,
        game: Some(game),
    }
}

/// State that outlives a game: settings, screenshot times, measured layout.
pub(crate) fn sitting(ctx: &egui::Context) -> Store<'_> {
    Store { ctx, game: None }
}

/// Another game starts: nothing kept through [`game`] is seen again.
pub(crate) fn new_game(ctx: &egui::Context) {
    let next = game(ctx).game.unwrap_or(0) + 1;
    sitting(ctx).set(game_key(), next);
}

impl Store<'_> {
    /// `id` as this store files it: a different one in each game.
    pub(crate) fn id(&self, id: Id) -> Id {
        match self.game {
            Some(n) => id.with(("game", n)),
            None => id,
        }
    }

    pub(crate) fn get<T: Kept>(&self, id: Id) -> Option<T> {
        self.ctx.data(|m| m.get_temp(self.id(id)))
    }

    pub(crate) fn set<T: Kept>(&self, id: Id, value: T) {
        self.ctx.data_mut(|m| m.insert_temp(self.id(id), value));
    }

    /// What is kept under `id`, keeping `first` if there is nothing yet.
    pub(crate) fn get_or<T: Kept>(&self, id: Id, first: T) -> T {
        self.ctx
            .data_mut(|m| m.get_temp_mut_or(self.id(id), first).clone())
    }

    /// What is kept under `id`, which is then forgotten.
    pub(crate) fn take<T: Kept + Default>(&self, id: Id) -> Option<T> {
        self.ctx.data_mut(|m| m.remove_temp(self.id(id)))
    }

    /// `target`, eased in over `secs` from wherever `id` last was. The
    /// first call for an `id` is there at once.
    pub(crate) fn animate(&self, id: Id, target: f32, secs: f32) -> f32 {
        self.ctx.animate_value_with_time(self.id(id), target, secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style_lint::{sources, strip_comment, strip_strings};
    use std::path::Path;

    #[test]
    fn a_new_game_forgets_the_last_one_and_keeps_the_sitting() {
        let ctx = egui::Context::default();
        let id = Id::unique("x");
        game(&ctx).set(id, 1_u32);
        sitting(&ctx).set(id, 2_u32);
        assert_eq!(game(&ctx).get(id), Some(1_u32));
        new_game(&ctx);
        assert_eq!(game(&ctx).get::<u32>(id), None);
        assert_eq!(sitting(&ctx).get(id), Some(2_u32));
        assert_eq!(game(&ctx).get_or(id, 3_u32), 3);
        assert_eq!(game(&ctx).get_or(id, 4_u32), 3);
        assert_eq!(game(&ctx).take(id), Some(3_u32));
        assert_eq!(game(&ctx).get::<u32>(id), None);
    }

    /// Ways into egui's memory that don't say whose the state is.
    const DIRECT: &[&str] = &[
        ".data(",
        ".data_mut(",
        ".memory(",
        ".memory_mut(",
        ".animate_",
    ];

    fn direct(src: &str) -> Vec<usize> {
        let found = |l: &str| {
            let code = strip_strings(strip_comment(l));
            DIRECT.iter().any(|d| code.contains(d))
        };
        (1..)
            .zip(src.lines())
            .filter_map(|(n, l)| found(l).then_some(n))
            .collect()
    }

    #[test]
    fn screens_say_whose_state_they_keep() {
        let bad = "ui.data(|d| d.get_temp::<u32>(id));\nctx\n    .data_mut(|d| 1);\n\
                   ctx.animate_bool(id, true);\nctx.memory_mut(|m| 1);";
        assert_eq!(direct(bad), [1, 3, 4, 5]);
        let fine = "memory::game(ctx).get::<u32>(id); // not .data(\nlet s = \".data(\";";
        assert!(direct(fine).is_empty());

        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut problems = String::new();
        for rel in sources(&src) {
            if rel == Path::new("memory.rs") {
                continue;
            }
            let text = std::fs::read_to_string(src.join(&rel)).expect("read source");
            for n in direct(&text) {
                problems += &format!("  {}:{n}\n", rel.display());
            }
        }
        assert!(
            problems.is_empty(),
            "Keep state between frames with memory::game(ctx), which a new \
             game clears, or memory::sitting(ctx), which outlives it (see \
             crates/game/src/memory.rs):\n{problems}"
        );
    }
}
