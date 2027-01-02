//! `polsim` — headless tooling. Used by humans, CI and the automation loop.
//!
//!   polsim validate            static checks (exit 1 on errors)
//!   polsim validate --pack F   check a player pack (docs/PACKS.md)
//!   polsim balance --check     Monte-Carlo bots vs balance.toml targets
//!   polsim play --seed 7       play in the terminal
//!   polsim list                content inventory
//!   polsim history             balance trend from reports/history/
//!   polsim telemetry report    replay players' uploaded games into a report

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use sim::balance::{self, BalanceReport, ChainReport, Policy};
use sim::validate::{Severity, validate};
use sim::{Content, Game};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

mod public_stats;
mod telemetry;

#[derive(Parser)]
#[command(name = "polsim", version, about)]
struct Cli {
    /// Content directory (defaults to auto-discovery of ./content)
    #[arg(long, global = true)]
    content: Option<PathBuf>,
    /// Start games in this scenario (content/scenarios/<id>.toml) for
    /// `balance` and `play`. balance.toml targets apply to the default; one
    /// with a goal also reports how often each bot meets it.
    #[arg(long, global = true)]
    scenario: Option<String>,
    /// Play as a leader who was this before politics (a `[[background]]` id
    /// in content/leader.toml), for `balance` and `play`.
    #[arg(long, global = true)]
    background: Option<String>,
    /// A player pack's folder (docs/PACKS.md), once for each. `validate`
    /// checks the pack; every other command plays with it.
    #[arg(long, global = true, value_name = "FOLDER")]
    pack: Vec<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Static content checks. Exit code 1 if any errors.
    Validate {
        #[arg(long)]
        json: bool,
        /// Treat warnings as errors.
        #[arg(long)]
        strict: bool,
    },
    /// Run bot playthroughs and report balance metrics.
    Balance {
        #[arg(long, default_value_t = 2000)]
        runs: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Policies to run (comma-separated): random,greedy,populist
        #[arg(long, default_value = "random,greedy,populist")]
        policies: String,
        /// Leave out everything scenario wins unlock: a new player's game.
        #[arg(long)]
        locked: bool,
        /// Leave out dilemmas about these subjects (ids from world.toml,
        /// comma-separated, or `all`), as a player who skips them would.
        #[arg(long, value_delimiter = ',')]
        skip: Vec<String>,
        /// Chain careers: report how each policy does in the country an
        /// earlier career left behind, after bad, average and good ones and
        /// after the worst and best twentieth. `--check` holds each to that
        /// policy's own targets.
        #[arg(long, conflicts_with_all = ["tighten", "history"])]
        chain: bool,
        /// Report how each policy does with every background the player can
        /// pick. `--check` holds each to that policy's own targets.
        #[arg(long, conflicts_with_all = ["tighten", "history", "chain", "background"])]
        backgrounds: bool,
        #[arg(long)]
        json: bool,
        /// Compare against targets and exit 1 on failure.
        #[arg(long)]
        check: bool,
        /// Rewrite the RATCHET values in the targets file to what this
        /// content achieves, only ever tightening and never past the target.
        /// Run once per release (scripts/prepare-release.sh), not in PRs.
        #[arg(long)]
        tighten: bool,
        #[arg(long, default_value = "balance.toml")]
        targets: PathBuf,
        /// Append one JSON line per policy to this file (JSON Lines).
        #[arg(long)]
        history: Option<PathBuf>,
        /// Git commit recorded in the history line (passed in by scripts).
        #[arg(long, default_value = "unknown")]
        commit: String,
        /// Free-text label recorded in the history line, e.g. the idea slug.
        #[arg(long, default_value = "")]
        label: String,
        /// Date recorded in the history line (default: today, UTC).
        #[arg(long)]
        date: Option<String>,
    },
    /// Print the balance history as a table, oldest first.
    History {
        /// History files or directories of *.jsonl files.
        #[arg(default_value = "reports/history")]
        paths: Vec<PathBuf>,
        /// Show only the last N entries.
        #[arg(long, default_value_t = 15)]
        last: usize,
        /// Only show this policy.
        #[arg(long)]
        policy: Option<String>,
    },
    /// Play in the terminal.
    Play {
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// Show the immediate effects of each option.
        #[arg(long)]
        reveal: bool,
        /// Write a replay of the game to this file when it ends or you quit.
        #[arg(long)]
        record: Option<PathBuf>,
    },
    /// Replay a recorded game turn by turn (a file from `play --record` or
    /// the GUI's `last-game.replay.json`).
    Replay {
        file: PathBuf,
        /// Stop after this many decisions.
        #[arg(long)]
        turns: Option<usize>,
    },
    /// List all dilemmas.
    List,
    /// Print the lines narration reads aloud as JSON, one `{file, text}` per
    /// clip. `scripts/gen-voice.sh` turns them into sound (docs/VOICE.md).
    VoiceLines,
    /// Print the decision tree (followups + flag links) as Mermaid.
    Graph,
    /// Pull players' uploaded games and report on them (docs/TELEMETRY.md).
    #[command(subcommand)]
    Telemetry(telemetry::TelemetryCmd),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let dir = match cli.content.or_else(sim::find_content_dir) {
        Some(d) => d,
        None => {
            eprintln!("could not find content/ (use --content or LEADER_CONTENT)");
            return ExitCode::from(2);
        }
    };
    let content = match Content::load_dir(&dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let (Cmd::Validate { json, strict }, false) = (&cli.cmd, cli.pack.is_empty()) {
        return cmd_validate_packs(&content, &cli.pack, *json, *strict);
    }
    let content = match with_packs(content, &cli.pack) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let content = match cli.scenario.as_deref() {
        None => Arc::new(content),
        Some(id) => match content.with_scenario(id) {
            Some(c) => Arc::new(c),
            None => {
                let known: Vec<&str> = content.scenarios.iter().map(|s| s.id.as_str()).collect();
                eprintln!("no scenario '{id}' (have: {})", known.join(", "));
                return ExitCode::from(2);
            }
        },
    };
    let content = match cli.background.as_deref() {
        None => content,
        Some(id) => match content.with_background(id) {
            Some(c) => Arc::new(c),
            None => {
                let known: Vec<&str> = (content.leader_choices.background.iter())
                    .map(|b| b.id.as_str())
                    .collect();
                eprintln!("no background '{id}' (have: {})", known.join(", "));
                return ExitCode::from(2);
            }
        },
    };

    match cli.cmd {
        Cmd::Validate { json, strict } => cmd_validate(&content, json, strict),
        Cmd::Balance {
            runs,
            seed,
            policies,
            locked,
            skip,
            chain,
            backgrounds,
            json,
            check,
            tighten,
            targets,
            history,
            commit,
            label,
            date,
        } => {
            let history = history.map(|path| HistoryArgs {
                path,
                commit,
                label,
                date: date.unwrap_or_else(today_utc),
            });
            let content = match skipping(content, &skip) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(2);
                }
            };
            cmd_balance(
                content,
                BalanceArgs {
                    runs,
                    seed,
                    policies: &policies,
                    locked,
                    chain,
                    backgrounds,
                    json,
                    check,
                    tighten,
                    targets: &targets,
                    history: history.as_ref(),
                },
            )
        }
        Cmd::History {
            paths,
            last,
            policy,
        } => cmd_history(&paths, last, policy.as_deref()),
        Cmd::Play {
            seed,
            reveal,
            record,
        } => cmd_play(content, seed, reveal, record.as_deref()),
        Cmd::Replay { file, turns } => cmd_replay(content, &file, turns),
        Cmd::Graph => cmd_graph(&content),
        Cmd::VoiceLines => {
            let lines = voice_lines(&content);
            println!("{}", serde_json::to_string_pretty(&lines).unwrap());
            ExitCode::SUCCESS
        }
        Cmd::Telemetry(cmd) => telemetry::run(content, cmd),
        Cmd::List => {
            for d in &content.dilemmas {
                let kind = if d.followup_only { " (followup)" } else { "" };
                println!("{:<24} {}{}  [{}]", d.id, d.title, kind, d.tags.join(","));
            }
            println!("\n{} dilemmas", content.dilemmas.len());
            for sc in &content.scenarios {
                println!("scenario {:<20} {}", sc.id, sc.name);
            }
            ExitCode::SUCCESS
        }
    }
}

