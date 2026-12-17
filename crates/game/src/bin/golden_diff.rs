//! Compares a screenshot with its committed golden (#286).
//!
//!   golden-diff [--ignore X,Y,W,H]... <golden.png> <new.png> [<diff.png>]
//!
//! `--ignore` leaves a rectangle out of the comparison, for text that
//! changes with every commit (the title screen's version and commit hash).
//!
//! Exits 0 when the two match within the tolerance, 1 when they differ (and
//! writes `diff.png`: the new shot greyed out, with differing pixels in red),
//! 2 on a usage or file error. `scripts/golden.sh` drives it.
//!
//! The tolerance absorbs rendering noise between machines (anti-aliasing in
//! the software rasteriser), not layout changes: a pixel counts as changed
//! when any channel moves by more than `CHANNEL_TOLERANCE`, and the shot
//! fails when more than `MAX_CHANGED_FRACTION` of its pixels changed. Moving
//! a panel by 2px changes thousands of edge pixels, far above the limit.

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;
use std::process::ExitCode;

/// Largest per-channel difference that still counts as the same pixel.
const CHANNEL_TOLERANCE: u8 = 24;
/// Share of changed pixels a shot may have before it fails (0.1%: about
/// 1,000 pixels of a 1280x800 shot). CI's renderer differs from a cloud box
/// by up to ~550 pixels on text-heavy pages (glyph edges, a 1px divider);
/// a 2px panel shift changes tens of thousands.
const MAX_CHANGED_FRACTION: f64 = 0.001;

/// An RGBA image, 8 bits a channel.
struct Image {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// What a comparison found.
#[derive(Debug, PartialEq)]
enum Verdict {
    Same { changed: usize },
    Different { changed: usize, total: usize },
    SizeChanged { golden: (u32, u32), new: (u32, u32) },
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut ignore = Vec::new();
    while args.first().map(String::as_str) == Some("--ignore") {
        match args.get(1).and_then(|r| parse_rect(r)) {
            Some(rect) => ignore.push(rect),
            None => {
                eprintln!("golden-diff: --ignore takes X,Y,W,H");
                return ExitCode::from(2);
            }
        }
        args.drain(..2);
    }
    if args.len() < 2 || args.len() > 3 {
        eprintln!("usage: golden-diff [--ignore X,Y,W,H]... <golden.png> <new.png> [<diff.png>]");
        return ExitCode::from(2);
    }
    let (golden, mut new) = match (read_png(&args[0]), read_png(&args[1])) {
        (Ok(g), Ok(n)) => (g, n),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("golden-diff: {e}");
            return ExitCode::from(2);
        }
    };
    if (golden.width, golden.height) == (new.width, new.height) {
        // Ignored areas take the golden's pixels, so they never differ.
        for rect in &ignore {
            copy_rect(&golden, &mut new, *rect);
        }
    }
    match compare(&golden, &new) {
        Verdict::Same { changed } => {
            println!("same ({changed} pixels within noise)");
            ExitCode::SUCCESS
        }
        Verdict::SizeChanged { golden, new } => {
            println!(
                "different: size {}x{} became {}x{}",
                golden.0, golden.1, new.0, new.1
            );
            ExitCode::from(1)
        }
        Verdict::Different { changed, total } => {
            println!(
                "different: {changed} of {total} pixels changed ({:.3}%)",
                100.0 * changed as f64 / total as f64
            );
            if let Some(path) = args.get(2) {
                if let Err(e) = write_png(path, &diff_image(&golden, &new)) {
                    eprintln!("golden-diff: could not write {path}: {e}");
                    return ExitCode::from(2);
                }
                println!("diff image: {path}");
            }
            ExitCode::from(1)
        }
    }
}

/// A rectangle in pixels: x, y, width, height.
type Rect = (u32, u32, u32, u32);

fn parse_rect(s: &str) -> Option<Rect> {
    let v: Vec<u32> = s
        .split(',')
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    match v[..] {
        [x, y, w, h] => Some((x, y, w, h)),
        _ => None,
    }
}

/// Copies `rect` (clipped to the image) from `from` into `to`, which must be
/// the same size.
fn copy_rect(from: &Image, to: &mut Image, (x, y, w, h): Rect) {
    for py in y..(y + h).min(from.height) {
        for px in x..(x + w).min(from.width) {
            let i = ((py * from.width + px) * 4) as usize;
            to.rgba[i..i + 4].copy_from_slice(&from.rgba[i..i + 4]);
        }
    }
}

/// True when the pixel at byte offset `i` differs beyond the tolerance.
fn pixel_changed(a: &[u8], b: &[u8], i: usize) -> bool {
    (0..4).any(|c| a[i + c].abs_diff(b[i + c]) > CHANNEL_TOLERANCE)
}

