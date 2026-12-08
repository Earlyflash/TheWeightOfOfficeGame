import { applyD1Migrations, env } from "cloudflare:test";
import { beforeEach } from "vitest";

await applyD1Migrations(env.DB, env.TEST_MIGRATIONS);

// Each test starts from empty storage.
beforeEach(async () => {
  await env.DB.batch(["events", "files", "daily_usage", "installs"].map((t) => env.DB.prepare(`DELETE FROM ${t}`)));
  for (;;) {
    const listed = await env.FILES.list();
    if (listed.objects.length === 0) break;
    await env.FILES.delete(listed.objects.map((o) => o.key));
  }
});
