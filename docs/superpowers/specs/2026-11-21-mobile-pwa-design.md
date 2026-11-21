# Mobile PWA: the huddle widget on the phone

## Intent

Drive every agent running on the PC from the phone, without ever opening a terminal. The widget already covers the whole loop (list, detail, history, answers, permissions, new sessions), so the phone gets the same app, installed as a PWA.

## Goals

- The huddled UI (Svelte) runs in the phone browser and installs as a PWA.
- Live state: sessions list, detail, recent history, digest and summaries, usage, toasts.
- Actions: `answer` (permissions and questions), `say`, `summarize`, `digest`, `new_session` (with `recent_dirs`, `complete_path`), `close_session`, `get_recent`, `save_paste` (images from the phone).
- Sign in with the existing Pocket ID (passkey); reachable from anywhere (Wi-Fi or 4G) with nothing but a browser on the phone.

## Non-goals (v1)

- Desktop-only commands: `jump`, `open_shell`, `size_step`, `set_hit_area`, `get_size`, sounds (`list_sounds`, `set_sound`, `preview_sound`, `toggle_mute`), `open_config`, `open_url` on the PC. Hidden in the web build.
- Voice: `talk` / `dictate` use the PC microphone. Phone-side voice is a later issue.
- Web Push notifications ("an agent is waiting"). Later issue; the PWA only shows state while open.
- Multi-user: one owner, one PC.

## Anti-goals

- Any path where huddled is reachable without both the Pocket ID login and the shared secret. Approving a permission remotely is remote code execution on the PC.
- Forking the UI: the phone runs the same components, not a second app to maintain.
- New code on the VPS. Config only.

## Constraints (found in the code and on the VPS)

- Frontend talks to Rust through Tauri: `invoke` from `@tauri-apps/api/core` in 15 files, about 35 commands (`huddled/src-tauri/src/main.rs`), and events via `listen`: `sessions`, `toast`, `triage`, `usage`, `config`, `muted`, `shown`, `size`, `recording`.
- No web server in huddled today (`huddled/src-tauri/Cargo.toml` has only tauri, window-state, gtk).
- `say` refuses when `!can_reply()` (`huddle-core/src/lib.rs:496`) with "answer in the terminal". On the phone that message must say what to do instead (wait, or answer the pending card), not send the user to a terminal.
- PWA install needs HTTPS (secure context).
- VPS (Hetzner, `ssh hetzner`): Caddy in Docker (`norish-caddy-1`, `/opt/norish/Caddyfile`) already fronts Pocket ID (`auth.mijotez.me`) through `oauth2-proxy` with reusable snippets `oauth2` and `sso` (forward_auth, strips client identity headers, cookie on `.mijotez.me`). `OAUTH2_PROXY_EMAIL_DOMAINS=*`: any Pocket ID user passes.
- Tailscale is on the PC (`thor`, 100.115.126.77) and the iPhone, not on the VPS.

## Approaches

- **A. PC only, phone in the tailnet.** huddled serves the PWA, `tailscale serve` gives HTTPS. Fewest parts, but Tailscale needed on the phone and Pocket ID unused.
- **B. VPS as front door, Tailscale between VPS and PC (picked).** Caddy on the VPS terminates TLS on `huddle.mijotez.me`, gates with Pocket ID via the existing `oauth2`/`sso` snippets, proxies over the tailnet to huddled. Config only on the VPS, phone needs only a browser, two locks.
- **C. VPS relay, no VPN.** huddled dials out a WebSocket to a relay on the VPS. No VPN, but a relay service to write and maintain.

Picked B: uses what already exists (Pocket ID, Caddy, oauth2-proxy, Tailscale), zero code on the VPS, defense in depth.

## Design

```
phone (PWA) --HTTPS--> Caddy huddle.mijotez.me --forward_auth--> oauth2-proxy --> Pocket ID
                          | (authed, + X-Huddle-Secret)
                          +--tailnet--> huddled :<port> on 100.115.126.77 (thor)
```

0. **Modular by design.** huddled knows nothing about Tailscale, Caddy, Pocket ID or `mijotez.me`. It exposes a plain HTTP server configured in huddle's config file, so anyone can put their own front door before it (Caddy, Traefik, nginx, `tailscale serve`, Cloudflare Tunnel; any OIDC provider or none). Config keys (names left to the builder):
   - `remote.enabled` (default off), `remote.bind` (address:port, e.g. a tailnet IP; refuse `0.0.0.0` unless explicitly forced), `remote.secret` (generated on first enable), `remote.secret_header` (default `X-Huddle-Secret`).
   - `remote.root`: the only directory tree `new_session` and `complete_path` accept from the web (default: none, so new sessions from the phone stay off until set).
   - Optional `remote.allowed_users` + `remote.user_header` (e.g. `X-Auth-Request-Email`): huddled also refuses requests whose identity header is not listed. A third lock that works with any proxy that forwards identity.
   My deployment (Hetzner + Caddy + oauth2-proxy + Pocket ID) ships only as a documented example (`docs/REMOTE.md`), never as code or defaults.
