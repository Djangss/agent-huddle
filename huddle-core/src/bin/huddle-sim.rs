//! Fakes 4 Claude Code sessions by writing hook events to the huddle socket.
use serde_json::{json, Value};
use std::{env, io::Write, os::unix::net::UnixStream, thread::sleep, time::Duration};

// (dir name, task from first prompt or empty, todos as (content, activeForm))
type Todos = &'static [(&'static str, &'static str)];
const SESSIONS: [(&str, &str, Todos); 4] = [
    ("Polish", "Watch Videos", &[("Read style sheet", "Reading style sheet"), ("Write script", "Writing script"), ("Render animations", "Rendering animations"), ("Add captions", "Adding captions"), ("Export video", "Exporting video")]),
    ("Breakdown reel", "", &[("Cut scenes", "Cutting scenes"), ("Color grade", "Color grading"), ("Mix audio", "Mixing audio"), ("Title cards", "Making title cards"), ("Render", "Rendering"), ("Review", "Reviewing"), ("Upload", "Uploading")]),
    ("Idea Scout", "", &[("Search trends", "Searching trends"), ("Cluster topics", "Clustering topics"), ("Rank ideas", "Ranking ideas"), ("Write summary", "Writing summary")]),
    ("Cheat sheet", "Tokens", &[("Collect prices", "Collecting prices"), ("Build table", "Building table"), ("Proofread", "Proofreading")]),
];
const TOOLS: [(&str, &str, &str); 3] = [("Bash", "command", "python render.py"), ("Read", "file_path", "/x/style-sheet.md"), ("Edit", "file_path", "/x/main.ts")];

fn send(ev: &str, k: usize, extra: Value) {
    let mut m = json!({
        "session_id": format!("sim-{k}"), "event": ev, "hook_event_name": ev,
        "cwd": format!("/home/sim/{}", SESSIONS[k].0), "tmux_pane": format!("%{k}"), "ppid": 1,
    });
    m.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let sock = format!("{}/huddle.sock", env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR"));
    match UnixStream::connect(&sock).and_then(|mut s| writeln!(s, "{m}")) {
        Ok(()) => {}
        Err(e) => eprintln!("{sock}: {e} (is huddled running?)"),
    }
}

fn todos(k: usize, done: usize) -> Value {
    let t: Vec<Value> = SESSIONS[k].2.iter().enumerate().map(|(i, (c, active))| {
        let status = if i < done { "completed" } else if i == done { "in_progress" } else { "pending" };
        json!({"content": c, "status": status, "activeForm": active})
    }).collect();
    json!(t)
}

fn main() {
    let mut done = [0usize; 4];
    for k in 0..4 {
        send("SessionStart", k, json!({}));
        send("UserPromptSubmit", k, json!({"prompt": if SESSIONS[k].1.is_empty() { "…" } else { SESSIONS[k].1 }}));
        send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, 0)}}));
    }
    eprintln!("huddle-sim running, ctrl-c to stop");
    for tick in 0usize.. {
        let k = tick % 4;
        let n = SESSIONS[k].2.len();
        let (tool, key, val) = TOOLS[tick % 3];
        send("PreToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}}));
        let resp = match tool {
            "Bash" => json!({"stdout": format!("frame {}/240 rendered\nframe {}/240 rendered\nencoding audio track\n", tick * 7 % 240, tick * 7 % 240 + 1), "stderr": "", "interrupted": false}),
            "Read" => json!({"type": "text", "file": {"filePath": val, "content": format!("# Style sheet\nfont: Inter\naccent: #d4f53c\nrun {tick}")}}),
            _ => json!({"filePath": val, "type": "update"}), // Edit: no text, tail unchanged
        };
        send("PostToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}, "tool_response": resp}));
        if tick % 9 == 5 {
            send("Notification", k, json!({"notification_type": "permission_prompt"}));
        }
        sleep(Duration::from_millis(900));
        if done[k] < n {
            done[k] += 1;
            send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, done[k])}}));
            if done[k] == n { send("Stop", k, json!({})); }
        } else if tick % 16 == k {
            done[k] = 0; // start a fresh run
            send("UserPromptSubmit", k, json!({"prompt": "…"}));
            send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, 0)}}));
        }
        sleep(Duration::from_millis(900));
    }
}
