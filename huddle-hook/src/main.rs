//! Claude Code and Codex hook shim: `huddle-hook <Event> [codex]`. Fail-open: any problem means exit 0 with no output.
use huddle_core::config;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::{env, process, sync::mpsc, thread, time::{Duration, Instant}};

const TIMEOUT: Duration = Duration::from_millis(50);
/// How long a blocking hook waits for a restarted daemon before the terminal prompt shows.
const RESTART_GRACE: Duration = Duration::from_secs(30);
/// Daemon drops survived per request: a daemon that keeps dying on it must not hold the prompt forever.
const MAX_DROPS: u32 = 5;

enum Try {
    Reply(String),
    /// Sent with nothing to wait for, or the wait ran out.
    Done,
    /// No daemon to connect to.
    Unreachable,
    /// Connected, then the socket closed without a reply line.
    Dropped,
}

/// One connection: send the event and, for a blocking hook, read the reply line until `deadline`.
fn attempt(path: &str, line: &[u8], perm: bool, deadline: Instant) -> Try {
    let Ok(mut s) = UnixStream::connect(path) else { return Try::Unreachable };
    if s.set_write_timeout(Some(TIMEOUT)).is_err() || s.write_all(line).is_err() {
        return Try::Unreachable;
    }
    if !perm {
        return Try::Done;
    }
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() || s.set_read_timeout(Some(left)).is_err() {
        return Try::Done;
    }
    read_reply(BufReader::new(s))
}

fn read_reply(mut r: impl BufRead) -> Try {
    let mut line = String::new();
    match r.read_line(&mut line) {
        Ok(0) => Try::Dropped,
        Ok(_) => Try::Reply(line),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Try::Done,
        Err(_) => Try::Dropped,
    }
}

// shortcut: cap every string at 8KB (keep the tail) so a huge tool output can't blow the 50ms write; arrays/maps uncapped.
fn trim(v: &mut Value) {
    match v {
        Value::String(t) if t.len() > 8192 => {
            let mut i = t.len() - 8192;
            while !t.is_char_boundary(i) { i += 1; }
            *t = t[i..].into();
        }
        Value::Array(a) => a.iter_mut().for_each(trim),
        Value::Object(o) => o.values_mut().for_each(trim),
        _ => {}
    }
}

/// Returns the wire line, how long to block for the widget's reply (None: don't block), and the untrimmed tool_input and permission_suggestions.
/// None overall: send nothing (bad input, or a tool excluded by `permission_tools`).
fn build() -> Option<(Vec<u8>, Option<Duration>, Value, Value)> {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).ok()?;
    let mut v: Value = serde_json::from_str(&raw).ok()?;
    let o = v.as_object_mut()?;
    let input = o.get("tool_input").cloned().unwrap_or(Value::Null);
    let sugg = o.get("permission_suggestions").cloned().unwrap_or(Value::Null);
    let ev = env::args().nth(1);
    let ask = o.get("tool_name").and_then(Value::as_str) == Some("AskUserQuestion");
    // Claude Code also fires PermissionRequest for AskUserQuestion once we declined in PreToolUse: don't block twice.
    let blocks = matches!((ev.as_deref(), ask), (Some("PermissionRequest"), false) | (Some("PreToolUse"), true));
    // Config is read only when this hook may block; the installer gives this hook a MAX_WAIT_SECS + 5 timeout, so cap below it.
    let wait = blocks.then(|| {
        let (cfg, _) = config::load();
        let tool = o.get("tool_name").and_then(Value::as_str).unwrap_or("");
        let secs = if ask { cfg.question_timeout_secs } else { cfg.permission_timeout_secs };
        let secs = env::var("HUDDLE_PERMISSION_TIMEOUT").ok().and_then(|v| v.parse().ok()).unwrap_or(secs);
        let skip = !ask && !cfg.permission_tools.is_empty() && !cfg.permission_tools.iter().any(|t| t == tool);
        (Duration::from_secs_f64(f64::min(secs, config::MAX_WAIT_SECS)), skip)
    });
    if wait.is_some_and(|(_, skip)| skip) {
        return None; // tool not in permission_tools: let the terminal prompt handle it
    }
    o.get_mut("tool_response").map(trim);
    o.get_mut("tool_input").map(trim);
    // The user approves this command: say that its start is missing.
    if let (true, Some(full), Some(Value::String(c))) = (blocks, input["command"].as_str(), o.get_mut("tool_input").and_then(|i| i.get_mut("command"))) {
        if full.len() > c.len() {
            *c = format!("# … the first {} bytes are not shown: read them in the terminal\n{c}", full.len() - c.len());
        }
    }
    let var = |k| env::var(k).ok().map_or(Value::Null, Value::from);
    o.insert("event".into(), env::args().nth(1).map_or(Value::Null, Value::from));
    o.insert("request_id".into(), json!(format!("{}-{}", process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()))));
    // Codex's shared app-server daemon runs hooks for every session: its pane, terminal and pid are not this session's.
    let shared = codex() && std::fs::read(format!("/proc/{}/cmdline", std::os::unix::process::parent_id())).is_ok_and(|c| c.windows(17).any(|w| w == b"app-server-daemon"));
    let var = |k| if shared { Value::Null } else { var(k) };
    o.insert("tmux_pane".into(), var("TMUX_PANE"));
    o.insert("term_program".into(), var("TERM_PROGRAM"));
    // Codex inherits this variable when started from a Claude Code shell: only Claude's own value counts.
    o.insert("attended".into(), if codex() { Value::Null } else { var("CLAUDE_CODE_SESSION_ATTENDED") }); // "0" = `claude --bg`
    o.insert("agent".into(), if codex() { "codex".into() } else { Value::Null });
    o.insert("ppid".into(), if shared { Value::Null } else { json!(std::os::unix::process::parent_id()) });
    if !o.contains_key("cwd") {
        o.insert("cwd".into(), env::current_dir().ok().map_or(Value::Null, |p| p.to_string_lossy().into()));
    }
    let mut line = serde_json::to_vec(&v).ok()?;
    line.push(b'\n');
    Some((line, wait.map(|w| w.0), input, sugg))
}

