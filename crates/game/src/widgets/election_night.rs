//! Election night, full screen (#171): the count as a show of its own after
//! the term's last front page has been read.
//!
//! The night runs on a clock. "Polls have closed" opens it; then each region
//! counts in turn, its seats lighting up seat by seat in a mixed order
//! while it pulses on the map, with a pause for the next region and a longer
//! one before the last. The tally of your side against the majority line
//! tells you when the night is won or out of reach. After a final hold comes
//! the verdict and the way on. A click, Enter or Space skips to the verdict;
//! reduced motion starts there.
//!
//! Presentation only. Seats come in region by region in proportion to where
//! each party's votes are (`sim::election::regions`), and every party ends
//! on exactly its national seats. The result is known before the night
//! starts, so the regions declare in the order that keeps it most open
//! (`suspense_order`): the lead changes hands where the result allows and
//! the majority is won or lost as late as it can be (#273).

use super::budget::text_height;
use super::hemicycle::{calm_key, fixed_key, on_side, party_colour, seat_chart};
use super::results_map::{
    DIAL, declare_order, draw_map, draw_swingometer, has_map, party_name, tally,
};
use super::{Kind, Pixel, big_button};
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Color32, RichText, Vec2};
use sim::Game;
use sim::election::Count;
use sim::game::ElectionResult;

/// "Polls have closed": before the first result.
const INTRO: f64 = 4.5;
/// The wait before each region starts declaring.
const GAP: f64 = 2.0;
/// The wait before the last region: the night comes down to it.
const LAST_GAP: f64 = 4.0;
/// Seconds of declaring for the whole country, shared out by region size.
const DECLARING: f64 = 26.0;
/// No region declares faster than this.
const MIN_DECLARE: f64 = 2.5;
/// The last region declares this much slower.
const LAST_SLOW: f64 = 1.5;
/// After the last seat, before the verdict.
const HOLD: f64 = 3.0;
/// The night's clock runs from 10 pm to about 4 am.
const CLOCK_START_MINS: f64 = 22.0 * 60.0;
const CLOCK_MINS: f64 = 6.0 * 60.0;

/// Above the words under the verdict.
const WORDS_GAP: f32 = 8.0;

/// One region's turn to declare (or the whole country, without regions).
struct Step {
    region: Option<usize>,
    gap: f64,
    declare: f64,
}

/// Where the night has got to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Intro,
    /// Waiting for step `n` to start declaring.
    Waiting(usize),
    /// Step `n` is declaring.
    Declaring(usize),
    Hold,
    Verdict,
}

/// The night at one moment: the phase and every party's declared seats.
struct Night {
    phase: Phase,
    /// Seats declared so far, per party (index into `Count::parties`).
    seats: Vec<u32>,
    /// Share of all seats declared, 0..1.
    progress: f32,
    /// Seconds into the night, and the whole night's length.
    t: f64,
    total: f64,
}

fn steps(game: &Game, el: &ElectionResult) -> Vec<Step> {
    let regions: Vec<(Option<usize>, f64)> = if has_map(game, el) {
        let order = match &el.count {
            Some(count) => suspense_order(el, count),
            None => declare_order(&el.regions),
        };
        order
            .into_iter()
            .map(|i| (Some(i), f64::from(el.regions[i].size)))
            .collect()
    } else {
        vec![(None, 100.0)]
    };
    let sizes: f64 = regions.iter().map(|r| r.1).sum::<f64>().max(1.0);
    let last = regions.len() - 1;
    regions
        .into_iter()
        .enumerate()
        .map(|(k, (region, size))| {
            let declare = (DECLARING * size / sizes).max(MIN_DECLARE);
            Step {
                region,
                gap: if k == last && k > 0 { LAST_GAP } else { GAP },
                declare: if k == last {
                    declare * LAST_SLOW
                } else {
                    declare
                },
            }
        })
        .collect()
}

fn length(steps: &[Step]) -> f64 {
    INTRO + steps.iter().map(|s| s.gap + s.declare).sum::<f64>() + HOLD
}

