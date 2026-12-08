import { env } from "cloudflare:test";
import { exports } from "cloudflare:workers";
import { describe, expect, it } from "vitest";
import { sweep } from "../src/index";
import { LIMITS } from "../src/schema";
import { sign } from "../src/sign";
import vectors from "./vectors.json";

const KEY_ID = "k1";
const KEY = "test-key-one-0123456789";
const BASE = "https://telemetry.example";

const INSTALL = "0b6e4f1c-6a8e-4c1e-9d43-5b2f3a1c7e90";
const SECRET = "a".repeat(64);
const GAME = "6f1d2c3b-4a59-4e8f-9b7a-112233445566";

const today = () => new Date().toISOString().slice(0, 10);
const now = () => String(Math.floor(Date.now() / 1000));

interface Opts {
  keyId?: string;
  key?: string;
  timestamp?: string;
  headers?: Record<string, string>;
  signature?: string;
  unsigned?: boolean;
}

async function call(method: string, path: string, body: string | object = "", opts: Opts = {}) {
  const text = typeof body === "string" ? body : JSON.stringify(body);
  const bytes = new TextEncoder().encode(text);
  const timestamp = opts.timestamp ?? now();
  const headers: Record<string, string> = { ...opts.headers };
  if (!opts.unsigned) {
    headers["x-key-id"] = opts.keyId ?? KEY_ID;
    headers["x-timestamp"] = timestamp;
    headers["x-signature"] = opts.signature ?? (await sign(opts.key ?? KEY, timestamp, method, path, bytes));
  }
  return exports.default.fetch(
    new Request(BASE + path, { method, headers, body: method === "GET" || method === "HEAD" ? undefined : bytes }),
  );
}

const replay = JSON.stringify({ format: 1, content_version: "abc123", seed: 7, actions: [{ action: "choose", dilemma: "drought", option: 1 }] });

function batch(over: Record<string, unknown> = {}) {
  return {
    schema_version: 1,
    install_id: INSTALL,
    install_secret: SECRET,
    game_version: "v0.0.4 (26a8736)",
    events: [
      { seq: 1, type: "session_start", date: today(), data: { os: "linux", ui_scale: 1.25, hidden_stats: false } },
      { seq: 2, type: "game_over", date: today(), game_id: GAME, data: { cause: "treasury", turn: 17, elections_won: 1 } },
    ],
    files: [
      { kind: "replay", id: GAME, body: replay },
      { kind: "timing", id: GAME, body: "[12.5, 40, 3]" },
    ],
    ...over,
  };
}

/** A stored file's body, or null. */
const file = async (install: string, kind: string, id: string) =>
  (
    await env.DB.prepare("SELECT body FROM files WHERE install_id = ? AND kind = ? AND id = ?")
      .bind(install, kind, id)
      .first<{ body: string }>()
  )?.body ?? null;

const count = async (table: string) =>
  (await env.DB.prepare(`SELECT COUNT(*) AS n FROM ${table}`).first<{ n: number }>())!.n;

describe("signing", () => {
  it("matches the shared vectors", async () => {
    for (const c of vectors.cases) {
      expect(await sign(c.key, c.timestamp, c.method, c.path, new TextEncoder().encode(c.body))).toBe(c.signature);
    }
  });

  it("answers a signed health check", async () => {
    const res = await call("GET", "/v1/health");
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ ok: true, schema_version: 1 });
  });

  it("accepts a second live key", async () => {
    const res = await call("GET", "/v1/health", "", { keyId: "k2", key: "test-key-two-0123456789" });
    expect(res.status).toBe(200);
  });

  const refused: [string, () => Promise<Response>][] = [
    ["unsigned", () => call("POST", "/v1/upload", batch(), { unsigned: true })],
    ["wrong signature", () => call("POST", "/v1/upload", batch(), { signature: "0".repeat(64) })],
    ["unknown key id", () => call("POST", "/v1/upload", batch(), { keyId: "retired" })],
    ["signed with another key", () => call("POST", "/v1/upload", batch(), { key: "not-the-key-0123456789" })],
    ["stale timestamp", () => call("POST", "/v1/upload", batch(), { timestamp: String(Math.floor(Date.now() / 1000) - 301) })],
    ["future timestamp", () => call("POST", "/v1/upload", batch(), { timestamp: String(Math.floor(Date.now() / 1000) + 301) })],
    ["unknown path", () => call("POST", "/v1/download", batch())],
    ["wrong method", () => call("GET", "/v1/upload")],
    ["unsigned health", () => call("GET", "/v1/health", "", { unsigned: true })],
    ["oversized body", () => call("POST", "/v1/upload", "x".repeat(LIMITS.requestBytes + 1))],
  ];
  for (const [name, request] of refused) {
    it(`gives a bare 404 when ${name}`, async () => {
      const res = await request();
      expect(res.status).toBe(404);
      expect(await res.text()).toBe("");
    });
  }

  it("signs the body: tampering after signing is refused", async () => {
    const ts = now();
    const good = JSON.stringify(batch());
    const sig = await sign(KEY, ts, "POST", "/v1/upload", new TextEncoder().encode(good));
    const res = await exports.default.fetch(
      new Request(`${BASE}/v1/upload`, {
        method: "POST",
        headers: { "x-key-id": KEY_ID, "x-timestamp": ts, "x-signature": sig },
        body: good.replace("treasury", "military"),
      }),
    );
    expect(res.status).toBe(404);
    expect(await count("events")).toBe(0);
  });
});

