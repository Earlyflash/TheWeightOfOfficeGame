//! Music and sound effects (#61).
//!
//! Every sound is synthesised in code, the effects here and the music in
//! `music`; only the optional narration (`voice`, #76) plays files. With no audio
//! device (CI, a headless box) or in an automated run the game is simply
//! silent: nothing here can stop it running.
//!
//! The volumes come from the options screen: master × music or effects, and
//! "Mute all" silences everything.

use crate::Screen;
use crate::music::{Band, Control, Track, hz};
use crate::settings::Settings;
use crate::voice::Voice;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source};
use std::f32::consts::TAU;
use std::num::NonZero;
use std::path::Path;
use std::sync::Arc;

/// Samples per second. Low, because every sound here is soft and simple.
pub(crate) const RATE: u32 = 22_050;
/// How loud the music is at full volume, next to the effects.
const MUSIC_LEVEL: f32 = 0.9;
/// How much of the music is left while the voice is reading.
const UNDER_VOICE: f32 = 0.4;

/// A one-off sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Any click in the interface.
    Click,
    /// A new paper lands on the desk.
    PageTurn,
    /// A month turns on the calendar between turns.
    CalendarPage,
    /// A decision is made.
    Stamp,
    /// Election night begins.
    Election,
    /// A minister has gone and a new one is appointed.
    Resignation,
    /// The run is over.
    GameOver,
}

impl Effect {
    const ALL: [Effect; 7] = [
        Effect::Click,
        Effect::PageTurn,
        Effect::CalendarPage,
        Effect::Stamp,
        Effect::Election,
        Effect::Resignation,
        Effect::GameOver,
    ];
}

/// What is going on, which changes the music on some screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    Calm,
    /// A meter is one bad call from its fail line, or an election is close.
    Tense,
    /// The paper on the desk is a scandal.
    Scandal,
    /// A hung parliament is waiting for you to form a government.
    Talks,
    /// You won the election, or served every term.
    Won,
}

/// How loud one part plays, 0 to 1: master times its own level, or nothing
/// when muted.
pub(crate) fn gain(master: u8, part: u8, muted: bool) -> f32 {
    if muted {
        return 0.0;
    }
    (master.min(100) as f32 / 100.0) * (part.min(100) as f32 / 100.0)
}

/// The mood for this moment. A meter in danger outranks a scandal, because
/// that warning matters more; a scandal outranks an election coming up.
/// `verdict` is whether election night has shown its result: until then the
/// music must not give it away.
pub(crate) fn mood(game: Option<&sim::Game>, screen: Kind, verdict: bool) -> Mood {
    let Some(g) = game else {
        return Mood::Calm;
    };
    if screen == Kind::Election && !verdict {
        return Mood::Calm;
    }
    if g.forming_government().is_some() {
        return Mood::Talks;
    }
    let won = match screen {
        Kind::Election => g.state.elections.last().is_some_and(|e| e.won),
        Kind::Over => g.state.ending.as_ref().is_some_and(|e| e.is_win()),
        _ => false,
    };
    if won {
        return Mood::Won;
    }
    if g.is_over() {
        return Mood::Calm;
    }
    let per_term = g.content.world.game.turns_per_term.max(1);
    let papers_left = per_term.saturating_sub(g.turn_in_term()) + 1;
    let scandal = g
        .current_dilemma()
        .is_some_and(|d| d.tags.iter().any(|t| t == "scandal"));
    if !g.meters_in_danger().is_empty() {
        Mood::Tense
    } else if scandal {
        Mood::Scandal
    } else if papers_left <= 2 {
        Mood::Tense
    } else {
        Mood::Calm
    }
}

/// A rough kind of screen, to notice when it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Title,
    Playing,
    Report,
    Election,
    Calendar,
    Over,
    Error,
}

pub(crate) fn kind(screen: &Screen) -> Kind {
    match screen {
        Screen::Title => Kind::Title,
        Screen::Playing => Kind::Playing,
        Screen::Report(_) => Kind::Report,
        Screen::Election => Kind::Election,
        Screen::Calendar(_) => Kind::Calendar,
        Screen::Over => Kind::Over,
        Screen::Error(_) => Kind::Error,
    }
}

