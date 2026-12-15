# Model and effort sheet Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Change the model or effort of one running session from the phone PWA, leaving the defaults for new sessions alone.

**Architecture:** A new `huddle-core/src/switch.rs` types the slash command, reads the pane for the result, and puts the saved default back. `POST /api/set_model` calls it. `ModelSheet.svelte` is the sheet, opened from the detail view's footer.

**Tech Stack:** Rust, tmux, serde_json (`preserve_order`, so settings.json keeps its key order), Svelte 5.

**Spec:** docs/superpowers/specs/2026-12-15-model-effort-sheet-design.md

## Global Constraints

- Models: `haiku`, `sonnet`, `opus` (Fable dropped, see the spec). Efforts: `low`, `medium`, `high`, `xhigh`, `max`. Nothing else is ever typed.
- Only the "Switch model?" dialog is confirmed, once, and only for a model switch.
- `settings.json` can be a symlink: write to its target, keep its mode.
- Web page only; the desktop widget gets no sheet.

## Review Focus

- The same command is already on screen from earlier: its old result is not taken for the new one (Task 1).
- `settings.json` is missing or is not valid JSON: missing works, invalid refuses before typing (Task 1).
- The key was absent before the switch: it is removed again (Task 1).
- Another key changes during the switch: it is kept (Task 1).
- The session becomes busy while the sheet is open: controls turn off, and the daemon refuses anyway (Tasks 2, 3).

### Task 1: The switch, in huddle-core

**Files:** Create `huddle-core/src/switch.rs` (tests inside). Modify `huddle-core/src/lib.rs`, `huddle-core/Cargo.toml`.

**Interfaces, produces:**
- `command(model: Option<&str>, effort: Option<&str>) -> Result<String, String>`
- `seen(screen: &str, cmd: &str) -> Seen`, with `Seen::{Pending, Dialog, Done(String), Refused(String)}`
- `restore(path: &Path, before: &Value, key: &str) -> Result<(), String>`
- `switch(pane: &str, cmd: &str) -> Result<Option<String>, String>`: the effort now in use, when known

- [x] Tests: `only_known_names`, `reads_the_result_under_our_command`, `restores_only_its_key_through_a_symlink`
- [x] Run `cargo test -p huddle-core switch`: fails to compile
- [x] Implement, rerun: passes. Commit.

### Task 2: Effort on the session, and the endpoint

**Files:** Modify `huddle-core/src/lib.rs` (`Session.effort: Option<String>`, `tail_effort(tail: &str) -> Option<String>`), `huddle-core/src/remote.rs` (`COMMANDS`), `huddled/src-tauri/src/main.rs` (`set_model`), `huddled/src-tauri/src/web.rs`, `huddle-core/tests/reducer.rs`.

**Interfaces, produces:** `POST /api/set_model` with `{id, model}` or `{id, effort}`; `effort: string | null` on each session.

- [x] Test `effort_comes_from_the_last_assistant_line`
- [x] `set_model` uses `find`, `gate` and `can_reply` like `say`, then stores the returned effort
- [x] `cargo test --workspace --exclude huddled` passes and `cargo check -p huddled` is clean. Commit.

### Task 3: The sheet

**Files:** Create `huddled/src/ModelSheet.svelte`. Modify `huddled/src/Footer.svelte`, `huddled/src/Detail.svelte`, `huddled/src/types.ts`, `docs/REMOTE.md`, `docs/HOW-IT-WORKS.md`.

- [x] Sheet as in the mockup: tap sends a model, release sends an effort, an error puts the control back
- [x] The footer shows the effort; in the web detail view the model is the button that opens the sheet, for tmux sessions only
- [x] `node --test`, `pnpm check` and `pnpm build` pass. Commit.
- [x] Live check on a throwaway session: one model switch and one effort switch, `settings.json` unchanged afterwards
