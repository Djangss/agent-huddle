# UI Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Glanceable Agent Huddle (needs-you first, light header, tag families, card footer, Issue/PR labels, usage bar, conversation-first detail) fed by a portable status-line wrapper, installable on any machine.

**Architecture:** A new `huddle-hook statusline` mode forwards Claude Code's status-line JSON to the daemon and chains the user's previous status line byte-for-byte; the installer wraps/unwraps `statusLine`. The reducer gains exact model/context, account usage, exchanges and Issue/PR info; the Svelte frontend is reorganised into header + two zones + footer + usage bar.

**Tech Stack:** Rust (huddle-core, huddle-hook, Tauri v2 daemon), Svelte 5 + TS, Python installer script, bash tests.

**Spec:** `docs/superpowers/specs/2026-11-17-ui-redesign-design.md` (read it first; mockup: `~/Project/agent-huddle/.superpowers/brainstorm/212714-1794946760/content/layout-v3.html`).

## Global Constraints

- Every hook/status-line path is fail-open: daemon down or any error → exit as Claude Code expects, never block, never print extra output.
- Status-line output must be byte-identical to the previous command's output (stdout bytes and exit code); only the socket send is capped (same 50/100 ms caps as other events).
- Idle CPU ≈ 0 % (`scripts/perf-idle`); no new polling loops in the daemon. The only new timer is a 60 s frontend re-render of the usage bar while the window is visible.
- No new crates or npm packages. Heroicons only for icons; no Unicode emoji in the UI.
- UI copy in English. Window title stays exactly "Agent Huddle".
- No absolute personal paths (`/home/djg`) anywhere in code, scripts, docs, fixtures.
- Thresholds (from spec): context gauge amber > 80 %; usage bar lime < 70 % ≤ amber < 90 % ≤ red; usage value dimmed when older than 30 min; status-line data preferred when newer than 5 min.
- Commits: Conventional Commits, no Co-Authored-By / generated-with lines.
- Never run sim/dev daemons against the real socket/state: temp `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `HUDDLE_SIM_SOCKET`.

## Review Focus

1. A previous status line printing ANSI colours and several lines → wrapper output identical byte-for-byte (test in Task 2).
2. Running `make install` twice, or after an older install → `statusLine` wrapped once, the remembered previous command is never overwritten by our own (test in Task 3).
3. Daemon not running → wrapper still prints the previous status line immediately (test in Task 2).
4. A prompt or reply containing `<script>`, `<img onerror>` or raw HTML → shown as text in the detail view (test in Task 6).
5. A session with no git repo, a branch without a number, or `gh` not installed → no labels, no error, no repeated `gh` spawns (tests in Task 4).

---

### Task 1: Status-line event and account usage in the reducer

**Files:**
- Modify: `huddle-core/src/lib.rs` (Session fields, `apply`)
- Create: `huddle-core/src/usage.rs`
- Test: `huddle-core/tests/reducer.rs`, new fixture `tests/fixtures/statusline.ndjson` (synthetic)

**Interfaces:**
- Produces: `pub struct Limit { pub pct: f32, pub resets_at: u64, pub at: u64 }`, `pub struct Usage { pub five_hour: Option<Limit>, pub seven_day: Option<Limit> }` (serde, Default) in `usage.rs`; `pub fn apply_statusline(usage: &mut Usage, sessions: &mut [Session], ev: &Value, now: u64)`; Session gains `pub ctx_exact_at: Option<u64>` (time of last status-line context). Event name: `"StatusLine"` (set by the hook as `event`).
- Status-line JSON fields read: `session_id`, `model.display_name`, `context_window.used_percentage`, `rate_limits.five_hour.{used_percentage,resets_at}`, `rate_limits.seven_day.{…}`.

- [ ] **Step 1: Write failing tests** `statusline_sets_exact_model_and_context` (model "Opus", ctx_pct 62, ctx_exact_at = now), `statusline_updates_account_usage` (five_hour.pct 45.0, resets_at kept, at = now), `statusline_without_rate_limits_keeps_usage` (usage unchanged), `transcript_usage_ignored_while_statusline_fresh` (`set_usage` within 300 s of ctx_exact_at doesn't overwrite; after 300 s it does), `statusline_for_unknown_session_only_updates_usage`.
- [ ] **Step 2: Run** `cargo test -p huddle-core --test reducer statusline` → FAIL.
- [ ] **Step 3: Implement** `usage.rs` + `apply_statusline`; make `set_usage` skip when `ctx_exact_at` is within 300 s.
- [ ] **Step 4: Run** `cargo test -p huddle-core` → PASS.
- [ ] **Step 5: Commit** `feat(core): status-line event for exact context, model and account usage`.

### Task 2: `huddle-hook statusline` wrapper

**Files:**
- Modify: `huddle-hook/src/main.rs`
- Test: `huddle-hook/tests/failopen.rs`

**Interfaces:**
- Consumes: event name `"StatusLine"` (Task 1).
- Produces: CLI `huddle-hook statusline`; previous command read from `$XDG_STATE_HOME/agent-huddle/statusline.prev.json` (`{"command": "...", ...original statusLine object}`), written by Task 3.

- [ ] **Step 1: Write failing tests** `statusline_chains_previous_output_byte_for_byte` (prev command `printf '\033[32mA\033[0m\nB'` → stdout exactly those bytes, exit 0), `statusline_propagates_exit_code` (prev `exit 3` → exit 3), `statusline_without_previous_prints_nothing`, `statusline_daemon_down_still_prints_fast` (no socket, < 200 ms incl. child), `statusline_forwards_json_to_socket` (fake daemon receives a line with `"event":"StatusLine"` and the session_id).
- [ ] **Step 2: Run** `cargo test -p huddle-hook statusline` → FAIL.
- [ ] **Step 3: Implement** the `statusline` mode: read stdin as raw bytes; send to socket via the existing fire-and-forget path (event `StatusLine`), ignoring errors; spawn `sh -c <prev.command>` with the raw bytes on stdin, inherit stdout/stderr, no timeout, exit with its code. Must not parse/alter stdout.
- [ ] **Step 4: Run** `cargo test -p huddle-hook` → PASS (all existing hook tests too).
- [ ] **Step 5: Commit** `feat(hook): statusline mode forwards status-line data and chains the previous one`.

### Task 3: Installer wraps and restores `statusLine`

**Files:**
- Modify: `scripts/install-hooks`, `scripts/test-install-hooks`, `Makefile` (pass `STATUSLINE`), `README.md` (what install changes)

**Interfaces:**
- Consumes: CLI `huddle-hook statusline`, prev file path from Task 2.
- Produces: `install-hooks install SETTINGS BIN [--no-statusline]`; uninstall restores the exact original `statusLine` (or removes the key if there was none).

- [ ] **Step 1: Write failing checks** in `test-install-hooks`: (a) settings with `statusLine {type:command, command:"x", padding:2}` → after install `command == "<bin> statusline"`, `padding == 2`, prev file holds `"x"`; (b) install twice → prev still `"x"`; (c) uninstall → original object byte-equal (jq -S compare); (d) no `statusLine` → install adds ours, prev file `{}`, uninstall removes the key; (e) `statusLine.type != "command"` → untouched; (f) `--no-statusline` → untouched; (g) symlinked settings stays a symlink.
- [ ] **Step 2: Run** `scripts/test-install-hooks` → FAIL.
- [ ] **Step 3: Implement** in `install-hooks` (keep realpath + `ensure_ascii=False`); `make install STATUSLINE=no` forwards `--no-statusline`.
- [ ] **Step 4: Run** `scripts/test-install-hooks` → ok.
- [ ] **Step 5: Commit** `feat(install): wrap the status line and restore it on uninstall`.

### Task 4: Exchanges and Issue/PR info

**Files:**
- Modify: `huddle-core/src/lib.rs`, `huddle-core/src/act.rs` (gh lookup), `huddled/src-tauri/src/main.rs` (call lookup on branch change)
- Test: `huddle-core/tests/reducer.rs`, unit tests in `act.rs`

**Interfaces:**
- Produces: `pub struct Exchange { pub prompt: String, pub reply: Option<String>, pub at: u64 }`; Session gains `pub exchanges: Vec<Exchange>` (max 3, newest last, reply capped 4096 bytes on a char boundary), `pub issue: Option<Ref>`, `pub pr: Option<Ref>` with `pub struct Ref { pub number: u32, pub url: Option<String>, pub title: Option<String>, pub state: Option<String> }` (state: "open"|"merged"|"closed").
- `pub fn issue_from_branch(branch: &str) -> Option<u32>` (`^(\d+)-`), `pub fn parse_gh_pr_view(json: &str) -> Option<Ref>`, `pub fn gh_lookup(cwd: &str, branch: &str) -> (Option<Ref>, Option<Ref>)` in act.rs (runs `gh pr view --json number,url,title,state` and `gh issue view N --json number,url,title,state` only if `gh` is on PATH; reaped; 5 s timeout).
- Daemon calls `gh_lookup` once per (session, branch) change, off the event thread; keeps the existing `pr_url` from `gh pr create` output as a Ref when present.

- [ ] **Step 1: Write failing tests** `prompt_and_reply_form_exchanges` (UserPromptSubmit then Stop → 1 exchange with both), `exchanges_keep_last_three`, `reply_capped_at_4096_bytes_on_char_boundary` (multibyte text), `issue_from_branch_parses_number` ("13-new-session" → 13, "main" → None, "fix-13" → None), `parse_gh_pr_view_reads_state` (MERGED → "merged"), `no_gh_means_no_lookup` (PATH without gh → `(None, None)`, no panic).
- [ ] **Step 2: Run** `cargo test -p huddle-core` → FAIL.
- [ ] **Step 3: Implement** fields, reducer updates, helpers, daemon wiring.
- [ ] **Step 4: Run** `cargo test -p huddle-core` → PASS.
- [ ] **Step 5: Commit** `feat(core): conversation exchanges and Issue/PR refs`.

### Task 5: Tag families

**Files:**
- Modify: `huddle-core/src/lib.rs` (Chip/Alert construction), `huddled/src/types.ts`
- Test: `huddle-core/tests/reducer.rs`

**Interfaces:**
- Produces: `Chip` gains `pub family: String` ("need" | "status" | "info"); `Alert.kind` keeps today's values; colour per need kind is decided in CSS by kind: permission amber `#f5a623`, risky red `#ef5350`, question blue `#5b9cf5`, plan purple `#a97cf5`, reply lime `var(--lime)`, login/limit/error red. Waiting/idle is **status**, never need (spec "Calls made").
- [ ] **Step 1: Failing test** `chip_families`: tests-fail chip → status, branch/files chips → info, idle_prompt notification → no need alert.
- [ ] **Step 2–4:** implement, run `cargo test -p huddle-core` → PASS.
- [ ] **Step 5: Commit** `feat(core): tag families`.

