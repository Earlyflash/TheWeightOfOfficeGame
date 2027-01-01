//! Election night's seat chart: the chamber as a hemicycle of dots, one per
//! seat, filling in as results declare, with the majority line through the
//! top of the arc and a legend of seats underneath.

use super::icons;
use super::your_mark;
use crate::lang;
use crate::style::Type;
use crate::style::palette;
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};
use sim::Game;
use sim::election::{Count, PartyResult, YOUR_PARTY};
use sim::game::ElectionResult;
use std::f32::consts::PI;

/// Inner radius of the arc, as a fraction of the outer.
const INNER: f32 = 0.38;

/// Fix how far through election night the screen is (0 = the polls just
/// closed, 1 = the verdict), for screenshots. Without it the night plays out
/// and a click or Space skips to the end.
pub(crate) fn fix_seat_progress(ctx: &egui::Context, progress: f32) {
    crate::memory::sitting(ctx).set(fixed_key(), progress.clamp(0.0, 1.0));
}

/// Reduced motion (#63): every count shows its result at once.
pub(crate) fn set_reduced_motion(ctx: &egui::Context, on: bool) {
    crate::memory::sitting(ctx).set(calm_key(), on);
}

pub(super) fn calm_key() -> egui::Id {
    egui::Id::unique("seat_chart_reduced_motion")
}

pub(super) fn fixed_key() -> egui::Id {
    egui::Id::unique("seat_chart_fixed_progress")
}

/// Seat positions in unit coordinates: x in -1..1 (left to right), y in
/// 0..1 (up from the floor of the arc). Ordered so that filling them in turn
/// sweeps the chamber from left to right.
pub(crate) fn seat_layout(seats: u32) -> Vec<(f32, f32)> {
    if seats == 0 {
        return Vec::new();
    }
    let rows = rows_for(seats);
    let radii: Vec<f32> = (0..rows)
        .map(|i| {
            if rows == 1 {
                1.0
            } else {
                INNER + (1.0 - INNER) * i as f32 / (rows - 1) as f32
            }
        })
        .collect();
    // Seats per row in proportion to the row's length; the rounding
    // remainder goes to the outer rows, which have the most room.
    let total_r: f32 = radii.iter().sum();
    let mut per_row: Vec<u32> = radii
        .iter()
        .map(|r| ((seats as f32 * r / total_r).floor() as u32).max(1))
        .collect();
    let mut placed: u32 = per_row.iter().sum();
    let mut i = rows as usize;
    while placed < seats {
        i = if i == 0 { rows as usize - 1 } else { i - 1 };
        per_row[i] += 1;
        placed += 1;
    }
    while placed > seats {
        i = if i == 0 { rows as usize - 1 } else { i - 1 };
        if per_row[i] > 1 {
            per_row[i] -= 1;
            placed -= 1;
        }
    }
    // (angle, radius): angle runs from PI on the left to 0 on the right.
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(seats as usize);
    for (r, &n) in radii.iter().zip(&per_row) {
        for j in 0..n {
            let a = if n == 1 {
                PI / 2.0
            } else {
                PI * (1.0 - j as f32 / (n - 1) as f32)
            };
            pts.push((a, *r));
        }
    }
    pts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    pts.into_iter()
        .map(|(a, r)| (r * a.cos(), (r * a.sin()).max(0.0)))
        .collect()
}

/// Enough rows that neighbouring dots in a row are about as far apart as
/// the rows are.
fn rows_for(seats: u32) -> u32 {
    let mut rows = 1;
    loop {
        let dr = if rows == 1 {
            1.0
        } else {
            (1.0 - INNER) / (rows - 1) as f32
        };
        let total_r = rows as f32 * (1.0 + INNER) / 2.0;
        let spacing = PI * total_r / seats as f32;
        if spacing >= dr * 0.9 || rows >= 20 {
            return rows;
        }
        rows += 1;
    }
}