/// Each party's seats once the first `k` steps have declared: its national
/// seats in proportion to the share of its votes counted.
fn seats_after(el: &ElectionResult, count: &Count, steps: &[Step], k: usize) -> Vec<u32> {
    if k >= steps.len() {
        return count.parties.iter().map(|p| p.seats).collect();
    }
    let mass = |step: &Step, p: usize| -> f32 {
        match step.region {
            Some(r) => {
                let reg = &el.regions[r];
                reg.size * reg.votes.get(p).copied().unwrap_or(0.0)
            }
            None => count.parties[p].votes,
        }
    };
    count
        .parties
        .iter()
        .enumerate()
        .map(|(p, party)| {
            let total: f32 = steps.iter().map(|s| mass(s, p)).sum();
            if total <= 0.0 {
                return 0;
            }
            let counted: f32 = steps[..k].iter().map(|s| mass(s, p)).sum();
            ((party.seats as f32 * counted / total).floor() as u32).min(party.seats)
        })
        .collect()
}

/// The seats a region declares, one party index per seat, in the order
/// its constituencies come in: each party's seats spread through the
/// region's count with a fixed jitter, so the parties trade the lead seat
/// by seat instead of filling together.
fn seat_order(gains: &[u32], term: u32, step: usize) -> Vec<usize> {
    let mut seats: Vec<(f64, usize)> = Vec::new();
    for (p, &n) in gains.iter().enumerate() {
        for j in 0..n {
            let h = mix(u64::from(term), step as u64, p as u64, u64::from(j));
            let jitter = (h >> 11) as f64 / (1u64 << 53) as f64;
            seats.push(((f64::from(j) + jitter) / f64::from(n), p));
        }
    }
    seats.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    seats.into_iter().map(|(_, p)| p).collect()
}

