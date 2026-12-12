# Agent Huddle: spec

## Goal

**Agent Huddle** is a small always-on-top desktop widget for Linux. It shows every running Claude Code session as a card, so I can see what each agent is doing, approve permissions and answer questions without switching to its terminal.

Target setup: CachyOS (Arch), KDE Plasma on Wayland. Terminal: Konsole. Claude Code runs inside **tmux** and also in the VS Code terminal.

## UI spec (match this closely)

- Dark floating panel, about 340px wide, rounded corners (12px), soft shadow. Background `#1a1a1a`, cards `#242424`, accent lime `#d4f53c`, muted text `#8a8a8a`. Font: Inter, with JetBrains Mono for command text.
- **Header:** a lime dot, then "Agent Huddle" and the session count in muted text. On the right: mute toggle, collapse (chevron) and close.
- **One card per session:**
  - A little square robot mascot on the left (SVG, 2 eyes and a mouth). Each session gets a stable colour hashed from its session id: blue, pink, orange, purple, green or teal. The mascot's face changes with state: working (eyes blink, slight bob), waiting for me (eyes up, "!" bubble), asking (a "?"), done (happy face), error (x eyes), idle (sleepy).
  - **Title** in bold: `<project dir name> · <short task name>`. The task name comes from the first user prompt, summarised to 2–3 words, or from the `/rename` name.
  - **Subtitle:** the current activity, taken from the in-progress todo's `activeForm` (e.g. "Rendering animations"). If there are no todos, use the last tool, e.g. "Running render.py" or "Reading style-sheet.md"; a Bash call shows its own `description` sentence instead when it has one.
  - **Progress line:** `5/7 Animations` with the counter in lime, then a thin lime progress bar showing completed/total todos.
  - On the right, two icon buttons: **open/jump** (↗) to focus that session's terminal, and **✕** to close. Clicking ✕ turns it into a red "Close" button; a second click kills the session.
- **Attention states:** the card gets a lime 1.5px border, and its subtitle turns lime ("needs permission", "asks a question").
  - **Permission:** shows the command in mono (`Bash: npx hyperframes render . -o out.mp4`), with three pills: **Allow** (lime), **Deny** and **In terminal**.
  - **Question:** a small lime tag with the question header (e.g. "HOOK"), then the question text, then radio options, then **Send** (lime) and **Type in terminal**.
  - After an action, the subtitle briefly shows "Allowed ✓" in lime.
- **Detail view:** click a card to open it. A back arrow appears in the header. The view shows the mascot, title and progress, then the full todo checklist (done = filled check, in progress = spinner, pending = empty circle; with an icon per kind: file, edit, terminal), then a "Terminal" box tailing the last ~5 lines of tool output.
- Animations: 150ms ease-out for state changes, the progress bar animates its width, and a card slides in when a new session starts.
- A sound (toggleable) when a session needs me or finishes.

## Architecture

```
Claude Code sessions ──hooks──▶ huddle-hook (tiny CLI) ──unix socket──▶ huddled (daemon + UI)
                                     ▲  blocks on PreToolUse / PermissionRequest ──┘ decision returned
transcript JSONL (~/.claude/projects/**) ◀── tailed by daemon for tool output/details
tmux / VS Code / WM ◀── focus, send-keys, kill
```

1. **Hooks** (install script writes them into `~/.claude/settings.json` and merges with existing ones; never clobber):
   - `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Notification`, `Stop`, `SubagentStop`, and `PermissionRequest` if this Claude Code version has it (check the docs and `claude --version`; don't assume).
   - Each hook runs `huddle-hook <event>`. It reads the hook JSON on stdin, adds `$TMUX_PANE`, `$TERM_PROGRAM`, `$PPID` and the cwd, and sends it to `$XDG_RUNTIME_DIR/huddle.sock`.
   - It must be **fast and fail-open**: if the daemon isn't running, exit 0 immediately with no output, so Claude Code is never slowed down or broken.
2. **Todos / progress:** on `PostToolUse` where `tool_name == "TodoWrite"`, take `tool_input.todos` (content, status, activeForm). That gives the counter, the bar, the subtitle and the checklist.
3. **Remote permission approval:** for tools that would prompt me, the hook **blocks** and waits on the socket for my click in the widget, with a timeout (default 120s, configurable).
   - Allow / Deny → return the documented decision JSON for that hook event.
   - "In terminal" or timeout → return no decision, so the normal terminal prompt appears.
   - Respect my existing allow-list: only intercept what would actually prompt. If that can't be detected reliably, intercept only `Bash`, `Write` and `Edit` with a configurable matcher.
4. **Answering questions:** intercept the `AskUserQuestion` tool in PreToolUse and render its questions and options.
   - On Send, feed the answer back. First research the cleanest supported way to do this in the current hook API.
   - Fallback A: deny the tool with a reason like `"User answered via Agent Huddle: <option>"`.
   - Fallback B: if the session is in tmux, use `tmux send-keys` to select the option.
   - Document which one you used and why.
5. **Session ↔ window mapping, for jump and close:**
   - tmux: `tmux switch-client -t <pane>` plus raising the terminal window.
   - VS Code: `code --reuse-window <cwd>`.
   - Raising windows: `hyprctl dispatch focuswindow` on Hyprland, `kdotool` on KDE, `xdotool`/`wmctrl` on X11, a no-op with a toast on GNOME Wayland.
   - Close: SIGTERM to the claude pid (tmux pane stays open; `kill-pane` only as fallback when it does not end the tmux session). Never SIGKILL without a second confirm.
6. **Daemon:** a single process that holds session state in memory, persists to `~/.local/state/agent-huddle/state.json`, and prunes sessions that have been dead for more than 10 minutes. It runs as a systemd `--user` service.

## Stack

**Tauri v2** (Rust backend; Svelte + TS + plain CSS frontend), so the UI can be pixel-matched with CSS. The Rust side owns the socket server, state and actions; the frontend gets events.

- Window: transparent, no decorations, always on top, skip taskbar, draggable by the header, and remembers its position.
- **Wayland caveat:** apps can't force always-on-top on GNOME Wayland.
  - On wlroots compositors, Hyprland and KDE, use layer-shell (`gtk-layer-shell` via the GTK window Tauri exposes), or document the window rules instead (Hyprland: `windowrulev2 = pin, float, title:^(Agent Huddle)$`; KDE: a window rule).
  - On GNOME, fall back to XWayland (`GDK_BACKEND=x11`).
- `huddle-hook`: a separate small Rust binary with no async runtime. Startup must stay under 5ms.

## Phases (stop after each and show me)

1. **Read-only MVP:** hooks, socket, daemon and the widget listing sessions, with live todos, subtitle and progress. Include a `huddle-sim` script that fakes 4 sessions ("Polish · Watch Videos", "Breakdown reel", "Idea Scout", "Cheat sheet · Tokens") so I can work on the UI without real agents.
2. Detail view with the checklist and terminal tail.
3. Permission approve/deny from the widget.
4. Answering questions.
5. Jump / close / sound / tray icon / autostart.
6. Polish: mascot animations, theming, a config file (`~/.config/agent-huddle/config.toml`).

## Quality bar

- Test the hook binary's fail-open behaviour (no daemon, a slow daemon, malformed JSON).
- Unit tests for the state reducer using recorded hook payloads as fixtures.
- `make install` / `make uninstall`, where uninstall removes our hooks cleanly from settings.json.
- README with screenshots and the per-desktop always-on-top setup.
