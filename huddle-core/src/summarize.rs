//! Summarize: transcript head (the goal) + tail -> `claude -p --model haiku` -> bullets. Cache keyed by transcript (len, mtime), persisted.
use crate::{act, Session};
use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, thread};

/// Bytes read from the end of a transcript (more when no reply is in them), and cap on the excerpt handed to the model.
pub const TAIL_BYTES: u64 = 40 * 1024;
/// Bytes read from the start of a transcript (the first prompts), and cap on their excerpt.
pub const HEAD_BYTES: u64 = 32 * 1024;
const HEAD_CHARS: usize = 4000;
const TOOL_LINES: usize = 3;
const LINE_CHARS: usize = 300;
const TEXT_CHARS: usize = 1500;
pub const TIMEOUT: Duration = Duration::from_secs(30);

const PROMPT: &str = "You summarise a Claude Code session for its owner. Below: the widget state, then the start of the transcript (when the session is long) and its tail. \
Reply with 3 to 5 markdown bullets (\"- \"), nothing else: the goal, what was done, the current state, and what it needs from the user (if anything). \
Write in the language the user writes in the transcript (French or English). Be concrete and short.";

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// Plain text of a message content: a string, or its `text` / `tool_use` / `tool_result` blocks (results cut to a few lines).
fn render(content: &Value) -> Vec<String> {
    let Some(blocks) = content.as_array() else { return content.as_str().map(|t| vec![clip(t, TEXT_CHARS)]).unwrap_or_default() };
    blocks.iter().filter_map(|b| match b["type"].as_str()? {
        "text" => Some(clip(b["text"].as_str()?, TEXT_CHARS)),
        "tool_use" => Some(format!("[tool {}]", b["name"].as_str()?)),
        "tool_result" => {
            let r = match &b["content"] {
                Value::String(t) => t.clone(),
                Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
                _ => String::new(),
            };
            let lines: Vec<_> = r.lines().filter(|l| !l.trim().is_empty()).collect();
            let more = if lines.len() > TOOL_LINES { " …" } else { "" };
            Some(format!("[result] {}{more}", lines.iter().take(TOOL_LINES).map(|l| clip(l, LINE_CHARS)).collect::<Vec<_>>().join(" | ")))
        }
        _ => None,
    }).collect()
}

/// "User: ..." / "Assistant: ..." per message of a transcript chunk, oldest first.
/// Lines that are not JSON (a cut first or last line, junk) are skipped.
fn messages(chunk: &str) -> impl DoubleEndedIterator<Item = String> + '_ {
    chunk.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| {
        let who = match v["type"].as_str() { Some("user") => "User", Some("assistant") => "Assistant", _ => return None };
        let text = render(&v["message"]["content"]).join("\n");
        (!text.is_empty()).then(|| format!("{who}: {text}"))
    })
}

/// Messages of a transcript tail, oldest first, at most `cap` bytes (oldest dropped first).
pub fn excerpt(tail: &str, cap: usize) -> String {
    let mut out: Vec<String> = vec![];
    let mut size = 0;
    for e in messages(tail).rev() {
        if size + e.len() > cap { break }
        size += e.len() + 1;
        out.push(e);
    }
    out.reverse();
    out.join("\n")
}

/// Messages of a transcript head, at most `cap` bytes (latest dropped first): the goal stays.
pub fn head_excerpt(head: &str, cap: usize) -> String {
    let mut size = 0;
    messages(head).take_while(|e| { size += e.len() + 1; size <= cap }).collect::<Vec<_>>().join("\n")
}

/// Widget-side facts the transcript lacks: tags (chips), todos, subagents.
pub fn state_text(s: &Session) -> String {
    let mut t = format!("Session {} ({}), state {:?}\n", s.dir, s.task.as_deref().unwrap_or("no title"), s.state);
    if !s.chips.is_empty() { t += &format!("Tags: {}\n", s.chips.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(", ")) }
    for d in &s.todos { t += &format!("Todo [{}] {}\n", d.status, d.content) }
    for g in &s.subs { t += &format!("Subagent {}: {} ({})\n", g.kind, g.desc, if g.ended_at.is_some() { "finished" } else { "running" }) }
    t
}

