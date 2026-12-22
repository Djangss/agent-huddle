//! Pure session-state reducer: hook event JSON in, session list out. No I/O.
pub mod act;
pub mod commands;
pub mod config;
pub mod demo;
pub mod git;
pub mod keys;
pub mod launch;
pub mod pr;
pub mod remote;
pub mod story;
pub mod summarize;
use std::collections::BTreeMap;
pub mod switch;
pub mod usage;
pub use usage::{apply_codex_tail, apply_statusline, Limit, Usage};
pub mod voice;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Working,
    Waiting,
    Done,
    Idle,
    Ended,
    Error,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Todo {
    pub content: String,
    pub status: String,
    #[serde(rename = "activeForm", default)]
    pub active_form: String,
}

/// Permission dialog waiting on the widget's answer (PermissionRequest hook).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Pending {
    pub tool: String,
    pub detail: String,
    /// AskUserQuestion's `questions` array, verbatim; None for permission requests.
    #[serde(default)]
    pub questions: Option<Value>,
    /// "perm", "risky" (destructive Bash command), "plan" (ExitPlanMode) or "choice" (AskUserQuestion).
    #[serde(default)]
    pub kind: String,
    /// ExitPlanMode's `plan` text.
    #[serde(default)]
    pub plan: Option<String>,
    /// The rule "Allow always" would add, e.g. `Bash(cargo test:*)`; only for plain permissions that carry a safe `permission_suggestions`.
    #[serde(default)]
    pub rule: Option<String>,
    /// Claude's plain sentence for the call (Bash `description`), shown above the command.
    #[serde(default)]
    pub desc: Option<String>,
    /// Bash only: the whole command, as the hook sent it (`detail` is its first line, cut).
    #[serde(default)]
    pub command: Option<String>,
    /// The `RISKY` entries found in `command`, for the card to show in red.
    #[serde(default)]
    pub risks: Vec<String>,
}

/// A non-dialog "needs you" signal (Notification, StopFailure, Elicitation). Cleared by the next prompt or tool event.
/// kind: form, input, login, limit, error, waiting, perm.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Alert {
    pub kind: String,
    pub detail: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// One tag on a card. icon = Heroicons file name; tone: "need" (+ " bad" when risky), "ok", "warn", "bad" or "" (muted).
/// family: "need" (asks something of the user), "status" (what the session is doing) or "info" (branch, files, model...).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Chip {
    pub icon: String,
    pub label: String,
    pub tone: String,
    #[serde(default = "info")]
    pub family: String,
    #[serde(default)]
    pub url: Option<String>,
}

fn info() -> String {
    "info".into()
}

/// One prompt and its final reply (Stop). The reply is None while the turn runs.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Exchange {
    pub prompt: String,
    #[serde(default)]
    pub interrupted: bool,
    pub reply: Option<String>,
    pub at: u64,
}

/// An Issue or PR label. state: "open" | "merged" | "closed".
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Ref {
    pub number: u32,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
}

pub const EXCHANGES: usize = 3;
pub const EXCHANGE_CAP: usize = 4096;

/// At most `EXCHANGE_CAP` bytes of `t`, cut on a char boundary.
fn cap(t: &str) -> String {
    let mut i = t.len().min(EXCHANGE_CAP);
    while !t.is_char_boundary(i) {
        i -= 1;
    }
    t[..i].into()
}

/// One subagent of a session (SubagentStart..SubagentStop).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Sub {
    pub id: String,
    pub kind: String,
    pub desc: String,
    pub background: bool,
    /// Model the parent's Agent call asked for ("" = inherited).
    #[serde(default)]
    pub model: String,
    /// Reasoning effort the call asked for ("" = default).
    #[serde(default)]
    pub effort: String,
    pub started_at: u64,
    pub ended_at: Option<u64>,
    /// Current activity ("Reading main.rs"), tool calls so far, output tail (same shape as the session's).
    pub tool: String,
    pub tools: u32,
    pub output: Vec<String>,
    /// First line of its final report.
    pub result: String,
}

/// One tool call of the current turn, as Claude Code lists it: `Bash(cmd)` then its output under it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Step {
    /// `tool_use_id`, to match PostToolUse to its PreToolUse when tools run in parallel.
    pub id: String,
    pub tool: String,
    /// Command, file, pattern or URL, capped at STEP_ARG.
    pub arg: String,
    /// The plain sentence Claude gives a Bash call ("Run the test suite"); empty for other tools.
    #[serde(default)]
    pub desc: String,
    /// None while running, then whether it succeeded.
    pub ok: Option<bool>,
    /// When it finished (unix secs); with `at`, its duration (a permission wait included).
    #[serde(default)]
    pub end: Option<u64>,
    /// Last STEP_LINES lines of its output, or a count ("120 lines") for Read/Glob.
    pub out: Vec<String>,
    pub at: u64,
}

pub const STEPS: usize = 40;
/// Output lines kept per step; the UI shows the last 3 until the step is opened.
pub const STEP_LINES: usize = 20;
pub const STEP_ARG: usize = 300;

/// Finished subagents stay listed this long.
pub const SUB_KEEP_SECS: u64 = 600;

fn chip(icon: &str, label: impl Into<String>, tone: &str) -> Chip {
    let family = if tone.starts_with("need") { "need" } else { "info" };
    Chip { icon: icon.into(), label: label.into(), tone: tone.into(), family: family.into(), url: None }
}

