// Signed health check against a deployed Worker, to confirm the URL and key.
//   TELEMETRY_KEY=id:key node scripts/smoke.mjs https://<worker>.workers.dev
// Prints the status only: never the key.
import { createHash, createHmac } from "node:crypto";

const url = process.argv[2];
const [id, ...rest] = (process.env.TELEMETRY_KEY ?? "").split(":");
const key = rest.join(":");
if (!url || !id || !key) {
  console.error("usage: TELEMETRY_KEY=id:key node scripts/smoke.mjs <worker url>");
  process.exit(2);
}
const path = "/v1/health";
const ts = String(Math.floor(Date.now() / 1000));
const canonical = `${ts}\nGET\n${path}\n${createHash("sha256").update("").digest("hex")}`;
const sig = createHmac("sha256", key).update(canonical).digest("hex");
const res = await fetch(new URL(path, url), { headers: { "x-key-id": id, "x-timestamp": ts, "x-signature": sig } });
const unsigned = await fetch(new URL(path, url));
console.log(`signed:   ${res.status} ${await res.text()}`);
console.log(`unsigned: ${unsigned.status} (should be 404)`);
process.exit(res.status === 200 && unsigned.status === 404 ? 0 : 1);
