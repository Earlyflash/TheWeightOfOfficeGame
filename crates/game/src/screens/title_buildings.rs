//! The parliament buildings that can stand on the title screen (#199). Each
//! is drawn in code on `title_scene`'s canvas, facing the plaza at dusk, and
//! all are Calder's own: the styles are familiar, the names are not real.
//!
//! The settings pick one, or leave it to chance, with one picked at each
//! launch. Like the rest of the scene, a building is a pure function of time.

use super::title_scene::{self, Canvas, h2, lerp};
use crate::lang;
use crate::style::{art, palette, veil};
use eframe::egui::{CentralPanel, Color32, Frame, Ui, Vec2};
use serde::{Deserialize, Serialize};

/// The middle of the scene, in front of the sun.
const CX: f32 = 160.0;
/// Where walls meet the steps or the embankment.
const FOOT: f32 = 128.0;

/// One of Calder's parliament buildings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Building {
    #[default]
    OldAssembly,
    RiverHall,
    SpirePalace,
    GlassForum,
    HighSenate,
}

impl Building {
    const ALL: [Building; 5] = [
        Building::OldAssembly,
        Building::RiverHall,
        Building::SpirePalace,
        Building::GlassForum,
        Building::HighSenate,
    ];

    /// The building for one launch, from any number that changes between
    /// launches.
    pub(crate) fn pick(seed: u64) -> Building {
        let n = h2(seed as u32, (seed >> 32) as u32) as usize;
        Building::ALL[n % Building::ALL.len()]
    }

    /// Paint the building and its plaza into the whole window, held still.
    pub(crate) fn show(self, ui: &mut Ui) {
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let t = super::title::SHOT_TIME as f32;
            title_scene::draw(ui.painter(), ui.clip_rect(), self, t, Vec2::ZERO);
        });
    }

    pub(super) fn draw(self, c: &Canvas, t: f32) {
        match self {
            Building::OldAssembly => old_assembly(c, t),
            Building::RiverHall => river_hall(c, t),
            Building::SpirePalace => spire_palace(c, t),
            Building::GlassForum => glass_forum(c, t),
            Building::HighSenate => high_senate(c, t),
        }
    }
}

/// The "Title building" setting: one building, or a new one each launch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TitleBuilding {
    #[default]
    Random,
    OldAssembly,
    RiverHall,
    SpirePalace,
    GlassForum,
    HighSenate,
}

impl TitleBuilding {
    pub(crate) const ALL: [TitleBuilding; 6] = [
        TitleBuilding::Random,
        TitleBuilding::OldAssembly,
        TitleBuilding::RiverHall,
        TitleBuilding::SpirePalace,
        TitleBuilding::GlassForum,
        TitleBuilding::HighSenate,
    ];

    pub(crate) fn label(self) -> &'static str {
        lang::t(match self {
            TitleBuilding::Random => "options.building.random",
            TitleBuilding::OldAssembly => "options.building.old_assembly",
            TitleBuilding::RiverHall => "options.building.river_hall",
            TitleBuilding::SpirePalace => "options.building.spire_palace",
            TitleBuilding::GlassForum => "options.building.glass_forum",
            TitleBuilding::HighSenate => "options.building.high_senate",
        })
    }

    /// From its name, with dashes or spaces ("river-hall").
    pub(crate) fn parse(s: &str) -> Option<TitleBuilding> {
        let s = s.replace(['-', ' '], "");
        TitleBuilding::ALL
            .into_iter()
            .find(|b| format!("{b:?}").eq_ignore_ascii_case(&s))
    }

    /// The building to show, given the one drawn for this launch.
    pub(crate) fn resolve(self, launch: Building) -> Building {
        match self {
            TitleBuilding::Random => launch,
            TitleBuilding::OldAssembly => Building::OldAssembly,
            TitleBuilding::RiverHall => Building::RiverHall,
            TitleBuilding::SpirePalace => Building::SpirePalace,
            TitleBuilding::GlassForum => Building::GlassForum,
            TitleBuilding::HighSenate => Building::HighSenate,
        }
    }
}

/// A wall catching the light along its top and left edges, in shade on the
/// right.
fn wall(c: &Canvas, x: f32, y: f32, w: f32, h: f32, col: Color32) {
    c.rect(x, y, w, h, col);
    c.rect(x, y, 1.0, h, art::STONE_LIT);
    c.rect(x + w - 1.0, y, 1.0, h, art::STONE_SHADE);
    c.rect(x, y, w, 1.0, art::STONE_LIT);
}

