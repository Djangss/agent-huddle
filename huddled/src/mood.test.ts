import { test } from "node:test";
import assert from "node:assert/strict";
import type { State } from "./types.ts";
import { cue, mood, motion, oldestNeed, settled } from "./mood.ts";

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
