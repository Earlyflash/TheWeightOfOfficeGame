//! Left panel: nation stats, faction approval, cabinet confidence.

use super::danger::{danger_note, danger_outline};
use super::gauges::{GAUGE, gauge};
use super::icons::{self, Icon};
use super::ministry::card_name;
use super::trend::trend_row;
use super::voters::{Slice, voter_donut};
use super::{Band, in_danger, meter_bar, meter_fill, meter_reading, meter_tip, short_role};
use crate::fit::ShowFit;
use crate::lang;
use crate::style::palette;
use crate::style::{Type, TypeExt};
use eframe::egui::{self, Align, Align2, Layout, Pos2, Rect, RichText, Sense, Vec2};
use sim::Game;
use sim::content::{CABINET_BANDS, FACTION_BANDS, STAT_BANDS, band_index};

/// Below this panel height, in points, the dial gauges pack closer (#173).
/// 1280x720 at 150% zoom is under it; 1280x800 and 1920x1080 are not.
const PACK_BELOW: f32 = 700.0;
/// Below this height (1280x800 too) the last rows close up when a
/// resignation warning joins them.
const SNUG_BELOW: f32 = 760.0;
/// The gap between dial rows and their trend rows when packed.
const PACKED_SPACING: f32 = 0.0;
/// How far the packed trend row rises into the foot of its gauge, which
/// is empty below the meter's name.
const PACKED_TUCK: f32 = 4.0;

/// The panel height, in points, that the dials need beside one minister's
/// warning, and what each further warning (or a faction's bar, which joins
/// the panel with its warning) adds. On a shorter panel the dials
/// fold to slim rows while a warning shows, so the words fit (#528).
const DIALS_WITH_WARNING: f32 = 820.0;
const PER_WARNING: f32 = 110.0;
/// The same with a larger reading font or more line spacing.
const DIALS_WITH_WARNING_LARGE: f32 = 930.0;
const PER_WARNING_LARGE: f32 = 150.0;
/// How much less room the classic layout's bars need than the dials.
const CLASSIC_SPARE: f32 = 105.0;

/// Whether the dials fold to slim rows to make room for `warnings` ministers'
/// warnings and warned factions' bars on a panel `height` points tall.
fn fold_dials(height: f32, warnings: usize, large_text: bool) -> bool {
    let (one, more) = if large_text {
        (DIALS_WITH_WARNING_LARGE, PER_WARNING_LARGE)
    } else {
        (DIALS_WITH_WARNING, PER_WARNING)
    };
    warnings > 0 && height < one + more * (warnings - 1) as f32
}

/// Height of one slim row, at the least: the voters' legend rows match it.
const SLIM_ROW: f32 = 16.0;
/// Width of the trend mark beside a faction's name in the open list.
const TREND: f32 = 64.0;

/// The two lists in this panel that open and close. Only one is open at a
/// time, and while it is the dials and the voter ring fold to slim rows, so
/// the whole list fits without scrolling (#481).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MeterList {
    Factions,
    Cabinet,
}

impl MeterList {
    /// `--meters factions|cabinet`, for screenshots.
    pub(crate) fn parse(s: &str) -> Option<MeterList> {
        match s {
            "factions" => Some(MeterList::Factions),
            "cabinet" => Some(MeterList::Cabinet),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            MeterList::Factions => lang::t("meters.factions.title"),
            MeterList::Cabinet => lang::t("meters.cabinet.title"),
        }
    }

    /// What is open after a click on this list's heading.
    fn toggled(self, open: Option<MeterList>) -> Option<MeterList> {
        (open != Some(self)).then_some(self)
    }

    fn id() -> egui::Id {
        egui::Id::unique("meter_list_open")
    }

    /// Opens this list (or with `None` shuts both) from the next frame.
    pub(crate) fn set_open(ctx: &egui::Context, open: Option<MeterList>) {
        crate::memory::sitting(ctx).set(Self::id(), open);
    }

    fn open(ctx: &egui::Context) -> Option<MeterList> {
        crate::memory::sitting(ctx).get(Self::id()).flatten()
    }
}

/// What the player asked for from this panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetersAsk {
    /// Ring the pollsters.
    Phone,
    /// Read the statistics bureau's bulletin (#241).
    Bulletin,
    /// See the voters' mood region by region (#234).
    Moods,
}