/// A fixed hash (splitmix64) of the seat's place in the night.
fn mix(a: u64, b: u64, c: u64, d: u64) -> u64 {
    let mut z = a
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(c.wrapping_mul(0x94D0_49BB_1331_11EB))
        .wrapping_add(d.wrapping_add(1).wrapping_mul(0x2545_F491_4F6C_DD1D));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Above this many regions, try no orders and declare smallest first.
const MAX_SUSPENSE_REGIONS: usize = 7;

/// The order of regions (indices into `ElectionResult::regions`) that keeps
/// the night most open. Every order is tried and scored on your side's
/// seats against everyone else's after each region but the last: a point
/// for each time the lead changes hands, more the later the majority is
/// won or put out of reach, less the wider the gap. Ties keep the first
/// order found, so the night is the same every time.
fn suspense_order(el: &ElectionResult, count: &Count) -> Vec<usize> {
    let n = el.regions.len();
    if n <= 1 || n > MAX_SUSPENSE_REGIONS {
        return declare_order(&el.regions);
    }
    let mut perm: Vec<usize> = (0..n).collect();
    let mut best = (f64::NEG_INFINITY, perm.clone());
    loop {
        let score = suspense(el, count, &perm);
        if score > best.0 {
            best = (score, perm.clone());
        }
        if !next_permutation(&mut perm) {
            break;
        }
    }
    best.1
}

fn suspense(el: &ElectionResult, count: &Count, order: &[usize]) -> f64 {
    let steps: Vec<Step> = order
        .iter()
        .map(|&r| Step {
            region: Some(r),
            gap: 0.0,
            declare: 0.0,
        })
        .collect();
    let n = steps.len();
    let mut score = 0.0;
    let mut leader = 0i32;
    let mut decided = n;
    for k in 1..n {
        let seats = seats_after(el, count, &steps, k);
        let govt: u32 = count
            .parties
            .iter()
            .zip(&seats)
            .filter(|(p, _)| on_side(count, p, false))
            .map(|(_, s)| *s)
            .sum();
        let declared: u32 = seats.iter().sum();
        let rest = declared - govt;
        let left = count.total_seats.saturating_sub(declared);
        let lead = (govt as i32 - rest as i32).signum();
        if lead != 0 {
            if leader != 0 && lead != leader {
                score += 3.0;
            }
            leader = lead;
        }
        if decided == n && (govt >= count.majority || govt + left < count.majority) {
            decided = k;
        }
        score -= 2.0 * f64::from(govt.abs_diff(rest)) / f64::from(declared.max(1));
    }
    score + 2.0 * decided as f64
}

/// Steps `v` to the next permutation in lexicographic order; false after
/// the last.
fn next_permutation(v: &mut [usize]) -> bool {
    let Some(i) = (1..v.len()).rev().find(|&i| v[i - 1] < v[i]) else {
        return false;
    };
    let j = (i..v.len()).rev().find(|&j| v[j] > v[i - 1]).unwrap_or(i);
    v.swap(i - 1, j);
    v[i..].reverse();
    true
}

impl Night {
    fn at(t: f64, el: &ElectionResult, count: &Count, steps: &[Step]) -> Self {
        let total = length(steps);
        let mut phase = Phase::Verdict;
        let mut fill = 1.0f32;
        let mut done = steps.len();
        let mut clock = INTRO;
        if t < INTRO {
            phase = Phase::Intro;
            done = 0;
        } else {
            for (k, s) in steps.iter().enumerate() {
                if t < clock + s.gap {
                    phase = Phase::Waiting(k);
                    done = k;
                    break;
                }
                clock += s.gap;
                if t < clock + s.declare {
                    phase = Phase::Declaring(k);
                    // Ease in and out: a trickle, a flood, the last few.
                    let x = ((t - clock) / s.declare) as f32;
                    fill = x * x * (3.0 - 2.0 * x);
                    done = k;
                    break;
                }
                clock += s.declare;
            }
            if phase == Phase::Verdict && t < total {
                phase = Phase::Hold;
            }
        }
        let before = seats_after(el, count, steps, done);
        let seats = if let Phase::Declaring(k) = phase {
            let after = seats_after(el, count, steps, k + 1);
            let gains: Vec<u32> = before.iter().zip(&after).map(|(&b, &a)| a - b).collect();
            let order = seat_order(&gains, el.term, k);
            let lit = ((order.len() as f32 * fill).floor() as usize).min(order.len());
            let mut seats = before;
            for &p in &order[..lit] {
                seats[p] += 1;
            }
            seats
        } else {
            before
        };
        let progress = seats.iter().sum::<u32>() as f32 / count.total_seats.max(1) as f32;
        Night {
            phase,
            seats,
            progress,
            t,
            total,
        }
    }

    fn done(&self) -> bool {
        self.phase == Phase::Verdict
    }

    /// Regions (indices into `ElectionResult::regions`) fully declared.
    fn declared(&self, steps: &[Step]) -> Vec<usize> {
        let n = match self.phase {
            Phase::Intro => 0,
            Phase::Waiting(k) | Phase::Declaring(k) => k,
            Phase::Hold | Phase::Verdict => steps.len(),
        };
        steps[..n].iter().filter_map(|s| s.region).collect()
    }

    /// The time on the studio clock, e.g. "1:42 am".
    fn clock(&self) -> String {
        let f = (self.t / self.total.max(1.0)).clamp(0.0, 1.0);
        let mins = (CLOCK_START_MINS + CLOCK_MINS * f) as u32 % (24 * 60);
        let (h, m) = (mins / 60, mins % 60);
        let (h12, ampm) = match h {
            0 => (12, "am"),
            1..=11 => (h, "am"),
            12 => (12, "pm"),
            _ => (h - 12, "pm"),
        };
        format!("{h12}:{m:02} {ampm}")
    }
}

/// How far into the night the screen is, in seconds: the fixed point for
/// screenshots, the end with reduced motion, otherwise the clock (a skip
/// moves the clock to the end). The start is remembered per game and
/// term, so a second game in the same sitting counts from the top (#475).
fn night_time(ctx: &egui::Context, term: u32, total: f64, skip: bool) -> f64 {
    if let Some(p) = crate::memory::sitting(ctx).get::<f32>(fixed_key()) {
        return f64::from(p) * total;
    }
    if crate::memory::sitting(ctx).get(calm_key()) == Some(true) {
        return total;
    }
    let key = egui::Id::unique(("election_night_start", term));
    let now = ctx.input(|i| i.time);
    let start = crate::memory::game(ctx).get_or(key, now);
    if skip {
        crate::memory::game(ctx).set(key, now - total);
        return total;
    }
    let t = now - start;
    if t < total {
        ctx.request_repaint();
    }
    t.min(total)
}

fn verdict_key() -> egui::Id {
    egui::Id::unique("election_night_verdict")
}

/// Whether election night showed its verdict this frame, for the music. Tied
/// to the frame so one election's verdict can't leak into the next one.
pub(crate) fn verdict_shown(ctx: &egui::Context) -> bool {
    crate::memory::sitting(ctx).get::<u64>(verdict_key()) == Some(ctx.cumulative_pass_nr())
}

/// The whole window as election night. `confirm` is Enter or Space this
/// frame: it skips to the verdict, then moves on. Returns true to move on.
pub(crate) fn election_night(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    confirm: bool,
    ending: bool,
) -> bool {
    let Some(count) = &el.count else {
        return confirm;
    };
    let steps = steps(game, el);
    let total = length(&steps);
    let term = el.term;
    let t = night_time(ui.ctx(), term, total, false);
    let night = Night::at(t, el, count, &steps);
    if confirm && !night.done() {
        night_time(ui.ctx(), term, total, true);
        return false;
    }
    if night.done() {
        let pass = ui.ctx().cumulative_pass_nr();
        crate::memory::sitting(ui.ctx()).set(verdict_key(), pass);
    }
    let mut skip = false;
    let mut go_on = confirm;

    let full = ui.available_rect_before_wrap();
    ui.painter().rect_filled(full, 0.0, palette().night);

    go_on |= header(ui, game, el, count, &night, &steps, ending);
    ui.add_space(10.0);

    // The words under the verdict get their room from the start, so nothing
    // moves when they arrive.
    let wide = ui.available_width();
    let words = explanation(game, el, count);
    let gap = ui.spacing().item_spacing.y;
    let row = |ty| text_height(ui, "X", ty, wide) + gap;
    let words_h: f32 = (words.iter())
        .map(|w| text_height(ui, w, Type::Body, wide) + gap)
        .sum();
    let foot = (words_h + WORDS_GAP + gap).max(50.0);
    let body_h = (ui.available_height() - foot).max(200.0);
    // Under the map: the dial and its three lines, or the regions' tally.
    let regions = el.regions.len() as f32;
    let under_map = (DIAL.y + gap + row(Type::Label) + row(Type::Body) + row(Type::Caption))
        .max(row(Type::Caption) + regions * row(Type::Small));
    // Around the chamber: its two titles, legend and verdict line.
    let legend = count.parties.len() as f32 * (row(Type::Body) - gap + 3.0);
    let around_chamber = row(Type::Label) + 2.0 * row(Type::Body) + legend + 52.0 + 2.0 * gap;
    let map_w = if has_map(game, el) { wide * 0.44 } else { 0.0 };
    ui.horizontal_top(|ui| {
        if map_w > 0.0 {
            ui.allocate_ui(Vec2::new(map_w, body_h), |ui| {
                ui.vertical(|ui| {
                    let declared = night.declared(&steps);
                    let counting = match night.phase {
                        Phase::Declaring(k) => steps[k].region,
                        _ => None,
                    };
                    let pulse = (0.5 + 0.5 * (night.t * 5.0).sin()) as f32;
                    let max = Vec2::new(map_w, (body_h - under_map - 8.0 - gap).min(map_w * 0.6));
                    skip |= draw_map(ui, game, el, &declared, counting, pulse, max);
                    ui.add_space(8.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            skip |= draw_swingometer(ui, game, el, count, night.progress);
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| tally(ui, game, el, count, &declared));
                    });
                });
            });
            ui.add_space(20.0);
        }
        ui.vertical(|ui| {
            let max = ((body_h - around_chamber) * 2.0).max(120.0);
            skip |= seat_chart(ui, game, el, count, &night.seats, night.done(), max);
        });
    });
    if night.done() {
        ui.add_space(WORDS_GAP);
        for w in words {
            ui.label(RichText::new(w).ty(Type::Body));
        }
        crate::fit::note("election-night", ui.min_rect().bottom() - full.bottom());
    }

    // Until the verdict, how to skip; the way on is on the verdict.
    if !night.done() {
        let bottom = egui::Rect::from_min_max(
            egui::pos2(full.left(), full.bottom() - 30.0),
            full.right_bottom(),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bottom), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(lang::fill(
                        "election.skip",
                        &[("key", &crate::pad::go_on_key(ui.ctx()))],
                    ))
                    .ty(Type::Caption)
                    .color(palette().muted),
                );
            });
        });
    }

    if skip && !night.done() {
        night_time(ui.ctx(), term, total, true);
    }
    go_on && night.done()
}