/// A row of tall windows, a few of them dark; which ones changes slowly.
/// `pointed` ones have a narrow Gothic tip.
#[derive(Clone, Copy)]
struct Windows {
    x: f32,
    y: f32,
    n: u32,
    step: f32,
    size: (f32, f32),
    pointed: bool,
}

impl Windows {
    fn draw(self, c: &Canvas, t: f32) {
        let (w, h) = self.size;
        for i in 0..self.n {
            let x = self.x + i as f32 * self.step;
            let key = h2(i, (self.x * 7.0 + self.y) as u32);
            let on = !h2(key, (t / 4.0) as u32).is_multiple_of(5);
            let col = if on { art::WINDOW_LIT } else { art::STONE_DEEP };
            c.rect(x, self.y, w, h, col);
            if self.pointed {
                let tip = (w - 2.0).max(1.0);
                c.rect(x + ((w - tip) / 2.0).floor(), self.y - 1.0, tip, 1.0, col);
            }
        }
    }
}

/// A steep pointed roof on `base`, `w` wide, one pixel at its tip, with a
/// gold finial. Lit on the left.
fn spire(c: &Canvas, x: f32, base: f32, w: f32, h: f32, roof: Color32, lit: Color32) {
    for row in 0..h as i32 {
        let k = (row as f32 + 1.0) / h;
        let half = (w / 2.0 * k).ceil();
        let y = base - h + row as f32;
        c.rect(x - half, y, half * 2.0, 1.0, roof);
        c.rect(x - half, y, (half * 0.7).ceil(), 1.0, lit);
    }
    c.rect(x - 1.0, base - h - 2.0, 1.0, 2.0, palette().gold);
}

/// A thin stone pinnacle.
fn pinnacle(c: &Canvas, x: f32, base: f32, h: f32) {
    c.rect(x, base - h, 1.0, h, art::STONE_LIT);
    c.rect(x + 1.0, base - h + 2.0, 1.0, h - 2.0, art::STONE_SHADE);
}

/// Three broad steps down to the plaza.
fn steps(c: &Canvas, half: f32) {
    for i in 0..3 {
        let w = (half + i as f32 * 4.0) * 2.0;
        let col = if i % 2 == 0 {
            art::STONE_LIT
        } else {
            art::STONE
        };
        c.rect(CX - w / 2.0, FOOT + i as f32 * 1.4, w, 2.0, col);
    }
}

/// A strip of river along the building's foot, glinting with its lights.
fn river(c: &Canvas, x: f32, w: f32, t: f32) {
    c.rect(x, FOOT, w, 1.0, art::STONE_SHADE);
    c.rect(x, FOOT + 1.0, w, 4.0, art::POOL);
    for i in 0..(w / 6.0) as u32 {
        let drift = ((t * 1.5 + i as f32 * 1.9).sin() * 2.0).round();
        let gx = x + 3.0 + i as f32 * 6.0 + drift;
        let gy = FOOT + 1.0 + (h2(i, 51) % 3) as f32;
        let col = if h2(i, 52).is_multiple_of(3) {
            art::POOL_RIM
        } else {
            veil(art::WINDOW_LIT, 150)
        };
        c.rect(gx, gy, 2.0, 1.0, col);
    }
}