/// The music for a screen. The calendar between turns keeps the desk's, so a
/// quick visit doesn't cut it off.
pub(crate) fn track(screen: Kind, mood: Mood) -> Track {
    match (screen, mood) {
        (Kind::Title | Kind::Error, _) => Track::Title,
        (Kind::Playing | Kind::Calendar, Mood::Tense) => Track::Tense,
        (Kind::Playing | Kind::Calendar, Mood::Scandal) => Track::Scandal,
        (Kind::Playing | Kind::Calendar | Kind::Election, Mood::Talks) => Track::Talks,
        (Kind::Playing | Kind::Calendar, _) => Track::Desk,
        (Kind::Report, _) => Track::Courier,
        (Kind::Election | Kind::Over, Mood::Won) => Track::Win,
        (Kind::Election, _) => Track::Election,
        (Kind::Over, _) => Track::Over,
    }
}

/// The sounds that mark arriving on `next` from a screen of kind `prev`.
pub(crate) fn cues(prev: Kind, next: &Screen) -> Vec<Effect> {
    if kind(next) == prev {
        return Vec::new();
    }
    match next {
        Screen::Playing => vec![Effect::PageTurn],
        Screen::Report(r) => {
            let mut v = vec![Effect::Stamp];
            if !r.appointments.is_empty() {
                v.push(Effect::Resignation);
            }
            v
        }
        Screen::Election => vec![Effect::Election],
        Screen::Over => vec![Effect::GameOver],
        Screen::Title | Screen::Calendar(_) | Screen::Error(_) => Vec::new(),
    }
}

/// What else is happening this frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Now {
    /// Election night is showing its result.
    pub verdict: bool,
    /// The mouse was clicked.
    pub clicked: bool,
    /// A page of the calendar began to turn.
    pub page_turned: bool,
    /// The pause menu, or a file lying over the paper, holds the voice.
    pub paused: bool,
}

/// The open audio device and what plays on it.
struct Out {
    sink: MixerDeviceSink,
    music: Arc<Control>,
    effects: Vec<(Effect, SamplesBuffer)>,
    voice: Option<Voice>,
}

/// The game's sound. Silent when there is no device.
pub(crate) struct Audio {
    out: Option<Out>,
    screen: Kind,
}

impl Audio {
    /// No sound at all (automated runs, or no device).
    pub(crate) fn silent() -> Self {
        Self {
            out: None,
            screen: Kind::Title,
        }
    }

    /// Open the default device and start the music, or stay silent. Voice
    /// files are looked for beside the `content` folder.
    pub(crate) fn open(content: Option<&Path>) -> Self {
        let mut audio = Self::silent();
        let mut sink = match DeviceSinkBuilder::open_default_sink() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("no sound: {e}");
                return audio;
            }
        };
        sink.log_on_drop(false);
        let music = Arc::new(Control::new());
        // Seeded from the clock, so each sitting hears new passages.
        let band = Band::new(music.clone(), crate::seed_from_time());
        sink.mixer().add(band);
        let effects = Effect::ALL
            .iter()
            .map(|&e| (e, buffer(effect(e))))
            .collect();
        let voice = content.and_then(|c| Voice::open(sink.mixer(), c));
        audio.out = Some(Out {
            sink,
            music,
            effects,
            voice,
        });
        audio
    }

    /// Another game is on the desk.
    pub(crate) fn new_game(&mut self) {
        if let Some(v) = self.out.as_mut().and_then(|o| o.voice.as_mut()) {
            v.new_game();
        }
    }

    /// Once a frame: follow the volumes, the mood and the screen.
    pub(crate) fn update(
        &mut self,
        settings: &Settings,
        screen: &Screen,
        game: Option<&sim::Game>,
        now: Now,
    ) {
        let cues = cues(self.screen, screen);
        self.screen = kind(screen);
        let Some(out) = &mut self.out else {
            return;
        };
        let music = gain(settings.master, settings.music, settings.muted);
        let volume = gain(settings.master, settings.voice, settings.muted);
        let speaking = out
            .voice
            .as_mut()
            .is_some_and(|v| v.update(screen, game, volume, now.paused));
        let under = if speaking { UNDER_VOICE } else { 1.0 };
        let mood = mood(game, self.screen, now.verdict);
        let level = music * MUSIC_LEVEL * under;
        out.music.set(track(self.screen, mood), level);
        let fx = gain(settings.master, settings.effects, settings.muted);
        if fx <= 0.0 {
            return;
        }
        let clicks = now.clicked.then_some(Effect::Click);
        let page = now.page_turned.then_some(Effect::CalendarPage);
        for e in clicks.into_iter().chain(page).chain(cues) {
            if let Some((_, b)) = out.effects.iter().find(|(k, _)| *k == e) {
                out.sink.mixer().add(b.clone().amplify(fx));
            }
        }
    }
}

