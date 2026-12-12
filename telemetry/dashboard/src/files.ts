// Replay and timing export for the daily report (#329).
//
// The scheduled GitHub workflow (.github/workflows/telemetry-report.yml) runs
// `polsim telemetry pull --dashboard`, which pages through this endpoint,
// replays the games and uploads the report to /v1/report. It is signed with
// the same report key (REPORT_KEYS), so GitHub holds one dashboard key and
// no Cloudflare credential. It reads only through the read-only wrapper.
//
// Request body (signed): {"since": "YYYY-MM-DD", "after": [day, install, kind, id]}
// `after` is the last row of the previous page, or omitted for the first.
// Answer: {"rows": [{install_id, kind, id, game_version, uploaded_day, body}]},
// at most FILES_PAGE rows; an empty list means the end.

import { parseKeys, verify } from "../../worker/src/sign";
import { ReadOnlyDb } from "./readonly";

export const FILES_PATH = "/v1/files";
export const FILES_PAGE = 100;
const MAX_REQUEST_BYTES = 1024;

export interface FilesEnv {
  DB: D1Database;
  REPORT_KEYS?: string;
}

const isDay = (s: unknown): s is string => typeof s === "string" && /^\d{4}-\d{2}-\d{2}$/.test(s);
const isShortString = (s: unknown): s is string => typeof s === "string" && s.length <= 64;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", "cache-control": "no-store" } });

/** POST /v1/files. Unsigned or wrongly signed requests get a bare 404. */
export async function exportFiles(request: Request, env: FilesEnv, now: Date): Promise<Response> {
  const declared = Number(request.headers.get("content-length") ?? "0");
  if (!(declared <= MAX_REQUEST_BYTES)) return new Response(null, { status: 404 });
  const body = await request.arrayBuffer();
  if (body.byteLength > MAX_REQUEST_BYTES) return new Response(null, { status: 404 });
  const signed = await verify(
    parseKeys(env.REPORT_KEYS),
    request.headers,
    "POST",
    FILES_PATH,
    body,
    Math.floor(now.getTime() / 1000),
  );
  if (!signed) return new Response(null, { status: 404 });

  let req: { since?: unknown; after?: unknown };
  try {
    req = JSON.parse(new TextDecoder().decode(body));
  } catch {
    return json(400, { error: "body is not valid JSON" });
  }
  if (!req || typeof req !== "object" || !isDay(req.since)) {
    return json(400, { error: "since must be YYYY-MM-DD" });
  }
  const after = req.after ?? ["", "", "", ""];
  if (!Array.isArray(after) || after.length !== 4 || !after.every(isShortString)) {
    return json(400, { error: "after must be four strings" });
  }

  const rows = await new ReadOnlyDb(env.DB).all(
    `SELECT install_id, kind, id, game_version, uploaded_day, body FROM files
     WHERE kind IN ('replay', 'timing') AND uploaded_day >= ?1
     AND (uploaded_day, install_id, kind, id) > (?2, ?3, ?4, ?5)
     ORDER BY uploaded_day, install_id, kind, id LIMIT ${FILES_PAGE}`,
    req.since,
    ...after,
  );
  return json(200, { rows });
}