fn status(icon: &str, label: impl Into<String>, tone: &str) -> Chip {
    Chip { family: "status".into(), ..chip(icon, label, tone) }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    pub id: String,
    /// A Codex launch gets a mascot before its first hook supplies the session id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mascot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_cwd: Option<String>,
    pub cwd: String,
    pub dir: String,
    pub task: Option<String>,
    /// The first prompt's first line: what the session set out to do. The card's sentence leads with it.
    #[serde(default)]
    pub goal: Option<String>,
    pub renamed: bool,
    pub todos: Vec<Todo>,
    pub last_tool: Option<String>,
    pub subtitle: String,
    /// Last OUT_LINES non-empty lines of tool output (PostToolUse tool_response).
    #[serde(default)]
    pub output: Vec<String>,
    pub progress_label: String,
    pub done: usize,
    pub total: usize,
    pub state: State,
    /// Last sentence of the final reply when it asks the user something in plain text (Stop). Cleared by the next prompt.
    #[serde(default)]
    pub question: Option<String>,
    /// Items of the last `<huddle-todo>` block of the final reply: what Claude needs the user to check or do (Stop). Cleared by the next prompt.
    #[serde(default)]
    pub todo: Vec<String>,
    /// Never loaded from disk: the hook connection it belongs to dies with the daemon.
    #[serde(default, skip_deserializing)]
    pub pending: Option<Pending>,
    #[serde(default)]
    pub alert: Option<Alert>,
    /// Needs-you chips first (priority order), then info chips. Derived; refreshed by `apply` and `tick`.
    #[serde(default)]
    pub chips: Vec<Chip>,
    #[serde(default)]
    pub mode: String,
    // Per-turn counters, reset by the next prompt.
    #[serde(default)]
    pub denied: u32,
    #[serde(default)]
    pub fails: u32,
    #[serde(default)]
    pub fail_tool: String,
    #[serde(default)]
    pub fail_run: u32,
    #[serde(default)]
    pub tests: Option<bool>,
    #[serde(default)]
    pub pushed: bool,
    #[serde(default)]
    pub files: Vec<String>,
    /// Subagents in start order: running ones, and finished ones kept SUB_KEEP_SECS. Keyed by `id` (agent_id).
    #[serde(default)]
    pub subs: Vec<Sub>,
    /// Parent `Agent` calls not yet matched to a SubagentStart: (type, description, background). FIFO.
    #[serde(default, skip)]
    pub queue: Vec<(String, String, bool, String, String)>,
    /// The parent's Stop arrived while subagents still ran: state stays Working until the last one stops.
    #[serde(default)]
    pub stopped: bool,
    /// Tool started by PreToolUse and not yet finished: (name, unix secs).
    #[serde(default)]
    pub running: Option<(String, u64)>,
    /// Tool calls of the current turn, oldest first, at most STEPS. Cleared by the next prompt.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Unsent text per field ("reply", "answer"), shared by the widget and the phone. Empty text has no entry.
    #[serde(default)]
    pub drafts: BTreeMap<String, String>,
    #[serde(default)]
    pub compacting: bool,
    #[serde(default)]
    pub ctx_pct: Option<u32>,
    #[serde(default)]
    pub model: Option<String>,
    /// Effort level: from the status line, the hooks, the transcript on Stop, or a switch made here.
    #[serde(default)]
    pub effort: Option<String>,
    /// When the status line last set `ctx_pct`/`model`; the transcript fallback stays out for FRESH_SECS after.
    #[serde(default)]
    pub ctx_exact_at: Option<u64>,
    /// Tokens that make 100 % on the status line (the auto-compact window when one is set); the transcript fallback divides by it.
    #[serde(default)]
    pub ctx_window: Option<u64>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub worktree: bool,
    /// Root of the linked checkout, even when the session runs in a subdirectory.
    #[serde(default)]
    pub worktree_root: Option<String>,
    /// Main repository root (a worktree's too): the list groups sessions by it.
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub pr_url: Option<String>,
    /// Last EXCHANGES prompt/reply pairs, newest last.
    #[serde(default)]
    pub exchanges: Vec<Exchange>,
    #[serde(default)]
    pub issue: Option<Ref>,
    #[serde(default)]
    pub pr: Option<Ref>,
    /// CI of that PR, and what was already said about it.
    #[serde(default)]
    pub pr_watch: pr::Watch,
    /// The agent's other open PRs, oldest first.
    #[serde(default)]
    pub pr_more: Vec<pr::Watch>,
    /// First line of the last reply (Stop).
    #[serde(default)]
    pub reply: Option<String>,
    /// whisrs voice agent name and its `claude attach` id (background session listed in whisrs' agents.json).
    #[serde(default)]
    pub voice: Option<String>,
    #[serde(default)]
    pub bg_id: Option<String>,
    /// Path of the session transcript (hook `transcript_path`); read for summaries.
    #[serde(default)]
    pub transcript: Option<String>,
    /// Messages typed here while it was busy, oldest first; the daemon sends one at each turn end.
    #[serde(default)]
    pub queued: Vec<String>,
    /// The last reply has a question near its end (`asks_near_end`, on the whole message). Queued messages get `NOT_AN_ANSWER`.
    #[serde(default)]
    pub asked: bool,
    /// When the last queued message was typed, until its prompt event arrives: no second one goes out meanwhile.
    #[serde(default, skip)]
    pub queue_sent: Option<u64>,
    pub tmux_pane: Option<String>,
    pub term_program: Option<String>,
    pub ppid: Option<u64>,
    /// Agent tool behind the session, from the hook (`huddle-hook <Event> codex`); None means Claude Code.
    #[serde(default)]
    pub agent: Option<String>,
    pub updated_at: u64,
    pub ended_at: Option<u64>,
}

/// Seconds a tool may run before the "Bash 3m" chip, and silence before "Stalled".
pub const LONG_RUN_SECS: u64 = 120;
pub const STALL_SECS: u64 = 300;
pub const QUEUE_MAX: usize = 10;
/// A local slash command (/cost) raises no prompt event: the next queued message goes out after this long anyway.
pub const QUEUE_GAP_SECS: u64 = 20;
/// Put before a queued message when the reply it did not see ends on a question: an early "yes" must not approve it.
pub const NOT_AN_ANSWER: &str = "[Written before your last reply, so not an answer to its question] ";
pub const OUT_LINES: usize = 5;
pub const OUT_COLS: usize = 200;
// shortcut: crashed sessions never send SessionEnd, so drop after 12h of silence.
pub const PRUNE_STALE_SECS: u64 = 12 * 3600;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str()
}

/// A line ending in "?" among the last 6 non-empty lines, code blocks and 💡 footers ("Did you know…?") left out. May mark a message for nothing, never the reverse.
fn asks_near_end(reply: &str) -> bool {
    let mut code = false;
    let lines: Vec<&str> = reply.lines().map(str::trim).filter(|l| {
        let fence = l.starts_with("```");
        code ^= fence;
        !l.is_empty() && !fence && !code && !l.starts_with('💡')
    }).collect();
    lines.iter().rev().take(6).any(|l| l.trim_end_matches(['*', '_', '"', ')', '`']).ends_with('?'))
}

fn short(t: &str, n: usize) -> String {
    let t = t.lines().next().unwrap_or("").trim();
    if t.chars().count() <= n { t.into() } else { format!("{}…", t.chars().take(n).collect::<String>().trim_end()) }
}

fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

const STOP: [&str; 29] = [
    "the", "a", "an", "to", "of", "in", "on", "for", "and", "so", "my", "this", "that", "please", "can", "could", "would", "will", "you", "i", "we", "me",
    "want", "need", "help", "just", "lets", "let's", "it",
];

/// First 3 words of a prompt, punctuation and filler (articles, "can you", "please"...) dropped.
fn task_name(prompt: &str) -> Option<String> {
    let w: Vec<&str> = prompt
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty() && !STOP.contains(&w.to_lowercase().as_str()))
        .take(3)
        .collect();
    (!w.is_empty()).then(|| short(&w.join(" "), 28))
}

/// Text out of a tool_response. Shapes differ per tool: Bash {stdout,stderr}, Read {file:{content}},
/// Grep {content}, Glob {filenames}, or a plain string / content-block array. Write/Edit yield nothing.
/// Append the last OUT_LINES non-empty lines of `buf` to a tail, keeping OUT_LINES.
fn push_tail(out: &mut Vec<String>, buf: &str) {
    let mut new: Vec<String> = buf.lines().rev().map(str::trim_end).filter(|l| !l.is_empty()).take(OUT_LINES).map(|l| l.chars().take(OUT_COLS).collect()).collect();
    new.reverse();
    out.extend(new);
    out.drain(..out.len().saturating_sub(OUT_LINES));
}

fn out_text(v: &Value, buf: &mut String) {
    match v {
        Value::String(t) => {
            buf.push_str(t);
            buf.push('\n');
        }
        Value::Array(a) => a.iter().for_each(|x| out_text(x, buf)),
        Value::Object(o) => ["stdout", "stderr", "content", "text", "file", "filenames"].iter().filter_map(|k| o.get(*k)).for_each(|x| out_text(x, buf)),
        _ => {}
    }
}

fn tool_subtitle(name: &str, input: &Value) -> String {
    let file = || s(input, "file_path").map(base).unwrap_or("file").to_string();
    match name {
        // Claude's own sentence for the call reads better than a command cut at 40 chars.
        "Bash" => s(input, "description").filter(|d| !d.trim().is_empty()).map_or_else(|| format!("Running {}", short(s(input, "command").unwrap_or("command"), 40)), |d| short(d, 60)),
        "Read" => format!("Reading {}", file()),
        "Edit" | "MultiEdit" | "NotebookEdit" => format!("Editing {}", file()),
        "Write" => format!("Writing {}", file()),
        "Grep" | "Glob" => format!("Searching {}", short(s(input, "pattern").unwrap_or(""), 30)),
        "WebFetch" | "WebSearch" => "Browsing the web".into(),
        "Task" | "Agent" => "Running a subagent".into(),
        "TodoWrite" => "Planning".into(),
        "apply_patch" => "Editing files".into(), // Codex
        n => format!("Using {n}"),
    }
}

