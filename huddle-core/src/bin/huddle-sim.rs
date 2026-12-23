//! Fakes 4 Claude Code sessions by writing hook events to the huddle socket.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::{env, io::{BufRead, BufReader, Read, Write}, net::Shutdown, os::unix::net::UnixStream, thread, thread::sleep, time::Duration};

// Any other event from a session would supersede its open dialog, so the loops pause it (sim-0: permission, sim-1 / demo sim-2: question).
static ASKING: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];

// (dir name, task from first prompt or empty, todos as (content, activeForm))
type Todos = &'static [(&'static str, &'static str)];
const SESSIONS: [(&str, &str, Todos); 4] = [
    ("Polish", "Watch Videos", &[("Read style sheet", "Reading style sheet"), ("Write script", "Writing script"), ("Render animations", "Rendering animations"), ("Add captions", "Adding captions"), ("Export video", "Exporting video")]),
    ("Breakdown reel", "", &[("Cut scenes", "Cutting scenes"), ("Color grade", "Color grading"), ("Mix audio", "Mixing audio"), ("Title cards", "Making title cards"), ("Render", "Rendering"), ("Review", "Reviewing"), ("Upload", "Uploading")]),
    ("Idea Scout", "", &[("Search trends", "Searching trends"), ("Cluster topics", "Clustering topics"), ("Rank ideas", "Ranking ideas"), ("Write summary", "Writing summary")]),
    ("Cheat sheet", "Tokens", &[("Collect prices", "Collecting prices"), ("Build table", "Building table"), ("Proofread", "Proofreading")]),
];
/// `--demo` sessions: anonymised names. atlas and pixel-forge work, notes idles, site is done; api-gateway only ends (Recent).
const DEMO_SESSIONS: [(&str, &str, Todos); 5] = [
    ("atlas", "Auth refactor", &[("Read auth module", "Reading auth module"), ("Write token service", "Writing token service"), ("Update tests", "Updating tests"), ("Run test suite", "Running test suite"), ("Open PR", "Opening PR")]),
    ("pixel-forge", "Shader pass", &[("Profile frame", "Profiling frame"), ("Write blur shader", "Writing blur shader"), ("Add bloom", "Adding bloom"), ("Tune tone-mapping", "Tuning tone-mapping"), ("Render benchmark", "Rendering benchmark")]),
    ("notes", "", &[("Collect notes", "Collecting notes"), ("Group by topic", "Grouping by topic"), ("Draft digest", "Drafting digest")]),
    ("site", "Docs pages", &[("Write pages", "Writing pages"), ("Check links", "Checking links"), ("Build site", "Building site")]),
    ("api-gateway", "Rate limiter", &[]),
];
// The demo's folders: site works in atlas's repo, so the list groups two agents under one project.
const DEMO_DIRS: [&str; 5] = ["atlas", "pixel-forge", "notes", "atlas", "api-gateway"];
static DEMO: AtomicBool = AtomicBool::new(false);
fn table() -> &'static [(&'static str, &'static str, Todos)] {
    if DEMO.load(Relaxed) { &DEMO_SESSIONS } else { &SESSIONS }
}
const TOOLS: [(&str, &str, &str); 3] = [("Bash", "command", "python render.py"), ("Read", "file_path", "/x/style-sheet.md"), ("Edit", "file_path", "/x/main.ts")];

fn msg(ev: &str, k: usize, extra: Value) -> Value {
    let mut m = json!({
        "session_id": format!("sim-{k}"), "event": ev, "hook_event_name": ev,
        "cwd": format!("/home/{}/{}", if DEMO.load(Relaxed) { "demo" } else { "sim" }, if DEMO.load(Relaxed) { DEMO_DIRS[k] } else { table()[k].0 }), "tmux_pane": format!("%{k}"), "ppid": 1,
    });
    m.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    m
}

