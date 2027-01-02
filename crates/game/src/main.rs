//! Desktop front-end — Prototype A, "The Desk".
//! A thin view over `sim::Game`: all rules live in the sim crate.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod audio;
mod crash;
mod daylight;
mod expect;
mod fit;
mod keys;
mod lang;
#[cfg(test)]
mod lang_lint;
mod memory;
mod music;
mod packs;
mod pad;
mod palette_css;
mod pictures;
mod portraits;
mod profile;
mod replay;
mod save;
mod screens;
mod screenshot;
mod seeds;
mod settings;
mod style;
#[cfg(test)]
mod style_lint;
mod telemetry;
mod thinking;
mod voice;
mod widgets;

use eframe::egui::{self, RichText};
use portraits::Portraits;
use save::Careers;
use settings::{Settings, WindowMode};
use sim::{Content, Game, TurnReport};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use style::{Type, TypeExt, palette, setup_style};
use widgets::View;

/// A made-up crisis for screenshots and tests (`--crisis`).
pub(crate) const CRISIS_FIXTURE: &str = include_str!("../fixtures/crisis.toml");

/// Command-line options. Mostly for automation: `--screenshot` lets agents
/// and CI capture the UI without a human.
#[derive(Default, Clone)]
struct Args {
    seed: Option<u64>,
    /// Make this many choices automatically before showing the UI.
    autoplay: u32,
    /// Leave the last autoplay result on screen (report card) instead of
    /// continuing to the next dilemma.
    stop_on_report: bool,
    estimates: bool,
    /// `--briefed`: ministers brief the numbers (#240).
    briefed: bool,
    /// `--hidden-stats` / `--show-stats`: words or exact numbers for this
    /// run, whatever the settings say.
    hidden_stats: Option<bool>,
    /// Commission this poll tier after autoplay, `:region` or `:wealth`
    /// after it for a breakdown (for screenshots).
    poll: Option<String>,
    /// Sack this minister (advisor id) in a reshuffle after autoplay.
    reshuffle: Option<String>,
    /// Swap these two ministers (advisor ids, `A,B`) on Reshuffle night
    /// after autoplay.
    swap: Option<String>,
    /// Pick this minister (advisor id) in the phone's reshuffle list, so a
    /// screenshot shows who could replace them.
    sack_pick: Option<String>,
    /// Resume the saved game straight away, skipping the title screen.
    resume: bool,
    /// With `--screenshot`, capture the splash instead of the main menu.
    splash: bool,
    /// UI zoom factor (1.0 = 100%), e.g. to check art stays crisp at 150%.
    ui_scale: Option<f32>,
    /// Window size in points, e.g. `1280x720`, to check small screens.
    size: Option<[f32; 2]>,
    /// Select this option (0-based) of the current dilemma, for screenshots.
    select: Option<usize>,
    /// With `--select`: political capital set aside for it, for screenshots
    /// (`--spend cabinet|voters`, #81); with `--report`, take it too.
    spend: Option<sim::Spend>,
    /// Believe this minister's account of the dilemma autoplay stops on
    /// (`--back ID`, #210).
    back: Option<String>,
    /// Ask this minister to put their account in writing (`--write ID`, #624).
    write: Option<String>,
    /// Start with the chronicle panel shown.
    chronicle: bool,
    /// Start in the classic (plain) layout.
    classic: bool,
    /// Turn off the countdown on breaking-news dilemmas.
    no_timers: bool,
    /// `--colours colourblind|high-contrast|standard`: the palette for this
    /// run, whatever the settings say.
    colours: Option<style::Colours>,
    /// Less animation for this run.
    reduced_motion: bool,
    /// `--font dyslexic|readable`: the body font for this run.
    font: Option<style::BodyFont>,
    /// `--line-spacing normal|relaxed|wide` for this run.
    line_spacing: Option<style::LineSpacing>,
    /// `--skip-subjects a,b`: the subjects this run's games leave out.
    skip_subjects: Option<String>,
    /// `--title-building random|old-assembly|river-hall|spire-palace|
    /// glass-forum|high-senate`: the parliament on the title screen for
    /// this run. Automated runs show the Old Assembly unless told.
    title_building: Option<screens::TitleBuilding>,
    /// Start new games in this scenario (an id from content/scenarios).
    scenario: Option<String>,
    /// Every scenario can be picked, whatever the profile says
    /// (`--unlock-all`), for testing and screenshots.
    unlock_all: bool,
    /// Open on the "Choose your start" screen (for screenshots).
    choose_start: bool,
    /// Open on the "Your leader" screen (for screenshots).
    your_leader: bool,
    /// Play as the leader the "Your leader" screen starts with, even in
    /// an automated run (`--leader`), for screenshots.
    leader: bool,
    /// Who the leader was before politics (`--background ID`, from
    /// content/leader.toml), on that screen and in automated runs.
    background: Option<String>,
    /// Start with the pollsters' window open (the phone picked up).
    phone: bool,
    /// Start with the in-tray open (the dilemmas you put off).
    tray: bool,
    /// Start with the Ministries overview open (#97).
    ministries: bool,
    /// Start with the statistics bureau's bulletin open (#241).
    bulletin: bool,
    /// Start with the voters' mood by region open (#234).
    moods: bool,
    /// `--crisis`: play with the made-up crisis in `fixtures/crisis.toml`
    /// added (#570), which starts on the second turn, for screenshots.
    crisis: bool,
    /// Start with the running crisis's folder open (`--crisis-folder`).
    crisis_folder: bool,
    /// `--budget [ID:LEVEL,..]`: open a year on its budget (#203), with the
    /// sliders at these levels, counted from 1, for screenshots. An
    /// automated run otherwise leaves the budget as it stands.
    budget: Option<Vec<(String, usize)>>,
    /// `--questions [TONE,..]`: open on question time (#208), if the chamber
    /// sits, with these answers given and the last one's landing on show.
    /// An automated run otherwise stays away.
    questions: Option<Vec<sim::Tone>>,
    /// `--inquiry [ask][,truth|half|dont..]`: switch the inquiry on (#727)
    /// and stop autoplay when it sits, at the door, or with `ask` in front
    /// of the chair, or after these answers. With three of them and
    /// `--report`, autoplay goes on to its report, or with `--expect over`
    /// too, to the end of the game. Autoplay then believes
    /// one minister wherever they disagree, asks for it in writing, and
    /// answers question time.
    inquiry: Option<InquiryShot>,
    /// `--byelections`: hold them (#242). An automated run otherwise has
    /// none, so its seeds keep showing what they were picked for.
    byelections: bool,
    /// `--projects [N]`: stop on the sheet of great projects (#578), with
    /// the Nth picked.
    projects: Option<Option<usize>>,
    /// `--fund ID[:pause|resume|protect|cancel]`: put your name to this great
    /// project when it is offered during autoplay, and with `--budget` start
    /// the sheet on that choice about it.
    fund: Option<String>,
    /// `--papers [N]`: stop on the choice between an evening's papers (#568),
    /// with sheet N (from 0) picked. An automated run otherwise has the
    /// first paper open.
    papers: Option<Option<usize>>,
    /// Open on a new game's handover file, or with `--autoplay` its window
    /// (`--handover`, #446), for screenshots.
    handover: bool,
    /// Autoplay sleeps on the first N dilemmas it may put off (screenshots
    /// of the in-tray and returning dilemmas).
    sleep: u32,
    /// Put the dilemma autoplay stops on to a cabinet vote; with `--report`,
    /// carry it out too (`--vote`, #447).
    vote: bool,
    /// Start with the pause menu open (`--pause`), or its options page
    /// (`--pause-options`), for screenshots.
    pause: Option<screens::Page>,
    /// Open the options window on this tab (`--options [TAB[:ROW]]`, ROW
    /// focusing that row from 1), from the
    /// title or, with `--pause`, from the pause menu, for screenshots.
    options: Option<(screens::Tab, usize)>,
    /// Show the first-game guide from this note (0-based) even in an
    /// automated run (`--guide [N]`), for screenshots.
    guide: Option<usize>,
    /// Open the "How to play" page on the title screen.
    how_to_play: bool,
    /// Step through this replay file (`--autoplay N` stops after N decisions).
    replay: Option<std::path::PathBuf>,
    /// Show this much of election night's seat count (0 to 1) instead of
    /// animating it. `--screenshot` defaults to the full count.
    seats: Option<f32>,
    /// Autoplay through hung parliaments by signing the default deal, so
    /// `--autoplay` can reach the game-over card.
    form_default: bool,
    /// With `--form-default`, sign with the first N partners on offer
    /// instead, when they make a majority.
    partners: usize,
    /// After `--autoplay`, exit with code 3 unless the game reached its
    /// ending, and print how it ended (CI's autoplay matrix, #284).
    expect_over: bool,
    /// Go on from an election turn's paper to election night (with
    /// `--autoplay` and `--report`), for screenshots.
    election_night: bool,
    /// `--to-election`: end `--autoplay` early, on the first turn that
    /// holds a general election, so screenshots of the election paper and
    /// election night don't drift when content moves seed 3's path (#415).
    to_election: bool,
    /// Open the game-over card on the decision map, scrolled to it, with
    /// the busiest decision's tooltip showing, for screenshots.
    decision_map: bool,
    /// Open the game-over card on this page (`verdict`, `score`, `history`,
    /// `record`, `legacy` or `road`), for screenshots.
    over_page: Option<screens::OverPage>,
    /// Open this list in the left panel (`--meters factions|cabinet`), for
    /// screenshots.
    meters: Option<widgets::MeterList>,
    /// Open the turn report on this page (`resignation`, `front`, `memo`,
    /// `note`, `note-2`, `byelection`, `papers`, `inside`, `cabinet`, `appointment` or
    /// `street`), for
    /// screenshots. An "Error:" line if the report has no such page.
    report_page: Option<Result<widgets::ReportPage, String>>,
    /// Print an "Error:" line unless this is where autoplay stops
    /// (`--expect dilemma:ID|raid:ID|papers:N|crisis:N|warning|record|kept|revealed|government|budget|projects|questions|hearing[:ID]|proved:KIND|independent|over|win`, #548).
    expect: Vec<expect::Expect>,
    /// `--find-seed`: instead of opening the window, look for a seed that
    /// gives `--report-page` and `--expect` what they ask for.
    find_seed: bool,
    /// After autoplay, show the calendar between the last two turns held
    /// at this many seconds (`--calendar [S]`), for screenshots.
    calendar: Option<f32>,
    /// Hold the red box at this many seconds into its opening
    /// (`--red-box [S]`, default 0: shut), for screenshots.
    red_box: Option<f32>,
    /// Play the cabinet-room prototype instead of the game.
    cabinet_room: bool,
    /// Fast-forward the cabinet-room scene by this many seconds.
    scene_time: Option<f32>,
    /// Open the credits page on the title screen.
    credits: bool,
    /// Open "Your record" on this tab (`--record
    /// [endings|dilemmas|career|compare]`)
    /// on the title screen, after any `--autoplay`, for screenshots.
    record: Option<screens::RecordTab>,
    /// Games to have finished already (`--past-games N`, seeds 1 to N), for
    /// screenshots of the comparison.
    past_games: u64,
    /// `--inherit`: take over the country the last of `--past-games` left
    /// (#573), for screenshots. Opens on what you inherit, picks its row
    /// with `--choose-start` and plays it with `--autoplay`; the past games
    /// follow one another too.
    inherit: bool,
    /// Open the game-over card's Record page on the comparison
    /// (`--compare`), for screenshots.
    compare: bool,
    /// `--memoirs write|blame|reviews`: where your memoirs open on the
    /// game-over card's History page, for screenshots.
    memoirs: Option<screens::MemoirShot>,
    /// `--hardest legacy|ask|pick|card|secret|story`: invent the time spent
    /// on each autoplayed decision and open the page about the hardest one
    /// on the game-over card there (#699), for screenshots.
    hardest: Option<Result<screens::HardestShot, String>>,
    /// Open "Play a seed" on the title screen (`--seeds`), for screenshots.
    seeds: bool,
    /// Open "Player packs" on the title screen (`--packs`), for
    /// screenshots.
    packs: bool,
    /// Play with every pack in the packs folder (`--use-packs`).
    use_packs: bool,
    /// Open the Careers card on the title screen (`--careers
    /// [new|delete]`: choosing a slot for a new game, or deleting one),
    /// for screenshots.
    careers: Option<screens::CareersState>,
    /// The slot (from 0) an automated run saves to (`--slot N`, from 1).
    slot: Option<usize>,
    /// Panic on the first frame, to test the crash log.
    crash: bool,
    /// Show the telemetry consent card (`--consent`), with these answers
    /// picked (`--consent share,dont`), for screenshots.
    consent: Option<telemetry::Consent>,
    /// `--consent again`: only the play question, asked once more (#290).
    consent_again: bool,
    /// Open the privacy page (`--privacy`), for screenshots.
    privacy: bool,
    /// Paint only the empty office (`--office-scene winter,night`), for
    /// the website's scene renders.
    office_scene: Option<screens::Still>,
    /// Paint only the title screen's backdrop, with no name or menu
    /// (`--title-scene`, with `--title-building`), for the website.
    title_scene: bool,
    /// `--lang CODE`: the game in the language of content/lang/CODE.toml, or
    /// the made-up `test` one, for this run (#79).
    lang: Option<String>,
    screenshot: Option<std::path::PathBuf>,
}

