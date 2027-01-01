//! Full-window screens. Each adds methods to `LeaderApp`.

mod cabinet_room;
mod careers;
mod compare;
mod credits;
mod game;
mod game_over;
mod guide;
mod hardest;
mod inherit;
mod leader;
mod office_scene;
mod options;
mod outside;
mod own_memoir;
mod packs;
mod pause;
mod privacy;
mod record;
mod scenery;
mod seeds;
mod title;
mod title_buildings;
mod title_scene;

pub(crate) use cabinet_room::CabinetRoom;
pub(crate) use careers::CareersState;
pub(crate) use credits::Credits;
pub(crate) use game_over::OverPage;
pub(crate) use guide::{Guide, GuideState};
pub(crate) use hardest::HardestShot;
pub(crate) use inherit::{InheritState, Past, name as old_country};
pub(crate) use leader::LeaderState;
pub(crate) use office_scene::Still;
pub(crate) use options::{OptionsState, Tab};
pub(crate) use own_memoir::{MemoirShot, sample as sample_memoir};
pub(crate) use packs::PacksState;
pub(crate) use pause::{Leave, Page, PauseState};
pub(crate) use privacy::{PrivacyState, paginate, take_escape};
pub(crate) use record::{RecordState, RecordTab};
pub(crate) use seeds::SeedsState;
pub(crate) use title_buildings::{Building, TitleBuilding};

/// Title-screen state: when the splash gave way to the menu (seconds of UI
/// time; `None` while the splash shows), which menu item has focus and the
/// starting scenario picked (an index into `Content::scenarios`) and
/// whether the "Choose your start" screen, the options window or the
/// "How to play" page or the credits are showing.
#[derive(Default)]
pub(crate) struct TitleState {
    pub(crate) menu_at: Option<f64>,
    pub(crate) focus: usize,
    pub(crate) scenario: usize,
    pub(crate) choosing: bool,
    pub(crate) leader: LeaderState,
    /// The way back to the country a finished career left (#573).
    pub(crate) inherit: InheritState,
    pub(crate) options: bool,
    pub(crate) how_to_play: bool,
    pub(crate) credits: bool,
    /// "Your record" (#80), while it is open.
    pub(crate) record: Option<RecordState>,
    /// "Play a seed" (#83), while it is open.
    pub(crate) seeds: Option<SeedsState>,
    /// The seed picked there, until a game starts on it.
    pub(crate) pick: Option<crate::seeds::Pick>,
    /// "Player packs" (#628), while it is open.
    pub(crate) packs: Option<PacksState>,
    /// The Careers card (#357), while it is open.
    pub(crate) careers: Option<CareersState>,
    /// The save slot given up for a new game, until that game starts.
    pub(crate) slot: Option<usize>,
}
