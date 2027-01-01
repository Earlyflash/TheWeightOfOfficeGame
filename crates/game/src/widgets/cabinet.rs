//! The cabinet room: every minister seated side by side at a pixel-art
//! table, as in a meeting, with whoever is speaking saying their piece in a
//! speech bubble directly above their head. Ministers who have resigned
//! leave an empty chair. A badge on each seated minister's chair shows
//! their mood, from a heart to a thundercloud. Presentation only: nothing here touches the
//! simulation.

use super::frame::{self, Kind, Pixel};
use super::icons::{self, Icon, Rows};
use super::ministry::{self, ICON};
use super::mood::{MOOD, mood, mood_tip, paint_mood};
use crate::assets;
use crate::daylight::{self, Light};
use crate::lang;
use crate::portraits::{FIGURE, NATIVE, Portraits};
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, Rect, RichText, Shape, Stroke, Vec2, pos2, vec2};
use sim::Game;

/// One minister's contribution: a header (name, role, stance) and what they
/// say, framed in `color`.
pub(crate) struct Line<'a> {
    pub advisor: &'a str,
    /// Who is speaking: their name.
    pub header: String,
    /// Their department, after the name in the header unless the desk is
    /// short of height (their name card under the bubble names it too).
    pub role: String,
    /// Their stance on the picked option, shown after the header as a
    /// pixel tick or cross and a word.
    pub stance: Option<(Icon, &'static str)>,
    pub text: String,
    pub color: Color32,
    /// A vote rather than a speech (#447): a few words in a bubble no wider
    /// than the seat, so that all eight ministers can have one at once.
    pub ballot: bool,
}

/// Widest a single bubble gets, so one speaker doesn't stretch across the room.
const BUBBLE_MAX: f32 = 440.0;
/// Space between neighbouring bubbles.
const GAP: f32 = 10.0;
/// Room for the bubbles' tails between the bubbles and the heads.
const TAIL: f32 = 20.0;
/// The tails' room when the desk is short of height.
const TAIL_SHORT: f32 = 9.0;
/// Margin below the name cards, and when the desk is short of height.
const FOOT: f32 = 10.0;
const FOOT_SHORT: f32 = 3.0;
/// Inner padding of a bubble.
const PAD: i8 = 10;
/// Widest a minister's name card gets on the table.
const CARD_MAX: f32 = 124.0;
/// How much wider than its name card a seated figure may be: enough for
/// the next whole scale up, where the card is only just narrower (#391).
const FIGURE_OVER: f32 = 8.0;
/// Smallest a seated portrait is drawn: the size before #193, which every
/// window already fits.
const HEAD_MIN: f32 = 64.0;
/// Most physical pixels per art pixel for that smallest portrait in the
/// packed layout for short windows: 64 points at 100%, smaller at 150% zoom.
const SCALE_COMPACT: f32 = 2.0;

/// Share of a portrait above the table; the rest is hidden behind it.
const HEAD_SHOWN: f32 = 0.8;

/// The largest whole portrait scale from `least` to `most` whose extra
/// height over `least` (`step` points per scale step) fits in `slack`.
fn head_scale(least: f32, most: f32, step: f32, slack: f32) -> f32 {
    let mut scale = least;
    while scale < most && (scale + 1.0 - least) * step <= slack {
        scale += 1.0;
    }
    scale
}

/// Room for the heads and bubbles, remembered from the last frame: the main
/// panel's spare height, how much taller than the smallest the heads made
/// it, and how tall the bubbles were.
#[derive(Clone, Copy, Default)]
struct HeadRoom {
    spare: f32,
    extra: f32,
    /// Height the bubbles, their tails and the margin under the cards took,
    /// and whether that has been noted yet.
    bubbles: f32,
    seen: bool,
}

fn head_room_id() -> egui::Id {
    egui::Id::unique("cabinet-head-room")
}

/// Notes how much height the desk's main panel had left this frame, so the
/// next frame's portraits grow only as far as the panel still fits.
pub(crate) fn note_spare(ctx: &egui::Context, spare: f32) {
    let kept = crate::memory::sitting(ctx);
    let mut room: HeadRoom = kept.get(head_room_id()).unwrap_or_default();
    room.spare = spare;
    kept.set(head_room_id(), room);
}

