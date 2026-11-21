import { test } from "node:test";
import assert from "node:assert/strict";
import { backoff, WEB_DEFAULTS } from "./transport.ts";

test("backoff doubles then caps", () => {
  assert.equal(backoff(0), 500);
  assert.equal(backoff(3), 4000);
  assert.equal(backoff(20), 30000);
});

test("desktop-only getters have web defaults", () => {
  assert.deepEqual(Object.keys(WEB_DEFAULTS).sort(), ["get_dictate", "get_muted", "get_size"]);
});