/// The Old Assembly: a copper dome on a drum above a columned portico, with
/// a wing either side.
fn old_assembly(c: &Canvas, t: f32) {
    let stone = art::STONE;
    let lit = art::STONE_LIT;
    let shade = art::STONE_SHADE;
    let deep = art::STONE_DEEP;
    let dome = art::DOME;
    let dome_lit = art::DOME_LIT;
    let warm = art::WINDOW_LIT;
    let cx = 160.0;

    // Wings with rows of lit windows.
    for side in [-1.0f32, 1.0] {
        let x0 = if side < 0.0 { cx - 96.0 } else { cx + 56.0 };
        c.rect(x0, 108.0, 40.0, 20.0, stone);
        c.rect(x0, 106.0, 40.0, 2.0, lit);
        c.rect(x0, 126.0, 40.0, 2.0, shade);
        for row in 0..2 {
            for col in 0..6 {
                let wx = x0 + 3.0 + col as f32 * 6.0;
                let wy = 111.0 + row as f32 * 7.0;
                let on = !h2(col + row * 8 + side as u32, (t / 4.0) as u32).is_multiple_of(4);
                c.rect(wx, wy, 3.0, 4.0, if on { warm } else { deep });
            }
        }
    }

    // Portico: podium, columns, entablature and pediment.
    c.rect(cx - 56.0, 100.0, 112.0, 28.0, deep);
    for i in 0..13 {
        let x = cx - 54.0 + i as f32 * 8.6;
        c.rect(x, 101.0, 4.0, 27.0, stone);
        c.rect(x, 101.0, 1.0, 27.0, lit);
        c.rect(x + 3.0, 101.0, 1.0, 27.0, shade);
    }
    // Lit doorway, breathing slightly.
    let breath = 0.75 + 0.25 * (t * 1.7).sin();
    c.glow(cx, 120.0, 10.0, veil(art::DOOR_GLOW, (40.0 * breath) as u8));
    c.rect(cx - 4.0, 112.0, 8.0, 16.0, warm);
    // Attic behind the pediment: the drum stands on it, so no sky shows
    // between the dome and the sloping roof.
    c.rect(cx - 26.0, 82.0, 52.0, 13.0, shade);
    c.rect(cx - 26.0, 82.0, 52.0, 1.0, stone);
    c.rect(cx - 60.0, 95.0, 120.0, 5.0, lit);
    c.rect(cx - 60.0, 99.0, 120.0, 1.0, shade);
    for row in 0..12 {
        let half = 58.0 - row as f32 * 4.8;
        let y = 94.0 - row as f32;
        c.rect(
            cx - half,
            y,
            half * 2.0,
            1.0,
            if row == 0 { shade } else { stone },
        );
    }

    // Drum and dome.
    c.rect(cx - 22.0, 70.0, 44.0, 13.0, stone);
    for i in 0..7 {
        c.rect(cx - 19.0 + i as f32 * 6.0, 72.0, 2.0, 10.0, lit);
    }
    c.rect(cx - 24.0, 69.0, 48.0, 2.0, lit);
    let r = 22.0;
    for row in 0..r as i32 {
        let dy = r - row as f32 - 0.5;
        let half = (r * r - dy * dy).sqrt().round();
        let y = 69.0 - r + row as f32;
        c.rect(cx - half, y, half * 2.0, 1.0, dome);
        // Highlight on the sun-facing side.
        c.rect(cx - half * 0.55, y, (half * 0.3).max(1.0), 1.0, dome_lit);
    }
    for rib in [-12.0, 0.0, 12.0] {
        c.rect(cx + rib, 52.0, 1.0, 17.0, art::DOME_RIB);
    }
    // Lantern and flagpole.
    c.rect(cx - 3.0, 41.0, 6.0, 7.0, lit);
    c.rect(cx - 2.0, 43.0, 4.0, 3.0, warm);
    c.rect(cx - 4.0, 40.0, 8.0, 1.0, shade);

    // Steps.
    for (i, w) in [124.0, 132.0, 140.0].iter().enumerate() {
        let y = 128.0 + i as f32 * 1.4;
        c.rect(
            cx - w / 2.0,
            y,
            *w,
            2.0,
            if i % 2 == 0 { lit } else { stone },
        );
    }
}

