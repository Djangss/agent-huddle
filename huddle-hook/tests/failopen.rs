use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn rt(name: &str) -> String {
    let d = std::env::temp_dir().join(format!("huddle-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.to_string_lossy().into()
}

/// Run the hook with `stdin`; assert exit 0, empty stdout, returns elapsed.
fn run(dir: &str, stdin: &[u8]) -> Duration {
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("Stop")
        .env("XDG_RUNTIME_DIR", dir)
        .env("TMUX_PANE", "%9")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(stdin);
    let out = c.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    t.elapsed()
}

#[test]
fn no_daemon() {
    assert!(run(&rt("nodaemon"), br#"{"session_id":"s"}"#) < Duration::from_millis(500));
}

#[test]
fn malformed_json() {
    let dir = rt("malformed");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    l.set_nonblocking(true).unwrap();
    for bad in [&b"{not json"[..], b"", b"[1,2]"] {
        assert!(run(&dir, bad) < Duration::from_millis(500));
    }
    assert!(l.accept().is_err(), "nothing should be sent for bad input");
}

#[test]
fn slow_daemon_never_reads() {
    let dir = rt("slow");
    let _l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap(); // listens, never accepts
    let big = format!(r#"{{"session_id":"s","pad":"{}"}}"#, "x".repeat(4 << 20));
    assert!(run(&dir, big.as_bytes()) < Duration::from_millis(500));
}

#[test]
fn delivers_enriched_line() {
    let dir = rt("ok");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    run(&dir, br#"{"session_id":"s1","cwd":"/a/b"}"#);
    let (c, _) = l.accept().unwrap();
    let mut line = String::new();
    BufReader::new(c).read_line(&mut line).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!((v["event"].as_str(), v["tmux_pane"].as_str(), v["cwd"].as_str()), (Some("Stop"), Some("%9"), Some("/a/b")));
    assert!(v["ppid"].as_u64().is_some());
}

#[test]
fn big_tool_response_is_trimmed_to_tail() {
    let dir = rt("trim");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    let big = format!(r#"{{"session_id":"s","tool_response":{{"stdout":"{}END"}}}}"#, "é".repeat(1 << 20));
    run(&dir, big.as_bytes());
    let (c, _) = l.accept().unwrap();
    let mut line = String::new();
    BufReader::new(c).read_line(&mut line).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    let out = v["tool_response"]["stdout"].as_str().unwrap();
    assert!(out.len() <= 8192 && out.ends_with("END"));
}

/// Run `PermissionRequest` against a fake daemon that answers `reply` (None: hold the connection until the hook gives up).
fn perm(name: &str, reply: Option<&str>, timeout: &str) -> (String, Duration) {
    let dir = rt(name);
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    let reply = reply.map(String::from);
    let d = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut line = String::new();
        BufReader::new(c.try_clone().unwrap()).read_line(&mut line).unwrap();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!((v["event"].as_str(), v["tool_name"].as_str()), (Some("PermissionRequest"), Some("Bash")));
        assert!(v["request_id"].as_str().is_some());
        if let Some(r) = reply {
            writeln!(c, "{r}").unwrap();
        }
        std::thread::sleep(Duration::from_millis(1500)); // keep the connection open
    });
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("PermissionRequest")
        .env("XDG_RUNTIME_DIR", &dir)
        .env("HUDDLE_PERMISSION_TIMEOUT", timeout)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(br#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#);
    let out = c.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let e = t.elapsed();
    d.join().unwrap();
    (String::from_utf8(out.stdout).unwrap(), e)
}

#[test]
fn permission_allow() {
    let (out, _) = perm("p-allow", Some("allow"), "5");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v, serde_json::json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}}));
}

#[test]
fn permission_deny_has_message() {
    let (out, _) = perm("p-deny", Some("deny"), "5");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let d = &v["hookSpecificOutput"]["decision"];
    assert_eq!((d["behavior"].as_str(), d["message"].as_str().is_some()), (Some("deny"), true));
}

#[test]
fn permission_terminal_or_garbage_is_no_output() {
    for (n, r) in [("p-term", "terminal"), ("p-junk", "{x")] {
        assert_eq!(perm(n, Some(r), "5").0, "");
    }
}

#[test]
fn permission_timeout_is_no_output() {
    let (out, t) = perm("p-timeout", None, "0.3");
    assert_eq!(out, "");
    assert!(t < Duration::from_millis(1400), "{t:?}");
}

#[test]
fn permission_daemon_closes_connection() {
    let dir = rt("p-eof");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    std::thread::spawn(move || drop(l.accept())); // accept, drop: EOF
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("PermissionRequest")
        .env("XDG_RUNTIME_DIR", &dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(br#"{"session_id":"s"}"#);
    let out = c.wait_with_output().unwrap();
    assert!(out.stdout.is_empty() && t.elapsed() < Duration::from_secs(2));
}

#[test]
fn permission_no_daemon_exits_instantly() {
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("PermissionRequest")
        .env("XDG_RUNTIME_DIR", rt("p-nodaemon"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(br#"{"session_id":"s"}"#);
    let out = c.wait_with_output().unwrap();
    assert!(out.status.success() && out.stdout.is_empty() && t.elapsed() < Duration::from_millis(500));
}

const ASK: &str = r#"{"session_id":"s","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Pick?","header":"H","multiSelect":false,"options":[{"label":"A"},{"label":"B"}]}]}}"#;

/// Run `event` with `stdin` against a fake daemon; returns (hook stdout, whether the daemon saw a request_id, elapsed).
fn ask(name: &str, event: &str, stdin: &str, reply: Option<&str>, timeout: &str) -> (String, Duration) {
    let dir = rt(name);
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    let reply = reply.map(String::from);
    let d = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut line = String::new();
        BufReader::new(c.try_clone().unwrap()).read_line(&mut line).unwrap();
        if let Some(r) = reply {
            let _ = writeln!(c, "{r}"); // non-blocking hooks have already gone
        }
        std::thread::sleep(Duration::from_millis(1500));
    });
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg(event)
        .env("XDG_RUNTIME_DIR", &dir)
        .env("HUDDLE_PERMISSION_TIMEOUT", timeout)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = c.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let e = t.elapsed();
    d.join().unwrap();
    (String::from_utf8(out.stdout).unwrap(), e)
}

#[test]
fn question_answers_become_updated_input() {
    let r = r#"{"answers":{"Pick?":"B","Which?":"x,y"}}"#;
    let (out, _) = ask("q-ok", "PreToolUse", ASK, Some(r), "5");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let h = &v["hookSpecificOutput"];
    assert_eq!((h["hookEventName"].as_str(), h["permissionDecision"].as_str()), (Some("PreToolUse"), Some("allow")));
    // original questions are echoed back untouched, answers added
    let orig: serde_json::Value = serde_json::from_str(ASK).unwrap();
    assert_eq!(h["updatedInput"]["questions"], orig["tool_input"]["questions"]);
    assert_eq!(h["updatedInput"]["answers"], serde_json::json!({"Pick?": "B", "Which?": "x,y"}));
}

#[test]
fn question_terminal_garbage_or_timeout_is_no_output() {
    for (n, r) in [("q-term", "terminal"), ("q-junk", "{x"), ("q-noans", r#"{"foo":1}"#), ("q-badans", r#"{"answers":"B"}"#)] {
        assert_eq!(ask(n, "PreToolUse", ASK, Some(r), "5").0, "");
    }
    let (out, t) = ask("q-timeout", "PreToolUse", ASK, None, "0.3");
    assert!(out.is_empty() && t < Duration::from_millis(1400), "{t:?}");
}

#[test]
fn only_questions_and_non_question_permissions_block() {
    // an ordinary PreToolUse must not wait for (or act on) a reply
    let bash = r#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
    let (out, t) = ask("q-bash", "PreToolUse", bash, Some(r#"{"answers":{"a":"b"}}"#), "5");
    assert!(out.is_empty() && t < Duration::from_millis(500), "{t:?}");
    // PermissionRequest for AskUserQuestion fires after we declined: no second wait
    let (out, t) = ask("q-perm", "PermissionRequest", ASK, Some("allow"), "5");
    assert!(out.is_empty() && t < Duration::from_millis(500), "{t:?}");
}
