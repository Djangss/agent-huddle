# Use Agent Huddle from your phone

huddled can serve the widget over HTTP and WebSocket, so a browser (and an installed PWA on a phone) shows the same list, details and answers. It is **off by default**: with `[remote]` unset, huddled opens no port.

## The risk

Allowing a permission from the phone is the same as allowing it at the desk: whoever reaches this server can make your agents run commands on your PC. Treat the address like an SSH login. huddled does not do TLS or sign-in itself; you put a reverse proxy or a private network in front of it.

## Configuration

Table `[remote]` in `config.toml`:

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Start the server. |
| `bind` | `"127.0.0.1:7878"` | Address and port to listen on. `0.0.0.0` and `[::]` are refused unless `force_bind = true`. |
| `force_bind` | `false` | Accept `0.0.0.0` / `[::]`. Only if a firewall limits who can connect. |
| `secret` | generated | Shared secret every request must carry. Written to `config.toml` (mode 0600) the first time `enabled` is true and the key is empty; the log says so but never prints it. An empty secret rejects everything. |
| `secret_header` | `"x-huddle-secret"` | Header carrying the secret. |
| `root` | none | The only folder tree where the web may start sessions, browse folders or clean up merged worktrees. Without it, New session from the web is refused. |
| `allowed_users` | `[]` | If set, the user header must match one (case-insensitive). |
| `user_header` | `"x-auth-request-email"` | Header your proxy fills with the signed-in user. |
| `terminal` | `false` | Serve a terminal on the PC to the web page. A full shell: see below. |
| `local_bind` | none | A second listener for a browser on the same PC, such as `"127.0.0.1:7879"`. See [On this PC](#on-this-pc-without-a-proxy). |

```toml
[remote]
enabled = true
bind = "127.0.0.1:7878"
root = "~/Project"
allowed_users = ["me@example.com"]
```

Restart huddled after changing it.

## On this PC, without a proxy

To open the web view (the desktop layout with the sidebar) in a browser on the PC that runs huddled, set `local_bind`:

```toml
[remote]
local_bind = "127.0.0.1:7879"
```

Restart huddled, then open `http://localhost:7879`, or click the open-in-browser button in the widget header (shown only when `local_bind` is set). `localhost` is a secure context, so the browser can install it as an app over plain HTTP. It works with or without `enabled`.

This listener asks for no secret and no user header. It takes a loopback address only (`127.0.0.1`, `[::1]`). Each request must name this PC in its `Host` header (`localhost`, `127.0.0.1` or `[::1]`), which stops a web page whose DNS points at 127.0.0.1. The origin check below applies too.

Any program on the PC can reach it, under any user account. Use it on a personal machine only. On a shared machine or a server, use `bind` behind a proxy.

## The locks

1. **Bind address.** Listen on loopback or a private interface, never on every network.
2. **Secret header.** Browsers cannot add headers to a WebSocket, so your proxy injects it. Without it: 401.
3. **User allowlist** (optional). A second check on who your sign-in says you are, so another user of the same identity provider cannot get in.
4. **Root.** `new_session` and `complete_path` only accept folders inside `root`, after resolving `..` and symlinks, also for `resume`. `clean_merged`, which deletes, needs the repo and every worktree folder inside it too. There is no flag to skip permission prompts.

Only the commands the widget needs are served (`POST /api/<command>`); desktop-only ones (jump, open terminal, sounds, settings) answer 404. Events arrive on the WebSocket `GET /api/events`. Pasted images are capped at 10 MiB; in the web page the paperclip next to Send picks photos or files. An image in another format (HEIC) or over the cap is re-encoded to JPEG first; any other file (`POST /api/save_upload`, up to 100 MiB) is saved under its own name in `~/.cache/agent-huddle/upload/<time>/`, and its path goes into the reply.

In the detail view, tap the model name at the bottom to change the session's **model** or **effort** (`POST /api/set_model`, tmux sessions at their prompt only). The change is for that session: the default for new sessions is put back.

When the CI of an agent's PR fails, **Send to agent** (`POST /api/send_ci`) types a fixed message into its session, queued while it is busy. `POST /api/set_ci_auto` is the switch that sends failures automatically. `POST /api/send_review` sends the review comments you ticked, by id: the text comes from the PC, never from the request. `send_ci` and `send_review` name the PR by `url`, which must be one the agent follows.

**Merge** (`POST /api/merge_pr`) merges one of an agent's PRs (`url`, refused if the agent does not follow it) at the commit the page showed, after a second tap. Only for a session whose repo is under `root`; without `root` it is refused.

**Changes** in the detail view (`POST /api/changes`) shows a session's diff, only when its repo is under `root`.

`GET /api/file?id=<session>&path=<path>` downloads any regular file under `root` (a relative path starts in that session's folder), up to 200 MiB. In the web page, a file path in a message's inline code is underlined: tap it to read it in full (Markdown formatted, other text as is, up to 1 MiB), with a Download button. A plan waiting for approval has **Read full plan**, which opens the same reader. The file is always sent as an attachment with `Content-Security-Policy: sandbox`, and the reader shows it as escaped text, so an HTML or SVG file an agent wrote cannot run on this origin.

**Clean up** in Loose ends (`POST /api/clean_merged`) deletes merged branches and their worktrees on the PC, only when the repo and every worktree folder are under `root`. The same checks as on the desktop run again before each deletion ([what is kept](HOW-IT-WORKS.md)).


Browser requests whose `Origin` does not match `X-Forwarded-Host` (or `Host`) get 403, a guard against cross-site requests. The proxy must keep `Host` or set `X-Forwarded-Host`; Caddy does both by default. Otherwise the app's own calls fail with 403.

## On a computer

From 900 px wide the page works like an inbox: a sidebar, the list, and the open agent.

- **List:** one group per project, and agents keep their place: a request shows as a coloured tag on its row. A lime dot marks a reply you have not opened yet (kept in this browser).
- **Requests** are answered in the open agent. After your answer the next request opens, unless you have a reply half written.
- **Story:** one chapter per message, with what the agent looked at, changed, ran, checked, decided and delivered. The line above it shows the stages that happened (issue, plan, code, tests, PR, CI, merge); click one to see its step. It comes from hook events by fixed rules: nothing is summarized or guessed. Tests marked `?` ran before the last change, did not finish, or had their result hidden by a pipe. The PC keeps the last 20 messages per session in `~/.local/state/agent-huddle/story/`, without tool output, and deletes files untouched for 30 days when huddled starts.
- **Reply:** Enter sends, Shift+Enter starts a new line, Esc leaves the field and keeps the text.

Press `?` for all keys, and to change them in this browser. To give the agent more room:

| Key | Button | What it does |
|---|---|---|
| `b` | **Compact**, at the bottom of the sidebar | The sidebar shrinks to icons and counts. |
| `l` | Double chevron, top right of the list | While an agent is open, the list shrinks to its mascots. |
| `t` | **Terminal** in the sidebar | Shows or hides the terminal. While you type in a shell, every key goes to it: press `Esc` twice quickly to leave it, then `t` hides it. |
| `z` | Arrows in the header | Focus: only the open agent. `Esc` leaves focus, a second `Esc` closes the agent. |

The browser remembers the first two; focus always starts off.

## Terminal (`terminal = true`)

The web page gets a terminal (xterm.js): a bottom panel with tabs on a computer, full screen with a key bar (Ctrl, Esc, Tab, arrows, ^C) on a phone, from **Terminal** in the sidebar or the menu. The Run and Play buttons of one-line code blocks open a new tab with the command typed, or run. `sudo` and anything interactive work.

**This is a full shell on your PC, as your user**, behind the same locks as the rest (secret, user allowlist, origin check). Turn it on only with a sign-in you trust, as you would SSH.

Each tab is a tmux session named `huddle-web-<tab>`, started in the folder of the open agent (else `root`, else home), so a dropped connection or a sleeping phone leaves the shell running and the page re-attaches. Closing a tab, or `exit`, ends its session. The clipboard button copies the selection, or else the tab's history (last 1000 lines, read with `tmux capture-pane`): tmux has the mouse, so select with Shift+drag; Ctrl+Shift+C copies the selection too. The socket is `GET /api/term?name=<tab>` (404 while `terminal` is off).

## Recipe 1: only your PC and your phone (Tailscale)

Both in the same tailnet. Everything runs on the PC.

1. huddled on `127.0.0.1:7878` (the defaults plus `enabled` and `root`). Read the secret: `grep '^secret' ~/.config/agent-huddle/config.toml`.
2. A local Caddy that adds the secret (`tailscale serve` cannot add headers). `Caddyfile`:
   ```
   :8080 {
       bind 127.0.0.1
       reverse_proxy 127.0.0.1:7878 {
           header_up X-Huddle-Secret {env.HUDDLE_SECRET}
       }
   }
   ```
   Run it with `HUDDLE_SECRET=<the secret> caddy run --config Caddyfile --adapter caddyfile`.
3. HTTPS for the phone: `tailscale serve --bg --https=443 http://127.0.0.1:8080`.
4. On the phone, open `https://<your-pc>.<tailnet>.ts.net`, then Add to Home Screen.

The tailnet is the sign-in here: anyone in it can use the page, so keep the tailnet yours or limit it with an ACL.

## Recipe 2: a public HTTPS name with sign-in (reference setup)

A small server (a VPS) is the front door; your PC is not exposed to the internet.

```
phone --HTTPS--> proxy (huddle.example.com) --sign-in--> OIDC provider
                    | signed in, + secret header
                    +--private network--> huddled on the PC (100.64.0.10:7878)
```

- **Private network** between the proxy and the PC (Tailscale, WireGuard). huddled binds to the PC's address on it (`bind = "100.64.0.10:7878"`); its firewall or ACL lets only the proxy reach that port. This is what keeps the secret header and the user header trustworthy.
- **Sign-in** with any OIDC provider through `oauth2-proxy` (the author's setup uses Pocket ID with a passkey, but any provider works).
- **Proxy** (Caddy shown): ask oauth2-proxy first, add the secret, forward to the PC. WebSockets pass through `reverse_proxy` as is.
  ```
  huddle.example.com {
      forward_auth oauth2-proxy:4180 {
          uri /oauth2/auth
          copy_headers X-Auth-Request-Email
      }
      # the provider may have other users: only you
      @other not header X-Auth-Request-Email me@example.com
      respond @other 403
      reverse_proxy 100.64.0.10:7878 {
          header_up X-Huddle-Secret {env.HUDDLE_SECRET}
      }
  }
  ```
  If your oauth2-proxy answers 401 instead of redirecting, add the redirect your setup already uses for other sites.
- **huddled** also checks the user, so a mistake in the proxy is not fatal:
  ```toml
  [remote]
  enabled = true
  bind = "100.64.0.10:7878"
  root = "~/Project"
  allowed_users = ["me@example.com"]
  ```

Check the whole chain from the proxy host: `curl -s -X POST -H "X-Huddle-Secret: $HUDDLE_SECRET" http://100.64.0.10:7878/api/get_sessions` prints JSON, and the same without the header prints `unauthorized`. `scripts/remote-smoke` runs these and more against a running huddled.

## Install on the phone

Open the HTTPS address, sign in, then **Add to Home Screen** (iOS Safari: Share; Android Chrome: menu, Install app). The page needs HTTPS to install.

- **iOS:** sign-in in the installed app can bounce out to Safari. If the app opens to a sign-in loop, sign in once in Safari first, or use the page as a Safari bookmark.
- The manifest is fetched with your sign-in cookie (`crossorigin="use-credentials"`), so a cookie-based proxy works.
- While the PC is off or asleep the app shows "PC unreachable" and reconnects by itself.

## Dictation

With `dictation = true` on the PC ([CONFIG.md](CONFIG.md)) the reply box and the first prompt of a new session in the page have a microphone. **Your voice goes to the PC, and from there to Anthropic**: the page says so while it listens. It can be switched on only at the PC. How it works: [Dictation on the phone](HOW-IT-WORKS.md#dictation-on-the-phone).

No button? The page must be open over HTTPS (or on localhost), and the PC needs `pw-cat`. "The microphone is blocked for this page" means that the browser or a proxy header refused it.

`huddled` itself sends no header that blocks the microphone. Your proxy must:

- pass the WebSocket `GET /api/dictation`, like `/api/events`, with the same secret and user headers;
- if it sets `Permissions-Policy`, allow `microphone=(self)`;
- if it sets a `Content-Security-Policy`, allow scripts from `'self'` and connections to `'self'` and to `wss://` on your own address.

The socket has the locks above, and more: a request without an `Origin` is refused as well (403), an unknown session gets 404 (no session, an empty `id`, is the New session form), a message over 16 KiB or more sound than real time ends the recording, one page records at a time, and nothing starts on the PC before all checks have passed.

## Notifications (Web Push)

The installed app can notify the phone when an agent needs you (a permission, a question, a form), even when the app is closed.

1. Install the app on the Home Screen first. iOS (16.4+) offers notifications only there, not in a Safari tab.
2. In the app: menu, **Notifications**. Allow when the phone asks.
3. Tap a notification to open that agent.

- In **Settings** (menu on a phone, sidebar on a computer) choose what this device is told: permissions and plans, questions and to-dos, errors and limits, CI and PR reviews, and "Agent finished" (off at first). The same panel sets the device's text size (touch screens) and accent color. Nothing there changes the PC.
- One notification per new request, the same one that plays the attention sound on the PC. Game mode does not hold it back.
- None while a page of the app is on screen (any device): you already see the card.
- huddled keeps its VAPID key and the subscriptions in `~/.local/state/agent-huddle/push.json` (mode 600). Delete that file to start over: every device must then turn Notifications on again.
- Pushes go from the PC to the phone vendor's push service (Apple, Google, Mozilla) with curl; the proxy in front of huddled is not involved. Their content is encrypted for the device.
- Nothing arrives? Check iOS Settings, Notifications, Agent Huddle, and `journalctl --user -u huddled | grep push`.
