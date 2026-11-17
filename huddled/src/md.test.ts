import { test } from "node:test";
import assert from "node:assert/strict";
import { md } from "./md.ts";

test("script tags are shown as text", () => {
  const h = md("<script>alert(1)</script>");
  assert.ok(h.includes("&lt;script&gt;") && !h.includes("<script"));
});
test("img onerror is not an element", () => {
  const h = md('<img src=x onerror=alert(1)>');
  assert.ok(!h.includes("<img") && h.includes("&lt;img"));
});
test("bold and inline code", () => assert.equal(md("**a** `b`"), "<p><b>a</b> <code>b</code></p>"));
test("fenced code is escaped and not formatted", () => {
  const h = md("```\n<b>**x**</b>\n```");
  assert.equal(h, "<pre><code>&lt;b&gt;**x**&lt;/b&gt;</code></pre>");
});
test("lists and paragraphs", () => {
  assert.equal(md("one\n\n- a\n- b"), "<p>one</p><ul><li>a</li><li>b</li></ul>");
});
test("quotes in text cannot break out of attributes", () => assert.ok(!md('"><svg onload=1>').includes("<svg")));
