//! Player packs (#628) in the game: finding them in the `packs` folder beside
//! the saves, and which of them the next new game is played with. The rules
//! are the sim's (`sim::packs`); docs/PACKS.md is the writers' guide.

use crate::LeaderApp;
use crate::lang;
use sim::{Game, Pack};
use std::path::PathBuf;

/// The folder's name, inside the save folder.
const FOLDER: &str = "packs";

/// Where the player's packs go.
pub(crate) fn folder() -> Option<PathBuf> {
    crate::save::save_dir().map(|d| d.join(FOLDER))
}

/// The packs `game` is played with, in words: "the player pack "Last
/// Keepers"" or "3 player packs". `None` for a game without any.
pub(crate) fn played_with(game: &Game) -> Option<String> {
    match game.state.packs.as_slice() {
        [] => None,
        [one] => Some(lang::fill("packs.played_one", &[("name", &one.name)])),
        more => Some(lang::fill("packs.played_many", &[("n", &more.len())])),
    }
}

impl LeaderApp {
    /// Read the packs folder again, and the careers, which may need what is
    /// in it. Automated runs look only where `LEADER_SAVE_DIR` points them.
    pub(crate) fn look_for_packs(&mut self) {
        self.packs = match (&self.content, folder()) {
            (Some(c), Some(dir)) if self.saving_enabled() => sim::packs::find(&dir, c),
            _ => Default::default(),
        };
        let art = self.packs.packs.iter().flat_map(|p| p.art.clone());
        self.portraits.set_packs(art.collect());
        self.refresh_careers();
    }

    /// The packs the next new game is played with: those switched on.
    pub(crate) fn packs_in_use(&self) -> Vec<&Pack> {
        let on = |p: &&Pack| self.args.use_packs || self.settings.packs.contains(&p.info.id);
        self.packs.packs.iter().filter(on).collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sim::Content;
    use std::path::Path;
    use std::sync::Arc;

    fn content() -> Content {
        Content::load_dir(sim::find_content_dir().expect("content dir")).unwrap()
    }

    /// The pack in docs/example-pack.
    pub(crate) fn example(c: &Content) -> Pack {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/example-pack");
        sim::packs::load(&folder, c).expect("the example pack loads")
    }

    #[test]
    fn a_packs_picture_is_drawn_from_its_folder() {
        let pack = example(&content());
        let mut art = crate::assets::Art::new(None);
        let key = pack.art.keys().next().expect("a picture").clone();
        assert!(art.image(&key).is_none());
        art.set_packs(pack.art.clone());
        assert_eq!(art.image(&key).unwrap().size, [48, 32]);
    }

    #[test]
    fn a_game_with_packs_is_never_the_daily_challenge() {
        let c = content();
        let date = "2026-12-25";
        let mut profile = crate::profile::Profile::default();
        profile.daily.insert(date.into(), None);
        let start = &c.scenarios[crate::seeds::daily_start(&c)].id;
        let game = |c: &Content| {
            let c = c.with_scenario(start).unwrap();
            Game::new(Arc::new(c), crate::seeds::daily_seed(date))
        };
        let plain = game(&c);
        assert_eq!(played_with(&plain), None);
        assert_eq!(crate::seeds::daily_of(&profile, &plain), Some(date));
        let packed = game(&c.with_packs([&example(&c)]));
        assert!(played_with(&packed).unwrap().contains("Harbour Tales"));
        assert_eq!(crate::seeds::daily_of(&profile, &packed), None);
    }

    /// An app as it starts, with the example pack found and `on` or off.
    fn app(on: bool) -> LeaderApp {
        let args = crate::Args {
            screenshot: Some("unused.png".into()),
            ..Default::default()
        };
        let mut app = LeaderApp::load(args);
        let pack = example(app.content.as_ref().expect("content"));
        if on {
            app.settings.packs.insert(pack.info.id.clone());
        }
        app.packs.packs.push(pack);
        app
    }

    #[test]
    fn only_a_ticked_pack_joins_a_new_game_and_never_a_picked_seed() {
        let packs = |app: &LeaderApp| app.game.as_ref().unwrap().uses_packs();
        let mut off = app(false);
        off.new_game(None);
        assert!(!packs(&off));
        let mut on = app(true);
        on.new_game(None);
        assert!(packs(&on));
        on.title.pick = Some(crate::seeds::Pick {
            seed: 5,
            daily: None,
        });
        on.new_game(None);
        assert!(!packs(&on));
    }
}
