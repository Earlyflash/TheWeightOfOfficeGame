// The dashboard's panels (#262): one function per panel, each a read-only
// query (src/readonly.ts) over the ingest Worker's tables. Every uploaded
// value is untrusted, so JSON is read with json_valid guards and the page
// escapes everything it prints.
//
// Filters: `since` is the first received/uploaded day included, `version`
// an exact game_version or "" for all.

import type { ReadOnlyDb } from "./readonly";

export interface Filter {
  since: string;
  version: string;
  today: string;
}

/** Free plan limits (docs/TELEMETRY.md). */
export const D1_FREE_BYTES = 500 * 1000 * 1000;
export const D1_FREE_ROWS_WRITTEN = 100_000;
/** An event or file row is written with its indexes; D1 counts each. */
export const ROWS_PER_ITEM = 3;
export const WARN_AT = 0.8;

export const SETTINGS_KEYS = [
  "palette",
  "ui_scale",
  "dyslexic_font",
  "reduced_motion",
  "hidden_stats",
  "gamepad",
  "timers",
  "briefed",
  "screen",
  "os",
] as const;

// Shared WHERE fragments: ?1 = since, ?2 = version.
const EV = "e.received_day >= ?1 AND (?2 = '' OR e.game_version = ?2)";
const FI = "f.uploaded_day >= ?1 AND (?2 = '' OR f.game_version = ?2)";
const safeJson = (col: string, empty: string) => `CASE WHEN json_valid(${col}) THEN ${col} ELSE '${empty}' END`;

export function median(xs: number[]): number | null {
  return quantile(xs, 0.5);
}

/** Nearest-rank quantile (q in 0..1). */
export function quantile(xs: number[], q: number): number | null {
  if (xs.length === 0) return null;
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.max(0, Math.ceil(q * s.length) - 1))];
}

export async function versions(db: ReadOnlyDb): Promise<string[]> {
  const rows = await db.all<{ v: string }>(
    "SELECT DISTINCT game_version AS v FROM events ORDER BY v DESC LIMIT 50",
  );
  return rows.map((r) => r.v);
}

export interface DayCount {
  day: string;
  n: number;
}

export async function eventsPerDay(db: ReadOnlyDb, f: Filter) {
  return db.all<{ day: string; type: string; n: number }>(
    `SELECT e.received_day AS day, e.type AS type, count(*) AS n FROM events e
     WHERE ${EV} GROUP BY day, type ORDER BY day, type`,
    f.since,
    f.version,
  );
}

export async function installsPerDay(db: ReadOnlyDb, f: Filter) {
  const active = await db.all<DayCount>(
    `SELECT e.received_day AS day, count(DISTINCT e.install_id) AS n FROM events e
     WHERE ${EV} GROUP BY day ORDER BY day`,
    f.since,
    f.version,
  );
  // New installs: first upload in the period (the version filter matches
  // installs that sent anything from that version).
  const fresh = await db.all<DayCount>(
    `SELECT i.first_day AS day, count(*) AS n FROM installs i
     WHERE i.first_day >= ?1 AND (?2 = '' OR EXISTS (
       SELECT 1 FROM events e WHERE e.install_id = i.install_id AND e.game_version = ?2))
     GROUP BY day ORDER BY day`,
    f.since,
    f.version,
  );
  return { active, fresh };
}

export async function sessions(db: ReadOnlyDb, f: Filter) {
  const started = await db.first<{ n: number }>(
    `SELECT count(*) AS n FROM events e WHERE e.type = 'session_start' AND ${EV}`,
    f.since,
    f.version,
  );
  const ends = await db.all<{ m: unknown }>(
    `SELECT json_extract(${safeJson("e.payload", "{}")}, '$.minutes') AS m FROM events e
     WHERE e.type = 'session_end' AND ${EV}`,
    f.since,
    f.version,
  );
  const minutes = ends.map((r) => r.m).filter((m): m is number => typeof m === "number" && Number.isFinite(m));
  return { count: started?.n ?? 0, ended: minutes.length, medianMinutes: median(minutes) };
}

