import { test } from "node:test";
import assert from "node:assert/strict";
import { allow } from "./pop.ts";

test("a burst of 10 plays 3 pops, then the window reopens", () => {
  const st: number[] = [];
  assert.equal([...Array(10)].filter((_, i) => allow(st, i * 10, 3, 1000)).length, 3);
  assert.equal(allow(st, 1100, 3, 1000), true);
});