fn step_arg(name: &str, input: &Value) -> String {
    let k = match name {
        "Bash" => "command",
        "Read" | "Edit" | "MultiEdit" | "Write" => "file_path",
        "NotebookEdit" => "notebook_path",
        "Grep" | "Glob" => "pattern",
        "WebFetch" => "url",
        "WebSearch" => "query",
        "Task" | "Agent" => "description",
        _ => "",
    };
    let a = s(input, k).unwrap_or("");
    let a = if k.ends_with("path") { base(a) } else { a };
    // Multi-line commands on one line, like Claude Code's header.
    let a = a.split_whitespace().collect::<Vec<_>>().join(" ");
    if a.chars().count() <= STEP_ARG { a } else { format!("{}…", a.chars().take(STEP_ARG).collect::<String>()) }
}

/// Step output: a count for tools whose content is noise, else the last STEP_LINES lines.
fn step_out(tool: &str, buf: &str) -> Vec<String> {
    let n = buf.lines().filter(|l| !l.trim().is_empty()).count();
    match tool {
        "Read" => vec![format!("{n} lines")],
        "Glob" => vec![format!("{n} files")],
        _ => {
            let mut out: Vec<String> = buf.lines().rev().map(str::trim_end).filter(|l| !l.is_empty()).take(STEP_LINES).map(|l| l.chars().take(OUT_COLS).collect()).collect();
            out.reverse();
            out
        }
    }
}

/// Close the step of this event: by `tool_use_id`, else the oldest running one of the same tool.
fn step_end(steps: &mut [Step], ev: &Value, tool: &str, ok: bool, out: Vec<String>, now: u64) {
    let id = s(ev, "tool_use_id").unwrap_or("");
    if let Some(st) = steps.iter_mut().find(|x| x.ok.is_none() && if id.is_empty() { x.tool == tool } else { x.id == id }) {
        st.ok = Some(ok);
        st.out = out;
        st.end = Some(now);
    }
}

/// The last sentence of a reply, if it ends with `?` (trailing markdown/quotes ignored).
fn question(msg: &str) -> Option<String> {
    let md = |c: char| c.is_whitespace() || "*_\"'()`".contains(c);
    let body = msg.trim_end_matches(md).strip_suffix('?')?;
    let start = body.rfind(['.', '!', '?', '\n']).map_or(0, |i| i + 1);
    Some(short(&format!("{}?", body[start..].trim_matches(md)), 200))
}

const TODO_ITEMS: usize = 8;
const TODO_LEN: usize = 120;

/// Items of the LAST `<huddle-todo>` block of a reply (text may follow it; blocks inside ``` fences and unclosed blocks are ignored).
/// Items are `- ` or `- [ ] ` lines, trimmed and capped. Empty when there is no block or the last one has no items.
fn todo(msg: &str) -> Vec<String> {
    // Tags may sit anywhere (same line as items or prose); fenced code and `inline` mentions are examples, not requests.
    let (mut fenced, mut text) = (false, String::new());
    for l in msg.lines() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            text.push_str(l);
            text.push('\n');
        }
    }
    let (open, close) = ("<huddle-todo>", "</huddle-todo>");
    for (end, _) in text.rmatch_indices(close) {
        let Some(start) = text[..end].rfind(open) else { break };
        if text[..start].ends_with('`') {
            continue;
        }
        return text[start + open.len()..end]
            .lines()
            .map(|l| {
                let i = l.trim().strip_prefix("- ").unwrap_or(l.trim()).trim_start();
                ["[ ]", "[x]", "[X]"].iter().find_map(|b| i.strip_prefix(b)).unwrap_or(i).trim()
            })
            .filter(|i| !i.is_empty())
            .take(TODO_ITEMS)
            .map(|i| short(i, TODO_LEN))
            .collect();
    }
    vec![]
}

// shortcut: substring match on the lowercased command, no shell parsing; misses obfuscated forms, may flag `echo "rm -rf"`.
const RISKY: [&str; 13] = ["rm -r", "rm -fr", "git push --force", "git push -f", "git reset --hard", "git clean -f", "drop table", "drop database", "kubectl delete", "mkfs", "dd if=", "chmod -r 777", "> /dev/sd"];
/// What a session says before its first message, one per line. Fixed lines: no model is asked. The app rotates them too (Spark.svelte).
const SPARKS: &str = include_str!("sparks.txt");

/// The same line for the same session.
fn spark(id: &str) -> &'static str {
    let lines: Vec<&str> = SPARKS.lines().collect();
    lines[id.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b.into())) % lines.len()]
}

const TESTS: [&str; 9] = ["cargo test", "pytest", "npm test", "npm run test", "pnpm test", "yarn test", "go test", "make test", "vitest"];

fn found(cmd: &str, list: &[&str]) -> Vec<String> {
    let c = cmd.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    list.iter().filter(|k| c.contains(*k)).map(|k| k.to_string()).collect()
}

fn has_any(cmd: &str, list: &[&str]) -> bool {
    !found(cmd, list).is_empty()
}

fn tool_kind(tool: &str) -> &str {
    match tool {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" => "Edit",
        "WebFetch" | "WebSearch" => "Web",
        t if t.starts_with("mcp__") => "MCP",
        t => t,
    }
}

/// The PRs a command opened: `gh pr create` prints each URL alone on its line. Without such a line, the first URL in the text.
fn pr_urls(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for u in text.lines().map(str::trim).filter(|l| pr::parse_url(l).is_some()) {
        if !all.iter().any(|a| a == u) {
            all.push(u.into());
        }
    }
    if all.is_empty() { pr_url(text).into_iter().collect() } else { all }
}

/// `https://github.com/o/r/pull/12` in command output.
fn pr_url(text: &str) -> Option<String> {
    text.split_whitespace().map(|w| w.trim_matches(|c: char| "\"'<>()".contains(c))).find(|w| w.starts_with("https://") && w.contains("/pull/") && w.rsplit('/').next().is_some_and(|n| n.parse::<u32>().is_ok())).map(Into::into)
}

/// `claude-opus-4-7-20251101[1m]` -> `opus-4-7`.
fn model_name(m: &str) -> String {
    let m = m.split('[').next().unwrap_or(m).trim_start_matches("claude-");
    match m.rsplit_once('-') {
        Some((a, d)) if d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()) => a.into(),
        _ => m.into(),
    }
}

/// Model and context tokens of the last assistant turn in a transcript tail (JSONL; the first line may be cut).
pub fn tail_usage(tail: &str) -> Option<(String, u64)> {
    tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|v| {
        let m = v.get("message")?;
        let u = m.get("usage")?;
        let n = |k| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        let model = m.get("model")?.as_str()?;
        (!model.starts_with('<')).then(|| (model.to_string(), n("input_tokens") + n("cache_read_input_tokens") + n("cache_creation_input_tokens")))
    })
}

/// Effort level of the last assistant line in a transcript tail; models without one write none.
pub fn tail_effort(tail: &str) -> Option<String> {
    let v = tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["type"] == "assistant")?;
    v["effort"].as_str().map(Into::into)
}

/// Model slug and effort of the last turn in a Codex rollout tail (its `turn_context` line).
pub fn tail_codex_model(tail: &str) -> Option<(String, Option<String>)> {
    let v = tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["type"] == "turn_context")?;
    Some((v["payload"]["model"].as_str()?.into(), v["payload"]["effort"].as_str().map(Into::into)))
}

/// Newest Claude Code version the hook payloads were checked on. Moves together with the "checked on" lines in docs/HOW-IT-WORKS.md.
pub const CHECKED_VERSION: &str = "2.1.355";

fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim().split('.').map(|n| n.parse().ok());
    Some((p.next()??, p.next()??, p.next()??))
}