impl Args {
    fn parse() -> Self {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1).peekable();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--seed" => a.seed = it.next().and_then(|v| v.parse().ok()),
                "--autoplay" => a.autoplay = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                "--report" => a.stop_on_report = true,
                "--estimates" => a.estimates = true,
                "--briefed" => a.briefed = true,
                "--hidden-stats" => a.hidden_stats = Some(true),
                "--show-stats" => a.hidden_stats = Some(false),
                "--poll" => a.poll = it.next(),
                "--reshuffle" => a.reshuffle = it.next(),
                "--swap" => a.swap = it.next(),
                "--sack-pick" => a.sack_pick = it.next(),
                "--continue" => a.resume = true,
                "--splash" => a.splash = true,
                "--ui-scale" => a.ui_scale = it.next().and_then(|v| v.parse().ok()),
                "--size" => a.size = it.next().and_then(|v| parse_size(&v)),
                "--select" => a.select = it.next().and_then(|v| v.parse().ok()),
                "--spend" => {
                    a.spend = match it.next().as_deref() {
                        Some("cabinet") => Some(sim::Spend::Cabinet),
                        Some("voters") => Some(sim::Spend::Faction),
                        _ => None,
                    }
                }
                "--back" => a.back = it.next(),
                "--write" => a.write = it.next(),
                "--chronicle" => a.chronicle = true,
                "--classic" => a.classic = true,
                "--no-timers" => a.no_timers = true,
                "--colours" | "--colors" => {
                    a.colours = it.next().and_then(|v| style::Colours::parse(&v));
                }
                "--reduced-motion" => a.reduced_motion = true,
                "--font" => a.font = it.next().and_then(|v| style::BodyFont::parse(&v)),
                "--skip-subjects" => a.skip_subjects = it.next(),
                "--line-spacing" => {
                    a.line_spacing = it.next().and_then(|v| style::LineSpacing::parse(&v));
                }
                "--title-building" => {
                    a.title_building = it.next().and_then(|v| screens::TitleBuilding::parse(&v));
                }
                "--election-night" => a.election_night = true,
                "--to-election" => a.to_election = true,
                "--decision-map" => a.decision_map = true,
                "--report-page" => {
                    let name = it.next().unwrap_or_default();
                    a.report_page = Some(expect::parse_page(&name));
                }
                "--expect" => {
                    let what = it.next().unwrap_or_default();
                    a.expect.push(expect::Expect::parse(&what));
                }
                "--find-seed" => a.find_seed = true,
                "--byelections" => a.byelections = true,
                "--over-page" => a.over_page = it.next().and_then(|p| screens::OverPage::parse(&p)),
                "--memoirs" => a.memoirs = it.next().and_then(|v| screens::MemoirShot::parse(&v)),
                "--hardest" => {
                    let what = it.next().unwrap_or_default();
                    a.hardest = Some(screens::HardestShot::parse(&what).ok_or(what));
                }
                "--meters" => a.meters = it.next().and_then(|v| widgets::MeterList::parse(&v)),
                "--phone" => a.phone = true,
                "--tray" => a.tray = true,
                "--ministries" => a.ministries = true,
                "--bulletin" => a.bulletin = true,
                "--moods" => a.moods = true,
                "--crisis" => a.crisis = true,
                "--crisis-folder" => a.crisis_folder = true,
                "--budget" => {
                    let picks = it.peek().filter(|t| !t.starts_with("--")).cloned();
                    if picks.is_some() {
                        it.next();
                    }
                    a.budget = Some(parse_budget(picks.as_deref()));
                }
                "--questions" => {
                    let tones = it.peek().filter(|t| !t.starts_with("--")).cloned();
                    if tones.is_some() {
                        it.next();
                    }
                    a.questions = Some(parse_tones(tones.as_deref()));
                }
                "--inquiry" => {
                    let asked = it.peek().filter(|t| !t.starts_with("--")).cloned();
                    if asked.is_some() {
                        it.next();
                    }
                    a.inquiry = Some(InquiryShot::parse(asked.as_deref()));
                }
                "--projects" => {
                    let n = it.peek().and_then(|t| t.parse().ok());
                    if n.is_some() {
                        it.next();
                    }
                    a.projects = Some(n);
                }
                "--fund" => a.fund = it.next(),
                "--papers" => {
                    let n = it.peek().and_then(|t| t.parse().ok());
                    if n.is_some() {
                        it.next();
                    }
                    a.papers = Some(n);
                }
                "--handover" => a.handover = true,
                "--vote" => a.vote = true,
                "--sleep" => a.sleep = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                "--pause" => a.pause = Some(screens::Page::Main),
                "--pause-options" => a.pause = Some(screens::Page::Options),
                "--options" => {
                    // `TAB` or `TAB:N`, where N focuses the Nth row (#195).
                    let pick = it.peek().and_then(|t| {
                        let (tab, row) = t.split_once(':').unwrap_or((t, ""));
                        Some((screens::Tab::parse(tab)?, row.parse().unwrap_or(0)))
                    });
                    if pick.is_some() {
                        it.next();
                    }
                    a.options = Some(pick.unwrap_or_default());
                }
                "--guide" => {
                    let n = it.peek().and_then(|t| t.parse().ok());
                    if n.is_some() {
                        it.next();
                    }
                    a.guide = Some(n.unwrap_or(0));
                }
                "--how-to-play" => a.how_to_play = true,
                "--credits" => a.credits = true,
                "--record" => {
                    let tab = it.peek().and_then(|t| screens::RecordTab::parse(t));
                    if tab.is_some() {
                        it.next();
                    }
                    a.record = Some(tab.unwrap_or_default());
                }
                "--past-games" => {
                    a.past_games = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                }
                "--compare" => a.compare = true,
                "--inherit" => a.inherit = true,
                "--seeds" => a.seeds = true,
                "--packs" => a.packs = true,
                "--use-packs" => a.use_packs = true,
                "--careers" => {
                    let page = it.peek().and_then(|t| screens::CareersState::parse(t));
                    if page.is_some() {
                        it.next();
                    }
                    a.careers = Some(page.unwrap_or_default());
                }
                "--slot" => {
                    let n = it.next().and_then(|v| v.parse::<usize>().ok());
                    a.slot = n.filter(|n| (1..=save::SLOTS).contains(n)).map(|n| n - 1);
                }
                "--crash" => a.crash = true,
                "--consent" => {
                    let picked = it.peek().filter(|t| !t.starts_with("--")).cloned();
                    if picked.is_some() {
                        it.next();
                    }
                    a.consent_again = picked.as_deref() == Some("again");
                    a.consent = Some(parse_consent(picked.as_deref()));
                }
                "--privacy" => a.privacy = true,
                "--replay" => a.replay = it.next().map(Into::into),
                "--scenario" => a.scenario = it.next(),
                "--calendar" => {
                    let t = it.peek().and_then(|t| t.parse().ok());
                    if t.is_some() {
                        it.next();
                    }
                    a.calendar = Some(t.unwrap_or(f32::MAX));
                }
                "--red-box" => {
                    let t = it.peek().and_then(|t| t.parse().ok());
                    if t.is_some() {
                        it.next();
                    }
                    a.red_box = Some(t.unwrap_or(0.0));
                }
                "--form-default" => a.form_default = true,
                "--partners" => a.partners = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                "--expect-over" => a.expect_over = true,
                "--seats" => a.seats = it.next().and_then(|v| v.parse().ok()),
                "--unlock-all" => a.unlock_all = true,
                "--choose-start" => a.choose_start = true,
                "--your-leader" => a.your_leader = true,
                "--leader" => a.leader = true,
                "--background" => a.background = it.next(),
                "--cabinet-room" => a.cabinet_room = true,
                "--scene-time" => a.scene_time = it.next().and_then(|v| v.parse().ok()),
                "--screenshot" => a.screenshot = it.next().map(Into::into),
                "--title-scene" => a.title_scene = true,
                "--lang" => a.lang = it.next(),
                "--office-scene" => {
                    a.office_scene = it.next().and_then(|v| screens::Still::parse(&v))
                }
                "--export-palette" => match it.next().as_deref() {
                    Some("css") => {
                        print!("{}", palette_css::css());
                        std::process::exit(0);
                    }
                    other => {
                        eprintln!("--export-palette: unknown format {other:?} (try css)");
                        std::process::exit(2);
                    }
                },
                "--help" | "-h" => {
                    println!(
                        "leader [--seed N] [--autoplay N] [--report] [--estimates] [--briefed] [--hidden-stats] [--poll TIER[:region|wealth]] [--reshuffle ID] [--swap A,B] [--sack-pick ID] [--continue] [--splash] [--ui-scale F] [--size WxH] [--select N [--spend cabinet|voters]] [--back ID] [--write ID] [--chronicle] [--classic] [--no-timers] [--meters factions|cabinet] [--phone] [--tray] [--ministries] [--bulletin] [--moods] [--crisis [--crisis-folder]] [--budget [ID:LEVEL,..]] [--projects [N]] [--fund ID[:MOVE]] [--questions [TONE,..]] [--inquiry [ask][,truth|half|dont..]] [--byelections] [--papers [N]] [--handover] [--sleep N] [--vote] [--pause] [--pause-options] [--options [TAB[:ROW]]] [--scenario ID] [--unlock-all] [--choose-start] [--your-leader] [--leader] [--background ID] [--memoirs write|blame|reviews] [--hardest legacy|ask|pick|card|secret|story] [--guide [N]] [--how-to-play] [--credits] [--record [endings|dilemmas|career]] [--past-games N [--inherit]] [--seeds] [--packs] [--use-packs] [--careers [new|delete]] [--slot N] [--crash] [--consent [SHARE,CRASHES|again]] [--privacy] [--replay FILE] [--seats F] [--to-election] [--form-default] [--partners N] [--expect-over] [--report-page NAME] [--expect dilemma:ID|raid:ID|papers:N|crisis:N|warning|record|kept|revealed|government|budget|projects|questions|hearing[:ID]|proved:note|proved:out|proved:witness|proved:record|independent|over|win] [--find-seed] [--calendar [S]] [--red-box [S]] [--cabinet-room [--scene-time S]] [--screenshot out.png] [--office-scene SEASON,LIGHT] [--lang CODE] [--export-palette css]"
                    );
                    println!(
                        "Hidden stats are on by default; --show-stats starts with exact numbers."
                    );
                    std::process::exit(0);
                }
                other => eprintln!("ignoring unknown argument: {other}"),
            }
        }
        a
    }

    /// Whether this run leaves out by-elections. A replay has whatever the
    /// game it replays had.
    fn skips_byelections(&self) -> bool {
        self.automated() && self.replay.is_none() && !self.byelections
    }

    /// Autoplay, screenshot and replay runs: no saving, no settings file.
    fn automated(&self) -> bool {
        self.autoplay > 0 || self.screenshot.is_some() || self.replay.is_some() || self.find_seed
    }
}