/// The installer writes `huddle-hook <Event> codex` into Codex's hooks.json.
fn codex() -> bool {
    env::args().nth(2).as_deref() == Some("codex")
}

/// Decision JSON for a widget reply; anything unrecognised means "no decision" (terminal prompt).
/// `always`: allow and apply Claude Code's own `permission_suggestions` verbatim, only when they are plain allow rules (`always_rule`).
/// AskUserQuestion: reply is `{"answers":{question: label}}`; allow with updatedInput is the documented way to answer it.
fn decision(reply: &str, ev: &str, input: &Value, sugg: &Value) -> Option<Value> {
    if ev == "PreToolUse" {
        let answers = serde_json::from_str::<Value>(reply).ok()?.get("answers").filter(|a| a.is_object())?.clone();
        let mut u = input.clone();
        u.as_object_mut()?.insert("answers".into(), answers);
        return Some(json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow", "updatedInput": u}}));
    }
    let d = match reply.trim() {
        // ExitPlanMode (the only tool whose input has `plan`) ignores a bare allow: the input must be echoed back as updatedInput (hooks docs, PreToolUse "allow with updatedInput").
        "allow" if input.get("plan").is_some() => json!({"behavior": "allow", "updatedInput": input}),
        "allow" => json!({"behavior": "allow"}),
        "always" if input.get("plan").is_none() && huddle_core::always_rule(sugg).is_some() => json!({"behavior": "allow", "updatedPermissions": sugg}),
        "deny" => json!({"behavior": "deny", "message": "Denied via Agent Huddle"}),
        "keep" => json!({"behavior": "deny", "message": "Plan not approved: the user asked to keep planning (via Agent Huddle)"}),
        _ => return None,
    };
    Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}))
}

/// `statusline`: forward Claude Code's status-line JSON to the widget (capped like any event), then run the previous
/// status-line command (stored by the installer) with the same raw stdin and pass its stdout and exit code through untouched.
fn statusline() -> ! {
    let mut raw = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut raw);
    let (tx, rx) = mpsc::channel();
    if let (Ok(dir), Some(Value::Object(mut o))) = (env::var("XDG_RUNTIME_DIR"), serde_json::from_slice::<Value>(&raw).ok()) {
        o.insert("event".into(), "StatusLine".into());
        thread::spawn(move || {
            let mut line = serde_json::to_vec(&o).unwrap_or_default();
            line.push(b'\n');
            let _ = UnixStream::connect(format!("{dir}/huddle.sock")).ok().and_then(|mut s| {
                s.set_write_timeout(Some(TIMEOUT)).ok()?;
                s.write_all(&line).ok()
            });
            let _ = tx.send(());
        });
    } else {
        drop(tx);
    }
    // The installed command embeds the previous command (--prev); the state file is only the fallback for older installs.
    let args: Vec<String> = env::args().collect();
    let cmd = match args.iter().position(|a| a == "--prev") {
        Some(i) => args.get(i + 1).cloned(),
        None => {
            let state = env::var("XDG_STATE_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.local/state", env::var("HOME").unwrap_or_default()));
            std::fs::read_to_string(format!("{state}/agent-huddle/statusline.prev.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.get("command")?.as_str().map(String::from))
        }
    };
    let mut code = 0;
    if let Some(c) = cmd.filter(|c| !c.trim().is_empty()) {
        if let Ok(mut ch) = process::Command::new("sh").arg("-c").arg(c).stdin(process::Stdio::piped()).spawn() {
            if let Some(mut i) = ch.stdin.take() {
                let _ = i.write_all(&raw);
            }
            code = ch.wait().map_or(0, |s| s.code().unwrap_or(1));
        }
    }
    let _ = rx.recv_timeout(TIMEOUT * 2);
    process::exit(code)
}

