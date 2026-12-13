//! Prototype D, "The Cabinet Room" (`--cabinet-room`): a throwaway scene
//! to find out whether ministers arguing live, in speech bubbles on a
//! timer, is fun. One hard-coded dilemma (the Selm dock strike). The player
//! can back a minister, cut one off, ask for the numbers or call it.
//!
//! Pacing is scripted and seeded (`sim::rng::Rng`), so a seed plays the same
//! way every time. Nothing here touches `crates/sim` or the normal game: the
//! decision is shown, not applied. See `docs/PROTOTYPES.md` (D).

use crate::assets;
use crate::portraits::{NATIVE, Portraits};
use crate::style::palette;
use crate::style::{Type, TypeExt};
use crate::widgets::frame::{self, Kind, Pixel};
use eframe::egui::{self, Rect, RichText, pos2, vec2};
use sim::rng::Rng;

const TITLE: &str = "The Docks Fall Silent";
const BRIEF: &str = "Forty thousand dockworkers have walked out over automated cranes at the \
Port of Selm. Pharmacies are rationing imported insulin. Your cabinet is arguing it out.";

/// The decisions you can call. Nobody in the room argues for the
/// compromise: it is the Chief of Staff's, and the player's own way out.
pub(crate) const OPTIONS: [&str; 4] = [
    "Meet the union's demands",
    "Broker a phased compromise",
    "Send the army to run the port",
    "Let it run its course",
];

/// Seconds until the Chief of Staff starts pressing, insists, and the
/// meeting runs out (not deciding is deciding: the strike runs on).
const PRESS_AT: f32 = 40.0;
const INSIST_AT: f32 = 70.0;
const OUT_AT: f32 = 90.0;
/// What running out of time decides.
const DEFAULT_OPTION: usize = 3;
/// How long a minister stays quiet after being cut off.
const SILENCED: f32 = 8.0;
/// How long a numbers briefing holds the room.
const BRIEFING: f32 = 6.0;
/// The chance that a new line interrupts one still being spoken.
const INTERRUPT: f64 = 0.4;

/// A minister at the table: who they are, what they want, and their lines
/// as (plain, backed) pairs. A backed line is said with more conviction.
struct Voice {
    id: &'static str,
    name: &'static str,
    role: &'static str,
    wants: usize,
    lines: &'static [(&'static str, &'static str)],
}

const VOICES: [Voice; 3] = [
    Voice {
        id: "labour",
        name: "Petra Halloran",
        role: "Labour",
        wants: 0,
        lines: &[
            (
                "Forty thousand families, Prime Minister. They want a future, not the moon.",
                "Forty thousand families. I've sat in their kitchens. Give me the word and they're back by Friday.",
            ),
            (
                "Those cranes put twelve thousand dockers on the dole by 2030.",
                "The operators' own papers say twelve thousand jobs go. I have the papers. They don't deny it.",
            ),
            (
                "Send soldiers onto a picket line and we'll be at a funeral by Christmas.",
                "Troops on the docks means someone dies. I'm saying it here so nobody can say they weren't told.",
            ),
            (
                "The union will take a deal. It won't take an ultimatum.",
                "I can land this. I need you to say, in public, that no docker gets sacked.",
            ),
        ],
    },
    Voice {
        id: "interior",
        name: "Tomas Brand",
        role: "Interior",
        wants: 2,
        lines: &[
            (
                "Pharmacies are rationing insulin. That's not a dispute any more, it's an emergency.",
                "Insulin is running out. If someone dies for want of it, that's on this table, not the union's.",
            ),
            (
                "The army could run Selm within forty-eight hours. I've asked.",
                "The general can have soldiers on the cranes by Thursday. Say the word.",
            ),
            (
                "Give in now and every picket line in Calder learns the price of this government.",
                "Cave now and we'll be back in this room every winter. Every union is watching.",
            ),
            (
                "When the medicine stops, the ports are the state's business.",
                "Keeping the country supplied is the first duty of the state. Not the second. The first.",
            ),
        ],
    },
    Voice {
        id: "finance",
        name: "Ines Moravec",
        role: "Finance",
        wants: 3,
        lines: &[
            (
                "Every option on this table costs money except one: wait.",
                "Strikes end when the strike funds do. Theirs run dry in six weeks. I've checked.",
            ),
            (
                "Pay the dockers and the nurses are at my door by spring with the same invoice.",
                "Meet this and every union in the country sends me the same bill. I can't pay them all.",
            ),
            (
                "The treasury can't guarantee wages for cranes sitting in crates.",
                "We'd be paying people not to use machines we already bought. Read that headline aloud.",
            ),
            (
                "Durmark's new terminal wins either way if Selm can't modernise.",
                "Selm without cranes loses to Durmark in five years, whatever we decide today.",
            ),
        ],
    },
];

