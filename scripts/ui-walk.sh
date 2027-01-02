#!/usr/bin/env bash
# Usability regression check (#173): open every screen of the game at the
# sizes testers play at, save a screenshot of each, and fail if any panel
# needs scrolling, any screen shows a content error or the game crashes.
#
#   scripts/ui-walk.sh [--exe PATH] [--out DIR] [--quick] [--settings NAME]
#                      [--only NAME,NAME] [--part N/M]
#
# The whole walk takes many minutes, so CI does it, split over several
# machines, on every PR (ci.yml). While building, walk only the screens you
# added or changed: --only zero-hour,zero-hour-after --settings wide-spacing
#
# --exe      the game binary (default: builds and uses target/debug/leader)
# --out      where the PNGs and summary.md go (default: target/ui-walk)
# --quick    one size (1280x800) instead of three
# --settings walk with these accessibility settings switched on (#289):
#            standard (default), dyslexic (OpenDyslexic, relaxed spacing),
#            wide-spacing (OpenDyslexic, wide spacing), high-contrast,
#            colourblind, or all (each in turn, into DIR/<settings>/).
#            They are set by command-line flags for the run only, never in
#            the tester's settings file.
# --only     just these screens (names from the list below)
# --part     the Nth of M equal, consecutive shares of the list, so M
#            machines together walk every screen once
#
# Panels that overflowed before this check existed are listed in
# scripts/ui-walk-known.txt: they are reported as warnings, not failures, so
# the check catches new regressions while #173 fixes the old ones. When a
# fix makes a known entry fit, the walk says so: delete that line. Never add
# a line to make your change pass.
# Linux needs a display: CI runs it under `xvfb-run -a -s "-screen 0 1920x1200x24"`.
set -uo pipefail
cd "$(dirname "$0")/.."

exe="" out="target/ui-walk" quick=false settings="standard" only="" part=1 parts=1
while [[ $# -gt 0 ]]; do
  case "$1" in
    --exe) exe="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --quick) quick=true; shift ;;
    --settings) settings="$2"; shift 2 ;;
    --only) only="$2"; shift 2 ;;
    --part)
      [[ "$2" =~ ^([1-9][0-9]*)/([1-9][0-9]*)$ ]] && part="${BASH_REMATCH[1]}" parts="${BASH_REMATCH[2]}" \
        && [[ "$part" -le "$parts" ]] || { echo "--part wants N/M, e.g. 1/4, not $2"; exit 2; }
      shift 2 ;;
    *) echo "unknown argument $1"; exit 2 ;;
  esac
done

# settings name -> the game's flags for it. Every option on the Options
# screen's Access tab that changes how text or colour is drawn.
settings_flags() {
  case "$1" in
    standard) echo "" ;;
    dyslexic) echo "--font dyslexic --line-spacing relaxed" ;;
    wide-spacing) echo "--font dyslexic --line-spacing wide" ;;
    high-contrast) echo "--colours high-contrast" ;;
    colourblind) echo "--colours colourblind" ;;
    *) return 1 ;;
  esac
}
all_settings=(standard dyslexic wide-spacing high-contrast colourblind)
if [[ "$settings" == all ]]; then
  [[ -n "$exe" ]] || { cargo build -q -p game || exit 1; }
  pass=()
  [[ -n "$exe" ]] && pass=(--exe "$exe")
  $quick && pass+=(--quick)
  [[ -n "$only" ]] && pass+=(--only "$only")
  pass+=(--part "$part/$parts")
  status=0
  for s in "${all_settings[@]}"; do
    echo "== UI walk with $s settings"
    "$0" "${pass[@]}" --out "$out/$s" --settings "$s" || status=1
  done
  exit $status
fi
flags="$(settings_flags "$settings")" || { echo "unknown settings $settings (try: ${all_settings[*]} all)"; exit 2; }
if [[ -z "$exe" ]]; then
  cargo build -q -p game || exit 1
  exe="target/debug/leader"
  [[ -f "$exe.exe" ]] && exe="$exe.exe"
fi
mkdir -p "$out"
known="scripts/ui-walk-known.txt"

