// The telemetry Worker (#253): a write-only endpoint for the game's opt-in
// telemetry. Events go to D1, files (replays, timings, crash logs) to R2.
//
//   POST   /v1/upload              a batch of events and files
//   DELETE /v1/install/{id}        delete everything from one install
//   GET    /v1/health              signed liveness check
//
// Every request must be signed (src/sign.ts). Anything unsigned, wrongly
// signed, stale, too large or for an unknown path gets a bare 404, so to a
// scanner there is nothing here. Nothing ever returns stored data.
// The client IP is used only as the rate limiter's key: never stored or logged.

import { LIMITS, SCHEMA_VERSION, FILE_KINDS, validate, isUuid, isSecret, type Batch } from "./schema";
import { parseKeys, sha256Hex, verify } from "./sign";

export interface Env {
  DB: D1Database;
  FILES: R2Bucket;
  LIMITER?: RateLimit;
  /** Worker secret: JSON `{"key id": "key"}`. */
  TELEMETRY_KEYS?: string;
}

const RETENTION_MONTHS = 18;
const USAGE_KEEP_DAYS = 7;

const notFound = () => new Response(null, { status: 404 });

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

export function day(d: Date): string {
  return d.toISOString().slice(0, 10);
}

export function r2Key(kind: string, installId: string, id: string): string {
  return `${kind}/${installId}/${id}.${FILE_KINDS[kind].ext}`;
}

type Route = { kind: "upload" } | { kind: "delete"; installId: string } | { kind: "health" };

function route(method: string, path: string): Route | null {
  if (method === "POST" && path === "/v1/upload") return { kind: "upload" };
  if (method === "GET" && path === "/v1/health") return { kind: "health" };
  const m = /^\/v1\/install\/([^/]+)$/.exec(path);
  if (method === "DELETE" && m && isUuid(m[1])) return { kind: "delete", installId: m[1] };
  return null;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const r = route(request.method, url.pathname);
    if (!r) return notFound();

    const declared = Number(request.headers.get("content-length") ?? "0");
    if (!(declared <= LIMITS.requestBytes)) return notFound();
    const body = await request.arrayBuffer();
    if (body.byteLength > LIMITS.requestBytes) return notFound();

    const now = new Date();
    const signed = await verify(
      parseKeys(env.TELEMETRY_KEYS),
      request.headers,
      request.method,
      url.pathname,
      body,
      Math.floor(now.getTime() / 1000),
    );
    if (!signed) return notFound();

    // From here on the caller holds a live key, so reasons are worth giving.
    if (env.LIMITER) {
      const { success } = await env.LIMITER.limit({ key: request.headers.get("cf-connecting-ip") ?? "unknown" });
      if (!success) return json(429, { error: "too many requests; slow down" });
    }

    switch (r.kind) {
      case "health":
        return json(200, { ok: true, schema_version: SCHEMA_VERSION });
      case "delete":
        return deleteInstall(env, r.installId, request.headers.get("x-install-secret"));
      case "upload": {
        let parsed: unknown;
        try {
          parsed = JSON.parse(new TextDecoder().decode(body));
        } catch {
          return json(400, { error: "body is not valid JSON" });
        }
        const v = validate(parsed, now);
        if ("error" in v) return json(400, { error: v.error });
        return upload(env, v.batch, now);
      }
    }
  },

  async scheduled(_controller: ScheduledController, env: Env): Promise<void> {
    await sweep(env, new Date());
  },
} satisfies ExportedHandler<Env>;