### Task 6: Frontend layout

**Files:**
- Modify: `huddled/src/App.svelte` (header, zones, menu), `huddled/src/Card.svelte` (need card), `huddled/src/Detail.svelte` (conversation), `huddled/src/app.css`, `huddled/src/types.ts`, `huddled/src/Chips.svelte`
- Create: `huddled/src/Row.svelte` (one-line session), `huddled/src/Footer.svelte` (labels left, gauge·mode·model right), `huddled/src/UsageBar.svelte`, `huddled/src/Menu.svelte` (⋯: New session, Summarize all, Needs me, Mute, Size), `huddled/src/md.ts` (escape-first markdown subset: `**bold**`, `` `code` ``, fenced code, `- ` lists, paragraphs), `huddled/src/md.test.ts`
- Daemon: Tauri command `get_usage() -> Usage` and event `usage` emitted on change (`huddled/src-tauri/src/main.rs`).

**Interfaces:**
- Consumes: `Session.{exchanges, issue, pr, ctx_pct, model, mode, chips[].family}`, `Usage` (Tasks 1, 4, 5).
- Produces: `md(text: string): string` (safe HTML).

- [ ] **Step 1: Failing test** `node --experimental-strip-types --test huddled/src/md.test.ts`: `md("<script>alert(1)</script>")` contains `&lt;script&gt;` and no `<script`; `md('<img src=x onerror=alert(1)>')` has no `<img`; `md("**a** `b`")` → `<b>a</b> <code>b</code>`; fenced block → `<pre><code>` with escaped content.
- [ ] **Step 2: Run** → FAIL. **Step 3:** implement `md.ts` (escape `& < > " '` first, then apply the subset). **Step 4:** PASS.
- [ ] **Step 5: Implement the layout** per spec + mockup v3: header (logo, "N need you" hidden at 0, ⋯ menu, collapse, close); need zone (Card with action block, footer); rest as Row (mascot, title, state word, ≤ 1 status chip, footer); Voice agents section unchanged in behaviour; UsageBar at the bottom (5h, week; `—` unknown; dim + "N min ago" after 30 min; past `resets_at` → `—`; 60 s re-render only while visible); Detail: labels with titles, "You"/"Claude" last exchange via `md`, "Previous exchanges (n)" folded, Tasks and Subagents collapsible, footer, copy buttons; Terminal box removed. Sizes: S hides footers and shows need zone + rows only; XL keeps side-by-side.
- [ ] **Step 6: Verify** `cd huddled && pnpm check && pnpm build` → 0 errors; temp-env dev run with `HUDDLE_SIM_SOCKET=… huddle-sim` and a fake StatusLine line sent with `socat`/`python` to the temp socket; screenshot medium + detail, compare with mockup v3.
- [ ] **Step 7: Commit** `feat(ui): needs-you zones, card footer, usage bar, conversation detail`.

### Task 7: Portability, docs, demo

**Files:**
- Modify: `Makefile` (KDE parts only when `command -v kwriteconfig6 qdbus6` succeed), `README.md` ("Install from scratch": deps per distro family, `make install`, what changes in `~/.claude/settings.json` incl. status line, `STATUSLINE=no`, project-level `statusLine` caveat, uninstall), `huddle-core/src/bin/huddle-sim.rs` + `huddle-core/src/demo.rs` (StatusLine + exchanges in demo), `docs/demo.gif`, `docs/screenshots/*`
- [ ] **Step 1:** `grep -rn '/home/djg' --exclude-dir=target --exclude-dir=node_modules .` → no hits (fix any).
- [ ] **Step 2:** `make test` → all pass; `make install` in a temp HOME (`HOME=$(mktemp -d) make install STATUSLINE=no` with a fake settings.json) completes without KDE tools on PATH.
- [ ] **Step 3:** `scripts/record-demo` (refuses during a game) → new GIF ≤ 5 MB showing the new layout; `scripts/perf-idle` on a temp dev build → ≈ 0 %.
- [ ] **Step 4: Commit** `docs: install from scratch; chore: portable install; demo re-recorded`.
