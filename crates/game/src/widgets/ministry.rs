//! Ministry icons and the short ministry names on the cabinet table's name
//! cards. Icons are tiny pixel-art grids drawn straight to the painter, so
//! they stay crisp at any scale and need no image files. Presentation only.

use super::short_role;
use crate::assets;
use crate::style::palette;
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, vec2};

/// Icon size in art pixels (square).
pub(crate) const ICON: usize = 12;

type Grid = [&'static str; ICON];

const COINS: Grid = [
    "............",
    "...oooooo...",
    "..oyyyyyyo..",
    "..oggggggo..",
    "..oooooooo..",
    "..oyyyyyyo..",
    "..oggggggo..",
    "..oooooooo..",
    "..oyyyyyyo..",
    "..oggggggo..",
    "...oooooo...",
    "............",
];
const SHIELD: Grid = [
    "............",
    ".oooooooooo.",
    ".obbbbbbbbo.",
    ".obbbyybbbo.",
    ".obbyyyybbo.",
    ".obbbyybbbo.",
    ".obbbbbbbbo.",
    "..obbbbbbo..",
    "..obbbbbbo..",
    "...obbbbo...",
    "....obbo....",
    ".....oo.....",
];
const HARD_HAT: Grid = [
    "............",
    "............",
    "....oooo....",
    "...oyyyyo...",
    "..oyyoyyyo..",
    "..oyyoyyyo..",
    "..oyyoyyyo..",
    ".oooooooooo.",
    "oyyyyyyyyyyo",
    "oooooooooooo",
    "............",
    "............",
];
const GLOBE: Grid = [
    "............",
    "....oooo....",
    "..oobbbboo..",
    ".obnnbbbbbo.",
    ".obnnnbbnbo.",
    "obbnnbbbnnbo",
    "obbbnbbbnnbo",
    "obbbbbbbnbbo",
    ".obbbnbbbbo.",
    ".obbbnnbbbo.",
    "..oobbbboo..",
    "....oooo....",
];
const CROSS: Grid = [
    "............",
    "....oooo....",
    "....orro....",
    "....orro....",
    ".oooorroooo.",
    ".orrrrrrrro.",
    ".orrrrrrrro.",
    ".oooorroooo.",
    "....orro....",
    "....orro....",
    "....oooo....",
    "............",
];
const WHEAT: Grid = [
    "......g.....",
    ".....ggg....",
    "....g.g.g...",
    "....ggggg...",
    "....g.g.g...",
    "....ggggg...",
    ".....gng....",
    "......n.....",
    "......n.....",
    "......n.....",
    ".....nnn....",
    "............",
];
const SCALES: Grid = [
    ".....kk.....",
    ".kkkkkkkkkk.",
    ".k...kk...k.",
    ".k...kk...k.",
    "k.k..kk..k.k",
    "kkk..kk..kkk",
    ".....kk.....",
    ".....kk.....",
    ".....kk.....",
    "...kkkkkk...",
    "..kkkkkkkk..",
    "............",
];
const CLIPBOARD: Grid = [
    "............",
    "....oooo....",
    "..oooggooo..",
    "..owwwwwwo..",
    "..owoooowo..",
    "..owwwwwwo..",
    "..owoooowo..",
    "..owwwwwwo..",
    "..owooowwo..",
    "..owwwwwwo..",
    "..oooooooo..",
    "............",
];
const SEAL: Grid = [
    "............",
    "....oooo....",
    "..oorrrroo..",
    "..orrrrrro..",
    ".orrryyrrro.",
    ".orryyyyrro.",
    ".orryyyyrro.",
    ".orrryyrrro.",
    "..orrrrrro..",
    "..oorrrroo..",
    "....oooo....",
    "............",
];

/// The icon for an advisor's ministry; unknown ministries get a wax seal.
fn grid(advisor: &str) -> &'static Grid {
    match advisor {
        "finance" => &COINS,
        "interior" => &SHIELD,
        "labour" => &HARD_HAT,
        "foreign" => &GLOBE,
        "health" => &CROSS,
        "agriculture" => &WHEAT,
        "justice" => &SCALES,
        "chief_of_staff" => &CLIPBOARD,
        _ => &SEAL,
    }
}

fn color(c: u8) -> Option<Color32> {
    Some(match c {
        b'o' => palette().outline,
        b'y' => palette().gold,
        b'g' => palette().manila_dark,
        b'r' => palette().ink_bad,
        b'w' => palette().icon_white,
        b'b' => palette().icon_blue,
        b'n' => palette().ink_good,
        b'k' => palette().wood_dark,
        _ => return None,
    })
}

/// Paints `advisor`'s ministry icon with its top-left at `at`, each art
/// pixel `px` points square.
pub(crate) fn paint_icon(painter: &Painter, advisor: &str, at: Pos2, px: f32, ppp: f32) {
    let at = assets::snap(at, ppp);
    for (y, row) in grid(advisor).iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            if let Some(c) = color(c) {
                let min = at + vec2(x as f32 * px, y as f32 * px);
                painter.rect_filled(Rect::from_min_size(min, vec2(px, px)), 0.0, c);
            }
        }
    }
}

/// [`paint_icon`] as one untextured mesh, which egui doesn't feather, so
/// the icon stays solid at one device pixel per art pixel (the Chronicle's
/// timeline strip, where feathered 1-point squares would fade away).
pub(crate) fn paint_icon_crisp(painter: &Painter, advisor: &str, at: Pos2, px: f32, ppp: f32) {
    let at = assets::snap(at, ppp);
    let mut mesh = Mesh::default();
    for (y, row) in grid(advisor).iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            if let Some(c) = color(c) {
                let min = at + vec2(x as f32 * px, y as f32 * px);
                mesh.add_colored_rect(Rect::from_min_size(min, vec2(px, px)), c);
            }
        }
    }
    painter.add(mesh);
}

/// The ministry as it reads on a name card: "Minister of Agriculture and
/// the Regions" becomes "Agriculture", "Foreign Minister" "Foreign Affairs".
pub(crate) fn card_name(role: &str) -> String {
    let role = short_role(role);
    let role = role.split(" and ").next().unwrap_or(role);
    match role.strip_suffix(" Minister") {
        Some(dept) => format!("{dept} Affairs"),
        None => role.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_square_and_use_known_colours() {
        for id in [
            "finance",
            "interior",
            "labour",
            "foreign",
            "health",
            "agriculture",
            "justice",
            "chief_of_staff",
            "someone_new",
        ] {
            for row in grid(id) {
                assert_eq!(row.len(), ICON, "{id}: {row}");
                assert!(
                    row.bytes().all(|c| c == b'.' || color(c).is_some()),
                    "{id}: {row}"
                );
            }
        }
    }

    #[test]
    fn card_names_are_short() {
        assert_eq!(card_name("Minister of Finance"), "Finance");
        assert_eq!(
            card_name("Minister of Agriculture and the Regions"),
            "Agriculture"
        );
        assert_eq!(card_name("Foreign Minister"), "Foreign Affairs");
        assert_eq!(card_name("Chief of Staff"), "Chief of Staff");
    }
}