/// Returns what the player asked for, if anything.
///
/// Kept short on purpose (playtesters found the sides overwhelming): the
/// nation's stats are always shown; factions and the cabinet sit in
/// sections that start closed, and while closed list only the meters close
/// to trouble. Every bar's tooltip says what it does to the game, and under
/// each nation and faction meter a trend row shows where it is heading. Outside
/// the classic layout the nation's stats are dial gauges, two to a row, and
/// the factions are a donut sliced by share of the vote (#71). While a
/// section is open, or a minister's warning needs the room, the stats are one
/// slim row each. Beside the game-over card (`over`) nobody is left to resign,
/// so the resignation warning and limit give way to how many did (#668).
pub(crate) fn meters_panel(
    ui: &mut egui::Ui,
    game: &Game,
    hidden: bool,
    classic: bool,
    briefed: bool,
    over: bool,
) -> Option<MetersAsk> {
    let content = &game.content;
    // With "Ministers brief the numbers" on, every meter shows what its
    // minister told you this quarter, and its tooltip says who told you.
    let shown = |id: &str| {
        if briefed {
            game.reported(id)
        } else {
            game.value(id)
        }
    };
    let told_by = |id: &str| match game.briefed(id).filter(|_| briefed) {
        Some(b) => lang::fill(
            "meters.briefed_by",
            &[
                ("name", &game.minister_name(&b.advisor)),
                (
                    "role",
                    &game
                        .briefer_of(id)
                        .map(|a| short_role(&a.role))
                        .unwrap_or_default(),
                ),
            ],
        ),
        None => String::new(),
    };
    let mut phone = false;
    let mut bulletin = false;
    let mut moods = false;
    // On short panels (150% zoom) the dial rows pack closer so the whole
    // panel fits without scrolling (#173).
    let packed = !classic && ui.available_height() < PACK_BELOW;
    let snug = !classic && ui.available_height() < SNUG_BELOW;
    let loose = crate::style::line_spacing() != crate::style::LineSpacing::Normal;
    // An open list's rows close up on a short panel or with spaced-out
    // text, and further with both.
    let short = ui.available_height() < PACK_BELOW;
    let row_gap = match (short, loose) {
        (false, false) => 8.0,
        (true, true) => 0.0,
        _ => 3.0,
    };
    let danger = game.meters_in_danger();
    let large = crate::style::large_text();
    // These get a row of their own under the closed list.
    let uneasy =
        |f: &sim::MeterDef| in_danger(game.value(&f.id), f.fail_below) || game.in_danger(&f.id);
    let rows = content.world.factions.iter().filter(|f| uneasy(f)).count();
    // The classic layout's bars are shorter than the dials.
    let spare = if classic && !large {
        CLASSIC_SPARE
    } else {
        0.0
    };
    let height = ui.available_height() + spare;
    let folded = fold_dials(height, danger.len() + rows, large);
    egui::ScrollArea::vertical().show_fit(ui, "nation-panel", |ui| {
        // The blotter's frame already keeps the heading off its edging.
        if classic {
            ui.add_space(4.0);
        }
        let heading = ui.label(crate::style::section_text(lang::t("meters.title")));
        bulletin = super::bureau::slip(ui, game, heading.rect, briefed);
        ui.add_space(4.0);
        let open = MeterList::open(ui.ctx());
        if open.is_some() || folded {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = if short { 0.0 } else { 4.0 };
                for m in &content.world.stats {
                    let v = shown(&m.id);
                    let band = hidden.then(|| Band::of(m, v, &STAT_BANDS));
                    slim_row(ui, game, m, v, band, &meter_tip(m, &told_by(&m.id)));
                }
            });
        } else if classic {
            for m in &content.world.stats {
                let bar = ui.vertical(|ui| {
                    meter_bar(
                        ui,
                        &m.name,
                        shown(&m.id),
                        m.max,
                        m.fail_below,
                        &meter_tip(m, &told_by(&m.id)),
                        hidden.then(|| Band::of(m, shown(&m.id), &STAT_BANDS)),
                    );
                });
                if game.in_danger(&m.id) {
                    danger_outline(ui, bar.response.rect);
                }
                trend_row(ui, game, m, hidden, ui.available_width());
                ui.add_space(2.0);
            }
        } else {
            let gap = (ui.available_width() - 2.0 * GAUGE.x).max(0.0);
            let spacing = ui.spacing().item_spacing.y;
            if packed {
                ui.spacing_mut().item_spacing.y = PACKED_SPACING;
            }
            for row in content.world.stats.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    // A lone gauge on the last row sits in the middle.
                    if row.len() == 1 {
                        ui.add_space((ui.available_width() - GAUGE.x) / 2.0);
                    }
                    for m in row {
                        let v = shown(&m.id);
                        let dial = gauge(
                            ui,
                            &m.name,
                            v,
                            m.max,
                            m.fail_below,
                            hidden.then(|| Band::of(m, v, &STAT_BANDS)),
                        );
                        if game.in_danger(&m.id) {
                            danger_outline(ui, dial.rect);
                        }
                        dial.on_hover_text(meter_tip(m, &told_by(&m.id)));
                    }
                });
                // Packed, the trend row tucks into the empty strip at the
                // foot of the gauge, under its name.
                if packed {
                    ui.add_space(-PACKED_TUCK);
                }
                // Where each dial is heading, under it.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if row.len() == 1 {
                        ui.add_space((ui.available_width() - GAUGE.x) / 2.0);
                    }
                    for m in row {
                        trend_row(ui, game, m, hidden, GAUGE.x);
                    }
                });
                if !packed {
                    ui.add_space(2.0);
                }
            }
            ui.spacing_mut().item_spacing.y = spacing;
        }
        // A minister warns about each meter one bad decision from the line.
        // With a list open, its slim row carries the warning sign instead.
        if open.is_none() && !danger.is_empty() {
            ui.add_space(4.0);
            // On a folded panel, several at once keep to their first
            // sentence, and so does a faction's in large text: its own row
            // joins the panel too.
            let brief = folded && (danger.len() > 1 || (large && rows > 0));
            for m in &danger {
                danger_note(ui, game, m, brief);
            }
        }
        ui.add_space(if packed { 0.0 } else { 8.0 });
        let total: f32 = content.world.factions.iter().map(|f| f.weight).sum();
        let faction_tip = |f: &sim::MeterDef| {
            let share = f.weight / total * 100.0;
            let stake = if f.votes() {
                lang::fill(
                    "meters.factions.share_about",
                    &[("share", &format!("{share:.0}"))],
                )
            } else {
                // An institution, like the military.
                lang::t("meters.factions.no_votes_about").to_string()
            };
            meter_tip(f, format!("{stake} {}", told_by(&f.id)).trim_end())
        };
        let faction = |ui: &mut egui::Ui, f: &sim::MeterDef| {
            let share = match f.votes() {
                true => lang::fill(
                    "meters.factions.share",
                    &[("share", &format!("{:.0}", f.weight / total * 100.0))],
                ),
                false => lang::t("meters.factions.no_votes").into(),
            };
            let bar = ui.vertical(|ui| {
                meter_bar(
                    ui,
                    &format!("{}  ({share})", f.name),
                    shown(&f.id),
                    f.max,
                    f.fail_below,
                    &faction_tip(f),
                    hidden.then(|| Band::of(f, shown(&f.id), &FACTION_BANDS)),
                )
            });
            if game.in_danger(&f.id) {
                danger_outline(ui, bar.response.rect);
            }
            trend_row(ui, game, f, hidden, ui.available_width());
            ui.add_space(2.0);
        };
        // Outside the classic layout, who your voters are and how each
        // faction feels, at a glance: a donut sliced by share of the vote.
        if !classic && open.is_none() {
            let heading = ui.label(crate::style::section_text(lang::t(
                "meters.factions.voters",
            )));
            moods = super::mood_grid::slip(ui, game, heading.rect);
            ui.add_space(4.0);
            let slices: Vec<Slice> = content
                .world
                .factions
                .iter()
                .map(|f| Slice {
                    name: &f.name,
                    weight: f.weight,
                    value: shown(&f.id),
                    max: f.max,
                    fail: f.fail_below,
                    band: hidden.then(|| Band::of(f, shown(&f.id), &FACTION_BANDS)),
                    tip: faction_tip(f),
                })
                .collect();
            voter_donut(ui, &slices);
            ui.add_space(if packed { 0.0 } else { 6.0 });
        }
        let heading = collapsible(ui, MeterList::Factions, open, |ui| {
            for f in &content.world.factions {
                let share = match f.votes() {
                    true => format!("{:.0}%", f.weight / total * 100.0),
                    false => lang::t("meters.factions.no_votes").into(),
                };
                let row = ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let names = [format!("{} ({share})", f.name)];
                        let room = ui.available_width() - TREND - ui.spacing().item_spacing.x;
                        list_name(ui, &names, &f.name, room);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            trend_row(ui, game, f, hidden, TREND);
                        });
                    });
                    meter_fill(
                        ui,
                        &f.name,
                        shown(&f.id),
                        f.max,
                        f.fail_below,
                        &faction_tip(f),
                        hidden.then(|| Band::of(f, shown(&f.id), &FACTION_BANDS)),
                    );
                });
                if game.in_danger(&f.id) {
                    danger_outline(ui, row.response.rect);
                }
                ui.add_space(row_gap);
            }
        });
        // Without the ring, its heading's slip has no home: a badge here.
        if classic || open.is_some() {
            moods = super::mood_grid::badge_button(ui, game, heading);
        }
        if open != Some(MeterList::Factions) {
            for f in &content.world.factions {
                if !uneasy(f) {
                    continue;
                }
                if open.is_some() || folded {
                    let v = shown(&f.id);
                    let band = hidden.then(|| Band::of(f, v, &FACTION_BANDS));
                    slim_row(ui, game, f, v, band, &faction_tip(f));
                } else {
                    faction(ui, f);
                }
            }
        }
        let cab = &content.world.cabinet;
        let shaky: Vec<&str> = content
            .world
            .advisors
            .iter()
            .filter(|a| {
                !over
                    && game.in_cabinet(&a.id)
                    && in_danger(game.confidence(&a.id), Some(cab.resign_below))
            })
            .map(|a| game.minister_name(&a.id))
            .collect();
        if snug && !shaky.is_empty() && open != Some(MeterList::Cabinet) {
            ui.spacing_mut().item_spacing.y = 2.0;
        }
        // The polls live on the phone on your desk; this is the same line
        // for players who don't spot it, and the only line in the classic
        // layout, which has no desk.
        // Not once the game is over: there is no next decision to poll for,
        // and the panel needs the line for its last rows (#289).
        // Nor with the cabinet open, which needs the room: polls are about
        // the factions, and the phone is still on the desk.
        let polls = classic || (hidden && open != Some(MeterList::Cabinet));
        if polls && !content.world.polls.tiers.is_empty() && !game.is_over() {
            // A short panel needs every point when a resignation warning
            // joins the last rows, or with relaxed or wide line spacing.
            let full = packed && (loose || !shaky.is_empty());
            ui.add_space(if full { 0.0 } else { 4.0 });
            phone = ui
                .add(crate::style::button(lang::t("meters.factions.poll")))
                .on_hover_text(lang::t("meters.factions.poll_hint"))
                .clicked();
        }
        let minister = |ui: &mut egui::Ui, a: &sim::content::AdvisorDef, row: RowName| {
            let row = row.text(game.minister_name(&a.id), &a.role);
            ui.add(egui::Label::new(RichText::new(row).ty(Type::Small)).extend());
            meter_fill(
                ui,
                &a.id,
                game.confidence(&a.id),
                100,
                Some(cab.resign_below),
                &if over {
                    lang::fill("meters.cabinet.at_the_end", &[("role", &a.role)])
                } else {
                    lang::fill(
                        "meters.cabinet.about",
                        &[
                            ("role", &a.role),
                            ("limit", &cab.resign_below),
                            ("most", &cab.max_resignations),
                        ],
                    )
                },
                hidden.then(|| {
                    let index = band_index(
                        game.confidence(&a.id),
                        cab.resign_below,
                        100,
                        CABINET_BANDS.len(),
                    );
                    Band {
                        word: CABINET_BANDS[index],
                        index,
                        count: CABINET_BANDS.len(),
                    }
                }),
            );
        };
        collapsible(ui, MeterList::Cabinet, open, |ui| {
            // Every row names its minister the same way, in the longest form
            // that keeps them all on one line (#505).
            let room = ui.available_width();
            let row = RowName::fitting(|row| {
                let seated = content
                    .world
                    .advisors
                    .iter()
                    .filter(|a| game.in_cabinet(&a.id));
                seated
                    .map(|a| row.text(game.minister_name(&a.id), &a.role))
                    .all(|text| line_width(ui, &text) <= room)
            });
            for a in &content.world.advisors {
                if game.in_cabinet(&a.id) {
                    minister(ui, a, row);
                    ui.add_space(row_gap);
                } else {
                    ui.label(
                        RichText::new(lang::fill(
                            "meters.cabinet.resigned",
                            &[("name", &game.minister_name(&a.id))],
                        ))
                        .ty(Type::Small)
                        .strikethrough()
                        .color(palette().muted),
                    );
                    ui.add_space(4.0);
                }
            }
        });
        if open != Some(MeterList::Cabinet) {
            // Folded away, the ministers near resigning share one warning
            // line rather than a full bar each, so the panel still fits (#173).
            if let Some((last, rest)) = shaky.split_last() {
                let names = if rest.is_empty() {
                    last.to_string()
                } else {
                    lang::fill(
                        "common.and",
                        &[("others", &rest.join(", ")), ("last", &last)],
                    )
                };
                // The pixel line is taller than a caption, so on a short
                // panel the lines below it close up to keep it fitting.
                if packed && loose {
                    ui.spacing_mut().item_spacing.y = 0.0;
                }
                // A warning, so in the pixel lettering of the panel's
                // headings rather than the captions' reading font (v0.0.6
                // tester report). One line: a surname, or a count.
                ui.label(
                    RichText::new(resign_warning(&shaky))
                        .ty(Type::Label)
                        .color(palette().bad),
                )
                .on_hover_text(if rest.is_empty() {
                    lang::fill("meters.cabinet.shaky_one", &[("name", &names)])
                } else {
                    lang::fill("meters.cabinet.shaky_many", &[("names", &names)])
                });
            }
        }
        let (most, so_far) = (cab.max_resignations, game.state.resigned.len());
        if over {
            if let Some(line) = resigned_in_all(so_far) {
                ui.label(RichText::new(line).ty(Type::Caption).color(palette().muted));
            }
        } else {
            let fits = |s: &str| {
                let font = Type::Caption.font();
                ui.painter()
                    .layout_no_wrap(s.to_owned(), font, palette().muted)
                    .size()
                    .x
                    <= ui.available_width()
            };
            ui.label(
                RichText::new(resign_limit(most, so_far, fits))
                    .ty(Type::Caption)
                    .color(if game.state.resigned.is_empty() {
                        palette().muted
                    } else {
                        palette().bad
                    }),
            )
            .on_hover_text(lang::fill(
                "meters.limit.hint",
                &[("most", &most), ("so_far", &so_far)],
            ));
        }
        if !game.state.history.is_empty() {
            ui.label(
                RichText::new(lang::fill("meters.lean", &[("lean", &game.lean_label())]))
                    .ty(Type::Caption)
                    .color(palette().muted),
            )
            .on_hover_text(lang::t("meters.lean_hint"));
        }
    });
    if moods {
        Some(MetersAsk::Moods)
    } else if bulletin {
        Some(MetersAsk::Bulletin)
    } else {
        phone.then_some(MetersAsk::Phone)
    }
}