# name | arguments. Each screen a tester can reach, opened directly.
# New content moves where a seed leads. A shot that needs a particular
# screen says so with --report-page or --expect (crates/game/src/expect.rs),
# so it fails when its seed no longer gets there. To find another seed, run
# the game with the shot's arguments, less --seed, plus --find-seed.
screens=(
  "title|"
  "title-river-hall|--title-building river-hall"
  "title-spire-palace|--title-building spire-palace"
  "title-glass-forum|--title-building glass-forum"
  "title-high-senate|--title-building high-senate"
  "choose-start|--choose-start"
  "choose-start-rewards|--choose-start --scenario the_border"
  "choose-start-locked|--choose-start --scenario fragile_coalition"
  "choose-start-inherit|--choose-start --past-games 1 --leader --inherit"
  "inherit|--past-games 3 --leader --inherit"
  "inherit-numbers|--past-games 1 --inherit --show-stats"
  "your-leader|--your-leader"
  "your-leader-past|--your-leader --background company_boss"
  "your-leader-officer|--your-leader --background army_officer"
  "your-leader-doctor|--your-leader --background doctor"
  "how-to-play|--how-to-play"
  "credits|--credits"
  "record-new|--record endings"
  "record-endings|--seed 3 --autoplay 60 --form-default --record endings --expect over"
  "record-dilemmas|--seed 3 --autoplay 60 --form-default --record dilemmas --expect over"
  "record-career|--seed 3 --autoplay 60 --form-default --record career --expect over"
  "record-memoirs|--seed 3 --autoplay 60 --form-default --record career --past-games 3 --expect over"
  "record-compare|--record compare --past-games 9"
  "record-compare-linked|--record compare --past-games 9 --leader --inherit"
  "record-compare-none|--record compare"
  "seeds|--seeds"
  "packs|--packs --use-packs"
  "pack-desk|--seed 22 --autoplay 3 --use-packs --estimates --expect dilemma:harbour_tales__last_keepers"
  "game-over-pack|--seed 3 --autoplay 30 --report --form-default --use-packs --expect over"
  "game-over-score-pack|--seed 3 --autoplay 30 --report --form-default --use-packs --over-page score --expect over"
  "options|--options"
  "options-language|--lang test --options gameplay:1"
  "options-keys|--options keys"
  "options-access|--options access:7"
  "options-subjects|--options subjects:3 --skip-subjects terror_attacks,epidemics"
  "consent|--consent"
  "consent-again|--consent again"
  "privacy|--privacy"
  "privacy-consent|--privacy --consent"
  "handover|--seed 3 --handover"
  "handover-memoirs|--past-games 5 --inherit --seed 4 --handover"
  "handover-window|--seed 3 --autoplay 2 --handover"
  "budget|--seed 3 --autoplay 5 --budget --expect budget"
  "budget-changed|--seed 3 --autoplay 5 --budget tax:5,welfare:2,defence:4,infrastructure:4 --expect budget"
  "question-time|--seed 3 --autoplay 3 --questions --select 1 --expect questions"
  "question-landed|--seed 3 --autoplay 3 --questions concede --expect questions"
  "question-last|--seed 3 --autoplay 3 --questions deflect,attack,concede --expect questions"
  "hearing-door|--seed 130 --autoplay 30 --form-default --inquiry --expect hearing"
  "hearing|--seed 12 --autoplay 30 --form-default --inquiry ask --select 1 --expect hearing"
  "hearing-bank|--seed 13 --autoplay 30 --form-default --inquiry ask --select 0 --expect hearing:ostrand_first_queue"
  "hearing-budget|--seed 298 --autoplay 30 --form-default --inquiry ask --select 0 --expect hearing:moravec_ill"
  "hearing-truth|--seed 409 --autoplay 30 --form-default --inquiry ask,truth,truth --expect hearing"
  "hearing-note|--seed 12 --autoplay 30 --form-default --inquiry ask,half --expect proved:note"
  "hearing-witness|--seed 85 --autoplay 30 --form-default --inquiry ask,half --expect proved:witness"
  "hearing-out|--seed 409 --autoplay 30 --form-default --inquiry ask,dont,half --expect proved:out"
  "hearing-record|--seed 125 --autoplay 30 --form-default --inquiry ask,half --expect proved:record"
  "report-inquiry-candid|--seed 12 --autoplay 30 --form-default --inquiry truth,truth,truth --report --report-page inquiry"
  "report-inquiry-evasive|--seed 12 --autoplay 30 --form-default --inquiry dont,dont,dont --report --report-page inquiry"
  "report-inquiry-misled|--seed 12 --autoplay 30 --form-default --inquiry half,half,half --report --report-page inquiry"
  "projects|--seed 3 --autoplay 2 --projects --expect projects"
  "projects-line|--seed 3 --autoplay 2 --projects 0 --expect projects"
  "projects-care|--seed 3 --autoplay 2 --projects 1 --expect projects"
  "projects-grid|--seed 3 --autoplay 2 --projects 2 --expect projects"
  "projects-homes|--seed 3 --autoplay 2 --projects 3 --expect projects"
  "projects-port|--seed 3 --autoplay 2 --projects 4 --expect projects"
  "projects-university|--seed 3 --autoplay 2 --projects 5 --expect projects"
  "budget-project|--seed 3 --autoplay 5 --budget tax:5,welfare:2,defence:4,infrastructure:4 --fund fast_line --expect budget"
  "budget-project-cancel|--seed 3 --autoplay 5 --budget --fund care:cancel --expect budget"
  "project-farmhouse|--seed 70 --autoplay 6 --fund fast_line --select 0 --estimates --expect dilemma:line_farmhouse"
  "project-night-shift|--seed 70 --autoplay 6 --fund care --select 0 --estimates --expect dilemma:care_night_shift"
  "project-turbines|--seed 70 --autoplay 6 --fund clean_grid --select 0 --estimates --expect dilemma:grid_cheap_turbines"
  "project-walls|--seed 70 --autoplay 6 --fund homes --select 0 --estimates --expect dilemma:homes_cladding"
  "project-cranes|--seed 70 --autoplay 6 --fund deep_port --select 0 --estimates --expect dilemma:port_marsh_birds"
  "project-gift|--seed 70 --autoplay 6 --fund university --select 0 --estimates --expect dilemma:university_gift"
  "project-ribbon|--seed 53 --autoplay 8 --fund homes --select 0 --estimates --expect dilemma:works_ribbon"
  "project-raid|--seed 37 --autoplay 5 --fund fast_line --select 4 --estimates --expect raid:budget_review"
  "project-raid-nurses|--seed 7 --autoplay 8 --fund care --select 3 --estimates --expect raid:nurses_pay"
  "first-guide|--seed 3 --autoplay 1 --guide 0"
  "desk|--seed 3 --autoplay 2"
  "title-continue|"
  "desk-picked|--seed 3 --autoplay 1 --select 0"
  "desk-capital|--seed 3 --autoplay 1 --select 0 --spend voters"
  "two-papers|--seed 6 --autoplay 6 --papers 1 --expect papers:2"
  "three-papers|--seed 36 --autoplay 4 --papers --expect papers:3"
  "desk-vote|--seed 3 --autoplay 1 --vote"
  "desk-accounts|--seed 772 --autoplay 5 --expect dilemma:protest_capital"
  "desk-accounts-believed|--seed 772 --autoplay 5 --back labour --select 1 --estimates --expect dilemma:protest_capital"
  "desk-accounts-docks|--seed 33 --autoplay 5 --estimates --expect dilemma:port_strike"
  "desk-accounts-boats|--seed 27 --autoplay 3 --back interior --select 0 --estimates --expect dilemma:refugee_boats"
  "desk-accounts-prisons|--seed 43 --autoplay 5 --back labour --select 1 --estimates --expect dilemma:prisons_full"
  "desk-accounts-signed|--seed 772 --autoplay 5 --write interior --estimates --expect dilemma:protest_capital"
  "desk-accounts-hedged|--seed 33 --autoplay 5 --write finance --estimates --expect dilemma:port_strike"
  "desk-past-opens|--background company_boss --seed 70 --autoplay 8 --estimates --expect dilemma:bridge_collapse"
  "desk-past-picked|--background company_boss --seed 70 --autoplay 8 --select 4 --estimates --expect dilemma:bridge_collapse"
  "desk-past-closes|--background doctor --seed 18 --autoplay 6 --estimates --expect dilemma:budget_review"
  "desk-all-panels|--seed 3 --autoplay 6 --estimates --show-stats --chronicle"
  "careers|--careers"
  "desk-factions|--seed 3 --autoplay 2 --meters factions --slot 2"
  "desk-cabinet|--seed 3 --autoplay 2 --meters cabinet --slot 3"
  "careers-full|--careers"
  "careers-new|--careers new"
  "careers-delete|--careers delete"
  "report|--seed 3 --autoplay 2 --report"
  "report-vote|--seed 3 --autoplay 1 --vote --report"
  "report-capital|--seed 3 --autoplay 1 --select 0 --spend cabinet --report"
  "report-papers|--seed 3 --autoplay 2 --report --report-page papers"
  "report-street|--seed 3 --autoplay 2 --report --report-page street"
  "report-clues-papers|--seed 33 --autoplay 5 --report --report-page papers --expect dilemma:port_strike"
  "report-clues-street|--seed 503 --autoplay 5 --report --report-page street --expect dilemma:port_strike"
  "report-clues-elsewhere|--seed 138 --autoplay 5 --report --report-page elsewhere --expect dilemma:port_strike"
  "report-inside|--seed 15 --autoplay 8 --report --report-page inside"
  "report-cabinet|--seed 15 --autoplay 8 --report --report-page cabinet"
  "report-appointment|--seed 26 --autoplay 8 --report --report-page appointment"
  "report-memo|--seed 17 --autoplay 4 --report --report-page memo"
  "report-note|--seed 4 --autoplay 4 --report --report-page note"
  "report-note-2|--seed 4 --autoplay 4 --report --report-page note-2"
  "report-resignation|--seed 4 --autoplay 8 --report --report-page resignation"
  "report-resignation-2|--seed 549 --autoplay 9 --report --report-page resignation-2"
  "phone|--seed 3 --autoplay 2 --phone"
  "phone-poll-region|--seed 3 --autoplay 6 --phone --poll standard:region"
  "moods|--seed 3 --autoplay 6 --moods"
  "moods-numbers|--seed 3 --autoplay 6 --moods --show-stats"
  "ministries|--seed 3 --autoplay 2 --ministries"
  "bulletin|--seed 3 --autoplay 2 --bulletin --briefed"
  "crisis-desk|--seed 3 --crisis --autoplay 3 --expect crisis:1"
  "crisis-paper|--seed 3 --crisis --autoplay 4 --select 0 --expect dilemma:fixture_dam_evacuation"
  "crisis-folder|--seed 3 --crisis --autoplay 5 --crisis-folder --expect crisis:2"
  "crisis-folder-full|--seed 17 --crisis --autoplay 11 --crisis-folder --show-stats --expect crisis:5"
  "crisis-chronicle|--seed 17 --crisis --autoplay 5 --estimates --chronicle --expect crisis:2"
  "crisis-calendar|--seed 3 --crisis --autoplay 5 --calendar --expect crisis:2"
  "crisis-bank|--seed 14 --autoplay 8 --expect dilemma:ostrand_first_queue"
  "crisis-bank-late|--seed 14 --autoplay 14 --select 3 --expect dilemma:ostrand_one_crown"
  "ministries-records|--seed 2 --autoplay 5 --ministries --expect record"
  "secret-desk|--seed 27 --autoplay 9 --estimates --expect dilemma:three_ships"
  "secret-picked|--seed 27 --autoplay 9 --select 0 --estimates --expect dilemma:three_ships"
  "secret-docked|--seed 27 --autoplay 9 --select 2 --expect dilemma:three_ships"
  "report-secret|--seed 27 --autoplay 10 --report --report-page front --expect kept"
  "report-revealed|--seed 133 --autoplay 14 --report --report-page inside --form-default --expect revealed"
  "good-servant|--seed 87 --autoplay 10 --select 0 --estimates --form-default --expect dilemma:good_servant"
  "good-servant-price|--seed 110 --autoplay 17 --select 3 --estimates --form-default --expect dilemma:good_servant_price"
  "zero-hour-warning|--seed 540 --autoplay 10 --select 0 --estimates --expect dilemma:zero_hour_warning"
  "zero-hour-warning-broke|--seed 160 --autoplay 10 --select 0 --estimates --expect dilemma:zero_hour_warning"
  "zero-hour-warning-broke-banks|--seed 160 --autoplay 10 --select 1 --estimates --expect dilemma:zero_hour_warning"
  "zero-hour|--seed 949 --autoplay 16 --select 2 --estimates --form-default --expect dilemma:zero_hour"
  "zero-hour-after|--seed 907 --autoplay 16 --select 1 --estimates --form-default --expect dilemma:zero_hour_after"
  "ally-strikes|--seed 59 --autoplay 10 --select 0 --estimates --write interior --expect dilemma:ally_strikes"
  "ally-strikes-war|--seed 3168 --autoplay 16 --select 0 --estimates --form-default --expect dilemma:strikes_war"
  "ally-strikes-truce|--seed 187 --autoplay 16 --select 1 --estimates --form-default --expect dilemma:strikes_truce"
  "ally-strikes-inquiry|--seed 187 --autoplay 19 --select 0 --estimates --form-default --expect dilemma:strikes_inquiry"
  "lake-house|--seed 26 --autoplay 10 --select 0 --estimates --expect dilemma:lake_house"
  "lake-house-funeral|--seed 85 --autoplay 16 --select 1 --estimates --form-default --expect dilemma:lake_house_funeral"
  "lake-house-deal|--seed 85 --autoplay 18 --select 0 --estimates --form-default --expect dilemma:lake_house_deal"
  "wrong-man|--seed 86 --autoplay 10 --select 2 --estimates --form-default --expect dilemma:wrong_man"
  "wrong-man-letter|--seed 212 --autoplay 16 --select 1 --estimates --form-default --expect dilemma:wrong_man_letter"
  "crown-friday|--seed 84 --autoplay 11 --select 0 --estimates --expect dilemma:crown_friday"
  "crown-after|--seed 240 --autoplay 16 --select 1 --estimates --form-default --expect dilemma:crown_after"
  "moravec-ill|--seed 327 --autoplay 14 --select 0 --estimates --form-default --expect dilemma:moravec_ill"
  "moravec-last-budget|--seed 801 --autoplay 18 --select 0 --estimates --form-default --expect dilemma:moravec_last_budget"
  "eleven-days|--seed 88 --autoplay 14 --select 1 --estimates --form-default --expect dilemma:eleven_days"
  "eleven-days-after|--seed 294 --autoplay 17 --select 0 --estimates --form-default --expect dilemma:eleven_days_after"
  "byelection|--byelections --seed 0 --autoplay 6 --select 0 --estimates --expect dilemma:byelection"
  "byelection-partner|--byelections --seed 9 --autoplay 18 --select 3 --estimates --form-default --partners 2 --expect dilemma:byelection"
  "report-byelection|--byelections --seed 0 --autoplay 7 --report --report-page byelection"
  "report-byelection-partner|--byelections --seed 9 --autoplay 19 --report --form-default --partners 2 --report-page byelection"
  "report-byelection-majority|--byelections --seed 288 --autoplay 20 --report --form-default --partners 1 --report-page byelection --expect independent"
  "report-truth|--seed 2 --autoplay 2 --report --report-page inside --expect record"
  "pause|--seed 3 --autoplay 2 --pause"
  "calendar|--seed 3 --autoplay 3 --calendar 1"
  "election-paper|--seed 3 --autoplay 60 --to-election --report"
  "election-night|--seed 3 --autoplay 60 --to-election --report --election-night --seats 0.5"
  "election-verdict|--seed 3 --autoplay 60 --to-election --report --election-night --seats 1"
  "form-government|--seed 3 --autoplay 300 --expect government"
  "meter-warning|--seed 2 --autoplay 11 --expect warning"
  "election-speech|--seed 3 --autoplay 13 --form-default --expect dilemma:election_speech"
  "election-speech-partners|--seed 3 --autoplay 13 --form-default --partners 2 --select 0 --expect dilemma:election_speech"
  "game-over|--seed 3 --autoplay 30 --report --form-default --expect over"
  "game-over-score|--seed 3 --autoplay 30 --report --form-default --over-page score --expect over"
  "game-over-score-skipped|--seed 3 --autoplay 30 --report --form-default --over-page score --skip-subjects epidemics --expect over"
  "hardest-ask|--seed 3 --autoplay 30 --form-default --hardest ask --expect over"
  "hardest-pick|--seed 3 --autoplay 30 --form-default --hardest pick --expect over"
  "hardest-card|--seed 3 --autoplay 30 --form-default --hardest card --expect over"
  "hardest-card-secret|--seed 4 --autoplay 60 --form-default --hardest secret --expect over"
  "hardest-card-story|--seed 4 --autoplay 60 --form-default --hardest story --expect over"
  "game-over-truth|--seed 3 --autoplay 30 --report --form-default --over-page truth --briefed --expect over"
  "game-over-history|--seed 3 --autoplay 30 --report --form-default --over-page history --expect over"
  "game-over-memoir|--seed 3 --autoplay 30 --report --form-default --over-page history --memoirs write --expect over"
  "game-over-history-oath|--seed 23 --autoplay 60 --report --form-default --inquiry half,half,half --over-page history --expect over"
  "game-over-memoir-oath|--seed 23 --autoplay 60 --report --form-default --inquiry half,half,half --over-page history --memoirs write --expect over"
  "game-over-memoir-blame|--seed 3 --autoplay 30 --report --form-default --over-page history --memoirs blame --expect over"
  "game-over-memoir-reviews|--seed 3 --autoplay 30 --report --form-default --over-page history --memoirs reviews --expect over"
  "game-over-record|--seed 3 --autoplay 30 --report --form-default --over-page record --expect over"
  "game-over-legacy|--seed 3 --autoplay 30 --report --form-default --over-page legacy --expect over"
  "game-over-politics|--seed 3 --autoplay 30 --report --form-default --over-page politics --expect over"
  "game-over-road|--seed 3 --autoplay 30 --report --form-default --over-page road --expect over"
  "game-over-compare|--seed 3 --autoplay 30 --report --form-default --over-page record --compare --past-games 7 --expect over"
  "game-over-chart|--seed 3 --autoplay 30 --report --form-default --over-page record --past-games 7 --expect over"
  "game-over-unlock|--seed 5 --autoplay 30 --form-default --scenario after_the_crash --expect win"
  "game-over-inherited|--past-games 1 --inherit --seed 4 --autoplay 40 --form-default --over-page score --expect over"
  "game-over-aim|--background doctor --seed 3 --autoplay 60 --form-default --over-page history --expect over"
  "game-over-leader|--seed 3 --autoplay 30 --report --form-default --leader --expect over"
)
args_of() { # screen name -> its arguments; fails if there's no such screen
  local s
  for s in "${screens[@]}"; do
    [[ "${s%%|*}" == "$1" ]] && { echo "${s#*|}"; return 0; }
  done
  return 1
}
# Some screens show the careers that earlier shots saved. When --only or
# --part leaves those shots out, they are played first, without being checked.
saved_by() {
  case "$1" in
    title-continue | careers) echo "desk" ;;
    careers-*) echo "desk desk-factions desk-cabinet" ;;
  esac
}
walked=()
if [[ -n "$only" ]]; then
  IFS=, read -ra names <<< "$only"
  for n in "${names[@]}"; do
    a="$(args_of "$n")" || { echo "no screen called $n (see the list in scripts/ui-walk.sh)"; exit 2; }
    walked+=("$n|$a")
  done