export async function endings(db: ReadOnlyDb, f: Filter) {
  const causes = await db.all<{ cause: string; n: number; avg_turn: number | null; max_turn: number | null }>(
    `SELECT coalesce(json_extract(${safeJson("e.payload", "{}")}, '$.cause'), '?') AS cause, count(*) AS n,
            round(avg(json_extract(${safeJson("e.payload", "{}")}, '$.turn')), 1) AS avg_turn,
            max(json_extract(${safeJson("e.payload", "{}")}, '$.turn')) AS max_turn
     FROM events e WHERE e.type = 'game_over' AND ${EV}
     GROUP BY cause ORDER BY n DESC, cause LIMIT 30`,
    f.since,
    f.version,
  );
  const elections = await db.all<{ result: string; n: number }>(
    `SELECT coalesce(json_extract(${safeJson("e.payload", "{}")}, '$.result'), '?') AS result, count(*) AS n
     FROM events e WHERE e.type = 'election' AND ${EV}
     GROUP BY result ORDER BY n DESC, result LIMIT 10`,
    f.since,
    f.version,
  );
  return { causes, elections };
}

export interface PickRow {
  dilemma: string;
  option: number;
  n: number;
}

export interface DilemmaPicks {
  dilemma: string;
  total: number;
  options: { option: number; n: number; share: number }[];
  /** One option took every pick (with at least MIN_PICKS_TO_FLAG picks). */
  always: number | null;
  /** Option numbers below the highest seen that nobody picked. */
  never: number[];
}

export const MIN_PICKS_TO_FLAG = 5;

/** Option pick rates from replay files' `choose` actions (no sim needed). */
export async function picks(db: ReadOnlyDb, f: Filter): Promise<DilemmaPicks[]> {
  const rows = await db.all<PickRow>(
    `SELECT json_extract(a.value, '$.dilemma') AS dilemma, json_extract(a.value, '$.option') AS option, count(*) AS n
     FROM files f, json_each(${safeJson("f.body", "{}")}, '$.actions') a
     WHERE f.kind = 'replay' AND ${FI}
       AND json_extract(a.value, '$.action') = 'choose'
       AND typeof(json_extract(a.value, '$.dilemma')) = 'text'
       AND typeof(json_extract(a.value, '$.option')) = 'integer'
     GROUP BY dilemma, option ORDER BY dilemma, option`,
    f.since,
    f.version,
  );
  const by = new Map<string, PickRow[]>();
  for (const r of rows) {
    if (r.option < 0 || r.option > 9) continue;
    by.set(r.dilemma, [...(by.get(r.dilemma) ?? []), r]);
  }
  const out: DilemmaPicks[] = [];
  for (const [dilemma, opts] of by) {
    const total = opts.reduce((s, o) => s + o.n, 0);
    const seen = new Set(opts.map((o) => o.option));
    const top = Math.max(...seen);
    const never: number[] = [];
    for (let i = 0; i < top; i++) if (!seen.has(i)) never.push(i);
    out.push({
      dilemma,
      total,
      options: opts.map((o) => ({ option: o.option, n: o.n, share: o.n / total })),
      always: opts.length === 1 && total >= MIN_PICKS_TO_FLAG ? opts[0].option : null,
      never,
    });
  }
  return out.sort((a, b) => b.total - a.total || a.dilemma.localeCompare(b.dilemma));
}

export interface DilemmaTime {
  dilemma: string;
  n: number;
  median: number;
  p90: number;
}

/**
 * Seconds per dilemma: the timing file holds one number per replay action,
 * so action i's dilemma gets timing i. Sorted with the most agonised first.
 */
export async function timings(db: ReadOnlyDb, f: Filter): Promise<DilemmaTime[]> {
  const rows = await db.all<{ dilemma: string; s: number }>(
    `SELECT json_extract(a.value, '$.dilemma') AS dilemma, t.value AS s
     FROM files f
     JOIN files tf ON tf.install_id = f.install_id AND tf.id = f.id AND tf.kind = 'timing',
     json_each(${safeJson("f.body", "{}")}, '$.actions') a,
     json_each(${safeJson("tf.body", "[]")}) t
     WHERE f.kind = 'replay' AND ${FI}
       AND t.key = a.key
       AND json_extract(a.value, '$.action') = 'choose'
       AND typeof(json_extract(a.value, '$.dilemma')) = 'text'
       AND t.type IN ('integer', 'real')`,
    f.since,
    f.version,
  );
  const by = new Map<string, number[]>();
  for (const r of rows) {
    if (!(r.s >= 0 && r.s <= 900)) continue;
    by.set(r.dilemma, [...(by.get(r.dilemma) ?? []), r.s]);
  }
  return [...by]
    .map(([dilemma, xs]) => ({ dilemma, n: xs.length, median: median(xs)!, p90: quantile(xs, 0.9)! }))
    .sort((a, b) => b.median - a.median || a.dilemma.localeCompare(b.dilemma));
}

