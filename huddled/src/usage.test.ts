import { test } from "node:test";
import assert from "node:assert/strict";
import { level, usageView } from "./usage.ts";

test("thresholds: lime < 70 <= amber < 90 <= red", () => {
  assert.deepEqual([69.9, 70, 89.9, 90].map(level), ["ok", "warn", "warn", "bad"]);
});
test("unknown or already reset shows no value", () => {
  assert.equal(usageView(null, 100).pct, null);
  assert.equal(usageView({ pct: 50, resets_at: 100, at: 90 }, 100).pct, null);
});
test("older than 30 min is dimmed with its age", () => {
  const v = usageView({ pct: 45, resets_at: 99999, at: 0 }, 12 * 60 + 1800);
  assert.deepEqual([v.pct, v.dim, v.age], [45, true, "42 min ago"]);
  assert.equal(usageView({ pct: 45, resets_at: 99999, at: 0 }, 1800).dim, false);
});
