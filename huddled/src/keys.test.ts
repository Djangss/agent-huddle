import { test } from "node:test";
import assert from "node:assert/strict";
import { action, allowed, assign, parseKeys, pressed } from "./keys.ts";

const ev = (key: string, m = {}) => ({ key, ctrlKey: false, altKey: false, metaKey: false, ...m });
test("a moved key runs its action, and its old key nothing", () => {
  const { keys, swapped } = assign({}, "m", "F9");
  assert.deepEqual([keys, swapped], [{ m: "F9" }, null]);
  assert.deepEqual(["F9", "m", "a", "ArrowUp"].map((k) => action(keys, k)), ["m", "", "a", "ArrowUp"]);
});
test("a key in use swaps, and swapping back leaves the defaults", () => {
  const { keys, swapped } = assign({}, "a", "d");
  assert.equal(swapped, "d");
  assert.deepEqual([action(keys, "d"), action(keys, "a")], ["a", "d"]);
  assert.deepEqual(assign(keys, "a", "a").keys, {});
});
test("three moves in a row: every action keeps exactly one key", () => {
  let k = assign({}, "m", "a").keys;
  k = assign(k, "d", "a").keys;
  assert.deepEqual(["a", "d", "m"].map((x) => action(k, x)), ["d", "m", "a"]);
});
test("the bigger size answers with and without Shift, until it moves", () => {
  assert.equal(action({}, "Ctrl+="), "Ctrl++");
  assert.equal(action({ "Ctrl++": "F2" }, "Ctrl+="), "");
  assert.equal(action({ m: "Ctrl+=" }, "Ctrl+="), "m");
});
test("combinations are read, modifiers alone and dead keys are not", () => {
  assert.deepEqual([pressed(ev("j", { ctrlKey: true, altKey: true })), pressed(ev("é")), pressed(ev("Shift")), pressed(ev("Dead"))], ["Ctrl+Alt+j", "é", "", ""]);
  assert.equal(pressed(ev("#", { ctrlKey: true, altKey: true, getModifierState: () => true })), "#");
});
test("keys that move, answer or leave cannot be taken", () => {
  for (const k of ["Escape", "Enter", " ", "Tab", "ArrowUp", "5", "Ctrl+Enter", ""]) assert.equal(allowed(k), false, k);
  for (const k of ["v", "0", "F9", "Ctrl+j", "+"]) assert.equal(allowed(k), true, k);
});
test("malformed storage gives the defaults", () => {
  for (const raw of [null, "", "{", "3", "[]", '"x"', '{"m":5,"q":"v","a":"Enter","d":"d"}']) assert.deepEqual(parseKeys(raw), {});
  assert.deepEqual(parseKeys('{"m":"v"}'), { m: "v" });
});
