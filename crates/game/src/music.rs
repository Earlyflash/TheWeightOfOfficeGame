//! The music (#389): a small band that composes as it plays.
//!
//! Each kind of screen has its own piece, with its own key, tempo,
//! instruments and mood (see [`Track`] and [`style`]). A piece is not a
//! recording on a loop: it is a stream of short passages, each written on the
//! spot from the piece's chords and rhythms, with a rest between them. So the
//! same bars never come round again on a timer, and there is quiet to read in.
//!
//! [`Band`] is one endless sound source. The game tells it which track and
//! volume it wants through [`Control`]; the band fades between tracks itself,
//! so the fades stay smooth even when the screen isn't being redrawn.

use crate::audio::RATE;
use rodio::Source;
use sim::rng::Rng;
use std::f32::consts::TAU;
use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

/// Seconds to fade out before another track starts.
const FADE: f32 = 1.2;
/// Seconds of quiet before a new track's first note, which also leaves room
/// for the sound that marks the new screen.
const LEAD_IN: f32 = 1.5;

/// A piece of music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Track {
    /// The title: a warm, stately hymn for piano over strings.
    Title,
    /// Reading papers: a few slow piano notes and a lot of space.
    Desk,
    /// Trouble or an election close: low strings and a distant bell.
    Tense,
    /// The Courier: a light plucked waltz.
    Courier,
    /// Election night: brisk wooden bars over a walking bass.
    Election,
    /// The run is over: a lone, slow piano.
    Over,
    /// An election won, or every term served: a bright fanfare for horns.
    Win,
    /// A scandal on the desk: a prowling plucked bass and sly wooden bars.
    Scandal,
    /// Coalition talks: a plucked string and a piano, taking turns.
    Talks,
}

impl Track {
    pub(crate) const ALL: [Track; 9] = [
        Track::Title,
        Track::Desk,
        Track::Tense,
        Track::Courier,
        Track::Election,
        Track::Over,
        Track::Win,
        Track::Scandal,
        Track::Talks,
    ];
}

/// What the game asks of the band, readable from the audio thread.
pub(crate) struct Control {
    track: AtomicU8,
    volume: AtomicU32,
}

impl Control {
    /// Silent, on the title track.
    pub(crate) fn new() -> Self {
        Self {
            track: AtomicU8::new(Track::Title as u8),
            volume: AtomicU32::new(0f32.to_bits()),
        }
    }

    pub(crate) fn set(&self, track: Track, volume: f32) {
        self.track.store(track as u8, Ordering::Relaxed);
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
    }

    fn track(&self) -> Track {
        Track::ALL[self.track.load(Ordering::Relaxed) as usize]
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }
}

// --- The pieces ------------------------------------------------------------

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const HARMONIC_MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];

/// What makes a piece itself.
struct Style {
    /// The key note (MIDI, 60 = middle C) and its scale.
    root: i32,
    scale: [i32; 7],
    beats_per_minute: f32,
    beats_per_bar: usize,
    /// Shortest and longest rest after a passage, in seconds.
    rest: (f32, f32),
    /// Chords, one a bar, as steps of the scale (0 is the key chord). A
    /// passage plays two of these, then comes home to the key chord.
    progressions: &'static [[i32; 4]],
    /// Rhythms for one bar of tune: the beats its notes start on.
    rhythms: &'static [&'static [f32]],
    /// How likely a bar is to have any tune.
    busy: f64,
}