/// The River Hall: a long Gothic hall on the embankment, with a great gable
/// and a clock tower.
fn river_hall(c: &Canvas, t: f32) {
    let (stone, roof, roof_lit) = (art::SANDSTONE, art::SLATE, art::SLATE_LIT);
    let shade = art::STONE_SHADE;

    // The long range under its slate roof.
    for row in 0..10 {
        let inset = 10.0 - row as f32;
        let y = 92.0 + row as f32;
        c.rect(66.0 + inset, y, 134.0 - inset, 1.0, roof);
    }
    for i in 0..13 {
        c.rect(80.0 + i as f32 * 9.0, 93.0, 1.0, 9.0, roof_lit);
    }
    wall(c, 64.0, 102.0, 136.0, FOOT - 102.0, stone);
    c.rect(64.0, 114.0, 136.0, 1.0, shade);
    for (y, h) in [(106.0, 6.0), (118.0, 7.0)] {
        let row = Windows {
            x: 69.0,
            y,
            n: 13,
            step: 10.0,
            size: (4.0, h),
            pointed: true,
        };
        row.draw(c, t);
    }
    // Buttresses run up into pinnacles.
    for i in 0..14 {
        let x = 65.0 + i as f32 * 10.0;
        c.rect(x, 102.0, 1.0, FOOT - 102.0, art::STONE_LIT);
        c.rect(x + 1.0, 102.0, 1.0, FOOT - 102.0, shade);
        pinnacle(c, x, 102.0, 6.0);
    }

    // The square tower at the far end.
    wall(c, 60.0, 82.0, 20.0, FOOT - 82.0, stone);
    for x in [60.0, 69.0, 78.0] {
        pinnacle(c, x, 82.0, 6.0);
    }
    for y in [88.0, 104.0] {
        let lancets = Windows {
            x: 64.0,
            y,
            n: 2,
            step: 7.0,
            size: (4.0, 11.0),
            pointed: true,
        };
        lancets.draw(c, t);
    }

    // The great hall's gable, with its window and door.
    let gx = 142.0;
    for row in 0..24 {
        let half = 2.0 + (row as f32 * 0.75).floor();
        let y = 74.0 + row as f32;
        c.rect(gx - half, y, half * 2.0, 1.0, stone);
        c.rect(gx - half, y, 1.0, 1.0, art::STONE_LIT);
        c.rect(gx + half - 1.0, y, 1.0, 1.0, shade);
    }
    pinnacle(c, gx, 74.0, 5.0);
    wall(c, gx - 20.0, 98.0, 40.0, FOOT - 98.0, stone);
    c.rect(gx - 19.0, 98.0, 38.0, 1.0, stone);
    for x in [gx - 22.0, gx + 20.0] {
        c.rect(x, 90.0, 3.0, FOOT - 90.0, stone);
        c.rect(x, 90.0, 1.0, FOOT - 90.0, art::STONE_LIT);
        c.rect(x + 2.0, 90.0, 1.0, FOOT - 90.0, shade);
        spire(c, x + 2.0, 90.0, 4.0, 8.0, roof, roof_lit);
    }
    for row in 0..26 {
        let half = (row as f32 * 0.9 + 1.0).min(10.0).round();
        c.rect(
            gx - half,
            87.0 + row as f32,
            half * 2.0,
            1.0,
            art::WINDOW_LIT,
        );
    }
    for x in [-6.0, -1.0, 4.0] {
        c.rect(gx + x, 91.0, 1.0, 22.0, shade);
    }
    c.rect(gx - 10.0, 103.0, 20.0, 1.0, shade);
    door(c, gx, 117.0, 8.0, t);

    // The clock tower.
    let (tx, tw) = (199.0, 18.0);
    let mid = tx + tw / 2.0;
    wall(c, tx, 66.0, tw, FOOT - 66.0, stone);
    for x in [tx + 5.0, tx + 12.0] {
        c.rect(x, 86.0, 1.0, 40.0, shade);
    }
    for y in [90.0, 102.0, 114.0] {
        c.rect(tx + 8.0, y, 2.0, 7.0, art::STONE_DEEP);
        c.rect(tx, y + 9.0, tw, 1.0, shade);
    }
    c.rect(tx - 1.0, 65.0, tw + 2.0, 20.0, stone);
    c.rect(tx - 1.0, 65.0, 1.0, 20.0, art::STONE_LIT);
    c.rect(tx + tw, 65.0, 1.0, 20.0, shade);
    c.rect(tx - 2.0, 84.0, tw + 4.0, 1.0, shade);
    c.rect(tx - 2.0, 64.0, tw + 4.0, 2.0, art::STONE_LIT);
    clock(c, mid, 75.0, t);
    // Belfry and spire.
    c.rect(tx + 1.0, 58.0, tw - 2.0, 6.0, stone);
    for i in 0..4 {
        c.rect(tx + 3.0 + i as f32 * 3.5, 59.0, 2.0, 5.0, art::WINDOW_LIT);
    }
    for x in [tx - 1.0, tx + tw - 1.0] {
        pinnacle(c, x, 64.0, 7.0);
    }
    spire(c, mid, 58.0, tw, 15.0, roof, roof_lit);

    river(c, 52.0, 176.0, t);
}

/// A lit clock face, seven past ten or so, its long hand creeping round.
fn clock(c: &Canvas, x: f32, y: f32, t: f32) {
    for row in -7..7i32 {
        let dy = row as f32 + 0.5;
        let half = |r: f32| (r * r - dy * dy).max(0.0).sqrt().round();
        let top = y + row as f32;
        c.rect(x - half(7.2), top, half(7.2) * 2.0, 1.0, palette().gold);
        c.rect(x - half(6.0), top, half(6.0) * 2.0, 1.0, art::LAMP_LIGHT);
    }
    let turn = std::f32::consts::TAU;
    let long = turn * (0.12 + (t / 5.0).floor() / 60.0);
    let short = turn * 0.84;
    for (angle, len) in [(long, 5), (short, 3)] {
        for r in 0..len {
            let r = r as f32;
            c.px(
                x - 0.5 + angle.sin() * r,
                y - 0.5 - angle.cos() * r,
                art::CROWD,
            );
        }
    }
}

/// An arched doorway standing open, its light breathing slightly.
fn door(c: &Canvas, x: f32, y: f32, w: f32, t: f32) {
    let breath = 0.75 + 0.25 * (t * 1.7).sin();
    c.glow(
        x,
        y + 6.0,
        10.0,
        veil(art::DOOR_GLOW, (40.0 * breath) as u8),
    );
    c.rect(x - w / 2.0, y, w, FOOT - y, art::WINDOW_LIT);
    c.rect(x - w / 2.0 + 1.0, y - 1.0, w - 2.0, 1.0, art::WINDOW_LIT);
}

