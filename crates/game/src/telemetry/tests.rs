use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU16, Ordering};

/// A request the mock server saw.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: String,
}

/// A local stand-in for the Worker: records requests and answers each with
/// `status` (changeable while it runs).
struct Mock {
    url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    status: Arc<AtomicU16>,
}

impl Mock {
    fn start(status: u16) -> Mock {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let status = Arc::new(AtomicU16::new(status));
        let (s, st) = (Arc::clone(&seen), Arc::clone(&status));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                let mut headers = BTreeMap::new();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if let Some((k, v)) = h.split_once(':') {
                        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                    }
                }
                let len: usize = headers
                    .get("content-length")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0; len];
                let _ = reader.read_exact(&mut body);
                s.lock().unwrap().push(Seen {
                    method,
                    path,
                    headers,
                    body: String::from_utf8_lossy(&body).into(),
                });
                let code = st.load(Ordering::SeqCst);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {code} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                );
            }
        });
        Mock { url, seen, status }
    }

    fn config(&self) -> Config {
        Config::new(&self.url, "k-test:the-test-key").unwrap()
    }

    fn requests(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// Wait (up to 5 s) until `n` requests have arrived.
    fn wait_for(&self, n: usize) -> Vec<Seen> {
        for _ in 0..100 {
            if self.requests().len() >= n {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.requests()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("leader-telemetry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn yes() -> Consent {
    Consent {
        share: Some(true),
        crashes: Some(false),
    }
}

fn identity() -> Identity {
    Identity {
        id: "0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90".into(),
        secret: "ab".repeat(32),
    }
}

fn game() -> sim::Game {
    let dir = sim::find_content_dir().expect("content dir");
    let content = Arc::new(sim::Content::load_dir(dir).unwrap());
    sim::Game::new(content, 7)
}

/// Make `n` decisions, ticking telemetry after each.
fn play(t: &mut Telemetry, g: &mut sim::Game, n: usize) {
    for _ in 0..n {
        if g.is_over() {
            break;
        }
        if g.forming_government().is_some() {
            let deal = g.default_government();
            let _ = g.form_government(deal);
        } else {
            let pick = g.available_options()[0].0;
            let _ = g.choose(pick);
        }
        t.tick(g, 2.5, true);
    }
}

fn queued(t: &Telemetry) -> Vec<Item> {
    t.shared.lock().unwrap().items.clone()
}

#[test]
fn signatures_match_the_workers_vectors() {
    let v: Value = serde_json::from_str(include_str!(
        "../../../../telemetry/worker/test/vectors.json"
    ))
    .unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 3);
    for c in cases {
        let s = |k: &str| c[k].as_str().unwrap().to_string();
        let sig = sign(
            &s("key"),
            s("timestamp").parse().unwrap(),
            &s("method"),
            &s("path"),
            s("body").as_bytes(),
        );
        assert_eq!(sig, s("signature"), "case {}", s("path"));
    }
}

#[test]
fn the_privacy_page_names_every_event_key_and_file() {
    for (kind, keys) in EVENTS {
        assert!(
            PRIVACY_MD.contains(&format!("`{kind}`")),
            "docs/PRIVACY.md doesn't list the event `{kind}`"
        );
        for key in *keys {
            assert!(
                PRIVACY_MD.contains(&format!("`{key}`")),
                "docs/PRIVACY.md doesn't list the {kind} key `{key}`"
            );
        }
    }
    for kind in FILE_KINDS {
        assert!(
            PRIVACY_MD.contains(&format!("`{kind}`")),
            "docs/PRIVACY.md doesn't list the file `{kind}`"
        );
    }
}

#[test]
fn every_event_the_client_makes_is_listed() {
    let mock = Mock::start(503);
    let dir = temp_dir("listed");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    t.session_start(&[("os", json!("linux")), ("gamepad", json!(false))]);
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 400);
    assert!(g.is_over(), "the test game should end");
    t.session_end(None);
    let items = queued(&t);
    let kinds: Vec<&str> = items
        .iter()
        .filter_map(|i| i.event.as_ref().map(|e| e.kind.as_str()))
        .collect();
    for k in ["session_start", "game_start", "game_over", "session_end"] {
        assert!(kinds.contains(&k), "no {k} in {kinds:?}");
    }
    for i in &items {
        if let Some(e) = &i.event {
            let (_, keys) = EVENTS.iter().find(|(k, _)| *k == e.kind).unwrap();
            for key in e.data.keys() {
                assert!(keys.contains(&key.as_str()), "{} sent {key}", e.kind);
            }
        }
        if let Some(f) = &i.file {
            assert!(FILE_KINDS.contains(&f.kind.as_str()));
        }
    }
    // The replay and its timings, one timing per action.
    let files: Vec<&File> = items.iter().filter_map(|i| i.file.as_ref()).collect();
    let replay = files.iter().find(|f| f.kind == "replay").unwrap();
    let timing = files.iter().find(|f| f.kind == "timing").unwrap();
    let actions = sim::Replay::from_json(&replay.body).unwrap().actions.len();
    let secs: Vec<f32> = serde_json::from_str(&timing.body).unwrap();
    assert_eq!(secs.len(), actions);
    assert!(secs.iter().all(|s| (0.0..=TIMING_CAP).contains(s)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_is_queued_or_sent_without_an_answer() {
    let mock = Mock::start(202);
    let dir = temp_dir("unanswered");
    for consent in [
        Consent::default(),
        Consent {
            share: Some(true),
            crashes: None,
        },
    ] {
        let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), consent, identity());
        t.session_start(&[("os", json!("linux"))]);
        let mut g = game();
        t.game_start(&g);
        play(&mut t, &mut g, 5);
        t.session_end(Some(&g));
        t.flush();
        assert!(queued(&t).is_empty());
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(mock.requests().is_empty());
    let q = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap_or_default();
    assert!(q.trim().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A player who said yes before the totals went on the website (#290) has
/// their yes set aside on loading, so nothing goes until they answer again.
#[test]
fn an_older_yes_sends_nothing_until_asked_again() {
    let dir = temp_dir("older-yes");
    let mock = Mock::start(202);
    let old = "share_play = true\nsend_crashes = true\n";
    let s = crate::settings::Settings::from_toml(old).unwrap();
    let consent = Consent {
        share: s.share_play,
        crashes: s.send_crashes,
    };
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), consent, identity());
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 3);
    t.session_end(Some(&g));
    assert!(queued(&t).is_empty());
    assert!(mock.requests().is_empty());
    t.set_consent(yes());
    t.game_start(&g);
    assert!(!queued(&t).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn with_both_off_nothing_is_queued_and_no_request_is_made() {
    let mock = Mock::start(202);
    let dir = temp_dir("off");
    let no = Consent {
        share: Some(false),
        crashes: Some(false),
    };
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), no, identity());
    t.session_start(&[("os", json!("linux"))]);
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 5);
    t.session_end(Some(&g));
    t.flush();
    std::thread::sleep(Duration::from_millis(300));
    assert!(queued(&t).is_empty());
    assert!(mock.requests().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Which subjects a player skips is theirs alone (#625).
#[test]
fn skipped_subjects_are_never_sent() {
    let mock = Mock::start(503);
    let dir = temp_dir("skipped");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    t.session_start(&[("os", json!("linux"))]);
    let all = |c: &sim::Content| c.world.subjects.iter().map(|s| s.id.clone()).collect();
    let full = game();
    let less = full.content.skipping(&all(&full.content));
    let mut g = sim::Game::new(Arc::new(less), 7);
    t.game_start(&g);
    play(&mut t, &mut g, 3);
    crate::crash::note_game(Some(&full));
    assert!(crate::crash::noted_replay(7).is_some());
    crate::crash::note_game(Some(&g));
    assert_eq!(crate::crash::noted_replay(7), None);
    t.session_end(Some(&g));
    let items = queued(&t);
    assert!(items.iter().any(|i| i.event.is_some()));
    assert!(items.iter().all(|i| i.file.is_none()));
    let sent = serde_json::to_string(&items).unwrap();
    for s in &full.content.world.subjects {
        assert!(!sent.contains(&s.id), "{} was sent", s.id);
    }
    assert!(!sent.contains("skipped"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A game with player packs (#628) is nobody's business: no event, file or
/// crash report is about it.
#[test]
fn nothing_is_sent_about_a_game_with_packs() {
    let mock = Mock::start(503);
    let dir = temp_dir("packs");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    let plain = game();
    let pack = crate::packs::tests::example(&plain.content);
    let mut g = sim::Game::new(Arc::new(plain.content.with_packs([&pack])), 7);
    // Even straight after a game that is followed.
    t.game_start(&plain);
    let before = serde_json::to_string(&queued(&t)).unwrap();
    t.game_start(&g);
    play(&mut t, &mut g, 3);
    t.game_resumed(&g);
    play(&mut t, &mut g, 400);
    assert!(g.is_over(), "the test game should end");
    t.session_end(Some(&g));
    assert_eq!(serde_json::to_string(&queued(&t)).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn builds_without_an_endpoint_or_key_never_queue() {
    let dir = temp_dir("nokey");
    let mut t = Telemetry::start(Some(dir.clone()), None, yes(), identity());
    assert!(!t.available());
    t.session_start(&[("os", json!("linux"))]);
    let g = game();
    t.game_start(&g);
    assert!(queued(&t).is_empty());
    assert!(!dir.join(QUEUE_FILE).exists());
    // And automated runs (no folder) never do either.
    let t = Telemetry::start(
        None,
        Config::new("https://x.example", "a:b"),
        yes(),
        identity(),
    );
    assert!(!t.available());
    // Release builds only: this test build has no key compiled in.
    if option_env!("LEADER_TELEMETRY_URL").is_none() {
        assert!(Config::from_build().is_none());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_https_or_this_machine() {
    assert!(Config::new("https://t.example.workers.dev/", "k:s").is_some());
    assert!(Config::new("http://127.0.0.1:8787", "k:s").is_some());
    assert!(Config::new("http://t.example.workers.dev", "k:s").is_none());
    assert!(Config::new("https://t.example", "no-colon").is_none());
    assert!(Config::new("https://t.example", ":s").is_none());
    let c = Config::new("https://t.example/base/", "k:s").unwrap();
    assert_eq!(c.path("/v1/upload"), "/base/v1/upload");
    // Debug output never shows the key.
    let c = Config::new("https://t.example", "k:supersecret").unwrap();
    assert!(!format!("{c:?}").contains("supersecret"));
}

#[test]
fn uploads_arrive_signed_and_in_the_documented_shape() {
    let mock = Mock::start(202);
    let dir = temp_dir("upload");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    t.session_start(&[("os", json!("linux")), ("ui_scale", json!(100))]);
    let seen = mock.wait_for(1);
    assert_eq!(seen.len(), 1);
    let r = &seen[0];
    assert_eq!((r.method.as_str(), r.path.as_str()), ("POST", "/v1/upload"));
    assert_eq!(r.headers["x-key-id"], "k-test");
    let ts: u64 = r.headers["x-timestamp"].parse().unwrap();
    assert!(ts.abs_diff(unix_secs()) < 60);
    assert_eq!(
        r.headers["x-signature"],
        sign("the-test-key", ts, "POST", "/v1/upload", r.body.as_bytes())
    );
    let body: Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(body["schema_version"], 1);
    assert_eq!(body["install_id"], identity().id);
    assert_eq!(body["install_secret"], identity().secret);
    assert_eq!(body["game_version"], crate::crash::VERSION);
    let e = &body["events"][0];
    assert_eq!(e["type"], "session_start");
    assert_eq!(e["data"]["os"], "linux");
    assert!(e.get("game_id").is_none());
    assert_eq!(e["date"].as_str().unwrap().len(), 10);
    // Once stored, the queue is empty.
    for _ in 0..50 {
        if queued(&t).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(queued(&t).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_upload_body_is_stable() {
    let item = |n, event, file| Item {
        n,
        version: "v0.0.3 (abc1234)".into(),
        event,
        file,
        crash: false,
    };
    let items = vec![
        item(
            1,
            Some(Event {
                seq: 5,
                kind: "game_over".into(),
                date: "2026-12-08".into(),
                game_id: Some("6f1d2c3b-0000-4000-8000-000000000000".into()),
                data: [("cause".to_string(), json!("retired"))].into(),
            }),
            None,
        ),
        item(
            2,
            None,
            Some(File {
                kind: "timing".into(),
                id: "6f1d2c3b-0000-4000-8000-000000000000".into(),
                body: "[1.5,3]".into(),
            }),
        ),
    ];
    assert_eq!(
        upload_body(&items, &identity()),
        format!(
            "{{\"events\":[{{\"data\":{{\"cause\":\"retired\"}},\"date\":\"2026-12-08\",\"game_id\":\"6f1d2c3b-0000-4000-8000-000000000000\",\"seq\":5,\"type\":\"game_over\"}}],\
             \"files\":[{{\"body\":\"[1.5,3]\",\"id\":\"6f1d2c3b-0000-4000-8000-000000000000\",\"kind\":\"timing\"}}],\
             \"game_version\":\"v0.0.3 (abc1234)\",\"install_id\":\"{}\",\"install_secret\":\"{}\",\"schema_version\":1}}",
            identity().id,
            identity().secret
        )
    );
}

#[test]
fn offline_items_wait_and_go_once_the_server_is_back() {
    let mock = Mock::start(503);
    let dir = temp_dir("offline");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 3);
    t.flush();
    mock.wait_for(1);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!queued(&t).is_empty(), "a 503 leaves items queued");
    // They survive a restart.
    drop(t);
    let t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    assert!(!queued(&t).is_empty());
    mock.status.store(202, Ordering::SeqCst);
    let before = mock.requests().len();
    t.flush();
    mock.wait_for(before + 1);
    for _ in 0..50 {
        if queued(&t).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(queued(&t).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_queue_cap_drops_the_oldest() {
    let mut s = Shared {
        items: Vec::new(),
        next_n: 1,
        queue_path: None,
        identity: identity(),
        status: None,
    };
    let body = "x".repeat(100_000);
    for n in 0..40 {
        s.items.push(Item {
            n,
            version: "v".into(),
            event: None,
            file: Some(File {
                kind: "replay".into(),
                id: format!("{n}"),
                body: body.clone(),
            }),
            crash: false,
        });
        s.cap();
    }
    let size: usize = s
        .items
        .iter()
        .map(|i| serde_json::to_string(i).unwrap().len() + 1)
        .sum();
    assert!(size <= QUEUE_CAP);
    assert_eq!(s.items.last().unwrap().n, 39);
    assert!(s.items[0].n > 0);
    // A batch keeps to the Worker's file limit.
    assert!(s.batch().len() <= BATCH_FILES);
}

/// Leave a crash behind in `dir`, as the panic hook would, during a game
/// played from seed 7.
fn leave_a_crash(dir: &Path, t: &mut Telemetry) {
    let mut g = game();
    t.game_start(&g);
    play(t, &mut g, 3);
    let log = "The Weight of Office v0 crashed.\n\
               Time: 2026-12-13 09:00:00 UTC\n\
               Panic: no file /home/alice/.config/leader/x\n\
               At: C:\\Users\\alice\\src\\main.rs:1:1\n";
    std::fs::write(dir.join("crash-1.log"), log).unwrap();
    let facts = crate::crash::Facts {
        seed: Some(g.state.seed),
        turn: Some(g.state.turn),
        panic: "no file /home/alice/.config/leader/x".into(),
        replay: g.to_replay().map(|r| r.to_json()),
        packs: false,
    };
    std::fs::write(
        dir.join("crash-1.json"),
        serde_json::to_string(&facts).unwrap(),
    )
    .unwrap();
    std::fs::write(dir.join("last-crash.txt"), "crash-1.log").unwrap();
}

fn crashes_only() -> Consent {
    Consent {
        share: Some(false),
        crashes: Some(true),
    }
}

#[test]
fn a_crash_is_reported_once_with_its_replay_and_no_home_folder() {
    let mock = Mock::start(503);
    let dir = temp_dir("crash");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    leave_a_crash(&dir, &mut t);
    let game_id = t.track.as_ref().unwrap().game_id.clone();
    drop(t);
    // The next launch: crash reports on, "Share how I play" off.
    let t = Telemetry::start(
        Some(dir.clone()),
        Some(mock.config()),
        crashes_only(),
        identity(),
    );
    let items = queued(&t);
    assert!(items.iter().all(|i| i.is_crash()), "only the crash report");
    let events: Vec<&Event> = items.iter().filter_map(|i| i.event.as_ref()).collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "crash");
    assert_eq!(events[0].game_id.as_deref(), Some(game_id.as_str()));
    assert_eq!(events[0].data["panic"], json!("no file ~/.config/leader/x"));
    let files: Vec<&File> = items.iter().filter_map(|i| i.file.as_ref()).collect();
    let log = files.iter().find(|f| f.kind == "crash_log").unwrap();
    assert!(!log.body.contains("alice"), "{}", log.body);
    assert!(!log.body.contains("Time:"), "no time of day");
    let replay = files.iter().find(|f| f.kind == "replay").unwrap();
    assert_eq!(replay.id, game_id);
    assert!(sim::Replay::from_json(&replay.body).is_ok());
    let first = items.len();
    drop(t);
    // A second launch doesn't send it again.
    let t = Telemetry::start(
        Some(dir.clone()),
        Some(mock.config()),
        crashes_only(),
        identity(),
    );
    assert_eq!(queued(&t).len(), first);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_crash_reports_off_no_crash_is_queued() {
    let mock = Mock::start(503);
    let dir = temp_dir("crash-off");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    leave_a_crash(&dir, &mut t);
    drop(t);
    let t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    assert!(!queued(&t).iter().any(|i| i.is_crash()));
    assert!(crate::crash::unsent(&dir).is_some(), "kept for later");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn turning_sharing_off_empties_its_queue() {
    let mock = Mock::start(503);
    let dir = temp_dir("toggle");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    let g = game();
    t.game_start(&g);
    assert!(!queued(&t).is_empty());
    t.set_consent(Consent {
        share: Some(false),
        crashes: Some(false),
    });
    assert!(queued(&t).is_empty());
    let q = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
    assert!(q.trim().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_my_data_calls_the_endpoint_then_resets_the_id() {
    let mock = Mock::start(204);
    let dir = temp_dir("delete");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    assert!(t.delete_my_data());
    let seen = mock.wait_for(1);
    let r = seen.iter().find(|r| r.method == "DELETE").unwrap();
    assert_eq!(r.path, format!("/v1/install/{}", identity().id));
    assert_eq!(r.headers["x-install-secret"], identity().secret);
    let ts: u64 = r.headers["x-timestamp"].parse().unwrap();
    assert_eq!(
        r.headers["x-signature"],
        sign("the-test-key", ts, "DELETE", &r.path, b"")
    );
    for _ in 0..50 {
        if t.install_id() != identity().id {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let (fresh, status) = t.identity_and_status();
    assert_ne!(fresh.id, identity().id);
    assert!(fresh.valid());
    assert!(status.unwrap().contains("deleted"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn secrets_never_reach_the_queue_or_the_view() {
    let mock = Mock::start(503);
    let dir = temp_dir("secret");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    t.session_start(&[("os", json!("linux"))]);
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 5);
    t.session_end(Some(&g));
    let q = std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap();
    let view = t.pending();
    for text in [&q, &view] {
        assert!(!text.is_empty());
        assert!(!text.contains(&identity().secret));
        assert!(!text.contains("the-test-key"));
    }
    let game_file = std::fs::read_to_string(dir.join(GAME_FILE)).unwrap();
    assert!(!game_file.contains(&identity().secret));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_continued_game_keeps_its_id() {
    let mock = Mock::start(503);
    let dir = temp_dir("resume");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    let mut g = game();
    t.game_start(&g);
    play(&mut t, &mut g, 3);
    let id = t.track.as_ref().unwrap().game_id.clone();
    let mut t2 = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    t2.game_resumed(&g);
    assert_eq!(t2.track.as_ref().unwrap().game_id, id);
    assert_eq!(
        t2.track.as_ref().unwrap().timings.len(),
        g.state.actions.len()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_save_slot_keeps_its_own_id() {
    let mock = Mock::start(503);
    let dir = temp_dir("slots");
    let mut t = Telemetry::start(Some(dir.clone()), Some(mock.config()), yes(), identity());
    // The same seed in two slots, as with a daily challenge.
    let g = game();
    let mut ids = Vec::new();
    for slot in [0, 1] {
        t.use_slot(slot);
        t.game_start(&g);
        ids.push(t.track.as_ref().unwrap().game_id.clone());
    }
    assert_ne!(ids[0], ids[1]);
    for slot in [0, 1] {
        t.use_slot(slot);
        t.game_resumed(&g);
        assert_eq!(t.track.as_ref().unwrap().game_id, ids[slot]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn identities_are_random_and_well_formed() {
    let a = Identity::fresh();
    let b = Identity::fresh();
    assert!(a.valid() && b.valid());
    assert_ne!(a.id, b.id);
    assert_ne!(a.secret, b.secret);
    assert!(
        !Identity {
            id: "x".into(),
            secret: a.secret
        }
        .valid()
    );
}

#[test]
fn dates_are_days_only() {
    assert_eq!(date_of(0), "1970-01-01");
    assert_eq!(date_of(1_765_152_000), "2025-12-08");
    assert_eq!(date_of(951_782_400), "2000-02-29");
}

#[test]
fn the_build_key_round_trips_through_the_mask() {
    let raw = b"k2026a:some-key";
    let hidden: [u8; 15] = mix(raw);
    assert_ne!(&hidden, raw);
    assert_eq!(unmix(&hidden), raw);
}
