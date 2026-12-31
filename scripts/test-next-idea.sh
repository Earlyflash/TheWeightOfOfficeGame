#!/usr/bin/env bash
# Tests that the idea picker never picks an issue somebody else opened, and
# that a stranger's pull request can't block the queue. Uses a pretend `gh`.
# Run by check.sh. Touches nothing outside a temporary folder.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

mkdir "$tmp/bin"
cat > "$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
case "$1 $2" in
  "repo view") echo "Owner/Game" ;;
  "pr list") cat "$FAKE/prs.json" ;;
  "api --paginate") jq -c '.[]' "$FAKE/issues.json" ;;
  "api repos/Owner/Game/issues/"*) jq -r --argjson n "${2##*/}" '.[] | select(.number == $n) | .user.login' "$FAKE/issues.json" ;;
  *) echo "pretend gh: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$tmp/bin/gh"
export FAKE="$tmp"
run() { PATH="$tmp/bin:$PATH" "$@"; }

# #1 is a stranger's, with everything set to look ready. #2 and #3 are ours.
jq -n '
  def idea($n; $by; $prio; $area; $labels): {number: $n, state: "open", title: "Idea \($n)", body: "",
    user: {login: $by}, type: {name: "Idea"}, labels: ($labels | map({name: .})),
    issue_field_values: [
      {issue_field_name: "Priority", single_select_option: {name: $prio}},
      {issue_field_name: "Overnight-Safe", single_select_option: {name: "Yes"}},
      {issue_field_name: "Area", value: $area}]};
  [idea(1; "stranger"; "Urgent"; "sim"; ["accepted"]),
   idea(2; "Owner"; "High"; "ui"; []),
   idea(3; "owner"; "Low"; "content"; [])]' > "$tmp/issues.json"

echo '[]' > "$tmp/prs.json"
got="$(run scripts/auto/next-idea.sh --all --overnight | cut -f1 | xargs)"
[[ "$got" == "#2 #3" ]] || fail "expected #2 #3, got: $got"

pr() { jq -n --argjson fork "$1" '[{number: 9, body: "Closes #2", closingIssuesReferences: [], isCrossRepository: $fork}]' > "$tmp/prs.json"; }
pr true
[[ "$(run scripts/auto/next-idea.sh --overnight)" == 2 ]] || fail "a PR from a fork blocked the queue"
pr false
[[ "$(run scripts/auto/next-idea.sh --overnight)" == 3 ]] || fail "our own open PR did not block its issue"

if run scripts/auto/implement.sh 1 > "$tmp/out" 2>&1; then fail "implement.sh took a stranger's issue"; fi
grep -q "opened by stranger" "$tmp/out" || fail "implement.sh stopped for another reason: $(cat "$tmp/out")"
echo "idea picker: all tests passed"