/// `--consent share,dont`: the answers to show picked on the card, in
/// order "Share how I play?" then "Send crash reports?" (`share`/`send` or
/// `dont`); missing means unanswered. `--consent again` shows the card for
/// a player who answered both before the first one's wording changed.
fn parse_consent(v: Option<&str>) -> telemetry::Consent {
    let mut parts = v.unwrap_or("").split(',').map(str::trim);
    let mut answer = || match parts.next() {
        Some("share" | "send" | "yes") => Some(true),
        Some("dont" | "no") => Some(false),
        _ => None,
    };
    let share = answer();
    let crashes = answer();
    telemetry::Consent { share, crashes }
}

/// `--budget tax:5,welfare:1`: policy ids and levels, counted from 1.
fn parse_budget(v: Option<&str>) -> Vec<(String, usize)> {
    v.unwrap_or("")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (id, level) = s.split_once(':').unwrap_or((s, ""));
            (id.to_string(), level.parse().unwrap_or(0))
        })
        .collect()
}

/// `--questions attack,concede`: tones by name; anything else is left out.
fn parse_tones(v: Option<&str>) -> Vec<sim::Tone> {
    v.unwrap_or("")
        .split(',')
        .filter_map(|s| sim::Tone::ALL.into_iter().find(|t| t.as_str() == s))
        .collect()
}