fn cmd_validate(content: &Content, json: bool, strict: bool) -> ExitCode {
    let issues = validate(content);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let warnings = issues.len() - errors;
    if json {
        println!("{}", serde_json::to_string_pretty(&issues).unwrap());
    } else {
        print_issues(&issues);
        println!(
            "{} dilemmas, {errors} errors, {warnings} warnings",
            content.dilemmas.len()
        );
    }
    if errors > 0 || (strict && warnings > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `content` with the packs named by `--pack`.
fn with_packs(content: Content, folders: &[PathBuf]) -> Result<Content, String> {
    let packs = folders
        .iter()
        .map(|f| sim::packs::load(f, &content).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let out = content.with_packs(&packs);
    // Added one for each id, so a second one with the same id is dropped.
    match out.packs.len() == packs.len() {
        true => Ok(out),
        false => Err("two of these packs have the same id".into()),
    }
}

/// `validate --pack`: what is wrong with each pack, by file.
fn cmd_validate_packs(
    content: &Content,
    folders: &[PathBuf],
    json: bool,
    strict: bool,
) -> ExitCode {
    let mut all = Vec::new();
    let mut failed = false;
    for folder in folders {
        let (summary, issues) = match sim::packs::load(folder, content) {
            Ok(p) => {
                let (n, v) = (p.dilemmas.len(), p.voices.len());
                let what = format!("{} is ready to play: {n} dilemmas, {v} voices", p.info.name);
                (what, p.warnings)
            }
            Err(b) => {
                failed = true;
                (format!("{} can't be used", folder.display()), b.issues)
            }
        };
        failed |= strict && !issues.is_empty();
        if !json {
            print_issues(&issues);
            println!("{summary}, {} problems or warnings", issues.len());
        }
        all.extend(issues);
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&all).unwrap());
    }
    match failed {
        true => ExitCode::FAILURE,
        false => ExitCode::SUCCESS,
    }
}

fn print_issues(issues: &[sim::validate::Issue]) {
    for i in issues {
        let tag = match i.severity {
            Severity::Error => "ERROR",
            Severity::Warning => "warn ",
        };
        println!("{tag} {}: {}", i.location, i.message);
    }
}

/// Balance targets, read from balance.toml. Missing fields = no check.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Targets {
    #[serde(default)]
    policy: std::collections::BTreeMap<String, PolicyTargets>,
    #[serde(default)]
    max_never_fired: Option<usize>,
    #[serde(default)]
    max_dominant_options: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyTargets {
    min_win_rate: Option<f64>,
    max_win_rate: Option<f64>,
    min_mean_turns: Option<f64>,
    /// No single ending cause (other than "retired") may exceed this share.
    max_single_cause: Option<f64>,
}

/// `content` without the subjects named by `--skip`.
fn skipping(content: Arc<Content>, skip: &[String]) -> Result<Arc<Content>, String> {
    if skip.is_empty() {
        return Ok(content);
    }
    let known = || content.world.subjects.iter().map(|s| s.id.clone());
    let ids: std::collections::BTreeSet<String> = match skip {
        [all] if all == "all" => known().collect(),
        some => some.iter().cloned().collect(),
    };
    if let Some(id) = ids.iter().find(|id| !known().any(|k| k == **id)) {
        let have: Vec<String> = known().collect();
        return Err(format!("no subject '{id}' (have: {})", have.join(", ")));
    }
    Ok(Arc::new(content.skipping(&ids)))
}

struct BalanceArgs<'a> {
    runs: u64,
    seed: u64,
    policies: &'a str,
    locked: bool,
    chain: bool,
    backgrounds: bool,
    json: bool,
    check: bool,
    tighten: bool,
    targets: &'a PathBuf,
    history: Option<&'a HistoryArgs>,
}

fn cmd_balance(content: Arc<Content>, args: BalanceArgs) -> ExitCode {
    let BalanceArgs {
        runs,
        seed,
        policies,
        locked,
        chain,
        backgrounds,
        json,
        check,
        tighten,
        targets: targets_path,
        history,
    } = args;
    let unlocks = locked.then(sim::Unlocks::default);
    let mut reports = Vec::new();
    let mut chains = Vec::new();
    let mut pasts = Vec::new();
    for p in policies.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let policy: Policy = match p.parse() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        };
        if chain {
            let content = Arc::clone(&content);
            let Some(r) = balance::run_chain(content, policy, runs, seed, unlocks.clone()) else {
                eprintln!("nothing to inherit: a scenario, or no [inheritance] in world.toml");
                return ExitCode::from(2);
            };
            chains.push((p.to_string(), r));
            continue;
        }
        if backgrounds {
            let r = balance::run_backgrounds(&content, policy, runs, seed, unlocks.as_ref());
            pasts.push((p.to_string(), r));
            continue;
        }
        reports.push((
            p.to_string(),
            balance::run_with(Arc::clone(&content), policy, runs, seed, unlocks.clone()),
        ));
    }
    if chain {
        return finish_chain(&content, &chains, json, check.then_some(targets_path));
    }
    if backgrounds {
        return finish_backgrounds(&pasts, json, check.then_some(targets_path));
    }

    if json {
        let map: serde_json::Map<_, _> = reports
            .iter()
            .map(|(k, r)| (k.clone(), serde_json::to_value(r).unwrap()))
            .collect();
        println!("{}", serde_json::to_string_pretty(&map).unwrap());
    } else {
        for (_, r) in &reports {
            print_report(r);
        }
    }

    if let Some(h) = history {
        let lines: Vec<String> = reports
            .iter()
            .map(|(name, r)| history_line(h, name, seed, content.dilemmas.len(), r))
            .collect();
        if let Err(e) = append_lines(&h.path, &lines) {
            eprintln!("{}: {e}", h.path.display());
            return ExitCode::FAILURE;
        }
    }

    if !check && !tighten {
        return ExitCode::SUCCESS;
    }
    let mut text = match std::fs::read_to_string(targets_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{}: {e}", targets_path.display());
            return ExitCode::from(2);
        }
    };
    if tighten {
        let (tightened, changes) = tighten_targets(&text, &reports);
        if changes.is_empty() {
            eprintln!("tighten: no RATCHET value can move yet");
        } else {
            if let Err(e) = std::fs::write(targets_path, &tightened) {
                eprintln!("{}: {e}", targets_path.display());
                return ExitCode::FAILURE;
            }
            for c in &changes {
                eprintln!("tighten: {c}");
            }
        }
        text = tightened;
    }
    if !check {
        return ExitCode::SUCCESS;
    }
    let targets: Targets = {
        match toml::from_str(&text) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{}: {e}", targets_path.display());
                return ExitCode::from(2);
            }
        }
    };
    verdict(&check_targets(&targets, &reports))
}

fn verdict(failures: &[String]) -> ExitCode {
    if failures.is_empty() {
        eprintln!("balance: all targets met");
        ExitCode::SUCCESS
    } else {
        for f in failures {
            eprintln!("BALANCE FAIL: {f}");
        }
        ExitCode::FAILURE
    }
}

/// Print `balance --chain`, and hold it to the targets file if given one.
fn finish_chain(
    content: &Content,
    chains: &[(String, ChainReport)],
    json: bool,
    targets: Option<&PathBuf>,
) -> ExitCode {
    let kinds = |r: &ChainReport| {
        [
            ("after a bad career", r.bad.clone()),
            ("after an average career", r.average.clone()),
            ("after a good career", r.good.clone()),
            ("after the worst 1 in 20", r.worst.clone()),
            ("after the best 1 in 20", r.best.clone()),
        ]
    };
    if json {
        let map: std::collections::BTreeMap<_, _> = chains.iter().map(|(n, r)| (n, r)).collect();
        println!("{}", serde_json::to_string_pretty(&map).unwrap());
    } else {
        for (name, r) in chains {
            println!(
                "== {name} in an inherited country ({} runs each)",
                r.bad.runs
            );
            for (kind, r) in kinds(r) {
                let (win, turns) = (r.win_rate * 100.0, r.mean_turns);
                println!("   {kind:<30} win rate {win:>5.1}%, mean turns {turns:>5.1}");
            }
            println!();
        }
    }
    let groups = chains
        .iter()
        .map(|(name, r)| (name, kinds(r).map(|(kind, r)| (kind.to_string(), r))));
    // Dead content and dominant options are judged on normal games, except
    // for the dilemmas only an inherited country has.
    let ours = |id: &str| {
        let d = content.dilemma(id);
        d.is_some_and(|d| d.requires.needs_inheritance())
    };
    check_groups(groups, ours, targets)
}

