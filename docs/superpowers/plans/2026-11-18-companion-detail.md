# Companion Detail Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the detail view "the companion talking to you" (big mascot, one speech bubble, one action, the rest folded), and cut idle CPU with mascot animation budgets.

**Architecture:** Pure helpers decide what to show (`mood.ts` for motion, new `detail.ts` for the per-state layout) and are unit-tested with `node --test`; Svelte components only render their output. Mascot animation is throttled with CSS `animation-play-state` on Blobatar's own classes, no library patch.

**Tech Stack:** Svelte 5 (runes), TypeScript, Tauri v2, Blobatar (`@blobatar/svelte`, `blobatar`), `node --experimental-strip-types --test`, `svelte-check`, bash.

**Spec:** `docs/superpowers/specs/2026-11-18-companion-detail-design.md`

## Global Constraints

- Idle CPU target: under 4 % total (huddled + WebKit processes), widget visible, detail open and closed, 4 `huddle-sim` sessions. WebKit RSS stable over 1 h. If missed, report numbers; do not replace Blobatar with static frames.
- Animation budget: waiting = full Blobatar animation; working = full animation at normal rate; done / idle / ended / error = blink only. One-shot reactions (hop, shake, slump, squish, stretch, wave) and hover always play in full.
- `prefers-reduced-motion: reduce` turns every animation off, as today.
- No new daemon data: only existing `Session` fields. No change to tmux usage or to `Reply`'s visibility condition.
- Window size never changes because of content; the detail's middle area scrolls.
- No typewriter effect, no infinite rotation; enter animations use `transform` and `opacity` only.
- Three PRs, one per spec step: PR 1 = Tasks 1-2, PR 2 = Tasks 3-4, PR 3 = Task 5. Each PR carries before/after `perf-sim` numbers.
- Start from `main` after the uncommitted work on branch `transcript-moved` (which touches `Detail.svelte`, `md.ts`, `md.test.ts`) has landed; branch `<issue#>-companion-detail`.
- Full check: `make test` must pass at the end of every task.

## Review Focus

- A very long last reply (thousands of characters, code fences): the bubble scrolls inside a fixed max height; the window does not grow. Test: manual step in Task 5.
- A fresh session with no exchanges yet: the bubble shows the subtitle, never an empty bubble. Test: `detailView` case in Task 4.
- A voice agent that is waiting: the voice form stays and the request still shows. Test: `detailView` case in Task 4.
- A selected subagent that disappears or the session changes state while the detail is open: the bubble falls back to the session's own content. Test: `pickSub` case in Task 5.
- An `error` session: sad face, last reply and Reply field, blink-only motion. Tests: `motion` case in Task 2, `detailView` case in Task 4.

## Note on the summary (plan decision)

The spec asked for a "full reply" toggle when `auto_summary` is on. The daemon already writes the auto-summary's "current state" bullet into the Done session's `subtitle` (`huddled/src-tauri/src/main.rs:640-648`). So the done bubble shows the subtitle as a one-line caption above the last reply. There is no toggle and no new command. The manual Summarize button and its result live in History.

---

### Task 1: Perf scenario script

**Files:**
- Create: `scripts/perf-sim`
- Modify: `README.md` (one line under "Try it without real agents")

**Interfaces:**
- Produces: `scripts/perf-sim [SECONDS]`. It builds nothing, runs `target/debug/huddled` or `target/release/huddled` (whichever is newer) in temp XDG dirs with `HUDDLE_SIM_SOCKET` pointed at its socket, starts `huddle-sim`, waits for the user to press Enter twice (once with the detail closed, once after opening a detail), runs `scripts/perf-idle --pid <pid> SECONDS` at each prompt, then kills both and removes the temp dirs.

