//! The story of a session's work: its last turns, with what the agent did in each. Kept apart from `Session`, which is
//! sent whole on every event; the page asks for the story of the agent it shows.
use crate::{cap, has_any, out_text, s, short, step_arg, Exchange, Step, TESTS};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const TURNS: usize = 20;
/// Steps kept per turn; the oldest go first and `cut` counts them.
pub const ACTS: usize = 300;
const ARG: usize = 200;
const KEEP_DAYS: u64 = 30;

/// One tool call, or a change on GitHub (`tool` "PR"), without its output.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Act {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub tool: String,
    #[serde(default)]
    pub arg: String,
    #[serde(default)]
    pub desc: String,
    /// None while it runs, and for good when it was interrupted or denied.
    pub ok: Option<bool>,
    /// A command that runs tests.
    #[serde(default)]
    pub test: bool,
    /// Tests behind a pipe, which hides their exit code, and whose output says nothing either.
    #[serde(default)]
    pub unsure: bool,
    /// Lines of an edit.
    #[serde(default)]
    pub add: u32,
    #[serde(default)]
    pub del: u32,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Turn {
    pub prompt: String,
    pub reply: Option<String>,
    pub at: u64,
    pub end: Option<u64>,
    #[serde(default)]
    pub acts: Vec<Act>,
    #[serde(default)]
    pub cut: usize,
}

impl Turn {
    fn push(&mut self, a: Act) {
        self.acts.push(a);
        let over = self.acts.len().saturating_sub(ACTS);
        self.acts.drain(..over);
        self.cut += over;
    }
}

fn clip(t: &str) -> String {
    if t.chars().count() <= ARG { t.into() } else { format!("{}…", t.chars().take(ARG).collect::<String>()) }
}

/// Added and removed lines of an Edit or Write, from its `structuredPatch`; a new file has no patch, only its content.
fn lines(tool: &str, r: &Value) -> (u32, u32) {
    let patch = r.get("structuredPatch").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let n = |c: char| patch.iter().filter_map(|h| h.get("lines")?.as_array()).flatten().filter_map(Value::as_str).filter(|l| l.starts_with(c)).count() as u32;
    match (tool, patch) {
        ("Write", []) if s(r, "type") == Some("create") => (s(r, "content").map_or(0, |c| c.lines().count() as u32), 0),
        _ => (n('+'), n('-')),
    }
}

/// What a test command that exited well really says: Some(false) when its output counts failures (`cmd | tail` always
/// exits well), None when a pipe hides the result.
fn tested(cmd: &str, out: &str) -> Option<bool> {
    let w: Vec<&str> = out.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let n = |t: &str| t.parse::<u32>().ok();
    // "2 failed" (cargo, pytest, vitest, jest), "fail 2" (node)
    if w.windows(2).any(|p| p[1] == "failed" && n(p[0]) > Some(0) || p[0] == "fail" && n(p[1]) > Some(0)) || out.contains("test result: FAILED") {
        return Some(false);
    }
    let said = w.windows(2).any(|p| (p[1] == "passed" && n(p[0]).is_some()) || (p[0] == "pass" && n(p[1]).is_some()));
    (said || !cmd.replace("||", "").contains('|')).then_some(true)
}

/// Only use visible messages from the interrupted turn. A cut tail without a matching
/// boundary cannot safely distinguish a previous answer from partial output.
pub fn codex_partial(tail: &str, turn: &str) -> Option<String> {
    let mut messages = Vec::new();
    let mut output = Vec::new();
    let mut active = false;
    for v in tail.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        let p = &v["payload"];
        match (v["type"].as_str().unwrap_or(""), p["type"].as_str()) {
            ("event_msg", Some("task_started")) | ("turn_context", _) => {
                if p["turn_id"] != turn {
                    messages.clear();
                    output.clear();
                }
                active = p["turn_id"] == turn;
            }
            ("response_item", Some("message")) if active && p["role"] == "assistant" => {
                for part in p["content"].as_array().into_iter().flatten().filter(|v| v["type"] == "output_text") {
                    if let Some(text) = part["text"].as_str() {
                        output.push(text.to_owned());
                    }
                }
            }
            ("event_msg", Some("agent_message")) if active => {
                if let Some(text) = p["message"].as_str() {
                    messages.push(text.to_owned());
                }
            }
            _ => {}
        }
    }
    // The rollout may contain both representations of the same text.
    let messages = if messages.is_empty() { output } else { messages };
    (!messages.is_empty()).then(|| messages.join("\n\n"))
}

