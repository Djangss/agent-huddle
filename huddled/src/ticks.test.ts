import { test } from "node:test";
import assert from "node:assert/strict";
import { isCommand, verdict, withTicks } from "./ticks.ts";

const line = verdict(["a", "b", "c"], [true, false, true]);

test("verdict names both sides, none for an empty one", () => {
  assert.equal(line, "verified: a, c; not done: b");
  assert.equal(verdict(["a"], [true]), "verified: a; not done: none");
  assert.equal(verdict(["a"], []), "verified: none; not done: a");
});

test("ticks go in front of the text, or alone", () => {
  assert.equal(withTicks(line, "ship it\nplease"), `${line}\n\nship it\nplease`);
  assert.equal(withTicks(line, "  "), line);
  assert.equal(withTicks("", "hi"), "hi");
});

test("a command goes alone, a pasted path does not count as one", () => {
  for (const c of ["/clear", " /model opus", "/caveman:caveman"]) assert.equal(withTicks(line, c), c);
  assert.equal(isCommand("/tmp/shot.png look"), false);
  assert.equal(withTicks(line, "/tmp/shot.png look"), `${line}\n\n/tmp/shot.png look`);
});
