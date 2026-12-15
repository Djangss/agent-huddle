import { test } from "node:test";
import assert from "node:assert/strict";
import type { State } from "./types.ts";
import { activity, cue, fidgetDelay, mood, motion, oldestNeed, reaction, settled, sleepAfter, slow } from "./mood.ts";

const s = (labels: string[], ctx_pct: number | null = null) => ({ chips: labels.map((label) => ({ icon: "", label, tone: "", family: "status" as const, url: null })), ctx_pct });

test("mood priority and thresholds", () => {
  assert.equal(mood(s(["Risky", "Loop · Bash"])), "scared");
  assert.equal(mood(s(["Loop · Bash"])), "mad");
  assert.equal(mood(s(["Failures ×3"])), "mad");
  assert.equal(mood(s(["Failures ×2"])), "unsure");
  assert.equal(mood(s(["Compacting"])), "sick");
  assert.equal(mood(s([], 81)), "sick");
  assert.equal(mood(s([], 80)), null);
  assert.equal(mood(s(["Tests pass"])), null);
});

test("cue", () => {
  assert.equal(cue(s(["Tests pass"])), "smug");
  assert.equal(cue(s(["Tests pass", "PR #4"])), "wink");
  assert.equal(cue(s(["Pushed"])), "wink");
  assert.equal(cue(s([])), null);
});

test("motion budget per state", () => {
  assert.equal(motion("working"), "full");
  assert.equal(motion("waiting"), "full");
  for (const st of ["done", "idle", "ended", "error"] as const) assert.equal(motion(st), "blink");
});

test("stalled is unsure, below risky, loop and failures, above compacting", () => {
  assert.equal(mood(s(["Stalled"])), "unsure");
  assert.equal(mood(s(["Stalled", "Risky"])), "scared");
  assert.equal(mood(s(["Stalled", "Loop · Bash"])), "mad");
  assert.equal(mood(s(["Stalled", "Failures ×3"])), "mad");
  assert.equal(mood(s(["Stalled", "Failures ×1"])), "unsure");
  assert.equal(mood(s(["Stalled", "Compacting"])), "unsure");
  assert.equal(mood(s(["Compacting"])), "sick");
});

test("oldestNeed picks the needs-you session updated longest ago", () => {
  const x = (id: string, family: "need" | "status", updated_at: number) => ({ id, updated_at, chips: [{ icon: "", label: "", tone: "", family, url: null }] });
  assert.equal(oldestNeed([x("a", "status", 1), x("b", "need", 50), x("c", "need", 10)]), "c");
  assert.equal(oldestNeed([x("a", "status", 1)]), null);
});

test("settled only on the busy to calm transition", () => {
  const v = (...st: State[]) => st.map((state) => ({ state }));
  assert.equal(settled(v("working", "idle"), v("done", "idle")), true);
  assert.equal(settled(v("waiting"), v("idle")), true);
  assert.equal(settled(v("working"), v("waiting")), false);
  assert.equal(settled(v("idle"), v("done")), false);
  assert.equal(settled([], v("idle")), false);
});

const step = (tool: string, ok: boolean | null, end: number | null = null) => ({ id: tool, tool, arg: "", desc: "", ok, end, out: [], at: 0 });

test("activity follows the running tool", () => {
  for (const [tool, act] of [["Read", "read"], ["Grep", "search"], ["Glob", "search"], ["Edit", "edit"], ["MultiEdit", "edit"], ["NotebookEdit", "edit"], ["Write", "edit"], ["Bash", "run"], ["WebFetch", "web"], ["WebSearch", "web"], ["Task", "delegate"], ["Agent", "delegate"], ["TodoWrite", "think"]] as const)
    assert.equal(activity({ running: [tool, 0] }), act);
  assert.equal(activity({}), "think");
  assert.equal(activity({ running: null, stopped: true }), "delegate");
  // parallel tools: Read ended and cleared `running`, Bash is still open
  assert.equal(activity({ running: null, steps: [step("Bash", null), step("Read", true)] }), "run");
});

test("a command is slow after 30 s", () => {
  assert.equal(slow({ running: ["Bash", 100] }, 130), false);
  assert.equal(slow({ running: ["Bash", 100] }, 131), true);
  assert.equal(slow({ running: ["Read", 100] }, 500), false);
  assert.equal(slow({}, 500), false);
});

const out = (o = {}) => ({ fails: 0, tests: null, pushed: false, pr_url: null, steps: [], ...o });

test("one reaction per new result", () => {
  assert.equal(reaction(undefined, out({ fails: 2, tests: true })), null); // widget opened mid-session
  assert.equal(reaction(out(), out({ fails: 1 })), "flinch");
  assert.equal(reaction(out({ fails: 1 }), out({ fails: 1 })), null);
  assert.equal(reaction(out({ fails: 3, tests: true, pushed: true, steps: [step("Bash", true, 5)] }), out()), null); // new prompt
  assert.equal(reaction(out(), out({ tests: true })), "puff");
  assert.equal(reaction(out(), out({ pushed: true, tests: true })), "launch");
  assert.equal(reaction(out(), out({ pr_url: "https://x/pull/1" })), "launch");
  assert.equal(reaction(out({ steps: [step("Read", null)] }), out({ steps: [step("Read", true, 5)] })), "exhale");
  assert.equal(reaction(out({ steps: [step("Read", null)] }), out({ steps: [step("Read", false, 5)] })), null);
  assert.equal(reaction({}, {}), null);
});

test("drowsy sooner at night", () => {
  for (const h of [23, 0, 6]) assert.equal(sleepAfter(h), 60_000);
  for (const h of [7, 12, 22]) assert.equal(sleepAfter(h), 300_000);
});

test("a fidget every 20 to 60 s", () => {
  assert.deepEqual([fidgetDelay(0), fidgetDelay(1)], [20_000, 60_000]);
});