/// Told to every new interactive session through SessionStart `additionalContext` (reaches the model, checked on 2.1.328).
const TODO_HINT: &str = "Agent Huddle: when you finish a reply and the user must verify or do something themselves (a manual check, a decision, a step only they can do), end that reply with a block listing each item as a line starting with \"- \", between <huddle-todo> and </huddle-todo> tags. Only things the user must do, never your own todo list. Omit the block when there is nothing. When the user must run a shell command, give each one alone in its own one-line ```bash block, with no prompt sign: Agent Huddle shows copy and run buttons on it.";

/// The user's standing instruction (set in the widget), told with every prompt they submit.
fn standing(text: &str) -> Value {
    let c = format!("Standing instruction from the user, set in Agent Huddle for all their sessions (follow it unless this prompt says otherwise):\n{text}");
    json!({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": c}})
}

fn main() {
    let ev = env::args().nth(1);
    if ev.as_deref() == Some("statusline") {
        statusline();
    }
    // Background sessions (attended 0, e.g. the summariser's `claude -p`) must not be told.
    let attended = codex() || env::var("CLAUDE_CODE_SESSION_ATTENDED").as_deref() != Ok("0");
    if ev.as_deref() == Some("SessionStart") && attended {
        println!("{}", json!({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": TODO_HINT}}));
    }
    // Before build(): it reads stdin, and an excluded or bad event returns early without sending.
    if ev.as_deref() == Some("UserPromptSubmit") && attended {
        if let Some(t) = config::instruction() {
            println!("{}", standing(&t));
        }
    }
    let Some((line, wait, input, sugg)) = build() else { return };
    let perm = wait.is_some();
    let wait = wait.unwrap_or_default();
    let ev = env::args().nth(1).unwrap_or_default();
    let Ok(dir) = env::var("XDG_RUNTIME_DIR") else { return };
    // Separate thread: connect() itself can block on a full backlog.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let deadline = Instant::now() + wait;
        let (mut down_since, mut drops) = (None::<Instant>, 0);
        let reply = loop {
            match attempt(&format!("{dir}/huddle.sock"), &line, perm, deadline) {
                Try::Reply(r) => break Some(r),
                Try::Done => break None,
                // No daemon from the start: fail open at once.
                Try::Unreachable if drops == 0 => break None,
                t => {
                    // The daemon died or restarted while holding us (a deliberate release sends a line): send the request again.
                    if matches!(t, Try::Dropped) {
                        drops += 1;
                        down_since = None;
                    }
                    let since = *down_since.get_or_insert_with(Instant::now);
                    if drops > MAX_DROPS || since.elapsed() > RESTART_GRACE || Instant::now() >= deadline {
                        break None;
                    }
                    thread::sleep(Duration::from_millis(250));
                }
            }
        };
        let _ = tx.send(reply);
    });
    let reply = rx.recv_timeout(if perm { wait + Duration::from_secs(1) } else { TIMEOUT * 2 }).ok().flatten();
    if let Some(d) = reply.as_deref().and_then(|r| decision(r, &ev, &input, &sugg)) {
        println!("{d}");
    }
    process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eof_without_a_line_means_the_daemon_dropped_us() {
        assert!(matches!(read_reply(&b""[..]), Try::Dropped));
        assert!(matches!(read_reply(&b"\n"[..]), Try::Reply(l) if l == "\n")); // deliberate release: no decision, no retry
        assert!(matches!(read_reply(&b"allow\n"[..]), Try::Reply(l) if l == "allow\n"));
    }

    #[test]
    fn standing_instruction_is_prompt_context() {
        let v = standing("Keep going on your own.");
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
        assert!(v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().ends_with("\nKeep going on your own."));
    }
}
