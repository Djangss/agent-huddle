# PR follow-through: CI status on the PR, and failures sent to the agent

Status: approved on 2026-12-16 (#151).

## Why

Agent Huddle follows work from request to merge, but stops once the PR is open. A failed CI run is found by opening GitHub, then copied to the agent by hand.

## Goals

- See on each agent whether its PR's CI is running, passed or failed.
- Be told once when it fails, and hand the failure to the agent in one click.
- Let chosen agents receive failures on their own, with a cap.
- Keep PR state (open, merged, closed) current. Today `gh_lookup` runs only once per branch change.

## Non-goals

- Merging, re-running CI, review comments, hosts other than github.com.
- PRs with no agent on screen (Loose ends covers forgotten branches).
- Showing CI logs in the widget.

It fails if it is noisy (two alerts for one failure) or if an agent loops on a failure it cannot fix.

## Approaches

| What a failure does | Trade-off |
|---|---|
| Alert, one click to send | Full control, nothing fixed while away |
| Always send, capped | Hands-free, spends tokens on flaky tests |
| **Alert, plus an auto switch per agent (picked)** | Flexible; one more setting to store, show and test |
| Status only | Smallest; failures are easy to miss |

The user picked the third on 2026-12-16. The rest was approved with the go-ahead to build.

## Behaviour

### Status

- The PR label shows a mark and a word in the detail view (`CI running`, `CI passed`, `CI failed: test, lint`), and the mark alone on a card. No checks: the label stays as it is today.
- `SUCCESS` is passed. `FAILURE` and `ERROR` are failed. `PENDING` and `EXPECTED` are running.
- Any failed check counts, required or not.

### Alert

- A failure adds a lime "CI failed" tag, with one sound and one notification (mute and game mode apply, phone push included).
- One alert per commit: the head SHA already alerted on is stored, so a restart does not repeat it.
- It clears on Send to agent, on the user's next prompt to that agent, on a new commit, or when CI passes or the PR closes.
- If several agents share a PR, only the most recently active one alerts.

### Send to agent

- The detail view shows **Send to agent**. It uses the reply path: typed now if the agent is at its prompt, queued if it is busy.
- A queued CI message is dropped if CI passes or the commit changes before it is sent.
- Message: `CI failed on PR #52 (commit abc1234): test, lint. Read the failed logs with gh run view --log-failed, fix the cause, then push.`
- Check names come from the repository: control characters are removed, each is cut to 60 characters, and at most 5 are listed.
- Not in tmux: no button, the alert still shows.

### Auto switch

- "Send CI failures automatically", in the detail view, per agent, off by default, saved with the session.
- When on, a failure is sent without an alert, at most 2 times per PR and once per commit. The third failure alerts instead.
- The count resets when CI passes or the PR changes.
- A message never answers a permission, plan or question: the queue already guarantees this.

## Checking GitHub

- Triggers: `git push` or `gh pr create` succeeding, an agent's turn end, and daemon start.
- Then every 60 s while CI runs, using the existing 30 s tick. It stops when CI finishes, or after 2 h.
- After a push, GitHub may take time to register checks: "no checks" is retried 3 times before stopping.
- One `gh api graphql` call per round covers every watched PR, whatever the repo. Measured: 1 point of 5,000 per hour for 3 PRs.
- It runs off the event thread with a timeout, like `gh_view`. No `gh`, offline or an error: keep the last status and never alert.
- Known limit: a run restarted by hand on GitHub shows up at the agent's next turn end.

## What it touches

- `huddle-core/src/act.rs`: the query and its parser, beside `gh_view`.
- `huddle-core/src/lib.rs`: CI fields, the tag, alert and cap rules. Not the `alert` field: `next_queued` holds messages back while it is set.
- `huddled/src-tauri/src/main.rs`: triggers, the tick, the two commands, also allowed for remote clients.
- `Refs.svelte`, `Detail.svelte`, `types.ts`: marks, button, switch.
- `huddle-sim`: one agent whose CI fails. `docs/HOW-IT-WORKS.md` and the README table.

## Tests

- Parser: passed, failed, running, no checks, a deleted PR, both check kinds.
- Rules: one alert per commit, the cap of 2, the reset, the dropped queued message, two agents on one PR.
- Hostile check names are cleaned before they are typed into a terminal.
- By hand: a real PR with a failing check, once with the switch off and once with it on.

## Left to the builder

Icons and colours of the marks, field names, and how the query groups PRs.