fn sock() -> String {
    env::var("HUDDLE_SIM_SOCKET").unwrap_or_else(|_| format!("{}/huddle.sock", env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR")))
}

/// Returns once the daemon is done with the event: it reads each connection on its own thread, so two sent at once could land swapped.
fn send(ev: &str, k: usize, extra: Value) {
    let m = msg(ev, k, extra);
    match UnixStream::connect(sock()).and_then(|mut s| {
        writeln!(s, "{m}")?;
        s.shutdown(Shutdown::Write)?;
        s.read_to_end(&mut vec![])
    }) {
        Ok(_) => {}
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

/// GitHub's answer for a PR, in the shape `pr::query` gets it: the daemon has no real PR to ask about here.
fn pr_status(url: &str, pr: Value) {
    let m = json!({"event": "PrStatus", "url": url, "answer": {"data": {"p0": {"pullRequest": pr}}}});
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

/// One step of the `--demo` storyboard (scripts/record-demo). The widget's own script (huddled/src/demo.ts) clicks in
/// reaction: `Perm` and `Question` block until it answers, so later steps never outrun its clicks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// api-gateway starts and ends at once: the Recent entry (the video's title hides it).
    Recent,
    /// A session appears: atlas and pixel-forge work, notes idles, site finishes.
    Start(usize),
    /// atlas asks a permission (index into DEMO_REQS).
    Perm(usize),
    /// notes asks an AskUserQuestion, then works.
    Question,
    /// The session's turn ends with this reply.
    Stop(usize, &'static str),
    /// A new prompt (the demo typed it in the Reply field: `say` is stubbed), the session works again.
    Prompt(usize, &'static str),
    /// pixel-forge starts two subagents.
    Subs,
    /// Subagent `i` of pixel-forge finishes with its report.
    SubDone(usize),
    End,
}
use Step::*;

const PIXEL_REPLY: &str = "Blur and bloom are in, the frame got faster:\n\n- `blur`: **2.1 ms** (was 4.8)\n- `bloom`: 0.4 ms\n- tone-mapping is next\n\nBenchmark it yourself:\n\n```bash\ncargo bench frame\n```";
const SITE_TODO: &str = "Docs are built and the links check out. Only you can check these:\n\n<huddle-todo>\n- Read the new setup page\n- Open the preview on a phone\n- Approve the screenshots\n</huddle-todo>";
const SUB_REPORT: &str = "Tone curves benchmarked:\n\n| curve | ms |\n|---|---|\n| ACES | 0.31 |\n| Reinhard | 0.18 |\n| AgX | 0.42 |\n\n**ACES** keeps the highlights: use it.";
const SUBS: [(&str, &str, &str); 2] = [("Benchmark tone curves", "Explore", "cargo bench tonemap"), ("Write the ACES shader", "general-purpose", "shaders/aces.wgsl")];

/// (ms after the previous step, step). ~44 s; the beats are the launch film's (docs/video/agent-huddle-launch.script.ts).
const STORY: [(u64, Step); 18] = [
    (0, Recent),
    (800, Start(0)), (600, Start(1)), (600, Start(2)), (600, Start(3)),
    (2400, Perm(0)), // Allow, then a pet: a heart
    (1500, Question), // pick, Send
    (1000, Stop(3, SITE_TODO)), // For you: the demo ticks the checklist off, then Verified
    (5200, Stop(1, PIXEL_REPLY)), // the detail of pixel-forge: copy the command
    (4200, Prompt(1, "Tone-map with ACES")),
    (0, Subs),
    (2000, SubDone(0)),
    (4500, Stop(0, "PR #16 is open: login now goes through the token service.")),
    (0, Stop(3, "Docs are live: thanks for checking.")), // after Verified: its checklist goes, nothing of it needs you
    (1000, SubDone(1)),
    (1000, Stop(2, "Digest drafted: this week's notes, grouped by topic.")),
    (6000, Stop(1, "Tone-mapping done: the frame now takes **9.3 ms**.")), // back on the list; all calm: everyone yawns
    (9000, End),
];
const DEMO_REQS: [(&str, Option<&str>); 3] = [("npm test -- auth", None), ("rm -rf dist", None), ("npm run lint", Some("npm run lint:*"))];
const DEMO_TOOLS: [[(&str, &str, &str); 3]; 3] = [
    [("Read", "file_path", "src/auth/session.ts"), ("Edit", "file_path", "src/auth/token.ts"), ("Bash", "command", "npm test -- auth")],
    [("Read", "file_path", "shaders/blur.wgsl"), ("Edit", "file_path", "shaders/tonemap.wgsl"), ("Bash", "command", "cargo bench frame")],
    [("Read", "file_path", "notes/2026-11-16.md"), ("Edit", "file_path", "digest.md"), ("Read", "file_path", "notes/2026-11-13.md")],
];
// Ticker state: which sessions work (one tool call per tick, so their mascots nod) and their todo count.
static BUSY: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];
static DONE: [AtomicUsize; 5] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];
// Held while sending, so a tick never lands between a step's check and its events (it would undo a Stop or a dialog).
static SENDING: Mutex<()> = Mutex::new(());

fn work(k: usize, tick: usize) {
    let (tool, key, val) = DEMO_TOOLS[k][tick % 3];
    send("PreToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}}));
    let resp = if tool == "Bash" { json!({"stdout": "PASS auth/session.test.ts\nPASS auth/token.test.ts\n", "stderr": ""}) } else { json!({"filePath": val, "type": "update"}) };
    send("PostToolUse", k, json!({"tool_name": tool, "tool_input": {key: val}, "tool_response": resp}));
    send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, DONE[k].load(Relaxed))}}));
}