fn buffer(samples: Vec<f32>) -> SamplesBuffer {
    let rate = NonZero::new(RATE).expect("non-zero rate");
    SamplesBuffer::new(NonZero::<u16>::MIN, rate, samples)
}

// --- Synthesis -------------------------------------------------------------

fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize]
}

/// Add a note into `out` at `start` seconds: a soft triangle-and-sine tone
/// with a short attack and an exponential decay over `len` seconds.
fn tone(out: &mut [f32], start: f32, len: f32, freq: f32, amp: f32) {
    let first = (start * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    for i in 0..n {
        let Some(s) = out.get_mut(first + i) else {
            break;
        };
        let t = i as f32 / RATE as f32;
        let phase = (t * freq).fract();
        let tri = 4.0 * (phase - 0.5).abs() - 1.0;
        let sine = (t * freq * TAU).sin();
        let attack = (t / 0.01).min(1.0);
        let release = ((len - t) / 0.05).clamp(0.0, 1.0);
        let decay = (-3.0 * t / len).exp();
        *s += amp * (0.6 * sine + 0.4 * tri) * attack * release * decay;
    }
}

/// A steady pad: a few sines with a slow swell, held for `len` seconds.
fn pad(out: &mut [f32], start: f32, len: f32, notes: &[i32], amp: f32) {
    let first = (start * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    for i in 0..n {
        let Some(s) = out.get_mut(first + i) else {
            break;
        };
        let t = i as f32 / RATE as f32;
        let swell = (t / 0.4).min(1.0) * ((len - t) / 0.4).clamp(0.0, 1.0);
        let v: f32 = notes.iter().map(|&k| (t * hz(k) * TAU).sin()).sum();
        *s += amp * swell * v / notes.len() as f32;
    }
}

/// Deterministic white noise (a small linear congruential generator), so the
/// sounds are the same every run.
fn noise(n: usize, seed: u32) -> impl Iterator<Item = f32> {
    let mut x = seed;
    (0..n).map(move |_| {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    })
}

/// The samples of one effect.
fn effect(e: Effect) -> Vec<f32> {
    let out = match e {
        Effect::Click => {
            let mut v = silence(0.05);
            tone(&mut v, 0.0, 0.05, 1400.0, 0.5);
            v
        }
        Effect::PageTurn => {
            // A brush of filtered noise that swells and fades.
            let len = 0.3;
            let n = (len * RATE as f32) as usize;
            let mut low = 0.0;
            noise(n, 7)
                .enumerate()
                .map(|(i, x)| {
                    low += 0.25 * (x - low);
                    let t = i as f32 / n as f32;
                    low * (t * std::f32::consts::PI).sin().powi(2) * 0.9
                })
                .collect()
        }
        Effect::CalendarPage => {
            // A swish that brightens as the page lifts, then a light slap
            // as it goes over. Shorter than a page's turn, and softer than
            // the other sounds because several come in a row.
            let len = 0.26;
            let slap = 0.17;
            let n = (len * RATE as f32) as usize;
            let mut low = 0.0;
            let v = noise(n, 23)
                .enumerate()
                .map(|(i, x)| {
                    let t = i as f32 / RATE as f32;
                    let lift = (t / slap).min(1.0);
                    low += (0.15 + 0.45 * lift) * (x - low);
                    let swish = lift * lift * ((len - t) / (len - slap)).min(1.0);
                    let after = t - slap;
                    let hit = if after >= 0.0 {
                        (after / 0.002).min(1.0) * (-after * 70.0).exp()
                    } else {
                        0.0
                    };
                    low * (0.5 * swish + 0.8 * hit)
                })
                .collect();
            return finish(v, 0.6);
        }
        Effect::Stamp => {
            // A thud: a falling low tone with a click of noise on top.
            let len = 0.25;
            let n = (len * RATE as f32) as usize;
            let mut phase = 0.0f32;
            noise(n, 11)
                .enumerate()
                .map(|(i, x)| {
                    let t = i as f32 / RATE as f32;
                    phase += (55.0 + 90.0 * (-t * 30.0).exp()) / RATE as f32;
                    let body = (phase * TAU).sin() * (-t * 18.0).exp();
                    let hit = x * (-t * 120.0).exp() * 0.5;
                    body + hit
                })
                .collect()
        }
        Effect::Election => {
            // A rising fanfare and a held chord.
            let mut v = silence(1.6);
            for (k, note) in [60, 64, 67].iter().enumerate() {
                tone(&mut v, k as f32 * 0.14, 0.3, hz(*note), 0.5);
            }
            for note in [60, 64, 67, 72] {
                tone(&mut v, 0.42, 1.15, hz(note), 0.28);
            }
            v
        }
        Effect::Resignation => {
            // Two falling bell notes.
            let mut v = silence(1.3);
            tone(&mut v, 0.0, 0.7, hz(79), 0.4);
            tone(&mut v, 0.0, 0.7, hz(91), 0.1);
            tone(&mut v, 0.35, 0.95, hz(75), 0.4);
            tone(&mut v, 0.35, 0.95, hz(87), 0.1);
            v
        }
        Effect::GameOver => {
            // A slow fall through a minor chord to a low hold.
            let mut v = silence(2.6);
            for (k, note) in [64, 60, 57].iter().enumerate() {
                tone(&mut v, k as f32 * 0.4, 0.8, hz(*note), 0.45);
            }
            pad(&mut v, 1.2, 1.4, &[45, 52, 57, 60], 0.4);
            v
        }
    };
    finish(out, 0.9)
}

/// Scale a sound so its loudest sample sits at `peak`.
fn finish(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let max = v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 0.0 {
        let k = peak / max;
        v.iter_mut().for_each(|s| *s *= k);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::TurnReport;

    #[test]
    fn volume_is_master_times_part_and_mute_silences() {
        assert_eq!(gain(100, 100, false), 1.0);
        assert_eq!(gain(50, 50, false), 0.25);
        assert_eq!(gain(0, 100, false), 0.0);
        assert_eq!(gain(100, 100, true), 0.0);
        assert_eq!(gain(200, 100, false), 1.0, "levels clamp at 100");
    }

    #[test]
    fn every_sound_is_audible_bounded_and_the_same_each_time() {
        for e in Effect::ALL {
            let a = effect(e);
            assert!(!a.is_empty(), "{e:?} is empty");
            let peak = a.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.5 && peak <= 1.0, "{e:?} peaks at {peak}");
            assert!(a.iter().all(|s| s.is_finite()));
            assert_eq!(a, effect(e), "{e:?} is not deterministic");
        }
    }

    #[test]
    fn screens_cue_the_right_sounds() {
        assert_eq!(cues(Kind::Report, &Screen::Playing), [Effect::PageTurn]);
        assert!(cues(Kind::Playing, &Screen::Playing).is_empty());
        let plain = Screen::Report(Box::default());
        assert_eq!(cues(Kind::Playing, &plain), [Effect::Stamp]);
        let mut r = TurnReport::default();
        r.appointments.push(sim::game::Appointment {
            advisor: "treasury".into(),
            name: "A".into(),
            role: "B".into(),
            bio: String::new(),
            replaces: "C".into(),
        });
        let resigned = Screen::Report(Box::new(r));
        assert_eq!(
            cues(Kind::Playing, &resigned),
            [Effect::Stamp, Effect::Resignation]
        );
        assert_eq!(cues(Kind::Report, &Screen::Election), [Effect::Election]);
        assert_eq!(cues(Kind::Report, &Screen::Over), [Effect::GameOver]);
        assert!(cues(Kind::Playing, &Screen::Title).is_empty());
    }

    #[test]
    fn each_screen_and_mood_has_its_own_music() {
        let moments = [
            (Kind::Title, Mood::Calm),
            (Kind::Playing, Mood::Calm),
            (Kind::Playing, Mood::Tense),
            (Kind::Report, Mood::Calm),
            (Kind::Election, Mood::Calm),
            (Kind::Over, Mood::Calm),
            (Kind::Over, Mood::Won),
            (Kind::Playing, Mood::Scandal),
            (Kind::Playing, Mood::Talks),
        ];
        assert_eq!(moments.map(|(k, m)| track(k, m)), Track::ALL);
        for m in [Mood::Calm, Mood::Tense, Mood::Scandal, Mood::Talks] {
            assert_eq!(track(Kind::Calendar, m), track(Kind::Playing, m));
        }
        // The verdict's music carries on to the screen that follows it.
        assert_eq!(track(Kind::Election, Mood::Won), Track::Win);
        assert_eq!(track(Kind::Election, Mood::Talks), Track::Talks);
    }

    fn new_game() -> sim::Game {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let content = sim::Content::load_dir(root).expect("content loads");
        sim::Game::new(Arc::new(content), 3)
    }

    /// Put the first dilemma with (or without) the scandal tag on the desk.
    fn desk(g: &mut sim::Game, scandal: bool) {
        let d = g
            .content
            .dilemmas
            .iter()
            .find(|d| d.tags.iter().any(|t| t == "scandal") == scandal);
        g.state.current = Some(d.expect("one exists").id.clone());
    }

    #[test]
    fn a_scandal_changes_the_desk_unless_a_meter_is_in_danger() {
        let mut g = new_game();
        desk(&mut g, false);
        assert_eq!(mood(Some(&g), Kind::Playing, false), Mood::Calm);
        desk(&mut g, true);
        assert_eq!(mood(Some(&g), Kind::Playing, false), Mood::Scandal);
        let meter = g.content.meters().find(|m| m.fail_below.is_some());
        let meter = meter.expect("a meter that can fail").id.clone();
        g.state.values.insert(meter, 1);
        assert_eq!(mood(Some(&g), Kind::Playing, false), Mood::Tense);
    }

    #[test]
    fn election_night_keeps_its_result_until_the_verdict() {
        let mut g = new_game();
        let mut result = sim::game::ElectionResult {
            term: 1,
            share: 50.0,
            won: true,
            breakdown: Default::default(),
            count: Some(g.projected_election(0.0)),
            regions: Vec::new(),
            groups: Vec::new(),
            hung: false,
        };
        g.state.elections.push(result.clone());
        assert_eq!(mood(Some(&g), Kind::Election, false), Mood::Calm);
        assert_eq!(mood(Some(&g), Kind::Election, true), Mood::Won);
        assert_ne!(mood(Some(&g), Kind::Playing, false), Mood::Won);

        // A hung parliament: talks from the verdict until there's a deal.
        result.won = false;
        result.hung = true;
        g.state.elections.push(result);
        g.state.forming = true;
        assert_eq!(mood(Some(&g), Kind::Election, false), Mood::Calm);
        assert_eq!(mood(Some(&g), Kind::Election, true), Mood::Talks);
        assert_eq!(mood(Some(&g), Kind::Playing, false), Mood::Talks);
        g.state.forming = false;
        assert_ne!(mood(Some(&g), Kind::Playing, false), Mood::Talks);
    }

    #[test]
    fn only_serving_every_term_ends_on_the_win() {
        let mut g = new_game();
        g.state.ending = Some(sim::game::Ending::Retired { terms: 2 });
        assert_eq!(mood(Some(&g), Kind::Over, false), Mood::Won);
        let lost = sim::game::Ending::LostElection {
            term: 1,
            share: 30.0,
        };
        g.state.ending = Some(lost);
        assert_eq!(mood(Some(&g), Kind::Over, false), Mood::Calm);
    }

    #[test]
    fn no_game_is_calm_and_silent_audio_runs() {
        assert_eq!(mood(None, Kind::Playing, false), Mood::Calm);
        let mut a = Audio::silent();
        a.update(&Settings::default(), &Screen::Playing, None, Now::default());
        assert_eq!(a.screen, Kind::Playing);
    }
}
