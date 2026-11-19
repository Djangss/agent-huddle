import { test } from "node:test";
import assert from "node:assert/strict";
import { NAMES, nick } from "./names.ts";

test("nick is stable and comes from the list", () => {
  const id = "8f0c2b7e-1234-4cde-9abc-0123456789ab";
  assert.equal(nick(id), nick(id));
  assert.ok(NAMES.includes(nick(id)));
});

test("nick spreads ids over many names", () => {
  const seen = new Set(Array.from({ length: 200 }, (_, i) => nick(`session-${i}`)));
  assert.ok(seen.size > NAMES.length / 2, `only ${seen.size} names used`);
});
