//! Voiced narration (#76): a voice reads the paper on the desk and what
//! came of your decision.
//!
//! The clips are optional files made on your own machine by
//! `scripts/gen-voice.sh` (see `docs/VOICE.md`), in `audio/voice/` beside
//! `content/`: one folder per dilemma, each clip an `.ogg` with the words it
//! speaks in a `.txt` of the same name. A clip only plays when those words
//! are on the screen, so one made before the text was edited stays silent
//! instead of reading the old version. No files, no voice.

use crate::Screen;
use rodio::mixer::Mixer;
use rodio::{Decoder, Player};
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// Clips any dilemma may use, such as the words for a paper that returns.
const SHARED: &str = "_shared";

/// Which moment of the game is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    Briefing,
    Outcome,
}

/// One thing to read aloud, once: a turn's briefing or its outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Cue {
    turn: u32,
    moment: Moment,
    dilemma: String,
}

/// What the screen asks for, if anything.
fn cue(screen: &Screen, game: Option<&sim::Game>) -> Option<Cue> {
    let g = game?;
    let (moment, dilemma) = match screen {
        Screen::Playing => (Moment::Briefing, g.current_dilemma()?.id.clone()),
        Screen::Report(r) if !r.dilemma.is_empty() => (Moment::Outcome, r.dilemma.clone()),
        _ => return None,
    };
    Some(Cue {
        turn: g.state.turn,
        moment,
        dilemma,
    })
}

/// The paragraphs on the screen for the cue it gave.
fn words(screen: &Screen, game: Option<&sim::Game>) -> Vec<String> {
    match (screen, game) {
        (Screen::Report(r), _) => vec![r.outcome.clone()],
        (_, Some(g)) => g.briefing(),
        _ => Vec::new(),
    }
}

/// The clips for these paragraphs, in order. A paragraph without one is
/// skipped. An outcome can have a sentence added before or after it, so a
/// clip fits when its words are part of the paragraph; the longest wins.
fn clips(root: &Path, dilemma: &str, paragraphs: &[String]) -> Vec<PathBuf> {
    let mut recorded: Vec<(String, PathBuf)> = [dilemma, SHARED]
        .iter()
        .filter_map(|d| std::fs::read_dir(root.join(d)).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?.trim().to_string();
            (!text.is_empty()).then(|| (text, p.with_extension("ogg")))
        })
        .collect();
    recorded.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.1.cmp(&b.1)));
    paragraphs
        .iter()
        .filter_map(|said| recorded.iter().find(|(text, _)| said.contains(text)))
        .map(|(_, clip)| clip.clone())
        .collect()
}

fn decode(clip: &Path) -> Result<Decoder<Cursor<Vec<u8>>>, String> {
    let bytes = std::fs::read(clip).map_err(|e| e.to_string())?;
    Decoder::new_vorbis(Cursor::new(bytes)).map_err(|e| e.to_string())
}

/// The narrator.
pub(crate) struct Voice {
    root: PathBuf,
    mixer: Mixer,
    /// What is being read. Each cue gets a new player: dropping one silences
    /// it at once, while reusing one would wait for the sound card.
    player: Option<Player>,
    /// What was last read out, so it isn't read again while it stays up.
    said: Option<Cue>,
}

impl Voice {
    /// `None` when no voice files are installed beside `content`.
    pub(crate) fn open(mixer: &Mixer, content: &Path) -> Option<Self> {
        let root = content.parent()?.join("audio/voice");
        root.is_dir().then(|| Self {
            root,
            mixer: mixer.clone(),
            player: None,
            said: None,
        })
    }

    /// Another game is on the desk: its first paper is new, even if it is
    /// the same paper on the same turn.
    pub(crate) fn new_game(&mut self) {
        self.said = None;
    }

    /// Once a frame: read what has just appeared, stop when it goes away,
    /// and wait while the pause menu is open. Returns whether it is
    /// speaking. At no volume it stops, and starts the page again when the
    /// volume comes back.
    pub(crate) fn update(
        &mut self,
        screen: &Screen,
        game: Option<&sim::Game>,
        volume: f32,
        paused: bool,
    ) -> bool {
        let cue = cue(screen, game).filter(|_| volume > 0.0);
        if cue != self.said {
            self.player = None;
            // Nothing new starts behind the menu.
            self.said = if paused { None } else { cue };
            if let Some(c) = &self.said {
                let player = Player::connect_new(&self.mixer);
                for clip in clips(&self.root, &c.dilemma, &words(screen, game)) {
                    match decode(&clip) {
                        Ok(sound) => player.append(sound),
                        Err(e) => eprintln!("{}: {e}", clip.display()),
                    }
                }
                self.player = Some(player);
            }
        }
        let Some(player) = &self.player else {
            return false;
        };
        player.set_volume(volume);
        if paused {
            player.pause();
        } else {
            player.play();
        }
        !paused && !player.empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;
    use std::num::NonZero;
    use std::sync::Arc;

    /// A fifth of a second of a quiet tone, made with
    /// `soundfile.write(.., 22050, "VORBIS")` like the real clips.
    const CLIP: &[u8] = include_bytes!("../../../tests/fixtures/voice/tone.ogg");

    fn new_game() -> sim::Game {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let content = sim::Content::load_dir(root).expect("content loads");
        sim::Game::new(Arc::new(content), 3)
    }

    /// A folder standing in for the game's, with these clips in it.
    struct Install(PathBuf);

    impl Install {
        fn new(name: &str, clips: &[(&str, &str)]) -> Self {
            let dir = std::env::temp_dir().join(format!("leader-{name}-{}", std::process::id()));
            for (file, text) in clips {
                let path = dir.join("audio/voice").join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path.with_extension("txt"), text).unwrap();
                std::fs::write(path.with_extension("ogg"), CLIP).unwrap();
            }
            Self(dir)
        }

        fn root(&self) -> PathBuf {
            self.0.join("audio/voice")
        }

        fn voice(&self, mixer: &Mixer) -> Option<Voice> {
            Voice::open(mixer, &self.0.join("content"))
        }
    }

