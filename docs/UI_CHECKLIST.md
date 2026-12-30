# UI checklist

Every screen should look like it was made by one person on one day. Two
things enforce that:

- **The style lint** (`crates/game/src/style_lint.rs`, run by `check.sh`)
  catches it in code. Fonts, sizes and colours come only from
  `crates/game/src/style.rs`, so a raw `FontId`, a `.size(13.0)`, a
  `ui.button("…")` or a `Color32::from_rgb(…)` anywhere else fails the gate.
- **This checklist** catches the rest by eye. Every UI PR checks its
  screenshots against it before asking for review, and the 06:05 tidy-up
  reviews the nightly screen walk (`scripts/ui-walk.sh`) against it and
  files an Idea issue for anything it finds. The nightly walks next again
  with each accessibility setting on (`--settings dyslexic`,
  `wide-spacing`, `high-contrast`, `colourblind`, or `all`), because larger
  text is where panels overflow first. The PR's own checks walk every screen
  in standard and wide-spacing text, so while building walk only the screens
  you changed: `--only <name> --settings wide-spacing`.

## The rules the lint can't see

Use the theme's named pieces. Don't style things by hand:

| Role | Use |
|---|---|
| Screen title, masthead | `Type::Title` |
| Dilemma title, headline | `Type::Heading` |
| Section heading on a panel, window or card | `style::section_text("…")` (pixel capitals, muted) |
| Button | `ui.add(style::button("…"))` (pixel, `Type::Label`) |
| Pixel menu row (title, pause, options, privacy) | `style::menu_look(Menu::…)` |
| Running text | `Type::Body` (or plain labels, which now use it) |
| Emphasised running text | `Type::Lead` |
| Asides, hints, deltas | `Type::Small` |
| Captions, chart labels, bylines | `Type::Caption` |
| Fixed-width chrome (top bar) | `style::chrome_ui(ui)` or `.chrome(Type::…)` |
| Colours | a `palette()` field, never `Palette::STANDARD` (it ignores the colour setting); `drop_shadow()`, `scrim()`, `veil()`, `TINT_*` |

## Checklist

Look at each screenshot at 1280x800 and 1920x1080 (the walk also takes
1920x1080 at 150%). For each screen, check:

1. **Fonts.** Same role, same font, everywhere. Every heading at one level
   matches its siblings (all pixel capitals, or none). No body-font
   capitals pretending to be a heading. Buttons are all pixel.
2. **Sizes.** No text is noticeably bigger or smaller than its siblings.
   Nothing is smaller than `Type::Caption` (12px). Pixel text is crisp,
   not blurry, because pixel sizes are multiples of 8.
3. **Alignment.** Siblings line up on a shared left edge or centre line.
   Padding inside cards and between rows is even. Labels sit centred
   vertically in their buttons and rows.
4. **Contrast.** All text is easy to read against what's behind it,
   including muted text on dark panels and ink on paper. Also check the
   high-contrast palette (`--colours high-contrast`) and the colourblind
   one (`--colours colourblind`), where good and bad must still differ.
5. **Overlap and clipping.** No text runs into or under other text, art or
   the window edge. No label is cut off mid-word. No popup covers the
   thing it is about. Long names (e.g. "Dr. Oskar Lind") still fit.
6. **Scrolling.** The screen fits without a scrollbar at 1280x800 and
   1920x1080 (the walk fails on a new overflow). The main action is never
   below the fold.
7. **Buttons and controls.** One button look per kind: pixel menu rows on
   full-screen menus, `style::button` elsewhere. Same width within a group,
   same gap between them. A disabled control looks disabled. Focus and
   hover states are visible.
8. **Accessibility settings.** With `--font dyslexic` and
   `--line-spacing wide`, running text changes and nothing overflows.
   `--ui-scale 1.5` still fits.
9. **Consistency with the rest of the game.** The screen uses the
   night-and-gold palette, square corners and hard shadows like its
   neighbours, not stock egui grey or blue.

## Filing what you find

One issue per problem, type Idea, with Area `ui`, Overnight-Safe `Yes`
(unless the fix needs a design call), Stage `Todo`. Title it after the
fix ("Match the phone's headings to the side panel"). Include the screen,
the size, the checklist item number, and a one-line description of what is
wrong where. Priority: High if text is unreadable, clipped or hidden, or
a control can't be reached. Medium for a visible mismatch between
siblings. Low for polish. Search open and closed issues first and comment
on an existing one rather than filing a duplicate.
