//! The style lint: every font, text size and colour the front-end uses
//! comes from `style.rs` (the [`Type`](crate::style::Type) scale and the
//! [`Palette`](crate::style::Palette)), so screens match and the
//! accessibility settings (reading font, line spacing, colourblind and
//! high-contrast palettes) reach every piece of text and art.
//!
//! `cargo test` (and so `scripts/check.sh`) scans `crates/game/src` and
//! fails on any of these outside `style.rs`:
//!
//! - a raw font: `FontId::…`, `FontFamily::…`, `TextStyle::…`, or a
//!   literal `.size(12.0)` on text;
//! - egui's own text styles, which skip the reading font and the scale:
//!   `.small()`, `.heading()`, `.monospace()`, `.text_style(…)`,
//!   `ui.heading(…)`, `.small_button(…)`, and `ui.button(…)` or
//!   `Button::new("…")`, whose plain text egui 0.37 lays out in the body
//!   font instead of the button font (use `style::button(…)`);
//! - a header or combo-box label given plain text (`CollapsingHeader::new`,
//!   `ui.collapsing`, `.selected_text` with a string or `format!`), which
//!   egui lays out in the body font beside pixel headings (#374): pass
//!   `style::section_text(…)` or a `RichText` with a `Type`;
//! - a raw colour: `Color32::from_rgb(1, 2, 3)` and the other literal
//!   constructors, `Hsva`, or a named constant such as `Color32::WHITE`;
//! - one palette by name (`Palette::STANDARD.gold`), which would ignore
//!   the player's colour setting: use `palette().gold`.
//!
//! Test-only items (`#[cfg(test)]`) are skipped; the code after them isn't.
//!
//! Use `RichText::new(s).ty(Type::Body)` (or `.chrome(…)`) for text,
//! `style::pixel_font(size)` for pixel text scaled with its art, and a
//! palette field for colour. A line that genuinely needs an exception
//! (a white image tint, which means "no tint") ends with
//! `// style-ok: <reason>`.
//!
//! [`BASELINE`] lists the files that broke the rule when the lint was
//! added. Its counts may only go down: the test fails when a file has more
//! than its count (a new problem) and when it has fewer (lower the count,
//! so the fix stays fixed). The goal is an empty table.
//! `STYLE_LINT_ALL=1 cargo test -p game style_lint` lists every finding,
//! baseline or not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Files that predate the lint, with how many findings each may still
/// have. Lower a count when you fix one; never raise it.
const BASELINE: &[(&str, usize)] = &[];

/// Files the lint does not scan: the theme itself, and this file.
const THEME: &[&str] = &["style.rs", "style_lint.rs"];

/// The opt-out marker for one line.
const OK: &str = "// style-ok:";

/// One finding: what was found and where.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    line: usize,
    rule: &'static str,
    text: String,
}

/// Named `Color32` constants that are not colours, so are always fine.
const NOT_COLOURS: &[&str] = &["TRANSPARENT", "PLACEHOLDER"];

/// Literal-taking colour constructors.
const COLOUR_CTORS: &[&str] = &[
    "from_rgb(",
    "from_rgba_unmultiplied(",
    "from_rgba_premultiplied(",
    "from_gray(",
    "from_black_alpha(",
    "from_white_alpha(",
];

/// egui text-style shortcuts that bypass the type scale.
const EGUI_TEXT: &[(&str, &str)] = &[
    (
        ".small()",
        "egui .small(): use .ty(Type::Caption) or Type::Small",
    ),
    (".heading()", "egui .heading(): use .ty(Type::Heading)"),
    (".monospace()", "egui .monospace(): use .ty(Type::…)"),
    (".text_style(", "egui .text_style(): use .ty(Type::…)"),
    (
        "ui.heading(",
        "ui.heading(): use a label with .ty(Type::Heading)",
    ),
    (
        ".small_button(",
        "small_button(): use ui.add(style::button(…))",
    ),
    (
        ".button(",
        "ui.button(): plain text falls back to the body font; use ui.add(style::button(…))",
    ),
    ("Button::new(\"", "Button::new(\"…\"): use style::button(…)"),
    (
        "FontId::",
        "raw FontId: use Type::X.font() or style::pixel_font",
    ),
    (
        "CollapsingHeader::new(\"",
        "plain-text collapsing header lays out in the body font: use style::section_text(…)",
    ),
    (
        "CollapsingHeader::new(format!(",
        "plain-text collapsing header lays out in the body font: use style::section_text(…)",
    ),
    (
        ".collapsing(\"",
        "plain-text ui.collapsing() lays out in the body font: use style::section_text(…)",
    ),
    (
        ".collapsing(format!(",
        "plain-text ui.collapsing() lays out in the body font: use style::section_text(…)",
    ),
    (
        ".selected_text(\"",
        "plain-text combo box label: use RichText::new(…).ty(Type::Label)",
    ),
    (
        ".selected_text(format!(",
        "plain-text combo box label: use RichText::new(…).ty(Type::Label)",
    ),
    ("FontFamily::", "raw FontFamily: use Type::X.font()"),
    ("TextStyle::", "egui TextStyle: use Type::…"),
    (
        "Palette::STANDARD",
        "a pinned palette ignores the player's colour setting: use palette()",
    ),
    (
        "Palette::COLOURBLIND",
        "a pinned palette ignores the player's colour setting: use palette()",
    ),
    (
        "Palette::HIGH_CONTRAST",
        "a pinned palette ignores the player's colour setting: use palette()",
    ),
    ("Hsva::", "raw colour: use a palette field"),
];

