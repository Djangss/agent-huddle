import { test } from "node:test";
import assert from "node:assert/strict";
import { land, landed, skip, syncQueue } from "./triage.ts";

const s = (id: string, updated_at: number, need = true) => ({ id, updated_at, chips: [{ icon: "", label: "", tone: "", family: need ? ("need" as const) : ("status" as const), url: null }] });

test("oldest first", () => assert.deepEqual(syncQueue([], [s("b", 20), s("a", 10), s("c", 30), s("q", 1, false)]), ["a", "b", "c"]));
test("new requests append", () => assert.deepEqual(syncQueue(["b", "a"], [s("a", 10), s("b", 20), s("n", 5)]), ["b", "a", "n"]));
test("an answered or cleared request is removed", () => {
  assert.deepEqual(syncQueue(["a", "b", "c"], [s("a", 10, false), s("b", 20)]), ["b"]);
});
test("skip moves it to the end", () => {
  assert.deepEqual(skip(["a", "b", "c"]), ["b", "c", "a"]);
  assert.deepEqual(skip(["a"]), ["a"]);
  assert.deepEqual(skip([]), []);
});
test("empty when no needs-you tag is left", () => assert.deepEqual(syncQueue(["a", "b"], [s("a", 1, false)]), []));
test("a request takes an answer after half a second in its place", () => {
  const l = new Map();
  land(l, "a", "120 npm test", 1000);
  land(l, "a", "120 npm test", 1400); // the same one, sent again
  assert.equal(landed(l, "a", 1499), false);
  assert.equal(landed(l, "a", 1500), true);
  land(l, "a", "40 npm test", 2000); // the card above was answered
  assert.equal(landed(l, "a", 2100), false);
  land(l, "a", "40 rm -rf dist", 2600); // the agent asks for something else
  assert.equal(landed(l, "a", 2700), false);
  assert.equal(landed(l, "b", 2700), true); // nothing known: never blocked for good
});
test("unchanged queue is returned as is", () => {
  const q = ["a"];
  assert.equal(syncQueue(q, [s("a", 1)]), q);
});
