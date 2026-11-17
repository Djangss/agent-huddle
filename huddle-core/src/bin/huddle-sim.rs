//! Fakes 4 Claude Code sessions by writing hook events to the huddle socket.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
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
/// `--demo` sessions: anonymised names; the last one is a whisrs voice agent (scripts/record-demo writes its agents.json).
const DEMO_SESSIONS: [(&str, &str, Todos); 4] = [
    ("atlas", "Auth refactor", &[("Read auth module", "Reading auth module"), ("Write token service", "Writing token service"), ("Update tests", "Updating tests"), ("Run test suite", "Running test suite"), ("Open PR", "Opening PR")]),
    ("pixel-forge", "Shader pass", &[("Profile frame", "Profiling frame"), ("Write blur shader", "Writing blur shader"), ("Add bloom", "Adding bloom"), ("Render benchmark", "Rendering benchmark"), ("Tune tone-mapping", "Tuning tone-mapping")]),
    ("notes", "Weekly digest", &[("Collect notes", "Collecting notes"), ("Group by topic", "Grouping by topic"), ("Draft digest", "Drafting digest"), ("Proofread", "Proofreading")]),
    ("scout", "", &[("Check calendar", "Checking calendar"), ("Draft reply", "Drafting reply"), ("Read it out", "Reading it out")]),
];
static DEMO: AtomicBool = AtomicBool::new(false);
fn table() -> &'static [(&'static str, &'static str, Todos); 4] {
    if DEMO.load(Relaxed) { &DEMO_SESSIONS } else { &SESSIONS }
}
const TOOLS: [(&str, &str, &str); 3] = [("Bash", "command", "python render.py"), ("Read", "file_path", "/x/style-sheet.md"), ("Edit", "file_path", "/x/main.ts")];

fn msg(ev: &str, k: usize, extra: Value) -> Value {
    let mut m = json!({
        "session_id": format!("sim-{k}"), "event": ev, "hook_event_name": ev,
        "cwd": format!("/home/{}/{}", if DEMO.load(Relaxed) { "demo" } else { "sim" }, table()[k].0), "tmux_pane": format!("%{k}"), "ppid": 1,
    });
    if DEMO.load(Relaxed) && k == 3 {
        m["attended"] = json!("0"); // background session, shown only because agents.json lists it
    }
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

/// What Claude Code's status line would hand `huddle-hook statusline`: exact model and context, plus the account's limits.
fn statusline(k: usize, model: &str, ctx: u32) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let m = json!({"event": "StatusLine", "session_id": format!("sim-{k}"), "model": {"display_name": model}, "context_window": {"used_percentage": ctx},
        "rate_limits": {"five_hour": {"used_percentage": 45, "resets_at": now + 2 * 3600}, "seven_day": {"used_percentage": 46, "resets_at": now + 3 * 86400}}});
    if let Err(e) = UnixStream::connect(sock()).and_then(|mut s| writeln!(s, "{m}")) {
        eprintln!("{}: {e} (is huddled running?)", sock());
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
    let t: Vec<Value> = table()[k].2.iter().enumerate().map(|(i, (c, active))| {
        let status = if i < done { "completed" } else if i == done { "in_progress" } else { "pending" };
        json!({"content": c, "status": status, "activeForm": active})
    }).collect();
    json!(t)
}

/// What the `--demo` storyboard does at a given time. The widget's own demo script (huddled/src/demo.ts) clicks
/// in reaction to these, so gaps between answerable steps must cover its click time (~3 s each).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Work(usize, usize),
    Perm(usize),
    Question,
    Reply,
    End,
}
/// (ms since start, step). Init (sessions, chips, subagents) runs at 0 before the first entry.
const TIMELINE: [(u64, Step); 14] = [
    (1500, Step::Work(0, 1)), (1500, Step::Work(1, 1)), (1500, Step::Work(2, 1)), (1500, Step::Work(3, 1)),
    (3500, Step::Perm(0)),
    (6500, Step::Question),
    (9000, Step::Perm(1)),
    (12000, Step::Perm(2)),
    (14000, Step::Reply),
    (16000, Step::Work(1, 2)),
    (18000, Step::Work(1, 3)),
    (20000, Step::Work(1, 4)),
    (21500, Step::Work(3, 2)),
    (27500, Step::End),
];
const DEMO_REQS: [(&str, &str); 3] = [("Bash", "npm test -- auth"), ("Bash", "rm -rf node_modules dist"), ("ExitPlanMode", "# Split the auth module\n1. Extract token service\n2. Add refresh flow\n3. Update the tests")];