const CHIEF: &str = "chief_of_staff";
const CHIEF_NAME: &str = "Aldo Fenn";
/// What "what are the numbers?" gets, in turn.
const NUMBERS: [&str; 3] = [
    "The numbers: forty thousand out. Selm moves six in ten of our imports. Insulin stocks, about three weeks.",
    "Each week of strike costs about 0.4% of output. The union's fund lasts six to eight weeks.",
    "Polling: 52% back the dockers today. It drops every week the pharmacies stay empty.",
];
const PRESS_LINE: &str = "The press are camped outside. They want a line by six.";
const INSIST_LINE: &str = "Prime Minister, we have to call it. Now.";

/// Who is speaking: a minister (index into `VOICES`) or the Chief of Staff.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Who {
    Minister(usize),
    Chief,
}

/// One line said in the room.
#[derive(Clone, Debug)]
pub(crate) struct Said {
    pub who: Who,
    pub text: String,
    pub strong: bool,
    /// Cut off mid-sentence, by another minister or by you.
    pub cut: bool,
    pub from: f32,
    pub until: f32,
}

/// What the player can do.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Action {
    Back(usize),
    CutOff(usize),
    Numbers,
    Call(usize),
}

#[derive(Default, Clone, Debug)]
struct Mood {
    next: usize,
    backed: bool,
    silent_until: f32,
    heard: u32,
    snubbed: u32,
}

/// The scene, as a pure state machine: `advance` moves the clock on and
/// `act` applies the player's input. No egui, so it can be tested.
pub(crate) struct Scene {
    seed: u64,
    rng: Rng,
    pub clock: f32,
    next_at: f32,
    moods: [Mood; 3],
    pub said: Vec<Said>,
    numbers: usize,
    pressed: u8,
    last: Option<usize>,
    /// The option called and when.
    pub decision: Option<(usize, f32)>,
}

