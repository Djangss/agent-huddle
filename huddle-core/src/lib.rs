//! Pure session-state reducer: hook event JSON in, session list out. No I/O.
pub mod act;
pub mod config;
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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub dir: String,
    pub task: Option<String>,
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
    /// Never loaded from disk: the hook connection it belongs to dies with the daemon.
    #[serde(default, skip_deserializing)]
    pub pending: Option<Pending>,
    pub tmux_pane: Option<String>,
    pub term_program: Option<String>,
    pub ppid: Option<u64>,
    pub updated_at: u64,
    pub ended_at: Option<u64>,
}

pub const OUT_LINES: usize = 5;
pub const OUT_COLS: usize = 200;
// shortcut: crashed sessions never send SessionEnd, so drop after 12h of silence.
pub const PRUNE_STALE_SECS: u64 = 12 * 3600;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str()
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
        "Bash" => format!("Running {}", short(s(input, "command").unwrap_or("command"), 40)),
        "Read" => format!("Reading {}", file()),
        "Edit" | "MultiEdit" | "NotebookEdit" => format!("Editing {}", file()),
        "Write" => format!("Writing {}", file()),
        "Grep" | "Glob" => format!("Searching {}", short(s(input, "pattern").unwrap_or(""), 30)),
        "WebFetch" | "WebSearch" => "Browsing the web".into(),
        "Task" | "Agent" => "Running a subagent".into(),
        "TodoWrite" => "Planning".into(),
        n => format!("Using {n}"),
    }
}

/// The last sentence of a reply, if it ends with `?` (trailing markdown/quotes ignored).
fn question(msg: &str) -> Option<String> {
    let md = |c: char| c.is_whitespace() || "*_\"'()`".contains(c);
    let body = msg.trim_end_matches(md).strip_suffix('?')?;
    let start = body.rfind(['.', '!', '?', '\n']).map_or(0, |i| i + 1);
    Some(short(&format!("{}?", body[start..].trim_matches(md)), 200))
}

impl Session {
    pub fn title(&self) -> String {
        self.task.as_ref().map_or_else(|| self.dir.clone(), |t| format!("{} · {t}", self.dir))
    }

    fn new(id: &str, now: u64) -> Self {
        Session {
            id: id.into(), cwd: String::new(), dir: String::new(), task: None, renamed: false,
            todos: vec![], last_tool: None, subtitle: String::new(), output: vec![], progress_label: String::new(),
            done: 0, total: 0, state: State::Idle, question: None, pending: None, tmux_pane: None, term_program: None, ppid: None,
            updated_at: now, ended_at: None,
        }
    }