/// A local recap of the latest Codex exchange, including the handoff if present.
pub fn codex_recap(s: &Session) -> Result<String, String> {
    let last = s.exchanges.last().ok_or("no Codex messages yet")?;
    let mut lines = vec![format!("- {}", crate::short(&last.prompt, 240))];
    if let Some(reply) = &last.reply {
        let body = reply.split("<huddle-todo>").next().unwrap_or("").trim();
        if !body.is_empty() {
            lines.push(format!("- {}", clip(&body.split_whitespace().collect::<Vec<_>>().join(" "), 480)));
        }
    }
    if last.interrupted {
        lines.push("- Interrupted".into());
    } else if last.reply.is_none() {
        lines.push(format!("- {:?}", s.state));
    }
    if !s.todo.is_empty() {
        lines.push(format!("- For you: {}", clip(&s.todo.join(" · "), 240)));
    }
    Ok(lines.join("\n"))
}

/// Full stdin for the model, or None when the session has no readable transcript yet.
/// A transcript longer than head + tail also sends its head, or the original goal is lost.
pub fn input(s: &Session, path: &str) -> Option<String> {
    // Attachments (skill and tool listings) can fill the tail: read further back until a reply shows, up to 2.5 MB.
    let mut ex = String::new();
    for n in [TAIL_BYTES, 8 * TAIL_BYTES, 64 * TAIL_BYTES] {
        ex = excerpt(&act::read_tail(path, n)?, TAIL_BYTES as usize);
        if ex.lines().any(|l| l.starts_with("Assistant: ")) { break }
    }
    let head = if key(path)?.0 > TAIL_BYTES + HEAD_BYTES { act::read_head(Path::new(path), HEAD_BYTES).map(|h| head_excerpt(&h, HEAD_CHARS)).unwrap_or_default() } else { String::new() };
    let head = if head.is_empty() { head } else { format!("== Transcript start ==\n{head}\n[...]\n") };
    (!ex.is_empty()).then(|| format!("{PROMPT}\n\n== Widget state ==\n{}\n{head}== Transcript tail ==\n{ex}\n", state_text(s)))
}

/// Cache key: transcript (len, mtime secs).
pub fn key(path: &str) -> Option<(u64, u64)> {
    let m = fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
}

/// Entries kept on disk; one summary is ~1 KB. shortcut: evicts arbitrary entries past the cap, upgrade to LRU if it ever bites.
const CACHE_MAX: usize = 200;

/// Session id -> (transcript key, summary). With a path, every `put` is written there (atomically);
/// a missing or corrupt file loads as empty.
#[derive(Default)]
pub struct Cache(HashMap<String, ((u64, u64), String)>, Option<PathBuf>);

impl Cache {
    pub fn load(path: PathBuf) -> Self {
        Cache(fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(), Some(path))
    }
    pub fn get(&self, id: &str, k: (u64, u64)) -> Option<String> {
        self.0.get(id).filter(|(c, _)| *c == k).map(|(_, t)| t.clone())
    }
    pub fn put(&mut self, id: &str, k: (u64, u64), t: String) {
        self.0.insert(id.into(), (k, t));
        while self.0.len() > CACHE_MAX {
            let Some(old) = self.0.keys().find(|k| *k != id).cloned() else { break };
            self.0.remove(&old);
        }
        if let Some(p) = &self.1 {
            crate::write_atomic(p, &serde_json::to_vec(&self.0).unwrap_or_default());
        }
    }
}

/// First bullet of a summary, without its marker.
pub fn first_bullet(t: &str) -> String {
    t.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' '])).find(|l| !l.is_empty()).unwrap_or("").into()
}

/// The "current state" bullet (third of goal / done / state / needs), else the last one.
pub fn state_bullet(t: &str) -> String {
    let b: Vec<_> = t.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' '])).filter(|l| !l.is_empty()).collect();
    b.get(2).or(b.last()).map_or("", |s| s).into()
}

