<p align="center"><img src="huddled/src-tauri/icons/icon.svg" alt="Agent Huddle logo: three Blobatar mascots in a huddle" width="128"></p>

# Agent Huddle

https://github.com/user-attachments/assets/c86ffac9-a8a3-4552-bd4f-5c6745b753de

**A small always-on-top widget that watches every Claude Code session you run.** Each agent gets a card with a little companion. When one needs you (a permission, a question, a plan to approve), you answer it from the widget, without leaving your editor or your game.

Linux (Wayland or X11). Best on KDE Plasma.

## What it does

| | |
|---|---|
| **One card per agent** | Its task, what it is doing now, its todo progress, model and PR. The mascot shows its mood: busy, waiting for you, done, stuck. [Screenshot](docs/screenshots/list.png) |
| **Answer from the widget** | Allow, Deny or *Allow always* on permission prompts; a risky command needs a second click. Approve plans, pick answers to questions, or reply in free text. When Claude lists things you must check or do (a `<huddle-todo>` block), the card says *For you* and the detail shows a checklist with a **Verified** button. [Permission](docs/screenshots/permission.png) · [Question](docs/screenshots/question.png) |
| **Open any agent** | Its last reply in a speech bubble, its progress ring, and its subagents; click one to read its full report. [Detail](docs/screenshots/detail.png) · [Subagent](docs/screenshots/subagent.png) |
| **Follow the PR** | The PR label shows CI running, passed or failed. A failure alerts you once, and **Send to agent** hands it over; a switch per agent sends failures on its own, at most twice per PR. Unresolved review comments are counted and listed: tick the ones to send. Once CI is green, **Merge** (two clicks) finishes the job, never past branch protection. An agent with several open PRs shows them all, each with what it changes and its own Merge. Needs `gh`. |
| **From request to merge** | Reply to a busy agent and the message is sent when its turn ends. *Changes* in the detail shows its diff. *Loose ends* on a project lists work left uncommitted, not pushed or without a PR, and removes the worktrees and local branches of merged PRs once you confirm the list. |
| **Catch up fast** | One-click summary per agent, *Summarize all*, and Recent sessions you can resume. [Digest](docs/screenshots/digest.png) |
| **Make it yours** | Sizes Compact / Wide / Big / Huge, scale, sounds, wait times, accent color, all from ⋯ → Settings. [Settings](docs/screenshots/settings.png) |
| **Stays out of the way** | Hides and keeps quiet while a fullscreen game runs (KDE), global shortcuts to answer the oldest request. |

## Install

1. **Dependencies.** Rust (`rustup`), Node 22+ and `pnpm` (`npm i -g pnpm`), plus your distro's WebKitGTK packages:
   - Debian/Ubuntu: `sudo apt install build-essential curl pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev jq python3 nodejs`
   - Fedora: `sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel openssl-devel jq python3 nodejs`
   - Arch: `sudo pacman -S base-devel webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg openssl jq python nodejs`
2. **Build and install:**
   ```sh
   git clone https://github.com/Djangss/agent-huddle && cd agent-huddle
   make install
   systemctl --user daemon-reload && systemctl --user enable --now huddled
   ```
   This copies the binaries to `~/.local/bin`, adds Agent Huddle's hooks to `~/.claude/settings.json` (your own hooks are kept) and starts the widget. Details: [what `make install` changes](docs/DEVELOPMENT.md#what-make-install-changes).
3. **Keep it on top.** Wayland apps cannot put themselves above other windows, so add one rule:
   - KDE Plasma: System Settings > Window Management > Window Rules > Add New. Match Window title "Agent Huddle" (exact), then set Keep above = Force Yes, No titlebar and frame = Force Yes, Position = Remember.
   - Hyprland: `windowrulev2 = pin, float, title:^(Agent Huddle)$`
   - GNOME (Wayland): start it with `GDK_BACKEND=x11`.

New Claude Code sessions show up in the widget on their own. To remove everything: `make uninstall`.

## Use it

- **Click a card** to open the agent; **Esc** goes back.
- **Lime means it needs you.** Answer on the card, or press **Meta+Alt+A** / **Meta+Alt+D** (KDE) to allow or deny the oldest request from anywhere.
- **Several need you at once?** Click the lime **N need you** pill, press **f**, or press **Meta+Alt+T** (KDE): triage shows one request at a time, oldest first, and the next arrives after each answer (**a** / **d**, **1-9** then **Enter**, **s** to skip, **Esc** to leave).
- **Pet a mascot** by clicking it.
- **⋯ menu**: New session, Recent, Summarize all, Tell all agents (one message to every agent, or a standing instruction added to every prompt), Settings, size.

### Keyboard

While the widget has focus (ignored while typing in a field):

| Keys | Does |
|---|---|
| ↓ / ↑ or j / k | Move over the cards (an open detail follows) |
| Enter | Open the highlighted card's detail |
| 1-9 | Open the Nth card's detail |
| Esc | Back |
| t | Jump to its terminal |
| r | Reply to the agent under the pointer, else the highlighted one, else the open detail (also opens on hover; any agent in tmux with no pending dialog). In the field, ↑ recalls your last message |
| a / d | Allow / Deny the pending permission (plans: Approve / Keep planning); a risky command needs `a` twice within 3 s |
| f | Triage: answer every waiting agent one by one. In triage: a / d / A (Allow always), 1-9 pick, Enter send, r reply, s or Space skip, t terminal, Esc leave |
| m | Mic: dictate into the session, or talk to a voice agent |
| x | Close the session (press twice within 3 s) |
| Ctrl+= / Ctrl+- | Next / previous size preset (Compact, Wide, Big, Huge) |

Actions apply to the open detail, else to the highlighted card.


## Troubleshooting

- **Widget looks broken or vanishes on Wayland.** On start, `huddled` checks that GTK can get OpenGL on Wayland. If not, it logs `GL unavailable on Wayland (...); using XWayland` and runs through XWayland. Set `GDK_BACKEND` yourself to skip the check.
- **"Claude Code x.y.z is newer than the version Agent Huddle was checked on".** Shown once per new version. If something looks off, run the `huddle-verify-hooks` check (see [How it works](docs/HOW-IT-WORKS.md)).

## Learn more

- [Configuration](docs/CONFIG.md): every key of `config.toml`.
- [How it works](docs/HOW-IT-WORKS.md): hook payloads, tags, summaries, game mode, shortcuts.
- [Phone and remote access](docs/REMOTE.md): the widget as an installable web app behind your own proxy.
- [Development](docs/DEVELOPMENT.md): build, test, simulate agents, re-record the demo.