/// The Spire Palace: a wide river palace of pale stone and red roofs, with
/// a ribbed central dome among many spires.
fn spire_palace(c: &Canvas, t: f32) {
    let (stone, roof, roof_lit) = (art::STONE, art::TILE, art::TILE_LIT);
    let shade = art::STONE_SHADE;

    // Everything but the middle is drawn as a mirrored pair.
    for side in [-1.0f32, 1.0] {
        // The left edge of a part `w` wide starting `d` from the middle.
        let at = |d: f32, w: f32| {
            if side < 0.0 { CX - d - w } else { CX + d }
        };
        // Wing: arcade below, tall windows above, pinnacles along the roof.
        let x = at(24.0, 64.0);
        for row in 0..8 {
            c.rect(x, 96.0 + row as f32, 64.0, 1.0, roof);
        }
        for i in 0..8 {
            c.rect(x + 3.0 + i as f32 * 8.0, 96.0, 2.0, 7.0, roof_lit);
        }
        wall(c, x, 103.0, 64.0, FOOT - 103.0, stone);
        c.rect(x, 115.0, 64.0, 1.0, shade);
        for (y, h) in [(107.0, 6.0), (119.0, 9.0)] {
            let row = Windows {
                x: x + 3.0,
                y,
                n: 10,
                step: 6.0,
                size: (3.0, h),
                pointed: true,
            };
            row.draw(c, t);
        }
        for i in 0..9 {
            pinnacle(c, x + i as f32 * 7.75, 103.0, 5.0);
        }
        // Pavilions: a tall one beside the dome, one midway, one at the end.
        for (d, w, top, h) in [
            (22.0, 10.0, 84.0, 18.0),
            (52.0, 9.0, 93.0, 13.0),
            (86.0, 13.0, 90.0, 16.0),
        ] {
            let px = at(d, w);
            wall(c, px, top, w, FOOT - top, stone);
            let slit = px + (w / 2.0).floor() - 1.0;
            for y in [top + 5.0, top + 17.0] {
                c.rect(slit, y, 3.0, 7.0, art::WINDOW_LIT);
                c.rect(slit + 1.0, y - 1.0, 1.0, 1.0, art::WINDOW_LIT);
            }
            c.rect(px - 1.0, top - 1.0, w + 2.0, 2.0, art::STONE_LIT);
            spire(c, px + w / 2.0, top - 1.0, w, h, roof, roof_lit);
        }
    }

    // The middle: a gabled front below, the drum and dome above.
    c.rect(CX - 17.0, 76.0, 34.0, 24.0, stone);
    let drum = Windows {
        x: CX - 14.0,
        y: 80.0,
        n: 5,
        step: 6.0,
        size: (3.0, 9.0),
        pointed: true,
    };
    drum.draw(c, t);
    c.rect(CX - 19.0, 75.0, 38.0, 2.0, art::STONE_LIT);
    for i in 0..5 {
        pinnacle(c, CX - 18.0 + i as f32 * 8.75, 75.0, 5.0);
    }
    // A tall, slightly pointed dome with pale ribs.
    for row in 0..22 {
        let k = (row as f32 + 0.5) / 22.0;
        let half = (17.0 * (1.0 - (1.0 - k).powf(1.7)).powf(0.62)).round();
        let y = 53.0 + row as f32;
        c.rect(CX - half, y, half * 2.0, 1.0, roof);
        c.rect(CX - half * 0.7, y, (half * 0.35).max(1.0), 1.0, roof_lit);
        for rib in [-0.95, 0.0, 0.85] {
            c.px(CX + (half * rib).round(), y, art::TILE_DARK);
        }
    }
    c.rect(CX - 3.0, 49.0, 6.0, 5.0, art::STONE_LIT);
    c.rect(CX - 1.0, 50.0, 2.0, 3.0, art::WINDOW_LIT);
    spire(c, CX, 49.0, 6.0, 7.0, roof, roof_lit);

    wall(c, CX - 22.0, 98.0, 44.0, FOOT - 98.0, stone);
    for row in 0..12 {
        let half = 1.0 + row as f32;
        c.rect(CX - half, 87.0 + row as f32, half * 2.0, 1.0, stone);
        c.px(CX - half, 87.0 + row as f32, art::STONE_LIT);
        c.px(CX + half - 1.0, 87.0 + row as f32, shade);
    }
    // Rose window over three great arches.
    for (row, half) in [2.0, 3.0, 4.0, 4.0, 3.0, 2.0].into_iter().enumerate() {
        c.rect(
            CX - half,
            95.0 + row as f32,
            half * 2.0,
            1.0,
            art::WINDOW_LIT,
        );
    }
    c.rect(CX - 22.0, 105.0, 44.0, 1.0, shade);
    for x in [CX - 14.0, CX + 14.0] {
        c.rect(x - 4.0, 112.0, 8.0, FOOT - 112.0, art::STONE_DEEP);
        c.rect(x - 3.0, 111.0, 6.0, 1.0, art::STONE_DEEP);
        c.rect(x - 1.0, 116.0, 2.0, FOOT - 116.0, art::WINDOW_LIT);
    }
    door(c, CX, 111.0, 10.0, t);

    river(c, CX - 104.0, 208.0, t);
}