impl Scene {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            seed,
            rng: Rng::new(seed),
            clock: 0.0,
            next_at: 1.0,
            moods: Default::default(),
            said: Vec::new(),
            numbers: 0,
            pressed: 0,
            last: None,
            decision: None,
        }
    }

    /// Lines on screen now, at most one per speaker (the latest).
    pub(crate) fn live(&self) -> Vec<&Said> {
        let mut out: Vec<&Said> = Vec::new();
        if self.decision.is_some() {
            return out;
        }
        for s in self.said.iter().rev() {
            if s.from <= self.clock && self.clock < s.until && !out.iter().any(|o| o.who == s.who) {
                out.push(s);
            }
        }
        out
    }

    fn briefing(&self) -> bool {
        self.live()
            .iter()
            .any(|s| s.who == Who::Chief && !s.cut && s.until - s.from >= BRIEFING)
    }

    fn speaking(&self, i: usize) -> Option<usize> {
        self.said.iter().rposition(|s| {
            s.who == Who::Minister(i) && s.from <= self.clock && self.clock < s.until
        })
    }

    fn say(&mut self, who: Who, text: &str, strong: bool, secs: f32) {
        self.said.push(Said {
            who,
            text: text.to_string(),
            strong,
            cut: false,
            from: self.clock,
            until: self.clock + secs,
        });
    }

    pub(crate) fn advance(&mut self, dt: f32) {
        if self.decision.is_some() {
            return;
        }
        self.clock += dt;
        if self.clock >= OUT_AT {
            self.decision = Some((DEFAULT_OPTION, OUT_AT));
            return;
        }
        let press = [(PRESS_AT, PRESS_LINE), (INSIST_AT, INSIST_LINE)];
        if let Some(&(_, line)) = press.get(self.pressed as usize)
            && self.clock >= press[self.pressed as usize].0
        {
            self.pressed += 1;
            self.say(Who::Chief, line, self.pressed == 2, 4.0);
        }
        if self.briefing() || self.clock < self.next_at {
            return;
        }
        self.speak();
    }

    /// The next minister has their say, maybe over someone else.
    fn speak(&mut self) {
        let free: Vec<usize> = (0..VOICES.len())
            .filter(|&i| self.moods[i].silent_until <= self.clock)
            .collect();
        if free.is_empty() {
            self.next_at = self.clock + 1.0;
            return;
        }
        // A backed minister speaks next; otherwise anyone but the last.
        let who = match free.iter().find(|&&i| self.moods[i].backed) {
            Some(&i) => i,
            None => {
                let pool: Vec<usize> = free
                    .iter()
                    .copied()
                    .filter(|&i| Some(i) != self.last || free.len() == 1)
                    .collect();
                pool[self.rng.below(pool.len() as u64) as usize]
            }
        };
        // Talking over someone still mid-sentence cuts them short.
        let over = self.said.iter().rposition(|s| {
            s.who != Who::Minister(who)
                && s.who != Who::Chief
                && s.from <= self.clock
                && self.clock < s.until
        });
        if let Some(k) = over
            && self.rng.unit() < INTERRUPT
        {
            self.cut(k);
        }
        let m = &mut self.moods[who];
        let voice = &VOICES[who];
        let (plain, backed) = voice.lines[m.next % voice.lines.len()];
        let strong = std::mem::take(&mut m.backed);
        m.next += 1;
        let text = if strong { backed } else { plain };
        let secs = 3.0 + text.chars().count() as f32 / 28.0;
        self.say(Who::Minister(who), text, strong, secs);
        self.last = Some(who);
        self.next_at = self.clock + 1.2 + self.rng.unit() as f32 * 1.6;
    }

    /// Stops line `k` mid-sentence; it lingers briefly so you see it cut.
    fn cut(&mut self, k: usize) {
        let s = &mut self.said[k];
        let spoken = ((self.clock - s.from) / (s.until - s.from)).clamp(0.3, 0.8);
        s.text = truncate(&s.text, spoken);
        s.cut = true;
        s.until = self.clock + 1.0;
    }

    pub(crate) fn act(&mut self, action: Action) {
        if self.decision.is_some() {
            return;
        }
        match action {
            Action::Back(i) => {
                let m = &mut self.moods[i];
                m.backed = true;
                m.heard += 1;
                m.silent_until = 0.0;
                self.next_at = self.next_at.min(self.clock + 0.3);
            }
            Action::CutOff(i) => {
                if let Some(k) = self.speaking(i) {
                    self.cut(k);
                }
                let m = &mut self.moods[i];
                m.silent_until = self.clock + SILENCED;
                m.snubbed += 1;
                m.backed = false;
            }
            Action::Numbers => {
                for k in 0..self.said.len() {
                    let s = &self.said[k];
                    if s.from <= self.clock && self.clock < s.until {
                        self.cut(k);
                    }
                }
                let line = NUMBERS[self.numbers % NUMBERS.len()];
                self.numbers += 1;
                self.say(Who::Chief, line, false, BRIEFING);
                self.next_at = self.clock + BRIEFING + 0.5;
            }
            Action::Call(o) => self.decision = Some((o.min(OPTIONS.len() - 1), self.clock)),
        }
    }

    /// How each minister takes the decision, one line each.
    pub(crate) fn reactions(&self) -> Vec<(usize, bool, String)> {
        let Some((o, _)) = self.decision else {
            return Vec::new();
        };
        VOICES
            .iter()
            .zip(&self.moods)
            .enumerate()
            .map(|(i, (v, m))| {
                let won = v.wants == o;
                let first = v.name.split(' ').next().unwrap_or(v.name);
                let text = match (won, m.snubbed > 0, m.heard > 0) {
                    (true, true, _) => format!("{first} got what they wanted, and still hasn't forgiven being cut off."),
                    (true, false, _) => format!("{first} nods. They'll sell this outside."),
                    (false, true, _) => format!("{first} lost, after being cut off in front of colleagues. Expect a leak."),
                    (false, false, true) => format!("{first} lost, but felt heard. They'll hold the line."),
                    (false, false, false) => format!("{first} lost, and nobody asked them twice. They say nothing, which is worse."),
                };
                (i, won, text)
            })
            .collect()
    }
}