/// Print `balance --backgrounds`, and hold it to the targets file if given
/// one.
fn finish_backgrounds(
    pasts: &[(String, Vec<(String, BalanceReport)>)],
    json: bool,
    targets: Option<&PathBuf>,
) -> ExitCode {
    use std::collections::BTreeMap;
    if json {
        let map: BTreeMap<_, BTreeMap<_, _>> = pasts
            .iter()
            .map(|(name, rs)| (name, rs.iter().map(|(id, r)| (id, r)).collect()))
            .collect();
        println!("{}", serde_json::to_string_pretty(&map).unwrap());
    } else {
        for (name, rs) in pasts {
            println!("== {name}, by who the leader was before");
            for (id, r) in rs {
                let (win, turns) = (r.win_rate * 100.0, r.mean_turns);
                println!("   {id:<30} win rate {win:>5.1}%, mean turns {turns:>5.1}");
                for (aim, n) in &r.aims {
                    let share = *n as f64 / r.runs.max(1) as f64 * 100.0;
                    println!("      {aim:<27} {share:>5.1}%");
                }
            }
            println!();
        }
    }
    let groups = pasts.iter().map(|(name, rs)| {
        let as_was = |(id, r): &(String, BalanceReport)| (format!("as {id}"), r.clone());
        (name, rs.iter().map(as_was))
    });
    // Dead content and dominant options are judged on normal games.
    check_groups(groups, |_| false, targets)
}

/// Hold each policy's reports, each with what kind of game it covers, to
/// that policy's own targets, and the dilemmas `judged` picks to those for
/// dead content and dominant options. No targets file = nothing to hold them to.
fn check_groups<'a, R: IntoIterator<Item = (String, BalanceReport)>>(
    groups: impl Iterator<Item = (&'a String, R)>,
    judged: impl Fn(&str) -> bool,
    targets: Option<&PathBuf>,
) -> ExitCode {
    let Some(path) = targets else {
        return ExitCode::SUCCESS;
    };
    let read = std::fs::read_to_string(path).map_err(|e| e.to_string());
    let parsed = read.and_then(|t| toml::from_str::<Targets>(&t).map_err(|e| e.to_string()));
    let targets = match parsed {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", path.display());
            return ExitCode::from(2);
        }
    };
    let each = Targets {
        max_never_fired: None,
        ..targets
    };
    let mut failures = Vec::new();
    for (name, reports) in groups {
        let mut all = Vec::new();
        for (kind, mut r) in reports {
            r.never_fired.retain(|id| judged(id));
            r.dominant_options.retain(|(id, _, _)| judged(id));
            all.push((name.clone(), r.clone()));
            let fails = check_targets(&each, &[(name.clone(), r)]);
            failures.extend(fails.iter().map(|f| format!("{kind}, {f}")));
        }
        let dead = Targets {
            max_never_fired: targets.max_never_fired,
            ..Default::default()
        };
        failures.extend(check_targets(&dead, &all));
    }
    verdict(&failures)
}

fn check_targets(t: &Targets, reports: &[(String, BalanceReport)]) -> Vec<String> {
    let mut fails = Vec::new();
    for (name, r) in reports {
        if let Some(pt) = t.policy.get(name) {
            if let Some(m) = pt.min_win_rate.filter(|m| r.win_rate < *m) {
                fails.push(format!("{name}: win rate {:.3} < min {m}", r.win_rate));
            }
            if let Some(m) = pt.max_win_rate.filter(|m| r.win_rate > *m) {
                fails.push(format!("{name}: win rate {:.3} > max {m}", r.win_rate));
            }
            if let Some(m) = pt.min_mean_turns.filter(|m| r.mean_turns < *m) {
                fails.push(format!("{name}: mean turns {:.1} < min {m}", r.mean_turns));
            }
            if let Some(m) = pt.max_single_cause {
                for (cause, n) in &r.endings {
                    let share = *n as f64 / r.runs.max(1) as f64;
                    if cause != "retired" && share > m {
                        fails.push(format!(
                            "{name}: ending '{cause}' is {:.0}% of games (max {:.0}%)",
                            share * 100.0,
                            m * 100.0
                        ));
                    }
                }
            }
        }
        if name != "random"
            && let Some(m) = t
                .max_dominant_options
                .filter(|m| r.dominant_options.len() > *m)
        {
            fails.push(format!(
                "{name}: {} dominant options (max {m}): {:?}",
                r.dominant_options.len(),
                r.dominant_options
                    .iter()
                    .map(|(d, _, _)| d)
                    .collect::<Vec<_>>()
            ));
        }
    }
    if let Some(m) = t.max_never_fired {
        let dead = dead_content(reports);
        if dead.len() > m {
            fails.push(format!(
                "{} dilemmas never fired under any policy (max {m}): {dead:?}",
                dead.len()
            ));
        }
    }
    fails
}

/// Dead content = dilemmas never reached by *any* policy.
fn dead_content(reports: &[(String, BalanceReport)]) -> Vec<&String> {
    let Some((_, first)) = reports.first() else {
        return Vec::new();
    };
    first
        .never_fired
        .iter()
        .filter(|id| reports.iter().all(|(_, r)| r.never_fired.contains(id)))
        .collect()
}

/// What the content achieves for one balance.toml key, in the key's units.
/// `section` is "" for top-level keys or the policy name for `[policy.X]`.
fn measured(section: &str, key: &str, reports: &[(String, BalanceReport)]) -> Option<f64> {
    if section.is_empty() {
        return match key {
            "max_dominant_options" => reports
                .iter()
                .filter(|(n, _)| n != "random")
                .map(|(_, r)| r.dominant_options.len())
                .max()
                .map(|n| n as f64),
            "max_never_fired" if !reports.is_empty() => Some(dead_content(reports).len() as f64),
            _ => None,
        };
    }
    let (_, r) = reports.iter().find(|(n, _)| n == section)?;
    match key {
        "min_win_rate" | "max_win_rate" => Some(r.win_rate),
        "min_mean_turns" => Some(r.mean_turns),
        "max_single_cause" => Some(
            r.endings
                .iter()
                .filter(|(c, _)| c.as_str() != "retired")
                .map(|(_, n)| *n as f64 / r.runs.max(1) as f64)
                .fold(0.0, f64::max),
        ),
        _ => None,
    }
}

/// Rewrite the values marked RATCHET (a `RATCHET` comment directly above the
/// key) to what `reports` achieve. A `max_` value only goes down and a `min_`
/// value only goes up, never past the `target N` named in the comment.
/// Rates round to 0.05 and turns to 0.5 in the loose direction, so the next
/// content change has a little room. Returns the new text and what changed;
/// comments and layout are kept.
fn tighten_targets(text: &str, reports: &[(String, BalanceReport)]) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut changes = Vec::new();
    let mut section = String::new();
    let mut comment = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let mut new_line = None;
        if let Some(rest) = trimmed.strip_prefix('#') {
            comment.push_str(rest);
            comment.push('\n');
        } else {
            if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = name.strip_prefix("policy.").unwrap_or(name).to_string();
            } else if let Some((key, value)) = trimmed.split_once('=')
                && comment.contains("RATCHET")
            {
                let key = key.trim();
                let value = value.split('#').next().unwrap_or("").trim();
                if let (Ok(current), Some(got)) =
                    (value.parse::<f64>(), measured(&section, key, reports))
                    && let Some(next) = ratchet_step(key, current, got, ratchet_target(&comment))
                {
                    let shown = if value.contains('.') {
                        let decimals = if key.contains("turns") { 1 } else { 2 };
                        format!("{next:.decimals$}")
                    } else {
                        format!("{next:.0}")
                    };
                    let where_ = if section.is_empty() {
                        key.to_string()
                    } else {
                        format!("policy.{section}.{key}")
                    };
                    changes.push(format!("{where_}: {value} -> {shown}"));
                    let indent = &line[..line.len() - line.trim_start().len()];
                    new_line = Some(format!("{indent}{key} = {shown}"));
                }
            }
            comment.clear();
        }
        out.push_str(new_line.as_deref().unwrap_or(line));
        out.push('\n');
    }
    (out, changes)
}

