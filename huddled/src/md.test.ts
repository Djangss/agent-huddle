import { test } from "node:test";
import assert from "node:assert/strict";
import { isPath, links, md, mdCacheSize, MD_CACHE_MAX, readable, shellCmd } from "./md.ts";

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
  assert.equal(h.replace(/<div class="code">(?:<button.*?<\/button>)+(.*)<\/div>/, "$1"), "<pre><code>&lt;b&gt;**x**&lt;/b&gt;</code></pre>");
});
test("lists and paragraphs", () => {
  assert.equal(md("one\n\n- a\n- b"), "<p>one</p><ul><li>a</li><li>b</li></ul>");
});
test("quotes in text cannot break out of attributes", () => assert.ok(!md('"><svg onload=1>').includes("<svg")));
test("italic, but not a lone star or a word*with*stars", () => {
  assert.equal(md("*a* b"), "<p><i>a</i> b</p>");
  assert.equal(md("2 * 3 * 4"), "<p>2 * 3 * 4</p>");
});
test("bold label in a list item", () => {
  assert.equal(md("- **Objectif :** installer"), "<ul><li><b>Objectif :</b> installer</li></ul>");
});
test("numbered and star lists", () => {
  assert.equal(md("1. a\n2. b"), "<ol><li>a</li><li>b</li></ol>");
  assert.equal(md("* a\n* b"), "<ul><li>a</li><li>b</li></ul>");
});
test("a numbered list goes on after a blank line, a paragraph or a code block", () => {
  assert.equal(md("1. a\n\n2. b"), '<ol><li>a</li></ol><ol start="2"><li>b</li></ol>');
  assert.match(md("1. a\n```\nx\n```\n2. b\n3. c"), /<ol start="2"><li>b<\/li><li>c<\/li><\/ol>$/);
  assert.equal(md("1. a\n2. b"), "<ol><li>a</li><li>b</li></ol>");
  assert.equal(md("3. a\n\n- b"), '<ol start="3"><li>a</li></ol><ul><li>b</li></ul>');
});
test("heading", () => assert.equal(md("## Plan\ntext"), "<p><b>Plan</b></p><p>text</p>"));
test("table with header", () => {
  assert.equal(md("| a | b |\n|---|:-:|\n| 1 | **2** |"), "<table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td><b>2</b></td></tr></table>");
});
test("table cells stay escaped", () => assert.ok(!md("| <img src=x> |").includes("<img")));
test("plain strips markers", async () => {
  const { plain } = await import("./md.ts");
  assert.equal(plain("- **Fait :** merge `abc` *ok*"), "Fait : merge abc ok");
});
test("bold around inline code", () => assert.equal(md("**2. Menu `⋯` coupé**"), "<p><b>2. Menu <code>⋯</code> coupé</b></p>"));
test("stars inside code stay literal", () => assert.equal(md("`a*b*c` **x**"), "<p><code>a*b*c</code> <b>x</b></p>"));
test("indented items are sub-items", () => {
  assert.equal(md("- top\n  - sub\n- next"), '<ul><li>top</li><li class="sub">sub</li><li>next</li></ul>');
});
test("marker characters in the text are dropped", () => assert.equal(md("a\u00000\u0000b"), "<p>a0b</p>"));

test("md caches by text and stays bounded", () => {
  const a = md("**hi**");
  for (let i = 0; i < 200; i++) md(`line ${i}`);
  assert.ok(mdCacheSize() <= MD_CACHE_MAX);
  assert.equal(md("**hi**"), a);
});

test("one-line blocks get Run, longer ones only Copy; shellCmd drops the prompt sign", () => {
  assert.match(md("```\nls -la\n```"), /class="run go".*class="run"/);
  assert.doesNotMatch(md("```\na\nb\n```"), /class="run"/);
  assert.equal(shellCmd("! sudo dmidecode -t memory"), "sudo dmidecode -t memory");
  assert.equal(shellCmd("$ ls"), "ls");
  assert.equal(shellCmd("echo $HOME"), "echo $HOME");
});

test("links: HTTP(S) links and markdown labels leave punctuation outside", () => {
  assert.deepEqual(links("Review https://github.com/o/r/pull/7."), [{ text: "Review " }, { text: "https://github.com/o/r/pull/7", url: "https://github.com/o/r/pull/7" }, { text: "." }]);
  assert.deepEqual(links("Open [PR #7](https://x.dev/p?a=1) then http://y.dev"), [{ text: "Open " }, { text: "PR #7", url: "https://x.dev/p?a=1" }, { text: " then " }, { text: "http://y.dev", url: "http://y.dev" }]);
  assert.deepEqual(links("no link"), [{ text: "no link" }]);
});

test("file paths in code spans", () => {
  for (const p of ["src/main.rs", "src/main.rs:42", "/home/me/out.png", "~/notes/a.md", "README.md", "./x/y.ts", "docs/demo.mp4"]) assert.ok(isPath(p), p);
  for (const p of ["make install", "foo()", "src/", "a.b()", "--flag", "v1", "x = 1", "https://a.io/b"]) assert.ok(!isPath(p), p);
  assert.match(md("see `src/a.rs`"), /<code class="path">src\/a.rs<\/code>/);
  assert.match(md("run `make`"), /<code>make<\/code>/);
});

test("readable: UTF-8 text only", () => {
  assert.equal(readable(new TextEncoder().encode("# Été\n")), "# Été\n");
  assert.equal(readable(new Uint8Array([0x50, 0x4b, 0, 1])), null); // NUL: binary
  assert.equal(readable(new Uint8Array([0xff, 0xd8, 0xff])), null); // not UTF-8
});

test("HTTP(S) links in agent text become links; nothing else does", () => {
  const a = (u: string, l = u) => `<a class="link" href="${u}" title="${u}" target="_blank" rel="noopener noreferrer">${l}</a>`;
  const preview = "http://192.0.2.1:8765/";
  assert.equal(md("**[Maquette](" + preview + ")**"), `<p><b>${a(preview, "Maquette")}</b></p>`);
  assert.equal(md(preview + "\nSuite"), `<p>${a(preview)}<br>Suite</p>`);
  assert.equal(md("`" + preview + "`"), `<p><code>${preview}</code></p>`);
  assert.deepEqual(links("[Preview](" + preview + ")"), [{ text: "Preview", url: preview }]);
  assert.equal(md("See https://github.com/o/r/pull/4."), `<p>See ${a("https://github.com/o/r/pull/4")}.</p>`);
  assert.equal(md("[the PR](https://x.dev/a_b*c*) now"), `<p>${a("https://x.dev/a_b*c*", "the PR")} now</p>`);
  assert.equal(md("q https://x.dev/?a=1&b=2, ok"), `<p>q ${a("https://x.dev/?a=1&amp;b=2")}, ok</p>`);
  assert.equal(md("(https://x.dev/p)"), `<p>(${a("https://x.dev/p")})</p>`);
  assert.equal(md('"https://x.dev/<script>"'), `<p>&quot;${a("https://x.dev/")}&lt;script&gt;&quot;</p>`);
  assert.equal(md("`https://x.dev` file:///tmp/a javascript:alert(1)"), "<p><code>https://x.dev</code> file:///tmp/a javascript:alert(1)</p>");
  assert.equal(md("**https://x.dev/a**"), `<p><b>${a("https://x.dev/a")}</b></p>`);
});