/// Draws the room across the full available width. `alternatives` are the
/// other sets of lines the room may show for this dilemma (one per option):
/// room is kept above the heads for the tallest of them, so the table and
/// seats stay put whichever option is picked. With `hidden` the mood
/// badges' tooltips give words, not numbers. `compact` packs the room for
/// short windows (#173): smaller heads and name cards without the ministry
/// icon.
pub(crate) fn cabinet_room(
    ui: &mut egui::Ui,
    game: &Game,
    portraits: &mut Portraits,
    lines: &[Line],
    alternatives: &[Vec<Line>],
    hidden: bool,
    compact: bool,
) {
    let advisors = &game.content.world.advisors;
    let ppp = ui.ctx().pixels_per_point();
    let full = ui.available_width();
    let origin = ui.cursor().min;
    let seat_w = full / advisors.len().max(1) as f32;
    let seat_x = |i: usize| origin.x + seat_w * (i as f32 + 0.5);
    // The wall goes behind everything, but its height is only known at the end.
    let backdrop = ui.painter().add(Shape::Noop);

    // Speakers in seat order, so bubbles never cross each other's tails.
    let speakers =
        |lines, wide| arrange(lines, advisors, &seat_x, origin.x + 8.0, full - 16.0, wide);

    // Measure every set of bubbles off-screen and reserve the tallest, so
    // short and long speeches leave the heads at the same height.
    let y0 = origin.y + if compact { 6.0 } else { 10.0 };
    let reserve_for = |ui: &mut egui::Ui, wide: f32, header: Header| {
        let mut reserve = 0.0_f32;
        for set in alternatives.iter().map(Vec::as_slice).chain([lines]) {
            let (spoken, bw, xs) = speakers(set, wide);
            for ((_, l), &x) in spoken.iter().zip(&xs) {
                let r = bubble(ui, pos2(x, y0), bw, l, header, false);
                reserve = reserve.max(r.height());
            }
        }
        reserve
    };
    let room: HeadRoom = crate::memory::sitting(ui.ctx())
        .get(head_room_id())
        .unwrap_or_default();
    // What the panel would have spare with the smallest heads and no
    // bubbles, tails or bottom margin.
    let slack = room.spare + room.extra + room.bubbles;
    let short = |reserve: f32| room.seen && slack < reserve + TAIL + FOOT;
    // Neighbours' bubbles are narrow, to keep each speaker under their own.
    // Where that would make the desk scroll (large fonts, #289), they widen
    // just enough to fit, and their tails slant to the speaker instead.
    let mut wide = 0.0;
    let mut reserve = reserve_for(ui, wide, Header::Role);
    if short(reserve) {
        let mut w = BUBBLE_MIN;
        while w < BUBBLE_WIDE {
            w = (w + WIDEN_STEP).min(BUBBLE_WIDE);
            let r = reserve_for(ui, w, Header::Role);
            if r < reserve {
                (wide, reserve) = (w, r);
            }
            if !short(reserve) {
                break;
            }
        }
    }
    // Still short: the headers give just the speaker's name, so the stance
    // fits beside it (#289); the name card under each speaker names the
    // department.
    let mut header = Header::Role;
    if short(reserve) {
        let r = reserve_for(ui, wide, Header::Name);
        if r < reserve {
            (header, reserve) = (Header::Name, r);
        }
    }
    // Still short: shorter tails and a slimmer margin under the cards.
    let (tail, foot) = if short(reserve) {
        (TAIL_SHORT, FOOT_SHORT)
    } else {
        (TAIL, FOOT)
    };
    // Still short (wide line spacing at 150% with every panel open, #289):
    // the bubbles lose their header line, since the tail points at the
    // speaker and their name card names them, and the stance opens the
    // speech in words. If that is not enough, the speech drops a size.
    for tighter in [Header::Bare, Header::Tight] {
        if !(room.seen && slack < reserve + tail + foot) {
            break;
        }
        let r = reserve_for(ui, wide, tighter);
        if r < reserve {
            (header, reserve) = (tighter, r);
        }
    }
    let bubbles_bottom = y0 + reserve;

    // The bubbles themselves, hanging down to just above the heads.
    let (spoken, bw, xs) = speakers(lines, wide);
    let mut bubbles = Vec::new();
    for ((_, line), &x) in spoken.iter().zip(&xs) {
        let h = bubble(ui, pos2(x, y0), bw, line, header, false).height();
        bubbles.push(bubble(
            ui,
            pos2(x, bubbles_bottom - h),
            bw,
            line,
            header,
            true,
        ));
    }
    let heads_top = bubbles_bottom + tail;

    // Seats: chair back, minister, then the table in front of their chest.
    // Each portrait grows to be as wide as the name card under it (#193),
    // at a whole number of physical pixels per art pixel so the pixel art
    // stays crisp, as far as the desk has height to spare. The width that
    // counts is the figure's, not the clear columns either side of it
    // (#391): it may be a few points wider than the card, never than the
    // seat.
    let card_w = (seat_w - 10.0).min(CARD_MAX);
    let figure_room = (card_w + FIGURE_OVER).min(seat_w - 4.0);
    let mut least = assets::whole_scale(NATIVE as f32, HEAD_MIN.min(card_w), ppp);
    if compact {
        least = least.min(SCALE_COMPACT);
    }
    let most = assets::whole_scale(FIGURE as f32, figure_room, ppp).max(least);
    // The heads grow into what the bubbles leave.
    let step = NATIVE as f32 / ppp * HEAD_SHOWN;
    let scale = head_scale(least, most, step, slack - reserve - tail - foot);
    let noted = HeadRoom {
        extra: (scale - least) * step,
        bubbles: reserve + tail + foot,
        seen: true,
        ..room
    };
    crate::memory::sitting(ui.ctx()).set(head_room_id(), noted);
    let head = NATIVE as f32 * scale / ppp;
    let table_top = heads_top + head * HEAD_SHOWN;
    let table_front = table_top + 8.0;
    // Name cards stand on the table in front of each seat.
    let px = (3.0 * ppp).round().max(1.0) / ppp;
    let card_top = table_top + 4.0;
    // Each ministry wraps inside its card (#300), and every card is as tall
    // as the tallest, so the row stays level whatever the width or font.
    let font = Type::Caption.chrome();
    let depts: Vec<_> = advisors
        .iter()
        .map(|a| {
            let mut job = egui::text::LayoutJob::simple(
                ministry::card_name(&a.role),
                font.clone(),
                // Filled in when the card is painted: it depends on the card.
                egui::Color32::PLACEHOLDER,
                card_w - 8.0,
            );
            job.halign = egui::Align::Center;
            ui.fonts_mut(|f| f.layout_job(job))
        })
        .collect();
    let name_h = ui.fonts_mut(|f| f.row_height(&font));
    let dept_h = depts.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let icon_h = if compact { 0.0 } else { ICON as f32 * px + 4.0 };
    // A strip at the cards' foot for how the ministers' accounts have held up
    // (#210), once any has been tested.
    let tested = advisors.iter().any(|a| game.track_record(&a.id).1 > 0);
    let marks_h = if tested { 7.0 } else { 0.0 };
    let card_h = icon_h + 5.0 + name_h + 2.0 + dept_h + marks_h + 6.0;
    let bottom = card_top + card_h + foot;
    let p = ui.painter().clone();
    // Smaller mood badges on the packed layout's smaller heads.
    let mood_art = if compact { 2.0 } else { 3.0 };
    let mood_px = (mood_art * ppp).round().max(1.0) / ppp;
    for (i, a) in advisors.iter().enumerate() {
        let x = seat_x(i);
        let face = Rect::from_min_size(
            assets::snap(pos2(x - head / 2.0, heads_top), ppp),
            vec2(head, head),
        );
        // The chair back shows round the figure but stays inside the seat,
        // now that the figure is nearly as wide as the seat itself.
        let figure = head * FIGURE as f32 / NATIVE as f32;
        let side = (figure * 0.12).min((seat_w - figure) / 2.0 - 2.0).max(2.0);
        let half = figure / 2.0 + side;
        let chair = Rect::from_min_max(
            pos2(face.center().x - half, face.top() - head * 0.14),
            pos2(face.center().x + half, table_top),
        );
        p.rect_filled(chair, 3.0, palette().leather);
        p.rect_stroke(
            chair,
            3.0,
            Stroke::new(2.0, palette().outline),
            egui::StrokeKind::Inside,
        );
        let speaking = spoken.iter().any(|(_, l)| l.advisor == a.id);
        if game.in_cabinet(&a.id) {
            let name = game.minister_name(&a.id);
            let tint = if speaking || spoken.is_empty() {
                crate::style::TINT_NONE
            } else {
                crate::style::TINT_DIM
            };
            portraits.paint(ui, face, &game.portrait_id(&a.id), name, tint);
            let confidence = game.confidence(&a.id);
            let resign = game.content.world.cabinet.resign_below;
            let tip = mood_tip(name, confidence, resign, hidden);
            let right = match game.proven_right(&a.id) {
                0 => String::new(),
                1 => format!("\n\n{}", lang::t("cabinet.right_once")),
                n => format!("\n\n{}", lang::fill("cabinet.right_times", &[("n", &n)])),
            };
            let record = super::accounts::record_text(game, &a.id)
                .map_or(String::new(), |r| format!("\n\n{r}"));
            let party = game.minister_party(&a.id).map_or(String::new(), |(_, p)| {
                format!("\n{}", lang::fill("cabinet.partner", &[("party", &p.name)]))
            });
            let note = game.dossier_note(&a.id).map_or(String::new(), |n| {
                format!(
                    "\n\n{}",
                    lang::fill("cabinet.handover", &[("note", &n.text)])
                )
            });
            ui.interact(face, ui.scope_id().with(("seat", i)), egui::Sense::hover())
                .on_hover_text(format!(
                    "{name} · {}{party}\n\n{tip}{right}{record}{note}",
                    a.role
                ));
            // The mood badge sits on the chair's top corner, clear of the
            // bubble tail that comes down to the middle of the head.
            let badge = MOOD as f32 * mood_px;
            // Kept inside the seat, so the end seats' badges stay in the room.
            let seat_right = origin.x + seat_w * (i + 1) as f32 - 2.0;
            let left = (chair.right() - badge * 0.7).min(seat_right - badge);
            let at = pos2(left, chair.top() - badge * 0.3);
            let area = paint_mood(&p, mood(confidence, resign), at, mood_px, ppp);
            ui.interact(area, ui.scope_id().with(("mood", i)), egui::Sense::hover())
                .on_hover_text(tip);
        }
    }
    // The table: a lit top edge over a darker front.
    let table = |y0: f32, y1: f32| {
        Rect::from_min_max(pos2(origin.x + 4.0, y0), pos2(origin.x + full - 4.0, y1))
    };
    p.rect_filled(table(table_top, table_front), 0.0, palette().wood);
    p.rect_filled(table(table_front, bottom - 4.0), 0.0, palette().wood_dark);
    p.rect_stroke(
        table(table_top, bottom - 4.0),
        0.0,
        Stroke::new(2.0, palette().outline),
        egui::StrokeKind::Inside,
    );

    // Name cards: the ministry's icon, then the minister's name and their
    // ministry, edged in the speaker's colour. The row uses one naming
    // form (#310): full names when every one fits, else surnames for all.
    let widths: Vec<f32> = advisors
        .iter()
        .map(|a| {
            let name = game.minister_name(&a.id);
            ui.fonts_mut(|f| f.layout_no_wrap(name.into(), font.clone(), palette().ink))
                .size()
                .x
        })
        .collect();
    let full_names = all_fit(&widths, card_w - 8.0);
    for (i, a) in advisors.iter().enumerate() {
        let x = seat_x(i);
        let card = Rect::from_center_size(pos2(x, card_top + card_h / 2.0), vec2(card_w, card_h));
        let card = Rect::from_min_size(assets::snap(card.min, ppp), card.size());
        let edge = spoken
            .iter()
            .find(|(_, l)| l.advisor == a.id)
            .map_or(palette().outline, |(_, l)| l.color);
        // Clicking a name card opens the Ministries overview (#97).
        let hit = ui
            .interact(card, ui.scope_id().with(("card", i)), egui::Sense::click())
            .on_hover_text(match game.minister_party(&a.id) {
                Some((_, party)) => format!(
                    "{}\n\n{}",
                    lang::fill("cabinet.partner", &[("party", &party.name)]),
                    lang::t("cabinet.card_hint")
                ),
                None => lang::t("cabinet.card_hint").to_string(),
            })
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit.clicked() {
            super::request_ministries(ui.ctx());
        }
        let edge = if hit.hovered() { palette().gold } else { edge };
        // A coalition partner's minister: the card in their party's
        // election-night colour (yours is first in that list).
        let partner = game
            .minister_party(&a.id)
            .filter(|_| game.in_cabinet(&a.id))
            .map(|(pi, _)| super::hemicycle::party_colour(pi + 1));
        p.rect_filled(card, 2.0, partner.unwrap_or(palette().parchment));
        p.rect_stroke(card, 2.0, Stroke::new(2.0, edge), egui::StrokeKind::Inside);
        if !compact {
            let icon_w = ICON as f32 * px;
            ministry::paint_icon(&p, &a.id, pos2(x - icon_w / 2.0, card.top() + 5.0), px, ppp);
        }
        let ink = if game.in_cabinet(&a.id) {
            palette().ink
        } else {
            palette().manila_dark
        };
        let shown = card_name(game.minister_name(&a.id), full_names);
        let text_top = card.top() + icon_h + 5.0;
        p.text(
            pos2(x, text_top),
            egui::Align2::CENTER_TOP,
            shown,
            font.clone(),
            ink,
        );
        p.galley(
            pos2(x, text_top + name_h + 2.0),
            depts[i].clone(),
            // Brown is too faint on a party's colour (#646).
            if partner.is_some() {
                palette().outline
            } else {
                palette().manila_dark
            },
        );
        // How their accounts have held up (#210), along the card's foot.
        let foot = pos2(x, card.bottom() - 7.0);
        super::accounts::paint_marks(&p, game, &a.id, foot);
    }

    // Tails from each bubble down to its speaker's head, drawn over the
    // bubble's border so the two read as one shape.
    for ((x, line), bubble) in spoken.iter().zip(&bubbles) {
        let base = x.clamp(bubble.left() + 14.0, bubble.right() - 14.0);
        let tip = pos2(*x, heads_top - 4.0);
        let fill = palette().bubble;
        frame::tail(&p, pos2(base, bubble.bottom()), tip, 7.0, fill, line.color);
    }

    // The panelled wall behind it all.
    let room = Rect::from_min_max(origin, pos2(origin.x + full, bottom));
    let mut wall = vec![Shape::rect_filled(room, 6.0, palette().wall)];
    let wainscot = Rect::from_min_max(pos2(room.left(), heads_top + head * 0.35), room.max);
    wall.push(Shape::rect_filled(wainscot, 0.0, palette().wall_dark));
    wall.push(Shape::line_segment(
        [
            pos2(room.left(), wainscot.top()),
            pos2(room.right(), wainscot.top()),
        ],
        Stroke::new(2.0, palette().gold.gamma_multiply(0.35)),
    ));
    for i in 1..advisors.len() {
        let x = origin.x + seat_w * i as f32;
        wall.push(Shape::line_segment(
            [pos2(x, wainscot.top() + 6.0), pos2(x, table_top)],
            Stroke::new(1.0, palette().outline),
        ));
    }
    // The hour's light over the wall (#213), and wall lamps lit between
    // the seats once it is dark. Only the wall: the cards, names and
    // bubbles in front keep their contrast.
    let light = daylight::light();
    if let Some(tint) = light.tint() {
        wall.push(Shape::rect_filled(room, 6.0, tint));
    }
    if matches!(light, Light::Dusk | Light::Night) {
        let glow = light.lamplight();
        let ppp = ui.ctx().pixels_per_point();
        let px = icons::cell_px(2.0, ppp);
        for i in 1..advisors.len() {
            let at = pos2(origin.x + seat_w * i as f32, origin.y + 26.0);
            for reach in [22.0, 12.0] {
                let halo = |off: Vec2| (off.length() <= reach).then_some(glow);
                let centre = crate::assets::snap(at, ppp);
                wall.push(icons::cells(centre, reach, Rows::All, px, halo));
            }
            wall.push(Shape::rect_filled(
                Rect::from_center_size(at, vec2(6.0, 8.0)),
                1.0,
                palette().gold,
            ));
        }
    }
    ui.painter().set(backdrop, Shape::Vec(wall));
    ui.allocate_rect(room, egui::Sense::hover());
}