/// Fold one hook event into the turns of its session. True when it is time to save them: a turn began or ended, or ten more
/// steps went by (a restart in the middle of a long turn loses fewer than ten).
pub fn fold(turns: &mut Vec<Turn>, ev: &Value, now: u64) -> bool {
    if ev.get("agent_id").is_some() {
        return false; // a subagent's steps are its own
    }
    let Some(name) = s(ev, "event").or_else(|| s(ev, "hook_event_name")) else { return false };
    let tool = s(ev, "tool_name").unwrap_or("");
    let input = ev.get("tool_input").unwrap_or(&Value::Null);
    match name {
        "UserPromptSubmit" => {
            let p = s(ev, "prompt").unwrap_or("").trim();
            if p.starts_with("/rename ") {
                return false;
            }
            if let Some(t) = turns.last_mut() {
                t.end = t.end.or(Some(now));
            }
            turns.push(Turn { prompt: cap(p), at: now, ..Turn::default() });
            turns.drain(..turns.len().saturating_sub(TURNS));
            return true;
        }
        "Stop" | "StopFailure" | "Interrupt" => {
            let Some(t) = turns.last_mut() else { return false };
            t.end = Some(now);
            t.reply = s(ev, "last_assistant_message").map(cap).or(t.reply.take());
            return true;
        }
        "PreToolUse" if tool != "TodoWrite" => {
            let Some(t) = turns.last_mut() else { return false };
            let desc = if tool == "Bash" { short(s(input, "description").unwrap_or(""), 120) } else { String::new() };
            t.end = None; // background work woke the agent up: the same turn goes on
            t.push(Act {
                id: s(ev, "tool_use_id").unwrap_or("").into(), tool: tool.into(), arg: clip(&step_arg(tool, input)), desc,
                test: tool == "Bash" && has_any(s(input, "command").unwrap_or(""), &TESTS), at: now, ..Act::default()
            });
            return (t.cut + t.acts.len()) % 10 == 0;
        }
        "PostToolUse" | "PostToolUseFailure" => {
            let id = s(ev, "tool_use_id").unwrap_or("");
            let Some(a) = turns.last_mut().and_then(|t| t.acts.iter_mut().find(|a| a.ok.is_none() && if id.is_empty() { a.tool == tool } else { a.id == id })) else { return false };
            if ev.get("is_interrupt") == Some(&Value::Bool(true)) {
                return false;
            }
            a.ok = Some(name == "PostToolUse");
            if name == "PostToolUse" {
                let r = ev.get("tool_response").unwrap_or(&Value::Null);
                if a.test {
                    let mut out = String::new();
                    out_text(r, &mut out);
                    // In the background: it has only started, and its end raises no event.
                    let sure = if r.get("backgroundTaskId").is_some() { None } else { tested(s(input, "command").unwrap_or(&a.arg), &out) };
                    (a.ok, a.unsure) = (sure.or(Some(true)), sure.is_none());
                }
                (a.add, a.del) = lines(tool, r);
                if tool == "AskUserQuestion" {
                    let all = r.get("answers").or_else(|| input.get("answers")).and_then(Value::as_object);
                    a.arg = clip(&all.map_or(String::new(), |m| m.values().filter_map(Value::as_str).collect::<Vec<_>>().join(" · ")));
                }
            }
        }
        _ => {}
    }
    false
}

/// What is known of a session that was running before its story was kept.
pub fn seed(exchanges: &[Exchange], steps: &[Step]) -> Vec<Turn> {
    let mut v: Vec<Turn> = exchanges.iter().map(|e| Turn { prompt: e.prompt.clone(), reply: e.reply.clone(), at: e.at, end: e.interrupted.then_some(e.at), acts: vec![], cut: 0 }).collect();
    for i in 1..v.len() {
        v[i - 1].end = Some(v[i].at); // at the latest
    }
    if let Some(t) = v.last_mut() {
        t.acts = steps.iter().map(|x| Act { id: x.id.clone(), tool: x.tool.clone(), arg: clip(&x.arg), desc: x.desc.clone(), ok: x.ok, test: x.tool == "Bash" && has_any(&x.arg, &TESTS), at: x.at, ..Act::default() }).collect();
        t.end = t.end.or_else(|| t.reply.as_ref().and(steps.iter().filter_map(|x| x.end).max())).or(t.reply.as_ref().map(|_| t.at));
    }
    v
}

/// The stories read so far, each saved in `dir` as `<session>.json`.
pub struct Stories {
    dir: PathBuf,
    all: HashMap<String, Vec<Turn>>,
}

