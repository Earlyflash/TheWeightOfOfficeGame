//! Music and sound effects (#61).
//!
//! Every sound is synthesised here from a handful of notes when the game
//! starts, so there are no audio files to license or ship. With no audio
//! device (CI, a headless box) or in an automated run the game is simply
//! silent: nothing here can stop it running.
//!
//! The volumes come from the options screen: master × music or effects, and
//! "Mute all" silences everything.

use crate::Screen;
use crate::settings::Settings;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::f32::consts::TAU;
use std::num::NonZero;

/// Samples per second. Low, because every sound here is soft and simple.
const RATE: u32 = 22_050;
/// Seconds per beat of the theme (80 beats a minute).
const BEAT: f32 = 0.75;
/// Beats in one loop of the theme: four chords of four beats.
const LOOP_BEATS: usize = 16;

/// A one-off sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Any click in the interface.
    Click,
    /// A new paper lands on the desk.
    PageTurn,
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
    const ALL: [Effect; 6] = [
        Effect::Click,
        Effect::PageTurn,
        Effect::Stamp,
        Effect::Election,
        Effect::Resignation,
        Effect::GameOver,
    ];
}

/// Which version of the theme plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    Calm,
    Tense,
}

/// How loud one part plays, 0 to 1: master times its own level, or nothing
/// when muted.
pub(crate) fn gain(master: u8, part: u8, muted: bool) -> f32 {
    if muted {
        return 0.0;
    }
    (master.min(100) as f32 / 100.0) * (part.min(100) as f32 / 100.0)
}

/// The mood for this moment: tense when a meter is one bad call from its
/// fail line or the election is at most two papers away.
pub(crate) fn mood(game: Option<&sim::Game>) -> Mood {
    let Some(g) = game.filter(|g| !g.is_over()) else {
        return Mood::Calm;
    };
    let per_term = g.content.world.game.turns_per_term.max(1);
    let papers_left = per_term.saturating_sub(g.turn_in_term()) + 1;
    if papers_left <= 2 || !g.meters_in_danger().is_empty() {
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

/// The open audio device and what plays on it.
struct Out {
    sink: MixerDeviceSink,
    calm: Player,
    tense: Player,
    effects: Vec<(Effect, SamplesBuffer)>,
}

/// The game's sound. Silent when there is no device.
pub(crate) struct Audio {
    out: Option<Out>,
    mood: Mood,
    screen: Kind,
}

impl Audio {
    /// No sound at all (automated runs, or no device).
    pub(crate) fn silent() -> Self {
        Self {
            out: None,
            mood: Mood::Calm,
            screen: Kind::Title,
        }
    }

    /// Open the default device and start the theme, or stay silent.
    pub(crate) fn open() -> Self {
        let mut audio = Self::silent();
        let mut sink = match DeviceSinkBuilder::open_default_sink() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("no sound: {e}");
                return audio;
            }
        };
        sink.log_on_drop(false);
        let calm = Player::connect_new(sink.mixer());
        let tense = Player::connect_new(sink.mixer());
        // Both loops run together so a change of mood keeps the beat.
        calm.append(buffer(theme(Mood::Calm)).repeat_infinite());
        tense.append(buffer(theme(Mood::Tense)).repeat_infinite());
        calm.set_volume(0.0);
        tense.set_volume(0.0);
        let effects = Effect::ALL
            .iter()
            .map(|&e| (e, buffer(effect(e))))
            .collect();
        audio.out = Some(Out {
            sink,
            calm,
            tense,
            effects,
        });
        audio
    }

    /// Once a frame: follow the volumes, the mood and the screen.
    pub(crate) fn update(
        &mut self,
        settings: &Settings,
        screen: &Screen,
        game: Option<&sim::Game>,
        clicked: bool,
    ) {
        let cues = cues(self.screen, screen);
        self.screen = kind(screen);
        self.mood = mood(game);
        let Some(out) = &self.out else {
            return;
        };
        let music = gain(settings.master, settings.music, settings.muted) * 0.5;
        let (calm, tense) = match self.mood {
            Mood::Calm => (music, 0.0),
            Mood::Tense => (0.0, music),
        };
        out.calm.set_volume(calm);
        out.tense.set_volume(tense);
        let fx = gain(settings.master, settings.effects, settings.muted);
        if fx <= 0.0 {
            return;
        }
        let clicks = clicked.then_some(Effect::Click);
        for e in clicks.into_iter().chain(cues) {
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

/// Equal-tempered frequency of a MIDI note (69 = A4 = 440 Hz).
fn hz(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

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

/// One loop of the theme. Calm: a slow major progression with a gentle
/// arpeggio. Tense: the same shape in a minor key, with a low heartbeat on
/// every beat and a busier arpeggio.
fn theme(mood: Mood) -> Vec<f32> {
    let mut out = silence(LOOP_BEATS as f32 * BEAT);
    // Root chords (MIDI notes) and their arpeggio patterns.
    let chords: [[i32; 3]; 4] = match mood {
        Mood::Calm => [[60, 64, 67], [57, 60, 64], [53, 57, 60], [55, 59, 62]],
        Mood::Tense => [[57, 60, 64], [53, 57, 60], [50, 53, 57], [52, 56, 59]],
    };
    let beats_per_chord = LOOP_BEATS / chords.len();
    for (c, chord) in chords.iter().enumerate() {
        let at = (c * beats_per_chord) as f32 * BEAT;
        let len = beats_per_chord as f32 * BEAT;
        pad(&mut out, at, len, chord, 0.18);
        // The arpeggio, an octave up: one note a beat, or two when tense.
        let steps = match mood {
            Mood::Calm => beats_per_chord,
            Mood::Tense => beats_per_chord * 2,
        };
        let step = len / steps as f32;
        for k in 0..steps {
            let note = chord[k % 3] + 12;
            tone(&mut out, at + k as f32 * step, step * 1.8, hz(note), 0.14);
        }
        if mood == Mood::Tense {
            for b in 0..beats_per_chord {
                let t = at + b as f32 * BEAT;
                tone(&mut out, t, 0.25, hz(chord[0] - 24), 0.35);
                tone(&mut out, t + 0.22, 0.2, hz(chord[0] - 24), 0.22);
            }
        }
    }
    finish(out, 0.8)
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
        let calm = theme(Mood::Calm);
        let tense = theme(Mood::Tense);
        assert_eq!(calm.len(), tense.len(), "the loops keep the same beat");
        assert_ne!(calm, tense);
        assert!(calm.iter().chain(&tense).all(|s| s.abs() <= 1.0));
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
    fn no_game_is_calm_and_silent_audio_runs() {
        assert_eq!(mood(None), Mood::Calm);
        let mut a = Audio::silent();
        a.update(&Settings::default(), &Screen::Playing, None, true);
        assert_eq!(a.screen, Kind::Playing);
    }
}
