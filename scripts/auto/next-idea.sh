#!/usr/bin/env bash
# Print the number of the Idea issue to build next, or nothing if none is
# eligible. Needs an authenticated `gh`.
# Usage: next-idea.sh [--all] [--overnight]
#   --all        print every eligible issue in order, with priority and title
#   --overnight  only ideas with Overnight-Safe = Yes (what unattended builds use)
#
# Rule (the same one the scheduled builds follow; see ideas/README.md):
# open issues of type Idea, opened by the repo's owner (Paul and our own
# sessions; anyone can open an issue in a public repo, so nobody else's is ever
# built directly, see CONTRIBUTING.md "Suggesting an idea"), not claimed (Stage empty/Todo, no `in-progress`
# or `in-test` label, built-in Status not started), every issue on the
# "Depends on:" line closed or in test (merged into next), no open PR linking it, no open PR's idea in the same Area
# (PRs from forks don't count: a stranger's PR must not block the queue). Highest
# Priority wins (Urgent > High > Medium > Low > unset), then lowest number.
# Field values are read from the API, not hard-coded labels.
set -euo pipefail
cd "$(dirname "$0")/../.."
repo="$(gh repo view --json nameWithOwner --jq .nameWithOwner)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
gh api --paginate "repos/$repo/issues?state=all&per_page=100" --jq '.[]' >"$tmp/issues.jsonl"
gh pr list --state open --limit 200 --json number,body,closingIssuesReferences,isCrossRepository >"$tmp/prs.json"
python3 - "$tmp" "${repo%%/*}" "$@" <<'PY'
import json, re, sys
d, owner, args = sys.argv[1], sys.argv[2].lower(), sys.argv[3:]
issues = [json.loads(l) for l in open(f"{d}/issues.jsonl") if l.strip()]
issues = [i for i in issues if "pull_request" not in i]
prs = json.load(open(f"{d}/prs.json"))
by_num = {i["number"]: i for i in issues}
closed = {i["number"] for i in issues if i["state"] == "closed"}
# Merged into next but not yet main: the work exists on next, which builds
# branch from, so it satisfies a dependency.
closed |= {i["number"] for i in issues if "in-test" in {l["name"] for l in i.get("labels") or []}}

def fields(i):
    out = {}
    for f in i.get("issue_field_values") or []:
        opt = f.get("single_select_option")
        out[f["issue_field_name"].lower()] = (opt or {}).get("name", f.get("value"))
    return out

PRIO = {"urgent": 0, "high": 1, "medium": 2, "low": 3}
link = re.compile(r'(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|part of)\s+#(\d+)')
taken, busy_areas = set(), set()
for p in prs:
    if p.get("isCrossRepository"):
        continue
    nums = {r["number"] for r in p.get("closingIssuesReferences") or []}
    nums |= {int(n) for n in link.findall(p.get("body") or "")}
    taken |= nums
    for n in nums:
        a = fields(by_num.get(n, {})).get("area")
        if a:
            busy_areas.add(str(a).strip().lower())

def claimed(i, f):
    stage = str(f.get("stage") or "todo").lower()
    status = ((i.get("status") or {}).get("category") or "").lower()
    labels = {l["name"] for l in i.get("labels") or []}
    return stage != "todo" or labels & {"in-progress", "in-test"} or status in {"started", "in_progress", "done", "completed"}

ok = []
for i in issues:
    if i["state"] != "open" or (i.get("type") or {}).get("name") != "Idea":
        continue
    if ((i.get("user") or {}).get("login") or "").lower() != owner:
        continue
    f = fields(i)
    if claimed(i, f) or i["number"] in taken:
        continue
    if "--overnight" in args and str(f.get("overnight-safe", "")).lower() != "yes":
        continue
    if str(f.get("area", "")).strip().lower() in busy_areas:
        continue
    # "Depends on: #12, #34" (the documented line) or the Idea form's
    # "### Depends on" heading with "#12, #34" on the next line. Only a list
    # of issues at the start counts: "None. Related to #44" is no dependency.
    m = re.search(r'(?im)^(?:#+[ \t]*)?depends on[ \t]*:?[ \t]*\n?(?:[ \t]*\n)*[ \t]*((?:#\d+[ \t,]*)+)', i.get("body") or "")
    deps = {int(n) for n in re.findall(r'#(\d+)', m.group(1))} if m else set()
    if deps - closed:
        continue
    ok.append((PRIO.get(str(f.get("priority", "")).lower(), 4), i["number"], f.get("priority", "-"), i["title"]))
ok.sort()
if "--all" in args:
    for _, n, p, t in ok:
        print(f"#{n}\t{p}\t{t}")
elif ok:
    print(ok[0][1])
PY
