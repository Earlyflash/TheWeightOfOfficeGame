// The dashboard page (#262): server-rendered HTML with inline SVG charts, so
// it reads fully without JavaScript (there is none). Colours are the game's
// standard palette (site/static/generated/palette.css). Every value from the
// database is untrusted and goes through esc().

import type { Filter } from "./queries";
import { MIN_PICKS_TO_FLAG, WARN_AT } from "./queries";
import type * as Q from "./queries";

export interface PageData {
  filter: Filter;
  period: string;
  versions: string[];
  eventsPerDay: Awaited<ReturnType<typeof Q.eventsPerDay>>;
  installs: Awaited<ReturnType<typeof Q.installsPerDay>>;
  sessions: Awaited<ReturnType<typeof Q.sessions>>;
  endings: Awaited<ReturnType<typeof Q.endings>>;
  picks: Q.DilemmaPicks[];
  timings: Q.DilemmaTime[];
  abandoned: Awaited<ReturnType<typeof Q.abandoned>>;
  settings: Awaited<ReturnType<typeof Q.settings>>;
  crashes: Awaited<ReturnType<typeof Q.crashes>>;
  usage: Awaited<ReturnType<typeof Q.usage>>;
  report: { created_day: string; json: string } | null;
}

export const PERIODS: Record<string, { label: string; days: number | null }> = {
  "24h": { label: "24 h", days: 1 },
  "7d": { label: "7 days", days: 7 },
  "30d": { label: "30 days", days: 30 },
  all: { label: "All", days: null },
};

export function esc(v: unknown): string {
  return String(v ?? "").replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

const pct = (x: number) => `${Math.round(x * 1000) / 10}%`;
const num = (x: number | null, unit = "") => (x === null ? "–" : `${Math.round(x * 10) / 10}${unit}`);

function bar(share: number, warn = false): string {
  const w = Math.max(0, Math.min(100, share * 100));
  return `<span class="bar${warn ? " warn" : ""}"><span style="width:${w.toFixed(1)}%"></span></span>`;
}

function table(head: string[], rows: string[][], empty = "No data in this period."): string {
  if (rows.length === 0) return `<p class="muted">${empty}</p>`;
  return `<table><thead><tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr></thead><tbody>${rows
    .map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join("")}</tr>`)
    .join("")}</tbody></table>`;
}

/** A vertical bar chart of a per-day series, as inline SVG. */
function dayChart(title: string, series: { day: string; n: number }[]): string {
  if (series.length === 0) return "";
  const w = 640,
    h = 140,
    pad = 22;
  const max = Math.max(1, ...series.map((s) => s.n));
  const bw = (w - pad) / series.length;
  const bars = series
    .map((s, i) => {
      const bh = ((h - pad) * s.n) / max;
      return `<rect x="${(pad + i * bw + 1).toFixed(1)}" y="${(h - pad - bh).toFixed(1)}" width="${Math.max(1, bw - 2).toFixed(1)}" height="${bh.toFixed(1)}"><title>${esc(s.day)}: ${s.n}</title></rect>`;
    })
    .join("");
  const first = series[0].day,
    last = series[series.length - 1].day;
  return `<svg class="chart" viewBox="0 0 ${w} ${h}" role="img" aria-label="${esc(title)}">