describe("upload", () => {
  it("stores events and files", async () => {
    const res = await call("POST", "/v1/upload", batch());
    expect(res.status).toBe(202);
    expect(await res.json()).toEqual({ events: 2, duplicate_events: 0, files: 2 });

    const rows = await env.DB.prepare("SELECT seq, type, game_id, payload, game_version FROM events ORDER BY seq").all();
    expect(rows.results).toEqual([
      { seq: 1, type: "session_start", game_id: null, payload: '{"os":"linux","ui_scale":1.25,"hidden_stats":false}', game_version: "v0.0.4 (26a8736)" },
      { seq: 2, type: "game_over", game_id: GAME, payload: '{"cause":"treasury","turn":17,"elections_won":1}', game_version: "v0.0.4 (26a8736)" },
    ]);
    const stored = await env.DB.prepare("SELECT kind, content_type, game_version, bytes, body FROM files ORDER BY kind").all();
    expect(stored.results).toEqual([
      { kind: "replay", content_type: "application/json", game_version: "v0.0.4 (26a8736)", bytes: replay.length, body: replay },
      { kind: "timing", content_type: "application/json", game_version: "v0.0.4 (26a8736)", bytes: 13, body: "[12.5, 40, 3]" },
    ]);
    const installs = await env.DB.prepare("SELECT install_id, secret_hash FROM installs").all();
    expect(installs.results).toHaveLength(1);
    expect(installs.results[0].secret_hash).not.toBe(SECRET);
  });

  it("ignores repeated events, so retries are harmless", async () => {
    await call("POST", "/v1/upload", batch());
    const res = await call("POST", "/v1/upload", batch());
    expect(res.status).toBe(202);
    expect(await res.json()).toEqual({ events: 0, duplicate_events: 2, files: 2 });
    expect(await count("events")).toBe(2);
    expect(await count("files")).toBe(2);
  });

  it("replaces an earlier snapshot of the same game's replay", async () => {
    await call("POST", "/v1/upload", batch());
    const later = JSON.stringify({ format: 1, content_version: "abc123", seed: 7, actions: [] });
    await call("POST", "/v1/upload", batch({ events: [], files: [{ kind: "replay", id: GAME, body: later }] }));
    expect(await file(INSTALL, "replay", GAME)).toBe(later);
    expect(await count("files")).toBe(2);
  });

  const invalid: [string, object, RegExp][] = [
    ["wrong schema version", batch({ schema_version: 2 }), /schema_version/],
    ["bad install id", batch({ install_id: "not-a-uuid" }), /install_id/],
    ["bad secret", batch({ install_secret: "short" }), /install_secret/],
    ["empty batch", batch({ events: [], files: [] }), /empty/],
    ["unknown event type", batch({ events: [{ seq: 1, type: "keylogger", date: today(), data: {} }] }), /type/],
    ["game event without game", batch({ events: [{ seq: 1, type: "game_over", date: today(), data: {} }] }), /needs a game_id/],
    ["session event with game", batch({ events: [{ seq: 1, type: "session_end", date: today(), game_id: GAME, data: {} }] }), /takes no game_id/],
    ["old date", batch({ events: [{ seq: 1, type: "session_end", date: "2020-01-01", data: {} }] }), /date/],
    ["nested data", batch({ events: [{ seq: 1, type: "session_end", date: today(), data: { a: { b: 1 } } }] }), /data\.a/],
    ["long string", batch({ events: [{ seq: 1, type: "session_end", date: today(), data: { a: "x".repeat(201) } }] }), /longer/],
    ["repeated seq", batch({ events: [1, 1].map((seq) => ({ seq, type: "session_end", date: today(), data: {} })) }), /repeats/],
    ["unknown file kind", batch({ files: [{ kind: "screenshot", id: GAME, body: "x" }] }), /kind/],
    ["replay that isn't one", batch({ files: [{ kind: "replay", id: GAME, body: "{}" }] }), /not a replay/],
    ["timing out of range", batch({ files: [{ kind: "timing", id: GAME, body: "[5, 99999]" }] }), /seconds/],
    ["oversized file", batch({ files: [{ kind: "crash_log", id: GAME, body: "x".repeat(LIMITS.fileBytes + 1) }] }), /larger/],
    ["too many events", batch({ events: Array.from({ length: 201 }, (_, seq) => ({ seq, type: "session_end", date: today(), data: {} })) }), /more than 200/],
  ];
  for (const [name, body, reason] of invalid) {
    it(`refuses ${name} with a reason and stores nothing`, async () => {
      const res = await call("POST", "/v1/upload", body);
      expect(res.status).toBe(400);
      expect(((await res.json()) as { error: string }).error).toMatch(reason);
      expect(await count("events")).toBe(0);
      expect(await count("files")).toBe(0);
    });
  }

  it("refuses an install ID used with a different secret", async () => {
    await call("POST", "/v1/upload", batch());
    const res = await call("POST", "/v1/upload", batch({ install_secret: "b".repeat(64), events: [{ seq: 9, type: "session_end", date: today(), data: {} }] }));
    expect(res.status).toBe(403);
    expect(await count("events")).toBe(2);
  });

  it("enforces the per-install daily cap", async () => {
    await env.DB.prepare("INSERT INTO daily_usage (install_id, day, events, files) VALUES (?, ?, ?, 0)")
      .bind(INSTALL, today(), LIMITS.eventsPerDay - 1)
      .run();
    const res = await call("POST", "/v1/upload", batch());
    expect(res.status).toBe(429);
    expect(await count("events")).toBe(0);
  });
});