async function upload(env: Env, batch: Batch, now: Date): Promise<Response> {
  const today = day(now);
  const secretHash = await sha256Hex(batch.install_secret);

  // The first upload claims the install ID; later ones must hold its secret.
  await env.DB.prepare("INSERT OR IGNORE INTO installs (install_id, secret_hash, first_day) VALUES (?, ?, ?)")
    .bind(batch.install_id, secretHash, today)
    .run();
  const owner = await env.DB.prepare("SELECT secret_hash FROM installs WHERE install_id = ?")
    .bind(batch.install_id)
    .first<{ secret_hash: string }>();
  if (owner?.secret_hash !== secretHash) return json(403, { error: "install_secret does not match this install_id" });

  const usage = await env.DB.prepare("SELECT events, files FROM daily_usage WHERE install_id = ? AND day = ?")
    .bind(batch.install_id, today)
    .first<{ events: number; files: number }>();
  if ((usage?.events ?? 0) + batch.events.length > LIMITS.eventsPerDay)
    return json(429, { error: `daily limit of ${LIMITS.eventsPerDay} events reached` });
  if ((usage?.files ?? 0) + batch.files.length > LIMITS.filesPerDay)
    return json(429, { error: `daily limit of ${LIMITS.filesPerDay} files reached` });

  // Files first: if D1 then fails, a retry rewrites the same keys.
  for (const f of batch.files) {
    const kind = FILE_KINDS[f.kind];
    await env.FILES.put(r2Key(f.kind, batch.install_id, f.id), f.body, {
      httpMetadata: { contentType: kind.contentType },
      customMetadata: { game_version: batch.game_version },
    });
  }

  const insertEvent = env.DB.prepare(
    `INSERT OR IGNORE INTO events (install_id, seq, received_day, event_day, game_version, type, game_id, payload)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
  );
  const upsertFile = env.DB.prepare(
    `INSERT INTO files (install_id, kind, id, r2_key, game_version, uploaded_day, bytes) VALUES (?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT (install_id, kind, id) DO UPDATE SET
       r2_key = excluded.r2_key, game_version = excluded.game_version,
       uploaded_day = excluded.uploaded_day, bytes = excluded.bytes`,
  );
  const statements = [
    ...batch.events.map((e) =>
      insertEvent.bind(
        batch.install_id,
        e.seq,
        today,
        e.date,
        batch.game_version,
        e.type,
        e.game_id ?? null,
        JSON.stringify(e.data),
      ),
    ),
    ...batch.files.map((f) =>
      upsertFile.bind(
        batch.install_id,
        f.kind,
        f.id,
        r2Key(f.kind, batch.install_id, f.id),
        batch.game_version,
        today,
        new TextEncoder().encode(f.body).length,
      ),
    ),
    env.DB.prepare(
      `INSERT INTO daily_usage (install_id, day, events, files) VALUES (?, ?, ?, ?)
       ON CONFLICT (install_id, day) DO UPDATE SET
         events = events + excluded.events, files = files + excluded.files`,
    ).bind(batch.install_id, today, batch.events.length, batch.files.length),
  ];
  const results = await env.DB.batch(statements);
  const stored = results.slice(0, batch.events.length).reduce((n, r) => n + (r.meta.changes ?? 0), 0);

  return json(202, {
    events: stored,
    duplicate_events: batch.events.length - stored,
    files: batch.files.length,
  });
}

async function deleteInstall(env: Env, installId: string, secret: string | null): Promise<Response> {
  if (!isSecret(secret)) return json(400, { error: "X-Install-Secret must be 64 lowercase hex chars" });
  const owner = await env.DB.prepare("SELECT secret_hash FROM installs WHERE install_id = ?")
    .bind(installId)
    .first<{ secret_hash: string }>();
  // Unknown install or wrong secret look the same: nothing to delete.
  if (!owner || owner.secret_hash !== (await sha256Hex(secret))) return new Response(null, { status: 204 });

  const files = await env.DB.prepare("SELECT r2_key FROM files WHERE install_id = ?")
    .bind(installId)
    .all<{ r2_key: string }>();
  const keys = files.results.map((f) => f.r2_key);
  for (let i = 0; i < keys.length; i += 1000) await env.FILES.delete(keys.slice(i, i + 1000));

  await env.DB.batch(
    ["events", "files", "daily_usage", "installs"].map((t) =>
      env.DB.prepare(`DELETE FROM ${t} WHERE install_id = ?`).bind(installId),
    ),
  );
  return new Response(null, { status: 204 });
}

/** Daily retention: drop what is older than RETENTION_MONTHS. */
export async function sweep(env: Env, now: Date): Promise<void> {
  const cutoffDate = new Date(now);
  cutoffDate.setUTCMonth(cutoffDate.getUTCMonth() - RETENTION_MONTHS);
  const cutoff = day(cutoffDate);
  const usageCutoff = day(new Date(now.getTime() - USAGE_KEEP_DAYS * 86_400_000));

  for (;;) {
    const old = await env.DB.prepare(
      "SELECT install_id, kind, id, r2_key FROM files WHERE uploaded_day < ? LIMIT 1000",
    )
      .bind(cutoff)
      .all<{ install_id: string; kind: string; id: string; r2_key: string }>();
    if (old.results.length === 0) break;
    await env.FILES.delete(old.results.map((f) => f.r2_key));
    await env.DB.batch(
      old.results.map((f) =>
        env.DB.prepare("DELETE FROM files WHERE install_id = ? AND kind = ? AND id = ?").bind(f.install_id, f.kind, f.id),
      ),
    );
  }
  await env.DB.batch([
    env.DB.prepare("DELETE FROM events WHERE received_day < ?").bind(cutoff),
    env.DB.prepare("DELETE FROM daily_usage WHERE day < ?").bind(usageCutoff),
    env.DB.prepare(
      `DELETE FROM installs WHERE first_day < ?
         AND NOT EXISTS (SELECT 1 FROM events e WHERE e.install_id = installs.install_id)
         AND NOT EXISTS (SELECT 1 FROM files f WHERE f.install_id = installs.install_id)`,
    ).bind(cutoff),
  ]);
}
