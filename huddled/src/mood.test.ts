import { test } from "node:test";
import assert from "node:assert/strict";
import { cue, mood, motion } from "./mood.ts";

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