/// What the result means and whose vote moved, for under the verdict.
fn explanation(game: &Game, el: &ElectionResult, count: &Count) -> Vec<String> {
    let mut lines = count.explain(&game.content);
    // A hung parliament: who could join you is the next screen's business.
    let hung = game.forming_government().is_some_and(|c| c == count);
    if hung {
        lines.truncate(1);
    }
    lines.extend(game.explain_moves(el));
    if hung {
        lines.push(lang::t("election.hung").into());
    }
    lines
}

/// Title, studio clock and the line of the moment: the polls closing, who
/// is declaring, how close your side is to the majority, or the verdict
/// with the way on. Returns true when the way on is clicked.
fn header(
    ui: &mut egui::Ui,
    game: &Game,
    el: &ElectionResult,
    count: &Count,
    night: &Night,
    steps: &[Step],
    ending: bool,
) -> bool {
    let mut go_on = false;
    let world = &game.content.world;
    let place = world
        .game
        .country
        .trim_start_matches("the ") // lang-ok: as the content names the country
        .trim_start_matches("Republic of "); // lang-ok: as the content names the country
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang::fill(
                "election.title",
                &[("country", &place.to_uppercase())],
            ))
            .ty(Type::Title)
            .color(palette().gold),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(night.clock())
                    .ty(Type::Heading)
                    .color(palette().parchment),
            );
            ui.label(crate::style::section_text(lang::t("election.night")));
        });
    });

    let govt: u32 = count
        .parties
        .iter()
        .zip(&night.seats)
        .filter(|(p, _)| on_side(count, p, false))
        .map(|(_, s)| *s)
        .sum();
    let declared: u32 = night.seats.iter().sum();
    let left = count.total_seats - declared.min(count.total_seats);
    let region_name = |k: usize| -> String {
        steps[k]
            .region
            .map(|r| world.election.regions[r].name.clone())
            .unwrap_or_else(|| lang::t("election.whole_country").into())
    };
    let (text, color) = match night.phase {
        Phase::Intro => (
            lang::t("election.now.closed").to_string(),
            palette().parchment,
        ),
        _ if night.done() => verdict(game, count),
        Phase::Hold => (lang::t("election.now.all_in").to_string(), palette().gold),
        _ if govt >= count.majority => (
            lang::fill(
                "election.now.majority",
                &[("needed", &count.majority), ("left", &left)],
            ),
            palette().good,
        ),
        _ if govt + left < count.majority => (
            lang::fill(
                "election.now.lost",
                &[("left", &left), ("needed", &count.majority)],
            ),
            palette().bad,
        ),
        Phase::Waiting(k) if k + 1 == steps.len() && k > 0 => (
            lang::fill(
                "election.now.last",
                &[
                    ("region", &region_name(k)),
                    ("more", &(count.majority - govt)),
                    ("left", &left),
                ],
            ),
            palette().gold,
        ),
        Phase::Waiting(k) => (
            lang::fill("election.now.waiting", &[("region", &region_name(k))]),
            palette().parchment,
        ),
        Phase::Declaring(k) => (
            lang::fill(
                "election.now.declaring",
                &[
                    ("region", &region_name(k)),
                    ("seats", &govt),
                    ("needed", &count.majority),
                ],
            ),
            palette().parchment,
        ),
        Phase::Verdict => verdict(game, count),
    };
    // The verdict lands as a stamp; the rest is the running caption.
    if night.done() {
        ui.add_space(4.0);
        Pixel::new(Kind::Panel)
            .fill(palette().card)
            .margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    // Long coalitions take the smaller size, beside the button.
                    let size = if text.len() > 40 {
                        Type::Heading
                    } else {
                        Type::Title
                    };
                    ui.label(RichText::new(text).ty(size).color(color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if ending {
                            lang::t("election.verdict")
                        } else {
                            lang::t("election.back")
                        };
                        let enter = crate::pad::prompt(ui.ctx(), crate::pad::Prompt::Confirm);
                        go_on = big_button(ui, &format!("{label} ({enter})")).clicked();
                    });
                });
            });
    } else {
        let blink =
            matches!(night.phase, Phase::Intro | Phase::Hold) && (night.t * 2.0).fract() < 0.5;
        let color = if blink {
            color.gamma_multiply(0.6)
        } else {
            color
        };
        ui.label(RichText::new(text).ty(Type::Heading).color(color));
        let latest = match night.phase {
            Phase::Waiting(k) | Phase::Declaring(k) if k > 0 => Some(k - 1),
            _ => None,
        };
        if let Some(r) = latest.and_then(|k| steps[k].region) {
            let w = el.regions[r].winner();
            ui.horizontal(|ui| {
                let (sw, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().rect_filled(sw, 1.0, party_colour(w));
                ui.label(
                    RichText::new(lang::fill(
                        "election.last_declared",
                        &[
                            ("region", &world.election.regions[r].name),
                            ("party", &party_name(game, w)),
                        ],
                    ))
                    .ty(Type::Body)
                    .color(palette().muted),
                );
            });
        }
    }
    go_on
}

