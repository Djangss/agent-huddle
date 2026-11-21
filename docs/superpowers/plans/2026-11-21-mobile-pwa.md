# Mobile PWA Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Serve the huddled widget over HTTP + WebSocket so a phone can drive every agent as an installed PWA, behind any reverse proxy and auth the owner chooses.

**Architecture:** Pure, testable rules (config, auth, allowlist, path root) live in `huddle-core::remote`. A thin `huddled/src-tauri/src/web.rs` runs an axum server on Tauri's tokio runtime: it serves the embedded frontend through `AppHandle::asset_resolver()`, dispatches `POST /api/<cmd>` to the existing `#[tauri::command]` functions (called with `app.state::<T>()`, so no command body is duplicated), and relays the events the app already emits (`app.listen_any`) to `GET /api/events` WebSockets. The frontend imports `invoke`/`listen` from one shim that picks Tauri or HTTP at runtime; one bundle serves both.

**Tech Stack:** Rust (Tauri 2, axum 0.8 with `ws`), Svelte 5 + TypeScript, Vite.

**Spec:** `docs/superpowers/specs/2026-11-21-mobile-pwa-design.md` (issue #109).

## Global Constraints

- Off by default: with `[remote] enabled` unset or false, huddled opens no TCP port.
- No Tailscale, Caddy, Pocket ID or `mijotez.me` in code or defaults; the reference setup lives only in `docs/REMOTE.md`.
- Every HTTP/WS request needs the secret header (constant-time compare); if `allowed_users` is set, the user header must match one (case-insensitive). Else 401.
- Commands outside the allowlist: 404. Desktop (Tauri) path unchanged.
- `new_session` / `complete_path` from the web: resolved path must be inside `remote.root`; no root set means both refused. No permission-bypass flag is ever added (launch has none today; keep it that way).
- `save_paste` body capped at 10 MiB.
- Config stays the hand-rolled parser in `huddle-core/src/config.rs` (no `toml` crate).
- `make test` must pass: `cargo test --workspace --exclude huddled`, `node --experimental-strip-types --test src/*.test.ts`, `pnpm check`, `pnpm build`.

## Review Focus

1. Secret header present but empty in config (`secret = ""`): must reject everything, never "empty equals empty". Test in Task 1.
2. Path escape via `..` or a symlink out of `remote.root` (`~/Project/../.ssh`, `~/Project/link-to-etc`): refused after canonicalize. Test in Task 1.
3. `resume` of a session whose transcript started outside the root: `new_session` swaps `dir` for that start dir, so the root check must run on the final dir. Pinned in Task 2's Interfaces (check runs on `start_dir(...)`); the reviewer checks it, since a smoke case needs a real outside transcript.
4. Phone sleeps / PC restarts: WebSocket drops; the app must reconnect, refetch `get_sessions`, and clear the banner without a page reload. Test in Task 3.
5. `bind = "0.0.0.0:7878"` or `"[::]:7878"` by habit: refused with a warning unless `force_bind = true`. Test in Task 1.

---

### Task 1: `[remote]` config and the rules in `huddle-core::remote`

**Files:**
- Create: `huddle-core/src/remote.rs`
- Modify: `huddle-core/src/lib.rs` (add `pub mod remote;`)
- Modify: `huddle-core/src/config.rs:91-143` (field + default), `:319-362` (parse `[remote]`), tests at `:364+`

**Interfaces:**
- Produces:
  ```rust
  // huddle-core/src/remote.rs
  #[derive(Clone, Debug, PartialEq)]
  pub struct Remote {
      pub enabled: bool,              // default false
      pub bind: String,               // default "127.0.0.1:7878"
      pub force_bind: bool,           // default false
      pub secret: String,             // default ""
      pub secret_header: String,      // default "x-huddle-secret" (stored lowercase)
      pub root: Option<String>,       // default None; may start with ~
      pub allowed_users: Vec<String>, // default []
      pub user_header: String,        // default "x-auth-request-email" (stored lowercase)
  }
  impl Default for Remote
  pub const COMMANDS: &[&str] = &["get_sessions", "get_usage", "get_theme", "get_recent", "demo_mode",
      "get_filter", "set_filter", "get_flag", "set_flag", "answer", "say", "summarize", "digest",
      "recent_dirs", "complete_path", "new_session", "close_session", "save_paste", "home_dir",
      "say_all", "broadcast_targets", "get_instruction", "set_instruction"];
  // The last four are the send-to-all panel (added after the spec); same power as `say`, kept for parity.
  pub const PASTE_MAX: usize = 10 * 1024 * 1024;
  pub fn check_bind(bind: &str, force: bool) -> Result<std::net::SocketAddr, String>;
  pub fn authorize(r: &Remote, header: impl Fn(&str) -> Option<String>) -> bool; // header(name_lowercase)
  pub fn in_root(root: Option<&str>, path: &str) -> Result<std::path::PathBuf, String>;
  pub fn new_secret() -> std::io::Result<String>; // 32 bytes of /dev/urandom, lowercase hex (64 chars)
  ```
  `Config` gains `pub remote: Remote`.
- Config keys (table `[remote]`): `enabled` (bool), `bind` (string), `force_bind` (bool), `secret` (string), `secret_header` (string), `root` (string), `allowed_users` (one-line string array), `user_header` (string).

- [ ] **Step 1: Write the failing tests** in `remote.rs` `#[cfg(test)] mod tests`:

```rust
#[test] fn bind_refuses_unspecified() {
    assert!(check_bind("0.0.0.0:7878", false).is_err());
    assert!(check_bind("[::]:7878", false).is_err());
    assert!(check_bind("0.0.0.0:7878", true).is_ok());
    assert_eq!(check_bind("100.115.126.77:7878", false).unwrap().port(), 7878);
    assert!(check_bind("nope", false).is_err());
}
#[test] fn empty_secret_rejects_all() {
    let r = Remote { enabled: true, ..Default::default() };
    assert!(!authorize(&r, |_| Some(String::new())));
}
#[test] fn secret_and_users() {
    let mut r = Remote { secret: "s3".into(), ..Default::default() };
    let h = |m: &'static [(&'static str, &'static str)]| move |k: &str| m.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
    assert!(authorize(&r, h(&[("x-huddle-secret", "s3")])));
    assert!(!authorize(&r, h(&[("x-huddle-secret", "s4")])));
    assert!(!authorize(&r, h(&[])));
    r.allowed_users = vec!["me@x.io".into()];
    assert!(!authorize(&r, h(&[("x-huddle-secret", "s3")])));
    assert!(authorize(&r, h(&[("x-huddle-secret", "s3"), ("x-auth-request-email", "ME@x.io")])));
    assert!(!authorize(&r, h(&[("x-huddle-secret", "s3"), ("x-auth-request-email", "other@x.io")])));
}
#[test] fn root_contains() {
    let t = std::env::temp_dir().join(format!("huddle-root-{}", std::process::id()));
    std::fs::create_dir_all(t.join("root/a")).unwrap();
    std::fs::create_dir_all(t.join("out")).unwrap();
    let _ = std::os::unix::fs::symlink(t.join("out"), t.join("root/link"));
    let root = t.join("root"); let root = root.to_str().unwrap();
    assert!(in_root(Some(root), &format!("{root}/a")).is_ok());
    assert!(in_root(Some(root), root).is_ok());
    assert!(in_root(Some(root), &format!("{root}/../out")).is_err());
    assert!(in_root(Some(root), &format!("{root}/link")).is_err());
    assert!(in_root(None, &format!("{root}/a")).is_err());
    assert!(in_root(Some(root), &format!("{root}/a/not-yet")).is_ok()); // missing leaf: its parent decides
}
#[test] fn secret_is_64_hex() {
    let s = new_secret().unwrap();
    assert_eq!(s.len(), 64);
    assert!(s.chars().all(|c| c.is_ascii_hexdigit()));
}
```

And in `config.rs` tests:

```rust
#[test] fn remote_table() {
    let (c, w) = parse("[remote]\nenabled = true\nbind = \"100.1.2.3:9000\"\nsecret = \"abc\"\nroot = \"~/Project\"\nallowed_users = [\"me@x.io\"]\nuser_header = \"X-Email\"\n");
    assert!(w.is_empty(), "{w:?}");
    assert!(c.remote.enabled);
    assert_eq!(c.remote.bind, "100.1.2.3:9000");
    assert_eq!(c.remote.root.as_deref(), Some("~/Project"));
    assert_eq!(c.remote.allowed_users, vec!["me@x.io"]);
    assert_eq!(c.remote.user_header, "x-email");
    assert_eq!(parse("").0.remote, Remote::default());
}
```

- [ ] **Step 2: Run to see them fail**

Run: `cargo test -p huddle-core remote`
Expected: FAIL to compile (`remote` module missing).

- [ ] **Step 3: Implement** `remote.rs` per Interfaces. `authorize`: false when `secret` is empty; compare bytes with a length check plus XOR-fold (no early exit). `in_root`: `launch::expand` both, canonicalize the root; canonicalize the path, or, if it does not exist, its nearest existing ancestor; `starts_with` on the canonical paths. `check_bind`: parse `SocketAddr`; `ip().is_unspecified() && !force` → `Err("remote.bind 0.0.0.0/[::] exposes huddled to every network; set force_bind = true if you mean it")`. Add the `("remote", …)` arms to `parse` using `str_val`, `str_array`, `v.parse()`; lowercase the two header names.

- [ ] **Step 4: Run tests**

Run: `cargo test -p huddle-core`
Expected: all PASS.

- [ ] **Step 5: Commit**

```bash
git add huddle-core/src/remote.rs huddle-core/src/lib.rs huddle-core/src/config.rs
git commit -m "feat(core): [remote] config and auth/root rules (#109)"
```

### Task 2: HTTP + WebSocket server in huddled

**Files:**
- Create: `huddled/src-tauri/src/web.rs`
- Create: `scripts/remote-smoke` (bash, executable)
- Modify: `huddled/src-tauri/Cargo.toml` (add `axum = { version = "0.8", features = ["ws"] }`, `tokio = { version = "1", features = ["net"] }`)
- Modify: `huddled/src-tauri/src/main.rs`: `mod web;`; in `say`, change the refusal to `"session is busy or waiting on a dialog: answer it or wait"` (no more "answer in the terminal", which is a dead end on the phone); split `save_paste` body into `fn paste(bytes: &[u8], mime: &str) -> Result<String, String>`; split the resume logic of `new_session` into `fn start_dir(dir: &str, resume: Option<&str>) -> String`; add `#[tauri::command] fn home_dir() -> String` (env `HOME`; register it in `generate_handler!`); in `.setup`, after `serve` is spawned, call `web::start(h.clone())`.

**Interfaces:**
- Consumes: `huddle_core::remote::{Remote, COMMANDS, PASTE_MAX, check_bind, authorize, in_root, new_secret}`, `config::{path, set_value}`, existing command fns in `main.rs`.
- Produces:
  - `pub fn start(app: AppHandle)`: reads `conf(&app).remote`; returns at once if `!enabled`. If `secret` is empty, generates one with `new_secret()`, writes it with `set_cfg(&app, &[("remote", "secret", format!("\"{s}\""))])`, logs `huddled: remote: secret generated in <config path>` (never the value). On `check_bind` error, logs it and returns. Else spawns the axum server on `tauri::async_runtime`.
  - Routes (all behind an `authorize` middleware → 401 `unauthorized`):
    - `POST /api/:cmd`: JSON object of the same args the frontend passes to `invoke` (camelCase keys as Tauri expects). `cmd` not in `COMMANDS` → 404. Success → 200 JSON of the command's return value; `Err(String)` → 400 `{"error": msg}`. `save_paste` takes the raw body (`Content-Type` = mime, ≤ `PASTE_MAX`, else 413) and calls `paste`. `complete_path` filters `launch::complete` results through `in_root(root, r)`; `new_session` returns 400 unless `in_root(root, &start_dir(&dir, resume.as_deref()))` is Ok. Blocking or async commands run in `spawn_blocking` / are awaited.
    - `GET /api/events`: WebSocket. Sends text frames `{"event": name, "payload": <json>}` for `sessions`, `toast`, `triage`, `usage`, `config`, `theme`, fed by one `app.listen_any` per name into a `tokio::sync::broadcast` channel created in `start`.
    - Any other `GET`: `app.asset_resolver().get(path)` (`/` → `index.html`) with its mime type and `Cache-Control: no-cache` for `index.html` and `sw.js`; missing → `index.html` (SPA fallback).

- [ ] **Step 1: Write the smoke script** `scripts/remote-smoke` taking `BASE` (default `http://127.0.0.1:7878`) and `SECRET` env vars, asserting with `curl -s -o /dev/null -w '%{http_code}'`:
  - no header `POST /api/get_sessions` → `401`
  - wrong secret → `401`
  - `POST /api/get_sessions` with secret → `200`, body starts with `[`
  - `POST /api/jump` → `404`; `POST /api/open_shell` → `404`
  - `POST /api/new_session` `{"dir":"/etc","model":"","prompt":""}` → `400`
  - `POST /api/complete_path` `{"typed":"/"}` → `200` and `[]` (root is not `/`)
  - `POST /api/save_paste` with 11 MiB body → `413`
  - `GET /` → `200`, body contains `<div id="app">`
  Print `ok` / `FAIL <case>` per line; exit 1 on any FAIL.

- [ ] **Step 2: Run it against a huddled without the server**

Run: `SECRET=x scripts/remote-smoke`
Expected: FAIL (connection refused on every case).

- [ ] **Step 3: Implement** `web.rs` and the `main.rs` changes per Interfaces.

- [ ] **Step 4: Verify**

Add to `~/.config/agent-huddle/config.toml`: `[remote]`, `enabled = true`, `bind = "127.0.0.1:7878"`, `root = "~/Project"`. Run `make build`, restart huddled, then:
Run: `SECRET=$(sed -n 's/^secret = "\(.*\)"/\1/p' ~/.config/agent-huddle/config.toml) scripts/remote-smoke`
Expected: every line `ok`, exit 0. Also `cargo clippy -p huddled` clean; with `enabled = false`, `ss -ltn | grep 7878` prints nothing.

- [ ] **Step 5: Commit**

```bash
git add huddled/src-tauri/Cargo.toml Cargo.lock huddled/src-tauri/src/web.rs huddled/src-tauri/src/main.rs scripts/remote-smoke
git commit -m "feat(huddled): opt-in HTTP + WebSocket server for remote clients (#109)"
```

### Task 3: Frontend transport shim and web mode

**Files:**
- Create: `huddled/src/transport.ts`, `huddled/src/transport.test.ts`
- Modify: the 16 files importing `@tauri-apps/api/*` (`App.svelte`, `Broadcast.svelte`, `Card.svelte`, `CardMenu.svelte`, `Chips.svelte`, `Detail.svelte`, `Digest.svelte`, `Mic.svelte`, `NewSession.svelte`, `Recent.svelte`, `Refs.svelte`, `Reply.svelte`, `Row.svelte`, `Settings.svelte`, `Todo.svelte`, `hit.ts`) to import from `./transport`.

**Interfaces:**
- Produces (`transport.ts`):
  ```ts
  export const web: boolean; // !("__TAURI_INTERNALS__" in window)
  export function invoke<T>(cmd: string, args?: unknown, opts?: { headers?: Record<string, string> }): Promise<T>;
  export function listen<T>(event: string, cb: (e: { payload: T }) => void): Promise<() => void>;
  export function homeDir(): Promise<string>;
  export const online: { get value(): boolean }; // false while the events socket is down ($state)
  export function backoff(attempt: number): number; // ms: min(30000, 500 * 2 ** attempt)
  export const WEB_DEFAULTS: Record<string, unknown>; // { get_size: "compact", get_muted: true, get_dictate: false }
  ```
  Tauri mode: re-export `@tauri-apps/api/core` `invoke`, `@tauri-apps/api/event` `listen`, `@tauri-apps/api/path` `homeDir`. Web mode: `invoke` answers `WEB_DEFAULTS` locally, `open_url` opens `window.open(url, "_blank", "noopener")` on the phone, `homeDir` calls `home_dir`, `Uint8Array` args go as the raw body with `Content-Type` from `opts.headers["x-mime"]`, other args as JSON to `POST /api/<cmd>` (`credentials: "include"`); non-2xx rejects with the `error` field or status text. `listen` registers on one shared WebSocket to `/api/events` (`wss` when the page is `https`), reconnecting after `backoff(n)`; on each reconnect it calls `invoke("get_sessions")` and delivers it to `sessions` listeners.
- Web mode hides, with `{#if !web}`: the window close button and drag-drop hook (`App.svelte`), Jump, Open shell, Mic/voice, size controls, Settings, sound controls. A banner "PC unreachable" shows while `!online.value`.

- [ ] **Step 1: Write the failing test** `transport.test.ts` (pure helpers only, no DOM):

```ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { backoff, WEB_DEFAULTS } from "./transport.ts";
test("backoff doubles then caps", () => {
  assert.equal(backoff(0), 500);
  assert.equal(backoff(3), 4000);
  assert.equal(backoff(20), 30000);
});
test("desktop-only getters have web defaults", () => {
  assert.deepEqual(Object.keys(WEB_DEFAULTS).sort(), ["get_dictate", "get_muted", "get_size"]);
});
```

Keep `transport.ts` importable under node (guard `window` with `typeof window !== "undefined"`).

- [ ] **Step 2: Run to see it fail**

Run: `cd huddled && node --experimental-strip-types --test src/transport.test.ts`
Expected: FAIL (module not found).

- [ ] **Step 3: Implement** `transport.ts`, switch the imports, add the `web` guards and the banner.

- [ ] **Step 4: Verify**

Run: `make test`
Expected: PASS. Then `make build`, restart huddled, put a local Caddy in front to inject the secret:
`S=<secret> caddy run --adapter caddyfile --config - <<< ':8080 { reverse_proxy 127.0.0.1:7878 { header_up X-Huddle-Secret {env.S} } }'`
Open `http://127.0.0.1:8080/` in a desktop browser at 390 px wide: list, detail, answer, say, summary work; stop and start huddled: banner shows, then clears and the list refreshes without reload. Desktop widget: unchanged behaviour.

- [ ] **Step 5: Commit**

```bash
git add huddled/src
git commit -m "feat(huddled): transport shim, web mode without desktop-only controls (#109)"
```

### Task 4: PWA shell and phone layout

**Files:**
- Create: `huddled/public/manifest.webmanifest`, `huddled/public/sw.js`, `huddled/public/icon-192.png`, `huddled/public/icon-512.png`
- Modify: `huddled/index.html` (manifest link, `theme-color`, `apple-mobile-web-app-capable`, `apple-touch-icon`, `viewport-fit=cover`), `huddled/src/main.ts` (register `sw.js` only when `web`), `huddled/src/app.css` (web-only rules under a `.web` class set on `<html>` by `main.ts`)

**Interfaces:**
- Consumes: `web` from `transport.ts`.
- Manifest: `name` "Agent Huddle", `short_name` "Huddle", `display` "standalone", `start_url` "/", `background_color` and `theme_color` = default theme `bg` `#1a1a1a`, icons 192 and 512 (`magick huddled/src-tauri/icons/icon.png -resize 192x192 …`).
- `sw.js`: cache-first for same-origin `GET` outside `/api/`, network-only for `/api/`; cache name `huddle-v1`, cleared on `activate` when the name changes. No offline actions.
- `.web` CSS: full-width cards, no window chrome, `min-height: 44px` on buttons and menu items, `env(safe-area-inset-*)` padding, detail view fills the screen.

- [ ] **Step 1: Implement** files per Interfaces.
- [ ] **Step 2: Verify**

Run: `make test`
Expected: PASS; `huddled/dist/manifest.webmanifest` and `huddled/dist/sw.js` exist after `pnpm build`.
Chrome DevTools > Application on `http://127.0.0.1:7878/`: manifest parsed without errors, service worker activated (localhost counts as secure). Desktop widget: no service worker registered, look unchanged.

- [ ] **Step 3: Commit**

```bash
git add huddled/public huddled/index.html huddled/src/main.ts huddled/src/app.css
git commit -m "feat(huddled): installable PWA shell and phone layout (#109)"
```

### Task 5: `docs/REMOTE.md`

**Files:**
- Create: `docs/REMOTE.md`
- Modify: `README.md` (one line linking it), `docs/DEVELOPMENT.md` (mention `scripts/remote-smoke`)

Content, in this order: what it is and the threat (a remote answer can run code on the PC); config keys with defaults (Task 1 table); the locks (bind, secret header, user allowlist, root) and why each; recipe 1, all on the PC with the phone in the tailnet: huddled on `127.0.0.1:7878`, a local Caddy on `127.0.0.1:8080` adding `header_up X-Huddle-Secret` (`tailscale serve` cannot add headers), and `tailscale serve --bg --https=443 http://127.0.0.1:8080` for HTTPS; recipe 2 the reference VPS setup: Caddy site with `import oauth2` / `import sso`-style forward_auth to oauth2-proxy + any OIDC provider (Pocket ID as the example), `header_up X-Huddle-Secret {env.HUDDLE_SECRET}`, email check, Tailscale between VPS and PC, ACL snippet allowing only the VPS tag to `thor:7878`; iOS note on sign-in in standalone mode.

- [ ] **Step 1: Write the doc.**
- [ ] **Step 2: Verify** every config key and route named in the doc exists (`grep -n` each in `huddle-core/src/remote.rs`, `huddled/src-tauri/src/web.rs`).
- [ ] **Step 3: Commit**

```bash
git add docs/REMOTE.md README.md docs/DEVELOPMENT.md
git commit -m "docs: remote access guide (#109)"
```

### Task 6: Reference deployment (owner's setup, outside the repo)

Not code. Each outward step needs the owner's go-ahead at the moment it runs.

- [ ] **Step 1:** On the PC: `[remote]` with `bind = "100.115.126.77:7878"`, `root = "~/Project"`, `allowed_users = ["<owner email in Pocket ID>"]`. Restart huddled; `ss -ltn | grep 7878` shows only the tailnet IP.
- [ ] **Step 2:** On the VPS (`ssh hetzner`): install Tailscale on the host, `tailscale up --hostname huddle-gw` (owner approves the node in the admin console). From the Caddy container: `docker exec norish-caddy-1 wget -qO- --header "X-Huddle-Secret: …" http://100.115.126.77:7878/api/get_sessions` prints JSON. If the container cannot route to 100.x, switch to a Tailscale sidecar.
- [ ] **Step 3:** Tailnet ACL: only `huddle-gw` may reach `thor:7878`. From the iPhone on the tailnet, `http://100.115.126.77:7878/` must time out.
- [ ] **Step 4:** DNS `huddle.mijotez.me` → VPS. Caddyfile site per `docs/REMOTE.md` recipe 2, secret from an env var in the Caddy compose file, email check on `X-Auth-Request-Email`. `docker exec norish-caddy-1 caddy reload --config /etc/caddy/Caddyfile`.
- [ ] **Step 5:** On the phone: open `https://huddle.mijotez.me`, sign in with the passkey, Add to Home Screen, run the acceptance list of issue #109. Signed in as another Pocket ID user: 403 from Caddy.