describe("delete", () => {
  const path = `/v1/install/${INSTALL}`;

  it("needs the install secret", async () => {
    await call("POST", "/v1/upload", batch());
    expect((await call("DELETE", path)).status).toBe(400);
    expect((await call("DELETE", path, "", { headers: { "x-install-secret": "b".repeat(64) } })).status).toBe(204);
    expect(await count("events")).toBe(2);
    expect(await file(INSTALL, "replay", GAME)).not.toBeNull();
  });

  it("removes every row and file for that install only", async () => {
    await call("POST", "/v1/upload", batch());
    const other = "11111111-2222-4333-8444-555555555555";
    await call("POST", "/v1/upload", batch({ install_id: other, install_secret: "c".repeat(64) }));

    const res = await call("DELETE", path, "", { headers: { "x-install-secret": SECRET } });
    expect(res.status).toBe(204);
    for (const t of ["events", "files", "daily_usage", "installs"]) {
      const n = await env.DB.prepare(`SELECT COUNT(*) AS n FROM ${t} WHERE install_id = ?`).bind(INSTALL).first<{ n: number }>();
      expect(n!.n, t).toBe(0);
    }
    expect(await file(other, "replay", GAME)).not.toBeNull();
  });

  it("needs a signature like everything else", async () => {
    const res = await call("DELETE", path, "", { unsigned: true, headers: { "x-install-secret": SECRET } });
    expect(res.status).toBe(404);
  });
});

describe("retention", () => {
  it("drops rows and files older than 18 months and keeps the rest", async () => {
    await call("POST", "/v1/upload", batch());
    const oldGame = "99999999-8888-4777-8666-555555555555";
    await call("POST", "/v1/upload", batch({ events: [], files: [{ kind: "replay", id: oldGame, body: replay }] }));
    await env.DB.batch([
      env.DB.prepare("UPDATE events SET received_day = '2020-01-01' WHERE seq = 1"),
      env.DB.prepare("UPDATE files SET uploaded_day = '2020-01-01' WHERE id = ?").bind(oldGame),
      env.DB.prepare("INSERT INTO daily_usage (install_id, day) VALUES (?, '2020-01-01')").bind(INSTALL),
    ]);

    await sweep(env, new Date());

    const seqs = await env.DB.prepare("SELECT seq FROM events").all<{ seq: number }>();
    expect(seqs.results.map((r) => r.seq)).toEqual([2]);
    expect(await file(INSTALL, "replay", oldGame)).toBeNull();
    expect(await file(INSTALL, "replay", GAME)).not.toBeNull();
    expect(await count("files")).toBe(2);
    expect(await count("daily_usage")).toBe(1);
  });
});