/// The first number after "target" in a RATCHET comment, if any.
fn ratchet_target(comment: &str) -> Option<f64> {
    let lower = comment.to_lowercase();
    let after = &lower[lower.find("target")? + "target".len()..];
    let start = after.find(|c: char| c.is_ascii_digit())?;
    let num: String = after[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    num.trim_end_matches('.').parse().ok()
}

/// The tightened value for one key, or None if it can't move.
fn ratchet_step(key: &str, current: f64, got: f64, target: Option<f64>) -> Option<f64> {
    let step = if key.contains("rate") || key.contains("cause") {
        0.05
    } else if key.contains("turns") {
        0.5
    } else {
        1.0
    };
    let snap = |x: f64| (x * 100.0).round() / 100.0;
    if key.starts_with("max_") {
        let mut next = snap((got / step - 1e-9).ceil() * step);
        if let Some(t) = target {
            next = next.max(t);
        }
        (next < current - 1e-9).then_some(next)
    } else if key.starts_with("min_") {
        let mut next = snap((got / step + 1e-9).floor() * step);
        if let Some(t) = target {
            next = next.min(t);
        }
        (next > current + 1e-9).then_some(next)
    } else {
        None
    }
}

fn print_report(r: &BalanceReport) {
    println!("== policy: {:?}  ({} runs)", r.policy, r.runs);
    println!("   win rate   {:>6.1}%", r.win_rate * 100.0);
    if let Some(met) = r.goal_met_rate {
        println!("   goal met   {:>6.1}%", met * 100.0);
    }
    if let Some(gold) = r.gold_rate {
        println!("   gold       {:>6.1}%", gold * 100.0);
    }
    println!("   mean turns {:>6.1}", r.mean_turns);
    println!("   decisions  {:>6.1}", r.mean_decisions);
    println!("   defers/game {:>5.2}", r.mean_defers);
    println!("   capital/game {:>4.2}", r.mean_spends);
    if let Some(n) = r.mean_delegated {
        println!("   delegated/game {n:>4.2}");
    }
    println!("   endings:");
    let mut endings: Vec<_> = r.endings.iter().collect();
    endings.sort_by(|a, b| b.1.cmp(a.1));
    for (cause, n) in endings {
        println!(
            "     {:<28} {:>5.1}%",
            cause,
            *n as f64 * 100.0 / r.runs.max(1) as f64
        );
    }
    for (id, went) in &r.crises {
        let games: u64 = went.values().sum();
        let share = games as f64 * 100.0 / r.runs.max(1) as f64;
        println!("   crisis {id}: in {share:.1}% of games, of which");
        for (how, n) in went {
            println!("     {how:<28} {:>5.1}%", *n as f64 * 100.0 / games as f64);
        }
    }
    for (id, went) in &r.projects {
        let games: u64 = went.values().sum();
        let share = games as f64 * 100.0 / r.runs.max(1) as f64;
        println!("   project {id}: chosen in {share:.1}% of games, of which");
        for (how, n) in went {
            println!("     {how:<28} {:>5.1}%", *n as f64 * 100.0 / games as f64);
        }
    }
    println!("   mean final values:");
    for (k, v) in &r.mean_final {
        println!("     {k:<14} {v:>6.1}");
    }
    if !r.never_fired.is_empty() {
        println!("   never fired: {}", r.never_fired.join(", "));
    }
    for (d, i, s) in &r.dominant_options {
        // An index past the last option means "Sleep on it".
        let deferred = r.dilemmas.get(d).is_some_and(|x| *i == x.pick_share.len());
        if deferred {
            println!("   dominant: {d} put off {:.0}% of the time", s * 100.0);
        } else {
            println!(
                "   dominant: {d} option {} picked {:.0}% of the time",
                i + 1,
                s * 100.0
            );
        }
    }
    println!();
}

/// Write `game`'s replay to `path`, reporting the outcome on stderr.
fn write_replay(game: &Game, path: &std::path::Path) {
    match game.to_replay() {
        Some(r) => match std::fs::write(path, r.to_json()) {
            Ok(()) => eprintln!("replay written to {}", path.display()),
            Err(e) => eprintln!("could not write {}: {e}", path.display()),
        },
        None => eprintln!("this game can't be replayed (resumed from an old save)"),
    }
}

fn cmd_replay(content: Arc<Content>, file: &std::path::Path, turns: Option<usize>) -> ExitCode {
    let replay = match std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|t| sim::Replay::from_json(&t).map_err(|e| e.to_string()))
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {}: {e}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let mut game = match replay.start(Arc::clone(&content)) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let cfg = &content.world.game;
    println!(
        "Replay: seed {}, {} actions, content {}\n",
        replay.seed,
        replay.actions.len(),
        replay.content_version
    );
    let mut decisions = 0;
    for step in 0..replay.actions.len() {
        if turns.is_some_and(|t| decisions >= t) {
            break;
        }
        let header = format!(
            "Term {}, {} {}",
            game.term(),
            cfg.turn_label,
            game.turn_in_term()
        );
        let title = game
            .current_dilemma()
            .map(|d| d.title.clone())
            .unwrap_or_default();
        match replay.apply(&mut game, step) {
            Ok(sim::Step::Polled(p)) => println!(
                "{header} · poll ({}): vote {:.1}% ({:.1}-{:.1})",
                p.tier, p.vote.estimate, p.vote.low, p.vote.high
            ),
            Ok(sim::Step::Pressed(e)) => {
                println!(
                    "{header} · press: {}  {}",
                    e.text,
                    fmt_fx(&content, &e.changes)
                )
            }
            Ok(sim::Step::Reshuffled(a)) => println!(
                "{header} · reshuffle: {} out as {}, {} in",
                a.replaces, a.role, a.name
            ),
            Ok(sim::Step::Voted(v)) => println!("{header} · {}", cabinet_vote(&game, &v)),
            Ok(sim::Step::Wrote(n)) => println!("{header} · {}", written(&n)),
            Ok(sim::Step::Answered(a)) => {
                println!(
                    "{header} · question time ({}): {}",
                    a.asked.tone.as_str(),
                    a.text
                );
            }
            Ok(sim::Step::Testified(t)) => {
                let how = t.given.reply.as_str();
                println!("{header} · under oath ({how}): {}", t.chair);
            }
            Ok(sim::Step::Swapped(e) | sim::Step::PolicySet(e) | sim::Step::ProjectMoved(e)) => {
                println!("{header} · {}", e.text)
            }
            Ok(sim::Step::Opposition) => println!("{header} · you lead the opposition"),
            Ok(sim::Step::Chose(report)) => {
                decisions += 1;
                let label = game
                    .state
                    .history
                    .iter()
                    .rev()
                    .find(|o| !o.deputy)
                    .map(|o| o.choice.clone())
                    .unwrap_or_default();
                println!("{header} · {title}\n  ▶ {label}\n  → {}", report.outcome);
                if !report.changes.is_empty() {
                    println!("    {}", fmt_fx(&content, &report.changes));
                }
                if let Some(m) = &report.deputy {
                    println!("  ✉ {}: {} ▶ {}", m.name, m.dilemma, m.choice);
                }
                for m in &report.delegated {
                    println!("  ✉ {}: {} ▶ {}", m.name, m.dilemma, m.choice);
                }
                for e in report.callbacks.iter().chain(&report.events) {
                    println!("  • {}  {}", e.text, fmt_fx(&content, &e.changes));
                }
                if let Some(b) = &report.byelection {
                    println!("  *** BY-ELECTION: {} ***", b.headline(&content));
                }
                if let Some(el) = &report.election {
                    println!(
                        "  *** ELECTION: {:.1}% — {} ***",
                        el.share,
                        verdict_word(el)
                    );
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let meters: Vec<String> = content
        .meters()
        .map(|m| format!("{} {}", m.name, game.value(&m.id)))
        .collect();
    println!("\nAfter {decisions} decisions: {}", meters.join(" | "));
    match &game.state.ending {
        Some(e) => println!("Ending: {}", e.cause()),
        None => println!("Game still in progress."),
    }
    ExitCode::SUCCESS
}

fn cmd_play(
    content: Arc<Content>,
    seed: u64,
    reveal: bool,
    record: Option<&std::path::Path>,
) -> ExitCode {
    let mut game = Game::new(Arc::clone(&content), seed);
    let code = play_loop(&content, &mut game, reveal);
    if let Some(path) = record {
        write_replay(&game, path);
    }
    code
}

fn play_loop(content: &Arc<Content>, game: &mut Game, reveal: bool) -> ExitCode {
    let cfg = &content.world.game;
    println!(
        "\n  {}\n  You are {} of {}.\n",
        cfg.title, cfg.leader_title, cfg.country
    );
    if reveal {
        println!("Hidden agendas:");
        for line in game.agenda_reveal() {
            println!("  {line}");
        }
        println!();
    }
    if let Some(d) = &content.world.dossier {
        println!("Handover file. {}", d.intro);
        for n in game.dossier() {
            println!("  {} ({}): {}", n.name, n.department, n.text);
        }
        println!("  {}\n", d.signed);
    }
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    'desk: while !game.is_over() {
        if game.forming_government().is_some() {
            let Some(report) = form_prompt(game, &mut lines) else {
                return ExitCode::SUCCESS;
            };
            println!("\n→ {}", report.outcome);
            for c in &report.consequences {
                let m = content
                    .meter(&c.meter)
                    .map(|m| m.name.as_str())
                    .unwrap_or(&c.meter);
                println!("   {m} {:+}: {}", c.delta, c.why);
            }
            for e in &report.events {
                println!("  • {}  {}", e.text, fmt_fx(content, &e.changes));
            }
            println!();
            continue;
        }
        while let Some(q) = game.question() {
            println!("\n## Question time, {}\n\n\"{}\"", q.def.topic, q.def.text);
            if !q.note.is_empty() {
                println!("   {}: \"{}\"", game.minister_name(&q.def.minister), q.note);
            }
            for (n, t) in sim::Tone::ALL.into_iter().enumerate() {
                println!("  {}. {}: \"{}\"", n + 1, t.as_str(), q.def.answer(t));
            }
            let Some(Ok(line)) = lines.next() else {
                return ExitCode::SUCCESS;
            };
            let pick = line.trim().parse::<usize>().ok();
            let Some(tone) = pick.and_then(|n| sim::Tone::ALL.get(n.wrapping_sub(1))) else {
                continue;
            };
            if let Ok(a) = game.answer(*tone) {
                println!("\n→ {} {} {}", a.text, a.truth, a.misled);
            }
        }
        while let Some(h) = game.hearing() {
            let cfg = &content.world.inquiry;
            println!("\n## {}, question {}\n", cfg.title, h.number);
            println!("About: {}\n\n\"{}\"", h.origin.title, h.text);
            if let Some((name, says)) = &h.counsel {
                println!("   {name}: \"{says}\"");
            }
            for (n, r) in sim::Reply::ALL.into_iter().enumerate() {
                println!("  {}. {}: \"{}\"", n + 1, r.as_str(), h.replies[n]);
            }
            let Some(Ok(line)) = lines.next() else {
                return ExitCode::SUCCESS;
            };
            let pick = line.trim().parse::<usize>().ok();
            let Some(reply) = pick.and_then(|n| sim::Reply::ALL.get(n.wrapping_sub(1))) else {
                continue;
            };
            if let Ok(t) = game.testify(*reply) {
                println!("\n→ {}", t.chair);
            }
        }
        let Some(d) = game.current_dilemma() else {
            break;
        };
        println!(
            "──── Term {}, {} {} ─── projected vote {:.1}% for your party",
            game.term(),
            cfg.turn_label,
            game.turn_in_term(),
            game.projected_vote()
        );
        let meters: Vec<String> = content
            .meters()
            .map(|m| format!("{} {}", m.name, game.value(&m.id)))
            .collect();
        println!("{}", meters.join(" | "));
        let cabinet: Vec<String> = content
            .world
            .advisors
            .iter()
            .filter(|a| game.in_cabinet(&a.id))
            .map(|a| format!("{} {}", game.minister_name(&a.id), game.confidence(&a.id)))
            .collect();
        println!("Cabinet confidence: {}", cabinet.join(" | "));
        if content.world.capital.max > 0 {
            println!(
                "Political capital: {} of {}",
                game.capital(),
                content.world.capital.max
            );
        }
        println!();
        println!("## {}", d.title);
        if let Some(a) = d.advisor.as_deref().and_then(|a| content.advisor(a)) {
            println!("   — briefed by {}, {}", game.minister_name(&a.id), a.role);
        }
        for para in game.briefing() {
            println!("\n{para}");
        }
        if let Some(s) = &d.classified {
            println!("\n[SECRET: not to leave this room] {}", s.reason.trim());
            println!("What the country sees: {}", s.public.trim());
        }
        println!();
        for a in game.accounts() {
            let (right, all) = game.track_record(&a.advisor);
            println!(
                "  {} ({right} of {all} accounts right): \"{}\"\n  [b {}] Believe them",
                game.minister_name(&a.advisor),
                a.text,
                a.advisor
            );
            if game.can_ask_in_writing(&a.advisor) {
                println!("  [w {}] Ask for it in writing", a.advisor);
            }
        }
        let opts = game.available_options();
        for (n, (_, c)) in opts.iter().enumerate() {
            let fx = if reveal {
                format!("  {}", fmt_fx(content, &game.option_effects(c)))
            } else {
                String::new()
            };
            println!("  [{}] {}{}", n + 1, c.label, fx);
            for a in game.advice(c) {
                let mark = match a.stance {
                    sim::content::Stance::For => "✔",
                    sim::content::Stance::Against => "✘",
                };
                println!(
                    "       {mark} {}: \"{}\"",
                    game.minister_name(&a.advisor),
                    a.text
                );
            }
        }
        let others: Vec<(String, String)> = game
            .papers()
            .iter()
            .filter(|p| p.id != d.id)
            .map(|p| {
                let who = game
                    .decides(p)
                    .map_or("a minister", |s| game.minister_name(s));
                let line = format!("{} (or leave it to {who})", p.title);
                (p.id.clone(), line)
            })
            .collect();
        for (n, (_, line)) in others.iter().enumerate() {
            println!("  [t{}] Take the other paper instead: {line}", n + 1);
        }
        let can_defer = game.can_defer();
        if can_defer {
            println!("  [s] Sleep on it (put it off, at a price)");
        }
        let can_vote = game.can_put_to_cabinet();
        if can_vote {
            println!("  [c] Put it to cabinet (they vote, you carry it out)");
        }
        if opts
            .iter()
            .any(|(i, _)| sim::Spend::ALL.iter().any(|s| game.can_spend(*i, *s)))
        {
            println!(
                "  [1m] Spend {} capital: ministers lose half the confidence. [1v] Spend {}: the worst-hit voters lose half.",
                game.capital_cost(sim::Spend::Cabinet),
                game.capital_cost(sim::Spend::Faction)
            );
        }
        let mut vote = false;
        let mut spend = None;
        let mut back = game.backing().map(str::to_string);
        let pick = loop {
            print!("> ");
            std::io::stdout().flush().ok();
            let Some(Ok(line)) = lines.next() else {
                return ExitCode::SUCCESS;
            };
            if let Ok(n) = line.trim().parse::<usize>()
                && (1..=opts.len()).contains(&n)
            {
                break opts[n - 1].0;
            }
            if line.trim() == "q" {
                return ExitCode::SUCCESS;
            }
            // "t1": open the first of the other papers.
            if let Some((id, _)) = line
                .trim()
                .strip_prefix('t')
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| others.get(n.checked_sub(1)?))
            {
                game.open_paper(id).expect("on the desk");
                println!();
                continue 'desk;
            }
            if can_defer && line.trim() == "s" {
                break usize::MAX;
            }
            if can_vote && line.trim() == "c" {
                vote = true;
                break 0;
            }
            // "b finance": believe Finance's account, then pick an option.
            if let Some(id) = line.trim().strip_prefix("b ")
                && game.accounts().iter().any(|a| a.advisor == id.trim())
            {
                println!("You believe {}.", game.minister_name(id.trim()));
                back = Some(id.trim().to_string());
                continue;
            }
            // "w finance": ask Finance to put their account in writing.
            if let Some(id) = line.trim().strip_prefix("w ")
                && game.can_ask_in_writing(id.trim())
            {
                game.back(back.as_deref()).expect("gave an account");
                let note = game.ask_in_writing(id.trim()).expect("can be asked");
                println!("{}\n", written(&note));
                continue 'desk;
            }
            // "2m" or "2v": option 2, softened with political capital.
            let (number, on) = match line.trim().strip_suffix('m') {
                Some(n) => (n, sim::Spend::Cabinet),
                None => (line.trim().trim_end_matches('v'), sim::Spend::Faction),
            };
            if let Ok(n) = number.parse::<usize>()
                && (1..=opts.len()).contains(&n)
                && game.can_spend(opts[n - 1].0, on)
            {
                spend = Some(on);
                break opts[n - 1].0;
            }
            println!("pick 1-{} (q to quit)", opts.len());
        };
        // Sleeping on it drops the choice with the dilemma.
        game.back(back.as_deref()).expect("gave an account");
        let report = if vote {
            let v = game.put_to_cabinet().expect("can be put to cabinet");
            println!("\n{}", cabinet_vote(game, &v));
            game.choose(v.option).expect("the option that carried")
        } else if pick == usize::MAX {
            game.defer().expect("deferrable")
        } else {
            game.choose_spending(pick, spend).expect("valid option")
        };
        println!("\n→ {}", report.outcome);
        for c in &report.consequences {
            let m = content
                .meter(&c.meter)
                .map(|m| m.name.as_str())
                .unwrap_or(&c.meter);
            println!("   {m} {:+}: {}", c.delta, c.why);
        }
        for cb in &report.callbacks {
            println!("  ↩ {}  {}", cb.text, fmt_fx(content, &cb.changes));
        }
        for m in report.deputy.iter().chain(&report.delegated) {
            println!(
                "\n✉ {} ({}, {}): {}\n  {} ▶ {}\n  → {}\n    {}",
                m.heading,
                m.name,
                m.temperament.as_str(),
                m.memo,
                m.dilemma,
                m.choice,
                m.outcome,
                fmt_fx(content, &m.changes)
            );
        }
        if let Some(b) = &report.byelection {
            println!("\n*** BY-ELECTION: {} ***", b.headline(content));
            for line in [b.reckoning(), b.arithmetic(content)] {
                println!("  {line}");
            }
        }
        for p in &report.papers {
            println!("   📰 {}: “{}”", p.paper, p.headline);
            if !p.opening.is_empty() {
                println!("      {}", p.opening);
            }
        }
        for c in &report.clues {
            match c.source {
                sim::ClueSource::Paper => println!("   📰 Also in the papers: {}", c.text),
                sim::ClueSource::Street => println!("   🗣 {}: “{}”", c.by, c.text),
            }
        }
        for r in &report.cabinet {
            let verb = if r.delta >= 0 {
                "approves"
            } else {
                "is unhappy"
            };
            println!(
                "   ◆ {} {verb} ({:+} confidence)",
                game.minister_name(&r.advisor),
                r.delta
            );
        }
        for ap in &report.appointments {
            println!(
                "  ★ New {}: {}, replacing {}. {}",
                ap.role, ap.name, ap.replaces, ap.bio
            );
        }
        for e in &report.events {
            let from = e
                .origin
                .as_ref()
                .map(|o| format!("  [because of: {} — \"{}\"]", o.cause(), o.choice))
                .unwrap_or_default();
            println!("  • {}  {}{from}", e.text, fmt_fx(content, &e.changes));
        }
        if let Some(el) = &report.election {
            println!(
                "\n*** ELECTION: {:.1}% — {} ***",
                el.share,
                verdict_word(el)
            );
            if let Some(count) = &el.count {
                for p in &count.parties {
                    println!("    {:<20} {:>5.1}%  {:>3} seats", p.name, p.votes, p.seats);
                }
                for line in count
                    .explain(content)
                    .into_iter()
                    .chain(game.explain_moves(el))
                {
                    println!("  {line}");
                }
            }
        }
        println!();
    }
    match &game.state.ending {
        Some(sim::Ending::Collapse { text, .. }) => println!("GAME OVER\n{text}"),
        Some(sim::Ending::LostElection { share, .. }) => {
            println!("GAME OVER\nThe voters have spoken: {share:.1}%. You concede at midnight.")
        }
        Some(sim::Ending::CabinetCollapse { .. }) => {
            println!("GAME OVER\n{}", content.world.cabinet.collapse_text)
        }
        Some(sim::Ending::Retired { terms }) => {
            println!("You leave office after {terms} terms. History will judge.")
        }
        Some(sim::Ending::Opposition { .. }) => {
            let text = content
                .world
                .election
                .opposition
                .as_ref()
                .map(|o| o.ending_text.trim().to_string())
                .unwrap_or_default();
            println!("TO BE CONTINUED\n{text}")
        }
        Some(sim::Ending::Scenario { quarters, .. }) => {
            println!("Your {quarters} quarters are up.")
        }
        None => {}
    }
    if let Some(result) = game.scenario_result() {
        println!("\n{}", result.label());
        for c in game.goal_checks() {
            println!(
                "  [{}] {}{}",
                if c.met { 'x' } else { ' ' },
                if c.gold { "Gold: " } else { "" },
                c.text
            );
        }
    }
    if game.is_over() {
        println!("\nWhat your ministers really wanted:");
        for line in game.agenda_reveal() {
            println!("  {line}");
        }
        let notes = game.dossier();
        if !notes.is_empty() {
            println!("\nThe handover file, and the truth:");
            for n in notes {
                println!(
                    "  [{}] {} (honesty {}, {})",
                    if n.right { "right" } else { "wrong" },
                    n.text,
                    n.honesty,
                    n.agenda.label().to_lowercase()
                );
            }
        }
        let told = game.briefing_reveal();
        if !told.is_empty() {
            println!("\nWhat your ministers told you, and the truth:");
            for line in told {
                println!("  {line}");
            }
        }
        for a in sim::legacy::legacy(game) {
            println!("\n── {} ── {}", a.title, a.byline);
            for p in &a.paragraphs {
                println!("  {p}");
            }
        }
    }
    ExitCode::SUCCESS
}

/// Mermaid diagram of the decision tree: followups (solid) and flag links
/// (dashed: an option sets a flag that another dilemma reads).
/// One narration clip: where it goes under `audio/voice/` (no extension)
/// and the words it speaks, exactly as the game shows them.
#[derive(Debug, Serialize)]
struct VoiceLine {
    file: String,
    text: String,
}

/// Every line the narrator reads, in content order. Empty texts are skipped.
fn voice_lines(content: &Content) -> Vec<VoiceLine> {
    let mut out = Vec::new();
    let mut add = |file: String, text: &str| {
        // Read with the first cabinet's names; the game stays silent once
        // the words on the screen name someone else.
        let text = content.name_first_ministers(text.trim());
        if !text.is_empty() {
            out.push(VoiceLine { file, text });
        }
    };
    add(
        "_shared/returning".into(),
        &content.world.defer.returning_text,
    );
    for d in &content.dilemmas {
        add(format!("{}/briefing", d.id), &d.text);
        if let Some(later) = &d.deferred {
            add(format!("{}/returning", d.id), &later.text);
        }
        for (i, c) in d.callbacks.iter().enumerate() {
            add(format!("{}/memory-{}", d.id, i + 1), &c.text);
        }
        for (i, o) in d.options.iter().enumerate() {
            add(format!("{}/option-{}", d.id, i + 1), &o.outcome);
        }
    }
    out
}

fn cmd_graph(content: &Content) -> ExitCode {
    use std::collections::{BTreeMap, BTreeSet};
    let mut setters: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in &content.dilemmas {
        let accounts = d.briefings.iter().flat_map(|b| &b.accounts);
        for f in accounts.flat_map(|a| &a.set_flags) {
            setters.entry(f).or_default().insert(d.id.as_str());
        }
        for o in &d.options {
            let mut flags: Vec<&str> = o.set_flags.iter().map(String::as_str).collect();
            for dl in &o.delayed {
                flags.extend(dl.set_flags.iter().map(String::as_str));
            }
            for cb in &o.callbacks {
                flags.extend(cb.set_flags.iter().map(String::as_str));
            }
            flags.extend(o.promise.iter().map(|p| p.flag.as_str()));
            if d.burns_source(o) {
                flags.push(sim::classified::SOURCE_BURNED);
            }
            for f in flags {
                setters.entry(f).or_default().insert(d.id.as_str());
            }
        }
    }
    println!("```mermaid\nflowchart LR");
    for d in &content.dilemmas {
        let shape = if d.followup_only {
            format!("{}([\"{}\"])", d.id, d.title.replace('"', "'"))
        } else {
            format!("{}[\"{}\"]", d.id, d.title.replace('"', "'"))
        };
        println!("  {shape}");
    }
    let mut edges = BTreeSet::new();
    for d in &content.dilemmas {
        for o in &d.options {
            if let Some(f) = &o.followup {
                edges.insert(format!(
                    "  {} -->|{}| {}",
                    d.id,
                    o.label.replace('"', "'"),
                    f
                ));
            }
        }
        let mut reads: BTreeSet<&str> = BTreeSet::new();
        reads.extend(d.requires.flags.iter().map(String::as_str));
        reads.extend(d.requires.any_flags.iter().map(String::as_str));
        for cb in &d.callbacks {
            reads.extend(cb.requires.flags.iter().map(String::as_str));
        }
        for o in &d.options {
            for cb in &o.callbacks {
                reads.extend(cb.requires.flags.iter().map(String::as_str));
            }
            reads.extend(o.breaks.iter().map(String::as_str));
        }
        for f in reads {
            for src in setters.get(f).into_iter().flatten() {
                if *src != d.id {
                    edges.insert(format!("  {src} -.->|{f}| {}", d.id));
                }
            }
        }
    }
    for x in content.crises() {
        for w in x.stage.windows(2) {
            let (a, b) = (&w[0].dilemma, &w[1].dilemma);
            edges.insert(format!("  {a} ==>|{}| {b}", x.title.replace('"', "'")));
        }
    }
    for e in edges {
        println!("{e}");
    }
    println!("```");
    ExitCode::SUCCESS
}

fn fmt_fx(content: &Content, fx: &sim::content::Effects) -> String {
    fx.iter()
        .map(|(k, v)| {
            let name = content.meter(k).map(|m| m.name.as_str()).unwrap_or(k);
            format!("{name} {v:+}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// ---------------------------------------------------------------------------
// Balance history: one JSON line per (run, policy), appended over time so the
// trend across many PRs is visible. Lives here, not in `sim`, because it is
// file I/O; the commit and date come from the caller.

struct HistoryArgs {
    path: PathBuf,
    commit: String,
    label: String,
    date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct HistoryEntry {
    date: String,
    commit: String,
    #[serde(default)]
    label: String,
    policy: String,
    runs: u64,
    seed: u64,
    dilemmas: usize,
    win_rate: f64,
    mean_turns: f64,
    /// Share of games per ending cause.
    endings: std::collections::BTreeMap<String, f64>,
    dominant: usize,
    never_fired: usize,
}

fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn history_entry(
    h: &HistoryArgs,
    policy: &str,
    seed: u64,
    dilemmas: usize,
    r: &BalanceReport,
) -> HistoryEntry {
    let n = r.runs.max(1) as f64;
    HistoryEntry {
        date: h.date.clone(),
        commit: h.commit.clone(),
        label: h.label.clone(),
        policy: policy.to_string(),
        runs: r.runs,
        seed,
        dilemmas,
        win_rate: round4(r.win_rate),
        mean_turns: round4(r.mean_turns),
        endings: r
            .endings
            .iter()
            .map(|(k, v)| (k.clone(), round4(*v as f64 / n)))
            .collect(),
        dominant: r.dominant_options.len(),
        never_fired: r.never_fired.len(),
    }
}

fn history_line(
    h: &HistoryArgs,
    policy: &str,
    seed: u64,
    dilemmas: usize,
    r: &BalanceReport,
) -> String {
    serde_json::to_string(&history_entry(h, policy, seed, dilemmas, r)).unwrap()
}

fn append_lines(path: &std::path::Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    for l in lines {
        writeln!(f, "{l}")?;
    }
    Ok(())
}

/// Today's date (UTC) as YYYY-MM-DD, without a date crate.
fn today_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil_date((secs / 86_400) as i64)
}

/// Days since 1970-01-01 → "YYYY-MM-DD" (Howard Hinnant's civil_from_days).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Read history entries from files and directories (every *.jsonl inside),
/// sorted oldest first by date, keeping file order within a date.
fn read_history(paths: &[PathBuf]) -> Result<Vec<HistoryEntry>, String> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|f| f.extension().is_some_and(|x| x == "jsonl"))
                .collect();
            inside.sort();
            files.extend(inside);
        } else {
            files.push(p.clone());
        }
    }
    let mut entries = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let e: HistoryEntry = serde_json::from_str(line)
                .map_err(|e| format!("{}:{}: {e}", f.display(), i + 1))?;
            entries.push(e);
        }
    }
    // Stable sort: same-date entries keep their file order.
    entries.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(entries)
}