/// `--inquiry`: how far into the hearing to go.
#[derive(Clone, Debug, Default)]
struct InquiryShot {
    /// Past the door.
    ask: bool,
    replies: Vec<sim::Reply>,
}

impl InquiryShot {
    fn parse(v: Option<&str>) -> InquiryShot {
        let mut shot = InquiryShot::default();
        for word in v.unwrap_or("").split(',') {
            match word {
                "ask" => shot.ask = true,
                "truth" => shot.replies.push(sim::Reply::Truth),
                "half" => shot.replies.push(sim::Reply::HalfTruth),
                "dont" => shot.replies.push(sim::Reply::DontRecall),
                _ => {}
            }
        }
        shot
    }
}

/// `1280x720` -> `[1280.0, 720.0]`.
fn parse_size(v: &str) -> Option<[f32; 2]> {
    let (w, h) = v.split_once('x')?;
    Some([w.parse().ok()?, h.parse().ok()?])
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let settings = settings::settings_dir(args.automated())
        .map(|d| Settings::load_from(&d))
        .unwrap_or_default();
    let code = args.lang.as_deref().unwrap_or(&settings.language);
    lang::start(sim::find_content_dir().as_deref(), Some(code));
    crash::install(settings::settings_dir(args.automated()));
    // With --ui-scale, grow the window to match, like a hi-DPI screen.
    let z = args.ui_scale.filter(|z| *z > 0.0).unwrap_or(1.0);
    let [w, h] = args.size.unwrap_or(settings.resolution.map(|v| v as f32));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("The Weight of Office") // lang-ok: the game's name
        .with_inner_size([w * z, h * z])
        .with_min_inner_size([1000.0 * z, 640.0 * z]);
    match settings.window {
        WindowMode::Windowed => {}
        WindowMode::Borderless => {
            viewport = viewport.with_decorations(false).with_maximized(true);
        }
        WindowMode::Fullscreen => viewport = viewport.with_fullscreen(true),
    }
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    if !settings.vsync {
        options.wgpu_options.surface.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
    }
    eframe::run_native(
        "the-weight-of-office",
        options,
        Box::new(move |cc| Ok(Box::new(LeaderApp::new(cc, args, settings)))),
    )
}

enum Screen {
    Title,
    Playing,
    /// Showing the consequences of the last choice.
    Report(Box<TurnReport>),
    /// Election night, full screen, after the term's last paper (#171).
    Election,
    /// The calendar between turns (#104), flipping on from the month of
    /// turn `from` to the current one.
    Calendar(u32),
    Over,
    Error(String),
}

struct LeaderApp {
    content: Option<Arc<Content>>,
    game: Option<Game>,
    screen: Screen,
    /// The turn whose dilemma was last on screen: the calendar flips on
    /// from it once the clock has moved.
    shown_turn: u32,
    /// Another game was just put in play: the next frame clears what the
    /// screens kept from the last one.
    fresh_game: bool,
    /// The handover file at the start of a game (#446).
    handover: widgets::Handover,
    /// The three save slots, as the title screen shows them (#357).
    careers: Careers,
    /// The player packs found in the packs folder (#628).
    packs: sim::packs::Found,
    /// The slot the current game saves to.
    slot: usize,
    /// Best results across games, which unlock scenarios (#442).
    profile: profile::Profile,
    /// What the game that just ended added to the profile.
    news: Option<profile::News>,
    /// How this game ended (`Ending::cause`), once that is in the profile.
    recorded: Option<String>,
    seed: u64,
    view: View,
    args: Args,
    frames: u32,
    shot_done: Arc<AtomicBool>,
    shot_requested: bool,
    portraits: Portraits,
    /// The parliament drawn for this launch, shown while the setting is
    /// Random (#199).
    launch_building: screens::Building,
    title: screens::TitleState,
    pause: screens::PauseState,
    options: screens::OptionsState,
    /// The first-game guide's words and how far through it this run is.
    guide: screens::Guide,
    guide_state: screens::GuideState,
    /// Video and audio settings; the gameplay ones live in `view` while
    /// playing and are copied back by `store_settings`.
    settings: Settings,
    /// The cabinet-room prototype, when started with `--cabinet-room`.
    cabinet_room: Option<screens::CabinetRoom>,
    /// The credits page's words.
    credits: screens::Credits,
    /// The last run's crash log, until the player opens or dismisses it.
    crashed: Option<std::path::PathBuf>,
    /// The player confirmed quitting: let the window close.
    quitting: bool,
    /// Gamepads, read as key presses.
    pad: pad::Pad,
    /// Music and sound effects (#61); silent without a device.
    audio: audio::Audio,
    /// Opt-in telemetry (#254); inert without consent, in automated runs
    /// and in builds without an endpoint.
    telemetry: telemetry::Telemetry,
    /// How long each decision took, for the end of the game (#699).
    thinking: thinking::Thinking,
    /// The last answer `--inquiry` gave, until the hearing shows it.
    testified: Option<sim::Testified>,
    /// The window had focus on the last frame.
    was_focused: bool,
    /// The consent card, the privacy page and "What's sent".
    privacy: screens::PrivacyState,
    /// When the last frame was drawn, for decision timings.
    last_frame: std::time::Instant,
}

