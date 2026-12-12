// Upload a `polsim telemetry report --json` file to the dashboard (#262).
//   REPORT_KEY=id:key node scripts/upload-report.mjs <dashboard url> <report.json>
// Signed like the game's uploads (docs/TELEMETRY.md, Signing), with a report
// key that only Paul holds. Prints the status only: never the key.
import { createHash, createHmac } from "node:crypto";
import { readFileSync } from "node:fs";

const [url, file] = process.argv.slice(2);
const [id, ...rest] = (process.env.REPORT_KEY ?? "").split(":");
const key = rest.join(":");
if (!url || !file || !id || !key) {
  console.error("usage: REPORT_KEY=id:key node scripts/upload-report.mjs <dashboard url> <report.json>");
  process.exit(2);
}
const body = readFileSync(file);
const path = "/v1/report";
const ts = String(Math.floor(Date.now() / 1000));
const canonical = `${ts}\nPOST\n${path}\n${createHash("sha256").update(body).digest("hex")}`;
const sig = createHmac("sha256", key).update(canonical).digest("hex");
const res = await fetch(new URL(path, url), {
  method: "POST",
  body,
  headers: { "content-type": "application/json", "x-key-id": id, "x-timestamp": ts, "x-signature": sig },
});
console.log(`${res.status} ${await res.text()}`);
process.exit(res.status === 201 ? 0 : 1);