/// The findings in one file's source.
fn scan(src: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let lines: Vec<&str> = src.lines().collect();
    let mut test_item_until = 0;
    for (i, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim_start();
        // Tests may build any colour. Skip the item under the attribute
        // and nothing after it: one test-only `use` or `const` near the top
        // of a file once hid the rest of that file from the lint (#278).
        if trimmed.starts_with("#[cfg(test)]") {
            test_item_until = test_item_until.max(item_end(&lines, i));
        }
        if i < test_item_until || trimmed.starts_with("//") || raw.contains(OK) {
            continue;
        }
        let mut code = strip_strings(strip_comment(raw)).trim_end().to_string();
        // rustfmt puts a long call's first argument on the next line: read
        // it as part of this one, so `Button::new(` + `"…"` is still caught.
        if code.ends_with('(')
            && let Some(next) = lines.get(i + 1)
        {
            code += strip_strings(strip_comment(next)).trim_start();
        }
        let mut add = |rule: &'static str| {
            out.push(Finding {
                line: i + 1,
                rule,
                text: raw.trim().to_string(),
            })
        };
        for (pat, rule) in EGUI_TEXT {
            if code.contains(pat) {
                add(rule);
            }
        }
        if literal_size(&code) {
            add("literal text .size(…): use .ty(Type::…)");
        }
        for at in code.match_indices("Color32::").map(|(at, _)| at) {
            let rest = &code[at + "Color32::".len()..];
            if let Some(ctor) = COLOUR_CTORS.iter().find(|c| rest.starts_with(**c)) {
                let args = rest[ctor.len()..].trim_start();
                if args.starts_with(|c: char| c.is_ascii_digit()) {
                    add("raw colour: use a palette field");
                }
            } else {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_uppercase() || *c == '_')
                    .collect();
                if !name.is_empty() && !NOT_COLOURS.contains(&name.as_str()) {
                    add("named Color32 constant: use a palette field");
                }
            }
        }
    }
    out
}

/// The line just past the item that the `#[cfg(test)]` on line `at` covers:
/// the first later line, indented no deeper than the attribute, that ends
/// the item (`;`, `,` or a closing brace).
pub(crate) fn item_end(lines: &[&str], at: usize) -> usize {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let depth = indent(lines[at]);
    lines
        .iter()
        .enumerate()
        .skip(at + 1)
        .find(|(_, l)| {
            let code = strip_comment(l).trim_end();
            !code.is_empty() && indent(l) <= depth && code.ends_with([';', ',', '}'])
        })
        .map_or(lines.len(), |(i, _)| i + 1)
}

/// `.size(` followed by a number literal: a hand-picked text size.
fn literal_size(code: &str) -> bool {
    code.match_indices(".size(").any(|(at, _)| {
        code[at + ".size(".len()..]
            .trim_start()
            .starts_with(|c: char| c.is_ascii_digit())
    })
}

/// The line without a trailing `//` comment (outside strings, roughly).
pub(crate) fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' if i == 0 || bytes[i - 1] != b'\\' => in_str = !in_str,
            b'/' if !in_str && bytes.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
    }
    line
}

/// The line with string literal contents blanked, so text such as
/// "press .small()" in a label isn't flagged.
pub(crate) fn strip_strings(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_str = false;
    let mut prev = '\0';
    for c in line.chars() {
        if c == '"' && prev != '\\' {
            in_str = !in_str;
            out.push(c);
        } else {
            out.push(if in_str { ' ' } else { c });
        }
        prev = c;
    }
    out
}