- [ ] **Step 1: Write the script.** Copy the temp-XDG isolation pattern from `scripts/record-demo` (`XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `XDG_CONFIG_HOME` under `mktemp -d`, `trap` cleanup). Sound off the same way `record-demo` does. Default `SECONDS=10`.
- [ ] **Step 2: Verify.** Run: `make build && scripts/perf-sim 5`. Expected: two blocks of `perf-idle` output (`total cpu X% over 5s`), no leftover `huddled` or `huddle-sim` process (`pgrep -f huddle-sim` prints nothing), temp dirs gone.
- [ ] **Step 3: Record the baseline.** Run it at 10 s. Paste both `total cpu` lines and the WebKitWebProcess RSS into `docs/superpowers/plans/2026-11-18-companion-detail.md` under a "Measurements" heading at the end (Before).
- [ ] **Step 4: Commit.**

```bash
git add scripts/perf-sim README.md docs/superpowers/plans/2026-11-18-companion-detail.md
git commit -m "perf: perf-sim scenario (dev huddled + huddle-sim, detail closed/open)"
```

### Task 2: Mascot animation budget

**Files:**
- Modify: `huddled/src/mood.ts`, `huddled/src/mood.test.ts`
- Modify: `huddled/src/Mascot.svelte`
- Modify: `huddled/src/StatePill.svelte`

**Interfaces:**
- Produces: `export function motion(st: State): "full" | "blink"` in `mood.ts`.

- [ ] **Step 1: Write the failing test** in `mood.test.ts`:

```ts
test("motion budget per state", () => {
  assert.equal(motion("working"), "full");
  assert.equal(motion("waiting"), "full");
  for (const st of ["done", "idle", "ended", "error"] as const) assert.equal(motion(st), "blink");
});
```

- [ ] **Step 2: Run it.** `cd huddled && node --experimental-strip-types --test src/mood.test.ts`. Expected: FAIL, `motion` is not exported.
- [ ] **Step 3: Implement `motion`** in `mood.ts`.
- [ ] **Step 4: Run it.** Same command. Expected: PASS.
- [ ] **Step 5: Apply it in `Mascot.svelte`.**
  - Add `class:calm={live && motion(st) === "blink" && !anim}` on the root `<span class="m">`.
  - With `.m.calm:not(:hover)`, set `animation-play-state: paused` on Blobatar's `.mo-root`, `.mo-breathe`, `.mo-bob`, `.mo-eyes` and `.mo-eye` (inside `:global(...)`). Keep `.mo-eye > *` running: that is the blink.
  - Separately, pause `.mo-root`'s `mo-shake` loop whenever the current `face` has no shake. Read the shake amount from the expression object exported by `blobatar/expression`: inspect its shape, since shake values are 0, 0.18, 0.35 or 0.55 across expressions. Add `class:still` when it is 0, and give `.m.still :global(.mo-root)` `animation: none`. The root's transitions must keep working.
- [ ] **Step 6: Pulse only while waiting.** In `StatePill.svelte`, the dot's `pulse` animation applies only when the state is `waiting`; other states get a static dot.
- [ ] **Step 7: Verify in a dev run.** Run `scripts/perf-sim 10`, then in the devtools console (or with a temporary `console.log`): `document.getAnimations().filter(a => a.playState === "running").map(a => a.animationName)`. Expected:
  - With every sim session done or idle: only `mo-blink` and `mo-wrap`.
  - With a working session: also `mo-breathe`, `mo-bob` and `mo-saccade`.
- [ ] **Step 8: Measure.** Add the After numbers under "Measurements". If total CPU is 4 % or more, say so in the PR; do not go further.
- [ ] **Step 9: `make test`, then commit.**

```bash
git add huddled/src/mood.ts huddled/src/mood.test.ts huddled/src/Mascot.svelte huddled/src/StatePill.svelte docs/superpowers/plans/2026-11-18-companion-detail.md
git commit -m "perf: mascot animation budget per state, no idle shake loop, pulse only while waiting"
```

### Task 3: Memoized markdown

**Files:**
- Modify: `huddled/src/md.ts`, `huddled/src/md.test.ts`

**Interfaces:**
- Produces: `md(text: string): string` (same signature, now cached), `export const MD_CACHE_MAX = 64`, `export function mdCacheSize(): number`.

- [ ] **Step 1: Write the failing test.**

```ts
test("md caches by text and stays bounded", () => {
  const a = md("**hi**");
  for (let i = 0; i < 200; i++) md(`line ${i}`);
  assert.ok(mdCacheSize() <= MD_CACHE_MAX);
  assert.equal(md("**hi**"), a);
});
```

- [ ] **Step 2: Run it.** `cd huddled && node --experimental-strip-types --test src/md.test.ts`. Expected: FAIL (`mdCacheSize` not exported).
- [ ] **Step 3: Implement.** Rename the current renderer to a private `render`. `md` looks the text up in a `Map<string, string>`. On a miss it renders, stores the result and, above `MD_CACHE_MAX`, deletes the oldest key (`map.keys().next().value`).
- [ ] **Step 4: Run all md tests.** Same command. Expected: PASS, including every existing test.
- [ ] **Step 5: Commit.**

```bash
git add huddled/src/md.ts huddled/src/md.test.ts
git commit -m "perf: memoize md() by text (64 entries)"
```

### Task 4: State-driven detail (A)

**Files:**
- Create: `huddled/src/detail.ts`, `huddled/src/detail.test.ts`
- Modify: `huddled/src/Detail.svelte`

**Interfaces:**
- Consumes: `Session` from `types.ts`.
- Produces:

```ts
export type DetailView = {
  bubble: "request" | "step" | "reply";  // what the main area shows
  context: string | null;                 // waiting: last.reply before the request; done: subtitle caption; else null
  text: string;                           // reply: last.reply; step: subtitle; request: "" (Perm/Ask render it)
  reply: boolean;                         // show the Reply field
  voice: boolean;                         // show the voice form
};
export function detailView(s: Session): DetailView;
```

- [ ] **Step 1: Write the failing tests** in `detail.test.ts`. Build sessions with a small `mk(over: Partial<Session>)` helper filled from one fixture in the test. The cases:
  - **waiting with exchanges** → `bubble: "request"`, `context` = the last exchange's `reply`.
  - **waiting, no exchanges** → `context` = `subtitle`.
  - **working** → `bubble: "step"`, `text` = `subtitle`, `reply: false`.
  - **done with a reply** → `bubble: "reply"`, `text` = the last reply, `context` = `subtitle`, `reply: true`.
    - The session must have `tmux_pane` set, no `pending`, no `voice`.
  - **done, no exchanges** → `bubble: "step"`, `text` = `subtitle`. Never empty text.
  - **error** → same as done.
  - **ended** → `reply: false`.
  - **voice agent, waiting** → `voice: true`, `bubble: "request"`.
- [ ] **Step 2: Run them.** `cd huddled && node --experimental-strip-types --test src/detail.test.ts`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement `detailView`.**
  - `reply` copies today's condition from `Detail.svelte`: `!s.voice && !!s.tmux_pane && !s.pending && (!!s.question || s.state === "idle" || s.state === "done")`, extended to `error`.
  - `ended` never gets the Reply field.
- [ ] **Step 4: Run them.** Expected: PASS.
- [ ] **Step 5: Rewrite the `Detail.svelte` markup from `detailView(s)`.**
  - **Top:** Mascot, title, jump button.
  - **Main area by `bubble`:**
    - `request`: `context` as markdown, then `Perm`, then `Ask`.
    - `step`: `text` plus one line `n/total label` when `s.total`.
    - `reply`: `context` as caption, `text` as markdown, and `Reply` when `reply` is true.
  - **Voice form** when `voice`.
  - **Footer.**
  - **History** (closed by default): previous exchanges, the full task list and the Summarize button with its result. It is mounted only while open: `bind:open` on `<details>` plus `{#if historyOpen}`.
  - **Subagents:** one row each (mini mascot, kind, description, status). Drop the `<pre>` raw output and `openId`.
  - **Removed:** header `Refs` and `Chips`, the progress bar, and the `spin` animations. An in-progress todo gets a static icon.
- [ ] **Step 6: Manual check.** `scripts/perf-sim`, then open a detail per state (the sim cycles states). Expected: each state shows exactly the blocks listed in Step 5. The History content is absent from the DOM while folded (check in devtools).
- [ ] **Step 7: `make test`, then commit.**

```bash
git add huddled/src/detail.ts huddled/src/detail.test.ts huddled/src/Detail.svelte
git commit -m "feat(detail): show only what the current state needs, history folded"
```

### Task 5: Companion staging (C)

**Files:**
- Create: `huddled/src/Ring.svelte`
- Modify: `huddled/src/Detail.svelte`, `huddled/src/detail.ts`, `huddled/src/detail.test.ts`

**Interfaces:**
- Consumes: `detailView` (Task 4), `motion` (Task 2).
- Produces:
  - `Ring.svelte` with props `{ done: number; total: number; size: number }`. It is an SVG circle, `stroke-dashoffset` with a 300 ms transition, and shows `done/total` as text inside.
  - `export function pickSub(s: Session, id: string | null): Sub | null` in `detail.ts`. It returns the matching sub, or `null` when `id` is null or no longer present in `s.subs`.
  - `export const SUBS_SHOWN = 6`.

- [ ] **Step 1: Write the failing test.**

```ts
test("pickSub falls back when the subagent is gone", () => {
  const s = mk({ subs: [sub("a")] });
  assert.equal(pickSub(s, "a")?.id, "a");
  assert.equal(pickSub(s, "b"), null);
  assert.equal(pickSub(s, null), null);
});
```

- [ ] **Step 2: Run it.** Expected: FAIL. **Step 3: Implement.** **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Stage the detail.**
  - **Mascot:** `size={96}`, centred. Its `motion` comes from Task 2.
  - **Speech bubble:** wraps the main area from Task 4. It has a small tail pointing at the mascot, `max-height: 40vh` with `overflow-y: auto`, and enters with `in:fly` (transform/opacity only).
  - **Under the bubble:** a `Ring` when `s.total`, then up to `SUBS_SHOWN` mini mascots (`size={20}`) and a `+N` chip beyond that. Each mini has a `title` tooltip.
    - Clicking a mini sets `selectedSub`. While `pickSub(s, selectedSub)` is non-null, the bubble shows that sub's description and either `result`, or `running: <tool>` when it has not ended.
    - Clicking the same mini again, or the big mascot, clears it.
    - This replaces the Task 4 subagent rows.
  - **Layout:** the detail is a flex column. The top and the footer are fixed; the middle (bubble, ring row, History) scrolls.
- [ ] **Step 6: Manual checks.**
  - Paste a 5,000-character reply with a code fence into the sim, or use a long real session. Expected: the bubble scrolls and the window size is unchanged.
  - Under reduced motion (`kwriteconfig6` or the GTK setting): no animation at all.
- [ ] **Step 7: Measure.** `scripts/perf-sim 10` with the detail closed and with it open. Add the numbers under "Measurements". Expected: under 4 % total in both, otherwise report.
- [ ] **Step 8: `make test`, then commit.**

```bash
git add huddled/src/Ring.svelte huddled/src/Detail.svelte huddled/src/detail.ts huddled/src/detail.test.ts docs/superpowers/plans/2026-11-18-companion-detail.md
git commit -m "feat(detail): companion staging, speech bubble, progress ring, subagent minis"
```

## Measurements

(filled by Tasks 1, 2 and 5)

`scripts/perf-sim 10`, release build, 4 `huddle-sim` sessions (some working or waiting, so they animate in full), 2026-11-18.

| Step | Detail | total cpu | WebKitWebProcess cpu | WebKitWebProcess RSS |
| --- | --- | --- | --- | --- |
| Before (Task 1) | closed | 13.50 % | 11.40 % | 288 MB |
| After (Task 2) | closed | 8.90 % | 5.40 % | 268 MB |
| Before (Task 5, main at e073dc6) | closed | 14.60 % / 11.70 % | 12.40 % / 9.40 % | 291 MB |
| After (Task 5) | closed | 14.20 % / 11.50 % | 12.10 % / 9.30 % | 290 MB |

Task 2 missed the 4 % target (8.90 %): the sim always has working and waiting sessions, which keep full animation by design. Detail-open numbers: to be taken by hand (the script cannot open the detail). The `document.getAnimations()` check of Task 2 Step 7 was not run (no devtools in the automated run).

Task 5: two piped runs per build (`yes '' | scripts/perf-sim 10`, so both blocks are detail closed), taken while other builds ran on the machine, hence higher than Task 2. Before and after match within noise: the staging adds nothing while the detail is closed. Detail-open numbers: to be taken by hand.