/// Parties in the order they sit: yours, then your partners, then the
/// opposition by seats. The government's block then reaches across the
/// majority line exactly when it has a majority.
fn seating_order(count: &Count) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count.parties.len()).collect();
    let rank = |p: &PartyResult| seating_rank(count, p);
    order.sort_by(|&a, &b| {
        let (pa, pb) = (&count.parties[a], &count.parties[b]);
        rank(pa)
            .cmp(&rank(pb))
            .then(pb.seats.cmp(&pa.seats))
            .then(a.cmp(&b))
    });
    order
}

/// Who sits in each seat of the chamber, left to right, with `seats[i]` of
/// party `i`'s seats declared: your side packed in from the left, the
/// rest from the right, and the seats still to declare empty between them.
/// Nothing shows where a party's block will end until the count does, and
/// once every seat is in it is the seating of `seating_order`.
fn chamber(count: &Count, order: &[usize], seats: &[u32]) -> Vec<Option<usize>> {
    let total = count.parties.iter().map(|p| p.seats).sum::<u32>() as usize;
    let mut chamber = vec![None; total];
    let lit = |i: usize| (seats.get(i).copied().unwrap_or(0)).min(count.parties[i].seats) as usize;
    let split = order
        .iter()
        .position(|&i| seating_rank(count, &count.parties[i]) == 2)
        .unwrap_or(order.len());
    let mut at = 0;
    for &i in &order[..split] {
        for _ in 0..lit(i) {
            chamber[at] = Some(i);
            at += 1;
        }
    }
    let mut end = total;
    for &i in order[split..].iter().rev() {
        for _ in 0..lit(i) {
            end -= 1;
            chamber[end] = Some(i);
        }
    }
    chamber
}

/// 0 for your party, 1 for partners (actual or willing), 2 for the rest.
fn seating_rank(count: &Count, p: &PartyResult) -> u8 {
    if p.id == YOUR_PARTY {
        0
    } else if count.coalition.contains(&p.id) || p.willing {
        1
    } else {
        2
    }
}

/// On your side of the count: your party, and while the count is on every
/// party willing to partner you (together they make a majority exactly when
/// you win); once it is done, your actual partners.
pub(super) fn on_side(count: &Count, p: &PartyResult, done: bool) -> bool {
    p.id == YOUR_PARTY
        || if done {
            count.coalition.contains(&p.id)
        } else {
            p.willing
        }
}

pub(super) fn party_colour(index: usize) -> Color32 {
    palette().parties[index % palette().parties.len()]
}

/// A chamber narrower than this has no caption in its bowl.
const SMALL_CHAMBER: f32 = 400.0;

