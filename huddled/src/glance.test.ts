import { test } from "node:test";
import assert from "node:assert/strict";
import { glance } from "./glance.ts";
import type { Session } from "./types.ts";

const s = (o: Partial<Session>) => ({ state: "working", subtitle: "running tests", fails: 0, goal: "fix the **flaky** restart test", exchanges: [{ prompt: "continue", reply: null, at: 1000 }], issue: null, pr: null, ...o }) as Session;

test("working: goal from the first prompt, not the latest; step, failures, time", () => {
  assert.deepEqual(glance(s({ fails: 2 }), 1000 + 4 * 60 + 5), { goal: "Fix the flaky restart test.", rest: "Running tests now, 2 failed runs, 4 min in." });
});

test("a linked issue does not replace the prompt", () => {
  assert.equal(glance(s({ issue: { number: 104, url: null, title: "Launch film", state: "open" } }), 1000)?.goal, "Fix the flaky restart test.");
});

test("done: what came out", () => {
  assert.equal(glance(s({ state: "done", pushed: true, pr: { number: 204, url: null, title: null, state: null } }))?.rest, "Done, pushed, PR #204 open.");
});

test("other states and no prompt keep the subtitle", () => {
  assert.equal(glance(s({ state: "waiting" })), null);
  assert.equal(glance(s({ goal: null })), null);
});
