// The server's limits come from its environment through the checked reader
// (services/common/src/settings.ts): a mistyped one stops the start.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import * as path from "node:path";
import { test } from "node:test";

// Each module reads its limits when it is loaded, so a bad value is met
// before the server listens. One process per case, since the error is the
// module failing to load.
const MODULES = ["api", "auth", "push", "watch", "db/prekeys", "db/pg"];
const SETTINGS: Record<string, string[]> = {
  api: ["PREKEY_UPLOADS_PER_DAY", "PREKEY_CLAIMS_PER_HOUR", "FRIEND_CAP", "INVITES_PER_DAY", "REPORTS_PER_DAY"],
  auth: [
    "AUTH_INIT_IP_LIMIT",
    "AUTH_INIT_PK_LIMIT",
    "AUTH_INIT_PK_ALERT",
    "AUTH_VERIFY_IP_LIMIT",
    "AUTH_VERIFY_FAILURE_ALERT",
  ],
  push: ["PUSH_WAKE_INTERVAL_MS"],
  watch: ["BROKER_WATCH_INTERVAL_MS", "BROKER_WATCH_REALERT_MS", "PG_SWEEP_INTERVAL_MS", "USAGE_PEAK_SAMPLE_MS"],
  "db/prekeys": ["PREKEY_ONETIME_TOTAL_MAX"],
  "db/pg": ["PG_POOL_MAX"],
};

function load(module: string, env: Record<string, string>): { code: number; out: string } {
  const file = path.join(__dirname, "..", "..", "src", "server", `${module}.ts`);
  const r = spawnSync(process.execPath, ["--import", "tsx", "-e", `require(${JSON.stringify(file)})`], {
    encoding: "utf8",
    env: {
      PATH: process.env.PATH ?? "",
      ...(process.env.HQCHAT_NODE ? { HQCHAT_NODE: process.env.HQCHAT_NODE } : {}),
      DATABASE_URL: "postgres://x@localhost/x",
      ...env,
    },
  });
  return { code: r.status ?? -1, out: `${r.stdout}${r.stderr}` };
}

for (const module of MODULES) {
  test(`${module} loads with its defaults and refuses a setting that is no number`, () => {
    const plain = load(module, {});
    assert.equal(plain.code, 0, plain.out);
    for (const name of SETTINGS[module] ?? []) {
      const typo = load(module, { [name]: "2o" });
      assert.notEqual(typo.code, 0, `${name}=2o was accepted`);
      assert.match(typo.out, new RegExp(`${name} must be a positive integer`));
    }
  });
}
