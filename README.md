# Agent Huddle

https://github.com/user-attachments/assets/9bbdf18f-3a31-43d5-a8ed-8bceeac0deb4

One always-on-top widget for every Claude Code session you run: see what each one is doing, answer its permission prompts and questions without leaving your game or editor, and jump to the terminal when you need to.

- **Session cards**: mascot, task, activity and todo progress per session ([list](docs/screenshots/list.png)).
- **Permission cards**: Allow / Deny / In terminal, a second click for risky commands, plan approval ([permission](docs/screenshots/permission.png)).
- **Questions**: answer `AskUserQuestion` choices from the card ([question](docs/screenshots/question.png)).
- **Detail view**: checklist, subagents, terminal tail, one-click summary ([detail](docs/screenshots/detail.png), [subagent report](docs/screenshots/subagent.png)).
- **Voice agents**, a "Needs me" filter, a new-session button and an all-sessions digest ([digest](docs/screenshots/digest.png)).
- **Settings** panel: size, scale, sound, waits, accent color ([settings](docs/screenshots/settings.png)).

Always-on-top Linux widget that shows every running Claude Code session as a card: task, current activity, todo progress. Phase 3 adds Allow / Deny / In terminal for permission prompts, phase 4 answers `AskUserQuestion` (see `docs/SPEC.md`).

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
HUDDLE_SIM_SOCKET=$XDG_RUNTIME_DIR/huddle.sock target/release/huddle-sim   # 4 fake sessions; refuses to run without HUDDLE_SIM_SOCKET or --real
scripts/perf-idle               # 10 s idle CPU, RSS and defunct count of the running huddled (--pid N for a dev build)
```

## Re-record the demo

`scripts/perf-sim [SECONDS]` measures the idle CPU of a throwaway dev `huddled` fed by `huddle-sim`, with the detail closed then open (it asks you to open one and press Enter).

`scripts/record-demo` rebuilds, runs a throwaway dev `huddled` (temp XDG dirs, `HUDDLE_DEMO=1`, size `wide` at `scale = 1.5`, bundled thock sound on) fed by `huddle-sim --demo` (the beats of `docs/video/scenario.md`), films its window at native pixels with `gpu-screen-recorder`, with the audio of the widget's own sound player only, and writes `docs/demo.gif` (≤ 5 MB) and `docs/screenshots/*.png`. With [raea](https://raea.io) installed it also renders `docs/demo.mp4` (H.264 CRF 18 with AAC sound, under 10 MB): `docs/video/demo.tsx` frames the raw capture (kept in `docs/video/media/`, not committed) 1:1 with a title, one caption per beat and an end card; caption times are measured on the capture, so re-check them if the demo script changes. The widget must open on a 1080p monitor (620x918 window); the script stops otherwise. The video at the top of this README is an upload: drag the new `docs/demo.mp4` into the README editor on GitHub to replace it. KDE Plasma / Wayland only; it refuses to run while a fullscreen window is active, and `--dry-run` prints the commands. Nothing real is shown: project names, summaries and the project picker are canned in demo mode, which does nothing unless `HUDDLE_DEMO=1`. Still timestamps are constants at the top of the script; tune them if the UI changes.

## Install from scratch

Any Linux desktop with a Wayland or X11 session works; KDE Plasma is optional (it only adds the game-mode script).

1. Dependencies, by distro family:
   - Debian/Ubuntu: `sudo apt install build-essential curl pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev jq python3 nodejs`
   - Fedora: `sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel openssl-devel jq python3 nodejs`
   - Arch: `sudo pacman -S base-devel webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg openssl jq python nodejs`
   - Everywhere: Rust (`rustup`), Node 22+, `pnpm` (`npm i -g pnpm`). Optional: `gh` (Issue/PR labels), `tmux`, `notify-send`.
2. `git clone` this repository, then `make install` (build, copy binaries to `~/.local/bin`, systemd unit, hooks, status line wrapper).
3. `systemctl --user daemon-reload && systemctl --user enable --now huddled`.

What `make install` changes in `~/.claude/settings.json`: it adds one `huddle-hook <Event>` entry per hook event (your own hooks stay), and replaces `statusLine.command` with `<bin>/huddle-hook statusline`, which runs your previous status line unchanged (same input, same output, same exit code) after sending its JSON to the widget. Your previous command is remembered in `$XDG_STATE_HOME/agent-huddle/statusline.prev.json`. If you have no status line, one is added that prints nothing. `make install STATUSLINE=no` skips this; the widget then estimates model and context from the transcript and the usage bar shows a dash. A project-level `.claude/settings.json` with its own `statusLine` overrides the user one: those sessions fall back to the transcript and send no usage.

To undo: `make uninstall` removes the hook entries and restores your original `statusLine` exactly (or deletes the key if you had none). Without KDE tools (`kwriteconfig6`, `qdbus6`) the KWin game-mode script is skipped.

## Install

`make install` copies binaries to `~/.local/bin`, installs `~/.config/systemd/user/huddled.service`, and merges hook entries into `~/.claude/settings.json` (existing hooks are kept; re-running is a no-op). `make install` also wraps your `statusLine` command in `huddle-hook statusline`: it forwards Claude Code's status-line JSON (exact model, context %, 5h/week usage) to the widget and runs your previous command with the same input, printing exactly its output; the previous command is remembered in `$XDG_STATE_HOME/agent-huddle/statusline.prev.json` (default `~/.local/state`). `make install STATUSLINE=no` leaves your status line alone. `make uninstall` removes only hook entries whose command contains `huddle-hook` and restores your original `statusLine` exactly. Enable the widget with `systemctl --user enable --now huddled`. Override paths with `BIN=`, `SETTINGS=`, `UNIT_DIR=`.

## Always on top (KDE Plasma, Wayland)

Wayland clients cannot force their own stacking. Add a window rule: System Settings > Window Management > Window Rules > Add New, match Window title "Agent Huddle" (exact), then add properties: Keep above = Force Yes (leave Skip taskbar and Skip switcher off so it stays in the taskbar and Alt+Tab), No titlebar and frame = Force Yes, Position = Remember. Layer-shell is not implemented. GNOME Wayland: run with `GDK_BACKEND=x11`. Hyprland: `windowrulev2 = pin, float, title:^(Agent Huddle)$`.

## Hook payload notes

Checked against the Claude Code hooks docs (installed version 2.1.326). Every event gets `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`. Used here:

- `UserPromptSubmit`: `prompt` (first one names the task; `/rename X` overrides).
- `PreToolUse`: `tool_name`, `tool_input` (last-tool subtitle). `PostToolUse` with `tool_name == "TodoWrite"`: `tool_input.todos[]` = `{content, status, activeForm}`.
- `Notification`: `notification_type` (`idle_prompt` -> idle, others -> waiting). `Stop` -> done. `SessionEnd` -> ended.
- `StopFailure` (turn ended on an API error: rate limit, auth, billing...; present in 2.1.326) -> error: sad mascot, subtitle "Error", plays the attention sound. The next prompt or tool event clears it. `make install` registers this hook; re-run it after upgrading.
- `PostToolUse` `tool_response` feeds subagent output rows (the detail view no longer shows a Terminal box): text taken from `stdout`, `stderr`, `content`, `text`, `file.content`, `filenames` (Bash, Grep, Read, Glob) or a plain string / content-block array; Write/Edit carry no text. The Bash shape is not in the docs, only `tool_response` as tool-specific. Last 5 non-empty lines kept per session, 200 chars each; `huddle-hook` keeps only the last 8KB of any string in `tool_input`/`tool_response`.
- `SessionEnd`, or closing a card from the widget, removes the session at once (header count = cards shown).
- Background sessions (`claude --bg`) never appear, except whisrs voice agents (below). Signal, checked on 2.1.326 by logging hook payloads of a real `--bg` session against an interactive tmux one: env `CLAUDE_CODE_SESSION_ATTENDED` is `0` for background, `1` for interactive; the hook payload and `TERM`/`TMUX` env look the same (the daemon forwards the terminal env), so those do not discriminate. `huddle-hook` forwards it as `attended`; the reducer drops any event carrying `"0"`. Undocumented env var: if a Claude Code update renames it, background sessions reappear.
- **Voice agents (whisrs)**: a background session whose `session_id` is listed in `$XDG_DATA_HOME/whisrs/agents.json` (default `~/.local/share/whisrs/agents.json`, keys `agents.<name>.session_id` / `bg_id`) is kept and shown in a collapsible **Voice agents** section (microphone icon, own count, collapse persisted as state-dir file `voice_collapsed`) below the terminal sessions; hidden when there are none. The daemon tags such events with `voice` (agent name) and `bg_id` before the reducer; the file is re-read only when its mtime changed, checked on each background event (no polling), and a missing or garbled file means no voice agents. The card shows the agent name, the hook-driven state and the first line of the last reply, with the usual needs-you tags and Allow/Deny/Choice/Plan actions. There is no reliable "speaking" signal: hooks only know a turn is running (`turn_running` in the file covers thinking and speaking alike), so the card says working, not speaking. Jump opens `claude attach <bg_id>` in a tmux window `voice:<name>` in the session of the most recently active tmux client (reusing it if already open) and raises that terminal; Close runs `whisrs agent <name> --stop` and drops the card (it returns with the next event). The microphone button on a voice card runs `whisrs agent <name>` (click again to stop and send; `whisrs status` says whether it is recording). The detail view adds **New** (`--new`) and a text field (`--text=<msg>`, argv, no shell). Same fullscreen gate as dictation. Not verified against a live whisrs turn.
- **Close / Jump (tmux)**: Close on a tmux session SIGTERMs only its `claude` process, so the pane keeps its shell and the tmux session and terminal stay open; if the process cannot be found it kills the pane only when that does not end the tmux session, else it reports an error. Jump switches the tmux client attached to that session, or the most recently active client when none is, then raises its terminal.
- `Stop`: `last_assistant_message` (documented Stop field, no transcript read). If its last sentence ends with `?` (trailing markdown/quotes ignored) the card gets a lime "Question" tag, attention border, the question as subtitle, the attention sound (mute and `sound_volume` apply) and one `notify-send` desktop notification (app "Agent Huddle", title = card title). The next `UserPromptSubmit` clears it. `huddle-sim` ends one session's turn this way.
- Events with `agent_id` (subagents) do not change the parent's tools, todos or dialogs, but they track subagents per session (`Session.subs`, keyed by `agent_id`; `SubagentStart` or any event carrying one adds, `SubagentStop` marks it done; its report is the whole `last_assistant_message`, or, from 2.1.327 where `SubagentStop` has none, the `tool_input.message` of the subagent's own `PreToolUse` `SubagentHandback`, checked on 2.1.327 with a real background run; the detail shows its first line and all of it on click). Per subagent: type, description, last tool ("Reading main.rs"), tool count, output tail (same extractor as the session's), elapsed time. The description comes from the parent's `PreToolUse` with `tool_name` `Agent` (`tool_input.description`, `subagent_type`, `run_in_background`): pushed on a per-session FIFO, popped by the next `SubagentStart` of the same type (two same-type subagents started at the same instant may swap descriptions). Checked on 2.1.326 with a real run: `tool_input` holds `description`, `prompt`, `subagent_type` and no `run_in_background` even for two subagents that ran async (their `PostToolUse` `tool_response` has `agentId`, `isAsync`, and `Stop`/`SubagentStop` carry `background_tasks[]` with `id`, `description`, `agent_type`, `status`; not used, the FIFO is enough). So a subagent still running when the parent `Stop`s is marked background. The card shows a mini-mascot per running subagent (3 then `+N`, hover = type + description); the detail view has a Subagents section (click a row for its output tail or report; elapsed time ticks only while that view is open). Finished subagents stay listed 10 min (dropped on the 30 s tick). The running count keeps the card Working while any run. A parent `Stop` while any run keeps the card Working ("N subagents working"); it turns Done, with the done sound, when the last one stops. A needs-you tag still wins. A subagent that dies without `SubagentStop` keeps the count until `SessionStart` or the 12h prune (the Stalled chip shows after 5 min of silence).

**`PermissionRequest` exists** in this version (alongside `PermissionDenied`, `Elicitation`, and ~25 other events). Phase 3 hooks it (`timeout` 130 in settings.json). Input: `tool_name`, `tool_input` (no `tool_use_id`), optional `permission_suggestions`. `huddle-hook PermissionRequest` sends the event plus a `request_id`, blocks for one reply line (`allow` / `always` / `deny` / `terminal`, up to `permission_timeout_secs`, default 120, or `HUDDLE_PERMISSION_TIMEOUT` which overrides the config), and prints `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}` (deny adds `message`). Anything else (terminal, timeout, EOF, no daemon) prints nothing so the terminal prompt appears. Any later non-subagent event from the session, except `Notification`, means it was answered elsewhere and clears the card. `huddle-sim` refuses to run unless `HUDDLE_SIM_SOCKET` is set or `--real` is passed; never point it at the real socket: it raises a fake request every 10s and a fake question every 13s.

**Answering `AskUserQuestion`** (verified with real Claude Code 2.1.326, interactive session in tmux; `claude -p` does not offer the tool at all). Mechanism used: `PreToolUse` hook returning `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"questions":[...unchanged...],"answers":{"<question text>":"<label>"}}}}`. This is the documented route, and Claude receives a normal answer (terminal shows "Answered Claude's questions: Pick a color? -> Blue", the model replied "Blue", `PostToolUse` carried the `answers`). Multi-select labels are comma-joined (`"Apple,Pear"`), two questions in one call work. It beats Fallback A (deny + reason: Claude sees an error, not an answer) and B (`tmux send-keys`: fragile, tmux only), so neither is implemented. `huddle-hook PreToolUse` blocks only when `tool_name` is `AskUserQuestion` (same reply line and `HUDDLE_PERMISSION_TIMEOUT` as permissions; the widget replies `{"answers":{...}}`; the installer therefore gives `PreToolUse` the 130s timeout, other tools return at once). "Type in terminal", timeout, EOF or a malformed reply print nothing and the normal terminal question appears. Gotcha: in that case Claude Code then fires `PermissionRequest` with `tool_name` `AskUserQuestion`; the hook does not block on it and the reducer ignores it, so the question card stays and no bogus permission card appears. Free-text "Other" answers are not supported from the widget (use Type in terminal).

**Allow always** (verified live on Claude Code 2.1.327 in an interactive tmux session started with `--permission-mode default`; the user's default mode `auto` never fires `PermissionRequest`). The payload carries `permission_suggestions`, e.g. `[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"rtk git *"}],"behavior":"allow","destination":"localSettings"}]`. Replying `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow","updatedPermissions":<those suggestions verbatim>}}}` allowed the command and the rule applied: a second `touch` in the same session raised no `PermissionRequest` (hook called once for two commands; checked with `destination` `session`). `huddle-hook` answers the widget's `always` reply this way only when every suggestion is an `addRules` with behavior `allow` (`always_rule` in `huddle-core`); `setMode` or anything else is never applied, and `always` then prints nothing (terminal prompt). The card offers "Always" with the rule label only for plain permissions, never for Risky commands, plans or AskUserQuestion. Other suggestion types were not seen, so they are not offered.

**Free-text answers** (verified live on 2.1.327, interactive tmux session): an `AskUserQuestion` `PreToolUse` hook returning `updatedInput.answers = {"<question>": "purple zebra (typed free text)"}` made Claude Code report `The user answered: "<question>"="purple zebra (typed free text)"`; any string is accepted as an answer value, not only an option label. The card's "Other" field sends exactly that. Multi-select with typed text appends the text to the comma-joined labels; that combination was not checked against Claude Code's own "Other" format. A plain-text reply (Reply tag, detail view) for a tmux session is `tmux send-keys -t <pane> -l -- <text>` then `send-keys Enter`, argv only; checked on a scratch tmux pane that shell metacharacters arrive literally. It is refused unless the session is Idle/Done, or Waiting with a question or the idle "waiting" notice, with no open dialog (`Session::can_reply`); text is one line without control characters. Not verified: a half-typed prompt in the pane still gets the text appended (tmux cannot tell), the state check only narrows that to idle sessions. Voice agents use `whisrs agent <name> --text=...` as before.

`tests/fixtures/session.ndjson` is a hand-built sequence in the documented schema plus the fields `huddle-hook` adds (`event`, `tmux_pane`, `term_program`, `ppid`); it was not recorded from a live session.

## Supervision tags

Each card shows chips under the title (3 + `+N`, all in the detail view). Icons are Heroicons v2 (MIT), inlined from the `heroicons` npm package through `huddled/src/Icon.svelte`; no Unicode glyphs in the UI. The reducer derives the chips (`Session.chips`); the top "needs you" chip is the mascot's bubble (solid icon).

**Needs you** (lime; one attention sound and one `notify-send` per new request; cleared when answered or on the next prompt/tool event): Permission + tool kind, Risky (substring list on the Bash command: `rm -r`, `git push --force`, `git reset --hard`, `DROP TABLE`, `kubectl delete`...; Allow needs a second click, red), Plan (`PermissionRequest` for `ExitPlanMode`: plan text, Approve / Keep planning), Choice, Reply (#8), Form (`Notification` `elicitation_*`, `Elicitation`), Input (`agent_needs_input`), Login and Limit and Error (`StopFailure` by `error`; `auth_storage_failure`; `quota_auto_resume_stale/disabled`), Waiting (`idle_prompt`).

**Info chips**: permission mode (bypass in red), Auto-denied (`PermissionDenied`), Failures and Loop (`PostToolUseFailure`, same tool 3x in a row), Tests pass/fail (Bash test commands: PostToolUse = pass, PostToolUseFailure = fail), subagents (`SubagentStart/Stop`), Bash 3m (PreToolUse with no PostToolUse for 2 min), Stalled (working, no event for 5 min), Compacting / ctx % (`PreCompact/PostCompact`, usage read from the last 64KB of the transcript on `Stop`; window assumed 200k, 1M if the model id says 1m or usage is above 200k), branch and Worktree (`.git` / `.git/HEAD` read from cwd on `SessionStart` and `Stop`; `WorktreeCreate` is not hooked because a hook there replaces Claude Code's own worktree creation), Pushed (`git push`), PR #N (URL printed by `gh pr create`, click opens it), model (`SessionStart.model`, `PostModelSwitch.to_model`, transcript), files changed, Done + first line of the reply. Counters reset on the next prompt. Long-run and Stalled are recomputed on the existing 30 s tick, so there is no extra polling. Not done: cost/tokens (needs a price table), "resumes at HH:MM" for limits (the message format is not documented).

**Plan approval**: `ExitPlanMode` ignores a bare `allow`; the hook echoes `tool_input` back as `updatedInput` (verified with a real plan-mode session on 2.1.326: plan shown, Approve ran the Write, mode left plan). Keep planning denies with a message. The header funnel ("Needs me") filters the list to sessions with a needs-you tag; it is persisted as the state-dir file `needs_only`. After upgrading run `make install` again so the new hook events (`PostToolUseFailure`, `PermissionDenied`, `SubagentStart`, `PreCompact`, `PostCompact`, `PostModelSwitch`, `Elicitation`) are registered.

## Global shortcuts (KDE Plasma)
The daemon registers three actions with kglobalaccel over D-Bus (`gdbus`, no extra dependency) under the component "Agent Huddle": **Meta+Alt+A** Allow, **Meta+Alt+D** Deny, **Meta+Alt+J** Jump. They act on the oldest (least recently updated) session that has a needs-you tag, and do nothing when none does. Allow and Deny only apply to permission and plan cards (a question or reply card shows a toast asking you to answer in the card). Allow on a Risky command needs a second press on the same card within 2 s. A toast in the widget (or a desktop notification when it is hidden) names the session that was answered. Edit the keys in System Settings > Shortcuts > Agent Huddle; keys you changed are kept across restarts. The component stays registered in kglobalaccel after the daemon exits (shortcuts then do nothing). Other desktops: not supported, the daemon logs one line and runs without them.

## Summaries
The detail view has a **Summarize** button and the header a **Summarize all** button. The daemon runs `claude -p --model haiku` (your Claude Code login, 30 s timeout, temp cwd) on the last ~40 KB of the session transcript, plus its first ~32 KB (the opening prompts, so the goal survives in long sessions), plus the card's todos, tags and subagents. Summaries are cached per session until the transcript changes; the cache is persisted (`summaries.json` in the state dir, last 200), so a `huddled` restart does not re-run `claude -p`. With `auto_summary = true` a summary also runs at every `Stop` and its "current state" bullet replaces the Done subtitle (one haiku run per turn end, hence off by default).

**Recent**: the header menu's **Recent** lists the last 20 ended sessions (title, directory, age; state-dir `recent.json`, survives restarts). **Summarize** reuses the summary cache; **Resume** runs `claude --resume <session_id>` in a new tmux session in the original directory (the New session launcher; the id is validated and passed as an argument, never through a shell) and the session comes back as a live card. Only sessions with a transcript are kept. The summariser's own run is a background session (`attended` 0), so it never shows as a card.

## Keyboard

While the widget has focus (ignored while typing in a field):

| Keys | Does |
|---|---|
| ↓ / ↑ or j / k | Move over the cards (an open detail follows) |
| Enter | Open the highlighted card's detail |
| 1-9 | Open the Nth card's detail |
| Esc | Back |
| t | Jump to its terminal |
| a / d | Allow / Deny the pending permission (plans: Approve / Keep planning); a risky command needs `a` twice within 3 s |
| m | Mic: dictate into the session, or talk to a voice agent |
| x | Close the session (press twice within 3 s) |
| Ctrl+= / Ctrl+- | Next / previous size preset (Compact, Wide, Big, Huge) |

Actions apply to the open detail, else to the highlighted card.

## Config

Optional `~/.config/agent-huddle/config.toml` (`$XDG_CONFIG_HOME` honoured), read by `huddled` at start and by `huddle-hook` on each blocking event. The widget's ⋯ menu > **Settings** edits the common keys (`size`, `scale`, `sound`, `sound_volume`, the two timeouts, `auto_summary`, `game_mode`, `[theme] accent`), writes them here and applies them at once; **Edit config file** opens this file. The panel changes only the line it edits: your comments and other keys stay. The tray Mute, the tray **Size** submenu, Ctrl+= / Ctrl+- and dragging a window edge write `sound` and `size` (`width`/`height` for a drag) the same way. Edit the file by hand and restart `huddled` to apply it. Older versions kept size and mute in the state dir (`size`, `muted` files): they are moved into this file at the next start, then deleted. Example: `docs/config.example.toml`. Missing file: defaults. A bad line is ignored (default kept) with a warning on huddled's stderr; the hook stays fail-open whatever the file contains.

| Key | Default | Meaning |
|---|---|---|
| `permission_timeout_secs` | 120 | Wait for Allow/Deny before falling back to the terminal prompt. Capped at 125 (Claude Code's hook timeout is 130). |
| `question_timeout_secs` | 120 | Same for `AskUserQuestion`. Capped at 125 too. |
| `permission_tools` | `[]` | Tool names that raise permission cards; others get the terminal prompt at once, nothing is sent. Empty = all. One-line array. |
| `auto_summary` | `false` | Summarize on every `Stop` (one `claude -p --model haiku` run per turn end) and use the summary's "current state" bullet as the Done subtitle. |
| `sound` | `true` | Attention/done sounds. `false` is mute: the tray Mute toggle and the panel's Sound switch both write this key. |
| `game_mode` | `true` | While a fullscreen window is focused, no sound and no `notify-send`; leaving it sends at most one "N sessions need you" notice. `false` turns the silence off (the KWin script that minimizes the widget stays installed: disable it in System Settings > Window Management > KWin Scripts, or `make uninstall`). |
| `dictate_command` | `["whisrs", "toggle"]` when `whisrs` is on PATH, else none | argv (no shell) of a push-to-talk tool that types at the cursor (`["nerd-dictation", "begin"]`, ...). A microphone button on every terminal card/row (tmux pane or VS Code) jumps to the session, then runs it; click again to run it again (stop). `[]` or a missing program hides the button. One-line array; elements cannot contain a comma. Lime pulse while recording; the state comes from `whisrs status` (read around clicks, no polling) or our own toggle for other tools, and resets at the session's next prompt. A fullscreen window blocks starting (toast), never stopping. |
| `size` | `compact` | `compact` (440x680, chips never truncated, subagent rows), `wide` (620 wide, ~85 % of the monitor height, two-column cards; an open detail takes the width and the list shrinks to a rail of mascots, name on hover), `big` (900 wide, ~90 % of the monitor height, the wide layout drawn 1.25x bigger, on top of `scale`), `huge` (1200 wide, ~95 % of the monitor height, drawn 1.5x bigger) or `custom`. The old names `small`, `medium`, `large`, `xl` and `xxl` still work (`xl` is `wide`, `xxl` is `big`, the rest `compact`). The tray **Size** submenu or Ctrl+= / Ctrl+- (while focused) switch presets and write the choice to this key. Dragging a window edge switches to `custom` and writes `width` and `height`. |
| `width`, `height` | `340`, `560` | Window size for `size = "custom"`, logical px (clamped to 240-2000 and 160-3000). |
| `scale` | `1.0` | UI zoom, 0.75-1.5, any size. |
| `sound_volume` | `0.4` | 0.0-1.0, passed to `pw-play`/`paplay` (`canberra-gtk-play` ignores it). |
| `sound_attention`, `sound_done` | the bundled `thock.oga` (installed in `~/.local/share/agent-huddle/sounds/`); freedesktop `message-new-instant` / `complete` if it is missing | Path to a sound file, played with `pw-play`, `paplay` or `canberra-gtk-play`. |
| `[theme]` `bg` `card` `accent` `muted` `working` `done` `idle` | `#1a1a1a` `#242424` `#d4f53c` `#8a8a8a` `#e8e8e8` `#2dd4bf` `#7d7d7d` | Hex colours (`#rgb`, `#rrggbb`, with alpha too). Applied as CSS variables at startup. `working`, `done` and `idle` colour the state pill and the card's left border (needs-you colours still win on cards). |

The parser reads only this TOML subset (strings, numbers, booleans, one-line string arrays, `[theme]`).

Fonts: Inter and JetBrains Mono are bundled (`huddled/src/assets/fonts`, SIL OFL licences alongside). Mascots are [blobatar](https://github.com/Alain00/blobatar) faces (MIT, `blobatar` + `@blobatar/svelte`): one face per session id (and per subagent id), no backdrop, an expression per state (working `thinking`, waiting `surprised`, done `happy`, idle `sleepy`, error `sad`, ended dimmed with eyes parked). Waiting agents, and the face in the detail header, follow the pointer with their eyes (`@blobatar/svelte/gaze`; the driver only runs while the pointer moves). Faces under 24 px (subagent strips) are static. Mascot animations and gaze stop under `prefers-reduced-motion`.

Emotions and reactions are event-driven (a face or a CSS keyframe set once, no loops). Sticky faces from the chips, over the state face: Risky `scared`, Loop or 3+ Failures `mad`, fewer Failures `unsure`, Compacting or ctx above 80 % `sick`. Brief faces (~2 s) when the signal first appears: Tests pass `smug`, Pushed / PR `wink`, a thank-you `love` after you Allow or answer. One-shot motions: done hops, error shakes, a deny slumps, a session that goes away waves for 400 ms before its card leaves, waking from idle stretches. Hover winks, clicking the face pets it (`love`; it does not open the detail), opening the detail makes it `shy`. After 5 min idle (counted from when the widget first saw it idle) it gets a Zzz. Faces morph into each other through blobatar's own transitions. Each list row and card shows a state pill (working with a pulsing dot and `3/5` todos, done teal check, idle moon, error red) and a left border in the state colour; the lime/orange/red/blue/purple needs-you border replaces it on cards.

## Limits

Crashed sessions (no `SessionEnd`) are pruned after 12h of silence. Collapse state is not persisted.

## Game mode (KDE Plasma 6 / Wayland)

- `kwin/agent-huddle-gamemode/` is a KWin script installed by `make install` into `~/.local/share/kwin/scripts/` and enabled in `kwinrc`. It minimizes the "Agent Huddle" window while the active window is fullscreen and restores it afterwards (only if it minimized it). `make uninstall` disables and removes it.
- Silence: right before a sound or `notify-send`, `huddled` asks KWin whether the active window is fullscreen (and not Agent Huddle). KWin scripts cannot return values, so a one-shot script (same D-Bus path as jump/raise) prints a nonce-tagged line that is read back from the user journal (`journalctl --user`). No polling: it only runs when something would make noise, and the answer is cached for 2 s. If the probe fails it counts as "no game". Feral `gamemoded` is not used.
- Nothing is queued: the needs-you tags stay on the cards. When a later event or the 30 s tick finds no game, one "N sessions need you" notification is sent, only if something was silenced and tags are still present.
- The daemon never shows or focuses the window on events (that would steal focus from the game).
