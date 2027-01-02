// The identity of a headless client (the bot, the sims) from its seed, under
// the id the server's BOT_ID names. Run with the other addon tests (see
// binding.test.ts).

import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import * as fs from "node:fs";
import { createRequire } from "node:module";
import * as os from "node:os";
import * as path from "node:path";
import { test } from "node:test";

const require = createRequire(__filename);
const core = require("../hqchat_node.node");

/** Where the bot's seeded schedule starts. */
const EPOCH = 1_789_603_200;

test("a seed gives the profile the id it names, once", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hqchat-seeded-"));
  try {
    const seed = randomBytes(32);
    const engine = new core.Engine({ serverUrl: "https://hqchat.test", profileId: "bot", dir });
    assert.throws(() => engine.createSeededIdentity(Buffer.alloc(31), EPOCH), /32 bytes/);
    assert.throws(() => engine.createSeededIdentity(seed, -1), /negative/);
    assert.throws(() => engine.createSeededIdentity(seed, EPOCH + 1), "an epoch off a week boundary");

    const effects = engine.createSeededIdentity(seed, EPOCH);
    assert.deepEqual(
      effects.map((e: { kind: string }) => e.kind),
      ["tierChanged"],
    );
    assert.throws(() => engine.createSeededIdentity(seed, EPOCH), /already has an identity/);

    // The engine signs in as the seed's identity: the id the server's BOT_ID names.
    const start = engine.start(1_790_000_000_000, "wired");
    const init = start.find((e: { path?: string }) => e.path === "/auth/init");
    const { pk, prekeyRoot, epoch } = JSON.parse(init.body.toString());
    assert.equal(core.peerIdOfRecord(pk, prekeyRoot, epoch), core.seededPeerId(seed, EPOCH));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