/// The first `share` of `text`, ended on a word with a dash.
fn truncate(text: &str, share: f32) -> String {
    let n = text.chars().count();
    let keep = ((n as f32 * share) as usize).max(1);
    let head: String = text.chars().take(keep).collect();
    let head = match head.rfind(' ') {
        Some(at) if at > 0 => &head[..at],
        _ => &head,
    };
    format!("{}—", head.trim_end_matches([',', '.', ':', ';']))
}

/// The screen: the scene plus whether the option list is open.
pub(crate) struct CabinetRoom {
    pub scene: Scene,
    calling: bool,
    /// Screenshot runs: the clock doesn't move on its own.
    still: bool,
    /// Screen y of the table's bottom edge last frame, where the wall's
    /// wainscot rail runs behind it (#184).
    rail: Option<f32>,
}

impl CabinetRoom {
    /// A new scene for `seed`, fast-forwarded by `skip` seconds (for
    /// screenshots of a given moment).
    pub(crate) fn new(seed: u64, skip: f32, still: bool) -> Self {
        let mut scene = Scene::new(seed);
        let steps = (skip.max(0.0) * 10.0).round() as u32;
        for _ in 0..steps {
            scene.advance(0.1);
        }
        Self {
            scene,
            calling: false,
            still,
            rail: None,
        }
    }

    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, portraits: &mut Portraits) -> bool {
        if !self.still {
            let dt = ui.ctx().input(|i| i.stable_dt).min(0.1);
            self.scene.advance(dt);
            ui.ctx().request_repaint();
        }
        let mut quit = false;
        egui::CentralPanel::default().show(ui, |ui| {
            // The office's panelled wall behind the whole meeting, its
            // wainscot rail along the table's lower edge (#184).
            let panel = ui.clip_rect();
            let rail = self.rail.unwrap_or(panel.center().y);
            super::scenery::panelled_wall(ui.painter(), panel, rail);
            header(ui, &self.scene);
            ui.add_space(6.0);
            let table = room(ui, &self.scene, portraits);
            if self.rail != Some(table) {
                self.rail = Some(table);
                ui.ctx().request_repaint();
            }
            ui.add_space(8.0);
            match self.scene.decision {
                None => self.controls(ui),
                Some(_) => quit = self.summary(ui),
            }
        });
        quit
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        // One column of buttons under each seat.
        let full = ui.available_width();
        let origin = ui.cursor().min;
        let seat_w = full / (VOICES.len() + 1) as f32;
        let column = |i: usize| {
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    pos2(origin.x + seat_w * i as f32, origin.y),
                    vec2(seat_w, 34.0),
                ))
                .layout(
                    egui::Layout::left_to_right(egui::Align::Center)
                        .with_main_align(egui::Align::Center)
                        .with_main_justify(false),
                )
        };
        for (i, v) in VOICES.iter().enumerate() {
            ui.scope_builder(column(i), |ui| {
                let first = v.name.split(' ').next().unwrap_or(v.name);
                if ui
                    .add(crate::style::button(format!("Back {first}")))
                    .on_hover_text("Their next line lands harder, and they speak next.")
                    .clicked()
                {
                    self.scene.act(Action::Back(i));
                }
                let talking = self.scene.speaking(i).is_some();
                if ui
                    .add_enabled(talking, crate::style::button("Cut off"))
                    .on_hover_text("Silences them for a while. They'll remember.")
                    .clicked()
                {
                    self.scene.act(Action::CutOff(i));
                }
            });
        }
        ui.scope_builder(column(VOICES.len()), |ui| {
            if ui
                .add(crate::style::button("What are the numbers?"))
                .on_hover_text("Fenn briefs the room. Everyone stops talking.")
                .clicked()
            {
                self.scene.act(Action::Numbers);
            }
        });
        ui.allocate_rect(
            Rect::from_min_size(origin, vec2(full, 34.0)),
            egui::Sense::hover(),
        );
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            if !self.calling {
                let b = egui::Button::new(RichText::new("Call it").ty(Type::Label).strong());
                if ui.add(b).clicked() {
                    self.calling = true;
                }
                return;
            }
            ui.label(RichText::new("The room goes quiet. Your decision:").italics());
            ui.horizontal_wrapped(|ui| {
                for (o, label) in OPTIONS.iter().enumerate() {
                    if ui.add(crate::style::button(*label)).clicked() {
                        self.scene.act(Action::Call(o));
                    }
                }
                if ui.add(crate::style::button("Not yet")).clicked() {
                    self.calling = false;
                }
            });
        });
    }

    fn summary(&mut self, ui: &mut egui::Ui) -> bool {
        let Some((o, at)) = self.scene.decision else {
            return false;
        };
        let mut quit = false;
        ui.vertical_centered(|ui| {
            let how = if at >= OUT_AT {
                "The meeting ran out of time. Not deciding was a decision:".to_string()
            } else {
                format!("You called it after {}:", clock(at))
            };
            ui.label(RichText::new(how).ty(Type::Body));
            ui.label(
                RichText::new(OPTIONS[o])
                    .ty(Type::Heading)
                    .strong()
                    .color(palette().gold),
            );
            ui.add_space(6.0);
            for (_, won, text) in self.scene.reactions() {
                ui.label(RichText::new(text).color(if won {
                    palette().good
                } else {
                    palette().bad
                }));
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("Prototype: this decision isn't applied to any game.")
                    .color(palette().muted)
                    .italics(),
            );
            ui.horizontal(|ui| {
                if ui
                    .add(crate::style::button("Play the scene again"))
                    .clicked()
                {
                    *self = Self::new(self.scene.seed.wrapping_add(1), 0.0, self.still);
                }
                if ui.add(crate::style::button("Quit")).clicked() {
                    quit = true;
                }
            });
        });
        quit
    }
}

