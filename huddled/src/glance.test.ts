import { test } from "node:test";
import assert from "node:assert/strict";
import { glance } from "./glance.ts";
import type { Session } from "./types.ts";

const s = (o: Partial<Session>) => ({ state: "working", subtitle: "running tests", fails: 0, exchanges: [{ prompt: "fix the **flaky** restart test\nmore detail", reply: null, at: 1000 }], issue: null, pr: null, ...o }) as Session;

test("working: goal from the prompt's first line, step, failures, time", () => {
  assert.deepEqual(glance(s({ fails: 2 }), 1000 + 4 * 60 + 5), { goal: "Fix the flaky restart test.", rest: "Running tests now, 2 failed runs, 4 min in." });
});

test("the issue title beats the prompt", () => {
  assert.equal(glance(s({ issue: { number: 7, url: null, title: "Card sentence", state: "open" } }), 1000)?.goal, "Card sentence.");
});

test("done: what came out", () => {
  assert.equal(glance(s({ state: "done", pushed: true, pr: { number: 204, url: null, title: null, state: null } }))?.rest, "Done, pushed, PR #204 open.");
});

test("other states and no prompt keep the subtitle", () => {
  assert.equal(glance(s({ state: "waiting" })), null);
  assert.equal(glance(s({ exchanges: [] })), null);
});