<text x="0" y="12">${max}</text><text x="0" y="${h - pad}">0</text>
<g class="bars">${bars}</g>
<text x="${pad}" y="${h - 4}">${esc(first)}</text><text x="${w}" y="${h - 4}" text-anchor="end">${esc(last)}</text></svg>`;
}

function sumByDay(rows: { day: string; n: number }[]): { day: string; n: number }[] {
  const m = new Map<string, number>();
  for (const r of rows) m.set(r.day, (m.get(r.day) ?? 0) + r.n);
  return [...m].map(([day, n]) => ({ day, n })).sort((a, b) => a.day.localeCompare(b.day));
}

function reportHeadlines(report: PageData["report"]): string {
  if (!report) {
    return `<p class="muted">No report uploaded yet. Run <code>polsim telemetry report --json</code> and upload it (docs/TELEMETRY.md, Dashboard).</p>`;
  }
  let obj: Record<string, unknown> = {};
  try {
    obj = JSON.parse(report.json) as Record<string, unknown>;
  } catch {
    // Stored reports are always valid JSON; show nothing if not.
  }
  // Prefer a `headlines` object if the report has one, else its top-level values.
  const h = obj.headlines && typeof obj.headlines === "object" ? (obj.headlines as Record<string, unknown>) : obj;
  const rows = Object.entries(h)
    .slice(0, 40)
    .map(([k, v]) => [esc(k), `<code>${esc(typeof v === "object" ? JSON.stringify(v) : v).slice(0, 600)}</code>`]);
  return `<p class="muted">Uploaded ${esc(report.created_day)}.</p>${table(["Headline", "Value"], rows)}`;
}

const CSS = `
:root{--accent:#d6aa5c;--good:#6ebe78;--bad:#dc645a;--muted:#acaeba;--card:#22242c;--text:#e2e2e8;--bubble:#30333e;--night:#140f26;--plum:#2e1b4a;--gold:#f7c46a}
*{box-sizing:border-box}body{margin:0;background:var(--night);color:var(--text);font:15px/1.45 system-ui,sans-serif}
header{background:var(--plum);padding:12px 20px;display:flex;flex-wrap:wrap;gap:12px 24px;align-items:center}
h1{font-size:20px;margin:0;color:var(--gold)}h2{font-size:16px;margin:0 0 8px;color:var(--accent)}
form{display:flex;gap:8px;align-items:center;flex-wrap:wrap}select,button{background:var(--bubble);color:var(--text);border:1px solid var(--muted);padding:4px 8px;font:inherit}
main{display:grid;grid-template-columns:repeat(auto-fill,minmax(420px,1fr));gap:16px;padding:16px 20px}
section{background:var(--card);padding:14px 16px;border-radius:6px;overflow-x:auto}
table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:3px 8px 3px 0;vertical-align:top}th{color:var(--muted);font-weight:600}
.muted{color:var(--muted)}.warn{color:var(--bad)}.ok{color:var(--good)}code{font-size:13px;word-break:break-all}
.bar{display:inline-block;width:120px;height:10px;background:var(--bubble);vertical-align:middle}.bar>span{display:block;height:100%;background:var(--accent)}.bar.warn>span{background:var(--bad)}
.chart{width:100%;height:auto}.chart text{fill:var(--muted);font-size:11px}.chart .bars rect{fill:var(--accent)}
.flag{color:var(--bad);font-weight:600;white-space:nowrap}.nw{white-space:nowrap}.nw .bar{width:64px}a{color:var(--gold)}
`;

export function render(d: PageData): string {
  const f = d.filter;
  const periodOpts = Object.entries(PERIODS)
    .map(([k, p]) => `<option value="${k}"${k === d.period ? " selected" : ""}>${p.label}</option>`)
    .join("");
  const versionOpts = [`<option value="">All versions</option>`]
    .concat(d.versions.map((v) => `<option value="${esc(v)}"${v === f.version ? " selected" : ""}>${esc(v)}</option>`))
    .join("");

  const types = [...new Set(d.eventsPerDay.map((r) => r.type))].sort();
  const days = [...new Set(d.eventsPerDay.map((r) => r.day))].sort();
  const cell = new Map(d.eventsPerDay.map((r) => [`${r.day}|${r.type}`, r.n]));
  const eventsTable = table(
    ["Day", ...types.map(esc)],
    days.map((day) => [esc(day), ...types.map((t) => String(cell.get(`${day}|${t}`) ?? 0))]),
  );

  const activeByDay = new Map(d.installs.active.map((r) => [r.day, r.n]));
  const freshByDay = new Map(d.installs.fresh.map((r) => [r.day, r.n]));
  const installDays = [...new Set([...activeByDay.keys(), ...freshByDay.keys()])].sort();

  const games = d.endings.causes.reduce((s, c) => s + c.n, 0);
  const elections = d.endings.elections.reduce((s, c) => s + c.n, 0);

  const u = d.usage;
  const sizeWarn = u.bytesShare !== null && u.bytesShare >= WARN_AT;
  const rowsWarn = u.rowsShare >= WARN_AT;

  const settingsByKey = new Map<string, { value: string; n: number }[]>();
  for (const s of d.settings) settingsByKey.set(s.key, [...(settingsByKey.get(s.key) ?? []), s]);

  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex,nofollow">
<meta http-equiv="refresh" content="60">
<title>Weight of Office telemetry</title><style>${CSS}</style></head>
<body><header><h1>Weight of Office telemetry</h1>
<form method="get" action="/"><label>Period <select name="period">${periodOpts}</select></label>
<label>Version <select name="version">${versionOpts}</select></label><button type="submit">Show</button></form>
<span class="muted">Since ${esc(f.since)} · refreshes every 60 s · <a href="/auth/logout">Sign out</a></span></header>
<main>
<section id="usage"><h2>Free plan headroom</h2>${table(
    ["", "Used", "Of the limit"],
    [
      [
        "Database size",
        u.bytes === null ? "–" : `${num(u.bytes / 1e6)} MB`,
        u.bytesShare === null ? "–" : `${bar(u.bytesShare, sizeWarn)} ${pct(u.bytesShare)} of 500 MB${sizeWarn ? ' <span class="flag">near the limit</span>' : ""}`,
      ],
      [
        "Rows written today (estimate)",
        `${u.rowsToday} <span class="muted">(${u.itemsToday} events and files)</span>`,
        `${bar(u.rowsShare, rowsWarn)} ${pct(u.rowsShare)} of 100,000${rowsWarn ? ' <span class="flag">near the limit</span>' : ""}`,
      ],
    ],
  )}</section>
<section id="events"><h2>Events per day</h2>${dayChart("Events per day", sumByDay(d.eventsPerDay))}${eventsTable}</section>
<section id="installs"><h2>Installs per day</h2>${dayChart("Active installs per day", d.installs.active)}${table(
    ["Day", "Active", "New"],
    installDays.map((day) => [esc(day), String(activeByDay.get(day) ?? 0), String(freshByDay.get(day) ?? 0)]),
  )}</section>
<section id="sessions"><h2>Sessions</h2>${table(
    ["Started", "Ended", "Median length"],
    [[String(d.sessions.count), String(d.sessions.ended), num(d.sessions.medianMinutes, " min")]],
  )}</section>
<section id="endings"><h2>How games end</h2>${table(
    ["Cause", "Games", "", "Average turn", "Latest turn"],
    d.endings.causes.map((c) => [esc(c.cause), String(c.n), bar(c.n / games), num(c.avg_turn), num(c.max_turn)]),
  )}<h2 style="margin-top:12px">Elections</h2>${table(
    ["Result", "Count", ""],
    d.endings.elections.map((e) => [esc(e.result), String(e.n), bar(e.n / elections)]),
  )}</section>
<section id="picks"><h2>Option pick rates</h2><p class="muted">From replay files. Flagged: one option takes every pick (${MIN_PICKS_TO_FLAG}+ picks), or a lower-numbered option nobody picked.</p>${table(
    ["Dilemma", "Picks", "Options (option: share)", "Flag"],
    d.picks.map((p) => [
      esc(p.dilemma),
      String(p.total),
      p.options.map((o) => `<span class="nw">${o.option}: ${bar(o.share)} ${pct(o.share)}</span>`).join("<br>"),
      [
        p.always !== null ? `<span class="flag">always ${p.always}</span>` : "",
        p.never.length ? `<span class="flag">never ${p.never.join(", ")}</span>` : "",
      ]
        .filter(Boolean)
        .join("<br>"),
    ]),
  )}</section>
<section id="timings"><h2>Seconds per dilemma</h2><p class="muted">Most agonised over first.</p>${table(
    ["Dilemma", "Decisions", "Median s", "90th percentile s"],
    d.timings.slice(0, 40).map((t) => [esc(t.dilemma), String(t.n), num(t.median), num(t.p90)]),
  )}</section>
<section id="abandoned"><h2>Abandoned games</h2><p>${d.abandoned.count} games have a snapshot but no ending; median ${num(
    d.abandoned.medianChoices,
  )} choices made.</p>${table(
    ["Last dilemma chosen", "Games"],
    d.abandoned.lastDilemma.map((a) => [esc(a.dilemma), String(a.n)]),
  )}</section>
<section id="settings"><h2>Settings and accessibility</h2>${table(
    ["Setting", "Values (sessions)"],
    [...settingsByKey].map(([k, vs]) => [esc(k), vs.map((v) => `${esc(v.value)}: ${v.n}`).join(", ")]),
  )}</section>
<section id="crashes"><h2>Crashes per version</h2>${table(
    ["Version", "Crash events", "Crash logs"],
    d.crashes.map((c) => [esc(c.version), String(c.events), String(c.logs)]),
    "No crashes in this period.",
  )}</section>
<section id="report"><h2>Report headlines</h2>${reportHeadlines(d.report)}</section>
</main></body></html>`;
}