/// True when `v` parses and is newer than `CHECKED_VERSION`.
pub fn newer_than_checked(v: &str) -> bool {
    matches!((parse_version(v), parse_version(CHECKED_VERSION)), (Some(a), Some(b)) if a > b)
}

/// `version` of the last transcript line that has one (the first line of a tail may be cut).
pub fn tail_version(tail: &str) -> Option<String> {
    tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|v| v.get("version")?.as_str().map(Into::into))
}

/// Branch name from `.git/HEAD` text; a detached HEAD gives the short hash.
pub fn head_branch(head: &str) -> String {
    let h = head.trim();
    h.strip_prefix("ref: refs/heads/").map_or_else(|| h.chars().take(7).collect(), Into::into)
}

/// Daemon-side enrichment: model and context size from the transcript tail.
// shortcut: a hook gives the model's full window, not the auto-compact one; with neither status line nor hook, window is 1M when the model id says 1m or usage already exceeds 200k, else 200k; the transcript does not record it.
pub fn set_usage(sessions: &mut [Session], id: &str, model: &str, tokens: u64) {
    if let Some(x) = sessions.iter_mut().find(|x| x.id == id && !x.ctx_exact_at.is_some_and(|t| x.updated_at.saturating_sub(t) <= usage::FRESH_SECS)) {
        let win = x.ctx_window.unwrap_or(if model.contains("1m") || tokens > 200_000 { 1_000_000 } else { 200_000 });
        x.ctx_exact_at = None; // an estimate now: the footer shows "~"
        x.model = Some(model_name(model));
        x.ctx_pct = Some((tokens * 100 / win).min(100) as u32);
        x.derive(x.updated_at);
    }
}

/// True when the branch changed: the caller then asks `gh` once (`act::gh_lookup`) and reports back with `set_refs`.
pub fn set_git(sessions: &mut [Session], id: &str, branch: Option<String>, worktree_root: Option<String>, repo: Option<String>) -> bool {
    let Some(x) = sessions.iter_mut().find(|x| x.id == id) else { return false };
    let changed = x.branch != branch;
    if changed {
        x.issue = branch.as_deref().and_then(act::issue_from_branch).map(|number| Ref { number, url: None, title: None, state: None });
        x.pr = None;
        // With a branch, `set_refs` follows: it may be the PR's own one, made this turn, and then the watch goes on.
        if branch.is_none() {
            pr::sync(x);
        }
    }
    x.worktree = worktree_root.is_some();
    (x.branch, x.worktree_root, x.repo) = (branch, worktree_root, repo);
    x.derive(x.updated_at);
    changed
}

/// Result of `act::gh_lookup` for `branch`; ignored when the session moved to another branch meanwhile. A missing issue keeps the branch-derived one.
pub fn set_refs(sessions: &mut [Session], id: &str, branch: &str, issue: Option<Ref>, pr: Option<Ref>) {
    if let Some(x) = sessions.iter_mut().find(|x| x.id == id && x.branch.as_deref() == Some(branch)) {
        x.issue = issue.or(x.issue.take());
        x.pr = pr.or(x.pr.take());
        pr::sync(x);
        x.pr_watch.next = Some(0);
        x.derive(x.updated_at);
    }
}

/// Re-derive time-based chips (long run, stalled). True when any session's chips changed.
pub fn tick(sessions: &mut [Session], now: u64) -> bool {
    let mut changed = false;
    for x in sessions {
        let before = std::mem::take(&mut x.chips);
        let n = x.subs.len();
        x.subs.retain(|g| g.ended_at.is_none_or(|e| now.saturating_sub(e) <= SUB_KEEP_SECS));
        x.derive(now);
        changed |= x.chips != before || x.subs.len() != n;
    }
    changed
}

impl Session {
    pub fn running(&self) -> usize {
        self.subs.iter().filter(|g| g.ended_at.is_none()).count()
    }

    /// Top-priority needs-you chip.
    pub fn need(&self) -> Option<&Chip> {
        self.chips.first().filter(|c| c.family == "need")
    }

    /// `need_key` for what hook events announce. A PR need is left out: `pr::update` announces it, once.
    pub fn hook_need(&self) -> Option<String> {
        self.need_key().filter(|_| self.need().is_some_and(|c| c.icon != pr::CI_ICON && c.icon != pr::REVIEW_ICON))
    }

