import assert from "node:assert/strict";
import { test } from "node:test";
import { spliced } from "./mic.ts";

test("dictated words go in at the cursor and keep what was typed", () => {
  const at = (pre: string, text: string, post: string) => spliced({ pre, text, post });
  assert.deepEqual(at("", "run the tests", ""), ["run the tests", ""]);
  assert.deepEqual(at("Before", "run the tests", "after"), ["Before run the tests", " after"]);
  assert.deepEqual(at("Before ", "run the tests", "\nafter"), ["Before run the tests", "\nafter"]);
  assert.deepEqual(at("Before", "", "after"), ["Before", "after"]); // nothing heard: nothing changes
});