/// The night's headline: the verdict, in the colour of the result.
fn verdict(game: &Game, count: &Count) -> (String, Color32) {
    let names: Vec<&str> = count
        .parties
        .iter()
        .filter(|p| count.coalition.contains(&p.id))
        .map(|p| p.name.as_str())
        .collect();
    let party = &game.content.world.election.party;
    // Waiting for you to form a government: no verdict yet.
    if game.forming_government().is_some_and(|c| c == count) {
        (
            lang::fill("election.result.hung", &[("party", &party)]),
            palette().gold,
        )
    } else if !count.won {
        (
            lang::fill("election.result.lost", &[("party", &party)]),
            palette().bad,
        )
    } else if names.is_empty() {
        (
            lang::fill("election.result.won", &[("party", &party)]),
            palette().good,
        )
    } else {
        (
            lang::fill(
                "election.result.coalition",
                &[("parties", &names.join(lang::t("common.and_between")))],
            ),
            palette().good,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_runs_through_the_night() {
        let n = |t: f64| Night {
            phase: Phase::Intro,
            seats: vec![],
            progress: 0.0,
            t,
            total: 60.0,
        };
        assert_eq!(n(0.0).clock(), "10:00 pm");
        assert_eq!(n(20.0).clock(), "12:00 am");
        assert_eq!(n(60.0).clock(), "4:00 am");
    }

    #[test]
    fn a_second_game_plays_its_election_night_from_the_start() {
        let ctx = egui::Context::default();
        let at = |time: f64, term: u32, skip: bool| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut t = None;
            let mut out = ctx.run_ui(input, |ui| {
                t = Some(night_time(ui.ctx(), term, 60.0, skip));
            });
            out.textures_delta.clear();
            t.expect("the frame ran")
        };
        // The first game's night runs on the clock and ends on the verdict.
        assert_eq!(at(100.0, 1, false), 0.0);
        assert_eq!(at(110.0, 1, false), 10.0);
        assert_eq!(at(111.0, 1, true), 60.0);
        assert_eq!(at(112.0, 1, false), 60.0);
        // Same sitting, same term, another game: the count starts again.
        crate::memory::new_game(&ctx);
        assert_eq!(at(500.0, 1, false), 0.0);
        assert_eq!(at(505.0, 1, false), 5.0);
        // So does the next election in that game.
        assert_eq!(at(900.0, 2, false), 0.0);
    }

    #[test]
    fn seats_come_in_by_region_and_end_on_the_national_count() {
        use sim::election::{PartyResult, RegionResult};
        let party = |id: &str, seats: u32| PartyResult {
            id: id.into(),
            name: id.into(),
            votes: 0.0,
            seats,
            willing: false,
            mood: 0.0,
        };
        let count = Count {
            parties: vec![party(sim::election::YOUR_PARTY, 80), party("b", 71)],
            total_seats: 151,
            majority: 76,
            coalition: vec![],
            won: true,
            costliest: vec![],
        };
        let region = |size: f32, ours: f32| RegionResult {
            id: String::new(),
            size,
            votes: vec![ours, 100.0 - ours],
        };
        let el = ElectionResult {
            term: 1,
            share: 50.0,
            won: true,
            breakdown: Default::default(),
            count: Some(count.clone()),
            regions: vec![region(20.0, 70.0), region(80.0, 45.0)],
            groups: vec![],
            hung: false,
        };
        let steps: Vec<Step> = [0, 1]
            .into_iter()
            .map(|r| Step {
                region: Some(r),
                gap: GAP,
                declare: MIN_DECLARE,
            })
            .collect();
        let mut last = vec![0, 0];
        for k in 0..=steps.len() {
            let s = seats_after(&el, &count, &steps, k);
            assert!(s.iter().zip(&last).all(|(a, b)| a >= b), "never goes back");
            last = s;
        }
        assert_eq!(last, vec![80, 71]);
        // The first region leans your way, so you lead after it.
        let first = seats_after(&el, &count, &steps, 1);
        assert!(first[0] > first[1], "{first:?}");
        // The night ends on the verdict with every seat in.
        let end = Night::at(length(&steps), &el, &count, &steps);
        assert!(end.done());
        assert_eq!(end.seats, vec![80, 71]);
        let start = Night::at(0.0, &el, &count, &steps);
        assert_eq!(start.phase, Phase::Intro);
        assert_eq!(start.seats, vec![0, 0]);
    }

    #[test]
    fn suspense_order_keeps_the_majority_open_late() {
        use sim::election::{PartyResult, RegionResult};
        let party = |id: &str, seats: u32| PartyResult {
            id: id.into(),
            name: id.into(),
            votes: 0.0,
            seats,
            willing: false,
            mood: 0.0,
        };
        let count = Count {
            parties: vec![party(sim::election::YOUR_PARTY, 82), party("b", 69)],
            total_seats: 151,
            majority: 76,
            coalition: vec![],
            won: true,
            costliest: vec![],
        };
        let region = |size: f32, ours: f32| RegionResult {
            id: String::new(),
            size,
            votes: vec![ours, 100.0 - ours],
        };
        let el = ElectionResult {
            term: 1,
            share: 54.0,
            won: true,
            breakdown: Default::default(),
            count: Some(count.clone()),
            regions: vec![
                region(30.0, 65.0),
                region(10.0, 40.0),
                region(25.0, 55.0),
                region(20.0, 35.0),
                region(15.0, 70.0),
            ],
            groups: vec![],
            hung: false,
        };
        let order = suspense_order(&el, &count);
        assert_eq!(order, suspense_order(&el, &count), "same every time");
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4]);
        // You trail first, and the majority is only won with the last region.
        let steps: Vec<Step> = order
            .iter()
            .map(|&r| Step {
                region: Some(r),
                gap: GAP,
                declare: MIN_DECLARE,
            })
            .collect();
        let first = seats_after(&el, &count, &steps, 1);
        assert!(first[0] < first[1], "{order:?}: {first:?}");
        let before_last = seats_after(&el, &count, &steps, 4);
        assert!(before_last[0] < count.majority, "{before_last:?}");
        assert_eq!(seats_after(&el, &count, &steps, 5), vec![82, 69]);
    }

    #[test]
    fn a_region_declares_its_seats_mixed() {
        let order = seat_order(&[6, 3, 0, 2], 2, 1);
        assert_eq!(order.len(), 11);
        for (p, n) in [(0, 6), (1, 3), (3, 2)] {
            assert_eq!(order.iter().filter(|&&q| q == p).count(), n);
        }
        // Not party by party: the first seats are not all one party's.
        assert!(order[..4].iter().any(|&p| p != 0), "{order:?}");
        assert_eq!(order, seat_order(&[6, 3, 0, 2], 2, 1));
    }
}
