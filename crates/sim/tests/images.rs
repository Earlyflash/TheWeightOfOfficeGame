//! Dilemma pictures (#72): the optional `image` path, its validator checks,
//! and that art never changes the content version (so saves keep loading).

use sim::Content;
use sim::validate::validate;

const WORLD: &str = r#"
[game]
title = "Test"
country = "Testland"
turns_per_term = 4
terms = 2

[[stats]]
id = "treasury"
name = "Treasury"
start = 50

[[factions]]
id = "people"
name = "People"
start = 60
weight = 1.0

[[advisors]]
id = "hawk"
name = "Hawk"
role = "Minister of Money"
"#;

fn dilemma(image: Option<&str>) -> String {
    let image = image
        .map(|i| format!("image = {i:?}\n"))
        .unwrap_or_default();
    format!(
        r#"
[[dilemma]]
id = "flood"
title = "Flood"
text = "The river is rising."
{image}
[[dilemma.options]]
label = "Open the sluices"
outcome = "The fields drown instead."
effects = {{ treasury = -5 }}
why = {{ treasury = "Compensation." }}
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Expensive."

[[dilemma.options]]
label = "Let it come"
outcome = "The town floods."
effects = {{ people = -8 }}
why = {{ people = "Homes lost." }}
[[dilemma.options.advice]]
advisor = "hawk"
stance = "against"
text = "Cruel."
"#
    )
}

fn image_issues(c: &Content) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.message.contains("image"))
        .map(|i| i.message)
        .collect()
}

fn content(image: Option<&str>) -> Content {
    Content::from_strs(WORLD, &[&dilemma(image)]).expect("parses")
}

#[test]
fn image_paths_must_be_pngs_under_events() {
    assert!(image_issues(&content(Some("events/flood.png"))).is_empty());
    for bad in [
        "flood.png",
        "events/flood.gif",
        "events/../world.toml.png",
        "/events/x.png",
    ] {
        assert_eq!(image_issues(&content(Some(bad))).len(), 1, "{bad}");
    }
}

#[test]
fn referenced_images_must_exist_in_the_content_folder() {
    let dir = std::env::temp_dir().join(format!("sim-images-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("events")).unwrap();
    let mut c = content(Some("events/flood.png"));
    c.root = Some(dir.clone());
    assert_eq!(image_issues(&c).len(), 1, "missing file is reported");
    std::fs::write(dir.join("events/flood.png"), b"png").unwrap();
    assert!(image_issues(&c).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn art_does_not_change_the_content_version() {
    assert_eq!(
        content(None).version(),
        content(Some("events/flood.png")).version()
    );
}

#[test]
fn the_shipped_content_references_only_real_images() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let c = Content::load_dir(&dir).expect("content loads");
    assert_eq!(c.root.as_deref(), Some(dir.as_path()));
    assert!(image_issues(&c).is_empty(), "{:?}", image_issues(&c));
}
