//! Player settings: video, audio and gameplay options, kept in a small
//! `settings.toml` next to the save (see `save::save_dir`) and applied at
//! launch. Command-line flags win over the file for that run.
//!
//! Automated runs (`--autoplay`, `--screenshot`, `--replay`) neither read
//! nor write the file unless `LEADER_SAVE_DIR` points them somewhere
//! harmless, so a player's settings never change a screenshot.

use crate::keys::Bindings;
use crate::lang;
use crate::screens::TitleBuilding;
use crate::style::{BodyFont, Colours, LineSpacing};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FILE: &str = "settings.toml";

/// Which wording of "Share how I play?" is in force. Raise it when what
/// happens to shared games changes, and everyone who said yes is asked
/// again. 1: totals across all players go on the game's website (#290).
pub(crate) const SHARE_TERMS: u32 = 1;

/// Window sizes offered for windowed mode, in points.
pub(crate) const RESOLUTIONS: [[u32; 2]; 5] = [
    [1280, 720],
    [1320, 820],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
];

/// UI zoom steps, in percent.
pub(crate) const UI_SCALES: [u32; 7] = [80, 90, 100, 110, 125, 150, 175];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WindowMode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

impl WindowMode {
    pub(crate) const ALL: [WindowMode; 3] = [
        WindowMode::Windowed,
        WindowMode::Borderless,
        WindowMode::Fullscreen,
    ];

    pub(crate) fn label(self) -> &'static str {
        lang::t(match self {
            WindowMode::Windowed => "options.window.windowed",
            WindowMode::Borderless => "options.window.borderless",
            WindowMode::Fullscreen => "options.window.fullscreen",
        })
    }
}

/// Everything the options screen can change. Missing keys in the file take
/// their defaults, so new settings never break an old file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub window: WindowMode,
    /// Windowed-mode size in points, `[width, height]`.
    pub resolution: [u32; 2],
    pub vsync: bool,
    /// UI zoom in percent (100 = normal).
    pub ui_scale: u32,
    /// Volumes, 0 to 100, read by `audio` (#61) and `voice` (#76).
    pub master: u8,
    pub music: u8,
    pub effects: u8,
    pub voice: u8,
    pub muted: bool,
    pub hidden_stats: bool,
    pub estimates: bool,
    pub chronicle: bool,
    pub classic: bool,
    /// Ministers brief the numbers (#240): meters show what you were told.
    pub briefed: bool,
    /// Countdowns on breaking-news dilemmas.
    pub timers: bool,
    /// The first-game guide has been finished or skipped.
    pub guide_seen: bool,
    /// The language's code (#79), read when the game starts.
    pub language: String,
    /// Accessibility (#63): the colour palette, and less animation.
    pub colours: Colours,
    pub reduced_motion: bool,
    /// Accessibility (#63): the font for running text, and its line spacing.
    pub font: BodyFont,
    pub line_spacing: LineSpacing,
    /// The subjects new games leave out, by id (#625). Never shared.
    pub skip_subjects: BTreeSet<String>,
    /// The player packs new games are played with, by id (#628). Never
    /// shared.
    pub packs: BTreeSet<String>,
    /// The parliament on the title screen (#199): one of them, or random.
    pub title_building: TitleBuilding,
    /// Accessibility (#63): the player's keys, as a `[keys]` table.
    pub keys: Bindings,
    /// Telemetry consent (#254): "Share how I play?" and "Send crash
    /// reports?". Missing means not answered yet, and the first-run card
    /// asks before anything is queued.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_play: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send_crashes: Option<bool>,
    /// The [`SHARE_TERMS`] that `share_play` was answered under; 0 in a file
    /// from before it was kept.
    pub share_terms: u32,
    /// A random install ID and secret, made on first run and reset on
    /// request. Never derived from the hardware.
    pub install_id: String,
    pub install_secret: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            window: WindowMode::Windowed,
            resolution: RESOLUTIONS[1],
            vsync: true,
            ui_scale: 100,
            master: 80,
            music: 50,
            effects: 80,
            voice: 100,
            muted: false,
            hidden_stats: true,
            estimates: false,
            chronicle: false,
            classic: false,
            briefed: false,
            timers: true,
            guide_seen: false,
            language: lang::DEFAULT.into(),
            colours: Colours::Standard,
            reduced_motion: false,
            font: BodyFont::Readable,
            line_spacing: LineSpacing::Normal,
            skip_subjects: BTreeSet::new(),
            packs: BTreeSet::new(),
            title_building: TitleBuilding::Random,
            keys: Bindings::default(),
            share_play: None,
            send_crashes: None,
            share_terms: 0,
            install_id: String::new(),
            install_secret: String::new(),
        }
    }
}

