import { applyD1Migrations, env } from "cloudflare:test";
import { beforeEach } from "vitest";

await applyD1Migrations(env.DB, env.TEST_MIGRATIONS);

// Each test starts from empty storage.
beforeEach(async () => {
  await env.DB.batch(
    ["events", "files", "daily_usage", "installs", "reports"].map((t) => env.DB.prepare(`DELETE FROM ${t}`)),
  );
});