    /// What a device chooses to be told about (`push::KINDS`): the kind of the top need.
    pub fn need_kind(&self) -> &'static str {
        match self.need().map_or("", |c| c.icon.as_str()) {
            "lock-closed" | "shield-exclamation" | "clipboard-document-list" => "perm",
            "key" | "credit-card" | "exclamation-triangle" => "error",
            _ => "question",
        }
    }

    /// Identity of the current top need, so the daemon fires one sound and one notification per new request.
    pub fn need_key(&self) -> Option<String> {
        let d = self.pending.as_ref().map(|p| &p.detail).or(self.todo.first()).or(self.question.as_ref()).or(self.alert.as_ref().map(|a| &a.detail));
        self.need().map(|c| format!("{}|{}", c.icon, d.map_or("", |d| d)))
    }

    /// A typed reply may be sent to this session's prompt: it is not busy and no dialog is open.
    pub fn can_reply(&self) -> bool {
        self.pending.is_none() && match self.state {
            State::Idle | State::Done => true,
            State::Waiting => self.question.is_some() || self.alert.as_ref().is_some_and(|a| a.kind == "waiting"),
            _ => false,
        }
    }

    /// Takes a "send to all" message now: in tmux and at its prompt. Never mid-turn: after a timeout or a "terminal" answer
    /// the card says Working while the terminal still shows the dialog, and the Enter we type would confirm it.
    pub fn takes_broadcast(&self) -> bool {
        self.tmux_pane.is_some() && self.can_reply()
    }

    /// A message for this session waits for the turn's end instead of being typed now: in tmux and busy.
    /// Not after an API error: no turn end will come.
    pub fn can_queue(&self) -> bool {
        self.tmux_pane.is_some() && self.voice.is_none() && !self.can_reply() && !matches!(self.state, State::Error | State::Ended)
    }

    pub fn enqueue(&mut self, text: String) -> Result<(), String> {
        if self.queued.len() >= QUEUE_MAX {
            return Err(format!("{QUEUE_MAX} messages are already queued"));
        }
        self.queued.push(text);
        Ok(())
    }

    /// The turn is over and no dialog is known: at its prompt, or only background subagents still run.
    pub fn at_plain_prompt(&self) -> bool {
        self.tmux_pane.is_some() && self.pending.is_none() && self.alert.as_ref().is_none_or(|a| a.kind == "waiting")
            && (self.can_reply() || self.stopped && self.state == State::Working)
    }

    /// The queued message to type now, removed from the queue. When Claude ended on a question, a message written before it
    /// is marked as no answer (commands keep their first character), and an automatic CI message waits. `question` only reads
    /// the last sentence; text added after it (a hook's footer) hides the question, so `asked` looks at the end of the reply too.
    pub fn next_queued(&mut self, now: u64) -> Option<String> {
        if !self.at_plain_prompt() || self.queue_sent.is_some_and(|t| now < t + QUEUE_GAP_SECS) {
            return None;
        }
        let asks = self.asked || self.question.is_some();
        let i = self.queued.iter().position(|q| !asks || self.prs().all(|w| w.queued.as_ref() != Some(q)))?;
        self.queue_sent = Some(now);
        let text = self.queued.remove(i);
        Some(if asks && !text.starts_with(['/', '!', '#']) && !text.starts_with(NOT_AN_ANSWER) { format!("{NOT_AN_ANSWER}{text}") } else { text })
    }

    /// Every PR it follows, the current one first.
    pub fn prs(&self) -> impl Iterator<Item = &pr::Watch> {
        std::iter::once(&self.pr_watch).chain(&self.pr_more)
    }

    pub fn prs_mut(&mut self) -> impl Iterator<Item = &mut pr::Watch> {
        std::iter::once(&mut self.pr_watch).chain(&mut self.pr_more)
    }

    pub fn title(&self) -> String {
        if let Some(v) = &self.voice {
            return v.clone();
        }
        self.task.as_ref().map_or_else(|| self.dir.clone(), |t| format!("{} · {t}", self.dir))
    }

    /// Keep the new pane and process from SessionStart. Never revive pending actions.
    pub fn restore_codex(&mut self, old: &Session) {
        if self.agent.as_deref() != Some("codex") || self.agent != old.agent || self.id != old.id || !self.exchanges.is_empty() {
            return;
        }
        self.exchanges.clone_from(&old.exchanges);
        self.todo.clone_from(&old.todo);
        self.start_cwd = old.start_cwd.clone().or(self.start_cwd.take());
        self.model = self.model.take().or_else(|| old.model.clone());
        if self.model == old.model {
            self.effort.clone_from(&old.effort);
        }
    }

    pub fn set_draft(&mut self, field: &str, text: String) {
        if text.is_empty() { self.drafts.remove(field); } else { self.drafts.insert(field.into(), text); }
    }

    pub fn new(id: &str, now: u64) -> Self {
        Session {
            id: id.into(), mascot_id: None, start_cwd: None, cwd: String::new(), dir: String::new(), task: None, goal: None, renamed: false,
            todos: vec![], last_tool: None, subtitle: String::new(), output: vec![], progress_label: String::new(),
            done: 0, total: 0, state: State::Idle, question: None, todo: vec![], pending: None, alert: None, chips: vec![], mode: String::new(),
            denied: 0, fails: 0, fail_tool: String::new(), fail_run: 0, tests: None, pushed: false, files: vec![], subs: vec![], queue: vec![], queued: vec![], asked: false, queue_sent: None, stopped: false, running: None, steps: vec![], drafts: BTreeMap::new(),
            compacting: false, ctx_pct: None, model: None, effort: None, ctx_exact_at: None, ctx_window: None, branch: None, worktree: false, worktree_root: None, repo: None, pr_url: None, exchanges: vec![], issue: None, pr: None, pr_watch: pr::Watch::default(), pr_more: vec![], reply: None, voice: None, bg_id: None, transcript: None, tmux_pane: None, term_program: None, ppid: None, agent: None,
            updated_at: now, ended_at: None,
        }
    }

    fn derive(&mut self, now: u64) {
        self.done = self.todos.iter().filter(|t| t.status == "completed").count();
        self.total = self.todos.len();
        let cur = self.todos.iter().find(|t| t.status == "in_progress");
        self.progress_label = cur
            .or_else(|| self.todos.iter().find(|t| t.status == "pending"))
            .or(self.todos.last())
            .map_or(String::new(), |t| t.content.clone());
        let kind = self.pending.as_ref().map_or("", |p| p.kind.as_str());
        self.subtitle = match self.state {
            _ if kind == "choice" => "asks a question".into(),
            _ if kind == "plan" => "plan ready".into(),
            _ if kind == "risky" => "risky command".into(),
            _ if self.pending.is_some() && self.id.starts_with(PLACEHOLDER) => "trust this folder?".into(),
            _ if self.pending.is_some() => "needs permission".into(),
            s if s != State::Working && !self.todo.is_empty() => self.todo[0].clone(),
            s if s != State::Working && self.question.is_some() => self.question.clone().unwrap_or_default(),
            s if s != State::Working && self.prs().any(|w| w.alert) && self.alert.as_ref().is_none_or(|a| a.kind == "waiting") => "CI failed".into(),
            s if s != State::Working && self.alert.is_some() => self.alert.as_ref().map(|a| a.detail.clone()).unwrap_or_default(),
            State::Working if self.stopped => format!("{} subagent{} working", self.running(), if self.running() == 1 { "" } else { "s" }),
            State::Waiting => "Needs attention".into(),
            State::Done if self.voice.is_some() => self.reply.clone().unwrap_or_else(|| "Done".into()),
            State::Done => "Done".into(),
            State::Idle if self.exchanges.is_empty() => spark(&self.id).into(),
            State::Idle => "Idle".into(),
            State::Ended => "Ended".into(),
            State::Error => "Error".into(),
            State::Working => cur
                .map(|t| t.active_form.clone())
                .filter(|a| !a.is_empty())
                .or(self.last_tool.clone())
                .unwrap_or_else(|| "Working".into()),
        };
        self.chips = self.chips(now);
    }

    fn chips(&self, now: u64) -> Vec<Chip> {
        let mut c = vec![];
        if let Some(p) = &self.pending {
            c.push(match p.kind.as_str() {
                "plan" => chip("clipboard-document-list", "Plan", "need"),
                "choice" => chip("question-mark-circle", "Choice", "need"),
                "risky" => chip("shield-exclamation", "Risky", "need bad"),
                _ => chip("lock-closed", format!("Permission · {}", tool_kind(&p.tool)), "need"),
            });
        }
        if !self.todo.is_empty() {
            c.push(chip("check", format!("For you · {}", self.todo.len()), "need"));
        } else if self.question.is_some() {
            c.push(chip("chat-bubble-left-ellipsis", "Reply", "need"));
        }
        if let Some(a) = &self.alert {
            let (icon, label) = match a.kind.as_str() {
                "form" => ("document-text", "Form"),
                "input" => ("user-group", "Input"),
                "login" => ("key", "Login"),
                "limit" => ("credit-card", "Limit"),
                "error" => ("exclamation-triangle", "Error"),
                "waiting" => ("moon", "Waiting"),
                _ if self.pending.is_some() => ("", ""), // the dialog is already shown
                _ => ("lock-closed", "Permission"),
            };
            if !icon.is_empty() {
                // Waiting for the next prompt is a status: it would otherwise put every idle session in the needs-you zone.
                let base = if a.kind == "waiting" { status(icon, label, "") } else { chip(icon, label, "need") };
                c.push(Chip { url: a.url.clone(), ..base });
            }
        }
        let reviews: usize = self.prs().map(|w| w.review).sum();
        for (on, icon, label) in [(self.prs().find(|w| w.review > 0), pr::REVIEW_ICON, format!("Review · {reviews}")), (self.prs().find(|w| w.alert), pr::CI_ICON, "CI failed".into())] {
            if let Some(url) = on.map(|w| w.url.clone()) {
                // After the other needs, before the "Waiting" status: a need must come first to count as one.
                let at = c.iter().take_while(|x| x.family == "need" && x.icon != pr::REVIEW_ICON).count();
                c.insert(at, Chip { url, ..chip(icon, label, "need") });
            }
        }
        match self.mode.as_str() {
            "plan" => c.push(chip("shield-check", "plan", "")),
            "auto" => c.push(chip("shield-check", "auto", "")),
            "acceptEdits" => c.push(chip("shield-check", "accept", "")),
            "bypassPermissions" => c.push(chip("shield-exclamation", "bypass", "bad")),
            _ => {}
        }
        if self.fail_run >= 3 {
            c.push(status("arrow-path", format!("Loop · {}", self.fail_tool), "bad"));
        } else if self.fails > 0 {
            c.push(status("x-circle", format!("Failures ×{}", self.fails), "warn"));
        }
        match self.tests {
            Some(true) => c.push(status("beaker", "Tests pass", "ok")),
            Some(false) => c.push(status("beaker", "Tests fail", "bad")),
            None => {}
        }
        match &self.running {
            Some((t, at)) if self.state == State::Working && now.saturating_sub(*at) > LONG_RUN_SECS => c.push(status("clock", format!("{t} {}m", now.saturating_sub(*at) / 60), "warn")),
            None if self.state == State::Working && now.saturating_sub(self.updated_at) > STALL_SECS => c.push(status("pause-circle", "Stalled", "warn")),
            _ => {}
        }
        if self.denied > 0 {
            c.push(status("no-symbol", format!("Auto-denied ×{}", self.denied), "warn"));
        }
        if self.running() > 0 {
            c.push(status("cpu-chip", format!("×{} subagents", self.running()), ""));
        }
        if self.compacting {
            c.push(status("circle-stack", "Compacting", "warn"));
        } else if let Some(p) = self.ctx_pct {
            c.push(chip("circle-stack", format!("ctx {p}%"), if p >= 85 { "warn" } else { "" }));
        }
        if let Some(b) = &self.branch {
            c.push(chip("code-bracket-square", b.clone(), ""));
        }
        if self.pushed {
            c.push(status("arrow-up-tray", "Pushed", "ok"));
        }
        if let Some(u) = &self.pr_url {
            c.push(Chip { url: Some(u.clone()), ..chip("link", format!("PR #{}", u.rsplit('/').next().unwrap_or("")), "") });
        }
        if self.worktree {
            c.push(chip("folder-open", self.dir.clone(), ""));
        }
        if let Some(m) = &self.model {
            c.push(chip("sparkles", m.clone(), ""));
        }
        if !self.files.is_empty() {
            c.push(chip("pencil-square", format!("{} file{}", self.files.len(), if self.files.len() == 1 { "" } else { "s" }), ""));
        }
        if let (State::Done, None, Some(r), None, true) = (self.state, &self.question, &self.reply, &self.voice, self.todo.is_empty()) {
            c.push(status("check-circle", short(r, 40), "ok"));
        }
        c
    }
}

