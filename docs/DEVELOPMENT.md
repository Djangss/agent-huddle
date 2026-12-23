# Development

Build, test, simulate and film Agent Huddle. For using it, see the [README](../README.md).

## Architecture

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

CI (`.github/workflows/ci.yml`) runs these checks, plus the `huddled` Rust tests and clippy, on every pull request and on `main`.

`SECRET=<remote.secret> scripts/remote-smoke` checks a running huddled's `[remote]` server ([REMOTE.md](REMOTE.md)).

## Work on the interface

```sh
cd huddled && pnpm dev          # then open http://localhost:1420/dev/
```

The widget, the phone page and the desktop page side by side, on made-up sessions (`huddled/dev/samples.ts`), with live reload. It needs no huddled and touches none: `huddled/dev/mock.ts` answers in its place, so allowing, answering, replying and closing work on the samples. `/?widget&size=wide` opens the widget alone, `/` the web page.

It runs in your browser's engine. The widget runs in WebKitGTK, so check the real one before a release.

### One style

The widget, the phone page and the desktop page keep their own layouts and share everything else. To keep it that way:

- **Colours** have names in `huddled/src/app.css`. `style.test.ts` fails on a new hex value in a component.
- **Controls** are the shared `.btn`, `.ghost` (icon buttons), `.field`, `.popup` and `.box`. A component adds its layout, not its own look. A pill tells you something, a rounded rectangle does something.
- **The accent** is the user's choice, so it can be any colour: use `--lime-text` for text in it and `--on-lime` for text on it.
- **Keys** live in one place, `key()` in `App.svelte`, for every surface. `Keys.svelte` lists them. They act on the agent that looks selected. That changes when you use the arrows, the pointer or the wheel, never because the list moved by itself.
- **Answers** go through `answer()`: a request takes one half a second after it landed where it is (`land` in `triage.ts`), so a press meant for the request before it does nothing.
- **Places** (`places` and `options` in `App.svelte`) feed both the menu and the sidebar.
- **What you choose shows:** open a view or an agent through `home()` or `openAgent()`. They close whatever would cover it.
- **Nothing ticks** in the widget's lists (no "2 min ago"): at rest it uses almost no CPU.

## Try it without real agents

```sh
target/release/huddled &        # the widget
HUDDLE_SIM_SOCKET=$XDG_RUNTIME_DIR/huddle.sock target/release/huddle-sim   # 4 fake sessions, one with a failed CI and a review comment; refuses to run without HUDDLE_SIM_SOCKET or --real
scripts/perf-idle               # 10 s idle CPU, RSS and defunct count of the running huddled (--pid N for a dev build)
```

## What `make install` changes

What `make install` changes in `~/.claude/settings.json`: it adds one `huddle-hook <Event>` entry per hook event (your own hooks stay), and replaces `statusLine.command` with `<bin>/huddle-hook statusline`, which runs your previous status line unchanged (same input, same output, same exit code) after sending its JSON to the widget. Your previous command is remembered in `$XDG_STATE_HOME/agent-huddle/statusline.prev.json`. If you have no status line, one is added that prints nothing. `make install STATUSLINE=no` skips this; the widget then estimates model and context from the transcript and the usage bar shows a dash. A project-level `.claude/settings.json` with its own `statusLine` overrides the user one: those sessions fall back to the transcript and send no usage.

To undo: `make uninstall` removes the hook entries and restores your original `statusLine` exactly (or deletes the key if you had none). Without KDE tools (`kwriteconfig6`, `qdbus6`) the KWin script is skipped.

## Install details

`make install` copies binaries to `~/.local/bin`, installs `~/.config/systemd/user/huddled.service`, and merges hook entries into `~/.claude/settings.json` (existing hooks are kept; re-running is a no-op). `make install` also wraps your `statusLine` command in `huddle-hook statusline`: it forwards Claude Code's status-line JSON (exact model, context %, 5h/week usage) to the widget and runs your previous command with the same input, printing exactly its output; the previous command is remembered in `$XDG_STATE_HOME/agent-huddle/statusline.prev.json` (default `~/.local/state`). `make install STATUSLINE=no` leaves your status line alone. `make uninstall` removes only hook entries whose command contains `huddle-hook` and restores your original `statusLine` exactly. Enable the widget with `systemctl --user enable --now huddled`. Override paths with `BIN=`, `SETTINGS=`, `UNIT_DIR=`.

## Re-record the demo

`scripts/perf-sim [SECONDS]` measures the idle CPU of a throwaway dev `huddled` fed by `huddle-sim`, with the detail closed then open (it asks you to open one and press Enter).

`scripts/record-demo` rebuilds, runs a throwaway dev `huddled` (temp XDG dirs, `HUDDLE_DEMO=1`, size `wide` at `scale = 1.5`, bundled thock sound on) fed by `huddle-sim --demo` (the launch film's beats: project groups, a permission, a question, a For-you checklist, a code block copied, subagents, all done), films its window at native pixels with `gpu-screen-recorder`, and writes `docs/demo.gif` (≤ 5 MB) and `docs/screenshots/{list,permission,question,detail}.png`. `--capture` stops after the raw take (`docs/video/media/capture.mp4`, not committed). With [raea](https://raea.io) installed it also renders the launch film, `docs/video/launch.tsx` (storyboard: `docs/video/agent-huddle-launch.script.ts`; rebuilding its `media/` is described at the top of the file), and writes its share copy to `docs/demo.mp4` (H.264 with AAC, under 10 MB). The film places the capture by measured times and card positions (`SLOTS_AT` and the `Widget` start times): re-check them after a new take. Keep the window uncovered while it records: the recorder films a screen region. The widget must open on a 1080p monitor (620x918 window); the script stops otherwise. The video at the top of this README is an upload: drag the new `docs/demo.mp4` into the README editor on GitHub to replace it. KDE Plasma / Wayland only; it refuses to run while a fullscreen window is active, and `--dry-run` prints the commands. Nothing real is shown: project names, summaries and the project picker are canned in demo mode, which does nothing unless `HUDDLE_DEMO=1`. Still timestamps are constants at the top of the script; tune them if the UI changes.