/// How many resignations bring the government down, in the longest wording
/// that `fits` on one line: a large reading font (#289) would otherwise wrap
/// it onto a second line the panel has no room for.
fn resign_limit(most: u32, so_far: usize, fits: impl Fn(&str) -> bool) -> String {
    [
        lang::fill("meters.limit.long", &[("most", &most), ("so_far", &so_far)]),
        lang::fill(
            "meters.limit.short",
            &[("most", &most), ("so_far", &so_far)],
        ),
    ]
    .into_iter()
    .find(|s| fits(s))
    .unwrap_or_else(|| {
        lang::fill(
            "meters.limit.shortest",
            &[("so_far", &so_far), ("most", &most)],
        )
    })
}

/// How many ministers resigned, once the game is over: a fact, not a count
/// towards a fall. Nothing when nobody did.
fn resigned_in_all(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some(lang::t("meters.limit.in_all_one").into()),
        many => Some(lang::fill("meters.limit.in_all", &[("n", &many)])),
    }
}

fn surname(name: &str) -> &str {
    name.rsplit(' ').next().unwrap_or(name)
}

/// How the open cabinet list names its ministers, longest first. The
/// department is the short one from the desk's name cards; the bar's tooltip
/// has the full title.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RowName {
    FullAndDepartment,
    SurnameAndDepartment,
    Full,
}