fn style(track: Track) -> Style {
    match track {
        Track::Title => Style {
            root: 53, // F
            scale: MAJOR,
            beats_per_minute: 66.0,
            beats_per_bar: 4,
            rest: (5.0, 9.0),
            progressions: &[[0, 4, 5, 3], [0, 2, 3, 4], [3, 0, 1, 4], [5, 3, 0, 4]],
            rhythms: &[&[0.0, 2.0], &[0.0, 1.5, 2.0], &[0.0, 2.0, 3.0], &[0.0]],
            busy: 0.9,
        },
        Track::Desk => Style {
            root: 51, // E flat
            scale: LYDIAN,
            beats_per_minute: 52.0,
            beats_per_bar: 4,
            rest: (14.0, 26.0),
            progressions: &[[0, 1, 0, 4], [5, 1, 0, 0], [0, 5, 2, 1], [2, 5, 1, 4]],
            rhythms: &[&[0.0], &[1.0, 2.5], &[0.0, 3.0], &[2.0]],
            busy: 0.65,
        },
        Track::Tense => Style {
            root: 40, // E
            scale: MINOR,
            beats_per_minute: 72.0,
            beats_per_bar: 4,
            rest: (7.0, 13.0),
            progressions: &[[0, 0, 5, 4], [0, 5, 3, 0], [0, 3, 0, 6], [5, 5, 3, 4]],
            rhythms: &[&[1.0], &[2.0, 2.5], &[3.0]],
            busy: 0.5,
        },
        Track::Courier => Style {
            root: 55, // G
            scale: MAJOR,
            beats_per_minute: 108.0,
            beats_per_bar: 3,
            rest: (9.0, 16.0),
            progressions: &[[0, 3, 4, 0], [0, 5, 1, 4], [3, 0, 1, 4], [5, 2, 3, 4]],
            rhythms: &[&[0.0, 1.0, 2.0], &[0.0, 2.0], &[0.0, 1.5, 2.0], &[0.0]],
            busy: 0.85,
        },
        Track::Election => Style {
            root: 48, // C
            scale: DORIAN,
            beats_per_minute: 116.0,
            beats_per_bar: 4,
            rest: (4.0, 8.0),
            progressions: &[[0, 3, 0, 6], [0, 2, 3, 4], [5, 3, 0, 6], [0, 6, 2, 3]],
            rhythms: &[&[0.0, 1.5, 3.0], &[0.0, 2.0, 2.5], &[1.0, 1.5, 3.0], &[0.0]],
            busy: 0.6,
        },
        Track::Over => Style {
            root: 47, // B
            scale: MINOR,
            beats_per_minute: 46.0,
            beats_per_bar: 3,
            rest: (10.0, 18.0),
            progressions: &[[0, 5, 2, 6], [0, 3, 5, 4], [5, 2, 3, 0]],
            rhythms: &[&[0.0, 2.0], &[0.0, 1.0], &[0.0]],
            busy: 0.8,
        },
        Track::Win => Style {
            root: 50, // D
            scale: MAJOR,
            beats_per_minute: 126.0,
            beats_per_bar: 4,
            rest: (4.0, 7.0),
            progressions: &[[0, 3, 4, 0], [0, 4, 5, 3], [3, 4, 0, 4], [0, 5, 3, 4]],
            // Dotted, like a fanfare.
            rhythms: &[
                &[0.0, 1.5, 2.0],
                &[0.0, 0.5, 1.0, 2.0],
                &[0.0, 2.0, 3.0, 3.5],
                &[0.0, 1.0, 2.0],
            ],
            busy: 0.95,
        },
        Track::Scandal => Style {
            root: 45, // A
            scale: HARMONIC_MINOR,
            beats_per_minute: 98.0,
            beats_per_bar: 4,
            rest: (7.0, 12.0),
            progressions: &[[0, 0, 3, 4], [0, 5, 3, 4], [0, 3, 0, 4], [5, 3, 4, 4]],
            // Mostly off the beat, as if creeping between the bass's steps.
            rhythms: &[&[0.5, 1.0, 2.5], &[1.5, 2.0, 3.5], &[0.5, 1.5], &[2.5, 3.0]],
            busy: 0.75,
        },
        Track::Talks => Style {
            root: 46, // B flat
            scale: DORIAN,
            beats_per_minute: 86.0,
            beats_per_bar: 4,
            rest: (7.0, 12.0),
            progressions: &[[0, 3, 0, 3], [0, 6, 3, 4], [2, 3, 0, 6], [5, 6, 0, 3]],
            rhythms: &[
                &[0.0, 0.5, 1.5],
                &[0.0, 1.0, 1.5, 2.5],
                &[0.5, 1.0, 2.0],
                &[0.0, 2.0],
            ],
            busy: 0.9,
        },
    }
}