impl LeaderApp {
    fn new(cc: &eframe::CreationContext<'_>, args: Args, mut settings: Settings) -> Self {
        setup_style(&cc.egui_ctx);
        match args.ui_scale.filter(|z| *z > 0.0) {
            Some(z) => cc.egui_ctx.set_zoom_factor(z),
            None if settings.ui_scale != 100 => cc.egui_ctx.set_zoom_factor(settings.zoom()),
            None => {}
        }
        if let Some(z) = args.ui_scale.filter(|z| *z > 0.0) {
            settings.ui_scale = (z * 100.0).round() as u32;
        }
        if let Some(c) = args.colours {
            settings.colours = c;
        }
        settings.reduced_motion |= args.reduced_motion;
        style::set_colours(&cc.egui_ctx, settings.colours);
        if let Some(f) = args.font {
            settings.font = f;
        }
        if let Some(l) = args.line_spacing {
            settings.line_spacing = l;
        }
        if let Some(s) = &args.skip_subjects {
            settings.skip_subjects = s.split(',').map(str::to_string).collect();
        }
        if let Some(l) = &args.lang {
            settings.language.clone_from(l);
        }
        if let Some(b) = args.title_building {
            settings.title_building = b;
        }
        if settings.font != style::BodyFont::default() {
            style::set_body_font(&cc.egui_ctx, settings.font);
        }
        style::set_line_spacing(settings.line_spacing);
        keys::set_bindings(&cc.egui_ctx, settings.keys);
        let mut app = Self::load(args.clone());
        app.args = args;
        let s = &settings;
        app.view = View {
            estimates: app.args.estimates || s.estimates,
            hidden_stats: app.args.hidden_stats.unwrap_or(s.hidden_stats),
            chronicle: app.args.chronicle || s.chronicle,
            phone: app.args.phone,
            tray: app.args.tray,
            ministries: app.args.ministries,
            bulletin: app.args.bulletin,
            moods: app.args.moods,
            crisis: app.args.crisis_folder,
            handover: app.args.handover && app.args.autoplay > 0,
            classic: app.args.classic || s.classic,
            briefed: app.args.briefed || s.briefed,
            no_timers: app.args.no_timers || !s.timers,
            paused: false,
            still: app.args.screenshot.is_some(),
            reduced_motion: s.reduced_motion,
            compact: false,
            narrow: false,
        };
        widgets::set_reduced_motion(&cc.egui_ctx, s.reduced_motion);
        widgets::motion::set_still(&cc.egui_ctx, app.args.screenshot.is_some());
        widgets::MeterList::set_open(&cc.egui_ctx, app.args.meters);
        if let Some(seed) = app.args.seed {
            app.seed = seed;
        }
        if let (Some(id), Some(c)) = (&app.args.scenario, &app.content) {
            match c.scenarios.iter().position(|s| &s.id == id) {
                Some(i) => app.title.scenario = i,
                None => eprintln!("--scenario {id}: no such scenario"),
            }
        }
        // Screenshots and other automated runs always see the same one.
        app.launch_building = if app.args.automated() {
            screens::Building::default()
        } else {
            screens::Building::pick(seed_from_time())
        };
        if let (Some(id), Some(c)) = (&app.args.background, &app.content) {
            if c.background_def(id).is_none() {
                eprintln!("--background {id}: no such background");
            }
            app.title.leader.background = Some(id.clone());
        }
        app.title.choosing = app.args.choose_start;
        if app.args.your_leader {
            app.open_leader();
        }
        app.title.how_to_play = app.args.how_to_play;
        app.title.credits = app.args.credits;
        app.title.seeds = app.args.seeds.then(Default::default);
        app.title.packs = app.args.packs.then(Default::default);
        app.crashed = settings::settings_dir(app.args.automated()).and_then(|d| crash::pending(&d));
        app.settings.guide_seen = settings.guide_seen;
        // Before a game starts: `--autoplay` starts one below.
        app.settings.skip_subjects = settings.skip_subjects.clone();
        app.settings.packs = settings.packs.clone();
        app.migrate_save();
        app.look_for_packs();
        app.load_profile();
        if app.args.screenshot.is_some() {
            app.invent_past_games(app.args.past_games);
        }
        if app.args.inherit {
            let past = (app.content.as_ref()).and_then(|c| screens::Past::last(c, &app.profile));
            let elsewhere = app.args.choose_start || app.args.record.is_some();
            app.title.inherit.open = !elsewhere && past.is_some();
            app.title.inherit.picked = true;
            app.title.inherit.past = past;
        }
        screenshot::COMPARE.store(app.args.compare, std::sync::atomic::Ordering::Relaxed);
        let over_page = match app.args.over_page {
            Some(p) => Some(p),
            None if app.args.decision_map => Some(screens::OverPage::Road),
            None => None,
        };
        if app.args.decision_map {
            screenshot::MAP_FIRST.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(p) = over_page {
            let i = screens::OverPage::ALL
                .iter()
                .position(|q| *q == p)
                .unwrap_or(0);
            screenshot::OVER_PAGE.store(i, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(Ok(p)) = app.args.report_page {
            let i = widgets::ReportPage::ALL
                .iter()
                .position(|q| *q == p)
                .unwrap_or(0);
            screenshot::REPORT_PAGE.store(i, std::sync::atomic::Ordering::Relaxed);
        }
        app.title.careers = app.args.careers.clone();
        if app.args.resume
            && let Some(slot) = app.careers.latest
        {
            app.continue_game(slot);
        }
        if let Some(path) = app.args.replay.clone() {
            app.play_replay(&path);
        } else if (app.args.autoplay > 0 || app.args.handover) && app.content.is_some() {
            if app.args.find_seed {
                app.find_seed();
            }
            if app.game.is_none() {
                app.start_autorun();
            }
            for why in app.autoplay() {
                eprintln!("Error: {why}");
            }
            app.autosave();
        }
        app.check_expected();
        if app.args.expect_over {
            app.check_over();
        }
        if let Some(tab) = app.args.record {
            app.title.record = Some(screens::RecordState::on(tab));
            app.screen = Screen::Title;
        }
        if app.args.election_night
            && let Screen::Report(r) = &app.screen
            && r.election.as_ref().is_some_and(|e| e.count.is_some())
        {
            app.screen = Screen::Election;
        }
        if let (Some(t), Some(game)) = (app.args.calendar, &app.game)
            && game.state.turn > 0
            && !game.is_over()
        {
            app.screen = Screen::Calendar(game.state.turn - 1);
            widgets::fix_calendar_time(&cc.egui_ctx, t);
        }
        if let (Some(shot), Some(game)) = (app.args.memoirs, &app.game) {
            shot.set(&cc.egui_ctx, game);
        }
        match (&app.args.hardest, &app.game) {
            (Some(Ok(shot)), Some(game)) => {
                if let Err(why) = shot.set(&cc.egui_ctx, game, &mut app.thinking) {
                    eprintln!("Error: --hardest: {why}");
                }
            }
            (Some(Err(what)), _) => eprintln!("Error: --hardest {what}: no such page"),
            _ => {}
        }
        if let Some(t) = app.args.red_box {
            widgets::fix_red_box_time(&cc.egui_ctx, t);
        }
        if let (Some(picks), Some(game)) = (&app.args.budget, &app.game) {
            for (id, level) in picks {
                if let Err(why) = widgets::draft_budget(&cc.egui_ctx, game, id, *level) {
                    eprintln!("Error: --budget {id}:{level}: {why}");
                }
            }
        }
        if let (true, None, Some(game)) = (app.args.automated(), &app.args.budget, &app.game) {
            widgets::close_budget(&cc.egui_ctx, game);
        }
        match (&app.args.questions, &mut app.game) {
            (Some(tones), Some(game)) => {
                for tone in tones {
                    if let Ok(a) = game.answer(*tone) {
                        widgets::question_answered(&cc.egui_ctx, a);
                    }
                }
                if let Some(n) = app.args.select {
                    widgets::pick_tone(&cc.egui_ctx, game, n);
                }
            }
            (None, Some(game)) if app.args.automated() => {
                widgets::close_questions(&cc.egui_ctx, game);
            }
            _ => {}
        }
        match (&app.args.inquiry, &app.game) {
            (Some(shot), Some(game)) => {
                if shot.ask {
                    widgets::enter_hearing(&cc.egui_ctx, game);
                }
                if let Some(t) = app.testified.take() {
                    widgets::testified(&cc.egui_ctx, game, t);
                }
                if let Some(n) = app.args.select {
                    widgets::pick_reply(&cc.egui_ctx, game, n);
                }
            }
            (None, Some(game)) if app.args.automated() => {
                widgets::close_hearing(&cc.egui_ctx, game);
            }
            _ => {}
        }
        match app.args.projects {
            Some(Some(n)) => widgets::pick_project(&cc.egui_ctx, n),
            None if app.args.automated() => widgets::close_projects(&cc.egui_ctx),
            _ => {}
        }
        if let (Some((_, mv)), Some(game)) = (
            app.args.fund.as_ref().and_then(|f| f.split_once(':')),
            &app.game,
        ) {
            let mv = match mv {
                "pause" => Some(sim::ProjectMove::Pause),
                "resume" => Some(sim::ProjectMove::Resume),
                "protect" => Some(sim::ProjectMove::Protect),
                "cancel" => Some(sim::ProjectMove::Cancel),
                _ => None,
            };
            match mv.filter(|mv| game.can_move_project(mv).is_ok()) {
                Some(mv) => widgets::draft_project(&cc.egui_ctx, game, mv),
                None => eprintln!("Error: --fund: that can't be done to it now"),
            }
        }
        // An evening of two papers has the first open, unless `--papers`
        // asks for the choice.
        if let Some(game) = &app.game {
            match app.args.papers {
                Some(Some(n)) => widgets::pick_paper(&cc.egui_ctx, game, n),
                Some(None) => {}
                None if app.args.automated() => widgets::close_evening(&cc.egui_ctx, game),
                None => {}
            }
        }
        if let Some(id) = &app.args.sack_pick {
            widgets::preselect_sacking(&cc.egui_ctx, id);
        }
        let seats = app.args.seats.or(app.args.screenshot.as_ref().map(|_| 1.0));
        if let Some(p) = seats {
            widgets::fix_seat_progress(&cc.egui_ctx, p);
        }
        if let (Some(n), Some(game)) = (app.args.select, &app.game) {
            widgets::select_option(&cc.egui_ctx, game, n);
            widgets::set_spend(&cc.egui_ctx, game, n, app.args.spend);
        }
        app.settings = settings;
        if !app.args.automated() {
            app.audio = audio::Audio::open(sim::find_content_dir().as_deref());
        }
        app.start_telemetry();
        if app.args.cabinet_room {
            let still = app.args.screenshot.is_some();
            let skip = app
                .args
                .scene_time
                .unwrap_or(if still { 14.0 } else { 0.0 });
            app.cabinet_room = Some(screens::CabinetRoom::new(app.seed, skip, still));
        }
        if let (Some(page), Some(_)) = (app.args.pause, &app.game) {
            app.pause.open_at(page);
        }
        if let Some(c) = app.args.consent.clone() {
            app.privacy.force_card = true;
            app.privacy.draft = c;
            if app.args.consent_again {
                app.settings.share_play = None;
                app.settings.send_crashes = Some(true);
            }
        }
        app.privacy.page = app.args.privacy;
        if let Some((tab, row)) = app.args.options {
            app.options.tab = tab;
            app.options.focus = row;
            if app.pause.open {
                app.pause.page = screens::Page::Options;
            } else {
                app.title.options = true;
            }
        }
        // The options above set up this first game's screens: keep them.
        app.fresh_game = false;
        app
    }

    /// Start telemetry for a player's run (never an automated one), making
    /// the install ID and secret on first run.
    fn start_telemetry(&mut self) {
        let dir = settings::settings_dir(self.args.automated()).filter(|_| !self.args.automated());
        let Some(dir) = dir else {
            return;
        };
        let mut identity = telemetry::Identity {
            id: self.settings.install_id.clone(),
            secret: self.settings.install_secret.clone(),
        };
        if !identity.valid() {
            identity = telemetry::Identity::fresh();
            self.settings.install_id = identity.id.clone();
            self.settings.install_secret = identity.secret.clone();
            self.settings.save_to(&dir);
        }
        let consent = telemetry::Consent {
            share: self.settings.share_play,
            crashes: self.settings.send_crashes,
        };
        self.telemetry = telemetry::Telemetry::start(
            Some(dir),
            telemetry::Config::from_build(),
            consent,
            identity,
        );
    }

    /// Whether something else is on the desk ahead of the dilemma: the
    /// handover file, the year's budget, the great projects, question time,
    /// the inquiry, or the choice between two papers.
    fn before_the_paper(&self, ctx: &egui::Context, game: &sim::Game) -> bool {
        self.handover.due(game)
            || widgets::budget_open(ctx, game)
            || widgets::projects_open(ctx, game)
            || widgets::questions_open(ctx, game)
            || widgets::hearing_open(ctx, game)
            || widgets::evening_open(ctx, game)
    }

    /// Telemetry's part of each frame: `session_start` once sharing is on,
    /// and the clock on the current decision.
    fn telemetry_frame(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        self.think(ctx, dt);
        if !self.telemetry.available() {
            return;
        }
        if self.telemetry.session_due() {
            let info = self.session_info(ctx);
            self.telemetry.session_start(&info);
        }
        let in_game = !matches!(self.screen, Screen::Title | Screen::Error(_));
        if let (true, Some(game)) = (in_game, self.game.as_ref()) {
            let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
            // None of what comes before a paper is time spent on it.
            let reading = self.before_the_paper(ctx, game);
            self.telemetry
                .tick(game, dt, focused && !self.pause.open && !reading);
        }
    }

    /// The clock on how long each decision takes (#699). It is apart from
    /// telemetry's: it always runs, and stays on this computer.
    fn think(&mut self, ctx: &egui::Context, dt: f32) {
        // The time since the last frame passed as the window was then: egui
        // draws again the moment it loses or gains focus.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let focused = std::mem::replace(&mut self.was_focused, focused);
        let Some(game) = self.game.as_ref().filter(|_| !self.args.automated()) else {
            return;
        };
        let reading = focused
            && matches!(self.screen, Screen::Playing)
            && !self.pause.open
            && game.forming_government().is_none()
            && !self.before_the_paper(ctx, game);
        let now = thinking::Moment {
            dt,
            reading,
            touched: ctx.input(|i| i.events.iter().any(by_hand)),
            selected: widgets::selected_option(ctx, game),
        };
        self.thinking.tick(game, now);
    }

    /// The settings in use, for `session_start` (see docs/PRIVACY.md).
    fn session_info(&self, ctx: &egui::Context) -> Vec<(&'static str, serde_json::Value)> {
        use serde_json::json;
        let s = &self.settings;
        let width = ctx
            .input(|i| i.viewport().monitor_size)
            .map(|m| m.x * ctx.pixels_per_point())
            .unwrap_or(0.0);
        let screen = match width as u32 {
            0 => "unknown",
            1..1280 => "under-1280",
            1280..1920 => "1280-1919",
            1920..2560 => "1920-2559",
            2560..3840 => "2560-3839",
            _ => "3840-up",
        };
        vec![
            ("os", json!(std::env::consts::OS)),
            ("screen", json!(screen)),
            ("ui_scale", json!(s.ui_scale)),
            ("palette", json!(s.colours.sent_as())),
            ("reduced_motion", json!(self.view.reduced_motion)),
            ("dyslexic_font", json!(s.font == style::BodyFont::Dyslexic)),
            ("hidden_stats", json!(self.view.hidden_stats)),
            ("briefed", json!(self.view.briefed)),
            ("timers", json!(!self.view.no_timers)),
            ("gamepad", json!(self.pad.connected())),
        ]
    }

    /// The parliament on the title screen (#199).
    fn title_building(&self) -> screens::Building {
        self.settings.title_building.resolve(self.launch_building)
    }

    /// Save the settings, gameplay ones taken from the current view.
    fn store_settings(&mut self) {
        let s = &mut self.settings;
        s.hidden_stats = self.view.hidden_stats;
        s.estimates = self.view.estimates;
        s.chronicle = self.view.chronicle;
        s.classic = self.view.classic;
        s.briefed = self.view.briefed;
        s.timers = !self.view.no_timers;
        s.reduced_motion = self.view.reduced_motion;
        if let Some(dir) = settings::settings_dir(self.args.automated()) {
            s.save_to(&dir);
        }
    }

    /// Start the game an automated run plays, on `self.seed`.
    fn start_autorun(&mut self) {
        let leader = self
            .content
            .as_ref()
            .filter(|_| self.args.leader)
            .map(|c| c.leader_choices.default_leader());
        self.new_game(leader.as_ref());
    }

    /// Deterministic autoplay: cycles through option indices. Returns what
    /// it was asked to do and couldn't. The UI walk fails on those, so a
    /// shot that stops landing where it should is caught, not silently
    /// drifting.
    #[must_use]
    fn autoplay(&mut self) -> Vec<String> {
        let mut unmet = Vec::new();
        let Some(game) = self.game.as_mut() else {
            return unmet;
        };
        let mut sleeps = self.args.sleep;
        let mut found_election = false;
        for step in 0..self.args.autoplay {
            if game.is_over() {
                if self.args.to_election {
                    let why = "--to-election: the game ended before an election"; // lang-ok: read on the command line
                    unmet.push(expect::at(game, why));
                }
                self.screen = Screen::Over;
                return unmet;
            }
            // A hung parliament is the player's call: stop there.
            if game.forming_government().is_some() {
                if !self.args.form_default {
                    break;
                }
                let partners: Vec<String> = game
                    .coalition_offers()
                    .into_iter()
                    .take(self.args.partners)
                    .map(|o| o.party)
                    .collect();
                let asked = !partners.is_empty()
                    && game
                        .form_government(sim::Government::Coalition { partners })
                        .is_ok();
                if asked {
                    continue;
                }
                let deal = game.default_government();
                if game.form_government(deal).is_err() {
                    break;
                }
                continue;
            }
            if let Some(shot) = &self.args.inquiry {
                if game.hearing().is_some() {
                    for reply in &shot.replies {
                        self.testified = game.testify(*reply).ok();
                    }
                    let waits = game.hearing().is_some() || !self.args.stop_on_report;
                    if waits {
                        break;
                    }
                }
                // To the end, when that is what is asked for.
                if !self.args.expect.contains(&expect::Expect::Over)
                    && (game.state.inquiry.as_ref()).is_some_and(|i| i.finding.is_some())
                {
                    break;
                }
                // The inquiry never sits on an evening the chamber does, and
                // the chamber would wait for ever for its answers.
                while game.answer(sim::Tone::Deflect).is_ok() {}
                if let Some(a) = game.accounts().first().map(|a| a.advisor.clone()) {
                    // Refused when it was asked before; it stands either way.
                    let _ = game.ask_in_writing(&a);
                    let _ = game.back(Some(&a));
                }
            }
            if sleeps > 0 && game.can_defer() {
                sleeps -= 1;
                if let Ok(r) = game.defer() {
                    self.screen = Screen::Report(Box::new(r));
                }
                continue;
            }
            if let Some(fund) = self.args.fund.as_ref().filter(|_| game.project_due()) {
                let id = fund.split(':').next().unwrap_or(fund);
                let project = id.to_string();
                if let Err(e) = game.move_project(sim::ProjectMove::Start { project }) {
                    unmet.push(expect::at(game, &format!("--fund {id}: {e}"))); // lang-ok: read on the command line
                }
            }
            let opts = game.available_options();
            let pick = opts[step as usize % opts.len()].0;
            if self.args.hardest.is_some() {
                self.thinking.invent(game, 15.0 + (step * 47 % 330) as f32);
            }
            if let Ok(r) = game.choose(pick) {
                let election = r.election.is_some();
                self.screen = Screen::Report(Box::new(r));
                if election && self.args.to_election {
                    found_election = true;
                    break;
                }
            }
        }
        if self.args.to_election && !found_election {
            let n = self.args.autoplay;
            let why = format!("--to-election: no election within {n} decisions"); // lang-ok: read on the command line
            unmet.push(expect::at(game, &why));
        }
        if let Some(poll) = &self.args.poll {
            let (tier, by) = match poll.split_once(':') {
                Some((t, "region")) => (t, sim::PollBy::Region),
                Some((t, "wealth")) => (t, sim::PollBy::Wealth),
                _ => (poll.as_str(), sim::PollBy::Nation),
            };
            if let Err(e) = game.commission_poll_by(tier, by) {
                eprintln!("--poll {poll}: {e}");
            }
        }
        if let Some(id) = &self.args.reshuffle
            && let Err(e) = game.reshuffle(id)
        {
            eprintln!("--reshuffle {id}: {e}");
        }
        if let Some(pair) = &self.args.swap {
            let (a, b) = pair.split_once(',').unwrap_or((pair, ""));
            if let Err(e) = game.swap(a, b) {
                eprintln!("--swap {pair}: {e}");
            }
        }
        if let Some(id) = &self.args.back
            && let Err(e) = game.back(Some(id))
        {
            unmet.push(expect::at(game, &format!("--back {id}: {e}"))); // lang-ok: read on the command line
        }
        if let Some(id) = &self.args.write
            && let Err(e) = game.ask_in_writing(id)
        {
            unmet.push(expect::at(game, &format!("--write {id}: {e}"))); // lang-ok: read on the command line
        }
        if self.args.vote {
            match game.put_to_cabinet() {
                Ok(v) if self.args.stop_on_report => {
                    if let Ok(r) = game.choose(v.option) {
                        self.screen = Screen::Report(Box::new(r));
                    }
                }
                Ok(_) => {}
                Err(e) => unmet.push(expect::at(game, &format!("--vote: {e}"))), // lang-ok: read on the command line
            }
        }
        if let (Some(n), Some(s), true) =
            (self.args.select, self.args.spend, self.args.stop_on_report)
        {
            match game.choose_spending(n, Some(s)) {
                Ok(r) => self.screen = Screen::Report(Box::new(r)),
                Err(e) => unmet.push(expect::at(game, &format!("--spend: {e}"))), // lang-ok: read on the command line
            }
        }
        if !self.args.stop_on_report {
            self.screen = if game.is_over() {
                Screen::Over
            } else {
                Screen::Playing
            };
        }
        unmet
    }

    /// `--expect-over`: report how the autoplayed game ended, or exit with
    /// code 3 if it never got there (a stuck screen or too few decisions).
    fn check_over(&self) {
        match self.game.as_ref() {
            Some(g) if g.is_over() => {
                if let Some(e) = &g.state.ending {
                    eprintln!(
                        "autoplay: game over at turn {}: {}",
                        g.state.turn,
                        e.cause()
                    );
                }
            }
            Some(g) => {
                eprintln!(
                    "autoplay: not over after {} decisions (turn {})",
                    self.args.autoplay, g.state.turn
                );
                std::process::exit(3);
            }
            None if self.content.is_none() => {
                eprintln!("autoplay: could not find the content/ folder");
                std::process::exit(3);
            }
            None => {
                eprintln!("autoplay: no game was started");
                std::process::exit(3);
            }
        }
    }

    fn load(args: Args) -> Self {
        let dir = sim::find_content_dir();
        let portraits = Portraits::new(dir.as_deref());
        let guide = screens::Guide::load(dir.as_deref());
        let credits = screens::Credits::load(dir.as_deref());
        let loaded = dir
            .ok_or_else(|| lang::t("title.no_content").to_string())
            .and_then(|d| Content::load_dir(d).map_err(|e| e.to_string()))
            .map(lang::dilemmas)
            .and_then(|c| match args.crisis {
                true => c.with_file(CRISIS_FIXTURE).map_err(|e| e.to_string()),
                false => Ok(c),
            })
            .map(|c| match args.skips_byelections() {
                true => c.without_byelections(),
                false => c,
            })
            .map(|c| match args.inquiry {
                Some(_) => c.with_inquiry(true),
                None => c,
            });
        match loaded {
            Ok(c) => Self {
                content: Some(Arc::new(c)),
                game: None,
                screen: Screen::Title,
                shown_turn: 0,
                fresh_game: false,
                handover: Default::default(),
                careers: Careers::default(),
                packs: Default::default(),
                slot: 0,
                profile: Default::default(),
                news: None,
                recorded: None,
                seed: seeds::short(seed_from_time()),
                view: View::default(),
                args,
                frames: 0,
                shot_done: Arc::default(),
                shot_requested: false,
                portraits,
                launch_building: Default::default(),
                title: Default::default(),
                pause: Default::default(),
                options: Default::default(),
                guide: guide.clone(),
                guide_state: Default::default(),
                settings: Settings::default(),
                cabinet_room: None,
                credits: credits.clone(),
                crashed: None,
                quitting: false,
                pad: Default::default(),
                audio: audio::Audio::silent(),
                telemetry: Default::default(),
                thinking: Default::default(),
                testified: None,
                was_focused: true,
                privacy: Default::default(),
                last_frame: std::time::Instant::now(),
            },
            Err(e) => Self {
                content: None,
                game: None,
                screen: Screen::Error(e),
                shown_turn: 0,
                fresh_game: false,
                handover: Default::default(),
                careers: Careers::default(),
                packs: Default::default(),
                slot: 0,
                profile: Default::default(),
                news: None,
                recorded: None,
                seed: 0,
                view: View::default(),
                args,
                frames: 0,
                shot_done: Arc::default(),
                shot_requested: false,
                portraits,
                launch_building: Default::default(),
                title: Default::default(),
                pause: Default::default(),
                options: Default::default(),
                guide: guide.clone(),
                guide_state: Default::default(),
                settings: Settings::default(),
                cabinet_room: None,
                credits: credits.clone(),
                crashed: None,
                quitting: false,
                pad: Default::default(),
                audio: audio::Audio::silent(),
                telemetry: Default::default(),
                thinking: Default::default(),
                testified: None,
                was_focused: true,
                privacy: Default::default(),
                last_frame: std::time::Instant::now(),
            },
        }
    }

    /// Closing the window mid-game asks first, like "Quit to desktop".
    fn confirm_close(&mut self, ctx: &egui::Context) {
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let mid_game = matches!(
            self.screen,
            Screen::Playing | Screen::Report(_) | Screen::Election | Screen::Calendar(_)
        ) && self.game.as_ref().is_some_and(|g| !g.is_over());
        if mid_game && self.cabinet_room.is_none() && self.args.screenshot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pause
                .open_at(screens::Page::Confirm(screens::Leave::Desktop));
        }
    }

    /// Make `game` the one being played. The next frame clears what the
    /// screens kept from the last one (#503).
    fn put_in_play(&mut self, game: Game) {
        self.shown_turn = game.state.turn;
        self.game = Some(game);
        self.fresh_game = true;
    }

    /// Before the first frame of another game: forget the last one's picks,
    /// pages and shows, and shut the windows it left open.
    fn clear_last_game(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.fresh_game) {
            memory::new_game(ctx);
            self.view.close_windows();
            self.audio.new_game();
        }
    }

    /// Put the handover file in the first red box (automated runs only with
    /// `--handover`).
    fn open_handover(&mut self) {
        self.handover = if self.args.handover || !self.args.automated() {
            widgets::Handover::Unread
        } else {
            widgets::Handover::Read
        };
    }

    /// Start a game in the picked scenario, with `leader` in office
    /// (`None` = an unnamed President, as automated runs play).
    fn new_game(&mut self, leader: Option<&sim::Leader>) {
        let slot = self.take_slot();
        let past = self.title.inherit.past.take();
        if let Some(c) = &self.content {
            // Packs first, so the rest applies to their dilemmas too. A
            // picked seed is the same game for everyone, so without them.
            let packs = self.packs_in_use();
            let c = match self.title.pick.is_none() && !packs.is_empty() {
                true => &Arc::new(c.with_packs(packs)),
                false => c,
            };
            // The picked scenario (none in an inherited country), applied to the content this game runs on.
            let content = c
                .scenarios
                .get(self.title.scenario)
                .filter(|_| past.is_none())
                .and_then(|s| c.with_scenario(&s.id))
                .map(Arc::new)
                .unwrap_or_else(|| Arc::clone(c));
            let content = match leader {
                Some(l) => Arc::new(content.with_leader(l)),
                None => content,
            };
            let pick = self.title.pick.take();
            // A picked seed is the same game for everyone, whoever they were.
            let before = self.title.leader.background.as_deref();
            let content = (before.filter(|_| pick.is_none()))
                .and_then(|id| content.with_background(id))
                .map_or(content, Arc::new);
            // What they would rather not meet stays out of a picked seed
            // too, and the score page says so (#625).
            let skip = &self.settings.skip_subjects;
            let content = match skip.is_empty() {
                true => content,
                false => Arc::new(content.skipping(skip)),
            };
            let seed = pick.as_ref().map_or(self.seed, |p| p.seed);
            // A picked seed leaves out what this player has unlocked, so
            // everyone who enters it plays the same game.
            let unlocks = match &pick {
                Some(_) => Some(sim::Unlocks::default()),
                None if self.args.unlock_all => None,
                None => Some(self.profile.unlocks(c)),
            };
            let game = past
                .and_then(|p| Game::inheriting(Arc::clone(&content), seed, unlocks.clone(), p.left))
                .unwrap_or_else(|| Game::with_unlocks(content, seed, unlocks));
            self.slot = slot;
            self.telemetry.use_slot(slot);
            self.telemetry.game_start(&game);
            self.thinking = thinking::Thinking::start(&game);
            self.put_in_play(game);
            self.news = None;
            self.recorded = None;
            self.start_guide();
            self.open_handover();
            if pick.is_none() {
                self.seed = seeds::short(self.seed.wrapping_add(1));
            }
            self.screen = Screen::Playing;
            if let Some(date) = pick.and_then(|p| p.daily) {
                self.start_daily(date);
            }
            self.autosave();
        }
    }
}

impl eframe::App for LeaderApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.pad.feed(ctx, raw);
    }

    fn on_exit(&mut self) {
        self.keep_thinking();
        self.telemetry.session_end(self.game.as_ref());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crash::note_game(self.game.as_ref());
        fit::clear();
        self.clear_last_game(ui.ctx());
        // An open privacy page or "What's sent" takes Escape first.
        let privacy_escape = screens::take_escape(ui.ctx(), self.privacy.overlay_open());
        self.telemetry_frame(ui.ctx());
        if self.args.crash {
            panic!("forced crash (--crash), to test the crash log");
        }
        self.confirm_close(ui.ctx());
        if let Some(still) = self.args.office_scene {
            still.show(ui);
            self.handle_screenshot(ui.ctx());
            return;
        }
        if self.args.title_scene {
            self.title_building().show(ui);
            self.handle_screenshot(ui.ctx());
            return;
        }
        if let Some(room) = self.cabinet_room.as_mut() {
            if room.ui(ui, &mut self.portraits) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.handle_screenshot(ui.ctx());
            return;
        }
        // Each new screen fades in from the desk's dark wood (#62).
        let shown = egui::Id::unique(std::mem::discriminant(&self.screen));
        let t = widgets::motion::arrival(ui.ctx(), "screen", shown);
        match &self.screen {
            Screen::Error(e) => {
                let e = e.clone();
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.label(
                        RichText::new(lang::t("title.load_failed"))
                            .ty(Type::Heading)
                            .color(palette().bad),
                    );
                    ui.label(RichText::new(e).ty(Type::Body));
                });
            }
            Screen::Title => self.title_screen(ui),
            _ => {
                // View settings can change during play (Options, the guide): keep them.
                let v = &self.view;
                let before = (
                    v.classic,
                    v.chronicle,
                    v.hidden_stats,
                    v.estimates,
                    v.briefed,
                );
                // The menu takes the keys while it is open; a guide note
                // takes Enter before the dilemma does.
                let mut keys = if self.pause.open {
                    keys::Keys::default()
                } else {
                    keys::Keys::read(ui.ctx())
                };
                if keys.confirm && self.guide_due(ui.ctx()) {
                    keys.confirm = false;
                    self.advance_guide();
                }
                self.game_screen(ui, keys);
                let v = &self.view;
                if before
                    != (
                        v.classic,
                        v.chronicle,
                        v.hidden_stats,
                        v.estimates,
                        v.briefed,
                    )
                {
                    self.store_settings();
                }
                self.guide_note(ui.ctx());
                self.pause_menu(ui);
            }
        }
        self.privacy_overlays(ui.ctx(), privacy_escape);
        widgets::motion::fade_in(ui.ctx(), t);
        let clicked = ui.input(|i| i.pointer.primary_clicked());
        let verdict = widgets::verdict_shown(ui.ctx());
        let game = self.game.as_ref();
        let now = audio::Now {
            verdict,
            clicked,
            page_turned: widgets::take_page_turned(ui.ctx()),
            paused: self.pause.open || game.is_some_and(|g| self.before_the_paper(ui.ctx(), g)),
        };
        self.audio.update(&self.settings, &self.screen, game, now);
        self.handle_screenshot(ui.ctx());
    }
}

/// Something the player did, not something the window did.
fn by_hand(e: &egui::Event) -> bool {
    use egui::Event::*;
    matches!(
        e,
        Key { .. }
            | Text(_)
            | PointerMoved(_)
            | MouseMoved(_)
            | PointerButton { .. }
            | MouseWheel { .. }
            | Touch { .. }
    )
}

fn seed_from_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7)
}