impl RowName {
    /// The longest form that `fits` on every row.
    fn fitting(fits: impl Fn(RowName) -> bool) -> RowName {
        [RowName::FullAndDepartment, RowName::SurnameAndDepartment]
            .into_iter()
            .find(|row| fits(*row))
            .unwrap_or(RowName::Full)
    }

    fn text(self, name: &str, role: &str) -> String {
        match self {
            RowName::FullAndDepartment => format!("{name} · {}", card_name(role)),
            RowName::SurnameAndDepartment => format!("{} · {}", surname(name), card_name(role)),
            RowName::Full => name.to_string(),
        }
    }
}

/// How wide a list's row text is on one line.
fn line_width(ui: &egui::Ui, text: &str) -> f32 {
    let (font, color) = (Type::Small.font(), palette().text);
    let line = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    line.size().x
}

/// The name over a bar in an open list, in the longest of `wordings` that
/// stays on one line `room` wide, or else `shortest`. The bar's tooltip
/// always has the rest.
fn list_name(ui: &mut egui::Ui, wordings: &[String], shortest: &str, room: f32) {
    let text = wordings
        .iter()
        .map(String::as_str)
        .find(|s| line_width(ui, s) <= room)
        .unwrap_or(shortest);
    ui.add(egui::Label::new(RichText::new(text).ty(Type::Small)).extend());
}

