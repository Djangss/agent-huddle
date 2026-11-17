# Agent Huddle — simpler UI and portable usage data

Date: 2026-11-17 · Status: approved in conversation (mockup v3: `.superpowers/brainstorm/.../layout-v3.html`), pending doc approval

## Intent

Agent Huddle has grown fast (tags, chips, subagents, voice agents, digest, sizes, game mode). The user glances at it while working or gaming and wants one thing first: **which session needs me, without reading everything**. Everything else is secondary and must stay out of the way.

Second goal: **Agent Huddle must not depend on the author's personal Claude Code config** (their `statusline.sh`, their own hooks, paths under `/home/djg`). It must install cleanly on someone else's Linux machine so it can be shared.

## Goals

1. Needs-you sessions are obvious at a glance: big card, colour, action inline.
2. A light header.
3. Tags that don't all look the same: their family is recognisable without reading them.
4. A per-card footer, bottom right: context-window fill, permission mode, model.
5. A bottom bar with the account's 5-hour and weekly usage limits.
6. A detail view centred on the conversation (my prompt, Claude's reply), not on tool output.
7. Portable install: works from a clean machine, no dependency on the author's config.

## Non-goals

- No change to the hook protocol, blocking permission/question flow, or reducer semantics beyond what the new data needs.
- No new transport (no D-Bus service, no HTTP server).
- No cost/price computation.
- Not redesigning the mascot or the colour theme tokens (spec colours stay).

## Anti-goals (failure even if it "works")

- The user still has to read card text to find who needs them.
- Installing Huddle changes how the user's own status line looks.
- Huddle breaks or slows Claude Code when the widget isn't running (everything stays fail-open).
- Idle CPU goes back above ~0 %.

## Layout (decided with the user)

```
┌ ◉ Agent Huddle   2 te demandent   ⋯  ˄ ✕ ┐   header: logo, needs-you count, one ⋯ menu, collapse, close
│ ▣ atlas · Auth      [🔒 Bash]  (amber)   │   needs-you zone: full cards with inline actions
│   npm test -- auth                       │
│   [Allow] [Deny] [Terminal]              │
│                   ▮▮▮▯ 62% · auto · Opus │   card footer, bottom right
├──────────────────────────────────────────┤
│ ▢ pixel-forge  working 3/5  (✗ tests)    │   other sessions: one line each
│                  ▮▯▯▯ 18% · plan · Haiku │
│ 🎙 Voice agents (1)                    ˅ │
├──────────────────────────────────────────┤
│ 5h   ▮▮▮▮▮▯▯▯▯▯ 45%   reset 19:00        │   usage bar, bottom of window
│ week ▮▮▮▮▯▯▯▯▯▯ 46%   reset Mon 09:00    │
└──────────────────────────────────────────┘
```

- **Header**: logo + "N need you" (hidden when 0) + `⋯` menu (New session, Summarize all, Needs-me filter, Mute, Size) + collapse + close. Nothing else.
- **Two zones**: needs-you sessions on top as full cards with their action block (permission, question, plan, reply); all other sessions below as one line each (mascot, title, state word, at most one status tag) plus the footer. Voice agents stay in their own collapsible section, same rules.
- **Tag families** (each a distinct style):
  - *Needs you*: filled pill, colour per type — permission amber, risky red, question blue, plan purple, reply lime, login/limit/error red, waiting grey.
  - *Status*: outlined pill, grey, red when it's a problem (tests ✗, loop, stalled, subagents running).
  - *Info* (branch, PR, files, worktree): plain text, detail view only.
- **Issue / PR labels**: clean labels with full text — `Issue #13`, `PR #16`, `PR #22 · merged` — bottom left of the card footer; in the detail view under the title with the title text (`Issue #13 · New session button`, `PR #16 · open`). Issue = small circle, PR = small square; blue, purple when merged; click opens GitHub. Source: issue number from a branch named `N-slug` or a `gh issue` command seen in the session; PR from the URL printed by `gh pr create`, else one `gh pr view` for the branch when the branch changes (only if `gh` is installed).
- **UI language**: English everywhere (labels, buttons, empty states), including the demo content.
- **Card footer** (small, muted, bottom right): `▮▮▮▯ 62% · auto · Opus` — context gauge (amber > 80 %), permission mode (`bypass` red), model short name.
- **Usage bar** (window bottom, account-wide): 5h and week, percent + reset time, lime < 70 % < amber < 90 % < red; `—` when unknown.
- **Detail view**: last exchange in full — "You" (prompt) then "Claude" (reply, simple markdown: bold, inline code, code blocks, lists); while working, "in progress…" with the current activity; previous 2 exchanges collapsed below; Tasks and Subagents as collapsible sections; footer as on the card; copy button per text. The "Terminal" tool-output box is removed from the detail view.
- Icons stay Heroicons (the user rejected Unicode emoji); the sketches above use emoji only as placeholders.
- Sizes S/M/L/XL keep working: S shows only the needs-you zone + one-line rows without footers; XL keeps list and detail side by side.

## Data

| What | Source |
|---|---|
| Permission mode | `permission_mode` on every hook event (already received) |
| Prompt | `UserPromptSubmit.prompt` (already received) |
| Reply | `Stop.last_assistant_message` (already received) |
| Model, context % (exact) | status-line JSON: `session_id`, `model.display_name`, `context_window.used_percentage` |
| 5h / week limits | status-line JSON: `rate_limits.five_hour` / `seven_day` (`used_percentage`, `resets_at`); only sent for Pro/Max, after the first reply |
| Model, context % (fallback) | transcript tail: last assistant entry's `model` and `usage` tokens ÷ window size |

## Approaches considered (status-line data)

1. **Huddle wraps the status line — chosen.** `make install` sets `statusLine` to `huddle-hook statusline`, remembering the previous `statusLine` value. The wrapper reads the JSON on stdin, forwards it to the socket (fire-and-forget, fail-open, same 100 ms cap as other events), then runs the previous status-line command with the same stdin and prints its output unchanged; with no previous command it prints nothing. `make uninstall` restores the previous value exactly. Exact data, works for anyone, the user's status line looks the same.
2. **Transcript only — kept as fallback.** If the user declines the wrapper (installer flag, e.g. `make install STATUSLINE=no`) or the status line never fires, model and context come from the transcript and the usage bar shows `—`.
3. **Anthropic usage API — rejected.** Undocumented, needs the user's OAuth token, can change without notice.

## Portability (decided)

- No absolute personal paths in code, scripts or docs; everything from `$HOME`/XDG.
- The installer keeps working for a settings.json that is a symlink, that has no `statusLine`, or that has one; idempotent and upgrade-safe like the hooks.
- KDE-specific parts (KWin window rule, game-mode script, KWin raise) install only when KDE/KWin is present; the widget runs without them.
- README "Install from scratch" for a new machine (dependencies, build, `make install`, what it changes in `settings.json`, how to undo).

## Constraints

- Hook and status-line paths stay fail-open and fast (< 5 ms typical); nothing blocks Claude Code when the daemon is down.
- Idle CPU ≈ 0 % (`scripts/perf-idle`); no polling loops — the status line itself refreshes data while sessions are active.
- Status-line output must be byte-identical to what the previous command printed (the user must not notice the wrapper).
- `scripts/record-demo` and demo mode keep working (re-record the GIF after the redesign).

## Calls made after review (author's, correctable)

- **Status-line scope**: wrap only the user settings file (`~/.claude/settings.json`). A project-level `statusLine` overrides it and bypasses the wrapper: that session falls back to the transcript (no usage bar from it). README documents this.
- **Wrapper fidelity**: stdin passed to the previous command as raw bytes (not re-parsed); its stdout/exit code passed through unchanged; no timeout on the child (only the socket send is capped). `padding` and other `statusLine` keys are preserved. If the existing `statusLine` is not `type: "command"`, it is left untouched and Huddle uses the fallback.
- **Account-wide limits**: one global value in the daemon, latest status-line event wins (they all describe the same account). A session with no `rate_limits` (API key, non-Pro/Max) doesn't touch it.
- **Freshness**: the frontend re-renders the usage bar on a 1-minute timer only while the window is visible; a `resets_at` in the past shows `—`, and values older than 30 min are shown dimmed with their age ("12 min ago"). No daemon polling.
- **Merge precedence**: status-line `session_id` = hook `session_id`. Status-line model/context win when newer than 5 min; otherwise the transcript fallback is used. Fallback context % uses `context_window_size` last seen for that session, else 1M when the model id contains `1m`, else 200k, and is shown with a leading `~`.
- **Exchanges**: last 3 prompt/reply pairs kept per session in state (persisted like the rest of `state.json`, reply capped ~4 KB). Tool-output ingestion stays (subagent rows use it); only the Terminal box leaves the UI. Demo mode and fixtures gain usage and exchange data; re-record the GIF.
- **Waiting**: "waiting for your next prompt" (idle after a turn) is **not** a needs-you item — it would put every idle session on top. It is a status (grey outline, "done"/"idle"). Needs-you = permission, risky, plan, question, plain-text reply question, form, input, login, limit, error.

## Left to the builder

- Exact sizes, spacing, font sizes, gauge rendering, animation timings.
- Markdown renderer: smallest option (hand-rolled subset or an already-present dependency; no heavy library).
- How the previous status-line command is stored (inside our settings entry or a state file) as long as uninstall restores it exactly.
- Status-line event name and reducer field names.
- Exact wording of labels (English UI, matching the existing one).
- How many previous exchanges to keep in memory (≥ 2) and the reply length cap.