/// The speakers among `lines`, sorted by seat x, with their bubbles' width
/// and left edges. Bubbles are at least `wide` wide where the room allows,
/// even if a speaker then sits beyond their bubble's edge.
fn arrange<'l, 'a>(
    lines: &'l [Line<'a>],
    advisors: &[sim::content::AdvisorDef],
    seat_x: &dyn Fn(usize) -> f32,
    left: f32,
    width: f32,
    wide: f32,
) -> (Vec<(f32, &'l Line<'a>)>, f32, Vec<f32>) {
    let mut spoken: Vec<(f32, &Line)> = lines
        .iter()
        .filter_map(|l| {
            let i = advisors.iter().position(|a| a.id == l.advisor)?;
            Some((seat_x(i), l))
        })
        .collect();
    spoken.sort_by(|a, b| a.0.total_cmp(&b.0));
    if spoken.iter().any(|(_, l)| l.ballot) {
        let bw = width / advisors.len().max(1) as f32 - GAP;
        let xs = spoken.iter().map(|(x, _)| x - bw / 2.0).collect();
        return (spoken, bw, xs);
    }
    let (bw, xs) = bubble_lefts(&spoken, left, width);
    let w = wide.min(share(spoken.len(), width));
    if w > bw {
        let at: Vec<f32> = spoken.iter().map(|(x, _)| *x).collect();
        return (spoken, w, nudge(&at, w, left, width));
    }
    (spoken, bw, xs)
}

