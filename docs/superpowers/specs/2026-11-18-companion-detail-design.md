# Companion detail view: design

Date: 2026-11-18. Status: approved direction (C), performance rules approved.

## Intent

Agent Huddle's identity is the companion: agents running in the background, shown as living mascots in a small always-on-top widget. It is not a desktop app and not a Claude Code client. The detail view has grown into a stack of about ten blocks with equal weight (header, refs, chips, subtitle, Perm/Ask, Reply, progress bar, footer, last exchange, older exchanges, Summarize, Tasks, Subagents with raw output). Nothing says what matters now.

Goal: the detail view becomes "the companion talking to you". A big mascot, one speech bubble with what it has to say, one action, and the rest folded away. It must not cost more CPU than today; it should cost less.

## Goals

- The detail shows only what matters for the session's current state (see "State-driven content").
- The mascot is the centre: big, its mood is the state, its words are in a speech bubble.
- Todo progress becomes a ring; subagents become mini mascots next to the main one.
- Idle CPU with the widget visible: under 4 % total (huddled + WebKit processes), detail open or closed, with 4 simulated sessions. WebKit RSS stable over 1 h. (Owner's call: keep Blobatar's living animation rather than freeze it to reach a lower number.)

## Non-goals

- No main window, no desktop app, no full chat client.
- No removal of tmux: replies keep using the existing `Reply` component (tmux `send-keys`). Sessions started outside tmux still cannot be answered in free text.
- No new data from the daemon: the detail uses the `Session` fields that already exist.
- No change to the list/card view, except the shared mascot performance fix.

## Anti-goals (a failure even if it works)

- Idle CPU goes up, or any infinite animation runs while nothing happens.
- The window resizes because of bubble content.
- The detail looks like an admin panel (tabs, dense tables).

## Approaches considered

- A. State-driven detail: show only what serves the current state; everything else under one "History" fold. Simple and reuses components, but stays a plain sheet.
- B. Tabs "Now | Conversation | Tasks": predictable, but reads as an admin tool in 340 px. Dropped.
- C. Companion speaks (picked): A's logic, staged as a big mascot plus a speech bubble, a progress ring and mini mascots for subagents. Picked because it is the only one that strengthens the companion identity. Delivered as A first, then C's staging.

## Delivery order

1. Mascot performance fix (shared by list and detail), measured alone.
2. Detail content becomes state-driven (A), duplicates removed.
3. Companion staging (C): big mascot, bubble, ring, mini mascots.

Each step is a separate PR with its own before/after measurement.

## Step 1: mascot performance

Measured on 2026-11-18 (installed build, widget visible, one active session): huddled 2.8 % CPU / 182 MB, WebKitWebProcess 9.3 % / 348 MB, total 12.1 %. Likely cause, not yet proven: every live mascot uses Blobatar `animate="always"` (`huddled/src/Mascot.svelte`), which runs about six infinite animations on SVG, several on registered custom properties (`@property`). WebKitGTK repaints these on the CPU every frame. `mo-shake` loops every 112 ms even when `--mo-shake` is 0.

