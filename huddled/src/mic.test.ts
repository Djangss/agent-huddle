import assert from "node:assert/strict";
import { test } from "node:test";
import { lastWords, spliced } from "./mic.ts";

test("dictated words go in at the cursor and keep what was typed", () => {
  const at = (pre: string, text: string, post: string) => spliced({ pre, text, post });
  assert.deepEqual(at("", "run the tests", ""), ["run the tests", ""]);
  assert.deepEqual(at("Before", "run the tests", "after"), ["Before run the tests", " after"]);
  assert.deepEqual(at("Before ", "run the tests", "\nafter"), ["Before run the tests", "\nafter"]);
  assert.deepEqual(at("Before", "", "after"), ["Before", "after"]); // nothing heard: nothing changes
});

test("a recording without a final text keeps the words heard, and says so", () => {
  assert.deepEqual(lastWords("run the", "Run the tests.", null), ["Run the tests.", null]);
  assert.match(lastWords("run the", "", null)[1]!, /may be missing/);
  assert.equal(lastWords("run the", "", null)[0], "run the");
  assert.deepEqual(lastWords("run the", "", "it closed"), ["run the", "it closed"]);
  assert.match(lastWords("", "", null)[1]!, /Nothing heard/);
});