/// The rule label of PermissionRequest `permission_suggestions` ("Allow always"), or None unless every suggestion is a plain
/// `addRules` with behavior `allow` (checked on 2.1.327). The hook applies the suggestions only when this is Some.
pub fn always_rule(sugg: &Value) -> Option<String> {
    let rules = sugg.as_array()?.iter().map(|x| {
        if s(x, "type")? != "addRules" || s(x, "behavior")? != "allow" {
            return None;
        }
        x.get("rules")?.as_array()?.iter().map(|r| Some(match s(r, "ruleContent") {
            Some(c) => format!("{}({c})", s(r, "toolName")?),
            None => s(r, "toolName")?.to_string(),
        })).collect::<Option<Vec<_>>>()
    }).collect::<Option<Vec<_>>>()?;
    let all = rules.concat().join(", ");
    (!all.is_empty()).then_some(all)
}

/// Events whose hook blocks for the widget's answer: a permission dialog, or AskUserQuestion at PreToolUse.
/// (PermissionRequest for AskUserQuestion only means our answer was declined; the question stays pending.)
pub fn holds(ev: &Value) -> bool {
    let ask = s(ev, "tool_name") == Some("AskUserQuestion");
    match s(ev, "event").or_else(|| s(ev, "hook_event_name")) {
        Some("PermissionRequest") => !ask,
        Some("PreToolUse") => ask,
        _ => false,
    }
}

/// Card id prefix of a just-launched session that sent no hook yet (an untrusted dir waits on the trust prompt first).
pub const PLACEHOLDER: &str = "new:";
pub const PLACEHOLDER_SECS: u64 = 600;

/// Add the placeholder card for tmux session `name`; the first real event from `pane` replaces it.
/// `agent` tags the card (Some("codex")); Codex asks to trust a folder too, `launch::trust_keys` knows both dialogs.
pub fn add_placeholder(sessions: &mut Vec<Session>, name: &str, dir: &str, pane: &str, agent: Option<&str>, now: u64) {
    let id = format!("{PLACEHOLDER}{name}");
    sessions.retain(|x| x.id != id);
    // A fast startup hook can arrive while the launcher is still raising the terminal.
    if sessions.iter().any(|x| x.tmux_pane.as_deref() == Some(pane) && x.ended_at.is_none()) {
        return;
    }
    let mut x = Session::new(&id, now);
    if agent == Some("codex") {
        x.mascot_id = Some(format!("{id}:{pane}"));
    }
    (x.cwd, x.dir, x.tmux_pane, x.state) = (dir.into(), base(dir.trim_end_matches('/')).into(), Some(pane.into()), State::Waiting);
    x.agent = agent.filter(|a| *a == "codex").map(Into::into);
    set_folder_trust(&mut x, agent != Some("codex"));
    sessions.push(x);
}

fn set_folder_trust(x: &mut Session, visible: bool) {
    x.state = if visible { State::Waiting } else { State::Idle };
    x.alert = visible.then(|| Alert { kind: "perm".into(), detail: "Waiting in terminal — trust this folder?".into(), url: None });
    x.pending = visible.then(|| Pending { tool: "Trust folder".into(), detail: x.cwd.clone(), questions: None, kind: "perm".into(), plan: None, rule: None, desc: None, command: None, risks: vec![] });
    x.derive(x.updated_at);
}

/// Only the launcher card can be updated by a terminal snapshot, never a real hook request.
pub fn sync_codex_trust(x: &mut Session, visible: bool) -> bool {
    if !x.id.starts_with(PLACEHOLDER) || x.agent.as_deref() != Some("codex")
        || (x.pending.is_some() == visible && x.alert.is_some() == visible) {
        return false;
    }
    set_folder_trust(x, visible);
    true
}