fn compare(golden: &Image, new: &Image) -> Verdict {
    if (golden.width, golden.height) != (new.width, new.height) {
        return Verdict::SizeChanged {
            golden: (golden.width, golden.height),
            new: (new.width, new.height),
        };
    }
    let total = (golden.width * golden.height) as usize;
    let changed = (0..total)
        .filter(|p| pixel_changed(&golden.rgba, &new.rgba, p * 4))
        .count();
    if changed as f64 > MAX_CHANGED_FRACTION * total as f64 {
        Verdict::Different { changed, total }
    } else {
        Verdict::Same { changed }
    }
}

/// The new shot greyed and dimmed, with every changed pixel in solid red, so
/// a reviewer sees where the layout moved.
fn diff_image(golden: &Image, new: &Image) -> Image {
    let mut rgba = Vec::with_capacity(new.rgba.len());
    for p in 0..(new.width * new.height) as usize {
        let i = p * 4;
        if pixel_changed(&golden.rgba, &new.rgba, i) {
            rgba.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            let px = &new.rgba[i..i + 3];
            let grey = ((px[0] as u16 + px[1] as u16 + px[2] as u16) / 6) as u8;
            rgba.extend_from_slice(&[grey, grey, grey, 255]);
        }
    }
    Image {
        width: new.width,
        height: new.height,
        rgba,
    }
}

fn read_png(path: &str) -> Result<Image, String> {
    let file = File::open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    let mut dec = png::Decoder::new(BufReader::new(file));
    dec.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = dec.read_info().map_err(|e| format!("{path}: {e}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{path}: image too large"))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{path}: {e}"))?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[l, a]| [l, l, l, a])
            .collect(),
        other => return Err(format!("{path}: unsupported colour type {other:?}")),
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn write_png(path: &str, img: &Image) -> Result<(), Box<dyn std::error::Error>> {
    let file = BufWriter::new(File::create(path)?);
    let mut enc = png::Encoder::new(file, img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&img.rgba)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 200x100 dark image with a light 60x30 "panel" at (x, 20).
    fn panel_at(x: u32) -> Image {
        let (width, height) = (200, 100);
        let mut rgba = Vec::new();
        for py in 0..height {
            for px in 0..width {
                let inside = (x..x + 60).contains(&px) && (20..50).contains(&py);
                let v = if inside { 220 } else { 30 };
                rgba.extend_from_slice(&[v, v, v, 255]);
            }
        }
        Image {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn identical_shots_match() {
        assert_eq!(
            compare(&panel_at(40), &panel_at(40)),
            Verdict::Same { changed: 0 }
        );
    }

    #[test]
    fn rendering_noise_is_tolerated() {
        let mut noisy = panel_at(40);
        // Every pixel off by a little, as a different rasteriser might be.
        for b in noisy.rgba.iter_mut() {
            *b = b.saturating_add(CHANNEL_TOLERANCE);
        }
        assert_eq!(compare(&panel_at(40), &noisy), Verdict::Same { changed: 0 });
    }

    #[test]
    fn a_two_pixel_layout_shift_fails() {
        // The panel's left and right edges move: 2 columns x 30 rows each.
        match compare(&panel_at(40), &panel_at(42)) {
            Verdict::Different { changed, total } => {
                assert_eq!(changed, 120);
                assert_eq!(total, 20_000);
            }
            other => panic!("expected a difference, got {other:?}"),
        }
    }

    #[test]
    fn a_size_change_fails() {
        let mut small = panel_at(40);
        small.height = 50;
        small.rgba.truncate(200 * 50 * 4);
        assert!(matches!(
            compare(&panel_at(40), &small),
            Verdict::SizeChanged { .. }
        ));
    }

    #[test]
    fn ignored_areas_never_differ() {
        let golden = panel_at(40);
        let mut new = panel_at(42);
        // The two moved edges are columns 40-41 and 100-101.
        copy_rect(&golden, &mut new, (38, 0, 6, 100));
        copy_rect(&golden, &mut new, (98, 0, 6, 100));
        assert_eq!(compare(&golden, &new), Verdict::Same { changed: 0 });
        assert_eq!(parse_rect("1,2,3,4"), Some((1, 2, 3, 4)));
        assert_eq!(parse_rect("1,2,3"), None);
    }

    #[test]
    fn the_diff_marks_changed_pixels_red() {
        let diff = diff_image(&panel_at(40), &panel_at(42));
        let red = diff
            .rgba
            .chunks(4)
            .filter(|p| p == &[255, 0, 0, 255])
            .count();
        assert_eq!(red, 120);
    }
}