/// The Glass Forum: a stern stone block with corner towers, opened up by a
/// great glass dome where visitors climb a spiral ramp.
fn glass_forum(c: &Canvas, t: f32) {
    let (stone, shade) = (art::STONE_COOL, art::STONE_SHADE);

    // The dome first, so its foot sits behind the roofline.
    let (r, tall, base) = (27.0f32, 36.0f32, 88.0f32);
    c.glow(CX, base - 12.0, 34.0, veil(art::DOOR_GLOW, 26));
    let half_at = |y: f32| {
        let k = ((base - y - 0.5) / tall).clamp(0.0, 1.0);
        (r * (1.0 - k * k).sqrt()).round()
    };
    for row in 0..tall as i32 {
        let y = base - tall + row as f32;
        let half = half_at(y);
        let k = row as f32 / tall;
        let glass = lerp(art::GLASS_COOL, art::GLASS_WARM, k);
        c.rect(CX - half, y, half * 2.0, 1.0, veil(glass, 215));
        c.rect(
            CX - half * 0.75,
            y,
            (half * 0.25).max(1.0),
            1.0,
            art::GLASS_SHINE,
        );
        // The mirrored cone that brings daylight down into the chamber.
        let cone = (10.0 * (1.0 - k)).round();
        if row > 5 {
            c.rect(CX - cone, y, cone * 2.0, 1.0, art::SLATE_LIT);
            c.rect(CX - cone, y, (cone * 0.6).max(1.0), 1.0, art::GLASS_SHINE);
        }
    }
    // Steel: hoops round it, ribs up it, and the ramp winding between.
    for i in 0..5 {
        let y = base - 2.0 - i as f32 * 7.0;
        let half = half_at(y);
        c.rect(CX - half, y, half * 2.0, 1.0, art::SLATE);
    }
    for rib in [-1.0, -0.55, 0.0, 0.55, 1.0] {
        for row in 0..tall as i32 {
            let y = base - tall + row as f32;
            let half = half_at(y);
            c.px(CX + ((half - 0.5) * rib - 0.5).round(), y, art::SLATE);
        }
    }
    // Visitors on the ramp, each a dot of dark against the glass.
    for i in 0..6u32 {
        let k = (t * 0.02 + i as f32 / 6.0).fract();
        let y = (base - 3.0 - k * 21.0).round();
        let half = half_at(y) - 5.0;
        let x = CX + (k * 14.0 + i as f32).sin() * half;
        c.rect(x, y - 2.0, 1.0, 2.0, art::CROWD);
    }
    c.rect(CX - 4.0, base - tall - 1.0, 8.0, 1.0, art::SLATE);

    // The block: two storeys of tall windows between flat pilasters.
    wall(c, 72.0, 94.0, 176.0, FOOT - 94.0, stone);
    c.rect(72.0, 92.0, 176.0, 2.0, art::STONE_LIT);
    c.rect(72.0, 96.0, 176.0, 1.0, shade);
    c.rect(72.0, 113.0, 176.0, 1.0, shade);
    for x in [94.0, 190.0] {
        for (y, h) in [(100.0, 11.0), (117.0, 8.0)] {
            let row = Windows {
                x,
                y,
                n: 5,
                step: 8.0,
                size: (4.0, h),
                pointed: false,
            };
            row.draw(c, t);
        }
        for i in 0..6 {
            c.rect(x - 3.0 + i as f32 * 8.0, 97.0, 1.0, 31.0, art::STONE_LIT);
        }
    }
    // Corner towers.
    for x in [68.0, 232.0] {
        wall(c, x, 80.0, 20.0, FOOT - 80.0, stone);
        c.rect(x - 1.0, 79.0, 22.0, 2.0, art::STONE_LIT);
        c.rect(x, 92.0, 20.0, 1.0, shade);
        c.rect(x, 113.0, 20.0, 1.0, shade);
        for (y, h) in [(84.0, 5.0), (97.0, 13.0), (117.0, 8.0)] {
            let pair = Windows {
                x: x + 4.0,
                y,
                n: 2,
                step: 8.0,
                size: (4.0, h),
                pointed: false,
            };
            pair.draw(c, t);
        }
    }
    // The portico: six columns under a pediment, glass behind them.
    c.rect(CX - 26.0, 98.0, 52.0, FOOT - 98.0, art::STONE_DEEP);
    for i in 0..5 {
        c.rect(
            CX - 22.0 + i as f32 * 9.6,
            101.0,
            5.0,
            FOOT - 101.0,
            art::WINDOW_LIT,
        );
        c.rect(CX - 22.0 + i as f32 * 9.6, 113.0, 5.0, 1.0, art::STONE_DEEP);
    }
    for i in 0..6 {
        let x = CX - 27.0 + i as f32 * 10.0;
        c.rect(x, 98.0, 4.0, FOOT - 98.0, stone);
        c.rect(x, 98.0, 1.0, FOOT - 98.0, art::STONE_LIT);
        c.rect(x + 3.0, 98.0, 1.0, FOOT - 98.0, shade);
    }
    pediment(c, 30.0, 97.0, 11, stone);
    steps(c, 36.0);
}

