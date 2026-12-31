#!/usr/bin/env bash
# Tests for the release scripts that can't be tried for real without
# publishing something (#287): rollback-release.sh against a pretend `gh`
# that keeps its releases in a file, and release-notes.sh's empty check.
# Run by check.sh. Needs jq. Touches nothing outside a temporary folder.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

# The pretend gh: GET releases, GET releases/latest, PATCH releases/<id>.
mkdir "$tmp/bin"
cat > "$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
[[ "$1" == api ]] || exit 64
shift
method=GET path="" fields='{}'
while [[ $# -gt 0 ]]; do
  case "$1" in
    -X) method="$2"; shift ;;
    -f) fields="$(jq -c --arg k "${2%%=*}" --arg v "${2#*=}" '.[$k] = $v' <<<"$fields")"; shift ;;
    --input) fields="$(cat)"; shift ;;
    --jq) shift ;;
    --silent) ;;
    *) path="$1" ;;
  esac
  shift
done
echo "$method $path" >> "$FAKE_LOG"
case "$method $path" in
  "GET "*"/releases/latest") jq -r '.[] | select(.latest) | .tag_name' "$FAKE_DB" ;;
  "GET "*"/releases?per_page=100") cat "$FAKE_DB" ;;
  "PATCH "*"/releases/"*)
    jq --argjson id "${path##*/}" --argjson f "$fields" '
      (if $f.make_latest == "true" then map(.latest = false) else . end)
      | map(if .id == $id then . + ($f | del(.make_latest))
              | (if $f.make_latest then .latest = ($f.make_latest == "true") else . end)
            else . end)' "$FAKE_DB" > "$FAKE_DB.new"
    mv "$FAKE_DB.new" "$FAKE_DB" ;;
  *) echo "pretend gh: unexpected $method $path" >&2; exit 64 ;;
esac
GH
chmod +x "$tmp/bin/gh"
export FAKE_DB="$tmp/db.json" FAKE_LOG="$tmp/log" ROLLBACK_WAIT=0

reset() { # v0.0.10 is live; v0.0.9 is the one before (not v0.0.8, by text)
  jq -n '[
    {id: 1, tag_name: "v0.0.8", draft: false, prerelease: false, assets: [1], body: "eight"},
    {id: 2, tag_name: "v0.0.9", draft: false, prerelease: false, assets: [1], body: "nine"},
    {id: 3, tag_name: "v0.0.10", draft: false, prerelease: false, assets: [1], body: "ten", latest: true},
    {id: 4, tag_name: "v0.0.11", draft: true, prerelease: false, assets: [1], body: "draft"},
    {id: 5, tag_name: "v0.0.12", draft: false, prerelease: false, assets: [], body: "no files"},
    {id: 6, tag_name: "v0.1.0-rc.1", draft: false, prerelease: true, assets: [1], body: "rc"}]' > "$FAKE_DB"
  : > "$FAKE_LOG"
}
rollback() { PATH="$tmp/bin:$PATH" scripts/rollback-release.sh "$@" > "$tmp/out" 2>&1; }
db() { jq -r "$1" "$FAKE_DB"; }
latest() { db '.[] | select(.latest) | .tag_name'; }
unchanged() { if grep -q PATCH "$FAKE_LOG"; then fail "$1 changed a release"; fi; }

reset
rollback v0.0.10 --dry-run || fail "dry run: $(cat "$tmp/out")"
grep -q "latest becomes v0.0.9" "$tmp/out" || fail "dry run names the wrong release"
unchanged "a dry run"

rollback v0.0.10 --reason $'It crashes\non start.' || fail "rollback: $(cat "$tmp/out")"
[[ "$(latest)" == v0.0.9 ]] || fail "latest is $(latest), not v0.0.9"
[[ "$(db '.[2].prerelease')" == true ]] || fail "the bad release is not a pre-release"
notes="$(db '.[2].body')"
[[ "$notes" == "<!-- rolled-back -->"*"v0.0.10 has been withdrawn"*"It crashes on start."*"releases/tag/v0.0.9"*ten ]] ||
  fail "unexpected notes: $notes"
[[ "$(db length)" == 6 ]] || fail "a release was removed"

rollback v0.0.10 || fail "second run: $(cat "$tmp/out")"
[[ "$(db '.[2].body')" == "$notes" ]] || fail "a second run changed the notes"

# An older bad release: latest stays where it is.
reset
rollback v0.0.8 || fail "old release: $(cat "$tmp/out")"
[[ "$(latest)" == v0.0.10 ]] || fail "rolling back an old release moved latest to $(latest)"

reset
if rollback v9.9.9; then fail "an unknown tag was accepted"; fi
if rollback v0.0.11; then fail "a draft was accepted"; fi
if rollback; then fail "no tag was accepted"; fi
jq 'map(select(.id >= 3))' "$FAKE_DB" > "$tmp/one" && mv "$tmp/one" "$FAKE_DB"
if rollback v0.0.10; then fail "rolled back with nothing to go back to"; fi
unchanged "a refused rollback"

# release-notes.sh: a section needs an entry, not just headings.
mkdir -p "$tmp/repo/scripts"
cp scripts/release-notes.sh "$tmp/repo/scripts/"
printf '# Changelog\n\n## [0.0.3] - 2026-01-03\n\n### Added\n\n## [0.0.2] - 2026-01-02\n\n### Fixed\n\n- A thing.\n\n## [0.0.1] - 2026-01-01\n' \
  > "$tmp/repo/CHANGELOG.md"
notes() { "$tmp/repo/scripts/release-notes.sh" "$1" 2> /dev/null; }
[[ "$(notes v0.0.2)" == $'### Fixed\n\n- A thing.' ]] || fail "release notes for 0.0.2"
for v in 0.0.1 0.0.3 0.0.4; do
  if notes "$v" > /dev/null; then fail "empty notes for $v were accepted"; fi
done

# bot-results.sh: records a release once, newest first, and adds its table to
# the notes; a release without results keeps plain notes.
cp scripts/bot-results.sh "$tmp/repo/scripts/"
mkdir -p "$tmp/repo/site/data"
jq '.releases = []' site/data/bot-results.json > "$tmp/repo/site/data/bot-results.json"
played() { # win rate -> what `polsim balance --json` prints, in short
  jq -n --argjson w "$1" '{win_rate: $w, mean_turns: 20.4, runs: 200,
    endings: {retired: (200 * $w), "collapse:treasury": 30, "collapse:new_meter": 1}}
    | {greedy: ., populist: ., random: .}' > "$tmp/played.json"
}
bots() { "$tmp/repo/scripts/bot-results.sh" "$@"; }
played 0.5; bots add 0.0.10 2026-02-01 "$tmp/played.json"
played 0.4; bots add v0.0.2 2026-01-02 "$tmp/played.json"
played 0.25; bots add 0.0.2 2026-01-02 "$tmp/played.json"
[[ "$(jq -r '[.releases[].version] | join(" ")' "$tmp/repo/site/data/bot-results.json")" == "0.0.10 0.0.2" ]] ||
  fail "bot results are not one per release, newest first"
line="$(bots table v0.0.10 | grep careful)"
[[ "$line" == "| The careful leader | 50% (25% in v0.0.2) | 5 years 1 month | The money ran out |" ]] || fail "bot table: $line"
[[ "$(notes v0.0.2)" == $'### Fixed\n\n- A thing.\n\n### How our test bots did'* ]] || fail "no bot table in the notes"
[[ -z "$(bots table 0.0.1)" ]] || fail "a table for a release without results"
echo "release scripts: all tests passed"
