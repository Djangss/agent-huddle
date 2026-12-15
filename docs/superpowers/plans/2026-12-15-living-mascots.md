# Living Mascots Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Each mascot moves according to what its agent does, what the user gives it, what comes out and what happens around it.

**Architecture:** Pure rules in `mood.ts` turn a session into an activity, a one-shot reaction and a character. `Mascot.svelte` turns those into CSS classes and gaze targets. Loops animate `.w` (`translate`, `scale`, `rotate`); one-shots animate `.m` (`transform`), so both can play together.

**Tech Stack:** Svelte 5, TypeScript, CSS, blobatar 2.7.0, `node:test`.

**Spec:** `docs/superpowers/specs/2026-12-15-living-mascots-design.md`

## Global Constraints

- Branch `147-living-mascots`, worktree `~/Project/agent-huddle-147`. Run `pnpm install --frozen-lockfile` in `huddled/` first.
- No new dependency. No Rust change. No props, sounds, new faces or settings.
- Reduced motion, hidden widget and game mode (`quiet()` in `pop.ts`): nothing new moves.
- Mascots under 24 px (`live === false`) stay static and start no timer.
- Priority: needs-you, one-shot reaction, user input, activity, fidget.
- `perf-sim` total rises by 1 point at most.
- Widget check, from `huddled/`: `node --experimental-strip-types --test src/*.test.ts && pnpm check && pnpm build`. Expected: all tests pass, 0 errors.

## Review Focus

- Opening the widget mid-session with old failures or passed tests: no reaction replays (Task 3).
- A new prompt resets `fails` to 0 and `tests` to null: no flinch, no puff (Task 3).
- Parallel tools, where one ends and clears `running`: the mascot keeps the activity of the one still open (Task 2).
- Sessions saved before this version, without `running` or `steps`: falls back to `think`, no crash (Task 2).
- Reply field closed while it holds text: the mascot stops leaning in (Task 4).

---

### Task 1: Project header always shown

Requested separately by the user, so it gets its own commit.

**Files:** Modify `huddled/src/App.svelte` (90, 92, 366, 379), `huddled/src/app.css` (59, 92)

- [ ] **Step 1:** Delete `multi`. `shut` becomes `(key: string) => folded.includes(key)`. Unwrap the header from `{#if multi}`. Delete the "Others" line and both `.zone-label` CSS rules.
- [ ] **Step 2:** Run the widget check. `grep -rnE "multi\b|zone-label" src/App.svelte src/app.css` prints nothing.
- [ ] **Step 3:** Commit `feat: show the project header with a single project`.

### Task 2: Activity movements and character

**Files:** Modify `huddled/src/types.ts`, `mood.ts`, `Mascot.svelte`. Test `mood.test.ts`

**Interfaces, produced:**
- `Session` gains optional `running?: [string, number] | null`, `stopped?: boolean`, `fails?: number`, `fail_run?: number`, `tests?: boolean | null`, `pushed?: boolean`.
- `type Act = "read" | "search" | "edit" | "run" | "web" | "delegate" | "think"`
- `activity(s: Pick<Session, "running" | "stopped"> & { steps?: Session["steps"] }): Act`
- `slow(s: Pick<Session, "running">, now: number): boolean`, `now` in unix seconds
- `character(id: string): { tempo: number; amp: number }`

- [ ] **Step 1:** Write the failing tests:

```ts
const step = (tool: string, ok: boolean | null) => ({ id: tool, tool, arg: "", desc: "", ok, end: null, out: [], at: 0 });
test("activity follows the running tool", () => {
  for (const [tool, act] of [["Read", "read"], ["Grep", "search"], ["Glob", "search"], ["Edit", "edit"], ["MultiEdit", "edit"], ["NotebookEdit", "edit"], ["Write", "edit"], ["Bash", "run"], ["WebFetch", "web"], ["WebSearch", "web"], ["Task", "delegate"], ["Agent", "delegate"], ["TodoWrite", "think"]] as const)
    assert.equal(activity({ running: [tool, 0] }), act);
  assert.equal(activity({}), "think");
  assert.equal(activity({ running: null, stopped: true }), "delegate");
  assert.equal(activity({ running: null, steps: [step("Bash", null), step("Read", true)] }), "run");
});
test("a command is slow after 30 s", () => {
  assert.equal(slow({ running: ["Bash", 100] }, 130), false);
  assert.equal(slow({ running: ["Bash", 100] }, 131), true);
  assert.equal(slow({ running: ["Read", 100] }, 500), false);
});
test("character is fixed per id and within range", () => {
  assert.deepEqual(character("a"), character("a"));
  assert.notDeepEqual(character("a"), character("b"));
  for (let i = 0; i < 200; i++) {
    const { tempo, amp } = character(`id-${i}`);
    assert.ok(tempo >= 0.85 && tempo <= 1.15 && amp >= 0.8 && amp <= 1.2);
  }
});
```

- [ ] **Step 2:** Run them. Expected: FAIL, missing exports.
- [ ] **Step 3:** Implement the three functions. Order in `activity`: `running`, else the last step with `ok === null`, else `stopped`, else think.
- [ ] **Step 4:** In `Mascot.svelte`, when `live && st === "working"`, set class `act-<activity>`, held at least 1.5 s; the newest wins after that. Set `--tempo` and `--amp` on `.m`. One timeout set from `running[1]` adds class `slow` at 31 s.
- [ ] **Step 5:** Write one loop per activity on `.w`. Durations are divided by `--tempo`, distances multiplied by `--amp`:

| Act | Body | Eyes (`lookAt` a point near the mascot) |
|---|---|---|
| read | 5° forward lean, slow breath 2.4 s | left to right in 3 stops, 700 ms each |
| search | leans 6° left then right, 1.8 s | same side as the lean |
| edit | 3 taps of 5 % down, then a pause, 1.2 s | down |
| run | 7 % bounce, 0.7 s; `slow`: 1.4 s | idle glance |
| web | held 8 % up, 4 % float, 3 s | up |
| delegate | 3° lean, breath 2 s | down |
| think | 4° sway, 3.6 s | a random point every 2 to 4 s |

The eye timer runs only while working, with no needs-you card to look at and `quiet()` false. It is cleared on every change and on destroy.

- [ ] **Step 6:** Run the widget check, then commit `feat: mascots move by activity, each with its own tempo (#147)`.

### Task 3: Output reactions

**Files:** Modify `mood.ts`, `Mascot.svelte`. Test `mood.test.ts`

**Interfaces, produced:** `type Out = Pick<Session, "fails" | "tests" | "pushed" | "pr" | "steps">`, `type Shot = "flinch" | "launch" | "puff" | "exhale"`, `reaction(prev: Out | undefined, next: Out): Shot | null`

- [ ] **Step 1:** Write the failing tests:

```ts
const out = (o = {}) => ({ fails: 0, tests: null, pushed: false, pr: null, steps: [], ...o });
test("one reaction per new result", () => {
  assert.equal(reaction(undefined, out({ fails: 2, tests: true })), null);
  assert.equal(reaction(out(), out({ fails: 1 })), "flinch");
  assert.equal(reaction(out({ fails: 1 }), out({ fails: 1 })), null);
  assert.equal(reaction(out({ fails: 3, tests: true, pushed: true }), out()), null);
  assert.equal(reaction(out(), out({ tests: true })), "puff");
  assert.equal(reaction(out(), out({ pushed: true, tests: true })), "launch");
  assert.equal(reaction(out({ steps: [step("Read", null)] }), out({ steps: [step("Read", true)] })), "exhale");
});
```

- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. Order: flinch, launch, puff, exhale. Launch also fires when `pr` goes from null to set. Exhale: the count of steps with `ok === true` grew.
- [ ] **Step 4:** Replace the subtitle nod with `reaction`. Keep its 2 s limit for `exhale` only. Keyframes on `.m`: flinch 350 ms (back 8 %, squash), launch 700 ms (crouch, jump 50 %), puff 800 ms (grow 12 %, hold), exhale 350 ms (sink 4 %).
- [ ] **Step 5:** While `mood(s) === "mad"` and the agent works, play `tremble` (400 ms, 2 % side to side) every 4 s.
- [ ] **Step 6:** Run the widget check, then commit `feat: mascots react to results (#147)`.

### Task 4: Input reactions

**Files:** Modify `ui.svelte.ts`, `Reply.svelte`, `Mascot.svelte`

**Interfaces, produced:** `ui.typing: string | null` (session id), `ui.fed: { id: string; seq: number }` (initially `{ id: "", seq: 0 }`)

- [ ] **Step 1:** In `Reply.svelte`, set `ui.typing = s.id` while the field is focused and not empty. Clear it on blur, when emptied and on destroy, only if it still holds this id. `insert()` raises `ui.fed`, which covers drop, paste and the web picker.
- [ ] **Step 2:** In `Mascot.svelte`: typing leans in 6° and looks at the focused element; `ui.rec === id` tilts 10° until it stops; `ui.fed` plays `swallow` (700 ms: stretch 15 %, squash, settle). Compare `seq` with its value at mount, as `seenRest` does.
- [ ] **Step 3:** Flash `Sent` or `Queued` plays `gulp` (600 ms) instead of `pet()`. Other answers keep the heart, `Denied` keeps the slump.
- [ ] **Step 4:** Run the widget check, then commit `feat: mascots react to typing, sending, dictation and files (#147)`.

### Task 5: Surroundings and idle life

**Files:** Modify `mood.ts`, `ui.svelte.ts`, `Mascot.svelte`. Test `mood.test.ts`

**Interfaces, produced:** `sleepAfter(hour: number): number` (ms), `fidgetDelay(r: number): number` (ms, `r` from 0 to 1), `ui.glance: string | null` (session id)

- [ ] **Step 1:** Write the failing tests:

```ts
test("drowsy sooner at night, fidget every 20 to 60 s", () => {
  for (const h of [23, 0, 6]) assert.equal(sleepAfter(h), 60_000);
  for (const h of [7, 12, 22]) assert.equal(sleepAfter(h), 300_000);
  assert.deepEqual([fidgetDelay(0), fidgetDelay(1)], [20_000, 60_000]);
});
```

- [ ] **Step 2:** Run them. Expected: FAIL. Implement both, then use `sleepAfter` for the existing sleep timer.
- [ ] **Step 3:** Fidget: while idle or done, not asleep and `live`, one timeout plays `stretch`, `wiggle` (500 ms) or a 1 s look to one side, then sets the next. Skip the turn when `quiet()` or when a reaction is playing.
- [ ] **Step 4:** Glance: a mascot with `s` that flinches or becomes done sets `ui.glance = id` for 1 s. The others look at its `[data-sid]` card, unless `ui.attn` is set.
- [ ] **Step 5:** `ctx_pct > 80`: class `heavy` multiplies loop durations by 1.4 and distances by 0.7.
- [ ] **Step 6:** Run the widget check, then commit `feat: mascots notice each other, the hour and a full context (#147)`.

### Task 6: Proof

**Files:** Modify `docs/HOW-IT-WORKS.md` (mascot section)

- [ ] **Step 1:** Run `scripts/perf-sim` (detail closed) on `origin/main` and on this branch, 30 s each. If the total rises by more than 1 point, remove the eye moves of read, search and think, then measure again.
- [ ] **Step 2:** Run the widget with `huddle-sim`. Check that read, edit and run differ with the text hidden, that two agents are out of step, and that reduced motion stops everything.
- [ ] **Step 3:** Describe the activities, reactions and limits in `HOW-IT-WORKS.md`. Run `make test`. Commit, push, and open a PR with `Closes #147` and the CPU figures.
