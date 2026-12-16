# Pixel art

The Weight of Office is drawn in pixel art. This page is the contract for
anyone adding art, so every piece loads, scales and colours the same way.
The code behind it is `crates/game/src/assets.rs` (loading and scaling) and
`crates/game/src/style.rs` (the palette).

## Resolution and scaling

- **Art is drawn small and scaled up by whole numbers.** Never draw at a
  fractional scale: pixels would come out uneven or blurred.
- Scale is counted in *physical* screen pixels, so art stays sharp at any
  UI scale or hi-DPI factor. At 150% UI a 32 px portrait in a 96-point slot
  is drawn at 4x (128 physical pixels), not 4.5x.
- Everything is filtered nearest-neighbour and snapped to the physical
  pixel grid.
- Full-window scenes (the title backdrop) use a 320×180 canvas (16:9) and
  the smallest whole scale that covers the window; edges are cropped
  rather than letterboxed.
- Sprites and portraits use `assets::allocate`: the largest whole scale
  that fits the slot, never below 1x.

| Kind | Native size |
|---|---|
| Minister portrait | 32×32 |
| Dilemma picture (`content/events/`) | 48×32 |
| Street portrait (generated, see `widgets/street.rs`) | 16×16 |
| Full-window scene | 320×180 |

Check a change at three UI scales:

```sh
for z in 1 1.5 2; do
  xvfb-run -a -s "-screen 0 2800x1800x24" cargo run -p game -- \
    --seed 3 --autoplay 2 --ui-scale $z --screenshot /tmp/shot-$z.png
done
```

## Palette

All colours come from `style::Palette`, UI and art alike: `palette().gold`,
`palette().outline` and so on (`palette()` is the player's choice). Don't hard-code RGB in new art code; add a
named colour to the palette instead. Scenes may build local ramps (such as
the title sky's ten bands) as long as their key colours come from the
palette.

The illustrated scenes (title, office, the view outside) use a fixed art
set, `style::art`: stone, dome, sky, sun, plaza, desk paper, weather and
trees, named by what they paint. Art colours stay the same in every
palette, like a picture on the wall. Where an art colour equals a palette
step it is written as that step (`Palette::STANDARD.night`), glows are an
art colour through `style::veil(colour, alpha)`, and gradients use
`style::mix`. The style lint's baseline is empty, so no file outside
`style.rs` names a colour by its numbers.

The Access tab of the options screen (#63) picks the palette:
`Palette::STANDARD`, `Palette::COLOURBLIND` (good/bad become blue and
orange, party colours come from a colour-blind safe set) or
`Palette::HIGH_CONTRAST` (white text, brighter asides, darker cards and
black ink on paper). Read colours through `palette()` while painting, not
in a `const`, so the switch reaches them; only the chrome colours the
variants never change (gold, ember, night, plum, parchment, accent, echo)
may be copied into constants, and a test holds that. Try a screen with
`--colours colourblind` or `--colours high-contrast`. PNG art should not
rely on red against green alone to carry meaning.

Outlines are `outline` (#1C1622), one pixel wide, on the outside of the
figure.

## Files and naming

Art is looked up by a key, its path relative to an art root, in
`lower_snake_case`:

| Key | Where it lives | Who owns it |
|---|---|---|
| `portraits/<advisor id>.png`, `portraits/<advisor id>_<k>.png` (successors) | `content/portraits/` | Content (moddable) |
| `events/<tag or name>.png` | `content/events/` | Content (moddable) |
| anything else, e.g. `scenes/desk.png` | `crates/game/assets/` | The front-end |

- Both roots are embedded into the binary at build time (`crates/game/build.rs`),
  so a release always has its art.
- A file at `content/<key>` overrides the embedded copy at run time, so
  players and modders can replace any art by dropping a PNG into
  `content/`.
- PNG, any 8-bit colour type; RGBA with a transparent background for
  sprites.
- Record the source and licence of anything not generated in-repo in a
  `CREDITS.md` next to it (see `content/portraits/CREDITS.md`). Only use
  art we may ship commercially on Steam.

## Sprite sheets

Prefer one PNG per sprite while the art is small. When a sheet is needed
(animation, tiles):

- Frames are equal-sized cells in a single row, left to right, with no
  padding or gaps; the cell size is the native size of one frame.
- Name it `<thing>_<w>x<h>.png`, e.g. `scenes/flag_16x12.png`, so code can
  read the cell size from the name.
- Animation runs at a fixed frame rate set in code, never tied to the
  display's refresh rate.

## Icons

Small marks (arrows, tick, cross, the worried dot) live in one icon sheet in
code, `crates/game/src/widgets/icons.rs`: 8x8 grids where `#` takes the
caller's colour and `o` is the shared outline, drawn at whole physical
pixels like the mood badges in `widgets/mood.rs`. Use them instead of font
glyphs (▲ ✔ ✘) or vector shapes, and add new marks to the same sheet. The
nation gauges (`widgets/gauges.rs`) are rasterised the same way, cell by
cell on a 2-point grid.

## Adding new art

1. Draw it at native size using the palette.
2. Put it under `crates/game/assets/<folder>/` (or `content/portraits/`
   for a minister).
3. Load it with `Art::texture(ctx, "<folder>/<name>.png")`, place it with
   `assets::allocate` (or `cover_scale` for a full-window scene) and paint
   it with `assets::paint`. Draw a stand-in when it returns `None`.
4. Screenshot it at 100%, 150% and 200% (above) and check the pixels are
   square.