fn cmd_history(paths: &[PathBuf], last: usize, policy: Option<&str>) -> ExitCode {
    let entries = match read_history(paths) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    print!("{}", history_table(&entries, last, policy));
    ExitCode::SUCCESS
}

/// The last `last` entries as a table. Δwin is the change in win rate since
/// the previous entry for the same policy (over the whole history).
fn history_table(entries: &[HistoryEntry], last: usize, policy: Option<&str>) -> String {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    let mut prev: BTreeMap<&str, f64> = BTreeMap::new();
    let mut rows = Vec::new();
    for e in entries
        .iter()
        .filter(|e| policy.is_none_or(|p| e.policy == p))
    {
        let delta = prev
            .insert(e.policy.as_str(), e.win_rate)
            .map(|p| format!("{:+.1}", (e.win_rate - p) * 100.0))
            .unwrap_or_else(|| "-".into());
        let top = e
            .endings
            .iter()
            .filter(|(c, _)| c.as_str() != "retired")
            .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(c, s)| format!("{c} {:.0}%", s * 100.0))
            .unwrap_or_else(|| "-".into());
        let commit: String = e.commit.chars().take(9).collect();
        rows.push(format!(
            "{:<10}  {:<9}  {:<28}  {:<8}  {:>5}  {:>4.1}  {:>5}  {:>5.1}  {:>3}  {:>4}  {}",
            e.date,
            commit,
            truncate(&e.label, 28),
            e.policy,
            e.dilemmas,
            e.win_rate * 100.0,
            delta,
            e.mean_turns,
            e.dominant,
            e.never_fired,
            top
        ));
    }
    let mut out = String::new();
    if rows.is_empty() {
        out.push_str("no balance history yet\n");
        return out;
    }
    let _ = writeln!(
        out,
        "{:<10}  {:<9}  {:<28}  {:<8}  {:>5}  {:>4}  {:>5}  {:>5}  {:>3}  {:>4}  top ending (not retired)",
        "date", "commit", "label", "policy", "dlmas", "win%", "Δwin", "turns", "dom", "dead"
    );
    for r in &rows[rows.len().saturating_sub(last)..] {
        let _ = writeln!(out, "{r}");
    }
    out
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

