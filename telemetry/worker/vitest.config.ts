import { cloudflareTest, readD1Migrations } from "@cloudflare/vitest-plugin";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [
    cloudflareTest(async () => ({
      wrangler: { configPath: "./wrangler.toml" },
      miniflare: {
        bindings: {
          TEST_MIGRATIONS: await readD1Migrations("./migrations"),
          // Test keys only. The real keys are a Worker secret.
          TELEMETRY_KEYS: JSON.stringify({ k1: "test-key-one-0123456789", k2: "test-key-two-0123456789" }),
        },
        // Every test request comes from the same address; the production
        // limit (wrangler.toml) would trip within one run.
        ratelimits: { LIMITER: { namespace_id: "2531", simple: { limit: 100_000, period: 60 } } },
      },
    })),
  ],
  test: {
    setupFiles: ["./test/apply-migrations.ts"],
  },
});