fn clock(t: f32) -> String {
    let s = t.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn header(ui: &mut egui::Ui, scene: &Scene) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(TITLE).ty(Type::Heading).strong());
        ui.label(RichText::new("The Cabinet Room · prototype").color(palette().muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(clock(scene.clock)).ty(Type::Label));
            let left = (1.0 - scene.clock / OUT_AT).clamp(0.0, 1.0);
            ui.add(
                egui::ProgressBar::new(left)
                    .desired_width(240.0)
                    .fill(if left < 0.25 {
                        palette().bad
                    } else {
                        palette().gold
                    })
                    .text(RichText::new("Time before the cameras").ty(Type::Small)),
            );
        });
    });
    ui.label(RichText::new(BRIEF).italics());
}

/// The wall, four seats (three ministers and the Chief of Staff at the end)
/// and a bubble over everyone speaking.
/// Draws the seats, faces, bubbles and table. Returns the screen y of the
/// table's bottom edge.
fn room(ui: &mut egui::Ui, scene: &Scene, portraits: &mut Portraits) -> f32 {
    let ppp = ui.ctx().pixels_per_point();
    let full = ui.available_width();
    let origin = ui.cursor().min;
    let seats = VOICES.len() + 1;
    let seat_w = full / seats as f32;
    let seat_x = |i: usize| origin.x + seat_w * (i as f32 + 0.5);
    let bubbles_h = 230.0;
    let scale = assets::whole_scale(NATIVE as f32, 192.0_f32.min(seat_w - 16.0), ppp);
    let head = NATIVE as f32 * scale / ppp;
    let heads_top = origin.y + bubbles_h + 18.0;
    let table_top = heads_top + head * 0.8;
    let bottom = table_top + 46.0;
    let p = ui.painter().clone();
    let live = scene.live();
    let names: Vec<(&str, &str, &str)> = VOICES
        .iter()
        .map(|v| (v.id, v.name, v.role))
        .chain([(CHIEF, CHIEF_NAME, "Chief of Staff")])
        .collect();
    for (i, (id, name, _)) in names.iter().enumerate() {
        let who = if i < VOICES.len() {
            Who::Minister(i)
        } else {
            Who::Chief
        };
        let x = seat_x(i);
        let face = Rect::from_min_size(
            assets::snap(pos2(x - head / 2.0, heads_top), ppp),
            vec2(head, head),
        );
        let chair = Rect::from_min_max(
            pos2(face.left() - head * 0.12, face.top() - head * 0.14),
            pos2(face.right() + head * 0.12, table_top),
        );
        p.rect_filled(chair, 3.0, palette().leather);
        let line = live.iter().find(|s| s.who == who);
        let tint = if line.is_some() || live.is_empty() {
            crate::style::TINT_NONE
        } else {
            crate::style::TINT_DIM
        };
        portraits.paint(ui, face, id, name, tint);
        if let Some(s) = line {
            bubble(
                &p,
                s,
                name,
                x,
                seat_w - 14.0,
                origin.y + 4.0,
                heads_top - 4.0,
            );
        }
    }
    let table = Rect::from_min_max(
        pos2(origin.x + 4.0, table_top),
        pos2(origin.x + full - 4.0, bottom - 4.0),
    );
    p.rect_filled(table, 0.0, palette().wood_dark);
    p.rect_filled(
        Rect::from_min_max(table.min, pos2(table.max.x, table.min.y + 8.0)),
        0.0,
        palette().wood,
    );
    // Names go on top of the table.
    for (i, (_, name, role)) in names.iter().enumerate() {
        p.text(
            pos2(seat_x(i), table_top + 26.0),
            egui::Align2::CENTER_CENTER,
            format!("{name} · {role}"),
            Type::Caption.font(),
            palette().parchment,
        );
    }
    ui.allocate_rect(
        Rect::from_min_max(origin, pos2(origin.x + full, bottom)),
        egui::Sense::hover(),
    );
    table.max.y
}

