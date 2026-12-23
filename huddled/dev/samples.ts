// Made-up sessions for the preview (dev/index.html): one of each state an agent can be in.
import type { Act, Changes, Exchange, Pending, Session, Step, Turn, Usage } from "../src/types.ts";

const now = Math.floor(Date.now() / 1000);
const need = (icon: string, label: string, tone = "need"): Session["chips"] => [{ icon, label, tone, family: "need", url: null }];

const session = (o: Partial<Session> & { id: string; dir: string }): Session => ({
  cwd: `/home/dev/${o.dir}`, start_cwd: `/home/dev/${o.dir}`, repo: `/home/dev/${o.dir}`, branch: "main", ended_at: null, voice: null, task: null,
  subtitle: "", progress_label: "", done: 0, total: 0, state: "idle", question: null, todo: [], pending: null, chips: [], todos: [], output: [], steps: [],
  subs: [], exchanges: [], issue: null, pr: null, pr_watch: { view: null, auto: false }, ctx_pct: 32, ctx_exact_at: now, mode: "auto", model: "Opus 5.6",
  effort: "high", updated_at: now - 40, queued: [], tmux_pane: "%1", term_program: null, agent: null, ...o,
});
const pending = (o: Partial<Pending>): Pending => ({ tool: "Bash", detail: "", questions: null, kind: "perm", plan: null, rule: null, desc: null, command: null, risks: [], ...o });
const step = (id: string, tool: string, arg: string, desc: string, ago: number, ok: boolean | null = true): Step => ({ id, tool, arg, desc, ok, end: ok === null ? null : now - ago + 4, out: [], at: now - ago });
const said = (prompt: string, reply: string | null, ago: number): Exchange => ({ prompt, reply, at: now - ago });

export const sessions: Session[] = [
  session({
    id: "a1", dir: "atlas", task: "Rate limit the login route", state: "waiting", updated_at: now - 95, branch: "41-rate-limit", ctx_pct: 46,
    issue: { number: 41, url: "https://example.com/41", title: "Rate limit logins", state: "open" }, subtitle: "needs permission", chips: need("lock-closed", "Permission · Bash"),
    pending: pending({ detail: "npm test -- auth", command: "npm test -- auth --watch=false", desc: "Run the auth tests", rule: "Bash(npm test:*)" }),
    exchanges: [said("Add a rate limit to the login route", "The limiter is in place. I want to run the auth tests before I open the PR.", 300)],
  }),
  session({
    id: "b2", dir: "pixel-forge", task: "Export presets", state: "waiting", updated_at: now - 210, branch: "export-presets", ctx_pct: 61, subtitle: "asks a question", chips: need("question-mark-circle", "Choice"),
    pending: pending({
      tool: "AskUserQuestion", kind: "choice", detail: "Which format should be the default?",
      questions: [{ question: "Which format should be the default?", header: "Format", options: [{ label: "WebP (Recommended)", description: "Smallest files, works everywhere we ship" }, { label: "PNG", description: "Lossless, about four times larger" }, { label: "AVIF", description: "Smaller still, slow to encode" }] }],
    }),
    exchanges: [said("Let people pick an export preset", "Presets work. One choice is left.", 500)],
  }),
  session({
    id: "c3", dir: "atlas", task: "Move sessions to Redis", state: "working", updated_at: now - 4, branch: "redis-sessions", ctx_pct: 71, subtitle: "Editing src/session/store.ts", progress_label: "Switch the middleware", done: 3, total: 5, running: ["Edit", now - 6],
    todos: [{ content: "Read the current store", status: "completed" }, { content: "Add the Redis client", status: "completed" }, { content: "Write the adapter", status: "completed" }, { content: "Switch the middleware", status: "in_progress" }, { content: "Run the tests", status: "pending" }],
    steps: [step("s1", "Read", "src/session/store.ts", "", 130), step("s2", "Bash", "npm ls ioredis", "Check the Redis client", 100), step("s3", "Edit", "src/session/redis.ts", "", 60), step("s4", "Edit", "src/session/store.ts", "", 6, null)],
    subs: [{ id: "x1", kind: "Explore", desc: "Find every session read", background: true, model: "haiku", effort: "", started_at: now - 80, ended_at: null, tool: "Grep", tools: 9, output: [], result: "" }],
    exchanges: [said("Move the sessions to Redis", null, 140)],
  }),
  session({
    id: "d4", dir: "pixel-forge", task: "Fix the flaky upload test", state: "working", updated_at: now - 12, branch: "fix-upload", ctx_pct: 24, model: "Sonnet 5.6", subtitle: "Running cargo test upload", running: ["Bash", now - 20], fails: 1, tests: false,
    chips: [{ icon: "x-circle", label: "tests", tone: "bad", family: "status", url: null }], steps: [step("t1", "Bash", "cargo test upload", "Run the upload tests", 20, null)],
    exchanges: [said("The upload test fails one time in ten, find out why", null, 200)],
  }),
  session({
    id: "e5", dir: "docs-site", task: "Rewrite the install page", state: "done", updated_at: now - 340, branch: "install-page", ctx_pct: 38, agent: "codex", model: "gpt-5.5-codex", subtitle: "done",
    pr: { number: 58, url: "https://example.com/58", title: "Rewrite the install page", state: "open" },
    pr_watch: { url: "https://example.com/58", auto: false, view: { url: "https://example.com/58", state: "open", title: "Rewrite the install page", sha: "abc", ci: "passed", failed: [], threads: 0, changes: false, comments: [], base: "main", merge: "squash", block: "", summary: "Shorter steps, one command per platform.", files: 4, added: 120, removed: 86 } },
    exchanges: [said("Rewrite the install page, shorter", "The install page is now **three steps** instead of nine.\n\n- One command per platform\n- Troubleshooting moved to its own page\n- The old anchors still work\n\n```bash\nmake install\n```\n\nPR #58 is open and CI passed.", 420)],
  }),
  session({ id: "f6", dir: "docs-site", task: "Check broken links", state: "idle", updated_at: now - 4100, ctx_pct: 12, model: "Haiku 5.5", subtitle: "idle", exchanges: [said("Any broken links left?", "None. I checked 214 links.", 4100)] }),
  session({
    id: "g7", dir: "atlas", task: "Clean the old migrations", state: "waiting", updated_at: now - 30, branch: "clean-migrations", ctx_pct: 88, mode: "default", subtitle: "needs permission", chips: need("shield-exclamation", "Risky", "need bad"),
    pending: pending({ kind: "risky", detail: "rm -rf db/migrations/2023", command: "rm -rf db/migrations/2023", desc: "Delete the 2023 migrations", risks: ["rm -rf"] }),
    exchanges: [said("Remove the migrations we no longer need", "The 2023 folder is unused.", 200)],
  }),
];