    impl Drop for Install {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn mixer() -> (Mixer, rodio::mixer::MixerSource) {
        rodio::mixer::mixer(NonZero::<u16>::MIN, NonZero::new(22_050).unwrap())
    }

    #[test]
    fn only_clips_whose_words_are_on_the_screen_play() {
        let files = [
            ("docks/briefing", "The docks are shut."),
            ("docks/memory-1", "You promised them."),
            ("docks/option-1", "They go back."),
            ("docks/option-2", "They go back. Nobody cheers."),
            ("_shared/returning", "It is back."),
        ];
        let dir = Install::new("voice-clips", &files);
        let at = |f: &str| dir.root().join(f).with_extension("ogg");
        let find = |said: &[&str]| {
            let said: Vec<String> = said.iter().map(|s| s.to_string()).collect();
            clips(&dir.root(), "docks", &said)
        };
        assert_eq!(
            find(&["The docks are shut.", "It is back.", "You promised them."]),
            [
                at("docks/briefing"),
                at("_shared/returning"),
                at("docks/memory-1")
            ]
        );
        // The papers can add a line to an outcome; the longest match wins.
        assert_eq!(
            find(&["Time ran out.\n\nThey go back. Nobody cheers. You spent capital."]),
            [at("docks/option-2")]
        );
        // Edited since it was recorded, or never recorded.
        assert!(find(&["The docks are open."]).is_empty());
        assert!(clips(&dir.root(), "floods", &["The docks are shut.".into()]).is_empty());
    }

    #[test]
    fn reads_a_paper_once_and_can_be_muted() {
        let mut g = new_game();
        let d = g.current_dilemma().expect("a paper").clone();
        let clip = format!("{}/briefing", d.id);
        let dir = Install::new("voice-mute", &[(&clip, &g.briefing()[0])]);
        let (mixer, mut out) = mixer();
        let mut voice = dir.voice(&mixer).expect("a voice");
        let loud = |out: &mut rodio::mixer::MixerSource| {
            out.take(8_000).fold(0.0f32, |m, s| m.max(s.abs())) > 0.01
        };

        assert!(!voice.update(&Screen::Playing, Some(&g), 0.0, false));
        assert!(!loud(&mut out), "muted");
        assert!(!voice.update(&Screen::Playing, Some(&g), 1.0, true));
        assert!(!loud(&mut out), "behind the pause menu");
        assert!(voice.update(&Screen::Playing, Some(&g), 1.0, false));
        assert!(loud(&mut out), "reads the paper");
        assert!(!voice.update(&Screen::Playing, Some(&g), 1.0, false));
        assert!(!loud(&mut out), "but only once");

        voice.new_game();
        assert!(voice.update(&Screen::Playing, Some(&g), 1.0, false));
        assert!(!voice.update(&Screen::Title, Some(&g), 1.0, false));
        g.state.turn += 1;
        assert!(voice.update(&Screen::Playing, Some(&g), 1.0, false));
    }

    #[test]
    fn the_report_reads_the_outcome() {
        let mut g = new_game();
        let d = g.current_dilemma().expect("a paper").clone();
        let pick = g.available_options()[0].0;
        let report = g.choose(pick).expect("an open option");
        let clip = format!("{}/option-{}", d.id, pick + 1);
        let dir = Install::new(
            "voice-outcome",
            &[(&clip, &g.name_ministers(d.options[pick].outcome.trim()))],
        );
        let (mixer, _out) = mixer();
        let mut voice = dir.voice(&mixer).expect("a voice");
        assert!(voice.update(&Screen::Report(Box::new(report)), Some(&g), 1.0, false));
    }

    #[test]
    fn no_files_means_no_voice() {
        let dir = Install::new("voice-none", &[]);
        assert!(dir.voice(&mixer().0).is_none());
        assert!(decode(Path::new("nowhere.ogg")).is_err());
    }

    #[test]
    fn clips_decode_to_their_full_length() {
        let sound = Decoder::new_vorbis(Cursor::new(CLIP.to_vec())).expect("an ogg clip");
        assert_eq!(sound.sample_rate().get(), 22_050);
        let n = sound.count();
        assert!((4_000..5_500).contains(&n), "{n} samples");
    }
}