impl Settings {
    /// Parse a settings file, falling back to defaults for anything missing
    /// and clamping values into range.
    pub(crate) fn from_toml(text: &str) -> Result<Self, String> {
        let mut s: Settings = toml::from_str(text).map_err(|e| e.to_string())?;
        s.resolution = [s.resolution[0].max(800), s.resolution[1].max(600)];
        s.ui_scale = s
            .ui_scale
            .clamp(UI_SCALES[0], UI_SCALES[UI_SCALES.len() - 1]);
        for v in [&mut s.master, &mut s.music, &mut s.effects, &mut s.voice] {
            *v = (*v).min(100);
        }
        s.keys.settle();
        // A yes to earlier wording isn't a yes to this one: ask again. A no
        // stands, since nothing is shared either way.
        if s.share_play == Some(true) && s.share_terms < SHARE_TERMS {
            s.share_play = None;
        }
        Ok(s)
    }

    pub(crate) fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// The settings file in `dir`, or defaults if there is none or it can't
    /// be read (a broken file is reported and then overwritten on change).
    pub(crate) fn load_from(dir: &Path) -> Self {
        match std::fs::read_to_string(dir.join(FILE)) {
            Ok(text) => Settings::from_toml(&text).unwrap_or_else(|e| {
                eprintln!("{FILE}: {e}; using default settings");
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }

    pub(crate) fn save_to(&self, dir: &Path) {
        let result = std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::write(dir.join(FILE), self.to_toml()));
        if let Err(e) = result {
            eprintln!("could not save settings: {e}");
        }
    }

    /// The UI zoom as a factor.
    pub(crate) fn zoom(&self) -> f32 {
        self.ui_scale as f32 / 100.0
    }
}

/// Where settings live, or `None` for automated runs without
/// `LEADER_SAVE_DIR`.
pub(crate) fn settings_dir(automated: bool) -> Option<PathBuf> {
    if automated && std::env::var_os("LEADER_SAVE_DIR").is_none() {
        return None;
    }
    crate::save::save_dir()
}

/// Step `value` to the next or previous entry of `steps`, from wherever it
/// sits between them.
pub(crate) fn step<T: Copy + PartialOrd>(steps: &[T], value: T, up: bool) -> T {
    if up {
        steps
            .iter()
            .copied()
            .find(|s| *s > value)
            .unwrap_or(steps[steps.len() - 1])
    } else {
        steps
            .iter()
            .rev()
            .copied()
            .find(|s| *s < value)
            .unwrap_or(steps[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings with most values away from their defaults.
    fn varied() -> Settings {
        Settings {
            window: WindowMode::Borderless,
            resolution: [1600, 900],
            ui_scale: 125,
            music: 30,
            muted: true,
            estimates: true,
            timers: false,
            guide_seen: true,
            colours: Colours::HighContrast,
            reduced_motion: true,
            share_play: Some(true),
            send_crashes: Some(false),
            share_terms: SHARE_TERMS,
            install_id: "0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90".into(),
            font: BodyFont::Dyslexic,
            line_spacing: LineSpacing::Wide,
            skip_subjects: ["epidemics".to_string()].into(),
            packs: ["last_keepers".to_string()].into(),
            title_building: TitleBuilding::GlassForum,
            language: "fr".into(),
            keys: Bindings {
                defer: eframe::egui::Key::Q,
                ..Bindings::default()
            },
            ..Settings::default()
        }
    }

    #[test]
    fn round_trips_through_toml() {
        let s = varied();
        assert_eq!(Settings::from_toml(&s.to_toml()).unwrap(), s);
    }

    fn fixtures_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/saves")
    }

    /// Writes `settings.toml` into `$SAVE_FIXTURE_DIR` (#285). Run by
    /// `scripts/prepare-release.sh`; ignored otherwise.
    #[test]
    #[ignore = "writes release fixtures; run by scripts/prepare-release.sh"]
    fn write_release_fixtures() {
        let dir = std::env::var_os("SAVE_FIXTURE_DIR").expect("set SAVE_FIXTURE_DIR");
        let dir = Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(FILE), varied().to_toml()).unwrap();
    }

    /// A settings file from an earlier release must still parse with its
    /// values intact; a parse error would silently reset the player's
    /// settings to defaults.
    #[test]
    fn old_release_settings_still_load() {
        let mut checked = 0;
        for entry in std::fs::read_dir(fixtures_root()).expect("tests/fixtures/saves exists") {
            let path = entry.unwrap().path().join(FILE);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let s =
                Settings::from_toml(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(s.ui_scale, 125, "{}", path.display());
            assert_eq!(s.font, BodyFont::Dyslexic, "{}", path.display());
            assert_eq!(s.keys.defer, eframe::egui::Key::Q, "{}", path.display());
            checked += 1;
        }
        assert!(checked > 0, "no release settings fixtures");
    }

    #[test]
    fn missing_keys_take_defaults_and_values_are_clamped() {
        let s =
            Settings::from_toml("window = \"fullscreen\"\nui_scale = 900\nmaster = 250\n").unwrap();
        assert_eq!(s.window, WindowMode::Fullscreen);
        assert_eq!(s.ui_scale, 175);
        assert_eq!(s.master, 100);
        assert!(s.hidden_stats);
        assert_eq!(s.colours, Colours::Standard);
        assert!(!s.reduced_motion);
        assert_eq!(s.font, BodyFont::Readable);
        assert_eq!(s.line_spacing, LineSpacing::Normal);
        assert!(Settings::from_toml("window = \"sideways\"").is_err());
        let s = Settings::from_toml("colours = \"colourblind\"\nreduced_motion = true\n").unwrap();
        assert_eq!(s.colours, Colours::Colourblind);
        assert!(s.reduced_motion);
        let s = Settings::from_toml("font = \"dyslexic\"\nline_spacing = \"relaxed\"\n").unwrap();
        assert_eq!(s.font, BodyFont::Dyslexic);
        assert_eq!(s.line_spacing, LineSpacing::Relaxed);
        assert_eq!(s.keys, Bindings::default());
        assert!(s.skip_subjects.is_empty());
        assert_eq!(s.title_building, TitleBuilding::Random);
        let s = Settings::from_toml("title_building = \"river-hall\"\n").unwrap();
        assert_eq!(s.title_building, TitleBuilding::RiverHall);
        let s = Settings::from_toml("[keys]\nconfirm = \"F\"\n").unwrap();
        assert_eq!(s.keys.confirm, eframe::egui::Key::F);
        assert_eq!(s.keys.up, eframe::egui::Key::W);
        assert!(Settings::from_toml("[keys]\nup = \"Banana\"\n").is_err());
        // An older file has no consent answers: the card asks.
        assert_eq!(s.share_play, None);
        assert_eq!(s.send_crashes, None);
    }

    /// Players who said yes before totals went on the website (#290) are
    /// asked the play question once more; other answers stand.
    #[test]
    fn a_yes_to_older_wording_is_asked_again() {
        let s = Settings::from_toml("share_play = true\nsend_crashes = true\n").unwrap();
        assert_eq!((s.share_play, s.send_crashes), (None, Some(true)));
        let s = Settings::from_toml("share_play = false\nsend_crashes = false\n").unwrap();
        assert_eq!((s.share_play, s.send_crashes), (Some(false), Some(false)));
        let now = format!("share_play = true\nshare_terms = {SHARE_TERMS}\n");
        assert_eq!(Settings::from_toml(&now).unwrap().share_play, Some(true));
    }

    #[test]
    fn survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("leader-settings-{}", std::process::id()));
        let s = Settings {
            window: WindowMode::Fullscreen,
            ui_scale: 150,
            master: 40,
            ..Settings::default()
        };
        s.save_to(&dir);
        assert_eq!(Settings::load_from(&dir), s);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load_from(&dir), Settings::default());
    }

    #[test]
    fn steps_between_values() {
        assert_eq!(step(&UI_SCALES, 100, true), 110);
        assert_eq!(step(&UI_SCALES, 100, false), 90);
        assert_eq!(step(&UI_SCALES, 105, false), 100);
        assert_eq!(step(&UI_SCALES, 175, true), 175);
        assert_eq!(step(&UI_SCALES, 80, false), 80);
    }
}