/// Title, chamber and legend for an election result, with `seats[i]` of
/// party `i`'s seats declared so far (all of them once `done`). The chamber
/// is at most `max_width` wide. Returns true when the chamber is clicked.
pub(crate) fn seat_chart(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    count: &Count,
    seats: &[u32],
    done: bool,
    max_width: f32,
) -> bool {
    let country = &game.content.world.game.country;
    let place = country
        .trim_start_matches("the ") // lang-ok: as the content names the country
        .trim_start_matches("Republic of "); // lang-ok: as the content names the country
    ui.label(crate::style::section_text(&lang::fill(
        "election.seats.title",
        &[("country", &place)],
    )));
    ui.label(
        RichText::new(lang::fill(
            "election.seats.majority",
            &[("seats", &count.total_seats), ("needed", &count.majority)],
        ))
        .color(palette().muted),
    );
    ui.add_space(6.0);

    let width = ui.available_width().min(max_width);
    let height = width * 0.5 + 34.0;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let resp = if done {
        resp
    } else {
        resp.on_hover_text(lang::t("election.seats.skip"))
    };
    let declared = |i: usize| seats.get(i).copied().unwrap_or(0);

    let order = seating_order(count);
    let layout = seat_layout(count.total_seats);
    let radius = width / 2.0 - 8.0;
    let centre = Pos2::new(rect.center().x, rect.bottom() - 12.0);
    let rows = rows_for(count.total_seats).max(2);
    let dot = (radius * (1.0 - INNER) / (rows - 1) as f32 * 0.36).clamp(2.0, 8.0);
    let painter = ui.painter_at(rect);
    let ppp = ui.ctx().pixels_per_point();

    // Majority line: straight up through the top of the arc.
    let top = Pos2::new(centre.x, centre.y - radius - dot - 14.0);
    painter.line_segment(
        [Pos2::new(centre.x, centre.y - radius * INNER + dot), top],
        Stroke::new(2.0, palette().parchment.gamma_multiply(0.7)),
    );
    painter.text(
        top + Vec2::new(4.0, 0.0),
        egui::Align2::LEFT_TOP,
        count.majority.to_string(),
        Type::Caption.font(),
        palette().parchment,
    );

    for (seat, who) in chamber(count, &order, seats).into_iter().enumerate() {
        let Some(&(x, y)) = layout.get(seat) else {
            break;
        };
        let pos = Pos2::new(centre.x + x * radius, centre.y - y * radius);
        if let Some(pi) = who {
            let rim = if on_side(count, &count.parties[pi], done) {
                palette().icon_white
            } else {
                palette().outline
            };
            painter.add(icons::disc(pos, dot, Some(party_colour(pi)), rim, ppp));
        } else {
            let rim = palette().muted.gamma_multiply(0.35);
            painter.add(icons::disc(pos, dot, None, rim, ppp));
        }
    }

    // Running tally in the bowl of the arc: your side against the line.
    let declared_total: u32 = (0..count.parties.len()).map(declared).sum();
    let govt: u32 = order
        .iter()
        .filter(|&&i| on_side(count, &count.parties[i], done))
        .map(|&i| declared(i))
        .sum();
    // A small bowl has room for the number only.
    let captioned = width >= SMALL_CHAMBER;
    let lift = if captioned { 22.0 } else { 4.0 };
    let big = (width / 9.0).clamp(18.0, 56.0);
    painter.text(
        Pos2::new(centre.x, centre.y - lift),
        egui::Align2::CENTER_BOTTOM,
        govt.to_string(),
        crate::style::pixel_font(big),
        if govt >= count.majority {
            palette().good
        } else {
            palette().text
        },
    );
    let under = if !done {
        lang::fill(
            "election.seats.declared",
            &[("n", &declared_total), ("of", &count.total_seats)],
        )
    } else if count.coalition.is_empty() {
        lang::t("election.seats.your_party").to_string()
    } else {
        lang::t("election.seats.your_coalition").to_string()
    };
    if captioned {
        painter.text(
            Pos2::new(centre.x, centre.y - 4.0),
            egui::Align2::CENTER_BOTTOM,
            under,
            Type::Caption.font(),
            palette().muted,
        );
    }

    ui.add_space(8.0);
    legend(ui, game, el, count, &order, seats, done);
    resp.clicked()
}

/// Whether the player's own name for their party (#103) is too long to sit
/// beside other words on election night with large text on.
pub(super) fn long_name(party: &str) -> bool {
    party.chars().count() > 12
}