    fn derive(&mut self) {
        self.done = self.todos.iter().filter(|t| t.status == "completed").count();
        self.total = self.todos.len();
        let cur = self.todos.iter().find(|t| t.status == "in_progress");
        self.progress_label = cur
            .or_else(|| self.todos.iter().find(|t| t.status == "pending"))
            .or(self.todos.last())
            .map_or(String::new(), |t| t.content.clone());
        self.subtitle = match self.state {
            _ if self.pending.as_ref().is_some_and(|p| p.questions.is_some()) => "asks a question".into(),
            _ if self.pending.is_some() => "needs permission".into(),
            State::Waiting => "Needs attention".into(),
            State::Done if self.question.is_some() => self.question.clone().unwrap_or_default(),
            State::Done => "Done".into(),
            State::Idle => "Idle".into(),
            State::Ended => "Ended".into(),
            State::Error => "Error".into(),
            State::Working => cur
                .map(|t| t.active_form.clone())
                .filter(|a| !a.is_empty())
                .or(self.last_tool.clone())
                .unwrap_or_else(|| "Working".into()),
        };
    }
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

/// Fold one hook event into the session list. Unknown sessions are created on first sight.
pub fn apply(sessions: &mut Vec<Session>, ev: &Value, now: u64) {
    let Some(id) = s(ev, "session_id") else { return };
    let Some(name) = s(ev, "event").or_else(|| s(ev, "hook_event_name")) else { return };
    // Background (`claude --bg`) sessions run with CLAUDE_CODE_SESSION_ATTENDED=0, which huddle-hook forwards as `attended`; they never show.
    if s(ev, "attended") == Some("0") || name == "SessionEnd" {
        sessions.retain(|x| x.id != id);
        return;
    }
    let i = sessions.iter().position(|x| x.id == id).unwrap_or_else(|| {
        sessions.push(Session::new(id, now));
        sessions.len() - 1
    });
    let x = &mut sessions[i];
    x.updated_at = now;
    if let Some(c) = s(ev, "cwd") {
        x.cwd = c.into();
        x.dir = base(c.trim_end_matches('/')).into();
    }
    x.tmux_pane = s(ev, "tmux_pane").map(Into::into).or(x.tmux_pane.take());
    x.term_program = s(ev, "term_program").map(Into::into).or(x.term_program.take());
    x.ppid = ev.get("ppid").and_then(Value::as_u64).or(x.ppid);
    let sub = ev.get("agent_id").is_some(); // subagent events must not flip the parent's state
    // Any other event means the dialog was answered elsewhere. Notification (permission_prompt) fires while it is still open.
    if !sub && !holds(ev) && name != "PermissionRequest" && name != "Notification" {
        x.pending = None;
    }
    match name {
        "PreToolUse" if !sub && holds(ev) => {
            let q = ev.pointer("/tool_input/questions").filter(|q| q.is_array()).cloned();
            let head = q.as_ref().and_then(|q| s(&q[0], "header")).unwrap_or("question");
            x.pending = Some(Pending { tool: "AskUserQuestion".into(), detail: short(head, 200), questions: q });
            x.state = State::Waiting;
        }
        "PermissionRequest" if s(ev, "tool_name") == Some("AskUserQuestion") => x.state = State::Waiting,
        "PermissionRequest" => {
            let input = ev.get("tool_input").unwrap_or(&Value::Null);
            let detail = ["command", "file_path", "pattern", "url"].iter().find_map(|k| s(input, k)).map_or_else(|| short(&input.to_string(), 200), |d| short(d, 200));
            x.pending = Some(Pending { tool: s(ev, "tool_name").unwrap_or("tool").into(), detail, questions: None });
            x.state = State::Waiting;
        }
        "SessionStart" => {
            x.state = State::Idle;
            x.ended_at = None;
        }
        "UserPromptSubmit" => {
            let p = s(ev, "prompt").unwrap_or("").trim();
            if let Some(n) = p.strip_prefix("/rename ") {
                x.task = task_name(n).or(x.task.take());
                x.renamed = true;
            } else {
                if x.task.is_none() && !x.renamed {
                    x.task = task_name(p);
                }
                x.state = State::Working;
                x.question = None;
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
            } else if let Some(r) = ev.get("tool_response") {
                let mut buf = String::new();
                out_text(r, &mut buf);
                let mut new: Vec<String> = buf.lines().rev().map(str::trim_end).filter(|l| !l.is_empty()).take(OUT_LINES)
                    .map(|l| l.chars().take(OUT_COLS).collect()).collect();
                new.reverse();
                x.output.extend(new);
                x.output.drain(..x.output.len().saturating_sub(OUT_LINES));
            }
        }
        "Notification" => {
            x.state = if s(ev, "notification_type") == Some("idle_prompt") { State::Idle } else { State::Waiting };
        }
        "Stop" => {
            x.state = State::Done;
            x.question = s(ev, "last_assistant_message").and_then(question);
        }
        // Turn ended on an API error (rate limit, auth, billing...). Next prompt or tool event clears it.
        "StopFailure" if !sub => x.state = State::Error,
        _ => {}
    }
    x.derive();
}

/// The widget (or a dead hook) resolved the pending request.
pub fn clear_pending(sessions: &mut [Session], id: &str) {
    if let Some(x) = sessions.iter_mut().find(|x| x.id == id && x.pending.is_some()) {
        x.pending = None;
        x.state = State::Working;
        x.derive();
    }
}

/// Drop sessions left ended by an older version, or silent for 12h.
pub fn prune(sessions: &mut Vec<Session>, now: u64) {
    sessions.retain(|x| match x.ended_at {
        Some(_) => false,
        None => now.saturating_sub(x.updated_at) <= PRUNE_STALE_SECS,
    });
}

/// Closed from the widget (SessionEnd may never arrive): drop it at once.
pub fn end_session(sessions: &mut Vec<Session>, id: &str) {
    sessions.retain(|x| x.id != id);
}
