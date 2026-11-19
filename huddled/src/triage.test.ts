import { test } from "node:test";
import assert from "node:assert/strict";
import { skip, syncQueue } from "./triage.ts";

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
test("unchanged queue is returned as is", () => {
  const q = ["a"];
  assert.equal(syncQueue(q, [s("a", 1)]), q);
});
