// Login for the dashboard (#262): "Sign in with GitHub", admitting one GitHub
// account (ALLOWED_GITHUB_ID). Cloudflare Access would need Zero Trust, whose
// free plan asks for a payment method; the telemetry account has none.
//
// Flow: /auth/login sets a one-time state cookie and redirects to GitHub.
// /auth/callback checks the state, swaps the code for a token, asks GitHub
// who it is, and if it's the allowed account sets a signed session cookie
// (HttpOnly, Secure, SameSite=Strict, 12 hours). The GitHub token is used
// once and dropped: nothing about it is stored.

import { hex } from "../../worker/src/sign";

export const SESSION_COOKIE = "__Host-dash_session";
export const STATE_COOKIE = "__Host-dash_state";
export const SESSION_SECONDS = 12 * 60 * 60;

export interface AuthEnv {
  ALLOWED_GITHUB_ID?: string;
  GITHUB_CLIENT_ID?: string;
  GITHUB_CLIENT_SECRET?: string;
  /** Worker secret: at least 32 characters. */
  SESSION_KEY?: string;
}

const enc = new TextEncoder();

function sessionKey(env: AuthEnv): string | null {
  return env.SESSION_KEY && env.SESSION_KEY.length >= 32 ? env.SESSION_KEY : null;
}

function hmacKey(key: string, usage: "sign" | "verify"): Promise<CryptoKey> {
  return crypto.subtle.importKey("raw", enc.encode(key), { name: "HMAC", hash: "SHA-256" }, false, [usage]);
}

function unhex(s: string): Uint8Array | null {
  if (!/^(?:[0-9a-f]{2})+$/.test(s)) return null;
  const out = new Uint8Array(s.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(s.slice(i * 2, i * 2 + 2), 16);
  return out;
}

const payload = (uid: string, exp: number) => `dashboard-session\n${uid}\n${exp}`;

/** A session cookie value for `uid`, valid until `exp` (unix seconds). */
export async function makeSession(env: AuthEnv, uid: string, exp: number): Promise<string | null> {
  const key = sessionKey(env);
  if (!key) return null;
  const sig = await crypto.subtle.sign("HMAC", await hmacKey(key, "sign"), enc.encode(payload(uid, exp)));
  return `${uid}.${exp}.${hex(sig)}`;
}

export function cookies(request: Request): Map<string, string> {
  const out = new Map<string, string>();
  for (const part of (request.headers.get("cookie") ?? "").split(";")) {
    const i = part.indexOf("=");
    if (i > 0) out.set(part.slice(0, i).trim(), part.slice(i + 1).trim());
  }
  return out;
}

/** True if the request carries a valid, unexpired session for the allowed account. */
export async function loggedIn(request: Request, env: AuthEnv, nowSeconds: number): Promise<boolean> {
  const key = sessionKey(env);
  const allowed = env.ALLOWED_GITHUB_ID ?? "";
  if (!key || !/^\d+$/.test(allowed)) return false;
  const m = /^(\d+)\.(\d{1,12})\.([0-9a-f]{64})$/.exec(cookies(request).get(SESSION_COOKIE) ?? "");
  if (!m || m[1] !== allowed) return false;
  const exp = Number(m[2]);
  if (exp <= nowSeconds || exp > nowSeconds + SESSION_SECONDS + 60) return false;
  const sig = unhex(m[3]);
  if (!sig) return false;
  return crypto.subtle.verify("HMAC", await hmacKey(key, "verify"), sig, enc.encode(payload(m[1], exp)));
}

function configured(env: AuthEnv): boolean {
  return Boolean(sessionKey(env) && env.GITHUB_CLIENT_ID && env.GITHUB_CLIENT_SECRET && /^\d+$/.test(env.ALLOWED_GITHUB_ID ?? ""));
}

const notFound = () => new Response(null, { status: 404 });

/** GET /auth/login: off to GitHub with a fresh state. */
export function login(url: URL, env: AuthEnv): Response {
  if (!configured(env)) return notFound();
  const state = hex(crypto.getRandomValues(new Uint8Array(32)));
  const to = new URL("https://github.com/login/oauth/authorize");
  to.searchParams.set("client_id", env.GITHUB_CLIENT_ID!);
  to.searchParams.set("redirect_uri", `${url.origin}/auth/callback`);
  to.searchParams.set("state", state);
  to.searchParams.set("allow_signup", "false");
  // No scope: the public profile (the numeric ID) is all we need.
  return new Response(null, {
    status: 302,
    headers: {
      location: to.toString(),
      // Lax, not Strict: it must come back on the redirect from github.com.
      "set-cookie": `${STATE_COOKIE}=${state}; Path=/; Max-Age=600; HttpOnly; Secure; SameSite=Lax`,
      "cache-control": "no-store",
    },
  });
}

/** GET /auth/callback: admit the allowed account, 404 for anything else. */
export async function callback(request: Request, url: URL, env: AuthEnv, nowSeconds: number): Promise<Response> {
  if (!configured(env)) return notFound();
  const state = url.searchParams.get("state") ?? "";
  const code = url.searchParams.get("code") ?? "";
  const expected = cookies(request).get(STATE_COOKIE) ?? "";
  if (!/^[0-9a-f]{64}$/.test(state) || state !== expected || !/^[\w-]{1,100}$/.test(code)) return notFound();

  let userId: string;
  try {
    const tokenRes = await fetch("https://github.com/login/oauth/access_token", {
      method: "POST",
      headers: { accept: "application/json", "content-type": "application/json" },
      body: JSON.stringify({
        client_id: env.GITHUB_CLIENT_ID,
        client_secret: env.GITHUB_CLIENT_SECRET,
        code,
        redirect_uri: `${url.origin}/auth/callback`,
      }),
    });
    const token = ((await tokenRes.json()) as { access_token?: unknown }).access_token;
    if (typeof token !== "string" || !token) return notFound();
    const userRes = await fetch("https://api.github.com/user", {
      headers: { authorization: `Bearer ${token}`, accept: "application/vnd.github+json", "user-agent": "weight-of-office-dashboard" },
    });
    if (!userRes.ok) return notFound();
    userId = String(((await userRes.json()) as { id?: unknown }).id ?? "");
  } catch {
    return notFound();
  }
  if (userId !== env.ALLOWED_GITHUB_ID) return notFound();

  const session = await makeSession(env, userId, nowSeconds + SESSION_SECONDS);
  if (!session) return notFound();
  const headers = new Headers({ "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
  headers.append("set-cookie", `${SESSION_COOKIE}=${session}; Path=/; Max-Age=${SESSION_SECONDS}; HttpOnly; Secure; SameSite=Strict`);
  headers.append("set-cookie", `${STATE_COOKIE}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax`);
  // A page, not a redirect: a Strict cookie isn't sent on a redirect chain
  // that began on github.com, so the next request must start from here.
  return new Response(
    `<!doctype html><meta name="robots" content="noindex"><meta http-equiv="refresh" content="0;url=/"><a href="/">Continue</a>`,
    { status: 200, headers },
  );
}

/** GET /auth/logout */
export function logout(): Response {
  return new Response(null, {
    status: 302,
    headers: { location: "/auth/login", "set-cookie": `${SESSION_COOKIE}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict` },
  });
}