/// The bubble's header: name and role, then the stance as a pixel tick or
/// cross and a word. The stance moves to its own line, icon and word
/// together, when the header leaves no room for it.
/// With `role` false the header gives just the speaker's name.
fn stance_header(ui: &mut egui::Ui, line: &Line, role: bool) {
    let text = if role && !line.role.is_empty() {
        format!("{} · {}", line.header, line.role)
    } else {
        line.header.clone()
    };
    let header = RichText::new(&text).color(line.color).strong();
    let Some((icon, word)) = line.stance else {
        ui.label(header);
        return;
    };
    let font = Type::Body.font();
    let measure = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_string(), font.clone(), line.color)
            .size()
            .x
    };
    let ppp = ui.ctx().pixels_per_point();
    let icon_w = icons::ICON as f32 * icons::icon_px(16.0, ppp);
    let stance_w = 6.0 + icon_w + 3.0 + measure(word);
    let fits = measure(&text) + stance_w <= ui.available_width();
    let stance = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        icons::icon(ui, icon, line.color, 16.0);
        ui.label(RichText::new(word).color(line.color).strong());
    };
    if fits {
        ui.horizontal(|ui| {
            ui.label(header);
            ui.add_space(3.0);
            stance(ui);
        });
    } else {
        // As tight as a wrapped label's second line.
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(header);
            ui.horizontal(stance);
        });
    }
}