/// One row per party: colour, name, votes, seats and change since the last
/// election.
fn legend(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    count: &Count,
    order: &[usize],
    seats: &[u32],
    done: bool,
) {
    let before = previous_count(game, el);
    egui::Grid::new(("seat_legend", el.term))
        .num_columns(5)
        .spacing([16.0, 3.0])
        .show(ui, |ui| {
            for &i in order {
                let p = &count.parties[i];
                let yours = p.id == YOUR_PARTY;
                let partner = !yours && on_side(count, p, done);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect.shrink(1.0), 2.0, party_colour(i));
                // A long name of the player's own (#103) goes without the
                // words: the star says it, and the votes and seats still fit.
                let name = if yours && long_name(&p.name) {
                    p.name.clone()
                } else if yours {
                    lang::fill("election.seats.yours", &[("party", &p.name)])
                } else if partner && done {
                    lang::fill("election.seats.partner", &[("party", &p.name)])
                } else if partner {
                    lang::fill("election.seats.would_partner", &[("party", &p.name)])
                } else {
                    p.name.clone()
                };
                let color = if yours || partner {
                    palette().good
                } else {
                    palette().text
                };
                let cell = |text: String| {
                    let t = RichText::new(text).color(color);
                    if yours { t.strong() } else { t }
                };
                if yours {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        your_mark(ui, color, Type::Body);
                        ui.label(cell(name));
                    });
                } else {
                    ui.label(cell(name));
                }
                // The final share waits for the verdict: it would give the
                // result away before a seat is declared (#479).
                let votes = if done {
                    format!("{:.1}%", p.votes)
                } else {
                    String::new()
                };
                ui.label(cell(votes));
                let lit = seats.get(i).copied().unwrap_or(0);
                ui.label(cell(lang::fill("election.seats.count", &[("n", &lit)])));
                let change = before
                    .and_then(|c| c.parties.iter().find(|q| q.id == p.id))
                    .map(|q| p.seats as i32 - q.seats as i32);
                let text = match change {
                    _ if !done => String::new(),
                    Some(0) => lang::t("election.seats.no_change").into(),
                    Some(d) => format!("{d:+}"),
                    None => String::new(),
                };
                ui.label(RichText::new(text).color(palette().muted));
                ui.end_row();
            }
        });
    if done {
        let govt = count.coalition_seats();
        let (text, color) = if count.won {
            (
                lang::fill(
                    "election.seats.won",
                    &[
                        ("seats", &govt),
                        ("more", &(govt - count.majority)),
                        ("needed", &count.majority),
                    ],
                ),
                palette().good,
            )
        } else {
            (
                lang::fill(
                    "election.seats.short",
                    &[("seats", &govt), ("needed", &count.majority)],
                ),
                crate::style::palette().bad,
            )
        };
        ui.add_space(4.0);
        ui.label(RichText::new(text).color(color));
    }
}

/// The count of the election before `el`, if there was one.
fn previous_count<'a>(game: &'a Game, el: &ElectionResult) -> Option<&'a Count> {
    game.state
        .elections
        .iter()
        .rfind(|e| e.term < el.term)
        .and_then(|e| e.count.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_has_one_spot_per_seat_swept_left_to_right() {
        for seats in [1, 7, 50, 151, 300] {
            let l = seat_layout(seats);
            assert_eq!(l.len(), seats as usize, "{seats} seats");
            for w in l.windows(2) {
                let (a, b) = (w[0].1.atan2(w[0].0), w[1].1.atan2(w[1].0));
                assert!(a >= b - 1e-4, "angles should fall left to right");
            }
            assert!(
                l.iter()
                    .all(|&(x, y)| y >= -1e-4 && x.hypot(y) <= 1.0 + 1e-4)
            );
        }
    }

    #[test]
    fn majority_seat_sits_at_the_top_of_the_arc() {
        // With 151 seats, seat 76 (index 75) is the middle one.
        let l = seat_layout(151);
        let (x, _) = l[75];
        assert!(x.abs() < 0.15, "seat 76 at x = {x}");
    }

    #[test]
    fn chamber_hides_the_blocks_until_the_count_is_done() {
        use sim::election::PartyResult;
        let party = |id: &str, seats: u32, willing: bool| PartyResult {
            id: id.into(),
            name: id.into(),
            votes: 0.0,
            seats,
            willing,
            mood: 0.0,
        };
        let count = Count {
            parties: vec![
                party(YOUR_PARTY, 60, false),
                party("a", 50, false),
                party("b", 25, true),
                party("c", 16, false),
            ],
            total_seats: 151,
            majority: 76,
            coalition: vec![],
            won: true,
            costliest: vec![],
        };
        let order = seating_order(&count);
        // Mid-count: your side from the left, the rest from the right.
        let mid = chamber(&count, &order, &[10, 8, 4, 2]);
        assert_eq!(mid[..10], [Some(0); 10]);
        assert_eq!(mid[10..14], [Some(2); 4]);
        assert!(mid[14..141].iter().all(Option::is_none));
        assert_eq!(mid[149..], [Some(3); 2]);
        // Done: exactly the final seating.
        let full = chamber(&count, &order, &[60, 50, 25, 16]);
        let mut want = Vec::new();
        for &i in &order {
            want.extend(std::iter::repeat_n(
                Some(i),
                count.parties[i].seats as usize,
            ));
        }
        assert_eq!(full, want);
    }
}
