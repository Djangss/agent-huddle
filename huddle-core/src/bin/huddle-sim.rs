//! Fakes 4 Claude Code sessions by writing hook events to the huddle socket.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::{env, io::{BufRead, BufReader, Write}, os::unix::net::UnixStream, thread, thread::sleep, time::Duration};

// Any other event from a session would supersede its open dialog, so the main loop pauses it (sim-0: permission, sim-1: question).
static ASKING: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

// (dir name, task from first prompt or empty, todos as (content, activeForm))
type Todos = &'static [(&'static str, &'static str)];
const SESSIONS: [(&str, &str, Todos); 4] = [
    ("Polish", "Watch Videos", &[("Read style sheet", "Reading style sheet"), ("Write script", "Writing script"), ("Render animations", "Rendering animations"), ("Add captions", "Adding captions"), ("Export video", "Exporting video")]),
    ("Breakdown reel", "", &[("Cut scenes", "Cutting scenes"), ("Color grade", "Color grading"), ("Mix audio", "Mixing audio"), ("Title cards", "Making title cards"), ("Render", "Rendering"), ("Review", "Reviewing"), ("Upload", "Uploading")]),
    ("Idea Scout", "", &[("Search trends", "Searching trends"), ("Cluster topics", "Clustering topics"), ("Rank ideas", "Ranking ideas"), ("Write summary", "Writing summary")]),
    ("Cheat sheet", "Tokens", &[("Collect prices", "Collecting prices"), ("Build table", "Building table"), ("Proofread", "Proofreading")]),
];
const TOOLS: [(&str, &str, &str); 3] = [("Bash", "command", "python render.py"), ("Read", "file_path", "/x/style-sheet.md"), ("Edit", "file_path", "/x/main.ts")];

fn msg(ev: &str, k: usize, extra: Value) -> Value {
    let mut m = json!({
        "session_id": format!("sim-{k}"), "event": ev, "hook_event_name": ev,
        "cwd": format!("/home/sim/{}", SESSIONS[k].0), "tmux_pane": format!("%{k}"), "ppid": 1,
    });
    m.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    m
}

fn sock() -> String {
    env::var("HUDDLE_SIM_SOCKET").unwrap_or_else(|_| format!("{}/huddle.sock", env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR")))
}

fn send(ev: &str, k: usize, extra: Value) {
    let m = msg(ev, k, extra);
    match UnixStream::connect(sock()).and_then(|mut s| writeln!(s, "{m}")) {
        Ok(()) => {}
        Err(e) => eprintln!("{}: {e} (is huddled running?)", sock()),
    }
}

/// Behaves like a blocking `huddle-hook`: sends the event, then blocks for the widget's reply line.
fn ask(k: usize, ev: Value) {
    ASKING[k].store(true, Relaxed);
    let reply = UnixStream::connect(sock()).and_then(|mut s| {
        writeln!(s, "{ev}")?;
        let mut r = String::new();
        BufReader::new(s).read_line(&mut r)?;
        Ok(r)
    });
    ASKING[k].store(false, Relaxed);
    eprintln!("sim-{k} reply: {}", reply.map_or_else(|e| e.to_string(), |r| r.trim().to_string()));
}

fn todos(k: usize, done: usize) -> Value {
    let t: Vec<Value> = SESSIONS[k].2.iter().enumerate().map(|(i, (c, active))| {
        let status = if i < done { "completed" } else if i == done { "in_progress" } else { "pending" };
        json!({"content": c, "status": status, "activeForm": active})
    }).collect();
    json!(t)
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.iter().any(|x| x == "--help" || x == "-h") {
        println!("usage: HUDDLE_SIM_SOCKET=/tmp/x/huddle.sock huddle-sim   (or --real for the live daemon's socket)\nFakes 4 sessions, a permission request every 10 s and a question every 13 s.");
        return;
    }
    if env::var_os("HUDDLE_SIM_SOCKET").is_none() && !a.iter().any(|x| x == "--real") {
        eprintln!("huddle-sim: refusing to run: set HUDDLE_SIM_SOCKET to a dev huddled's socket, or pass --real to hit the live daemon");
        std::process::exit(2);
    }
    let mut done = [0usize; 4];
    for k in 0..4 {
        send("SessionStart", k, json!({}));
        send("UserPromptSubmit", k, json!({"prompt": if SESSIONS[k].1.is_empty() { "…" } else { SESSIONS[k].1 }}));
        send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, 0)}}));
    }
    eprintln!("huddle-sim running, ctrl-c to stop");
    thread::spawn(|| loop {
        sleep(Duration::from_secs(10));
        ask(0, msg("PermissionRequest", 0, json!({"tool_name": "Bash", "tool_input": {"command": "npx hyperframes render . -o out.mp4"}, "request_id": "sim"})));
    });
    thread::spawn(|| loop {
        sleep(Duration::from_secs(13));
        let opt = |l: &str, d: &str| json!({"label": l, "description": d});
        let questions = json!([
            {"question": "Which hook style fits the intro?", "header": "HOOK", "multiSelect": false, "options": [opt("Question", "Open with a question"), opt("Bold claim", "Lead with a stat"), opt("Story", "Start mid-scene")]},
            {"question": "Which platforms should it ship to?", "header": "PLATFORMS", "multiSelect": true, "options": [opt("YouTube", "16:9"), opt("TikTok", "9:16"), opt("X", "1:1")]},
        ]);
        ask(1, msg("PreToolUse", 1, json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": questions}, "request_id": "sim-q"})));
    });
    for tick in 0usize.. {
        let k = tick % 4;
        if k < 2 && ASKING[k].load(Relaxed) {
            sleep(Duration::from_millis(1800));
            continue;
        }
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
            if done[k] == n {
                // One session ends its turn with a plain-text question.
                let last = if k == 3 { "Table is ready. Want me to add a column for context windows?" } else { "All done." };
                send("Stop", k, json!({"last_assistant_message": last}));
            }
        } else if tick % 16 == k {
            done[k] = 0; // start a fresh run
            send("UserPromptSubmit", k, json!({"prompt": "…"}));
            send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, 0)}}));
        }
        sleep(Duration::from_millis(900));
    }
}