/// The folded cabinet panel's one-line warning, in capitals for the pixel
/// font: one minister by surname, several by count, so it never wraps.
fn resign_warning(names: &[&str]) -> String {
    match names {
        [one] => lang::fill("meters.cabinet.may_resign", &[("name", &surname(one))]),
        many => lang::fill("meters.cabinet.many_may_resign", &[("n", &many.len())]),
    }
    .to_uppercase()
}

/// A list's heading, which opens and closes it (closed at first). Opening
/// one shuts the other. Returns where the heading is.
fn collapsible(
    ui: &mut egui::Ui,
    list: MeterList,
    open: Option<MeterList>,
    add: impl FnOnce(&mut egui::Ui),
) -> Rect {
    // The heading can be a little wider than the panel's room; the list
    // under it keeps to the room.
    let width = ui.available_width();
    let header = egui::CollapsingHeader::new(crate::style::section_text(list.title()))
        .open(Some(open == Some(list)))
        .icon(icons::fold_icon)
        .show_unindented(ui, |ui| {
            ui.set_width(width);
            // A name sits close on its bar; the gap goes between rows.
            ui.spacing_mut().item_spacing.y = 2.0;
            add(ui);
        })
        .header_response;
    if header.clicked() {
        MeterList::set_open(ui.ctx(), list.toggled(open));
        ui.ctx().request_repaint();
    }
    header.rect
}

