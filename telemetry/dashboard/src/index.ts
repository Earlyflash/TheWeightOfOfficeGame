// The private telemetry dashboard (#262): a live view of what testers do,
// read from the ingest Worker's D1 database (../worker).
//
//   GET  /                 the dashboard (login needed)
//   GET  /auth/login       sign in with GitHub
//   GET  /auth/callback    GitHub's redirect back
//   GET  /auth/logout      sign out
//   POST /v1/report        upload a `polsim telemetry report --json` (signed with a report key)
//   POST /v1/files         export replay and timing files for the report (same key, #329)
//
// Without a valid login every other request gets a bare 404, like the
// ingest Worker. Panel queries go through a read-only wrapper
// (src/readonly.ts), and so does the file export; storing a report is the
// only write.

import { callback, loggedIn, login, logout, type AuthEnv } from "./auth";
import { PERIODS, render } from "./page";
import * as Q from "./queries";
import { ReadOnlyDb } from "./readonly";
import { exportFiles, FILES_PATH } from "./files";
import { REPORT_PATH, uploadReport } from "./reports";

export interface Env extends AuthEnv {
  DB: D1Database;
  REPORT_KEYS?: string;
}

const notFound = () => new Response(null, { status: 404 });

const day = (d: Date) => d.toISOString().slice(0, 10);

export function filterFor(url: URL, now: Date): { period: string; filter: Q.Filter } {
  const period = Object.hasOwn(PERIODS, url.searchParams.get("period") ?? "") ? url.searchParams.get("period")! : "7d";
  const days = PERIODS[period].days;
  const since = days === null ? "0000-00-00" : day(new Date(now.getTime() - days * 86_400_000));
  const version = (url.searchParams.get("version") ?? "").slice(0, 100);
  return { period, filter: { since, version, today: day(now) } };
}

export async function dashboard(env: Env, url: URL, now: Date): Promise<Response> {
  const db = new ReadOnlyDb(env.DB);
  const { period, filter } = filterFor(url, now);
  const html = render({
    filter,
    period,
    versions: await Q.versions(db),
    eventsPerDay: await Q.eventsPerDay(db, filter),
    installs: await Q.installsPerDay(db, filter),
    sessions: await Q.sessions(db, filter),
    endings: await Q.endings(db, filter),
    picks: await Q.picks(db, filter),
    timings: await Q.timings(db, filter),
    abandoned: await Q.abandoned(db, filter),
    settings: await Q.settings(db, filter),
    crashes: await Q.crashes(db, filter),
    report: await Q.latestReport(db),
    usage: await Q.usage(db, filter.today),
  });
  return new Response(html, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "x-robots-tag": "noindex, nofollow",
      "content-security-policy":
        "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
      "referrer-policy": "no-referrer",
      "x-content-type-options": "nosniff",
    },
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const now = new Date();
    const nowSeconds = Math.floor(now.getTime() / 1000);
    const method = request.method;

    if (method === "POST" && url.pathname === REPORT_PATH) return uploadReport(request, env, now);
    if (method === "POST" && url.pathname === FILES_PATH) return exportFiles(request, env, now);
    if (method !== "GET") return notFound();
    if (url.pathname === "/auth/login") return login(url, env);
    if (url.pathname === "/auth/callback") return callback(request, url, env, nowSeconds);

    if (!(await loggedIn(request, env, nowSeconds))) return notFound();
    if (url.pathname === "/auth/logout") return logout();
    if (url.pathname === "/") return dashboard(env, url, now);
    return notFound();
  },
} satisfies ExportedHandler<Env>;