else
  walked=("${screens[@]}")
fi
total=${#walked[@]}
from=$((total * (part - 1) / parts)) to=$((total * part / parts))
walked=("${walked[@]:from:to - from}")
# label | arguments: a laptop, a full HD monitor, and full HD at 150% zoom
# (--size is in points, so that is 1280x720 points scaled by 1.5).
sizes=("1280x800|--size 1280x800" "1920x1080|--size 1920x1080" "1920x1080-150|--size 1280x720 --ui-scale 1.5")
$quick && sizes=("${sizes[0]}")

# A throwaway save folder: never the tester's own settings.
save="$(mktemp -d)"
trap 'rm -rf "$save"' EXIT
export LEADER_SAVE_DIR="$save"
# Four player packs, two of them broken, so the card has a second page. Only
# shots with --use-packs play with them.
for p in harbour_tales quiet_streets broken_tide lost_ledger; do
  mkdir -p "$save/packs"
  cp -r docs/example-pack "$save/packs/$p"
  sed -i.bak "s/harbour_tales/$p/" "$save/packs/$p/pack.toml"
done
sed -i.bak 's/^name = .*/name = "Quiet Streets and Other Short Stories"/' "$save/packs/quiet_streets/pack.toml"
sed -i.bak 's/set_flags = \[.*/set_flags = ["blanket_pardon"]/' "$save/packs/broken_tide/dilemmas/lighthouse.toml"
echo 'id = "lost_ledger"' > "$save/packs/lost_ledger/pack.toml"

fail=0 warn=0 runs=0 played=" "
summary="$out/summary.md"
{ echo "# UI walk ($settings settings)"; echo; echo "| Screen | Size | Result |"; echo "|---|---|---|"; } > "$summary"
for s in "${walked[@]}"; do
  name="${s%%|*}" args="${s#*|}"
  for before in $(saved_by "$name"); do
    [[ "$played" == *" $before "* ]] && continue
    # shellcheck disable=SC2046 # word-splitting the argument list is the point
    timeout 180 "$exe" $(args_of "$before") --screenshot "$save/before.png" > /dev/null 2>&1
    played+="$before "
  done
  played+="$name "
  key="$name"
  [[ "$settings" == standard ]] || key="$settings/$name"
  for z in "${sizes[@]}"; do
    size="${z%%|*}" extra="${z#*|}"
    shot="$out/$name-$size.png"
    log="$out/$name-$size.log"
    # A profile left by an earlier shot would hide what a win unlocks.
    rm -f "$shot" "$save/profile.json"
    # shellcheck disable=SC2086 # word-splitting the argument lists is the point
    timeout 180 "$exe" $args $extra $flags --screenshot "$shot" > "$log" 2>&1
    code=$?
    runs=$((runs + 1))
    problems=()
    [[ $code -eq 0 ]] || problems+=("exited with $code")
    [[ -s "$shot" ]] || problems+=("no screenshot")
    grep -qE "panicked|^Error:" "$log" && problems+=("$(grep -m1 -E "panicked|^Error:" "$log")")
    result="ok"
    while read -r line; do
      [[ -n "$line" ]] || continue
      panel="${line#overflow: }"; panel="${panel% needs *}"
      if grep -qxF "$key $size $panel" "$known" 2>/dev/null; then
        echo "::warning::$key at $size: $line (known, #173)"
        warn=$((warn + 1)); result="known: $line"
      else
        problems+=("$line")
      fi
    done < <(grep '^overflow: ' "$log")
    if [[ ${#problems[@]} -gt 0 ]]; then
      for p in "${problems[@]}"; do echo "::error::$key at $size: $p"; done
      fail=$((fail + 1)); result="**FAIL**: ${problems[*]}"
    fi
    echo "| $key | $size | $result |" >> "$summary"
  done
done

# Known entries that no longer overflow at any size: time to delete them.
while read -r entry; do
  [[ -z "$entry" || "$entry" == \#* ]] && continue
  read -r screen size panel <<< "$entry"
  if [[ "$settings" == standard ]]; then
    [[ "$screen" == */* ]] && continue
  else
    [[ "$screen" == "$settings/"* ]] || continue
    screen="${screen#"$settings/"}"
  fi
  log="$out/$screen-$size.log"
  if [[ -f "$log" ]] && ! grep -q "overflow: $panel needs" "$log"; then
    echo "::notice::$entry now fits: delete it from $known."
  fi
done < "$known"

echo
echo "$runs screens checked with $settings settings, $fail failed, $warn known overflows (#173). Screenshots: $out/"
{ echo; echo "$runs checked, $fail failed, $warn known overflows."; } >> "$summary"
[[ $fail -eq 0 ]]