/// One meter on one line while a list is open: a swatch in its reading's
/// colour (a warning sign when one bad decision could end you), its name,
/// and its reading on the right.
fn slim_row(
    ui: &mut egui::Ui,
    game: &Game,
    m: &sim::MeterDef,
    value: i32,
    band: Option<Band>,
    tip: &str,
) {
    let (_, reading, color) = meter_reading(value, m.max, m.fail_below, band.as_ref());
    let danger = game.in_danger(&m.id);
    let size = Vec2::new(ui.available_width(), SLIM_ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let line = format!("{}: {reading}", m.name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &line));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let mid = rect.center().y;
        let mark = Rect::from_center_size(Pos2::new(rect.min.x + 6.0, mid), Vec2::splat(8.0));
        if danger {
            let ppp = ui.ctx().pixels_per_point();
            let px = icons::icon_px(12.0, ppp);
            let half = icons::ICON as f32 * px / 2.0;
            let at = mark.center() - Vec2::splat(half);
            icons::paint_icon(painter, Icon::Warn, palette().bad, at, px, ppp);
        } else {
            painter.rect_filled(mark, 0.0, color);
        }
        let font = Type::Caption.font();
        let left = Pos2::new(rect.min.x + 16.0, mid);
        painter.text(
            left,
            Align2::LEFT_CENTER,
            &m.name,
            font.clone(),
            palette().text,
        );
        let right = Pos2::new(rect.max.x - 2.0, mid);
        painter.text(right, Align2::RIGHT_CENTER, reading, font, color);
    }
    response.on_hover_text(if danger {
        lang::fill("meters.danger_hint", &[("tip", &tip)])
    } else {
        tip.to_owned()
    });
}

