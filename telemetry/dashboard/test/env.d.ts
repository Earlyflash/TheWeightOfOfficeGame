import type { D1Migration } from "@cloudflare/vitest-plugin";
import type { Env as DashboardEnv } from "../src/index";

declare global {
  namespace Cloudflare {
    interface Env extends DashboardEnv {
      TEST_MIGRATIONS: D1Migration[];
    }
  }
}
