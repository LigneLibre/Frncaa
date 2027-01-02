// The username rule and the protocol sizes the server takes from the core. Run
// with the other addon tests (see binding.test.ts).

import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

const core = createRequire(__filename)("../hqchat_node.node");

test("a username has one form, and some are reserved in any case", () => {
  for (const good of ["alice", "a_1", "AlIcE", "a".repeat(32)]) assert.equal(core.isUsername(good), true, good);
  for (const bad of ["", "ab", "a".repeat(33), "a-b", " alice", "alice\n", "\u0430lice"]) {
    assert.equal(core.isUsername(bad), false, JSON.stringify(bad));
  }
  assert.equal(core.isReservedUsername("Admin"), true);
  assert.equal(core.isReservedUsername("alice"), false);
});

test("the sizes an upload is checked against are the protocol's", () => {
  // Fixed by the identity format: a change here breaks every published key.
  assert.equal(core.HQC_PUBLIC_KEY_BYTES, 7237);
  assert.equal(core.PREKEY_COUNT, 512);
  assert.equal(2 ** core.PREKEY_PATH_LENGTH, core.PREKEY_COUNT);
  assert.equal(core.PREKEY_PUBLISH_AHEAD, 4);
  assert.equal(core.GROUP_MAX_MEMBERS, 32);
});
