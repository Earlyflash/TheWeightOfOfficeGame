#!/usr/bin/env python3
"""Throughput report: how Claude's (and Paul's) work on this repo is going.

Pulls issues, pull requests, workflow runs and releases from the GitHub REST
API through `gh api` (so it works with GH_TOKEN in Actions and with a logged-in
`gh` locally), buckets them by ISO week and writes:

  <out>/throughput.md    Markdown, also shown as the workflow's job summary
  <out>/throughput.html  the same tables as a standalone page
  <out>/throughput.json  the raw numbers, for comparing runs

Usage: scripts/throughput.py [--repo OWNER/NAME] [--weeks 8] [--out DIR]

Metric definitions live in docs/THROUGHPUT.md; keep the two in step.
Standard library only. Read-only: it never writes to GitHub.
"""

from __future__ import annotations

import argparse
import datetime as dt
import html
import json
import os
import re
import statistics
import subprocess
import sys

CLAIM = re.compile(r"(?i)working on this in `")
LINK = re.compile(r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|part of)\s+#(\d+)")
CLAUDE = re.compile(r"(?i)generated with \[claude code\]|claude-projects-attribution|claude\.ai/code")
PRIORITY = ["Urgent", "High", "Medium", "Low", "(unset)"]
MAX_PAGES = 30


def gh(path: str) -> object:
    out = subprocess.run(["gh", "api", path], check=True, capture_output=True, text=True)
    return json.loads(out.stdout)


def paged(path: str, key: str | None = None) -> list:
    """All pages of a list endpoint (per_page=100&page=N; --paginate can stop early)."""
    sep = "&" if "?" in path else "?"
    items: list = []
    for page in range(1, MAX_PAGES + 1):
        data = gh(f"{path}{sep}per_page=100&page={page}")
        batch = data[key] if key else data
        items.extend(batch)
        if len(batch) < 100:
            break
    return items


def ts(s: str | None) -> dt.datetime | None:
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00")) if s else None


def week(t: dt.datetime) -> str:
    y, w, _ = t.isocalendar()
    return f"{y}-W{w:02d}"


def hours(a: dt.datetime, b: dt.datetime) -> float:
    return (b - a).total_seconds() / 3600


def median(xs: list[float]) -> float | None:
    return round(statistics.median(xs), 1) if xs else None


def fields(issue: dict) -> dict:
    out = {}
    for f in issue.get("issue_field_values") or []:
        opt = f.get("single_select_option")
        out[f["issue_field_name"]] = (opt or {}).get("name", f.get("value"))
    return out


def is_idea(issue: dict) -> bool:
    return "pull_request" not in issue and (issue.get("type") or {}).get("name") == "Idea"


def collect(repo: str, weeks: int, now: dt.datetime) -> dict:
    since = now - dt.timedelta(weeks=weeks)
    r = f"repos/{repo}"
    issues = paged(f"{r}/issues?state=all&sort=updated&direction=desc")
    pulls = paged(f"{r}/pulls?state=all&sort=updated&direction=desc")
    # A filtered runs query returns at most 1,000 runs, so ask one week at a time.
    runs = []
    start = since
    while start < now:
        end = min(start + dt.timedelta(days=7), now)
        runs += paged(f"{r}/actions/runs?created={start:%Y-%m-%dT%H:%M:%SZ}..{end:%Y-%m-%dT%H:%M:%SZ}",
                      key="workflow_runs")
        start = end
    releases = paged(f"{r}/releases")
    return {"issues": issues, "pulls": pulls, "runs": runs, "releases": releases, "since": since}


def claim_times(repo: str, numbers: set[int]) -> dict[int, dt.datetime]:
    """When each idea was claimed: its first "Working on this in `branch`" comment."""
    out = {}
    for n in sorted(numbers):
        for c in paged(f"repos/{repo}/issues/{n}/comments"):
            if CLAIM.search(c.get("body") or ""):
                out[n] = ts(c["created_at"])
                break
    return out