/// A hung parliament in `play`: list the deals and read the player's pick.
/// None = quit.
fn form_prompt(
    game: &mut Game,
    lines: &mut impl Iterator<Item = std::io::Result<String>>,
) -> Option<sim::TurnReport> {
    let content = Arc::clone(&game.content);
    let count = game.forming_government()?.clone();
    println!(
        "## Form a government: you hold {} of {} seats; {} are needed.",
        count.yours().seats,
        count.total_seats,
        count.majority
    );
    let offers = game.coalition_offers();
    for (n, o) in offers.iter().enumerate() {
        let courted = if o.willing { "" } else { " (courted: dearer)" };
        println!(
            "  [{}] {} ({} seats){courted}: {}  {}",
            n + 1,
            o.name,
            o.seats,
            o.ask,
            fmt_fx(&content, &o.effects)
        );
    }
    if game.minority_possible()
        && let Some(f) = &content.world.election.forming
    {
        println!(
            "  [m] Govern alone as a minority: {}  {}",
            f.minority.ask,
            fmt_fx(&content, &f.minority.effects)
        );
    }
    println!("  [o] Refuse every deal and go into opposition (ends the game)");
    println!("Partners: numbers separated by spaces, e.g. \"1 2\".");
    loop {
        print!("> ");
        std::io::stdout().flush().ok();
        let line = lines.next()?.ok()?;
        let line = line.trim();
        let government = match line {
            "q" => return None,
            "m" => sim::Government::Minority,
            "o" => sim::Government::Opposition,
            _ => {
                let picked: Option<Vec<String>> = line
                    .split_whitespace()
                    .map(|w| {
                        let n = w.parse::<usize>().ok()?;
                        offers.get(n.checked_sub(1)?).map(|o| o.party.clone())
                    })
                    .collect();
                match picked {
                    Some(partners) => sim::Government::Coalition { partners },
                    None => {
                        println!("pick partners by number, m, o or q");
                        continue;
                    }
                }
            }
        };
        match game.form_government(government) {
            Ok(r) => return Some(r),
            Err(e) => println!("{e}: together you need {} seats", count.majority),
        }
    }
}

