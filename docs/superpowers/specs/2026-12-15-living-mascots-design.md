# Living mascots: design

Status: approved 2026-12-15. Issue #147.

## Intent

The mascots should feel alive. Today every working agent moves the same way whatever it does: one breathing loop, one "thinking" face, one nod per tool call. Their movement should come from what the agent does, what the user gives it, what comes out, and what happens around it.

## Decided by the user

- Expression is body language only: posture, rhythm and eyes. No props.
- Idle and done agents stay still most of the time, with rare random fidgets.

## Approaches considered

- **Body language (picked):** reads as a creature, works at every size, cheapest. The exact tool is less explicit.
- **Body language plus small props:** easier to read at a glance, but busier, and it competes with the needs-you bubble.
- **One-shot reactions only:** smallest change, but agents still look alike between events.

## Behaviour

### While working (loops)

| Activity | Tools | Movement |
|---|---|---|
| read | Read | leans in, eyes scan left to right |
| search | Grep, Glob | peeks left, then right |
| edit | Edit, MultiEdit, NotebookEdit, Write | quick small taps, with pauses |
| run | Bash | braced, steady bounce; slower once the command passes 30 s |
| web | WebFetch, WebSearch | floats higher, eyes up |
| delegate | Task, Agent, or only subagents left running | looks down at its minis |
| think | no tool running, or any other tool | slow sway, eyes wander |

Tools often last a few milliseconds, so an activity stays on for at least 1.5 s. The newest activity wins after that.

### Input (from the user)

- Typing in the Reply field: turns to the field and leans in.
- Message sent: gulp, then perks up.
- Dictation recording: tilts to listen until it stops.
- File dropped: opens up, then swallows.

### Output (one-shot)

- Tool succeeded: small exhale, at most every 2 s. It replaces today's nod.
- Tests pass: proud puff. Push or PR: launch hop.
- A new failure: flinch. Loop or 3 failures and more: tense tremble every few seconds while it lasts.

### Environment

- Context over 80 %: heavier and slower movement, with the existing sick face.
- 23:00 to 07:00 local time: idle agents look drowsy sooner (1 min instead of 5).
- Another agent fails or finishes: the others glance at it for about 1 s.

### Character

- Each agent gets a fixed tempo (0.85 to 1.15) and movement size (0.8 to 1.2) from its id.
- Idle and done agents fidget once every 20 to 60 s, at random: stretch, look around or wiggle.

### Priority

Needs-you behaviour always wins: a waiting agent stares at the user, and the others look at its card. Then one-shot reactions, then user input, then activity, then fidgets.

## How

- **Core:** no change. The sessions sent to the widget already carry `running` (tool and start time), `steps`, `fails`, `fail_run`, `tests`, `pushed` and `stopped`; `types.ts` only has to declare the missing ones. `subtitle` cannot be used: an active todo hides the tool.
- **Widget:** pure rules (activity to movement, priority, character from id, fidget delay) go in `mood.ts` with tests. `Mascot.svelte` applies them.
- **Body:** CSS `translate`, `scale` and `rotate` on the `.w` wrapper, outside the SVG, so the GPU can composite it.
- **Eyes:** the existing `gaze()` driver, aimed at a new point about once a second. No new per-frame loop.
- **No new dependency.**

## Limits

- Reduced motion, hidden widget and game mode: nothing new moves.
- Minis under 24 px stay static.
- CPU: measured with `scripts/perf-sim` before and after. The total must not rise by more than 1 point; otherwise eye scans go first.

## Non-goals

Props, sounds, new faces, settings to tune the animations, changes to Blobatar itself.

## Done when

- With the text hidden, reading, editing and running a command can be told apart.
- Two agents doing the same thing do not move in sync.
- Each input and output above triggers its reaction once.
- Widget tests pass, and the CPU limit holds.