/// A low triangular gable `half` wide each side of the middle, its foot at
/// `base`, over a lit entablature.
fn pediment(c: &Canvas, half: f32, base: f32, rows: i32, stone: Color32) {
    c.rect(CX - half, base - 4.0, half * 2.0, 4.0, art::STONE_LIT);
    c.rect(CX - half, base, half * 2.0, 1.0, art::STONE_SHADE);
    for row in 0..rows {
        let w = half * (1.0 - row as f32 / rows as f32);
        let y = base - 5.0 - row as f32;
        c.rect(CX - w, y, w * 2.0, 1.0, stone);
        // The raking edges catch the light and throw a line of shade.
        let edge = (half / rows as f32).ceil() + 1.0;
        c.rect(CX - w, y, edge.min(w), 1.0, art::STONE_LIT);
        c.rect(CX + w - edge.min(w), y, edge.min(w), 1.0, art::STONE_SHADE);
    }
}

/// The High Senate: a great columned temple at the top of its steps, bronze
/// horses on the roof and a brazier burning either side.
fn high_senate(c: &Canvas, t: f32) {
    let (stone, shade) = (art::STONE, art::STONE_SHADE);

    // Low colonnades stand off either side.
    for x in [CX - 119.0, CX + 83.0] {
        c.rect(x, 104.0, 38.0, FOOT - 104.0, art::STONE_DEEP);
        let glow = Windows {
            x: x + 4.0,
            y: 110.0,
            n: 5,
            step: 7.0,
            size: (3.0, 18.0),
            pointed: false,
        };
        glow.draw(c, t);
        for i in 0..6 {
            c.rect(x + i as f32 * 7.0, 104.0, 3.0, FOOT - 104.0, stone);
            c.rect(x + i as f32 * 7.0, 104.0, 1.0, FOOT - 104.0, art::STONE_LIT);
        }
        c.rect(x - 1.0, 99.0, 40.0, 5.0, stone);
        c.rect(x - 1.0, 99.0, 40.0, 1.0, art::STONE_LIT);
        c.rect(x - 1.0, 103.0, 40.0, 1.0, shade);
    }

    // The temple: a warm hall seen between ten tall columns.
    c.rect(CX - 60.0, 80.0, 120.0, 38.0, art::STONE_DEEP);
    let breath = 0.8 + 0.2 * (t * 1.7).sin();
    for (half, a) in [(44.0, 34.0), (28.0, 44.0), (14.0, 60.0)] {
        let a = (a * breath) as u8;
        c.rect(CX - half, 82.0, half * 2.0, 36.0, veil(art::DOOR_GLOW, a));
    }
    c.rect(CX - 7.0, 90.0, 14.0, 28.0, art::WINDOW_LIT);
    c.rect(CX - 8.0, 88.0, 16.0, 2.0, stone);
    for i in 0..10 {
        // An even spread, with the middle gap wide enough for the door.
        let nudge = if i < 5 { -2.0 } else { 2.0 };
        let x = CX - 58.0 + i as f32 * 12.3 + nudge;
        c.rect(x, 82.0, 6.0, 34.0, stone);
        c.rect(x, 82.0, 2.0, 34.0, art::STONE_LIT);
        c.rect(x + 5.0, 82.0, 1.0, 34.0, shade);
        c.rect(x + 3.0, 83.0, 1.0, 32.0, shade);
        c.rect(x - 1.0, 80.0, 8.0, 2.0, art::STONE_LIT);
        c.rect(x - 1.0, 116.0, 8.0, 2.0, art::STONE_LIT);
    }
    pediment(c, 66.0, 79.0, 15, stone);
    c.rect(CX - 66.0, 72.0, 132.0, 1.0, art::STONE_LIT);
    // A frieze of small blocks, and a gold sun in the gable.
    for i in 0..16 {
        c.rect(CX - 63.0 + i as f32 * 8.2, 76.0, 3.0, 2.0, shade);
    }
    for (row, half) in [1.0, 3.0, 3.0, 1.0].into_iter().enumerate() {
        c.rect(
            CX - half,
            66.0 + row as f32,
            half * 2.0,
            1.0,
            palette().gold,
        );
    }

    // Bronze: a chariot and four horses on the ridge, urns at the ends.
    let bronze = art::DOME;
    c.rect(CX - 9.0, 58.0, 18.0, 2.0, shade);
    for i in 0..4 {
        let x = CX - 9.0 + i as f32 * 5.0;
        c.rect(x, 53.0, 3.0, 3.0, bronze);
        c.rect(x, 56.0, 1.0, 2.0, bronze);
        c.rect(x + 2.0, 56.0, 1.0, 2.0, bronze);
        c.rect(x + 1.0, 50.0, 2.0, 3.0, art::DOME_LIT);
    }
    c.rect(CX - 1.0, 46.0, 2.0, 6.0, art::DOME_LIT);
    c.rect(CX - 4.0, 47.0, 8.0, 1.0, bronze);
    for x in [CX - 66.0, CX + 62.0] {
        c.rect(x, 67.0, 4.0, 5.0, bronze);
        c.rect(x, 67.0, 1.0, 5.0, art::DOME_LIT);
    }

    // The long flight of steps, and the fires that burn while it sits.
    for i in 0..7 {
        let half = 62.0 + i as f32 * 2.0;
        let y = 118.0 + i as f32 * 2.0;
        c.rect(CX - half, y, half * 2.0, 2.0, stone);
        c.rect(CX - half, y, half * 2.0, 1.0, art::STONE_LIT);
        c.rect(CX - half, y + 1.0, half * 2.0, 1.0, shade);
    }
    for (i, x) in [CX - 74.0, CX + 74.0].into_iter().enumerate() {
        brazier(c, x, t + i as f32 * 3.1);
    }
}