fn work(k: usize, done: usize) {
    let (tool, key, val) = TOOLS[(k + done) % 3];
    send("PreToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}}));
    let resp = match tool {
        "Bash" => json!({"stdout": format!("PASS auth/session.test.ts\nPASS auth/token.test.ts\n{} tests passed\n", done * 7), "stderr": ""}),
        "Read" => json!({"type": "text", "file": {"filePath": val, "content": "# Style sheet\nfont: Inter\naccent: #d4f53c"}}),
        _ => json!({"filePath": val, "type": "update"}),
    };
    send("PostToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}, "tool_response": resp}));
    send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, done)}}));
}

fn play() {
    let t0 = Instant::now();
    for (at, step) in TIMELINE {
        sleep(Duration::from_millis(at).saturating_sub(t0.elapsed()));
        match step {
            Step::Work(k, n) => if !(k < 2 && ASKING[k].load(Relaxed)) { work(k, n) },
            Step::Perm(i) => {
                let (tool, cmd) = DEMO_REQS[i];
                let input = if tool == "ExitPlanMode" { json!({"plan": cmd}) } else { json!({"command": cmd}) };
                thread::spawn(move || ask(0, msg("PermissionRequest", 0, json!({"tool_name": tool, "tool_input": input, "request_id": "demo"}))));
            }
            Step::Question => {
                let opt = |l: &str, d: &str| json!({"label": l, "description": d});
                let q = json!([{"question": "Which hook style fits the intro?", "header": "HOOK", "multiSelect": false, "options": [opt("Question", "Open with a question"), opt("Bold claim", "Lead with a stat"), opt("Story", "Start mid-scene")]}]);
                thread::spawn(move || ask(1, msg("PreToolUse", 1, json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": q}, "request_id": "demo-q"}))));
            }
            Step::Reply => send("Stop", 2, json!({"last_assistant_message": "Digest drafted. Want me to add the Friday standup notes?"})),
            Step::End => return,
        }
    }
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.iter().any(|x| x == "--help" || x == "-h") {
        println!("usage: HUDDLE_SIM_SOCKET=/tmp/x/huddle.sock huddle-sim [--demo]   (or --real for the live daemon's socket)\n--demo plays a fixed ~27 s storyboard with anonymised sessions (for scripts/record-demo), then exits.\nFakes 4 sessions with supervision chips, a permission request (plain, risky, plan in turn) every 10 s and a question every 13 s.");
        return;
    }
    if env::var_os("HUDDLE_SIM_SOCKET").is_none() && !a.iter().any(|x| x == "--real") {
        eprintln!("huddle-sim: refusing to run: set HUDDLE_SIM_SOCKET to a dev huddled's socket, or pass --real to hit the live daemon");
        std::process::exit(2);
    }
    let demo = a.iter().any(|x| x == "--demo");
    DEMO.store(demo, Relaxed);
    let mut done = [0usize; 4];
    for k in 0..4 {
        send("SessionStart", k, json!({}));
        if k == 1 {
            // an earlier exchange, so the detail view has a "You" / "Claude" pair and a folded history
            send("UserPromptSubmit", k, json!({"prompt": "Profile the frame time of the shader pass"}));
            send("Stop", k, json!({"last_assistant_message": "The blur pass costs **2.1 ms**. Notes:\n\n- `bloom` is cheap\n- tone-mapping is next\n\n```\nblur: 2.1 ms\nbloom: 0.4 ms\n```"}));
        }
        send("UserPromptSubmit", k, json!({"prompt": if table()[k].1.is_empty() { "…" } else { table()[k].1 }}));
        send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, 0)}}));
    }
    // Supervision chips: bypass mode + edits, subagents + model, a failing tool, tests + push + PR.
    send("SessionStart", 0, json!({"permission_mode": if demo { "default" } else { "bypassPermissions" }, "model": "claude-opus-4-7"}));
    for (k, model, ctx) in [(0, "Opus", 62), (1, "Haiku", 18), (2, "Sonnet", 35), (3, "Opus", 91)] {
        statusline(k, model, ctx);
    }
    send("PostToolUse", 0, json!({"tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "https://github.com/demo/atlas/pull/16\n"}}));
    send("PostToolUse", 0, json!({"tool_name": "Edit", "tool_input": {"file_path": "/x/a.ts"}}));
    send("PostToolUse", 0, json!({"tool_name": "Write", "tool_input": {"file_path": "/x/b.ts"}}));
    for (i, (d, k)) in [("Find the render entry point", "Explore"), ("Write the intro script", "general-purpose")].iter().enumerate() {
        let id = format!("a{}", i + 1);
        send("PreToolUse", 1, json!({"tool_name": "Agent", "tool_input": {"description": d, "subagent_type": k, "run_in_background": i == 1}}));
        send("SubagentStart", 1, json!({"agent_id": id, "agent_type": k}));
        send("PreToolUse", 1, json!({"agent_id": id, "agent_type": k, "tool_name": if i == 0 { "Grep" } else { "Edit" }, "tool_input": {"pattern": "fn render", "file_path": "/x/intro.md"}}));
        send("PostToolUse", 1, json!({"agent_id": id, "agent_type": k, "tool_name": "Grep", "tool_input": {}, "tool_response": {"stdout": "src/main.rs:42: fn render()\nsrc/lib.rs:7: fn render_all()"}}));
    }
    if demo {
        for k in 0..4 {
            work(k, 0);
        }
        eprintln!("huddle-sim --demo: playing storyboard");
        return play();
    }
    send("PermissionDenied", 2, json!({"tool_name": "Bash"}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}, "tool_response": {"stdout": "ok"}}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "git push origin feat"}, "tool_response": {"stdout": ""}}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "https://github.com/sim/repo/pull/42\n"}}));
    eprintln!("huddle-sim running, ctrl-c to stop");
    thread::spawn(|| {
        // plain permission, then a risky command, then a plan to approve
        let reqs = [
            json!({"tool_name": "Bash", "tool_input": {"command": "npx hyperframes render . -o out.mp4"}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "rm -rf node_modules dist"}}),
            json!({"tool_name": "ExitPlanMode", "tool_input": {"plan": "# Add dark mode\n1. Add theme tokens\n2. Wire the toggle\n3. Update the tests"}}),
        ];
        for r in reqs.iter().cycle() {
            sleep(Duration::from_secs(10));
            let mut r = r.clone();
            r["request_id"] = json!("sim");
            ask(0, msg("PermissionRequest", 0, r));
        }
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
        let n = table()[k].2.len();
        let (tool, key, val) = TOOLS[tick % 3];
        send("PreToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}}));
        let resp = match tool {
            "Bash" => json!({"stdout": format!("frame {}/240 rendered\nframe {}/240 rendered\nencoding audio track\n", tick * 7 % 240, tick * 7 % 240 + 1), "stderr": "", "interrupted": false}),
            "Read" => json!({"type": "text", "file": {"filePath": val, "content": format!("# Style sheet\nfont: Inter\naccent: #d4f53c\nrun {tick}")}}),
            _ => json!({"filePath": val, "type": "update"}), // Edit: no text, tail unchanged
        };
        send("PostToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}, "tool_response": resp}));
        if k == 2 {
            for _ in 0..3 {
                send("PostToolUseFailure", k, json!({"tool_name": "Edit", "tool_input": {"file_path": "/x/main.ts"}, "error": "Exit code 1"}));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_timeline_is_ordered_and_bounded() {
        assert!(TIMELINE.windows(2).all(|w| w[0].0 <= w[1].0));
        assert_eq!(TIMELINE.last().unwrap().1, Step::End);
        assert!(TIMELINE.last().unwrap().0 <= 35_000);
        // answerable steps leave the UI script time to click
        let asks: Vec<u64> = TIMELINE.iter().filter(|(_, s)| matches!(s, Step::Perm(_) | Step::Question)).map(|x| x.0).collect();
        assert!(asks.windows(2).all(|w| w[1] - w[0] >= 2000));
    }

    #[test]
    fn demo_names_are_anonymised() {
        assert!(DEMO_SESSIONS.iter().all(|s| !s.0.contains("sim")));
    }
}
