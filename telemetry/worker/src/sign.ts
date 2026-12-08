// Request signing (#253). The game signs every request with a build key:
//
//   X-Key-Id:    which key (several can be live during a rotation)
//   X-Timestamp: unix seconds; must be within MAX_SKEW of the Worker's clock
//   X-Signature: lowercase hex HMAC-SHA256(key, canonical)
//
//   canonical = timestamp + "\n" + METHOD + "\n" + path + "\n" + hex(sha256(body))
//
// The key ships inside the game, so it is obscure, not secret: signing keeps
// scanners and drive-by spam out, and rotation retires a leaked key. It is
// not authentication. test/vectors.json pins the format for the game's own
// tests (#254).

export const MAX_SKEW_SECONDS = 300;

const enc = new TextEncoder();

export function hex(bytes: ArrayBuffer | Uint8Array): string {
  const b = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let s = "";
  for (const x of b) s += x.toString(16).padStart(2, "0");
  return s;
}

function unhex(s: string): Uint8Array | null {
  if (!/^(?:[0-9a-f]{2})+$/.test(s)) return null;
  const out = new Uint8Array(s.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(s.slice(i * 2, i * 2 + 2), 16);
  return out;
}

export async function sha256Hex(data: ArrayBuffer | Uint8Array | string): Promise<string> {
  const bytes = typeof data === "string" ? enc.encode(data) : data;
  return hex(await crypto.subtle.digest("SHA-256", bytes));
}

export async function canonical(
  timestamp: string,
  method: string,
  path: string,
  body: ArrayBuffer | Uint8Array,
): Promise<string> {
  return `${timestamp}\n${method.toUpperCase()}\n${path}\n${await sha256Hex(body)}`;
}

function hmacKey(key: string, usage: "sign" | "verify"): Promise<CryptoKey> {
  return crypto.subtle.importKey("raw", enc.encode(key), { name: "HMAC", hash: "SHA-256" }, false, [usage]);
}

/** Sign a request (used by tests and scripts/smoke.mjs's twin). */
export async function sign(
  key: string,
  timestamp: string,
  method: string,
  path: string,
  body: ArrayBuffer | Uint8Array,
): Promise<string> {
  const k = await hmacKey(key, "sign");
  return hex(await crypto.subtle.sign("HMAC", k, enc.encode(await canonical(timestamp, method, path, body))));
}

/** Parse the TELEMETRY_KEYS secret: JSON `{"key id": "key"}`. */
export function parseKeys(raw: string | undefined): Map<string, string> {
  const keys = new Map<string, string>();
  if (!raw) return keys;
  try {
    const obj: unknown = JSON.parse(raw);
    if (obj && typeof obj === "object" && !Array.isArray(obj)) {
      for (const [id, key] of Object.entries(obj)) {
        if (typeof key === "string" && key.length >= 16) keys.set(id, key);
      }
    }
  } catch {
    // A malformed secret means no valid keys: every request is refused.
  }
  return keys;
}

/**
 * True if the request carries a valid, fresh signature from a live key.
 * `crypto.subtle.verify` compares in constant time.
 */
export async function verify(
  keys: Map<string, string>,
  headers: Headers,
  method: string,
  path: string,
  body: ArrayBuffer,
  nowSeconds: number,
): Promise<boolean> {
  const keyId = headers.get("x-key-id") ?? "";
  const timestamp = headers.get("x-timestamp") ?? "";
  const signature = unhex(headers.get("x-signature") ?? "");
  const key = keys.get(keyId);
  if (!key || !signature || signature.length !== 32 || !/^\d{1,12}$/.test(timestamp)) return false;
  if (Math.abs(nowSeconds - Number(timestamp)) > MAX_SKEW_SECONDS) return false;
  const k = await hmacKey(key, "verify");
  return crypto.subtle.verify("HMAC", k, signature, enc.encode(await canonical(timestamp, method, path, body)));
}
