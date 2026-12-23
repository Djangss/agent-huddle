import { test } from "node:test";
import assert from "node:assert/strict";
import { ciWord, detailView, distinct, pickSub, recap, reviewWord, sentence, splitTodo } from "./detail.ts";
import type { Session, Sub } from "./types.ts";

const mk = (over: Partial<Session>): Session =>
  ({ id: "a", dir: "d", cwd: "/d", ended_at: null, voice: null, task: null, subtitle: "sub", progress_label: "", done: 0, total: 0, state: "done", question: null, todo: [], pending: null, chips: [], todos: [], output: [], steps: [], subs: [], exchanges: [], issue: null, pr: null, ctx_pct: null, ctx_exact_at: null, mode: "default", model: null, effort: null, tmux_pane: "%1", term_program: null, ...over }) as Session;
const sub = (id: string): Sub => ({ id, kind: "Explore", desc: "d", background: false, started_at: 1, ended_at: null, tool: "", tools: 0, output: [], result: "" });
const ex = [{ prompt: "p1", reply: "r1", at: 1 }, { prompt: "p2", reply: "r2", at: 2 }];

test("waiting with exchanges: context is the last reply", () => {
  const v = detailView(mk({ state: "waiting", exchanges: ex }));
  assert.equal(v.bubble, "request");
  assert.equal(v.context, "r2");
});
test("waiting, no exchanges: context is the subtitle", () => assert.equal(detailView(mk({ state: "waiting" })).context, "sub"));
test("working: step with the subtitle, and a Reply that queues", () => {
  const v = detailView(mk({ state: "working", exchanges: ex }));
  assert.deepEqual([v.bubble, v.text, v.reply], ["step", "sub", true]);
});
test("done with a reply", () => {
  const v = detailView(mk({ exchanges: ex }));
  assert.deepEqual([v.bubble, v.text, v.context, v.reply], ["reply", "r2", "sub", true]);
});
test("done, no exchanges: never empty", () => {
  const v = detailView(mk({}));
  assert.deepEqual([v.bubble, v.text], ["step", "sub"]);
});
test("error behaves like done", () => {
  const v = detailView(mk({ state: "error", exchanges: ex }));
  assert.deepEqual([v.bubble, v.text, v.reply], ["reply", "r2", true]);
});
test("ended: no Reply", () => assert.equal(detailView(mk({ state: "ended", exchanges: ex })).reply, false));
test("voice agent, waiting", () => {
  const v = detailView(mk({ state: "waiting", voice: "v" }));
  assert.deepEqual([v.voice, v.bubble], [true, "request"]);
});
test("pickSub falls back when the subagent is gone", () => {
  const s = mk({ subs: [sub("a")] });
  assert.equal(pickSub(s, "a")?.id, "a");
  assert.equal(pickSub(s, "b"), null);
  assert.equal(pickSub(s, null), null);
});

test("splitTodo: last real block, fences and inline code skipped", () => {
  assert.deepEqual(splitTodo("a\n<huddle-todo>\n- x\n</huddle-todo>\nb"), ["a\n", "\nb"]);
  assert.deepEqual(splitTodo("<huddle-todo>- 1</huddle-todo> mid <huddle-todo>- 2</huddle-todo>!"), ["<huddle-todo>- 1</huddle-todo> mid ", "!"]);
  assert.deepEqual(splitTodo("x<huddle-todo>- r</huddle-todo>\n```\n<huddle-todo>- f</huddle-todo>\n```"), ["x", "\n```\n<huddle-todo>- f</huddle-todo>\n```"]);
  assert.equal(splitTodo("use `<huddle-todo>- x</huddle-todo>`"), null);
  assert.equal(splitTodo("plain"), null);
});

test("recap: sentences, repeats merged, failures marked, edited files on one line", () => {
  const st = (tool: string, arg: string, desc: string, ok: boolean | null = true) => ({ id: arg, tool, arg, desc, ok, end: null, out: [], at: 0 });
  const r = recap([st("Bash", "a", "Run tests", false), st("Bash", "b", "Run tests"), st("Bash", "c", "Run tests"), st("Edit", "x.rs", ""), st("Write", "x.rs", ""), st("Read", "y.rs", "")]);
  assert.deepEqual(r, ["✗ Run tests", "Run tests", "Edited x.rs"]);
});

test("CI in words, with the failed checks", () => {
  assert.equal(ciWord({ ci: "", failed: [] }), "");
  assert.equal(ciWord({ ci: "running", failed: [] }), "CI running");
  assert.equal(ciWord({ ci: "failed", failed: ["test", "lint"] }), "CI failed: test, lint");
  assert.equal(ciWord({ ci: "failed", failed: [] }), "CI failed");
});

test("review in words", () => {
  assert.equal(reviewWord({ threads: 0, changes: false }), "");
  assert.equal(reviewWord({ threads: 1, changes: false }), "1 review thread");
  assert.equal(reviewWord({ threads: 3, changes: true }), "3 review threads, changes requested");
});

test("a bubble says a whole first sentence, or nothing", () => {
  assert.equal(sentence("Done. Tests pass."), "Done.");
  assert.equal(sentence("Keep the block? Or drop it."), "Keep the block?");
  assert.equal(sentence("v1.2 is out and works"), "v1.2 is out and works"); // a dot inside a word is no end
  assert.equal(sentence("x".repeat(200)), ""); // too long: not cut, left out
});

test("distinct: the same key twice becomes two keys, and a key stays the same when the list grows", () => {
  assert.deepEqual(distinct(["a", "b", "a"]), ["1:a", "1:b", "2:a"]);
  assert.equal(new Set(distinct(["a", "a", "2:a", "1:a"])).size, 4);
  assert.deepEqual(distinct(["a", "b", "a", "c"]).slice(0, 3), distinct(["a", "b", "a"]));
});
