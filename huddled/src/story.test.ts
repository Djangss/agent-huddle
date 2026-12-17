import { test } from "node:test";
import assert from "node:assert/strict";
import { chapter, handBack, kinds, merge, stages, subFor } from "./story.ts";
import { age, first, gist, look, nextNeed, unread } from "./inbox.ts";
import type { Act, Session, Turn } from "./types.ts";

const act = (tool: string, arg = "", x: Partial<Act> = {}): Act => ({ tool, arg, desc: "", ok: true, test: false, add: 0, del: 0, at: 1, ...x });
const turn = (...acts: Act[]): Turn => ({ prompt: "p", reply: null, at: 1, end: null, acts, cut: 0 });
const base = { issue: null, pr: null, pr_watch: { view: null, auto: false }, pending: null, state: "done" } as any;

test("steps of one kind share a line until a check", () => {
  const evs = chapter(turn(
    act("Read", "a.ts"), act("Edit", "a.ts", { add: 2, del: 1 }), act("Read", "b.ts"), act("Edit", "a.ts", { add: 1 }), act("TodoWrite"),
    act("Bash", "pnpm test", { test: true, ok: false }), act("Edit", "c.ts", { add: 1, del: 1 }),
    act("Bash", "pnpm test", { test: true }), act("Bash", "pnpm test", { test: true }),
    act("Bash", "git commit -m x && git push"), act("PR", "", { desc: "CI passed" }),
  ), false);
  assert.deepEqual(evs.map((e) => [e.word, e.text, e.tone]), [
    ["Looked at", "a.ts, b.ts", ""], ["Changed", "a.ts +3 −1", ""], ["Checked", "Tests failed", "bad"], ["Changed", "c.ts +1 −1", ""],
    ["Checked", "Tests passed, 2 runs", "good"], ["Delivered", "Committed, pushed", "good"], ["GitHub", "CI passed", "good"],
  ]);
});

test("a command can be a look, a test and a delivery", () => {
  assert.deepEqual(kinds(act("Bash", "cd /x && git diff main")), ["looked"]);
  assert.deepEqual(kinds(act("Bash", "systemctl restart x")), ["ran"]);
  assert.deepEqual(kinds(act("Bash", "make test && git push", { test: true })), ["checked", "delivered"]);
  assert.deepEqual(kinds(act("Bash", "make test && git push", { test: true, ok: false })), ["checked"]);
});

test("a result nobody saw is not a pass", () => {
  const cut = turn(act("Bash", "pnpm test", { test: true, ok: null })), piped = turn(act("Bash", "pnpm test | tail", { test: true, unsure: true }));
  assert.deepEqual([cut, piped].map((t) => [chapter(t, false)[0].text, chapter(t, false)[0].tone, stages(base, [t])[0].state]), [["Tests did not finish", "", "old"], ["Tests ran, the result is not known", "", "old"]]);
  assert.equal(chapter(turn(act("Bash", "git push", { ok: null })), false)[0].word, "Ran");
});

test("decisions are yours, open requests wait", () => {
  const ask = turn(act("ExitPlanMode", "", { ok: false }), act("ExitPlanMode"), act("AskUserQuestion", "Redis"), act("AskUserQuestion", "", { ok: null }));
  assert.deepEqual(chapter(ask, true, { kind: "choice", tool: "AskUserQuestion" } as any).map((e) => e.text), ["The plan was not approved", "You approved the plan", "You chose Redis", "A question for you"]);
  assert.equal(chapter(turn(), true, { kind: "risky", tool: "Bash" } as any)[0].text, "Permission for Bash");
});

test("only stages that happened show", () => {
  const names = (s: any, t: Turn[]) => stages({ ...base, ...s }, t).map((x) => `${x.name}:${x.state}`);
  assert.deepEqual(names({}, [turn(act("Read", "a"), act("Bash", "ls"))]), []);
  assert.deepEqual(names({ pending: { kind: "plan" }, state: "waiting" }, [turn()]), ["Plan:now"]);
  const t = act("Bash", "pnpm test", { test: true });
  assert.deepEqual(names({ state: "working" }, [turn(act("Edit", "a"))]), ["Code:now"]);
  assert.deepEqual(names({}, [turn(act("Edit", "a"), t)]), ["Code:done", "Tests:done"]);
  assert.deepEqual(names({}, [turn(act("Edit", "a"), t), turn(act("Edit", "b"))]), ["Code:done", "Tests:old"]);
  const pr = { number: 4, state: "open", title: null, url: null };
  assert.deepEqual(names({ issue: { number: 3 }, pr, pr_watch: { view: { state: "open", ci: "failed", merge: null, block: "CI failed" } } }, []), ["Issue #3:done", "PR #4:done", "CI:bad", "Merge:next"]);
  assert.deepEqual(names({ pr, pr_watch: { view: { state: "merged", ci: "passed", merge: null } } }, []), ["PR #4:done", "CI:done", "Merge:done"]);
});