/// How much a speech bubble's header line says, from most to least.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    /// Name, department and stance.
    Role,
    /// Name and stance.
    Name,
    /// No header line: the stance opens the speech.
    Bare,
    /// As `Bare`, with the speech a size smaller.
    Tight,
}

/// Lays out one speech bubble `bw` wide with its top-left at `at`, drawn
/// only if `visible` (otherwise just measured), with as much header as
/// `header` says. Returns its rect.
fn bubble(
    ui: &mut egui::Ui,
    at: egui::Pos2,
    bw: f32,
    line: &Line,
    header: Header,
    visible: bool,
) -> Rect {
    let mut builder = egui::UiBuilder::new()
        .max_rect(Rect::from_min_size(at, vec2(bw, f32::INFINITY)))
        .layout(egui::Layout::top_down(egui::Align::Min));
    if !visible {
        builder = builder.invisible();
    }
    let mut child = ui.new_child(builder);
    Pixel::new(Kind::Bubble)
        .outline(line.color)
        .margin(egui::Margin::symmetric(PAD - frame::EDGE as i8, 6))
        .show(&mut child, |ui| {
            ui.set_width(bw - 2.0 * f32::from(PAD) - 4.0);
            if line.ballot {
                ui.vertical_centered(|ui| {
                    let text = RichText::new(&line.text).ty(Type::Small);
                    ui.label(text.color(line.color).strong());
                });
            } else if let Header::Bare | Header::Tight = header {
                let size = if header == Header::Tight {
                    Type::Caption
                } else {
                    Type::Small
                };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some((icon, word)) = line.stance {
                        icons::icon(ui, icon, line.color, 16.0);
                        ui.label(RichText::new(word).ty(size).color(line.color).strong());
                    }
                    ui.label(RichText::new(&line.text).ty(size).italics());
                });
            } else {
                stance_header(ui, line, header == Header::Role);
                ui.label(RichText::new(&line.text).ty(Type::Small).italics());
            }
        })
        .response
        .rect
}

