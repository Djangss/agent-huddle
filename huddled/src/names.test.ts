import { test } from "node:test";
import assert from "node:assert/strict";
import { character, mascotId, NAMES, nick } from "./names.ts";

test("nick is stable and comes from the list", () => {
  const id = "8f0c2b7e-1234-4cde-9abc-0123456789ab";
  assert.equal(nick(id), nick(id));
  assert.ok(NAMES.includes(nick(id)));
});

test("nick spreads ids over many names", () => {
  const seen = new Set(Array.from({ length: 200 }, (_, i) => nick(`session-${i}`)));
  assert.ok(seen.size > NAMES.length / 2, `only ${seen.size} names used`);
});

test("character is fixed per id and within range", () => {
  assert.deepEqual(character("a"), character("a"));
  assert.notDeepEqual(character("a"), character("b"));
  for (let i = 0; i < 200; i++) {
    const { tempo, amp } = character(`id-${i}`);
    assert.ok(tempo >= 0.85 && tempo <= 1.15 && amp >= 0.8 && amp <= 1.2);
  }
});

test("a Codex launch keeps its mascot and nickname when the first prompt gets a session id", () => {
  const launch = { id: "new:proj", mascot_id: "new:proj:%7" };
  const real = { ...launch, id: "real" };
  assert.equal(mascotId(real), mascotId(launch));
  assert.equal(nick(real), nick(launch));
  assert.equal(mascotId({ id: "external" }), "external");
});

test("ci must go red", () => assert.fail("temporary"));
