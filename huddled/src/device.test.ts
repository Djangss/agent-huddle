import { test } from "node:test";
import assert from "node:assert/strict";
import { parseDevice } from "./device.ts";

const def = { text: 100, accent: "", push: ["perm", "question", "error", "pr"] };
test("nothing stored, or not ours: the defaults, without 'agent finished'", () => {
  for (const raw of [null, "", "{", "3", "[]", '{"text":"big","accent":"url(x)","push":"all"}']) assert.deepEqual(parseDevice(raw), def);
});
test("stored values are kept, the size clamped, unknown kinds dropped", () => {
  assert.deepEqual(parseDevice('{"text":900,"accent":"#FF8800","push":["done","nope"]}'), { text: 150, accent: "#FF8800", push: ["done"] });
  assert.deepEqual(parseDevice('{"push":[]}').push, []);
});
