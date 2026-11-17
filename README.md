# Agent Huddle

Always-on-top Linux widget that shows every running Claude Code session as a card: task, current activity, todo progress. Phase 1 is read-only (see `docs/SPEC.md`).

```
Claude Code hooks -> huddle-hook -> $XDG_RUNTIME_DIR/huddle.sock -> huddled (state + Tauri UI)
```

- `huddle-hook`: sync Rust shim, fail-open (no daemon, slow daemon, bad JSON: exit 0, no output, ~100ms hard cap).
- `huddle-core`: pure reducer (hook event -> session state) and the `huddle-sim` binary.
- `huddled`: Tauri v2 app (Rust socket server + persistence to `~/.local/state/agent-huddle/state.json`, Svelte UI).

## Build and test

Needs rust, node, pnpm, webkit2gtk-4.1.

```sh
make build   # pnpm tauri build --no-bundle -> target/release/huddled
make test    # cargo tests, install-hooks round trip, svelte-check, vite build
```

## Try it without real agents

```sh
target/release/huddled &        # the widget
target/release/huddle-sim       # 4 fake sessions with progressing todos
```

## Install

`make install` copies binaries to `~/.local/bin`, installs `~/.config/systemd/user/huddled.service`, and merges hook entries into `~/.claude/settings.json` (existing hooks are kept; re-running is a no-op). `make uninstall` removes only hook entries whose command contains `huddle-hook`. Enable the widget with `systemctl --user enable --now huddled`. Override paths with `BIN=`, `SETTINGS=`, `UNIT_DIR=`.

## Always on top (KDE Plasma, Wayland)

Wayland clients cannot force their own stacking. Add a window rule: System Settings > Window Management > Window Rules > Add New, match Window title "Agent Huddle" (exact), then add properties: Keep above = Force Yes, Skip taskbar = Force Yes, No titlebar and frame = Force Yes, Position = Remember. Layer-shell is not implemented. GNOME Wayland: run with `GDK_BACKEND=x11`. Hyprland: `windowrulev2 = pin, float, title:^(Agent Huddle)$`.

## Hook payload notes

Checked against the Claude Code hooks docs (installed version 2.1.326). Every event gets `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`. Used here:

- `UserPromptSubmit`: `prompt` (first one names the task; `/rename X` overrides).
- `PreToolUse`: `tool_name`, `tool_input` (last-tool subtitle). `PostToolUse` with `tool_name == "TodoWrite"`: `tool_input.todos[]` = `{content, status, activeForm}`.
- `Notification`: `notification_type` (`idle_prompt` -> idle, others -> waiting). `Stop` -> done. `SessionEnd` -> ended.
- `PostToolUse` `tool_response` feeds the detail view's Terminal tail: text taken from `stdout`, `stderr`, `content`, `text`, `file.content`, `filenames` (Bash, Grep, Read, Glob) or a plain string / content-block array; Write/Edit carry no text. The Bash shape is not in the docs, only `tool_response` as tool-specific. Last 5 non-empty lines kept per session, 200 chars each; `huddle-hook` keeps only the last 8KB of any string in `tool_input`/`tool_response`.
- Events with `agent_id` (subagents) do not change the parent's state.

**`PermissionRequest` exists** in this version (alongside `PermissionDenied`, `Elicitation`, and ~25 other events). Phase 1 does not hook it; phase 3 can.

`tests/fixtures/session.ndjson` is a hand-built sequence in the documented schema plus the fields `huddle-hook` adds (`event`, `tmux_pane`, `term_program`, `ppid`); it was not recorded from a live session.

## Limits

Crashed sessions (no `SessionEnd`) are pruned after 12h of silence; ended ones after 10 min. Mute, collapse-persist, jump and close buttons are inert in phase 1.
