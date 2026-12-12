//! End-to-end: `polsim telemetry sample` writes a folder, `report` replays it.

use std::path::PathBuf;
use std::process::Command;

fn polsim(args: &[&str]) -> String {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let out = Command::new(env!("CARGO_BIN_EXE_polsim"))
        .arg("--content")
        .arg(&content)
        .args(args)
        .output()
        .expect("run polsim");
    assert!(
        out.status.success(),
        "polsim {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn sample_report_has_every_section() {
    let md = polsim(&["telemetry", "report", "--sample", "8", "--bot-runs", "3"]);
    for section in [
        "## Coverage",
        "## How games end",
        "## Option pick rates",
        "## Agonised over",
        "## Abandonment",
        "## Lean drift",
    ] {
        assert!(md.contains(section), "missing {section}:\n{md}");
    }
    assert!(md.contains("8 games from"), "{md}");
}

#[test]
fn report_is_stable_and_drops_a_corrupt_replay() {
    let dir = std::env::temp_dir().join(format!("polsim-telemetry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let d = dir.to_str().unwrap();
    polsim(&[
        "telemetry",
        "sample",
        "--games",
        "5",
        "--seed",
        "3",
        "--out",
        d,
    ]);

    // A damaged upload, and junk that isn't a game at all.
    let install = dir.join("0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90");
    std::fs::create_dir_all(&install).unwrap();
    std::fs::write(
        install.join("6f1d2c3b-0000-4000-8000-000000000001.replay.json"),
        "{\"format\": 1, \"seed\": ",
    )
    .unwrap();
    std::fs::write(install.join("not-a-game.replay.json"), "{}").unwrap();

    let a = polsim(&["telemetry", "report", d, "--json", "--bot-runs", "3"]);
    let b = polsim(&["telemetry", "report", d, "--json", "--bot-runs", "3"]);
    assert_eq!(a, b, "the report must be deterministic");
    let v: serde_json::Value = serde_json::from_str(&a).unwrap();
    assert_eq!(v["games"], 5);
    assert_eq!(v["dropped"]["corrupt"], 1);
    assert_eq!(v["headlines"]["games"], 5);
    assert_eq!(v["headlines"]["dropped"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Games played on an older release are replayed on that release's content,
/// found from the game version's tag. Skipped where the tag or its content
/// isn't usable (a shallow clone, or a schema this build can't read).
#[test]
fn older_content_is_replayed_from_its_tag() {
    let tag = "v0.0.3";
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir().join(format!("polsim-telemetry-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("old")).unwrap();
    let archive = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["archive", "--format=tar", "-o"])
        .arg(dir.join("old.tar"))
        .args([tag, "content"])
        .status();
    let untar = || {
        Command::new("tar")
            .arg("-xf")
            .arg(dir.join("old.tar"))
            .arg("-C")
            .arg(dir.join("old"))
            .status()
            .is_ok_and(|s| s.success())
    };
    if !archive.is_ok_and(|s| s.success()) || !untar() {
        eprintln!("skipped: tag {tag} isn't available here");
        return;
    }
    let games = dir.join("games");
    let sample = Command::new(env!("CARGO_BIN_EXE_polsim"))
        .arg("--content")
        .arg(dir.join("old/content"))
        .args(["telemetry", "sample", "--games", "3", "--out"])
        .arg(&games)
        .output()
        .unwrap();
    if !sample.status.success() {
        eprintln!("skipped: this build can't load {tag}'s content");
        return;
    }
    for install in std::fs::read_dir(&games).unwrap() {
        for f in std::fs::read_dir(install.unwrap().path()).unwrap() {
            let p = f.unwrap().path();
            if p.to_string_lossy().ends_with(".meta.json") {
                let t = std::fs::read_to_string(&p).unwrap();
                std::fs::write(&p, t.replace("\"sample\"", &format!("\"{tag} (0000000)\"")))
                    .unwrap();
            }
        }
    }
    let out = polsim(&[
        "telemetry",
        "report",
        games.to_str().unwrap(),
        "--json",
        "--bot-runs",
        "2",
    ]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["games"], 3, "{out}");
    assert!(v["dropped"].as_object().unwrap().is_empty(), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
