//! Embeds the game's pixel art into the binary, so a release build draws
//! correctly even if the shipped `content/` folder is missing a file.
//!
//! Two roots are scanned, both keyed by their path relative to the root
//! (e.g. `portraits/finance.png`):
//! - `crates/game/assets/`: art that belongs to the front-end itself.
//! - `content/portraits/`: moddable minister portraits (keyed `portraits/…`).
//! - `content/events/`: moddable dilemma pictures (keyed `events/…`).
//!
//! The list is sorted so the generated file is identical on every machine.
//!
//! It also sets `LEADER_GIT_HASH`, the short commit hash shown beside the
//! version on the title screen and in crash logs (#64). Release builds can
//! set it themselves; outside a git checkout it is "unknown".

use std::path::{Path, PathBuf};

fn pngs(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            pngs(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "png") {
            let key = path
                .strip_prefix(root)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((key, path.canonicalize().unwrap()));
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest.join("assets");
    let content = manifest.join("../../content");
    let portraits = content.join("portraits");
    let events = content.join("events");
    println!("cargo:rerun-if-changed={}", assets.display());
    println!("cargo:rerun-if-changed={}", portraits.display());
    println!("cargo:rerun-if-changed={}", events.display());

    git_hash(&manifest);

    let mut files = Vec::new();
    pngs(&assets, &assets, &mut files);
    pngs(&content, &portraits, &mut files);
    pngs(&content, &events, &mut files);
    files.sort();
    files.dedup_by(|a, b| a.0 == b.0);

    let mut src = String::from("pub(crate) static EMBEDDED: &[(&str, &[u8])] = &[\n");
    for (key, path) in &files {
        src.push_str(&format!("    ({key:?}, include_bytes!({:?})),\n", path));
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded_assets.rs");
    std::fs::write(out, src).unwrap();
}

/// Export the short commit hash, rebuilding when the checked-out commit moves.
fn git_hash(manifest: &Path) {
    println!("cargo:rerun-if-env-changed=LEADER_GIT_HASH");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(manifest)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        let dir = PathBuf::from(dir);
        println!("cargo:rerun-if-changed={}", dir.join("HEAD").display());
        if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={}", dir.join(head).display());
        }
    }
    let hash = std::env::var("LEADER_GIT_HASH")
        .ok()
        .filter(|h| !h.is_empty())
        .or_else(|| git(&["rev-parse", "--short=7", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=LEADER_GIT_HASH={hash}");
}