/// A stone stand with a flickering fire in its bowl.
fn brazier(c: &Canvas, x: f32, t: f32) {
    c.rect(x - 4.0, 118.0, 8.0, 14.0, art::STONE);
    c.rect(x - 4.0, 118.0, 1.0, 14.0, art::STONE_LIT);
    c.rect(x + 3.0, 118.0, 1.0, 14.0, art::STONE_SHADE);
    c.rect(x - 5.0, 115.0, 10.0, 3.0, art::IRON);
    c.glow(x, 111.0, 10.0, veil(art::DOOR_GLOW, 34));
    let beat = (t * 7.0) as u32;
    for col in 0..6u32 {
        let near = 3.0 - (col as f32 - 2.5).abs();
        let h = 2.0 + near * 1.5 + (h2(col, beat) % 3) as f32;
        let fx = x - 3.0 + col as f32;
        c.rect(fx, 115.0 - h, 1.0, h, art::SUN_LOW);
        c.rect(fx, 115.0 - (h * 0.6).round(), 1.0, h * 0.6, art::SUN_TOP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_can_pick_every_building() {
        for b in Building::ALL {
            assert!(
                (0..200).any(|seed| Building::pick(seed) == b),
                "{b:?} never comes up"
            );
        }
        assert_eq!(Building::pick(42), Building::pick(42));
    }

    #[test]
    fn every_building_can_be_set_and_random_keeps_the_launch_pick() {
        let set: Vec<_> = TitleBuilding::ALL[1..]
            .iter()
            .map(|s| s.resolve(Building::GlassForum))
            .collect();
        assert_eq!(set, Building::ALL);
        for b in Building::ALL {
            assert_eq!(TitleBuilding::Random.resolve(b), b);
        }
    }

    #[test]
    fn names_parse_with_dashes() {
        for b in TitleBuilding::ALL {
            let flag = b.label().to_lowercase().replace(' ', "-");
            assert_eq!(TitleBuilding::parse(&flag), Some(b));
        }
        assert_eq!(TitleBuilding::parse("town-hall"), None);
    }
}