/// An instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Voice {
    Piano,
    Strings,
    Pluck,
    Wood,
    Bass,
    Bell,
    Horn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    voice: Voice,
    /// Seconds from the start of the passage.
    start: f32,
    len: f32,
    freq: f32,
    amp: f32,
}

/// A few bars of music and the rest after them.
struct Passage {
    /// In order of `start`.
    notes: Vec<Note>,
    /// Seconds until the next passage.
    len: f32,
}

/// Equal-tempered frequency of a MIDI note (69 = A4 = 440 Hz).
pub(crate) fn hz(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

fn between(rng: &mut Rng, (low, high): (f32, f32)) -> f32 {
    low + (high - low) * rng.unit() as f32
}

fn pick<T: Copy>(rng: &mut Rng, from: &[T]) -> T {
    from[rng.below(from.len() as u64) as usize]
}

fn chance(rng: &mut Rng, p: f64) -> bool {
    rng.unit() < p
}

/// Write the next passage of a track.
fn compose(track: Track, rng: &mut Rng) -> Passage {
    let st = style(track);
    let beat = 60.0 / st.beats_per_minute;
    let bar_len = st.beats_per_bar as f32 * beat;
    let mut chords: Vec<i32> = Vec::new();
    for _ in 0..2 {
        chords.extend(pick(rng, st.progressions));
    }
    chords.push(0);
    let last = chords.len() - 1;
    let mut notes = Vec::new();
    // `at` and `len` in beats, `step` in steps of the scale above the root.
    let mut play = |rng: &mut Rng, voice, at: f32, len: f32, step: i32, amp: f32| {
        let note = st.root + 12 * step.div_euclid(7) + st.scale[step.rem_euclid(7) as usize];
        // Nobody plays exactly on the beat or equally hard.
        let late = between(rng, (0.0, 0.02));
        notes.push(Note {
            voice,
            start: at * beat + late,
            len: len * beat,
            freq: hz(note),
            amp: amp * between(rng, (0.8, 1.0)),
        });
    };

    // The backing.
    let per_bar = st.beats_per_bar as f32;
    let strings = chance(rng, 0.6);
    for (bar, &c) in chords.iter().enumerate() {
        let at = bar as f32 * per_bar;
        let end = bar == last;
        match track {
            Track::Title => {
                // The top note stays low enough to sit under the piano.
                let top = if c < 3 { c + 9 } else { c + 2 };
                for step in [c, c + 4, top] {
                    play(rng, Voice::Strings, at, per_bar + 1.0, step, 0.11);
                }
                play(rng, Voice::Bass, at, per_bar, c - 7, 0.2);
            }
            Track::Desk => {
                // Some passages are piano alone.
                if strings {
                    for step in [c, c + 4] {
                        play(rng, Voice::Strings, at, per_bar + 1.0, step, 0.07);
                    }
                }
                play(rng, Voice::Piano, at, per_bar + 2.0, c - 7, 0.16);
                if chance(rng, 0.6) {
                    play(rng, Voice::Piano, at + 0.5, per_bar, c + 4, 0.08);
                }
            }
            Track::Tense => {
                for step in [c, c + 4] {
                    play(rng, Voice::Strings, at, per_bar + 1.0, step, 0.14);
                }
                // High enough to carry on laptop speakers.
                play(rng, Voice::Strings, at, per_bar + 1.0, c + 9, 0.08);
                if bar % 2 == 0 || end {
                    play(rng, Voice::Bass, at, 3.0, c, 0.26);
                }
            }
            Track::Courier => {
                play(rng, Voice::Bass, at, 1.5, c - 7, 0.22);
                if !end {
                    for b in [1.0, 2.0] {
                        for step in [c + 2, c + 4] {
                            play(rng, Voice::Pluck, at + b, 1.0, step, 0.07);
                        }
                    }
                }
            }
            Track::Election => {
                play(rng, Voice::Bass, at, 1.5, c - 7, 0.24);
                if !end {
                    play(rng, Voice::Bass, at + 2.0, 1.5, c - 3, 0.18);
                    // A rolling figure that turns a different way each bar.
                    let shape = pick(rng, &[[0, 4, 2, 4], [0, 2, 4, 7], [4, 2, 0, 2]]);
                    for k in 0..8 {
                        if k == 0 || chance(rng, 0.8) {
                            let step = c + shape[k % 4];
                            let accent = if k % 4 == 0 { 0.13 } else { 0.08 };
                            play(rng, Voice::Wood, at + k as f32 / 2.0, 1.0, step, accent);
                        }
                    }
                }
            }
            Track::Over => {
                play(rng, Voice::Piano, at, per_bar + 1.0, c, 0.2);
                play(rng, Voice::Piano, at + 1.0, per_bar, c + 4, 0.09);
            }
            Track::Win => {
                play(rng, Voice::Bass, at, 1.5, c - 7, 0.24);
                for step in [c, c + 2, c + 4] {
                    play(rng, Voice::Strings, at, per_bar + 0.5, step, 0.05);
                }
                if !end {
                    play(rng, Voice::Bass, at + 2.0, 1.5, c - 3, 0.2);
                    // Marching piano chords between the bass notes.
                    for b in [1.0, 3.0] {
                        for step in [c + 4, c + 7] {
                            play(rng, Voice::Piano, at + b, 1.0, step, 0.07);
                        }
                    }
                }
            }
            Track::Scandal => {
                // The bass tiptoes: a step on each beat, now and then a slip.
                // High enough to carry on laptop speakers.
                let walk = pick(rng, &[[0, 2, 4, 2], [0, 4, 3, 2], [0, 1, 2, 4]]);
                for (k, w) in walk.iter().enumerate() {
                    if end && k > 0 {
                        break;
                    }
                    play(rng, Voice::Bass, at + k as f32, 0.9, c + w, 0.24);
                    if !end && chance(rng, 0.2) {
                        play(rng, Voice::Pluck, at + k as f32 + 0.5, 0.5, c + w + 7, 0.1);
                    }
                }
                // Something held in the dark, on some passages.
                if strings {
                    play(rng, Voice::Strings, at, per_bar + 1.0, c + 4, 0.08);
                }
            }
            Track::Talks => {
                play(rng, Voice::Bass, at, 2.5, c - 7, 0.19);
                for step in [c, c + 4] {
                    play(rng, Voice::Strings, at, per_bar + 1.0, step, 0.06);
                }
                if !end {
                    play(rng, Voice::Bass, at + 2.5, 1.5, c - 3, 0.16);
                }
            }
        }
    }

    // The tune: two rhythms answer each other, moving mostly by step and
    // landing on the chord at the start of each bar.
    let (voice, octave, ring, amp) = match track {
        Track::Title => (Voice::Piano, 7, 3.0, 0.24),
        Track::Desk => (Voice::Piano, 7, 4.0, 0.2),
        Track::Tense => (Voice::Bell, 14, 4.0, 0.08),
        Track::Courier => (Voice::Pluck, 7, 1.6, 0.24),
        Track::Election => (Voice::Wood, 14, 1.6, 0.2),
        Track::Over => (Voice::Piano, 7, 3.0, 0.24),
        Track::Win => (Voice::Horn, 7, 1.4, 0.15),
        Track::Scandal => (Voice::Wood, 14, 1.2, 0.22),
        Track::Talks => (Voice::Pluck, 7, 1.6, 0.24),
    };
    let ask = pick(rng, st.rhythms);
    let answer = pick(rng, st.rhythms);
    let mut step = octave + pick(rng, &[0, 2, 4]);
    for (bar, &c) in chords.iter().enumerate() {
        let at = bar as f32 * per_bar;
        if bar == last {
            play(rng, voice, at, ring + 2.0, octave, amp);
            break;
        }
        if !chance(rng, st.busy) {
            continue;
        }
        // In the talks the other side of the table answers, on the piano.
        let (voice, amp) = if track == Track::Talks && bar % 2 == 1 {
            (Voice::Piano, 0.18)
        } else {
            (voice, amp)
        };
        for (k, &b) in [ask, answer][bar % 2].iter().enumerate() {
            if k == 0 {
                // The note of this chord nearest to the last one played.
                step = (octave - 3..octave + 8)
                    .filter(|s| [0, 2, 4].contains(&(s - c).rem_euclid(7)))
                    .min_by_key(|s| (s - step).abs())
                    .unwrap_or(step);
            } else {
                step += pick(rng, &[-2, -1, -1, 1, 1, 2]);
                step = step.clamp(octave - 3, octave + 7);
            }
            play(rng, voice, at + b, ring, step, amp);
        }
    }

    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    Passage {
        notes,
        len: chords.len() as f32 * bar_len + between(rng, st.rest),
    }
}

// --- Playing ---------------------------------------------------------------

/// One sample of a note, `t` seconds in. Built from a few sines, with the
/// upper ones dying first, so nothing buzzes.
fn sound(n: &Note, t: f32) -> f32 {
    let wave = |ratio: f32| (t * n.freq * ratio * TAU).sin();
    let ease =
        |attack: f32, release: f32| (t / attack).min(1.0) * ((n.len - t) / release).clamp(0.0, 1.0);
    let fall = |rate: f32| (-rate * t).exp();
    n.amp
        * match n.voice {
            Voice::Piano => {
                let k = 0.8 + n.freq / 500.0;
                let tone = wave(1.0) + 0.3 * wave(2.0) * fall(k) + 0.1 * wave(3.0) * fall(3.0 * k);
                tone * fall(k) * ease(0.008, 0.3)
            }
            Voice::Strings => {
                // A second, softer player very slightly out of tune gives warmth
                // without a wobble.
                let tone = 0.85 * wave(1.0) + 0.15 * wave(1.003) + 0.12 * wave(2.0);
                tone * ease(1.0, 1.2)
            }
            Voice::Pluck => {
                let tone = wave(1.0) + 0.35 * wave(2.0) * fall(6.0) + 0.15 * wave(3.0) * fall(12.0);
                tone * fall(5.0) * ease(0.004, 0.05)
            }
            Voice::Wood => {
                let tone = wave(1.0) + 0.2 * wave(4.0) * fall(25.0);
                tone * fall(7.0) * ease(0.004, 0.05)
            }
            Voice::Bass => {
                let tone = wave(1.0) + 0.3 * wave(2.0) * fall(3.0);
                tone * fall(1.8) * ease(0.015, 0.15)
            }
            Voice::Bell => {
                let tone = wave(1.0) + 0.15 * wave(2.76) * fall(4.0);
                tone * fall(1.6) * ease(0.02, 0.3)
            }
            Voice::Horn => {
                // Brighter as it speaks, then mellow while it holds.
                let bright = 0.5 + 0.5 * fall(4.0);
                let tone = wave(1.0) + bright * (0.45 * wave(2.0) + 0.25 * wave(3.0));
                tone * (0.6 + 0.4 * fall(3.0)) * ease(0.04, 0.2)
            }
        }
}

/// The room the band plays in: a few damped echoes blurred together.
struct Room {
    /// Each echo's samples, position and the damped feedback.
    echoes: [(Vec<f32>, usize, f32); 4],
}

impl Room {
    fn new() -> Self {
        // Lengths with no common factor, so the echoes don't line up.
        Self {
            echoes: [1117, 1277, 1423, 1559].map(|n| (vec![0.0; n], 0, 0.0)),
        }
    }

    fn next(&mut self, dry: f32) -> f32 {
        let mut wet = 0.0;
        for (line, pos, damped) in &mut self.echoes {
            let echo = line[*pos];
            wet += echo;
            *damped += 0.35 * (echo - *damped);
            line[*pos] = dry + 0.8 * *damped;
            *pos = (*pos + 1) % line.len();
        }
        dry + 0.12 * wet
    }
}

/// The endless stream of music.
pub(crate) struct Band {
    control: Arc<Control>,
    rng: Rng,
    track: Track,
    passage: Passage,
    /// Samples into the passage; negative while leading in.
    clock: i64,
    /// The next note of the passage to start.
    next: usize,
    /// Notes sounding now, with their age in samples.
    live: Vec<(Note, u32)>,
    room: Room,
    /// 1 while playing, falling to 0 on the way to another track.
    fade: f32,
    volume: f32,
}

impl Band {
    pub(crate) fn new(control: Arc<Control>, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let track = control.track();
        Self {
            passage: compose(track, &mut rng),
            control,
            rng,
            track,
            clock: -samples(LEAD_IN),
            next: 0,
            live: Vec::new(),
            room: Room::new(),
            fade: 1.0,
            volume: 0.0,
        }
    }

    fn start(&mut self, track: Track) {
        self.track = track;
        self.passage = compose(track, &mut self.rng);
        self.clock = -samples(LEAD_IN);
        self.next = 0;
        self.live.clear();
        self.room = Room::new();
        self.fade = 1.0;
    }
}

fn samples(seconds: f32) -> i64 {
    (seconds * RATE as f32) as i64
}

impl Iterator for Band {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let wanted = self.control.volume();
        if wanted == 0.0 && self.volume < 0.001 {
            // Muted: hold the music where it is.
            self.volume = 0.0;
            return Some(0.0);
        }
        self.volume += (wanted - self.volume) * (8.0 / RATE as f32);

        let step = 1.0 / (FADE * RATE as f32);
        let track = self.control.track();
        if track == self.track {
            self.fade = (self.fade + step).min(1.0);
        } else {
            self.fade -= step;
            if self.fade <= 0.0 {
                self.start(track);
            }
        }

        if self.clock >= samples(self.passage.len) {
            self.passage = compose(self.track, &mut self.rng);
            self.clock = 0;
            self.next = 0;
        }
        while let Some(&n) = self.passage.notes.get(self.next)
            && samples(n.start) <= self.clock
        {
            self.live.push((n, 0));
            self.next += 1;
        }
        self.clock += 1;
        let mut dry = 0.0;
        self.live.retain_mut(|(n, age)| {
            let t = *age as f32 / RATE as f32;
            *age += 1;
            dry += sound(n, t);
            t < n.len
        });
        // `tanh` rounds off a rare pile-up of notes instead of clipping it.
        let out = self.room.next(dry).tanh();
        Some(out * self.fade * self.volume)
    }
}