fn verdict_word(el: &sim::game::ElectionResult) -> &'static str {
    if el.hung {
        "hung parliament"
    } else if el.won {
        "re-elected"
    } else {
        "defeated"
    }
}

/// "Ines Moravec signs: ..." or "... hedges: ...".
fn written(n: &sim::Note) -> String {
    let how = if n.signed { "signs" } else { "hedges" };
    format!("{} {how}: \"{}\"", n.minister, n.text)
}

/// "The cabinet votes. Ines Moravec: Pay; ... Carried: Pay (2 of 3 votes)."
fn cabinet_vote(game: &Game, v: &sim::CabinetVote) -> String {
    let options = game
        .content
        .dilemma(&v.dilemma)
        .map_or(&[][..], |d| &d.options[..]);
    let label = |i: usize| options.get(i).map_or("?", |c| c.label.as_str());
    let ballots: Vec<String> = v
        .ballots
        .iter()
        .map(|(a, b)| format!("{}: {}", game.minister_name(a), b.map_or("abstains", label)))
        .collect();
    format!(
        "The cabinet votes. {}. Carried: {} ({} of {} votes{})",
        ballots.join("; "),
        label(v.option),
        v.count(v.option),
        v.cast(),
        if v.tied { ", by lot" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_lines_are_unique_and_cover_every_dilemma() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let content = Content::load_dir(root).expect("content loads");
        let lines = voice_lines(&content);
        let files: std::collections::BTreeSet<&str> =
            lines.iter().map(|l| l.file.as_str()).collect();
        assert_eq!(files.len(), lines.len(), "two lines share a file");
        assert!(lines.iter().all(|l| !l.text.trim().is_empty()));
        for d in &content.dilemmas {
            assert!(files.contains(format!("{}/briefing", d.id).as_str()));
        }
    }

    #[test]
    fn civil_date_known_days() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(11_016), "2000-02-29");
        assert_eq!(civil_date(20_786), "2026-11-29");
    }

    fn entry(date: &str, policy: &str, win: f64) -> HistoryEntry {
        HistoryEntry {
            date: date.into(),
            commit: "abc1234".into(),
            label: "test".into(),
            policy: policy.into(),
            runs: 100,
            seed: 1,
            dilemmas: 10,
            win_rate: win,
            mean_turns: 20.0,
            endings: [("retired".to_string(), 0.5), ("unrest".to_string(), 0.3)]
                .into_iter()
                .collect(),
            dominant: 1,
            never_fired: 0,
        }
    }

    #[test]
    fn table_shows_trend_and_respects_last() {
        let es = vec![
            entry("2026-01-01", "greedy", 0.40),
            entry("2026-01-01", "random", 0.10),
            entry("2026-01-02", "greedy", 0.45),
        ];
        let t = history_table(&es, 10, Some("greedy"));
        assert_eq!(t.lines().count(), 3, "{t}");
        assert!(t.contains("+5.0"), "{t}");
        assert!(t.contains("unrest 30%"), "{t}");
        let t = history_table(&es, 1, None);
        assert_eq!(t.lines().count(), 2, "{t}");
        assert!(t.contains("2026-01-02"), "{t}");
        assert_eq!(history_table(&[], 5, None), "no balance history yet\n");
    }

    fn report(policy: Policy, win: f64, dominant: usize) -> BalanceReport {
        BalanceReport {
            crises: Default::default(),
            projects: Default::default(),
            aims: Default::default(),
            lost_by_type: Default::default(),
            lost_by_region: Default::default(),
            policy,
            runs: 100,
            win_rate: win,
            goal_met_rate: None,
            gold_rate: None,
            mean_turns: 20.0,
            mean_decisions: 20.0,
            mean_defers: 0.0,
            mean_spends: 0.0,
            mean_delegated: None,
            endings: [("retired".to_string(), 60), ("unrest".to_string(), 40)]
                .into_iter()
                .collect(),
            mean_final: Default::default(),
            dilemmas: Default::default(),
            never_fired: Vec::new(),
            dominant_options: (0..dominant).map(|i| (format!("d{i}"), 0, 0.99)).collect(),
        }
    }

    const TARGETS: &str = "\
# RATCHET: never raise it. Long-term target: 2.
max_dominant_options = 5
max_never_fired = 3

