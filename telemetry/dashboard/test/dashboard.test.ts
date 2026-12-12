import { env } from "cloudflare:test";
import { afterEach, describe, expect, it, vi } from "vitest";
import { sign } from "../../worker/src/sign";
import { makeSession, SESSION_COOKIE, SESSION_SECONDS, STATE_COOKIE } from "../src/auth";
import worker, { filterFor } from "../src/index";
import * as Q from "../src/queries";
import { assertReadOnly, ReadOnlyDb, ReadOnlyError } from "../src/readonly";

const BASE = "https://dash.example";
const ALLOWED = "17590628";
const nowS = () => Math.floor(Date.now() / 1000);
const today = () => new Date().toISOString().slice(0, 10);

const I1 = "11111111-1111-4111-8111-111111111111";
const I2 = "22222222-2222-4222-8222-222222222222";
const GA = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const GB = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
const GC = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const V = "v0.0.6 (abc1234)";

const choose = (dilemma: string, option: number) => ({ action: "choose", dilemma, option });
const replay = (actions: object[]) => JSON.stringify({ format: 1, content_version: "c1", seed: 3, actions });

/**
 * Three games, hand-computed:
 *   A (ended):     drought 1, a poll, strike 0      timings 10, 2, 30
 *   B (ended):     drought 1, strike 2              timings 20, 50
 *   C (abandoned): drought 0                        timings 40
 * Picks: drought 0 ×1, 1 ×2; strike 0 ×1, 2 ×1 (so 1 never).
 * Seconds: drought [10, 20, 40] median 20, p90 40; strike [30, 50] median 30, p90 50.
 */
