//! Gamepad play (#63): a controller, the Steam Deck's own included, drives
//! the game by pressing the keys the keyboard player would press.
//!
//! Each frame [`Pad::feed`] turns new button presses and stick pushes into
//! egui key events, so every screen that works from the keyboard works
//! from a pad with no code of its own:
//!
//! | Pad | Key | Does |
//! |---|---|---|
//! | D-pad or left stick | arrows | move between options and menu items |
//! | A (south) | Enter | decide, choose, continue |
//! | B (east) or Start | Esc | back, or the pause menu |
//! | X (west) | the sleep-on-it key | sleep on it |
//! | Y (north) | the put-it-to-cabinet key | put it to cabinet |
//! | Right bumper | the spend-capital key | spend political capital |
//! | Left bumper | the believe-a-minister key | pick whose account to believe |
//! | Left trigger | the in-writing key | ask that minister to put it in writing |
//! | Select (View) | the crisis-folder key | open the crisis folder |
//!
//! While the pad is the last thing used, the on-screen prompts name pad
//! buttons instead of keys ([`prompt`]).

use crate::keys::{self, Bindings};
use crate::lang;
use eframe::egui::{self, Key, Modifiers};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::time::Duration;

/// How far a stick must lean to count as a press, and how far back it must
/// come before it can press again.
const PUSH: f32 = 0.6;
const RELEASE: f32 = 0.3;

/// The key a pad button stands for, if any.
pub(crate) fn key_for(button: Button, bindings: &Bindings) -> Option<Key> {
    Some(match button {
        Button::DPadUp => Key::ArrowUp,
        Button::DPadDown => Key::ArrowDown,
        Button::DPadLeft => Key::ArrowLeft,
        Button::DPadRight => Key::ArrowRight,
        Button::South => Key::Enter,
        Button::East | Button::Start => Key::Escape,
        Button::West => bindings.defer,
        Button::North => bindings.vote,
        // gilrs calls the bumper above the trigger "RightTrigger".
        Button::RightTrigger => bindings.capital,
        Button::LeftTrigger => bindings.believe,
        Button::LeftTrigger2 => bindings.write,
        Button::Select => bindings.crisis,
        _ => return None,
    })
}

/// One stick axis: which way it leans now (-1, 0, 1), given which way it
/// leaned before and its new value. Returns the new lean, and the lean to
/// press if it just tipped over into one.
pub(crate) fn stick(before: i8, value: f32) -> (i8, Option<i8>) {
    let now = if value >= PUSH {
        1
    } else if value <= -PUSH {
        -1
    } else if value.abs() <= RELEASE {
        0
    } else {
        before
    };
    (now, (now != 0 && now != before).then_some(now))
}

/// The controllers, opened on first use so tests and screenshots never
/// touch the device layer.
#[derive(Default)]
pub(crate) struct Pad {
    gilrs: Option<Gilrs>,
    tried: bool,
    /// The left stick's lean on x and y.
    lean: [i8; 2],
}

impl Pad {
    /// Add this frame's pad presses to `raw` as key presses, note whether
    /// the pad or the keyboard and mouse were used last, and keep frames
    /// coming while a pad is plugged in so its buttons are read promptly.
    /// A gamepad is plugged in (for telemetry's `session_start`).
    pub(crate) fn connected(&self) -> bool {
        self.gilrs
            .as_ref()
            .is_some_and(|g| g.gamepads().next().is_some())
    }

    pub(crate) fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.tried {
            self.tried = true;
            self.gilrs = match Gilrs::new() {
                Ok(g) => Some(g),
                Err(e) => {
                    eprintln!("no gamepad support: {e}");
                    None
                }
            };
        }
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };
        let bindings = keys::bindings(ctx);
        let mut keys = Vec::new();
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                EventType::ButtonPressed(b, _) => keys.extend(key_for(b, &bindings)),
                EventType::AxisChanged(axis @ (Axis::LeftStickX | Axis::LeftStickY), v, _) => {
                    let n = usize::from(axis == Axis::LeftStickY);
                    let (now, press) = stick(self.lean[n], v);
                    self.lean[n] = now;
                    keys.extend(press.map(|dir| match (n, dir) {
                        (0, 1) => Key::ArrowRight,
                        (0, _) => Key::ArrowLeft,
                        // gilrs counts up as positive.
                        (_, 1) => Key::ArrowUp,
                        _ => Key::ArrowDown,
                    }));
                }
                _ => {}
            }
        }
        let by_hand = raw.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key { pressed: true, .. }
                    | egui::Event::PointerButton { pressed: true, .. }
            )
        });
        if by_hand {
            set_active(ctx, false);
        } else if !keys.is_empty() {
            set_active(ctx, true);
        }
        for key in keys {
            for pressed in [true, false] {
                raw.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
        }
        // Poll often while a pad is plugged in, and now and then otherwise
        // so a pad plugged in mid-game is noticed.
        let wait = if gilrs.gamepads().next().is_some() {
            30
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(wait));
    }
}