fn bubble_width(count: usize, width: f32) -> f32 {
    share(count, width).min(BUBBLE_MAX)
}

/// Each of `count` bubbles' share of the room's `width`.
fn share(count: usize, width: f32) -> f32 {
    if count == 0 {
        return 0.0;
    }
    (width - GAP * (count as f32 - 1.0)) / count as f32
}

/// Narrowest a bubble is squeezed to before giving up on keeping every
/// bubble over its speaker.
const BUBBLE_MIN: f32 = 200.0;
/// How much wider bubbles get at a time when the desk is short of height.
const WIDEN_STEP: f32 = 40.0;
/// Widest a bubble gets when the desk is short of height.
const BUBBLE_WIDE: f32 = 640.0;
/// How far in from a bubble's edge its speaker must sit, so the tail drops
/// straight from the bubble to the head instead of slanting across the room.
const OVER: f32 = 24.0;

/// Width and left edges for the bubbles of `spoken` (sorted by x): each as
/// near to centred over its speaker as it can be, never overlapping, never
/// leaving `[left, left+width]`, and always with its speaker underneath it.
/// Neighbouring speakers get narrower bubbles if that is what it takes.
fn bubble_lefts(spoken: &[(f32, &Line)], left: f32, width: f32) -> (f32, Vec<f32>) {
    let speakers: Vec<f32> = spoken.iter().map(|(x, _)| *x).collect();
    let mut bw = bubble_width(speakers.len(), width);
    loop {
        if let Some(xs) = place(&speakers, bw, left, width) {
            return (bw, xs);
        }
        if bw <= BUBBLE_MIN {
            return (bw, nudge(&speakers, bw, left, width));
        }
        bw = (bw - 20.0).max(BUBBLE_MIN);
    }
}

