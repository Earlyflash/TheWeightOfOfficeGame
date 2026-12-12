// Report upload (#262). `polsim telemetry report --json` (#256) runs daily
// in GitHub Actions (#329) or on Paul's machine; scripts/upload-report.mjs
// sends its output here, signed
// with a report key (REPORT_KEYS, a Worker secret that never ships in the
// game) in the same format as the ingest Worker's requests. This is the
// dashboard's only write, and it can only add a row to `reports`.

import { parseKeys, verify } from "../../worker/src/sign";

export const REPORT_PATH = "/v1/report";
export const REPORT_MAX_BYTES = 256 * 1024;

export interface ReportEnv {
  DB: D1Database;
  /** Worker secret: JSON `{"key id": "key"}`, like TELEMETRY_KEYS but separate. */
  REPORT_KEYS?: string;
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", "cache-control": "no-store" } });

/** POST /v1/report. Unsigned or wrongly signed requests get a bare 404. */
export async function uploadReport(request: Request, env: ReportEnv, now: Date): Promise<Response> {
  const declared = Number(request.headers.get("content-length") ?? "0");
  if (!(declared <= REPORT_MAX_BYTES)) return new Response(null, { status: 404 });
  const body = await request.arrayBuffer();
  if (body.byteLength > REPORT_MAX_BYTES) return new Response(null, { status: 404 });
  const signed = await verify(
    parseKeys(env.REPORT_KEYS),
    request.headers,
    "POST",
    REPORT_PATH,
    body,
    Math.floor(now.getTime() / 1000),
  );
  if (!signed) return new Response(null, { status: 404 });

  let parsed: unknown;
  try {
    parsed = JSON.parse(new TextDecoder().decode(body));
  } catch {
    return json(400, { error: "body is not valid JSON" });
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    return json(400, { error: "a report is a JSON object" });
  }
  const res = await env.DB.prepare("INSERT INTO reports (created_day, json) VALUES (?, ?)")
    .bind(now.toISOString().slice(0, 10), JSON.stringify(parsed))
    .run();
  return json(201, { id: res.meta.last_row_id });
}