impl Source for Band {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(RATE).expect("non-zero rate")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(track: Track, volume: f32) -> (Arc<Control>, Band) {
        let control = Arc::new(Control::new());
        control.set(track, volume);
        (control.clone(), Band::new(control, 5))
    }

    fn take(band: &mut Band, seconds: f32) -> Vec<f32> {
        band.take(samples(seconds) as usize).collect()
    }

    /// Loudness: the root mean square.
    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn every_track_has_its_own_key_and_tempo() {
        for (i, a) in Track::ALL.iter().enumerate() {
            assert_eq!(*a as usize, i, "ALL is in order, as Control relies on");
            for b in &Track::ALL[i + 1..] {
                let (x, y) = (style(*a), style(*b));
                assert_ne!(x.root % 12, y.root % 12, "{a:?} and {b:?} share a key");
                let gap = (x.beats_per_minute - y.beats_per_minute).abs();
                assert!(gap >= 5.0, "{a:?} and {b:?} share a tempo");
            }
        }
    }

    #[test]
    fn passages_never_repeat_and_leave_a_rest() {
        for track in Track::ALL {
            let mut rng = Rng::new(1);
            let mut seen: Vec<Vec<i32>> = Vec::new();
            for _ in 0..30 {
                let p = compose(track, &mut rng);
                let rest = style(track).rest.0;
                assert!(p.notes.iter().all(|n| n.start < p.len - rest));
                assert!(p.notes.is_sorted_by_key(|n| n.start));
                // The tune and chords alone, ignoring timing and touch.
                let pitches: Vec<i32> = p.notes.iter().map(|n| n.freq as i32).collect();
                assert!(!seen.contains(&pitches), "{track:?} repeats itself");
                seen.push(pitches);
            }
        }
    }

