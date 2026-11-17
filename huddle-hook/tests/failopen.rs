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