[policy.greedy]
min_win_rate = 0.30

[policy.populist]
# Chasing votes should be risky.
# RATCHET: target 0.65.
max_win_rate = 0.80
";

    #[test]
    fn tighten_only_moves_ratchets_toward_target() {
        let reports = vec![
            ("greedy".to_string(), report(Policy::Greedy, 0.9, 1)),
            ("populist".to_string(), report(Policy::Populist, 0.712, 0)),
        ];
        let (text, changes) = tighten_targets(TARGETS, &reports);
        assert_eq!(changes.len(), 2, "{changes:?}");
        // Clamped at the target, not the measured 1.
        assert!(text.contains("max_dominant_options = 2\n"), "{text}");
        // 0.712 rounds up to 0.75, leaving room for the next change.
        assert!(text.contains("max_win_rate = 0.75\n"), "{text}");
        // Not marked RATCHET: untouched, though content beats them.
        assert!(text.contains("max_never_fired = 3\n"), "{text}");
        assert!(text.contains("min_win_rate = 0.30\n"), "{text}");
        // Comments survive and the result still parses.
        assert!(text.contains("# RATCHET: target 0.65."), "{text}");
        let t: Targets = toml::from_str(&text).unwrap();
        assert_eq!(t.max_dominant_options, Some(2));
    }

    #[test]
    fn tighten_never_loosens() {
        let reports = vec![
            ("greedy".to_string(), report(Policy::Greedy, 0.5, 9)),
            ("populist".to_string(), report(Policy::Populist, 0.95, 0)),
        ];
        let (text, changes) = tighten_targets(TARGETS, &reports);
        assert!(changes.is_empty(), "{changes:?}");
        assert_eq!(text, TARGETS);
    }

    #[test]
    fn ratchet_step_rounds_loosely_and_stops_at_target() {
        assert_eq!(ratchet_step("max_win_rate", 0.8, 0.70, None), Some(0.70));
        assert_eq!(ratchet_step("max_win_rate", 0.8, 0.701, None), Some(0.75));
        assert_eq!(
            ratchet_step("max_win_rate", 0.8, 0.5, Some(0.65)),
            Some(0.65)
        );
        assert_eq!(ratchet_step("max_win_rate", 0.8, 0.79, None), None);
        assert_eq!(ratchet_step("min_mean_turns", 12.0, 14.7, None), Some(14.5));
        assert_eq!(
            ratchet_step("min_mean_turns", 12.0, 14.7, Some(13.0)),
            Some(13.0)
        );
        assert_eq!(ratchet_target("RATCHET: target 0.65.\n"), Some(0.65));
        assert_eq!(ratchet_target("Long-term target: 2.\n"), Some(2.0));
        assert_eq!(ratchet_target("RATCHET only\n"), None);
    }

    #[test]
    fn entry_round_trips_through_json() {
        let e = entry("2026-01-01", "greedy", 0.4);
        let line = serde_json::to_string(&e).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<HistoryEntry>(&line).unwrap(), e);
    }
}