fn active_id() -> egui::Id {
    egui::Id::unique("leader_pad_active")
}

fn set_active(ctx: &egui::Context, on: bool) {
    crate::memory::sitting(ctx).set(active_id(), on);
}

/// Whether the pad was used more recently than the keyboard or mouse.
pub(crate) fn active(ctx: &egui::Context) -> bool {
    crate::memory::sitting(ctx)
        .get(active_id())
        .unwrap_or(false)
}

/// Something an on-screen prompt tells the player to press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Prompt {
    /// Decide, choose or continue.
    Confirm,
    /// Leave, or open the pause menu.
    Back,
    /// Sleep on it.
    Defer,
    /// Put it to cabinet.
    Vote,
    /// Spend political capital.
    Capital,
    /// Pick whose account to believe.
    Believe,
    /// Ask the minister you believe to put it in writing.
    Write,
    /// Open the crisis folder.
    Crisis,
    /// Move between options.
    Move,
}

/// What to press for `p`: a key name, or a pad button while the pad is in
/// use.
pub(crate) fn prompt(ctx: &egui::Context, p: Prompt) -> String {
    prompt_for(active(ctx), &keys::bindings(ctx), p)
}

pub(crate) fn prompt_for(pad: bool, bindings: &Bindings, p: Prompt) -> String {
    match (pad, p) {
        (true, Prompt::Confirm) => "A".into(),
        (true, Prompt::Back) => "B".into(),
        (true, Prompt::Defer) => "X".into(),
        (true, Prompt::Vote) => "Y".into(),
        (true, Prompt::Capital) => "RB".into(), // lang-ok: printed on the pad
        (true, Prompt::Believe) => "LB".into(), // lang-ok: printed on the pad
        (true, Prompt::Write) => "LT".into(),   // lang-ok: printed on the pad
        (true, Prompt::Crisis) => lang::t("keys.name.select").into(),
        (true, Prompt::Move) => lang::t("keys.name.dpad").into(),
        (false, Prompt::Confirm) => lang::t("keys.name.enter").into(),
        (false, Prompt::Back) => lang::t("keys.name.esc").into(),
        (false, Prompt::Defer) => bindings.defer.name().into(),
        (false, Prompt::Vote) => bindings.vote.name().into(),
        (false, Prompt::Capital) => bindings.capital.name().into(),
        (false, Prompt::Believe) => bindings.believe.name().into(),
        (false, Prompt::Write) => bindings.write.name().into(),
        (false, Prompt::Crisis) => bindings.crisis.name().into(),
        (false, Prompt::Move) => lang::t("keys.name.up_down").into(),
    }
}

/// The key named in "click or press … to go on": Space, or A on a pad.
pub(crate) fn go_on_key(ctx: &egui::Context) -> &'static str {
    if active(ctx) {
        "A"
    } else {
        lang::t("keys.name.space")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_press_the_keyboard_players_keys() {
        let b = Bindings::default();
        assert_eq!(key_for(Button::South, &b), Some(Key::Enter));
        assert_eq!(key_for(Button::East, &b), Some(Key::Escape));
        assert_eq!(key_for(Button::Start, &b), Some(Key::Escape));
        assert_eq!(key_for(Button::DPadDown, &b), Some(Key::ArrowDown));
        assert_eq!(key_for(Button::West, &b), Some(Key::Z));
        assert_eq!(key_for(Button::North, &b), Some(Key::C));
        assert_eq!(key_for(Button::RightTrigger, &b), Some(Key::X));
        assert_eq!(key_for(Button::LeftTrigger2, &b), Some(Key::N));
        assert_eq!(key_for(Button::Select, &b), Some(Key::F));
        assert_eq!(key_for(Button::Mode, &b), None);
    }

    #[test]
    fn x_follows_a_rebound_sleep_key() {
        let mut b = Bindings::default();
        assert!(b.bind(keys::Action::Defer, Key::Q));
        assert_eq!(key_for(Button::West, &b), Some(Key::Q));
        assert_eq!(prompt_for(false, &b, Prompt::Defer), "Q");
        assert_eq!(prompt_for(true, &b, Prompt::Defer), "X");
    }

    #[test]
    fn stick_presses_once_per_push() {
        // Leaning over presses once; holding it there doesn't repeat.
        assert_eq!(stick(0, 0.9), (1, Some(1)));
        assert_eq!(stick(1, 0.95), (1, None));
        // In the dead band between release and push nothing changes.
        assert_eq!(stick(1, 0.45), (1, None));
        assert_eq!(stick(0, 0.45), (0, None));
        // Back to the middle, then over the other way.
        assert_eq!(stick(1, 0.1), (0, None));
        assert_eq!(stick(0, -0.8), (-1, Some(-1)));
        // Straight across from one side to the other presses again.
        assert_eq!(stick(-1, 0.7), (1, Some(1)));
    }
}