    #[test]
    fn tracks_are_audible_bounded_and_similarly_loud() {
        for track in Track::ALL {
            let v = take(&mut band(track, 1.0).1, 20.0);
            let peak = v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak <= 0.9, "{track:?} peaks at {peak}");
            let loud = rms(&v[RATE as usize * 2..]);
            assert!((0.05..0.12).contains(&loud), "{track:?} is at {loud}");
        }
    }

    #[test]
    fn a_change_of_track_fades_without_a_jump() {
        let (control, mut b) = band(Track::Election, 1.0);
        let before = take(&mut b, 5.0);
        control.set(Track::Desk, 1.0);
        let fading = take(&mut b, FADE + 0.1);
        assert_eq!(b.track, Track::Desk);
        let jump = |v: &[f32]| v.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        assert!(jump(&fading) <= jump(&before) * 1.2);
        assert!(rms(&take(&mut b, LEAD_IN - 0.2)) < 0.001, "a quiet gap");
        assert!(rms(&take(&mut b, 5.0)) > 0.01, "then the new track");
    }

    #[test]
    fn muting_goes_silent_and_holds_the_place() {
        let (control, mut b) = band(Track::Title, 1.0);
        take(&mut b, 4.0);
        control.set(Track::Title, 0.0);
        take(&mut b, 2.0);
        let clock = b.clock;
        assert!(take(&mut b, 1.0).iter().all(|s| *s == 0.0));
        assert_eq!(b.clock, clock);
    }

    /// Writes 75 seconds of each track to listen to, as
    /// `$MUSIC_OUT/<track>.wav`:
    /// `MUSIC_OUT=/tmp cargo test --release -p game music_samples -- --ignored`
    #[test]
    #[ignore = "writes files, for listening to"]
    fn music_samples() {
        let dir = std::env::var("MUSIC_OUT").expect("set MUSIC_OUT to a folder");
        for track in Track::ALL {
            let v = take(&mut band(track, 1.0).1, 75.0);
            println!("{track:?} loudness {}", rms(&v[..RATE as usize * 20]));
            let data = v.len() as u32 * 2;
            let mut wav = Vec::new();
            wav.extend(b"RIFF");
            wav.extend((36 + data).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            wav.extend(16u32.to_le_bytes());
            wav.extend(1u16.to_le_bytes()); // PCM
            wav.extend(1u16.to_le_bytes()); // mono
            wav.extend(RATE.to_le_bytes());
            wav.extend((RATE * 2).to_le_bytes());
            wav.extend(2u16.to_le_bytes());
            wav.extend(16u16.to_le_bytes());
            wav.extend(b"data");
            wav.extend(data.to_le_bytes());
            for s in v {
                wav.extend(((s * 32_767.0) as i16).to_le_bytes());
            }
            std::fs::write(format!("{dir}/{track:?}.wav"), wav).expect("write the sample");
        }
    }
}