/// Run `prog args`, feed `input` on stdin, return stdout. Killed and reaped after `timeout`.
/// cwd is the system temp dir so no project is touched.
pub fn run(prog: &str, args: &[&str], input: &str, timeout: Duration) -> Result<String, String> {
    let mut c = Command::new(prog).args(args).current_dir(std::env::temp_dir())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{prog}: {e}"))?;
    let (mut i, mut o, mut e) = (c.stdin.take().unwrap(), c.stdout.take().unwrap(), c.stderr.take().unwrap());
    let data = input.to_string();
    thread::spawn(move || drop(i.write_all(data.as_bytes()))); // a child that ignores stdin must not block us
    let out = thread::spawn(move || { let mut s = String::new(); drop(o.read_to_string(&mut s)); s });
    let err = thread::spawn(move || { let mut s = String::new(); drop(e.read_to_string(&mut s)); s });
    let end = Instant::now() + timeout;
    let st = loop {
        if let Some(st) = c.try_wait().map_err(|e| e.to_string())? { break st }
        if Instant::now() >= end {
            let _ = c.kill();
            let _ = c.wait();
            return Err(format!("timed out after {}s", timeout.as_secs()));
        }
        thread::sleep(Duration::from_millis(50));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if st.success() { Ok(out) } else { Err(clip(err.trim().lines().last().unwrap_or("claude failed"), 200)) }
}

/// Only the bullet lines: SessionStart/Stop hooks inject a fun fact the model sometimes appends.
fn bullets(t: &str) -> String {
    t.lines().filter(|l| l.trim_start().starts_with(['-', '*'])).collect::<Vec<_>>().join("\n")
}

/// Summarise `input` with haiku. JSON output: hooks (fun facts...) print to stdout in text mode; `result` is only the answer.
pub fn summarize(input: &str) -> Result<String, String> {
    let o = run("claude", &["-p", "--model", "haiku", "--output-format", "json", "--no-session-persistence"], input, TIMEOUT)?;
    let v: Value = serde_json::from_str(o.trim()).map_err(|_| "unreadable claude output".to_string())?;
    match v["result"].as_str().map(str::trim) {
        Some(t) if v["is_error"] != true && !bullets(t).is_empty() => Ok(bullets(t)),
        _ => Err(clip(v["result"].as_str().unwrap_or("empty summary"), 200)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(t: &str, c: Value) -> String { json!({"type": t, "message": {"content": c}}).to_string() }

    #[test]
    fn skips_cut_and_malformed_lines_and_non_messages() {
        let tail = format!("tail of a cut line\"}}\n{}\nnot json\n{}\n{}\n", line("user", json!("hello")), r#"{"type":"mode","mode":"x"}"#, line("assistant", json!([{"type":"text","text":"hi"},{"type":"tool_use","name":"Bash"}])));
        assert_eq!(excerpt(&tail, 1000), "User: hello\nAssistant: hi\n[tool Bash]");
    }

    #[test]
    fn truncates_tool_results() {
        let r = (1..=10).map(|n| format!("row{n}")).collect::<Vec<_>>().join("\n");
        let tail = line("user", json!([{"type":"tool_result","content": r}, {"type":"tool_result","content":[{"type":"text","text":"x".repeat(900)}]}]));
        let e = excerpt(&tail, 5000);
        assert!(e.contains("[result] row1 | row2 | row3 …") && !e.contains("row4"));
        assert!(e.len() < 400, "long result clipped, got {}", e.len());
    }

    #[test]
    fn size_cap_drops_oldest_first() {
        let tail: String = (0..50).map(|n| line("user", json!(format!("msg{n:02}"))) + "\n").collect();
        let e = excerpt(&tail, 100);
        assert!(e.len() <= 100 && e.ends_with("msg49") && !e.contains("msg00"), "{e}");
        assert_eq!(excerpt(&tail, 0), "");
    }

    #[test]
    fn cache_hits_only_on_same_key() {
        let mut c = Cache::default();
        c.put("a", (10, 5), "- x".into());
        assert_eq!(c.get("a", (10, 5)).as_deref(), Some("- x"));
        assert_eq!(c.get("a", (11, 5)), None);
        assert_eq!(c.get("b", (10, 5)), None);
    }

    #[test]
    fn head_excerpt_keeps_first_messages_within_cap() {
        let head: String = (0..50).map(|n| line("user", json!(format!("msg{n:02}"))) + "\n").collect::<String>() + "cut line";
        let e = head_excerpt(&head, 100);
        assert!(e.len() <= 100 && e.starts_with("User: msg00") && !e.contains("msg49"), "{e}");
        assert_eq!(head_excerpt(&head, 0), "");
    }

    #[test]
    fn input_finds_the_last_reply_behind_attachments() {
        let p = std::env::temp_dir().join(format!("huddle-attach-{}.jsonl", std::process::id()));
        let pad = json!({"type": "attachment", "content": "x".repeat(1000)}).to_string() + "\n";
        fs::write(&p, format!("{}\n{}\n{}{}\n", line("user", json!("goal")), line("assistant", json!("the last reply")), pad.repeat(300), line("user", json!("lone result")))).unwrap();
        let i = input(&Session::new("a", 0), p.to_str().unwrap()).unwrap();
        fs::remove_file(&p).unwrap();
        assert!(i.contains("Assistant: the last reply") && i.contains("User: lone result"));
    }

    #[test]
    fn input_has_goal_beyond_the_tail_and_no_dup_on_short_transcripts() {
        let d = std::env::temp_dir().join(format!("huddle-in-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("t.jsonl");
        let filler = line("assistant", json!([{"type":"text","text":"x".repeat(1400)}])) + "\n";
        let long = line("user", json!("THE GOAL")) + "\n" + &filler.repeat(60) + &line("user", json!("last")) + "\n";
        fs::write(&p, &long).unwrap();
        let s = Session::new("t", 0);
        let i = input(&s, p.to_str().unwrap()).unwrap();
        assert!(i.contains("== Transcript start ==\nUser: THE GOAL") && i.contains("User: last"));
        fs::write(&p, line("user", json!("THE GOAL")) + "\n").unwrap();
        let i = input(&s, p.to_str().unwrap()).unwrap();
        assert!(!i.contains("Transcript start") && i.contains("THE GOAL"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn cache_survives_reload_and_ignores_corrupt_file() {
        let d = std::env::temp_dir().join(format!("huddle-cache-{}", std::process::id()));
        let p = d.join("sub/summaries.json");
        let mut c = Cache::load(p.clone());
        c.put("a", (10, 5), "- x".into());
        assert_eq!(Cache::load(p.clone()).get("a", (10, 5)).as_deref(), Some("- x"));
        assert_eq!(Cache::load(p.clone()).get("a", (11, 5)), None);
        fs::write(&p, "{not json").unwrap();
        assert_eq!(Cache::load(p).get("a", (10, 5)), None);
        assert_eq!(Cache::load(d.join("missing")).get("a", (10, 5)), None);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn cache_is_capped() {
        let mut c = Cache::default();
        for n in 0..CACHE_MAX + 5 { c.put(&n.to_string(), (1, 1), "- x".into()) }
        assert_eq!(c.0.len(), CACHE_MAX);
        assert!(c.get(&(CACHE_MAX + 4).to_string(), (1, 1)).is_some());
    }

    #[test]
    fn key_follows_file_length() {
        let p = std::env::temp_dir().join(format!("huddle-key-{}", std::process::id()));
        fs::write(&p, "ab").unwrap();
        let k = key(p.to_str().unwrap()).unwrap();
        fs::write(&p, "abc").unwrap();
        assert_ne!(key(p.to_str().unwrap()).unwrap().0, k.0);
        fs::remove_file(p).unwrap();
        assert!(key("/nonexistent/x").is_none());
    }

    #[test]
    fn bullets_drop_injected_fun_fact() {
        assert_eq!(bullets("- a\n- b\nDid you know that x?"), "- a\n- b");
    }

    #[test]
    fn first_bullet_strips_marker() {
        assert_eq!(first_bullet("\n- Goal: ship it\n- more"), "Goal: ship it");
    }

    #[test]
    fn state_bullet_is_the_third() {
        assert_eq!(state_bullet("- goal\n- did\n- tests pass\n- needs you"), "tests pass");
        assert_eq!(state_bullet("- a\n- b"), "b");
        assert_eq!(state_bullet(""), "");
    }

    #[test]
    fn run_returns_stdout_or_stderr_tail() {
        assert_eq!(run("sh", &["-c", "cat"], "in\n", Duration::from_secs(5)).unwrap(), "in\n");
        assert_eq!(run("sh", &["-c", "echo boom >&2; exit 3"], "", Duration::from_secs(5)).unwrap_err(), "boom");
    }

    #[test]
    fn run_kills_on_timeout() {
        let t = Instant::now();
        assert!(run("sleep", &["30"], "", Duration::from_millis(200)).unwrap_err().contains("timed out"));
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    /// Real haiku call on a real transcript: `HUDDLE_REAL_TRANSCRIPT=<file> cargo test -p huddle-core real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_summary() {
        let p = std::env::var("HUDDLE_REAL_TRANSCRIPT").unwrap();
        let s = Session::new("t", 0);
        let t = summarize(&input(&s, &p).unwrap()).unwrap();
        println!("{t}");
        assert!((3..=5).contains(&t.lines().filter(|l| l.trim_start().starts_with(['-', '*'])).count()), "{t}");
    }
}