impl Stories {
    /// Also deletes the files nobody wrote to for KEEP_DAYS.
    pub fn new(dir: PathBuf) -> Self {
        let old = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > KEEP_DAYS * 86400);
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()) {
            if f.extension().is_some_and(|e| e == "json") && old(&f) {
                let _ = std::fs::remove_file(f);
            }
        }
        Stories { dir, all: HashMap::new() }
    }

    /// None for an id that is no file name.
    fn file(&self, id: &str) -> Option<PathBuf> {
        (!id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| self.dir.join(format!("{id}.json")))
    }

    fn turns(&mut self, id: &str, seed: impl FnOnce() -> Vec<Turn>) -> &mut Vec<Turn> {
        if !self.all.contains_key(id) {
            let saved = self.file(id).and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok());
            self.all.insert(id.into(), saved.unwrap_or_else(seed));
        }
        self.all.get_mut(id).unwrap()
    }

    fn save(&self, id: &str) {
        if let (Some(p), Some(t)) = (self.file(id), self.all.get(id)) {
            let _ = std::fs::create_dir_all(&self.dir);
            crate::write_atomic(&p, &serde_json::to_vec(t).unwrap_or_default());
        }
    }

    pub fn fold(&mut self, id: &str, ev: &Value, now: u64, seed: impl FnOnce() -> Vec<Turn>) {
        if self.file(id).is_none() {
            return;
        }
        if fold(self.turns(id, seed), ev, now) {
            self.save(id);
        }
    }

    /// A change on GitHub, as a step of the last turn.
    pub fn note(&mut self, id: &str, text: &str, ok: bool, now: u64) {
        if let Some(t) = self.all.get_mut(id).and_then(|t| t.last_mut()) {
            t.push(Act { tool: "PR".into(), desc: text.into(), ok: Some(ok), at: now, ..Act::default() });
            self.save(id);
        }
    }

    /// The turns that began at `since` or later.
    pub fn get(&mut self, id: &str, since: u64, seed: impl FnOnce() -> Vec<Turn>) -> Vec<Turn> {
        self.turns(id, seed).iter().filter(|t| t.at >= since).cloned().collect()
    }

    /// The session ended: keep the file for a resume, free the memory.
    pub fn forget(&mut self, id: &str) {
        self.save(id);
        self.all.remove(id);
    }
}

/// What to note when a PR's view changed: (text, good).
pub fn pr_news(before: Option<&crate::pr::View>, after: &crate::pr::View) -> Option<(String, bool)> {
    let was = before.filter(|b| b.url == after.url);
    if after.state != "open" {
        return was.filter(|b| b.state != after.state).map(|_| (format!("PR {}", after.state), after.state == "merged"));
    }
    let known = was.is_some_and(|b| b.ci == after.ci && b.sha == after.sha);
    match after.ci.as_str() {
        "passed" if !known => Some(("CI passed".into(), true)),
        "failed" if !known => Some((if after.failed.is_empty() { "CI failed".into() } else { format!("CI failed: {}", after.failed.join(", ")) }, false)),
        _ => None,
    }
}

