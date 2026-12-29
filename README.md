<p align="center"><img src="huddled/src-tauri/icons/icon.svg" alt="Agent Huddle logo: three Blobatar mascots in a huddle" width="128"></p>

<h1 align="center">Agent Huddle</h1>

<p align="center"><b>A small always-on-top widget that watches your Claude Code and Codex CLI sessions.</b></p>

https://github.com/user-attachments/assets/4554f50c-bace-4068-b695-b344a007b504

Each agent gets a card and a little mascot. When one needs you (a permission, a question, a plan to approve), you answer from the widget, without leaving your editor or your game.

Runs on Linux (Wayland or X11), best on KDE Plasma. Supports [Claude Code](https://docs.anthropic.com/en/docs/claude-code) and Codex CLI. Not affiliated with Anthropic or OpenAI.

## Features

- **One card per agent.** Its task, what it is doing now, todo progress, model and PR. The mascot shows its mood: busy, waiting for you, done, stuck. ([screenshot](docs/screenshots/list.png))
- **Answer from the widget.** Allow, Deny or *Allow always* on permissions (a risky command needs a second click), approve plans, pick answers, or reply in free text. When Claude lists things for you to check (a `<huddle-todo>` block), the card says *For you* and shows a checklist, whose ticks can go with your reply. ([permission](docs/screenshots/permission.png), [question](docs/screenshots/question.png))
- **Open any agent.** Its last reply, progress ring and subagents; click a subagent to read its full report. ([detail](docs/screenshots/detail.png), [subagent](docs/screenshots/subagent.png))
- **Follow the PR.** CI status on the card, an alert on failure and **Send to agent** to hand it over (or let it send failures on its own, at most twice per PR). Pick unresolved review comments to send. **Merge** once CI is green, never past branch protection. Needs `gh`.
- **From request to merge.** A reply to a busy agent is sent when its turn ends. *Changes* shows its diff. *Loose ends* lists uncommitted, unpushed or PR-less work, and cleans up worktrees and branches of merged PRs once you confirm.
- **Catch up fast.** One-click summary per agent, *Summarize all*, and recent sessions you can resume. ([digest](docs/screenshots/digest.png))
- **Talk instead of typing.** Optional microphone in the reply box and in the first prompt of a new session, on the desktop and on the phone, written by Claude Code's own dictation: the words show while you talk. Your voice goes to Anthropic; off by default. ([how](docs/HOW-IT-WORKS.md#dictation))
- **Make it yours.** Four sizes, scale, sounds, wait times and accent color in ⋯ → Settings. ([settings](docs/screenshots/settings.png))
- **Stays out of the way.** Hides and keeps quiet while a fullscreen game runs (KDE). Global shortcuts answer the oldest request, or start dictating (**Meta+Alt+M**).
- **On your phone.** Optional installable web app behind your own proxy: see [Remote access](docs/REMOTE.md).

## Install

1. **Dependencies:** Rust (`rustup`), Node 22+, `pnpm` (`npm i -g pnpm`) and your distro's WebKitGTK packages.
   - Debian/Ubuntu: `sudo apt install build-essential curl pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev jq python3 nodejs`
   - Fedora: `sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel openssl-devel jq python3 nodejs`
   - Arch: `sudo pacman -S base-devel webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg openssl jq python nodejs`
2. **Build and install:**
   ```sh
   git clone https://github.com/Djangss/agent-huddle && cd agent-huddle
   make install
   systemctl --user daemon-reload && systemctl --user enable --now huddled
   ```
   This copies the binaries to `~/.local/bin`, adds Agent Huddle's hooks to `~/.claude/settings.json` (your own hooks are kept) and starts the widget. See [what `make install` changes](docs/DEVELOPMENT.md#what-make-install-changes). If the `codex` CLI is installed, it also adds the hooks to `~/.codex/hooks.json`. Codex runs them only after you trust them once: choose **Trust all and continue** when Codex asks at startup.
3. **Keep it on top.** On by default; turn it off in Settings > **Always on top**.
   - KDE Plasma: nothing to do. If you made a window rule for an earlier version, delete it: it matches the title, so it also raises the web app.
   - Hyprland: `windowrulev2 = pin, float, class:^(huddled)$`
   - GNOME (Wayland): start it with `GDK_BACKEND=x11`.

New Claude Code and Codex CLI sessions appear in the widget on their own. To remove everything: `make uninstall`.

## Use it

- **Click a card** to open the agent; **Esc** goes back.
- **Lime means it needs you.** Answer on the card, or press **Meta+Alt+A** / **Meta+Alt+D** (KDE) to allow or deny the oldest request from anywhere.
- **Several waiting?** Click the lime **N need you** pill, press **f**, or **Meta+Alt+T** (KDE) for triage: one request at a time, oldest first.
- **⋯ menu:** the same places as the sidebar of the desktop page: Agents, Needs you, New session, Recent, Summarize all, Tell all agents (one message, or a standing instruction added to every prompt), Settings and Keys. Below them: Needs me only, size and Mute.
- **Start a session** with the + beside a project. Pick Claude Code or Codex to start immediately, or choose **Configure session…** to set a model and first prompt with the project already selected.
- **Open preview links** by clicking an HTTP or HTTPS address in an agent reply, including Markdown links and local development URLs with a port.
- **Launching Codex** keeps the same mascot through folder approval and the first prompt. When Codex asks for folder access, you can answer in Huddle or in the terminal.
- **Pet a mascot** by clicking it in an opened agent.

### Codex CLI

Choose **Codex** in **New session** for a dedicated tmux pane. An external session using the shared Codex daemon can report activity, but Huddle cannot target its terminal for replies or model changes. For an external tmux pane, start `codex --no-daemon`.

- In an idle session's details, click the model to change model or effort for this session. Reply suggestions use the local Codex model cache. The context gauge appears when the rollout reports a token count and window size.
- **Recent** resumes with the original CLI. **Summarize** shows a local excerpt of the latest Codex exchange and outstanding checklist items. It does not send the Codex transcript to Claude.

### Keyboard

The same keys work in the widget, on the desktop page and on a phone with a keyboard. Press `?` to list them, and click one there to change it: any key or combination, on this device only; a key already in use swaps with it. Arrows, Enter, Esc, Tab, Space and 1-9 stay as they are. The keys need the focus to be on Huddle and not in a text field, and they act on the open agent, else on the highlighted card: the one you moved to with the arrows or point at, whichever came last.

| Keys (defaults) | Does |
|---|---|
| ↓ / ↑ or j / k | Move over the cards (an open detail follows) |
| Enter, 1-9 | Open the highlighted, or the Nth, card. On an open question, 1-9 pick an option and Enter sends it (also from the "Other…" field, and from the card once an option is picked) |
| Esc | Leave the text field (the text stays), else go back |
| a / d / A | Allow / Deny / Allow always (plans: Approve / Keep planning). A risky command needs `a` twice within 3 s. A request that just appeared or moved takes an answer after half a second |
| s | Open the next request |
| f | Triage: the requests one by one, with the same keys. `s` or Space skips, Esc leaves. On the desktop page it opens the oldest request |
| r | Reply. ↑ in the field recalls your last message |
| m | Dictate a reply, or stop dictating a new session's first prompt. `m` again stops, Enter stops and sends, Esc discards. Only when dictation is on |
| t | Widget: jump to its terminal. Browser: show or hide the [web terminal](docs/REMOTE.md#terminal-terminal--true) |
| x | Close the session (twice within 3 s) |
| Ctrl+= / Ctrl+- | Widget: next / previous size |

The desktop page has [three more](docs/REMOTE.md#on-a-computer) for its layout.

## Troubleshooting

- **Widget looks broken or vanishes on Wayland.** At start, `huddled` checks that GTK gets OpenGL on Wayland. If not, it logs `GL unavailable on Wayland (...); using XWayland` and runs through XWayland. Set `GDK_BACKEND` yourself to skip the check.
- **"Claude Code x.y.z is newer than the version Agent Huddle was checked on".** Shown once per new version. If something looks off, run the `huddle-verify-hooks` check (see [How it works](docs/HOW-IT-WORKS.md)).

## Learn more

- [Configuration](docs/CONFIG.md): every key of `config.toml`.
- [How it works](docs/HOW-IT-WORKS.md): hook payloads, tags, summaries, game mode, shortcuts.
- [Phone and remote access](docs/REMOTE.md): the widget as an installable web app behind your own proxy.
- [Development](docs/DEVELOPMENT.md): build, test, simulate agents, re-record the demo. Issues and pull requests welcome.

## License

MIT. See [LICENSE](LICENSE). Mascots by [Blobatar](https://github.com/Alain00/blobatar) (MIT); fonts Inter and JetBrains Mono (OFL).