Rules:
- Animation budget per state (author's call, correctable): waiting = full Blobatar animation (it is calling you, and rarely lasts); working = full Blobatar animation at normal rate (breathe, bob, eye saccades: busy and clearly distinct from blink-only; owner asked for more energy than slow breathing). Waiting stays distinct through its face, its stare at the pointer and the needs-you bubble; done / idle / ended = blink only. One-shot reactions (hop, shake, wave) and hover always play in full.
- `mo-shake` gets `animation: none` whenever the shake amount is 0 (CSS override on our side, the library is not patched).
- The `StatePill` pulse and the `spin` animations used in the detail stop being infinite: a static dot, or the pulse only while the state is "waiting".

Measurement: extend `scripts/perf-idle` (or add a wrapper) to run a throwaway dev `huddled` fed by `huddle-sim` with 4 sessions, and report CPU and RSS with the detail closed and with it open. Same isolation as `scripts/record-demo` (temp XDG dirs). Record the numbers before and after in the PR.

## Step 2: state-driven detail (A)

Kept at the top in every state: mascot, title (`dir · task`), the jump button.

| State | Shown |
|---|---|
| waiting (needs you) | the request in large type (`Perm` or `Ask`) and the last Claude message before it, for context |
| working | current step (subtitle), progress n/total, running subagents |
| done / idle | the last reply (markdown) and the `Reply` field |
| ended | the last reply, no reply field |
| voice agent | the existing voice form (Mic, New, text field), then the last reply |

Folded under one "History" section, closed by default: previous exchanges, the full task list, the Summarize button and its result.

Removed:
- Raw subagent output (`<pre>` per subagent). That is terminal territory.
- The progress bar duplicated by the Tasks header (replaced by the ring in step 3; in step 2 keep one line "n/total label").
- The header `Refs` and `Chips` that repeat the card. `Footer` stays (refs, context gauge, mode, model) and is the only place for refs.

Summary: when `auto_summary` is on and a cached summary exists, the done-state bubble shows the summary with a "full reply" toggle; otherwise it shows the last reply. The manual Summarize button lives in History. (Builder's call on exact wording.)

Rendering rules:
- Markdown is rendered once per distinct text: memoize `md()` by input string (a small `Map` with a size cap is enough). Each hook event sends new `Session` objects, so today `md()` reruns on every event.
- History content is mounted only when the fold is open (`{#if open}`), because `<details>` keeps closed content in the DOM.
- The 1 s clock in `Detail.svelte` only runs while something on screen shows a running duration.

## Step 3: companion staging (C)

```
      (mascot ~96 px, mood = state)
   ╭─────────────────────────╮
   │ last reply / request /  │
   │ current step            │
   ╰─────────────────────────╯
   [ Reply…               ⏎ ]
   ring 4/6  ·  ●● 2 subagents
   ▸ History
```

- Big mascot: same `Mascot` component at a larger size, with the step 1 rules (no permanent full animation).
- Speech bubble: holds whatever step 2 decided for the state. Fixed max height with internal scroll; never resizes the window. Enter animation uses `transform` and `opacity` only. No typewriter effect.
- Progress ring: SVG circle around or beside the mascot, `stroke-dashoffset` with a 300 ms transition, updated only when the count changes. No infinite rotation.
- Subagents: mini mascots under 24 px (already static by design), with a tooltip for kind and description. Clicking one shows its description and result in the bubble; no raw output.
- Reduced motion: every animation off, as today.

## Acceptance

- Each state shows exactly the blocks in the step 2 table.
- No infinite CSS animation other than the blink is running when no session is working or waiting (check with the browser devtools Animations panel or `document.getAnimations()` in a dev build).
- `perf-idle` scenario: total CPU under 4 % with the detail closed and open, numbers in the PR. If blink-only still misses it, report the numbers; do not replace Blobatar with static frames.
- Existing tests, `svelte-check` and `make test` pass; `md.test.ts` covers the memoized renderer.

## Calls made after the builder check (author's calls, correctable)

- State mapping: `error` behaves like done (last reply + Reply field), with the sad face. `done` and `idle` share a row. A voice agent always gets the voice row, whatever its state.
- Waiting: `Perm` before `Ask`, as today. Context = `last.reply` of the latest exchange if present, else the subtitle.
- Reply field: keeps today's condition in `Detail.svelte` (`!s.voice && s.tmux_pane && !s.pending && (s.question || idle || done)`). The step 3 sketch shows it only where that condition holds.
- Layout: the window size never changes (size presets stay the source of truth). The detail is a column whose middle (bubble + History) scrolls; bubble max height about 40 % of the window.
- Mini mascots: click toggles the subagent's description and result into the bubble; a second click or a click on the main mascot goes back. Running subagent: "running: <tool>". More than 6: show 6 and "+N".
- Summary: if `auto_summary` is not exposed to the UI yet, expose it through the existing config/flag commands. The "full reply" toggle is per-detail local state. A manual summary shows in History only.
- Perf measurement: manual, on the dev machine (no CI display). `huddle-sim` drives the sessions; the detail is opened by hand or through the existing demo mode.

## Left to the builder

- Exact sizes, colours and spacing (follow `app.css` tokens and the 2026-11-17 UI redesign spec).
- Where exactly the ring sits (around the mascot or beside it).
- How blink-only rest is achieved with Blobatar (`animate` prop value, CSS overrides, or play-state pausing), as long as the rules hold.
- Whether the perf scenario is a flag on `scripts/perf-idle` or a separate script.
