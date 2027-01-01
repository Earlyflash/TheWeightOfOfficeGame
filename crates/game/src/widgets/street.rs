//! Voices from the street on the report card: two or three ordinary people
//! from the factions a decision moved most, as quote cards with a small
//! generated pixel portrait, a name and job, and a mood colour. The angriest
//! leads, biggest. Cards fade in one after another, unless the view is
//! still (screenshots).
//!
//! The people and their words come from `content/voices.toml`, picked
//! deterministically by `sim::Game::street_voices`.

use super::icons::{self, Icon};
use super::{Kind, Pixel};
use crate::assets;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, Rect, RichText, Stroke, Vec2};
use sim::voices::{Mood, StreetVoice};
use sim::{ClueSource, Game, TurnReport};

/// Native size of a street portrait, in art pixels.
const NATIVE: f32 = 16.0;
/// Seconds for one card to fade in, and the gap before the next starts.
const FADE_SECS: f64 = 0.35;
const STAGGER_SECS: f64 = 0.18;

/// The street page: what people make of your decision, then anything else
/// they were talking about.
pub(crate) fn street_page(ui: &mut egui::Ui, game: &Game, r: &TurnReport, still: bool) {
    voices_column(ui, game, r, still);
    if !super::report::clues_apart(r) {
        overheard(ui, r);
    }
}

/// Talk that has nothing to do with your decision. It bears on the next one
/// (#564), but nothing on the page says so.
pub(super) fn overheard(ui: &mut egui::Ui, r: &TurnReport) {
    let talk = r.clues.iter().filter(|c| c.source == ClueSource::Street);
    for (n, c) in talk.enumerate() {
        if n == 0 {
            ui.add_space(12.0);
            super::report::kicker(ui, lang::t("street.overheard"), palette().ink);
        }
        ui.label(
            RichText::new(format!("“{}”", c.text.trim()))
                .ty(Type::Small)
                .color(palette().ink),
        );
        ui.label(
            RichText::new(c.by.trim())
                .ty(Type::Caption)
                .italics()
                .color(palette().ink_faded),
        );
    }
}

/// The "Voices from the street" column. Draws nothing if no faction moved.
fn voices_column(ui: &mut egui::Ui, game: &Game, r: &TurnReport, still: bool) {
    let mut voices = game.street_voices(r);
    if voices.is_empty() {
        return;
    }
    // Angriest first: the biggest fall leads the column, biggest.
    voices.sort_by_key(|v| v.delta);
    super::report::section_rule(ui);
    super::report::kicker(ui, lang::t("street.title"), palette().ink);
    let since = fading_for(ui.ctx(), game);
    for (k, v) in voices.iter().enumerate() {
        let t = if still {
            1.0
        } else {
            ((since - k as f64 * STAGGER_SECS) / FADE_SECS).clamp(0.0, 1.0) as f32
        };
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.multiply_opacity(t);
            quote_card(ui, game, v, k == 0);
        });
    }
}

/// Seconds since this turn's voices first came up in this game.
fn fading_for(ctx: &egui::Context, game: &Game) -> f64 {
    let key = egui::Id::unique(("street_voices", game.state.turn, game.state.history.len()));
    let now = ctx.input(|i| i.time);
    now - crate::memory::game(ctx).get_or(key, now)
}

fn mood_style(mood: Mood) -> (Color32, Icon, &'static str) {
    match mood {
        Mood::Pleased => (palette().ink_good, Icon::Up, lang::t("street.mood.pleased")),
        Mood::Worried => (
            palette().ink_worried,
            Icon::Level,
            lang::t("street.mood.worried"),
        ),
        Mood::Angry => (palette().ink_bad, Icon::Down, lang::t("street.mood.angry")),
    }
}

fn quote_card(ui: &mut egui::Ui, game: &Game, v: &StreetVoice, lead: bool) {
    let (color, icon, mood) = mood_style(v.mood);
    let faction = game
        .content
        .meter(v.faction)
        .map_or(v.faction, |m| m.name.as_str());
    let l = v.line;
    let card = Pixel::new(Kind::Paper)
        .fill(palette().parchment)
        .outline(color)
        .margin(egui::Margin {
            left: 12,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let size = if lead { 64.0 } else { 48.0 };
                citizen(
                    ui,
                    &format!("{}|{}", l.name, l.place),
                    v.faction,
                    v.mood,
                    size,
                );
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("“{}”", l.text.trim()))
                            .ty(if lead { Type::Lead } else { Type::Body })
                            .strong()
                            .color(palette().ink),
                    );
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(l.who())
                                .ty(Type::Caption)
                                .italics()
                                .color(palette().ink_faded),
                        );
                        ui.label(
                            RichText::new(format!("{faction} ·"))
                                .ty(Type::Caption)
                                .strong()
                                .color(color),
                        );
                        icons::icon(ui, icon, color, 10.0);
                        ui.label(RichText::new(mood).ty(Type::Caption).strong().color(color));
                    });
                });
            });
        });
    // A thick mood bar down the left edge.
    let r = card.response.rect;
    ui.painter().rect_filled(
        Rect::from_min_size(r.min, Vec2::new(if lead { 6.0 } else { 5.0 }, r.height())),
        0.0,
        color,
    );
}

