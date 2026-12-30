import assert from "node:assert/strict";
import { test } from "node:test";
import { spliced } from "./mic.ts";
import { isPic, joined, split } from "./pics.ts";

const a = "/home/u/.cache/agent-huddle/paste/paste-1767090000-012345678.png", b = a.replace("png", "jpg");

test("a draft splits into words and images, and joins back", () => {
  for (const [text, pics] of [["", [a]], ["look", [a, b]], ["look ", [a]], ["two\nlines\n", [b]], ["no image", []], ["", []]] as [string, string[]][]) {
    assert.deepEqual(split(joined(text, pics)), { text, pics }, JSON.stringify(text));
  }
  assert.equal(joined("look", [a, b]), `look ${a} ${b}`);
});

test("only images Huddle saved, at the end, become thumbnails", () => {
  for (const t of [`${a} is wrong`, "/home/u/shot.png", `see ${a}.txt`, "/x/agent-huddle/paste/../../secret.png", `x${a.slice(1)}`]) assert.deepEqual(split(t), { text: t, pics: [] }, t);
  assert.ok(isPic(a) && !isPic(`${a} ${b}`) && !isPic("/home/u/shot.png"));
});

test("dictated words go before the images", () => {
  for (const [pre, want] of [["", "there"], ["hi", "hi there"]]) assert.deepEqual(split(spliced({ pre, post: ` ${a}`, text: "there" }).join("")), { text: want, pics: [a] });
  assert.deepEqual(split(` ${a}`), { text: "", pics: [a] }); // nothing heard yet
});