def compute(data: dict, repo: str, weeks: int, now: dt.datetime, with_claims: bool = True) -> dict:
    since = data["since"]
    wk = [week(since + dt.timedelta(weeks=i + 1)) for i in range(weeks)]
    if week(now) not in wk:
        wk = wk[1:] + [week(now)]
    rows = {w: {k: 0 for k in (
        "merged_next", "merged_main", "fix_prs", "reverts", "abandoned", "claude_prs",
        "releases", "ideas_closed", "ci_runs", "ci_failed", "ci_minutes",
    )} for w in wk}
    lists = {w: {"open_to_merge": [], "claim_to_pr": []} for w in wk}

    def row(t):
        return rows.get(week(t)) if t and t >= since else None

    merged_next = []
    for p in data["pulls"]:
        created, merged, closed = ts(p["created_at"]), ts(p["merged_at"]), ts(p["closed_at"])
        if merged and (r := row(merged)):
            base = p["base"]["ref"]
            if base == "next":
                r["merged_next"] += 1
                merged_next.append(p)
            elif base == "main":
                r["merged_main"] += 1
            title = p["title"].lower()
            r["fix_prs"] += title.startswith("fix")
            r["reverts"] += title.startswith("revert")
            r["claude_prs"] += bool(CLAUDE.search(p.get("body") or ""))
            lists[week(merged)]["open_to_merge"].append(hours(created, merged))
        elif closed and not merged and (r := row(closed)):
            r["abandoned"] += 1

    if with_claims:
        linked = {}
        for p in merged_next:
            m = LINK.search(p.get("body") or "")
            if m:
                linked[p["number"]] = int(m.group(1))
        claims = claim_times(repo, set(linked.values()))
        for p in merged_next:
            n = linked.get(p["number"])
            c, opened = claims.get(n), ts(p["created_at"])
            if c and c <= opened:
                lists[week(ts(p["merged_at"]))]["claim_to_pr"].append(hours(c, opened))

    for rel in data["releases"]:
        if (r := row(ts(rel.get("published_at")))):
            r["releases"] += 1

    for i in data["issues"]:
        if is_idea(i) and i["state"] == "closed" and (r := row(ts(i["closed_at"]))):
            r["ideas_closed"] += 1

    for run in data["runs"]:
        start = ts(run.get("run_started_at") or run["created_at"])
        if not (r := row(start)) or run["status"] != "completed":
            continue
        r["ci_runs"] += 1
        r["ci_failed"] += run["conclusion"] == "failure"
        r["ci_minutes"] += max(0.0, hours(start, ts(run["updated_at"])) * 60)

    table = []
    for w in wk:
        r = dict(rows[w], week=w)
        r["ci_minutes"] = round(r["ci_minutes"])
        r["ci_min_per_merge"] = round(r["ci_minutes"] / r["merged_next"]) if r["merged_next"] else None
        r["open_to_merge_h"] = median(lists[w]["open_to_merge"])
        r["claim_to_pr_h"] = median(lists[w]["claim_to_pr"])
        table.append(r)

    queue: dict = {"by_priority": {}, "by_stage": {}, "by_area": {}, "todo_age_days": None,
                   "in_test_age_days": None}
    todo_age, test_age = [], []
    for i in data["issues"]:
        if not is_idea(i) or i["state"] != "open":
            continue
        f = fields(i)
        labels = {lab["name"] for lab in i.get("labels") or []}
        stage = "In test" if "in-test" in labels else f.get("Stage") or "Todo"
        for key, val in (("by_priority", f.get("Priority") or "(unset)"), ("by_stage", stage),
                         ("by_area", f.get("Area") or "(unset)")):
            queue[key][val] = queue[key].get(val, 0) + 1
        age = (now - ts(i["created_at"])).total_seconds() / 86400
        if stage == "Todo":
            todo_age.append(age)
        elif stage == "In test":
            labelled = [ts(e["created_at"]) for e in paged(f"repos/{repo}/issues/{i['number']}/events")
                        if e.get("event") == "labeled" and (e.get("label") or {}).get("name") == "in-test"]
            if labelled:
                test_age.append((now - labelled[-1]).total_seconds() / 86400)
    queue["todo_age_days"] = median(todo_age)
    queue["in_test_age_days"] = median(test_age)
    queue["by_priority"] = {p: queue["by_priority"][p] for p in PRIORITY if p in queue["by_priority"]}
    for key in ("by_stage", "by_area"):
        queue[key] = dict(sorted(queue[key].items()))
    return {"repo": repo, "generated": now.isoformat(timespec="minutes"), "weeks": table, "queue": queue}