/// A speech bubble `w` wide, centred on `x`, hanging down to `bottom` with
/// a tail to the speaker. Backed lines are bigger; cut ones are greyed.
fn bubble(p: &egui::Painter, s: &Said, name: &str, x: f32, w: f32, top: f32, bottom: f32) {
    let size = if s.strong { Type::Lead } else { Type::Body };
    let ink = if s.cut {
        palette().muted
    } else {
        palette().text
    };
    let pad = 10.0;
    let head = p.layout_no_wrap(name.to_string(), Type::Label.font(), palette().accent);
    let body = p.layout(s.text.clone(), size.font(), ink, w - 2.0 * pad);
    let h = (head.size().y + body.size().y + 2.0 * pad + 4.0).min(bottom - top - 12.0);
    let rect = Rect::from_min_size(pos2(x - w / 2.0, bottom - 12.0 - h), vec2(w, h));
    let edge = if s.cut {
        palette().muted
    } else {
        palette().outline
    };
    let bubble = Pixel::new(Kind::Bubble).outline(edge);
    bubble.paint(p, rect);
    if s.strong {
        // A backed line gets a second, gold ring inside its outline.
        p.rect_stroke(
            rect.shrink(frame::EDGE * 2.0),
            0.0,
            egui::Stroke::new(frame::EDGE, palette().accent),
            egui::StrokeKind::Inside,
        );
    }
    frame::tail(
        p,
        pos2(x, rect.bottom()),
        pos2(x, bottom),
        10.0,
        bubble.fill,
        edge,
    );
    p.galley(rect.min + vec2(pad, pad), head.clone(), palette().accent);
    let at = rect.min + vec2(pad, pad + head.size().y + 4.0);
    p.with_clip_rect(rect.shrink(2.0)).galley(at, body, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, actions: &[(f32, Action)], until: f32) -> Scene {
        let mut s = Scene::new(seed);
        let mut todo = actions.to_vec();
        while s.clock < until && s.decision.is_none() {
            s.advance(0.1);
            while let Some(&(at, a)) = todo.first()
                && s.clock >= at
            {
                s.act(a);
                todo.remove(0);
            }
        }
        s
    }

    fn transcript(s: &Scene) -> Vec<String> {
        s.said
            .iter()
            .map(|l| format!("{:?} {}", l.who, l.text))
            .collect()
    }

    #[test]
    fn a_seed_plays_the_same_every_time() {
        let acts = [(5.0, Action::Back(1)), (12.0, Action::Numbers)];
        let a = run(3, &acts, 30.0);
        let b = run(3, &acts, 30.0);
        assert_eq!(transcript(&a), transcript(&b));
        assert!(
            a.said.len() > 5,
            "the room should argue: {:?}",
            transcript(&a)
        );
        assert_ne!(transcript(&a), transcript(&run(4, &acts, 30.0)));
    }

    #[test]
    fn the_meeting_runs_out_into_the_default() {
        let s = run(1, &[], 200.0);
        assert_eq!(s.decision, Some((DEFAULT_OPTION, OUT_AT)));
        assert!(s.said.iter().any(|l| l.text == INSIST_LINE));
    }

    #[test]
    fn a_backed_minister_speaks_next_and_harder() {
        let s = run(7, &[(4.0, Action::Back(2))], 6.0);
        let after = s.said.iter().find(|l| l.from >= 4.0 && l.who != Who::Chief);
        let l = after.expect("someone spoke after the backing");
        assert_eq!(l.who, Who::Minister(2));
        assert!(l.strong);
    }

    #[test]
    fn cutting_someone_off_silences_them() {
        let mut s = Scene::new(5);
        while s.speaking(0).is_none() {
            s.advance(0.1);
        }
        s.act(Action::CutOff(0));
        let at = s.clock;
        assert!(s.said.iter().any(|l| l.who == Who::Minister(0) && l.cut));
        let before = s.said.len();
        while s.clock < at + SILENCED - 0.2 {
            s.advance(0.1);
        }
        assert!(
            !s.said[before..].iter().any(|l| l.who == Who::Minister(0)),
            "a cut-off minister stays quiet for a while"
        );
        s.act(Action::Call(1));
        let r = s.reactions();
        assert!(r[0].2.contains("cut off"), "{}", r[0].2);
    }

    #[test]
    fn asking_for_the_numbers_holds_the_room() {
        let s = run(2, &[(6.0, Action::Numbers)], 11.0);
        let ministers_during = s
            .said
            .iter()
            .filter(|l| l.from > 6.05 && l.from < 6.0 + BRIEFING && l.who != Who::Chief)
            .count();
        assert_eq!(ministers_during, 0);
        assert!(s.said.iter().any(|l| l.text == NUMBERS[0]));
    }

    #[test]
    fn truncation_ends_on_a_word() {
        assert_eq!(truncate("one two three four", 0.6), "one two—");
    }
}