/// PR views by session and URL, to compare before and after an update. The flag: it is the session's current PR.
pub fn views(sessions: &[crate::Session]) -> BTreeMap<(String, String), (bool, crate::pr::View)> {
    let of = |x: &crate::Session| x.prs().enumerate().filter_map(|(i, w)| w.view.clone().map(|v| ((x.id.clone(), v.url.clone()), (i == 0, v)))).collect::<Vec<_>>();
    sessions.iter().flat_map(of).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn interrupt_ends_codex_turn_without_a_reply() {
        let mut turns = vec![];
        for (i, line) in include_str!("../../tests/fixtures/codex.ndjson").lines().enumerate() {
            fold(&mut turns, &serde_json::from_str(line).unwrap(), i as u64);
        }
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[1].end, Some(10));
        assert!(turns[1].reply.is_none());
    }

    use super::*;
    use serde_json::json;

    fn ev(name: &str, id: &str, tool: &str, more: Value) -> Value {
        let mut v = json!({"session_id": "s1", "event": name, "tool_use_id": id, "tool_name": tool});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    }

    #[test]
    fn a_turn_keeps_what_was_done() {
        let mut t = vec![];
        assert!(!fold(&mut t, &ev("PreToolUse", "0", "Read", json!({})), 1), "no prompt yet: nothing to hang it on");
        assert!(fold(&mut t, &json!({"event": "UserPromptSubmit", "prompt": "fix it"}), 10));
        for (i, e) in [
            ev("PreToolUse", "a", "Edit", json!({"tool_input": {"file_path": "/x/net.ts"}})),
            ev("PreToolUse", "b", "Bash", json!({"tool_input": {"command": "pnpm test", "description": "Run the tests"}})),
            ev("PreToolUse", "z", "Bash", json!({"agent_id": "g", "tool_input": {"command": "ls"}})),
            ev("PostToolUse", "a", "Edit", json!({"tool_response": {"structuredPatch": [{"lines": [" a", "+b", "+c", "-d"]}]}})),
            ev("PostToolUseFailure", "b", "Bash", json!({"error": "1 failed"})),
            ev("PreToolUse", "q", "AskUserQuestion", json!({})),
            ev("PostToolUse", "q", "AskUserQuestion", json!({"tool_response": {"answers": {"Which?": "Redis", "And?": "Yes"}}})),
            ev("PreToolUse", "c", "Write", json!({"tool_input": {"file_path": "/x/new.ts"}})),
            ev("PostToolUse", "c", "Write", json!({"tool_response": {"type": "create", "content": "1\n2\n3\n", "structuredPatch": []}})),
            ev("PreToolUse", "d", "Bash", json!({"tool_input": {"command": "sleep 9"}})),
        ].iter().enumerate() {
            assert!(!fold(&mut t, e, 11 + i as u64));
        }
        assert!(fold(&mut t, &json!({"event": "Stop", "last_assistant_message": "Done."}), 30));
        let a = &t[0].acts;
        assert_eq!(a.iter().map(|a| a.ok).collect::<Vec<_>>(), [Some(true), Some(false), Some(true), Some(true), None]);
        assert_eq!((a[0].arg.as_str(), a[0].add, a[0].del), ("net.ts", 2, 1));
        assert!(a[1].test && a[1].desc == "Run the tests" && !a[4].test);
        assert_eq!((a[2].arg.contains("Redis"), a[2].arg.contains("Yes"), a[3].add), (true, true, 3));
        assert_eq!((t[0].reply.as_deref(), t[0].end), (Some("Done."), Some(30)));
    }

    #[test]
    fn a_pipe_does_not_make_tests_pass() {
        assert_eq!(tested("cargo test", ""), Some(true));
        assert_eq!(tested("cargo test || true", "test result: FAILED. 1 passed; 2 failed;"), Some(false));
        assert_eq!(tested("cargo test | tail", "test result: ok. 103 passed; 0 failed"), Some(true));
        assert_eq!(tested("node --test | tail", "# pass 8\n# fail 1"), Some(false));
        assert_eq!(tested("pnpm test | grep x", "x"), None);
    }

    #[test]
    fn tests_in_the_background_are_not_a_pass() {
        let mut t = vec![Turn::default()];
        fold(&mut t, &ev("PreToolUse", "a", "Bash", json!({"tool_input": {"command": "make test", "run_in_background": true}})), 1);
        fold(&mut t, &ev("PostToolUse", "a", "Bash", json!({"tool_response": {"stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": "b1"}})), 2);
        assert!(t[0].acts[0].unsure);
    }

    #[test]
    fn turns_and_steps_are_capped() {
        let mut t = vec![];
        for i in 0..TURNS + 3 {
            fold(&mut t, &json!({"event": "UserPromptSubmit", "prompt": format!("p{i}")}), i as u64);
        }
        assert_eq!((t.len(), t[0].prompt.as_str()), (TURNS, "p3"));
        let mut saves = 0;
        for i in 0..ACTS + 5 {
            saves += usize::from(fold(&mut t, &ev("PreToolUse", &i.to_string(), "Read", json!({"tool_input": {"file_path": "a"}})), 99));
        }
        assert_eq!(saves, ACTS / 10);
        assert_eq!((t[TURNS - 1].acts.len(), t[TURNS - 1].cut), (ACTS, 5));
    }

    #[test]
    fn a_story_survives_a_restart_and_stays_in_its_folder() {
        let dir = std::env::temp_dir().join(format!("huddle-story-{}", std::process::id()));
        let mut st = Stories::new(dir.clone());
        let old = || vec![Turn { prompt: "before".into(), at: 1, ..Turn::default() }];
        st.fold("s1", &json!({"event": "UserPromptSubmit", "prompt": "now"}), 5, old);
        st.note("s1", "CI passed", true, 6);
        let mut st = Stories::new(dir.clone());
        let t = st.get("s1", 0, Vec::new);
        assert_eq!(t.iter().map(|t| t.prompt.as_str()).collect::<Vec<_>>(), ["before", "now"]);
        assert_eq!(t[1].acts[0].desc, "CI passed");
        assert_eq!(st.get("s1", 5, Vec::new).len(), 1);
        st.fold("../evil", &json!({"event": "UserPromptSubmit", "prompt": "x"}), 5, Vec::new);
        assert!(!dir.parent().unwrap().join("evil.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
