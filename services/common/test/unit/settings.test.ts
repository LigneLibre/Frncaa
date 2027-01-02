// A limit read from the environment. A value that is not a positive whole
// number must stop the program at its start: read as a number without a
// check it becomes NaN, every comparison with NaN is false, and a limit that
// compares false either never applies or refuses everyone.

import assert from "node:assert/strict";
import { test } from "node:test";
import { portSetting, positive, setting } from "../../src/settings";

test("an unset or empty setting is the default", () => {
  assert.equal(positive({}, "X", 20), 20);
  assert.equal(positive({ X: "" }, "X", 20), 20);
});

test("a positive whole number is taken as written", () => {
  assert.equal(positive({ X: "1" }, "X", 20), 1);
  assert.equal(positive({ X: "2000" }, "X", 20), 2000);
});

test("anything else is an error that names the setting", () => {
  for (const bad of ["0", "-1", "abc", "20x", "1.5", "1e3", " 20", "NaN", "Infinity", "99999999999999999999"]) {
    assert.throws(() => positive({ X: bad }, "X", 20), /X must be a positive integer/, JSON.stringify(bad));
  }
});

test("a setting and a port are read from the process's environment", () => {
  const name = "HQCHAT_TEST_SETTING";
  try {
    assert.equal(setting(name, 20), 20);
    assert.equal(portSetting(name, 8090), 8090);
    process.env[name] = "443";
    assert.equal(setting(name, 20), 443);
    assert.equal(portSetting(name, 8090), 443);
    process.env[name] = "0";
    assert.throws(() => setting(name, 20), /must be a positive integer/);
    assert.equal(portSetting(name, 8090), 0, "0 is no port, which a listener can be told");
    for (const bad of ["65536", "-1", "http"]) {
      process.env[name] = bad;
      assert.throws(() => portSetting(name, 8090), /must be a port/, bad);
    }
  } finally {
    delete process.env[name];
  }
});