#[cfg(test)]
mod tests {
    use super::{MeterList, RowName, fold_dials, resign_limit, resign_warning, resigned_in_all};

    #[test]
    fn cabinet_rows_all_take_the_longest_form_that_fits() {
        use RowName::{Full, FullAndDepartment, SurnameAndDepartment};
        let wilk = ("Jonas Wilk", "Minister of Agriculture and the Regions");
        let castell = ("Mira Castell", "Foreign Minister");
        let within = |max: usize| {
            RowName::fitting(|row| {
                [wilk, castell]
                    .iter()
                    .all(|(name, role)| row.text(name, role).chars().count() <= max)
            })
        };
        assert_eq!(within(40), FullAndDepartment);
        // Only the Foreign Affairs row is too long, but both switch.
        assert_eq!(within(26), SurnameAndDepartment);
        assert_eq!(within(20), Full);

        let text = |row: RowName, (name, role): (&str, &str)| row.text(name, role);
        assert_eq!(text(FullAndDepartment, wilk), "Jonas Wilk · Agriculture");
        assert_eq!(
            text(FullAndDepartment, castell),
            "Mira Castell · Foreign Affairs"
        );
        assert_eq!(text(SurnameAndDepartment, wilk), "Wilk · Agriculture");
        assert_eq!(text(Full, castell), "Mira Castell");
    }

    #[test]
    fn a_finished_game_only_counts_who_resigned() {
        assert_eq!(resigned_in_all(0), None);
        assert_eq!(resigned_in_all(1).unwrap(), "1 minister resigned");
        assert_eq!(resigned_in_all(3).unwrap(), "3 ministers resigned");
    }

    #[test]
    fn the_dials_fold_only_for_a_warning_on_a_short_panel() {
        assert!(!fold_dials(600.0, 0, true), "no warning, no folding");
        assert!(fold_dials(720.0, 1, false));
        assert!(!fold_dials(1000.0, 1, false));
        // Larger text and further warnings need a taller panel.
        assert!(fold_dials(900.0, 1, true));
        assert!(fold_dials(900.0, 2, false));
    }

    #[test]
    fn opening_one_list_shuts_the_other() {
        use MeterList::{Cabinet, Factions};
        assert_eq!(Factions.toggled(None), Some(Factions));
        assert_eq!(Factions.toggled(Some(Factions)), None);
        assert_eq!(Cabinet.toggled(Some(Factions)), Some(Cabinet));
    }

    #[test]
    fn the_resign_limit_takes_the_longest_wording_that_fits() {
        let all = |_: &str| true;
        assert_eq!(
            resign_limit(3, 1, all),
            "Government falls at 3 resignations (1 so far)"
        );
        let short = |s: &str| s.len() < 40;
        assert_eq!(
            resign_limit(3, 1, short),
            "Falls at 3 resignations (1 so far)"
        );
        assert_eq!(resign_limit(3, 2, |_| false), "Resignations: 2 of 3");
    }

    #[test]
    fn the_resign_warning_stays_short() {
        assert_eq!(resign_warning(&["Ines Moravec"]), "MORAVEC MAY RESIGN");
        assert_eq!(resign_warning(&["Dr. Oskar Lind"]), "LIND MAY RESIGN");
        assert_eq!(resign_warning(&["Amara Vos", "Aldo Fenn"]), "2 MAY RESIGN");
    }
}