/** Games with a replay snapshot but no game_over: where players give up. */
export async function abandoned(db: ReadOnlyDb, f: Filter) {
  const games = await db.all<{ choices: number | null; last: string | null }>(
    `SELECT (SELECT count(*) FROM json_each(${safeJson("f.body", "{}")}, '$.actions') a
             WHERE json_extract(a.value, '$.action') = 'choose') AS choices,
            (SELECT json_extract(a.value, '$.dilemma') FROM json_each(${safeJson("f.body", "{}")}, '$.actions') a
             WHERE json_extract(a.value, '$.action') = 'choose' ORDER BY a.key DESC LIMIT 1) AS last
     FROM files f
     WHERE f.kind = 'replay' AND ${FI}
       AND NOT EXISTS (SELECT 1 FROM events e WHERE e.type = 'game_over'
                       AND e.install_id = f.install_id AND e.game_id = f.id)`,
    f.since,
    f.version,
  );
  const lastDilemma = new Map<string, number>();
  for (const g of games) {
    const k = typeof g.last === "string" ? g.last : "(before the first choice)";
    lastDilemma.set(k, (lastDilemma.get(k) ?? 0) + 1);
  }
  return {
    count: games.length,
    medianChoices: median(games.map((g) => g.choices ?? 0)),
    lastDilemma: [...lastDilemma]
      .map(([dilemma, n]) => ({ dilemma, n }))
      .sort((a, b) => b.n - a.n || a.dilemma.localeCompare(b.dilemma))
      .slice(0, 15),
  };
}

/** Settings and accessibility use, from session_start data. */
export async function settings(db: ReadOnlyDb, f: Filter) {
  const keys = SETTINGS_KEYS.map((k) => `'${k}'`).join(", ");
  return db.all<{ key: string; value: string; n: number }>(
    `SELECT j.key AS key, CASE j.type WHEN 'true' THEN 'true' WHEN 'false' THEN 'false' ELSE CAST(j.value AS TEXT) END AS value, count(*) AS n
     FROM events e, json_each(${safeJson("e.payload", "{}")}) j
     WHERE e.type = 'session_start' AND ${EV} AND j.key IN (${keys})
     GROUP BY key, value ORDER BY key, n DESC, value`,
    f.since,
    f.version,
  );
}

export async function crashes(db: ReadOnlyDb, f: Filter) {
  return db.all<{ version: string; events: number; logs: number }>(
    `SELECT version, sum(ev) AS events, sum(lg) AS logs FROM (
       SELECT e.game_version AS version, 1 AS ev, 0 AS lg FROM events e WHERE e.type = 'crash' AND ${EV}
       UNION ALL
       SELECT f.game_version, 0, 1 FROM files f WHERE f.kind = 'crash_log' AND ${FI})
     GROUP BY version ORDER BY version DESC`,
    f.since,
    f.version,
  );
}

/** Storage against the free plan. Call last: the size comes from query metadata. */
export async function usage(db: ReadOnlyDb, today: string) {
  const r = await db.first<{ events: number; files: number }>(
    "SELECT coalesce(sum(events), 0) AS events, coalesce(sum(files), 0) AS files FROM daily_usage WHERE day = ?1",
    today,
  );
  const items = (r?.events ?? 0) + (r?.files ?? 0);
  const rowsToday = items * ROWS_PER_ITEM;
  const bytes = db.sizeBytes;
  return {
    bytes,
    bytesShare: bytes === null ? null : bytes / D1_FREE_BYTES,
    itemsToday: items,
    rowsToday,
    rowsShare: rowsToday / D1_FREE_ROWS_WRITTEN,
  };
}

export async function latestReport(db: ReadOnlyDb) {
  return db.first<{ created_day: string; json: string }>(
    "SELECT created_day, json FROM reports ORDER BY id DESC LIMIT 1",
  );
}