/// Left edges with every speaker at least [`OVER`] inside their bubble, or
/// `None` if bubbles `bw` wide can't all manage that.
fn place(speakers: &[f32], bw: f32, left: f32, width: f32) -> Option<Vec<f32>> {
    let room = (left, left + width - bw);
    let bounds: Vec<(f32, f32)> = speakers
        .iter()
        .map(|s| ((s - bw + OVER).max(room.0), (s - OVER).min(room.1)))
        .collect();
    // Leftmost each bubble can go once the ones before it are packed left.
    let mut least = Vec::with_capacity(speakers.len());
    let mut floor = f32::NEG_INFINITY;
    for &(lo, hi) in &bounds {
        let x = lo.max(floor);
        if x > hi {
            return None;
        }
        least.push(x);
        floor = x + bw + GAP;
    }
    // Then, right to left, as near centred as the next bubble allows.
    let mut xs = vec![0.0; speakers.len()];
    let mut ceil = f32::INFINITY;
    for i in (0..speakers.len()).rev() {
        let centred = speakers[i] - bw / 2.0;
        xs[i] = centred.clamp(least[i], bounds[i].1).min(ceil);
        ceil = xs[i] - bw - GAP;
    }
    Some(xs)
}

/// Fallback when bubbles can't all sit over their speakers: centred, then
/// pushed apart and back inside the room.
fn nudge(speakers: &[f32], bw: f32, left: f32, width: f32) -> Vec<f32> {
    let mut xs: Vec<f32> = speakers.iter().map(|x| x - bw / 2.0).collect();
    let mut floor = left;
    for x in &mut xs {
        *x = x.max(floor);
        floor = *x + bw + GAP;
    }
    let mut ceil = left + width - bw;
    for x in xs.iter_mut().rev() {
        *x = x.min(ceil);
        ceil = *x - bw - GAP;
    }
    xs
}

