import { test } from "node:test";
import assert from "node:assert/strict";
import { canMic } from "./voice.ts";

const t = (o: object) => ({ voice: null, tmux_pane: null, term_program: null, ...o });
test("voice agents always get Talk", () => {
  assert.equal(canMic(false, t({ voice: "claude" })), true);
});
test("terminal mic needs a tool and a pane or vscode", () => {
  assert.deepEqual([t({ tmux_pane: "%1" }), t({ term_program: "vscode" }), t({ term_program: "konsole" }), t({})].map((s) => canMic(true, s)), [true, true, false, false]);
  assert.equal(canMic(false, t({ tmux_pane: "%1" })), false);
});