/// Fold one hook event into the session list. Unknown sessions are created on first sight.
pub fn apply(sessions: &mut Vec<Session>, ev: &Value, now: u64) {
    let Some(id) = s(ev, "session_id") else { return };
    let Some(name) = s(ev, "event").or_else(|| s(ev, "hook_event_name")) else { return };
    // Background (`claude --bg`) sessions run with CLAUDE_CODE_SESSION_ATTENDED=0, which huddle-hook forwards as `attended`; they never show,
    // unless the daemon tagged them as a whisrs voice agent (`voice`, `bg_id`; see voice::Voices::tag).
    let voice = s(ev, "voice");
    if (s(ev, "attended") == Some("0") && voice.is_none()) || name == "SessionEnd" {
        sessions.retain(|x| x.id != id);
        return;
    }
    let launch = s(ev, "tmux_pane").and_then(|pane| {
        sessions.iter().position(|x| x.id.starts_with(PLACEHOLDER) && x.tmux_pane.as_deref() == Some(pane))
    }).map(|i| (i, sessions.remove(i)));
    let i = sessions.iter().position(|x| x.id == id).unwrap_or_else(|| {
        let mut real = Session::new(id, now);
        let mut index = sessions.len();
        if let Some((i, card)) = launch.filter(|_| s(ev, "agent") == Some("codex")) {
            real.mascot_id = card.mascot_id.or(Some(card.id));
            index = i;
        }
        sessions.insert(index, real);
        index
    });
    let x = &mut sessions[i];
    x.updated_at = now;
    if let Some(v) = voice {
        (x.voice, x.bg_id) = (Some(v.into()), s(ev, "bg_id").map(Into::into));
    }
    if let Some(c) = s(ev, "cwd") {
        if s(ev, "agent") == Some("codex") && x.start_cwd.is_none() {
            x.start_cwd = Some(c.into());
        }
        x.cwd = c.into();
        x.dir = base(c.trim_end_matches('/')).into();
    }
    x.transcript = s(ev, "transcript_path").map(Into::into).or(x.transcript.take());
    x.tmux_pane = s(ev, "tmux_pane").map(Into::into).or(x.tmux_pane.take());
    x.term_program = s(ev, "term_program").map(Into::into).or(x.term_program.take());
    x.ppid = ev.get("ppid").and_then(Value::as_u64).or(x.ppid);
    x.agent = s(ev, "agent").map(Into::into).or(x.agent.take());
    x.mode = s(ev, "permission_mode").map_or(std::mem::take(&mut x.mode), Into::into);
    let sub = ev.get("agent_id").is_some(); // subagent events must not flip the parent's state
    if !sub {
        x.effort = ev.pointer("/effort/level").and_then(Value::as_str).map(Into::into).or(x.effort.take());
        // Only when unknown: this is the model's full window, the status line's may be smaller.
        x.ctx_window = x.ctx_window.or(ev.pointer("/context_window/context_window_size").and_then(Value::as_u64).filter(|&n| n > 0));
    }
    // Subagents keyed by agent_id, so duplicate events cannot drift the count. Any event carrying an id means it runs.
    // An empty agent_type marks an internal agent (not a user-visible subagent): never tracked.
    if let Some(a) = s(ev, "agent_id").filter(|_| s(ev, "agent_type") != Some("")) {
        let kind = s(ev, "agent_type").unwrap_or("");
        let i = x.subs.iter().position(|g| g.id == a).unwrap_or_else(|| {
            let (_, desc, background, model, effort) = x.queue.iter().position(|q| q.0 == kind).map(|k| x.queue.remove(k)).unwrap_or_default();
            x.subs.push(Sub { id: a.into(), kind: kind.into(), desc, background, model, effort, started_at: now, ended_at: None, tool: String::new(), tools: 0, output: vec![], result: String::new() });
            x.subs.len() - 1
        });
        let g = &mut x.subs[i];
        if name == "SubagentStop" {
            g.ended_at = g.ended_at.or(Some(now));
            // Whole message: the detail shows its first line, all of it on click. 2.1.327 sent none here (the report came via SubagentHandback); 2.1.355 does.
            if let Some(m) = s(ev, "last_assistant_message") {
                g.result = cap(m.trim());
            }
            if x.running() == 0 && x.stopped {
                (x.state, x.stopped) = (State::Done, false);
            }
        } else if g.ended_at.is_none() {
            let input = ev.get("tool_input").unwrap_or(&Value::Null);
            if name == "PreToolUse" && s(ev, "tool_name") == Some("SubagentHandback") {
                g.result = input.get("message").and_then(Value::as_str).map_or(String::new(), |m| cap(m.trim())); // the subagent's report to its caller
            } else if name == "PreToolUse" {
                g.tool = tool_subtitle(s(ev, "tool_name").unwrap_or(""), input);
                g.tools += 1;
            } else if let Some(r) = ev.get("tool_response").filter(|_| name == "PostToolUse") {
                let mut buf = String::new();
                out_text(r, &mut buf);
                push_tail(&mut g.output, &buf);
            }
        }
    }
    // Parent's Agent call: remember its description for the SubagentStart that follows.
    if !sub && name == "PreToolUse" && matches!(s(ev, "tool_name"), Some("Agent" | "Task")) {
        let input = ev.get("tool_input").unwrap_or(&Value::Null);
        x.queue.push((s(input, "subagent_type").unwrap_or("general-purpose").into(), short(s(input, "description").unwrap_or(""), 80), input.get("run_in_background").and_then(Value::as_bool).unwrap_or(false), s(input, "model").map(model_name).unwrap_or_default(), s(input, "effort").unwrap_or("").into()));
        x.queue.drain(..x.queue.len().saturating_sub(16));
    }
    if !sub && matches!(name, "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "Stop" | "SessionStart") {
        x.alert = None;
    }
    // Any other event means the dialog was answered elsewhere. Notification (permission_prompt) fires while it is still open.
    if !sub && !holds(ev) && name != "PermissionRequest" && name != "Notification" {
        x.pending = None;
    }
    match name {
        "PreToolUse" if !sub && holds(ev) => {
            let q = ev.pointer("/tool_input/questions").filter(|q| q.is_array()).cloned();
            let head = q.as_ref().and_then(|q| s(&q[0], "header")).unwrap_or("question");
            x.pending = Some(Pending { tool: "AskUserQuestion".into(), detail: short(head, 200), questions: q, kind: "choice".into(), plan: None, rule: None, desc: None, command: None, risks: vec![] });
            x.state = State::Waiting;
        }
        "PermissionRequest" if s(ev, "tool_name") == Some("AskUserQuestion") => x.state = State::Waiting,
        "PermissionRequest" => {
            let input = ev.get("tool_input").unwrap_or(&Value::Null);
            let detail = ["command", "file_path", "pattern", "url"].iter().find_map(|k| s(input, k)).map_or_else(|| short(&input.to_string(), 200), |d| short(d, 200));
            let tool = s(ev, "tool_name").unwrap_or("tool");
            let plan = if tool == "ExitPlanMode" { s(input, "plan").map(String::from) } else { None };
            let command = (tool == "Bash").then(|| s(input, "command").map(String::from)).flatten();
            let risks = command.as_deref().map_or(vec![], |c| found(c, &RISKY));
            let kind = if tool == "ExitPlanMode" { "plan" } else if !risks.is_empty() { "risky" } else { "perm" };
            let detail = plan.as_deref().map_or(detail, |p| short(p.trim_start_matches(['#', ' ']), 200));
            let rule = (kind == "perm").then(|| ev.get("permission_suggestions").and_then(always_rule)).flatten();
            let desc = s(input, "description").filter(|d| !d.trim().is_empty()).map(|d| short(d, 200));
            x.pending = Some(Pending { tool: tool.into(), detail, questions: None, kind: kind.into(), plan, rule, desc, command, risks });
            x.running = None; // the wait for the answer is not run time
            x.state = State::Waiting;
        }
        "SessionStart" => {
            x.state = State::Idle;
            x.ended_at = None;
            x.running = None;
            x.stopped = false; // agents are kept: background subagents outlive a resume; only SessionEnd (session removed) drops them
            x.model = s(ev, "model").map(model_name).or(x.model.take());
        }
        "PostModelSwitch" => {
            x.model = s(ev, "to_model").map(model_name).or(x.model.take());
            x.ctx_window = None; // the old model's
        }
        "PreCompact" => x.compacting = true,
        "PostCompact" => x.compacting = false,
        "PermissionDenied" if !sub => x.denied += 1,
        "PostToolUseFailure" if !sub => {
            let tool = s(ev, "tool_name").unwrap_or("");
            x.state = State::Working;
            x.running = None;
            x.fails += 1;
            x.fail_run = if x.fail_tool == tool { x.fail_run + 1 } else { 1 };
            x.fail_tool = tool.into();
            let mut buf = String::new();
            out_text(ev.get("error").unwrap_or(&Value::Null), &mut buf);
            step_end(&mut x.steps, ev, tool, false, step_out("Bash", &buf), now);
            if tool == "Bash" && ev.get("is_interrupt") != Some(&Value::Bool(true)) && has_any(s(ev.get("tool_input").unwrap_or(&Value::Null), "command").unwrap_or(""), &TESTS) {
                x.tests = Some(false);
            }
        }
        "Elicitation" if !sub => {
            x.state = State::Waiting;
            x.alert = Some(Alert { kind: "form".into(), detail: short(s(ev, "message").unwrap_or("MCP form"), 120), url: s(ev, "url").map(Into::into) });
        }
        "UserPromptSubmit" => {
            (x.queue_sent, x.asked) = (None, false);
            let p = s(ev, "prompt").unwrap_or("").trim();
            if let Some(n) = p.strip_prefix("/rename ") {
                x.task = task_name(n).or(x.task.take());
                x.renamed = true;
            } else {
                if x.task.is_none() && !x.renamed {
                    x.task = task_name(p);
                }
                // Only a session's first real prompt: one started before this field keeps none rather than taking a later "yes".
                if x.goal.is_none() && !p.is_empty() && !p.starts_with('/') && x.exchanges.iter().all(|e| e.prompt.starts_with('/')) {
                    x.goal = Some(short(p, 80));
                }
                x.state = State::Working;
                x.exchanges.push(Exchange { prompt: cap(p), interrupted: false, reply: None, at: now });
                x.steps.clear();
                x.exchanges.drain(..x.exchanges.len().saturating_sub(EXCHANGES));
                x.stopped = false;
                x.question = None;
                x.todo.clear();
                x.prs_mut().for_each(|w| (w.alert, w.review) = (false, 0));
                x.reply = None;
                (x.denied, x.fails, x.fail_run, x.tests, x.pushed) = (0, 0, 0, None, false);
                x.files.clear();
            }
        }
        "PreToolUse" | "PostToolUse" if !sub => {
            x.state = State::Working;
            let tool = s(ev, "tool_name").unwrap_or("");
            let input = ev.get("tool_input").unwrap_or(&Value::Null);
            if name == "PostToolUse" && tool == "TodoWrite" {
                if let Some(t) = input.get("todos").and_then(|t| serde_json::from_value(t.clone()).ok()) {
                    x.todos = t;
                }
            } else if name == "PreToolUse" {
                x.last_tool = Some(tool_subtitle(tool, input));
                x.running = Some((tool.into(), now));
                if tool != "TodoWrite" {
                    x.steps.push(Step { id: s(ev, "tool_use_id").unwrap_or("").into(), tool: tool.into(), arg: step_arg(tool, input), desc: if tool == "Bash" { short(s(input, "description").unwrap_or(""), 120) } else { String::new() }, ok: None, end: None, out: vec![], at: now });
                    x.steps.drain(..x.steps.len().saturating_sub(STEPS));
                }
            } else if let Some(r) = ev.get("tool_response") {
                let mut buf = String::new();
                out_text(r, &mut buf);
                push_tail(&mut x.output, &buf);
                step_end(&mut x.steps, ev, tool, true, step_out(tool, &buf), now);
                if tool == "Bash" && s(input, "command").is_some_and(|c| c.contains("gh pr create")) {
                    // One command may open several: the last is the current one, `sync` keeps the others.
                    for u in pr_urls(&buf) {
                        x.pr = u.rsplit('/').next().and_then(|n| n.parse().ok()).map(|number| Ref { number, url: Some(u.clone()), title: None, state: Some("open".into()) }).or(x.pr.take());
                        x.pr_url = Some(u);
                        pr::sync(x);
                    }
                }
            }
            if name == "PostToolUse" {
                x.running = None;
                x.fail_run = 0;
                let cmd = s(input, "command").unwrap_or("");
                if tool == "Bash" {
                    let push = cmd.contains("git push") && !cmd.contains("--dry-run");
                    x.pushed |= push;
                    if push || cmd.contains("gh pr create") {
                        pr::pushed(x, now);
                    }
                    if has_any(cmd, &TESTS) {
                        x.tests = Some(true);
                    }
                }
                if let (true, Some(f)) = (matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit"), s(input, "file_path")) {
                    if !x.files.iter().any(|g| g == f) {
                        x.files.push(f.into());
                    }
                }
            }
        }
        "Notification" => {
            let msg = short(s(ev, "message").unwrap_or(""), 120);
            let al = |k: &str, d: &str| Some(Alert { kind: k.into(), detail: if msg.is_empty() { d.into() } else { msg.clone() }, url: None });
            match s(ev, "notification_type").unwrap_or("") {
                "idle_prompt" => (x.state, x.alert) = (State::Idle, al("waiting", "Waiting for you")),
                "permission_prompt" => (x.state, x.alert) = (State::Waiting, al("perm", "needs permission")),
                "elicitation_dialog" | "elicitation_url_dialog" => (x.state, x.alert) = (State::Waiting, al("form", "MCP form")),
                "agent_needs_input" => (x.state, x.alert) = (State::Waiting, al("input", "needs input")),
                "auth_storage_failure" => (x.state, x.alert) = (State::Error, Some(Alert { kind: "login".into(), detail: "Run `claude auth login`".into(), url: None })),
                "quota_auto_resume_stale" | "quota_auto_resume_disabled" => (x.state, x.alert) = (State::Error, al("limit", "usage limit")),
                "quota_auto_resume_fired" | "auth_success" | "elicitation_complete" | "elicitation_response" => x.alert = None,
                _ => {}
            }
        }
        // Codex and Claude Code (since 2.1.335) fire Interrupt (no reply, no Stop) when the user stops a turn.
        "Stop" | "Interrupt" => {
            x.state = State::Done;
            x.prs_mut().for_each(|w| w.next = Some(0));
            if let Some(e) = x.exchanges.last_mut() {
                e.interrupted = name == "Interrupt";
            }
            let msg = s(ev, "last_assistant_message");
            x.question = msg.and_then(question);
            x.asked = msg.is_some_and(asks_near_end);
            x.todo = msg.map(todo).unwrap_or_default();
            x.reply = msg.map(|m| short(m, 120)).filter(|m| !m.is_empty());
            if let (Some(m), Some(e)) = (msg, x.exchanges.last_mut().filter(|e| e.reply.is_none())) {
                e.reply = Some(cap(m));
            }
            x.running = None;
            x.stopped = x.running() > 0;
            if x.stopped {
                x.state = State::Working; // background subagents outlive the parent's Stop
                x.subs.iter_mut().filter(|g| g.ended_at.is_none()).for_each(|g| g.background = true);
            }
        }
        // Turn ended on an API error (rate limit, auth, billing...). Next prompt or tool event clears it.
        "StopFailure" if !sub => {
            let err = s(ev, "error").unwrap_or("unknown");
            let (kind, detail) = match err {
                "authentication_failed" | "oauth_org_not_allowed" | "cloud_credential_error" => ("login", "Run `claude auth login`"),
                "rate_limit" | "billing_error" | "account_on_hold" => ("limit", s(ev, "error_details").unwrap_or(err)),
                _ => ("error", err),
            };
            x.state = State::Error;
            x.running = None;
            x.alert = Some(Alert { kind: kind.into(), detail: short(detail, 120), url: None });
        }
        _ => {}
    }
    x.derive(now);
}