fn set_done(k: usize, n: usize) {
    DONE[k].store(n, Relaxed);
    send("PostToolUse", k, json!({"tool_name": "TodoWrite", "tool_input": {"todos": todos(k, n)}}));
}

fn step(s: Step) {
    let _g = SENDING.lock().unwrap();
    match s {
        Recent => {
            // The daemon reads each connection on its own thread: space them so SessionEnd lands last.
            for (ev, extra) in [("SessionStart", json!({"transcript_path": "/home/demo/.claude/projects/api-gateway/demo.jsonl"})), ("UserPromptSubmit", json!({"prompt": table()[4].1})), ("SessionEnd", json!({}))] {
                send(ev, 4, extra);
                sleep(Duration::from_millis(150));
            }
        }
        Start(k) => {
            let (model, ctx) = [("Opus", 62), ("Sonnet", 35), ("Haiku", 12), ("Sonnet", 48)][k];
            send("SessionStart", k, json!({}));
            statusline(k, model, ctx);
            if k == 2 {
                return; // notes idles until its question
            }
            send("UserPromptSubmit", k, json!({"prompt": table()[k].1}));
            if k == 3 {
                set_done(3, 3);
                send("Stop", 3, json!({"last_assistant_message": "All pages built, no broken links."}));
                return;
            }
            set_done(k, if k == 1 { 2 } else { 0 });
            work(k, 0);
            BUSY[k].store(true, Relaxed);
        }
        Prompt(k, p) => {
            send("UserPromptSubmit", k, json!({"prompt": p}));
            work(k, 1);
            BUSY[k].store(true, Relaxed);
        }
        Stop(k, msg) => {
            if let Some(b) = BUSY.get(k) {
                b.store(false, Relaxed); // only the first three ever work; site (3) just ends its turn
            }
            if k == 0 {
                send("PostToolUse", 0, json!({"tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "https://github.com/demo/atlas/pull/16\n"}}));
            }
            set_done(k, if msg == PIXEL_REPLY { 3 } else { table()[k].2.len() }); // pixel-forge pauses mid-list
            send("Stop", k, json!({"last_assistant_message": msg}));
        }
        Subs => {
            for (i, (d, kind, val)) in SUBS.iter().enumerate() {
                let id = format!("a{}", i + 1);
                send("PreToolUse", 1, json!({"tool_name": "Agent", "tool_input": {"description": d, "subagent_type": kind, "run_in_background": i == 1}}));
                send("SubagentStart", 1, json!({"agent_id": id, "agent_type": kind}));
                let (tool, key) = if i == 0 { ("Bash", "command") } else { ("Edit", "file_path") };
                send("PreToolUse", 1, json!({"agent_id": id, "agent_type": kind, "tool_name": tool, "tool_input": {key: val}}));
            }
        }
        SubDone(i) => {
            let (_, kind, _) = SUBS[i];
            let msg = if i == 0 { SUB_REPORT } else { "ACES shader written and wired into the post pass." };
            send("SubagentStop", 1, json!({"agent_id": format!("a{}", i + 1), "agent_type": kind, "last_assistant_message": msg}));
        }
        // Blocking: the lock is released first so the ticker keeps the other mascots busy meanwhile.
        Perm(_) | Question | End => unreachable!(),
    }
}

/// Behaves like a blocking hook: marks the session as asking (the ticker skips it), then waits for the widget's answer.
fn ask_now(k: usize, ev: Value) {
    {
        let _g = SENDING.lock().unwrap();
        ASKING[k].store(true, Relaxed);
    }
    ask(k, ev);
}

fn play_demo() {
    thread::spawn(|| {
        let mut tick = 0usize;
        loop {
            sleep(Duration::from_millis(1100));
            tick += 1;
            let _g = SENDING.lock().unwrap();
            for k in 0..3 {
                if BUSY[k].load(Relaxed) && !ASKING[k].load(Relaxed) {
                    work(k, tick + k);
                }
            }
        }
    });
    eprintln!("huddle-sim --demo: playing storyboard");
    for (wait, s) in STORY {
        sleep(Duration::from_millis(wait));
        match s {
            Perm(i) => {
                let (cmd, rule) = DEMO_REQS[i];
                let mut ev = msg("PermissionRequest", 0, json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "request_id": "demo"}));
                if let Some(r) = rule {
                    ev["permission_suggestions"] = json!([{"type": "addRules", "behavior": "allow", "destination": "localSettings", "rules": [{"toolName": "Bash", "ruleContent": r}]}]);
                }
                ask_now(0, ev);
                set_done(0, (i + 1).min(4));
            }
            Question => {
                let opt = |l: &str, d: &str| json!({"label": l, "description": d});
                let q = json!([{"question": "Which notes go in the weekly digest?", "header": "DIGEST", "multiSelect": false, "options": [opt("This week", "Monday to Friday"), opt("Two weeks", "Include last sprint"), opt("Everything", "All open notes")]}]);
                {
                    let _g = SENDING.lock().unwrap();
                    send("UserPromptSubmit", 2, json!({"prompt": "Weekly digest"}));
                }
                ask_now(2, msg("PreToolUse", 2, json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": q}, "request_id": "demo-q"})));
                let _g = SENDING.lock().unwrap();
                set_done(2, 2);
                work(2, 0);
                BUSY[2].store(true, Relaxed);
            }
            End => return,
            s => step(s),
        }
    }
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.iter().any(|x| x == "--help" || x == "-h") {
        println!("usage: HUDDLE_SIM_SOCKET=/tmp/x/huddle.sock huddle-sim [--demo]   (or --real for the live daemon's socket)\n--demo plays a fixed ~51 s storyboard with anonymised sessions (for scripts/record-demo), then exits.\nFakes 4 sessions with supervision chips, a PR whose CI failed, a permission request (plain, risky, plan in turn) every 10 s and a question every 13 s.");
        return;
    }
    if env::var_os("HUDDLE_SIM_SOCKET").is_none() && !a.iter().any(|x| x == "--real") {
        eprintln!("huddle-sim: refusing to run: set HUDDLE_SIM_SOCKET to a dev huddled's socket, or pass --real to hit the live daemon");
        std::process::exit(2);
    }
    let demo = a.iter().any(|x| x == "--demo");
    DEMO.store(demo, Relaxed);
    if demo {
        return play_demo();
    }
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
    send("SessionStart", 0, json!({"permission_mode": "bypassPermissions", "model": "claude-opus-4-7"}));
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
    send("PermissionDenied", 2, json!({"tool_name": "Bash"}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}, "tool_response": {"stdout": "ok"}}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "git push origin feat"}, "tool_response": {"stdout": ""}}));
    send("PostToolUse", 3, json!({"tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "https://github.com/sim/repo/pull/42\n"}}));
    sleep(Duration::from_millis(300)); // the daemon reads each connection on its own thread: the PR must be known first
    pr_status("https://github.com/sim/repo/pull/42", json!({
        "state": "OPEN", "title": "Add the price table", "headRefOid": "abc1234def5678900000000000000000000000ff",
        "statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": [{"name": "test", "conclusion": "FAILURE"}, {"name": "lint", "conclusion": "FAILURE"}, {"name": "build", "conclusion": "SUCCESS"}]}},
        "reviewThreads": {"nodes": [{"isResolved": false, "path": "src/table.ts", "line": 12, "first": {"nodes": [{"id": "c1", "body": "Sort the rows by price.", "author": {"login": "alice"}}]}, "last": {"nodes": [{"id": "c1"}]}}]},
    }));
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
                // One session ends its turn with a plain-text question, another with a <huddle-todo> block.
                let last = match k {
                    3 => "Table is ready. Want me to add a column for context windows?",
                    2 => "Deployed to staging.\n\n<huddle-todo>\n- open the login page and sign in\n- check the new banner on mobile\n</huddle-todo>",
                    _ => "All done.",
                };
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
    fn demo_story_ends_and_fits_the_video() {
        assert_eq!(STORY.last().unwrap().1, Step::End);
        assert_eq!(STORY.iter().filter(|x| x.1 == Step::End).count(), 1);
        let total: u64 = STORY.iter().map(|x| x.0).sum();
        assert!((40_000..=60_000).contains(&total), "{total} ms");
        // every session it names exists, and the subagents it finishes were started
        assert!(STORY.iter().all(|(_, s)| match s { Start(k) | Stop(k, _) | Prompt(k, _) => *k < DEMO_SESSIONS.len(), SubDone(i) => *i < SUBS.len(), Perm(i) => *i < DEMO_REQS.len(), _ => true }));
    }

    #[test]
    fn demo_names_are_anonymised() {
        assert!(DEMO_SESSIONS.iter().all(|s| !s.0.contains("sim")));
    }
}