test("fresh turns replace the same ones", () => {
  const at = (n: number, reply: string | null = null): Turn => ({ ...turn(), at: n, reply });
  assert.deepEqual(merge([at(1), at(2)], [at(2, "x"), at(3)]).map((t) => [t.at, t.reply]), [[1, null], [2, "x"], [3, null]]);
  assert.equal(merge([at(1)], []).length, 1);
});

const s = (id: string, updated_at: number, need = false, x: Partial<Session> = {}) => ({ id, updated_at, chips: need ? [{ family: "need" }] : [], exchanges: [], pending: null, subtitle: "sub", state: "done", total: 0, ...x }) as any as Session;

test("the oldest request opens first, then the next one", () => {
  const l = [s("a", 9), s("b", 5, true), s("c", 3, true)];
  assert.equal(first(l), "c");
  assert.equal(nextNeed(l, "c"), "b");
  assert.equal(nextNeed(l, "b"), "c");
  assert.equal(nextNeed([l[1]], "b"), null);
  assert.equal(nextNeed([l[0]], "a"), null);
  assert.equal(first([s("a", 1), s("d", 4)]), "d");
  assert.equal(first([]), null);
});

test("a new reply is unread until its agent is opened", () => {
  const a = (at: number, reply: string | null) => s("a", 1, false, { exchanges: [{ prompt: "p", reply, at }] });
  assert.equal(unread(a(1, "x"), null), false);
  let seen = look(null, [a(1, "x")], null);
  assert.equal(unread(a(1, "x"), seen), false);
  assert.equal(unread(a(2, null), seen), false);
  assert.equal(unread(a(2, "y"), seen), true);
  seen = look(seen, [a(2, "y")], "a");
  assert.equal(unread(a(2, "y"), seen), false);
  assert.deepEqual(look(seen, [], null), {});
});

test("the second line says what matters", () => {
  assert.equal(gist(s("a", 1, false, { exchanges: [{ prompt: "p", reply: "\n**Done**, `x.ts` fixed.\nMore", at: 1 }] })), "Done, x.ts fixed.");
  assert.equal(gist(s("a", 1, false, { state: "working", total: 5, done: 2 })), "sub · 2 of 5");
  assert.equal(gist(s("a", 1, true, { pending: { kind: "choice", questions: [{ question: "Which?" }] } as any })), "Which?");
  assert.deepEqual([age(100, 130), age(0, 600), age(0, 7200), age(0, 200000)], ["now", "10m", "2h", "2d"]);
});

test("news of another PR is not a stage of this one", () => {
  const stage = (desc: string) => chapter(turn(act("PR", "", { desc })), false)[0].stage;
  assert.deepEqual(["CI passed", "PR merged", "PR #4: CI passed", "PR #4: merged"].map(stage), ["ci", "merge", null, null]);
});

test("each Agent call gets its own line, linked to the subagent it started", () => {
  const evs = chapter(turn(act("Agent", "Benchmark tone curves", { at: 10 }), act("Agent", "Write ACES pass", { at: 11 })), false);
  assert.deepEqual(evs.map((e) => [e.word, e.acts.length]), [["Delegated", 1], ["Delegated", 1]]);
  const sub = (id: string, desc: string, started_at: number) => ({ id, kind: "Explore", desc, background: false, started_at, ended_at: null, tool: "", tools: 0, output: [], result: "" });
  const subs = [sub("old", "Benchmark tone curves", 1), sub("a", "Benchmark tone curves", 12), sub("b", "Write ACES pass for the HDR path", 11), sub("x", "", 11)];
  assert.equal(subFor(evs[0].acts[0], subs)?.id, "a"); // same text, the one started before the call is not it
  assert.equal(subFor(act("Agent", "Write ACES pass…", { at: 11 }), subs)?.id, "b"); // the call's arg is cut
  assert.equal(subFor(act("Agent", "Something else", { at: 11 }), subs), undefined); // an empty desc matches nothing
});

test("a subagent's hand-back is told apart from a user message", () => {
  const p = 'Another Claude session sent a message:\n<agent-message from="a6069">\n[Subagent hand-back] The text below is the final report. The report follows:\n  **Done.**\n    - nested\n</agent-message>\n\nThat "other Claude session"…';
  assert.deepEqual(handBack(p), { id: "a6069", report: "**Done.**\n  - nested" });
  assert.equal(handBack("<agent-message from=\"x\">\nhello from a teammate</agent-message>"), null); // not a hand-back
  assert.equal(handBack("fix the tests"), null);
});
