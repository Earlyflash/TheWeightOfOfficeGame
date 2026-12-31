#!/usr/bin/env bash
# The test bots' results for each release (#707): the page /test-bots/ on the
# website, and the table in each release's notes. Both read
# site/data/bot-results.json, which only this script writes. Needs jq.
#   scripts/bot-results.sh add 0.1.0 2027-01-05 balance.json
#       record a release from `polsim balance --json` (replaces it if there);
#       scripts/prepare-release.sh runs this
#   scripts/bot-results.sh table 0.1.0
#       print that release's table as Markdown; nothing if it has none
set -euo pipefail
cd "$(dirname "$0")/.."
DATA="${BOT_RESULTS:-site/data/bot-results.json}"
PAGE="https://theweightofoffice.com/test-bots/"
usage() { sed -n '2,11s/^# \{0,1\}//p' "$0" >&2; exit 2; }
command -v jq > /dev/null || { echo "error: bot-results.sh needs jq" >&2; exit 1; }

case "${1:-}" in
  add)
    [[ $# -eq 4 ]] || usage
    tmp="$(mktemp)"
    trap 'rm -f "$tmp"' EXIT
    jq --arg v "${2#v}" --arg date "$3" --slurpfile balance "$4" '
      # A turn is three months (months_per_turn in content/world.toml).
      def months: . * 3 | round;
      # An ending in plain words. A new kind of ending still gets a line.
      def words:
        { "retired": "Served both terms",
          "lost_election:term1": "Lost the first election",
          "lost_election:term2": "Lost the second election",
          "collapse:treasury": "The money ran out",
          "collapse:stability": "Order broke down",
          "cabinet_collapse": "The cabinet walked out" }[.] // "Another way";
      def version: split("-")[0] | split(".") | map(tonumber);
      $balance[0] as $b
      | [ .bots[].id as $id
          | ($b[$id] // error("no results for the bot \($id)")) as $r
          | { ($id): {
                won: ($r.win_rate * 100 | round),
                months: ($r.mean_turns | months),
                endings: ($r.endings | to_entries
                  | group_by(.key | words)
                  | map({ label: (.[0].key | words), games: (map(.value) | add) })
                  | sort_by(-.games, .label)
                  | map({ label, percent: (.games * 100 / $r.runs | round) })) } }
        ] as $results
      | { version: $v, date: $date, games: $b[.bots[0].id].runs, results: ($results | add) } as $new
      | .releases |= (map(select(.version != $v)) + [$new] | sort_by(.version | version) | reverse)
    ' "$DATA" > "$tmp"
    cat "$tmp" > "$DATA"
    ;;
  table)
    [[ $# -eq 2 ]] || usage
    [[ -f "$DATA" ]] || exit 0
    jq -r --arg v "${2#v}" --arg page "$PAGE" '
      def plural($word): "\(.) \($word)\(if . == 1 then "" else "s" end)";
      def commas: tostring | gsub("(?<d>[0-9])(?=([0-9]{3})+$)"; "\(.d),");
      def length_words:
        [ (. / 12 | floor | select(. > 0) | plural("year")), (. % 12 | select(. > 0) | plural("month")) ] | join(" ");
      .bots as $bots | .releases as $all
      | ($all | map(.version) | index($v)) as $i
      | select($i != null)
      | $all[$i] as $r | $all[$i + 1] as $before
      | "### How our test bots did",
        "",
        "Before each release, three bots play \($r.games | commas) games each to check that the game is still hard but fair. They are simulated players, not real ones.",
        "",
        "| Bot | Served both terms | Average career | Most common way to lose |",
        "|---|---|---|---|",
        ( $bots[] | $r.results[.id] as $x
          | "| \(.name) | \($x.won)%\(if $before then " (\($before.results[.id].won)% in v\($before.version))" else "" end) | \($x.months | length_words) | \($x.endings | map(select(.label != "Served both terms")) | .[0].label // "None") |" ),
        "",
        "[What each bot does, and every release so far](\($page))"
    ' "$DATA"
    ;;
  *) usage ;;
esac