/// Whether every name card's full name fits its card (#310).
fn all_fit(widths: &[f32], room: f32) -> bool {
    widths.iter().all(|w| *w <= room)
}

/// The name a card shows: the full name, or the surname when the row
/// has switched to surnames because some full name would not fit.
fn card_name(name: &str, full_names: bool) -> &str {
    if full_names {
        name
    } else {
        name.split_whitespace().last().unwrap_or(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_long_name_switches_the_whole_row_to_surnames() {
        assert!(all_fit(&[80.0, 90.0], 92.0));
        assert!(!all_fit(&[80.0, 95.0], 92.0));
        let names = ["Mira Castell", "Lena Moravec"];
        let shown: Vec<&str> = names.iter().map(|n| card_name(n, false)).collect();
        assert_eq!(shown, ["Castell", "Moravec"]);
        assert_eq!(card_name("Mira Castell", true), "Mira Castell");
        assert_eq!(card_name("Fenn", false), "Fenn");
    }

    #[test]
    fn heads_grow_only_into_spare_height() {
        // 32px art at 100%: each step adds 25.6 points above the table.
        let step = 32.0 * HEAD_SHOWN;
        assert_eq!(head_scale(2.0, 3.0, step, 0.0), 2.0);
        assert_eq!(head_scale(2.0, 3.0, step, 30.0), 3.0);
        // Never wider than the name card, however much room there is.
        assert_eq!(head_scale(2.0, 3.0, step, 500.0), 3.0);
        // At 150% zoom a short slack only buys some of the steps.
        let step = 32.0 / 1.5 * HEAD_SHOWN;
        assert_eq!(head_scale(2.0, 5.0, step, 40.0), 4.0);
    }

    fn line(id: &str) -> Line<'_> {
        Line {
            advisor: id,
            header: String::new(),
            role: String::new(),
            stance: None,
            ballot: false,
            text: String::new(),
            color: Color32::WHITE,
        }
    }

    #[test]
    fn bubbles_stay_apart_and_inside_the_room() {
        let (a, b, c) = (line("a"), line("b"), line("c"));
        // Three speakers crowded at one end of an 800-wide room.
        let spoken = [(700.0, &a), (760.0, &b), (790.0, &c)];
        let (bw, xs) = bubble_lefts(&spoken, 0.0, 800.0);
        for w in xs.windows(2) {
            assert!(w[1] - w[0] >= bw + GAP - 0.01, "{xs:?} overlap");
        }
        assert!(
            xs[0] >= 0.0 && xs[2] + bw <= 800.01,
            "{xs:?} leave the room"
        );
    }

    #[test]
    fn a_lone_bubble_sits_over_its_speaker() {
        let a = line("a");
        let (bw, xs) = bubble_lefts(&[(400.0, &a)], 0.0, 1000.0);
        assert_eq!(xs[0] + bw / 2.0, 400.0);
    }

    #[test]
    fn neighbours_keep_their_speakers_under_them() {
        // Two neighbours near the right of a 944-wide room (as in the
        // 1280x800 screenshot): each bubble must still cover its speaker.
        let (a, b) = (line("a"), line("b"));
        let spoken = [(667.0, &a), (787.0, &b)];
        let (bw, xs) = bubble_lefts(&spoken, 0.0, 944.0);
        assert!(xs[1] - xs[0] >= bw + GAP - 0.01, "{xs:?} overlap");
        assert!(xs[1] + bw <= 944.01, "{xs:?} leave the room");
        for (x, (s, _)) in xs.iter().zip(&spoken) {
            assert!(
                *x + OVER <= *s + 0.01 && *s + OVER <= x + bw + 0.01,
                "speaker at {s} isn't under the bubble at {x}..{}",
                x + bw
            );
        }
    }
}