1. **huddled web server.** A small HTTP + WebSocket server inside the huddled process, bound only to `remote.bind`. Every request must carry the shared secret header; otherwise 401. Routes:
   - `GET /` and assets: the same Vite bundle, built for web, plus manifest and service worker.
   - `POST /api/<command>` with JSON args, returns JSON. Command bodies move out of the `#[tauri::command]` wrappers into plain functions taking the shared state; the Tauri handler and the HTTP handler both call them (one implementation). Allowlist: the commands in Goals plus what the app calls at boot (`get_sessions`, `get_usage`, `get_theme`, `demo_mode`, `get_filter`/`set_filter`, `get_flag`/`set_flag`). Everything else 404.
   - `new_session` and `complete_path` from the web: path must canonicalize inside `remote.root`; no permission bypass mode. `save_paste` capped in size.
   - `GET /api/events` (WebSocket): pushes the same events the app emits (`sessions`, `toast`, `triage`, `usage`, `config`, `theme`). Browsers can't set headers on a WebSocket; the proxy injects the secret.
   - Phone and desktop answering at once: first wins through the existing reducer; the other side sees it in the next `sessions` event. No extra conflict handling.
2. **Frontend transport shim.** One module exporting `invoke` and `listen`: Tauri when `window.__TAURI_INTERNALS__` exists, else fetch / WebSocket. The 15 files import from it instead of `@tauri-apps/api/*`. In web mode, desktop-only getters (`get_size`, `get_muted`, `get_dictate`) return defaults locally; desktop-only buttons and Settings hide. The WebSocket reconnects with backoff and refetches `get_sessions` on reconnect (events carry full snapshots); while down, a banner says "PC unreachable".
3. **Mobile layout.** Same components, laid out for a phone portrait screen (full width cards, detail as a full screen view, touch targets at least 44 px). No click-through / hit-area logic in the web build.
4. **PWA.** Web manifest (name, Blobatar icon, `display: standalone`), minimal service worker (app shell cache only; no offline actions).
5. **`docs/REMOTE.md`.** How to expose huddled: the config keys, the security model (bind, secret, identity allowlist, root), and two recipes: the simplest (`tailscale serve` on the PC, phone in the tailnet) and the reference one below.
6. **Reference deployment (mine, config only, not in the code).**
   - Tailscale on the VPS host (or a sidecar for the Caddy container), so Caddy reaches `thor` (100.115.126.77). I run it over `ssh hetzner`; the user approves the new node in Tailscale.
   - Tailnet ACL: only the VPS node may reach `thor:<port>`.
   - Caddyfile: a `huddle.mijotez.me` site using `import oauth2` and `import sso`, `reverse_proxy` to the tailnet address, `header_up X-Huddle-Secret <secret>`. WebSocket passes through `reverse_proxy` as is.
   - Owner only: Pocket ID has other users, so the site checks `X-Auth-Request-Email` in Caddy, and huddled's `remote.allowed_users` checks it again.
   - DNS record for `huddle.mijotez.me`.

## Decided by the user

- Approach B (VPS + Pocket ID, Tailscale between VPS and PC).
- Pocket ID for sign-in; host the entry point on the Hetzner VPS.
- Full widget feature set on the phone, no terminal.
- New sessions from the phone: limited to a configured root, no permission bypass.
- Pocket ID has other users: restrict to the owner.
- Modular: anyone can plug their own proxy and auth; my setup is only an example.

## My calls (can be overridden)

- Static secret header as the second lock, plus tailnet ACL; no HMAC or rotation in v1.
- Settings, voice and sounds hidden on the phone in v1.
- Owner restriction checked twice (Caddy and `remote.allowed_users`).

## Left to the builder

- HTTP library: whatever fits next to Tauri's tokio runtime (e.g. axum or tiny_http); keep it to one module.
- Exact config key names, port number.
- Tailscale placement on the VPS (host vs sidecar).

## Risks

- iOS standalone PWA and OIDC redirects: sign-in may bounce out to Safari. Check early; fallback is using it as a Safari bookmark.
- If the PC sleeps, the phone shows "PC unreachable"; no wake-up in v1.