/// FNV-1a: stable across runs and platforms.
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A 16×16 pixel-art bust generated from `who`: skin, hair, hairstyle and
/// clothes vary by person, the expression by mood. The military wear caps.
fn citizen(ui: &mut egui::Ui, who: &str, faction: &str, mood: Mood, max_points: f32) {
    let (rect, _) = assets::allocate(ui, Vec2::splat(NATIVE), max_points);
    let p = ui.painter();
    let px = rect.width() / NATIVE;
    let h = hash(who);
    let pick = |n: usize, shift: u32| ((h >> shift) as usize) % n;
    let skin = palette().skin[pick(palette().skin.len(), 0)];
    let hair = match faction {
        "retirees" => palette().hair[4], // grey
        _ => palette().hair[pick(palette().hair.len(), 8)],
    };
    let military = faction == "military";
    let clothes = if military {
        palette().clothes[2]
    } else {
        palette().clothes[pick(palette().clothes.len(), 16)]
    };
    let style = if military { 3 } else { pick(3, 24) };
    let ink = palette().outline;
    let dot = |x: i32, y: i32, c: Color32| {
        let min = rect.min + Vec2::new(x as f32 * px, y as f32 * px);
        p.rect_filled(Rect::from_min_size(min, Vec2::splat(px)), 0.0, c);
    };
    let fill = |x0: i32, x1: i32, y0: i32, y1: i32, c: Color32| {
        for y in y0..y1 {
            for x in x0..x1 {
                dot(x, y, c);
            }
        }
    };
    p.rect_filled(rect, 0.0, palette().newsprint);
    // Shoulders and neck.
    fill(2, 14, 13, 16, clothes);
    fill(3, 13, 12, 13, clothes);
    fill(7, 9, 11, 13, skin);
    // Long hair falls behind the head.
    if style == 1 {
        fill(3, 13, 4, 12, hair);
    }
    // Head, with the corners cut off.
    fill(4, 12, 3, 11, skin);
    for (x, y) in [(4, 3), (11, 3), (4, 10), (11, 10)] {
        dot(
            x,
            y,
            if style == 1 {
                hair
            } else {
                palette().newsprint
            },
        );
    }
    match style {
        // Short: a fringe and sides.
        0 | 1 => {
            fill(4, 12, 2, 4, hair);
            fill(4, 5, 4, 6, hair);
            fill(11, 12, 4, 6, hair);
        }
        // Receding: sides only.
        2 => {
            fill(4, 5, 4, 7, hair);
            fill(11, 12, 4, 7, hair);
        }
        // A cap with a brim.
        _ => {
            fill(4, 12, 1, 4, clothes);
            fill(3, 13, 4, 5, ink);
        }
    }
    // Eyes.
    dot(6, 6, ink);
    dot(9, 6, ink);
    // Brows and mouth carry the mood.
    match mood {
        Mood::Pleased => {
            dot(6, 8, ink);
            dot(9, 8, ink);
            fill(7, 9, 9, 10, ink);
        }
        Mood::Worried => {
            dot(5, 5, ink);
            dot(10, 5, ink);
            fill(7, 9, 9, 10, ink);
        }
        Mood::Angry => {
            dot(7, 5, ink);
            dot(8, 5, ink);
            dot(6, 9, ink);
            dot(9, 9, ink);
            fill(7, 9, 8, 9, ink);
        }
    }
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_person_always_looks_the_same() {
        assert_eq!(hash("Mara|Selm"), hash("Mara|Selm"));
        assert_ne!(hash("Mara|Selm"), hash("Mara|Harl"));
    }

    #[test]
    fn a_second_game_fades_its_voices_in_from_the_start() {
        let ctx = egui::Context::default();
        let dir = sim::find_content_dir().expect("content");
        let content = std::sync::Arc::new(sim::Content::load_dir(dir).expect("loads"));
        let at = |time: f64, game: &Game| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut t = None;
            let mut out = ctx.run_ui(input, |ui| t = Some(fading_for(ui.ctx(), game)));
            out.textures_delta.clear();
            t.expect("the frame ran")
        };
        let first = Game::new(content.clone(), 1);
        assert_eq!(at(100.0, &first), 0.0);
        assert_eq!(at(104.0, &first), 4.0);
        // Same sitting, same turn, another game: none of them is up yet.
        crate::memory::new_game(&ctx);
        assert_eq!(at(500.0, &Game::new(content, 2)), 0.0);
    }
}