/// The widget (or a dead hook) resolved the pending request.
pub fn clear_pending(sessions: &mut [Session], id: &str) {
    if let Some(x) = sessions.iter_mut().find(|x| x.id == id && x.pending.is_some()) {
        x.pending = None;
        x.state = State::Working;
        if x.id.starts_with(PLACEHOLDER) {
            // Trust answered. Codex sends its first hook only at the first prompt, so until then the card waits on the user.
            (x.alert, x.state) = (None, State::Idle);
        }
        x.derive(x.updated_at);
    }
}

/// Drop sessions left ended by an older version, or silent for 12h.
pub fn prune(sessions: &mut Vec<Session>, now: u64) {
    sessions.retain(|x| match x.ended_at {
        Some(_) => false,
        None if x.id.starts_with(PLACEHOLDER) => now.saturating_sub(x.updated_at) <= PLACEHOLDER_SECS,
        None => now.saturating_sub(x.updated_at) <= PRUNE_STALE_SECS,
    });
}

/// Keep at most this many ended sessions for the Recent list.
pub const RECENT_KEEP: usize = 20;

/// Newest first, one entry per id, capped at `RECENT_KEEP`.
pub fn push_recent(list: &mut Vec<Session>, mut x: Session, now: u64) {
    x.ended_at = Some(now);
    list.retain(|r| r.id != x.id);
    list.insert(0, x);
    list.truncate(RECENT_KEEP);
}

/// Write a state-dir file atomically (tmp + rename), creating the directory. Errors are ignored: state is best effort.
pub fn write_atomic(p: &std::path::Path, bytes: &[u8]) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(tmp, p);
    }
}

/// Closed from the widget (SessionEnd may never arrive): drop it at once.
pub fn end_session(sessions: &mut Vec<Session>, id: &str) {
    sessions.retain(|x| x.id != id);
}