/// Every `.rs` file under `dir`, sorted, as paths relative to `dir`.
pub(crate) fn sources(dir: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read src dir")
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p.strip_prefix(root).expect("under root").to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn ui_code_takes_fonts_sizes_and_colours_from_the_theme() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let baseline: BTreeMap<&str, usize> = BASELINE.iter().copied().collect();
    let mut problems = Vec::new();
    let mut seen = BTreeMap::new();
    // STYLE_LINT_ALL=1 lists every finding, baseline or not.
    let list_all = std::env::var_os("STYLE_LINT_ALL").is_some();
    for rel in sources(&src) {
        // Forward slashes on every OS, to match BASELINE.
        let name = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if THEME.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(src.join(&rel)).expect("read source");
        let found = scan(&text);
        let allowed = if list_all {
            0
        } else {
            baseline.get(name.as_str()).copied().unwrap_or(0)
        };
        seen.insert(name.clone(), found.len());
        if found.len() > allowed {
            let mut msg = format!(
                "{name}: {} style finding(s), {allowed} allowed:\n",
                found.len()
            );
            for f in &found {
                msg += &format!("  {name}:{}: {} — {}\n", f.line, f.rule, f.text);
            }
            problems.push(msg);
        } else if found.len() < allowed && !list_all {
            problems.push(format!(
                "{name}: now has {} style finding(s); lower its BASELINE count from {allowed} to {} in style_lint.rs\n",
                found.len(),
                found.len()
            ));
        }
    }
    for (name, _) in BASELINE {
        if !seen.contains_key(*name) {
            problems.push(format!(
                "{name} is in style_lint.rs BASELINE but no longer exists; remove it\n"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "UI code must take fonts, sizes and colours from style.rs \
         (see the top of crates/game/src/style_lint.rs):\n\n{}",
        problems.concat()
    );
}

#[test]
fn the_lint_catches_what_it_should_and_nothing_else() {
    let bad = r#"
        ui.label(RichText::new("x").small());
        ui.heading("Title");
        let f = FontId::proportional(13.0);
        let t = RichText::new("x").size(18.0);
        let c = Color32::from_rgb(1, 2, 3);
        let d = egui::Color32::WHITE;
        egui::CollapsingHeader::new(format!("Every decision ({n})"))
        ui.collapsing("More", |ui| {});
        egui::ComboBox::from_id_salt("x").selected_text("Pick one")
    "#;
    let rules: Vec<_> = scan(bad).into_iter().map(|f| f.line).collect();
    assert_eq!(rules, vec![2, 3, 4, 5, 6, 7, 8, 9, 10]);

    let good = r#"
        ui.label(RichText::new("say .small() and Color32::WHITE").ty(Type::Body));
        let c = Color32::from_rgb(r, g, b);
        let t = Color32::TRANSPARENT;
        let w = rect.size().x;
        let i = Color32::WHITE; // style-ok: image tint, means no tint
        egui::CollapsingHeader::new(crate::style::section_text("More"))
        egui::ComboBox::from_id_salt("x").selected_text(RichText::new(s).ty(Type::Label))
        // Color32::from_rgb(1, 2, 3) in a comment
        let x = 1; // FontId:: in a trailing comment
        #[cfg(test)]
        let after_tests = Color32::from_rgb(1, 2, 3);
    "#;
    assert_eq!(scan(good), vec![]);
}

#[test]
fn a_test_only_item_does_not_hide_the_code_after_it() {
    let src = r#"
#[cfg(test)]
mod style_lint;
const A: Color32 = Color32::from_rgb(1, 2, 3);
impl Icon {
    #[cfg(test)]
    pub(crate) const ALL: [Color32; 1] = [
        Color32::WHITE,
    ];
    #[cfg(test)]
    fn helper() {
        let c = Color32::WHITE;
    }
    fn show() { ui.heading("Title"); }
}
const GOLD: Color32 = Palette::STANDARD.gold;
let b = egui::Button::new(
    "Go",
);
#[cfg(test)]
mod tests {
    const C: Color32 = Color32::WHITE;

    fn t() {}
}
"#;
    let lines: Vec<_> = scan(src).into_iter().map(|f| f.line).collect();
    assert_eq!(lines, vec![4, 14, 16, 17]);
}