async function seed() {
  const d = today();
  const ev = (install: string, seq: number, type: string, game: string | null, data: object, version = V) =>
    env.DB.prepare(
      "INSERT INTO events (install_id, seq, received_day, event_day, game_version, type, game_id, payload) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    ).bind(install, seq, d, d, version, type, game, JSON.stringify(data));
  const file = (install: string, kind: string, id: string, body: string) =>
    env.DB.prepare(
      "INSERT INTO files (install_id, kind, id, content_type, game_version, uploaded_day, bytes, body) VALUES (?, ?, ?, 'application/json', ?, ?, ?, ?)",
    ).bind(install, kind, id, V, d, body.length, body);
  await env.DB.batch([
    env.DB.prepare("INSERT INTO installs VALUES (?, 'h', ?)").bind(I1, d),
    env.DB.prepare("INSERT INTO installs VALUES (?, 'h', '2026-01-01')").bind(I2),
    ev(I1, 1, "session_start", null, { palette: "standard", dyslexic_font: true, gamepad: false }),
    ev(I1, 2, "session_end", null, { minutes: 30, decisions: 3 }),
    ev(I1, 3, "game_over", GA, { cause: "treasury", turn: 17, elections_won: 1 }),
    ev(I1, 4, "election", GA, { turn: 8, result: "won", seats: 80 }),
    ev(I2, 1, "session_start", null, { palette: "high_contrast", dyslexic_font: false, gamepad: false }),
    ev(I2, 2, "session_end", null, { minutes: 10, decisions: 3 }),
    ev(I2, 3, "game_over", GB, { cause: "election", turn: 9, elections_won: 0 }),
    ev(I2, 4, "election", GB, { turn: 8, result: "lost", seats: 40 }),
    ev(I2, 5, "crash", null, { kind: "panic" }, "v0.0.5 (0000000)"),
    file(I1, "replay", GA, replay([choose("drought", 1), { action: "poll", tier: "national" }, choose("strike", 0)])),
    file(I1, "timing", GA, "[10, 2, 30]"),
    file(I2, "replay", GB, replay([choose("drought", 1), choose("strike", 2)])),
    file(I2, "timing", GB, "[20, 50]"),
    file(I2, "replay", GC, replay([choose("drought", 0)])),
    file(I2, "timing", GC, "[40]"),
    env.DB.prepare("INSERT INTO daily_usage VALUES (?, ?, 4, 2)").bind(I1, d),
  ]);
}

async function session(uid = ALLOWED, exp = nowS() + SESSION_SECONDS) {
  return `${SESSION_COOKIE}=${await makeSession(env, uid, exp)}`;
}

function get(path: string, cookie?: string) {
  return worker.fetch(new Request(BASE + path, { headers: cookie ? { cookie } : {} }), env);
}

const filter = () => filterFor(new URL(BASE + "/?period=7d"), new Date()).filter;

afterEach(() => vi.restoreAllMocks());

describe("access", () => {
  it("gives a bare 404 for every path without a login", async () => {
    for (const path of ["/", "/?period=all", "/auth/logout", "/anything", "/v1/health"]) {
      const res = await get(path);
      expect(res.status, path).toBe(404);
      expect(await res.text()).toBe("");
    }
    const post = await worker.fetch(new Request(BASE + "/", { method: "POST", body: "x" }), env);
    expect(post.status).toBe(404);
  });

  it("refuses forged, expired and other accounts' sessions", async () => {
    const good = await makeSession(env, ALLOWED, nowS() + 3600);
    const forged = good!.slice(0, -4) + (good!.endsWith("0000") ? "1111" : "0000");
    const cases = [
      `${SESSION_COOKIE}=${forged}`,
      await session(ALLOWED, nowS() - 1),
      await session(ALLOWED, nowS() + SESSION_SECONDS * 10),
      await session("12345"),
      `${SESSION_COOKIE}=${ALLOWED}.${nowS() + 3600}.${"0".repeat(64)}`,
    ];
    for (const c of cases) expect((await get("/", c)).status, c).toBe(404);
  });

  it("serves the page, private and unindexed, with a valid session", async () => {
    const res = await get("/", await session());
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("no-store");
    expect(res.headers.get("x-robots-tag")).toContain("noindex");
    expect(res.headers.get("content-security-policy")).toContain("default-src 'none'");
    const html = await res.text();
    expect(html).toContain('<meta name="robots" content="noindex,nofollow">');
    expect(html).not.toContain("<script");
  });

  it("starts GitHub sign-in with a state cookie", async () => {
    const res = await get("/auth/login");
    expect(res.status).toBe(302);
    const to = new URL(res.headers.get("location")!);
    expect(to.origin + to.pathname).toBe("https://github.com/login/oauth/authorize");
    expect(to.searchParams.get("client_id")).toBe("test-client-id");
    expect(to.searchParams.get("redirect_uri")).toBe(BASE + "/auth/callback");
    const state = to.searchParams.get("state")!;
    expect(res.headers.get("set-cookie")).toContain(`${STATE_COOKIE}=${state}`);
  });

  function githubAs(id: number) {
    return vi.spyOn(globalThis, "fetch").mockImplementation(async (input) => {
      const url = String(input instanceof Request ? input.url : input);
      if (url.startsWith("https://github.com/login/oauth/access_token")) return Response.json({ access_token: "gho_test" });
      if (url === "https://api.github.com/user") return Response.json({ id, login: "someone" });
      return new Response(null, { status: 500 });
    });
  }

  const state = "ab".repeat(32);
  const callback = (s = state, cookieState = state) =>
    worker.fetch(
      new Request(`${BASE}/auth/callback?code=c0de&state=${s}`, { headers: { cookie: `${STATE_COOKIE}=${cookieState}` } }),
      env,
    );

  it("admits the allowed GitHub account with a strict 12-hour session", async () => {
    githubAs(Number(ALLOWED));
    const res = await callback();
    expect(res.status).toBe(200);
    const cookie = res.headers.getSetCookie().find((c) => c.startsWith(SESSION_COOKIE))!;
    expect(cookie).toMatch(/HttpOnly; Secure; SameSite=Strict/);
    expect(cookie).toContain(`Max-Age=${SESSION_SECONDS}`);
    expect((await get("/", cookie.split(";")[0])).status).toBe(200);
  });

  it("turns away any other GitHub account", async () => {
    githubAs(999);
    const res = await callback();
    expect(res.status).toBe(404);
    expect(res.headers.get("set-cookie")).toBeNull();
  });

  it("refuses a callback whose state doesn't match, without asking GitHub", async () => {
    const spy = githubAs(Number(ALLOWED));
    expect((await callback(state, "cd".repeat(32))).status).toBe(404);
    expect(spy).not.toHaveBeenCalled();
  });
});

describe("read-only queries", () => {
  it("refuses anything but a single SELECT", () => {
    for (const sql of [
      "INSERT INTO reports (created_day, json) VALUES ('x', '{}')",
      "SELECT 1; DELETE FROM events",
      "WITH x AS (SELECT 1) DELETE FROM events",
      "select * from events where 1 -- \n; drop table events",
      "UPDATE events SET type = 'x'",
      "PRAGMA query_only = 0",
    ]) {
      expect(() => assertReadOnly(sql), sql).toThrow(ReadOnlyError);
    }
    expect(() => assertReadOnly("SELECT count(*) FROM events")).not.toThrow();
  });

  it("can't write through the dashboard's database wrapper", async () => {
    const db = new ReadOnlyDb(env.DB);
    await expect(db.all("INSERT INTO reports (created_day, json) VALUES ('2026-01-01', '{}')")).rejects.toThrow(
      ReadOnlyError,
    );
    const n = await env.DB.prepare("SELECT count(*) AS n FROM reports").first<{ n: number }>();
    expect(n?.n).toBe(0);
  });
});

describe("panels on a three-game fixture", () => {
  it("computes pick rates and flags", async () => {
    await seed();
    const picks = await Q.picks(new ReadOnlyDb(env.DB), filter());
    expect(picks).toEqual([
      {
        dilemma: "drought",
        total: 3,
        options: [
          { option: 0, n: 1, share: 1 / 3 },
          { option: 1, n: 2, share: 2 / 3 },
        ],
        always: null,
        never: [],
      },
      {
        dilemma: "strike",
        total: 2,
        options: [
          { option: 0, n: 1, share: 0.5 },
          { option: 2, n: 1, share: 0.5 },
        ],
        always: null,
        never: [1],
      },
    ]);
  });

  it("computes seconds per dilemma, most agonised first", async () => {
    await seed();
    expect(await Q.timings(new ReadOnlyDb(env.DB), filter())).toEqual([
      { dilemma: "strike", n: 2, median: 30, p90: 50 },
      { dilemma: "drought", n: 3, median: 20, p90: 40 },
    ]);
  });

  it("finds abandoned games and where they stopped", async () => {
    await seed();
    expect(await Q.abandoned(new ReadOnlyDb(env.DB), filter())).toEqual({
      count: 1,
      medianChoices: 1,
      lastDilemma: [{ dilemma: "drought", n: 1 }],
    });
  });

  it("counts sessions, endings, elections, settings and crashes", async () => {
    await seed();
    const db = new ReadOnlyDb(env.DB);
    const f = filter();
    expect(await Q.sessions(db, f)).toEqual({ count: 2, ended: 2, medianMinutes: 10 });
    const e = await Q.endings(db, f);
    expect(e.causes).toEqual([
      { cause: "election", n: 1, avg_turn: 9, max_turn: 9 },
      { cause: "treasury", n: 1, avg_turn: 17, max_turn: 17 },
    ]);
    expect(e.elections).toEqual([
      { result: "lost", n: 1 },
      { result: "won", n: 1 },
    ]);
    const s = await Q.settings(db, f);
    expect(s).toContainEqual({ key: "dyslexic_font", value: "true", n: 1 });
    expect(s).toContainEqual({ key: "gamepad", value: "false", n: 2 });
    expect(s).toContainEqual({ key: "palette", value: "high_contrast", n: 1 });
    expect(await Q.crashes(db, f)).toEqual([{ version: "v0.0.5 (0000000)", events: 1, logs: 0 }]);
    const inst = await Q.installsPerDay(db, f);
    expect(inst.active).toEqual([{ day: today(), n: 2 }]);
    expect(inst.fresh).toEqual([{ day: today(), n: 1 }]);
    const u = await Q.usage(db, today());
    expect(u.itemsToday).toBe(6);
    expect(u.rowsToday).toBe(6 * Q.ROWS_PER_ITEM);
    expect(u.bytes).toBeGreaterThan(0);
  });

  it("filters by game version", async () => {
    await seed();
    const f = { ...filter(), version: "v0.0.5 (0000000)" };
    const db = new ReadOnlyDb(env.DB);
    expect(await Q.picks(db, f)).toEqual([]);
    expect((await Q.sessions(db, f)).count).toBe(0);
    expect(await Q.crashes(db, f)).toHaveLength(1);
  });

  it("survives broken uploads and escapes what it prints", async () => {
    await seed();
    const d = today();
    await env.DB.batch([
      env.DB.prepare("INSERT INTO files VALUES (?, 'replay', 'x', ?, ?, 9, 'application/json', 'not json')").bind(I1, V, d),
      env.DB.prepare(
        "INSERT INTO events (install_id, seq, received_day, event_day, game_version, type, game_id, payload) VALUES (?, 9, ?, ?, ?, 'game_over', 'g', ?)",
      ).bind(I1, d, d, "<b>v</b>", JSON.stringify({ cause: "<script>alert(1)</script>", turn: 1 })),
    ]);
    const res = await get("/", await session());
    expect(res.status).toBe(200);
    const html = await res.text();
    expect(html).not.toContain("<script>alert");
    expect(html).toContain("&#60;script&#62;alert(1)&#60;/script&#62;");
    expect(html).not.toContain("<b>v</b>");
    for (const id of ["usage", "events", "installs", "sessions", "endings", "picks", "timings", "abandoned", "settings", "crashes", "report"]) {
      expect(html).toContain(`<section id="${id}">`);
    }
    expect(html).toContain("drought");
  });
});

describe("report upload", () => {
  const post = async (body: string, key = "test-report-key-0123456789", keyId = "r1") => {
    const bytes = new TextEncoder().encode(body);
    const ts = String(nowS());
    return worker.fetch(
      new Request(BASE + "/v1/report", {
        method: "POST",
        body: bytes,
        headers: { "x-key-id": keyId, "x-timestamp": ts, "x-signature": await sign(key, ts, "POST", "/v1/report", bytes) },
      }),
      env,
    );
  };

  it("stores a signed report and shows its headlines", async () => {
    const res = await post(JSON.stringify({ headlines: { player_win_rate: 0.41, bot_win_rate: 0.35 } }));
    expect(res.status).toBe(201);
    const html = await (await get("/", await session())).text();
    expect(html).toContain("player_win_rate");
    expect(html).toContain("0.41");
  });

  it("gives a bare 404 to unsigned or wrongly keyed uploads", async () => {
    expect((await worker.fetch(new Request(BASE + "/v1/report", { method: "POST", body: "{}" }), env)).status).toBe(404);
    expect((await post("{}", "some-other-key-0123456789")).status).toBe(404);
    expect((await post("{}", "test-report-key-0123456789", "k1")).status).toBe(404);
    const n = await env.DB.prepare("SELECT count(*) AS n FROM reports").first<{ n: number }>();
    expect(n?.n).toBe(0);
  });

  it("refuses a body that isn't a JSON object", async () => {
    expect((await post("not json")).status).toBe(400);
    expect((await post("[1, 2]")).status).toBe(400);
  });
});

describe("file export", () => {
  const post = async (body: object | string, key = "test-report-key-0123456789") => {
    const bytes = new TextEncoder().encode(typeof body === "string" ? body : JSON.stringify(body));
    const ts = String(nowS());
    return worker.fetch(
      new Request(BASE + "/v1/files", {
        method: "POST",
        body: bytes,
        headers: { "x-key-id": "r1", "x-timestamp": ts, "x-signature": await sign(key, ts, "POST", "/v1/files", bytes) },
      }),
      env,
    );
  };
  type Row = { install_id: string; kind: string; id: string; game_version: string; uploaded_day: string; body: string };

  it("pages through replay and timing files with their bodies", async () => {
    await seed();
    const res = await post({ since: "2026-01-01" });
    expect(res.status).toBe(200);
    const { rows } = (await res.json()) as { rows: Row[] };
    expect(rows).toHaveLength(6);
    expect(rows[0]).toMatchObject({ install_id: I1, kind: "replay", id: GA, game_version: V });
    expect(JSON.parse(rows[0].body).actions).toHaveLength(3);
    const last = rows[2];
    const next = (await (await post({ since: "2026-01-01", after: [last.uploaded_day, last.install_id, last.kind, last.id] })).json()) as {
      rows: Row[];
    };
    expect(next.rows.map((r) => r.id)).toEqual(rows.slice(3).map((r) => r.id));
    const later = (await (await post({ since: "2999-01-01" })).json()) as { rows: Row[] };
    expect(later.rows).toEqual([]);
  });

  it("gives a bare 404 without the report key, and 400 to a bad request", async () => {
    await seed();
    expect((await worker.fetch(new Request(BASE + "/v1/files", { method: "POST", body: "{}" }), env)).status).toBe(404);
    expect((await post({ since: "2026-01-01" }, "some-other-key-0123456789")).status).toBe(404);
    expect((await post("not json")).status).toBe(400);
    expect((await post({ since: "yesterday" })).status).toBe(400);
    expect((await post({ since: "2026-01-01", after: [1, 2, 3, 4] })).status).toBe(400);
  });
});