const act = (tool: string, arg: string, desc: string, ago: number, o: Partial<Act> = {}): Act => ({ id: `${tool}${ago}`, tool, arg, desc, ok: true, test: false, add: 0, del: 0, at: now - ago, ...o });
export const stories: Record<string, Turn[]> = {
  a1: [{ prompt: "Add a rate limit to the login route", at: now - 300, end: null, cut: 0, reply: null, acts: [act("Read", "src/routes/login.ts", "", 290), act("Edit", "src/routes/login.ts", "", 240, { add: 32, del: 4 }), act("Write", "src/lib/limiter.ts", "", 200, { add: 48 }), act("Bash", "npm test -- auth --watch=false", "Run the auth tests", 95, { ok: null, test: true })] }],
  c3: [{ prompt: "Move the sessions to Redis", at: now - 140, end: null, cut: 0, reply: null, acts: [act("Read", "src/session/store.ts", "", 130), act("Bash", "npm ls ioredis", "Check the Redis client", 100), act("Edit", "src/session/redis.ts", "", 60, { add: 74 }), act("Edit", "src/session/store.ts", "", 6, { ok: null })] }],
  e5: [{ prompt: "Rewrite the install page, shorter", at: now - 900, end: now - 420, cut: 0, reply: sessions[4].exchanges[0].reply, acts: [act("Read", "docs/install.md", "", 890), act("Edit", "docs/install.md", "", 800, { add: 60, del: 86 }), act("Write", "docs/troubleshooting.md", "", 700, { add: 60 }), act("Bash", "npm test", "Run the docs tests", 600, { test: true }), act("Bash", "gh pr create --fill", "Open the PR", 500)] }],
};

export const changes: Changes = { base: "main", cut: false, files: [{ path: "docs/install.md", add: 60, del: 86, lines: ["@@ -1,4 +1,3 @@", "-Nine steps", "+Three steps"], cut: false }, { path: "docs/troubleshooting.md", add: 60, del: 0, lines: ["+Troubleshooting"], cut: false }] };
export const recent: Session[] = [session({ id: "r1", dir: "atlas", task: "Upgrade to Node 22", state: "ended", ended_at: now - 9000 }), session({ id: "r2", dir: "docs-site", task: "Dark mode", state: "ended", ended_at: now - 90000 })];
export const usage: Usage = { five_hour: { pct: 45, resets_at: now + 7200, at: now - 30 }, seven_day: { pct: 76, resets_at: now + 200000, at: now - 30 }, codex_five_hour: { pct: 18, resets_at: now + 9000, at: now - 60 }, codex_seven_day: null };