COLUMNS = [
    ("week", "Week"),
    ("merged_next", "Merged into next"),
    ("merged_main", "Merged into main"),
    ("claude_prs", "Of which Claude"),
    ("ideas_closed", "Ideas closed"),
    ("releases", "Releases"),
    ("claim_to_pr_h", "Claim → PR (h, median)"),
    ("open_to_merge_h", "PR open → merged (h, median)"),
    ("fix_prs", "fix: PRs"),
    ("reverts", "Reverts"),
    ("abandoned", "Closed unmerged"),
    ("ci_runs", "CI runs"),
    ("ci_failed", "CI failed"),
    ("ci_minutes", "CI minutes"),
    ("ci_min_per_merge", "CI min / merge"),
]


def cell(v) -> str:
    return "–" if v is None else str(v)


def markdown(rep: dict) -> str:
    out = [f"# Throughput: {rep['repo']}", "",
           f"Generated {rep['generated']} UTC. Definitions: `docs/THROUGHPUT.md`.", "",
           "## Weekly", "",
           "| " + " | ".join(h for _, h in COLUMNS) + " |",
           "|" + "---|" * len(COLUMNS)]
    for r in reversed(rep["weeks"]):
        out.append("| " + " | ".join(cell(r[k]) for k, _ in COLUMNS) + " |")
    q = rep["queue"]
    out += ["", "## Idea queue (open ideas now)", ""]
    for key, title in (("by_priority", "Priority"), ("by_stage", "Stage"), ("by_area", "Area")):
        out.append(f"- **{title}:** " + ", ".join(f"{k} {v}" for k, v in q[key].items()))
    out.append(f"- **Median age in Todo:** {cell(q['todo_age_days'])} days; "
               f"**median days in test:** {cell(q['in_test_age_days'])}")
    return "\n".join(out) + "\n"


def page(rep: dict) -> str:
    peak = {k: max([r[k] or 0 for r in rep["weeks"]] + [1]) for k, _ in COLUMNS[1:]}
    head = "".join(f"<th>{html.escape(h)}</th>" for _, h in COLUMNS)
    body = []
    for r in reversed(rep["weeks"]):
        tds = [f"<td>{r['week']}</td>"]
        for k, _ in COLUMNS[1:]:
            v = r[k]
            w = 0 if v is None else round(100 * v / peak[k])
            tds.append(f'<td><span class="bar" style="width:{w}%"></span>{cell(v)}</td>')
        body.append("<tr>" + "".join(tds) + "</tr>")
    q = rep["queue"]
    queue = "".join(
        f"<li><b>{t}:</b> " + html.escape(", ".join(f"{k} {v}" for k, v in q[key].items())) + "</li>"
        for key, t in (("by_priority", "Priority"), ("by_stage", "Stage"), ("by_area", "Area")))
    queue += (f"<li><b>Median age in Todo:</b> {cell(q['todo_age_days'])} days; "
              f"<b>median days in test:</b> {cell(q['in_test_age_days'])}</li>")
    return f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<title>Throughput: {html.escape(rep['repo'])}</title>
<style>
body{{font:14px system-ui,sans-serif;margin:2em;color:#222}}
table{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:4px 8px;text-align:right}}
th{{background:#f3f3f3;font-weight:600}}td:first-child{{text-align:left;white-space:nowrap}}
td{{position:relative}}.bar{{position:absolute;left:0;top:0;bottom:0;background:#4a7bd033;z-index:-1}}
</style></head><body>
<h1>Throughput: {html.escape(rep['repo'])}</h1>
<p>Generated {rep['generated']} UTC. Definitions: docs/THROUGHPUT.md. Newest week first;
shading is relative to each column's busiest week.</p>
<table><tr>{head}</tr>{''.join(body)}</table>
<h2>Idea queue (open ideas now)</h2><ul>{queue}</ul>
</body></html>
"""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--repo", default=os.environ.get("GITHUB_REPOSITORY", "Earlyflash/TheWeightOfOfficeGame"))
    ap.add_argument("--weeks", type=int, default=8)
    ap.add_argument("--out", default="throughput")
    args = ap.parse_args()
    now = dt.datetime.now(dt.timezone.utc)
    rep = compute(collect(args.repo, args.weeks, now), args.repo, args.weeks, now)
    os.makedirs(args.out, exist_ok=True)
    md = markdown(rep)
    for name, text in (("throughput.md", md), ("throughput.html", page(rep)),
                       ("throughput.json", json.dumps(rep, indent=2) + "\n")):
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as f:
            f.write(text)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as f:
            f.write(md)
    print(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())
