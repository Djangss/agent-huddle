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

#[test]
fn cut_command_says_so_in_a_permission_request() {
    let dir = rt("cutcmd");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    let d = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut line = String::new();
        BufReader::new(c.try_clone().unwrap()).read_line(&mut line).unwrap();
        c.write_all(b"allow\n").unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()["tool_input"]["command"].as_str().unwrap().to_string()
    });
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("PermissionRequest")
        .env("XDG_RUNTIME_DIR", &dir)
        .env("XDG_CONFIG_HOME", &dir)
        .env("HUDDLE_PERMISSION_TIMEOUT", "5")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let ev = serde_json::json!({"session_id": "s", "tool_name": "Bash", "tool_input": {"command": format!("{}END", "x".repeat(9000))}});
    c.stdin.take().unwrap().write_all(ev.to_string().as_bytes()).unwrap();
    c.wait().unwrap();
    let cmd = d.join().unwrap();
    assert!(cmd.starts_with("# … the first 811 bytes are not shown") && cmd.ends_with("xEND"), "{}", &cmd[..80]);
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
fn plan_allow_echoes_the_input() {
    let (out, _, _) = with_cfg("p-plan", None, "PermissionRequest", r##"{"session_id":"s","hook_event_name":"PermissionRequest","tool_name":"ExitPlanMode","tool_input":{"plan":"# P","planFilePath":"/x"}}"##, Some("allow"));
    let d = &serde_json::from_str::<serde_json::Value>(out.trim()).unwrap()["hookSpecificOutput"]["decision"];
    assert_eq!((d["behavior"].as_str(), d["updatedInput"]["plan"].as_str()), (Some("allow"), Some("# P")));
}

const SUGG: &str = r#"[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls *"}],"behavior":"allow","destination":"localSettings"}]"#;

#[test]
fn permission_always_applies_the_suggestions_verbatim() {
    let ev = format!(r#"{{"session_id":"s","tool_name":"Bash","tool_input":{{"command":"ls"}},"permission_suggestions":{SUGG}}}"#);
    let (out, _, _) = with_cfg("p-always", None, "PermissionRequest", &ev, Some("always"));
    let d = &serde_json::from_str::<serde_json::Value>(out.trim()).unwrap()["hookSpecificOutput"]["decision"];
    assert_eq!(d["behavior"], "allow");
    assert_eq!(d["updatedPermissions"], serde_json::from_str::<serde_json::Value>(SUGG).unwrap());
}

#[test]
fn permission_always_without_safe_suggestions_is_no_output() {
    let set_mode = r#"[{"type":"setMode","mode":"bypassPermissions","destination":"session"}]"#;
    for (n, sugg) in [("p-alw-none", None), ("p-alw-mode", Some(set_mode)), ("p-alw-empty", Some("[]"))] {
        let ev = format!(r#"{{"session_id":"s","tool_name":"Bash","tool_input":{{"command":"ls"}}{}}}"#, sugg.map_or(String::new(), |s| format!(r#","permission_suggestions":{s}"#)));
        assert_eq!(with_cfg(n, None, "PermissionRequest", &ev, Some("always")).0, "", "{n}");
    }
}

#[test]
fn question_free_text_answer_is_passed_as_given() {
    let r = r#"{"answers":{"Pick?":"purple zebra, \"quoted\""}}"#;
    let (out, _) = ask("q-free", "PreToolUse", ASK, Some(r), "5");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["hookSpecificOutput"]["updatedInput"]["answers"]["Pick?"], "purple zebra, \"quoted\"");
}

#[test]
fn permission_keep_planning_denies_with_message() {
    let (out, _) = perm("p-keep", Some("keep"), "5");
    let d = &serde_json::from_str::<serde_json::Value>(out.trim()).unwrap()["hookSpecificOutput"]["decision"];
    assert_eq!(d["behavior"], "deny");
    assert!(d["message"].as_str().unwrap().contains("keep planning"));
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

/// Run a blocking PermissionRequest hook against `serve`, which plays the daemon on `l`.
fn held(name: &str, serve: impl FnOnce(UnixListener) + Send + 'static) -> (String, Duration) {
    let dir = rt(name);
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    std::thread::spawn(move || serve(l));
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("PermissionRequest")
        .env("XDG_RUNTIME_DIR", &dir)
        .env("HUDDLE_PERMISSION_TIMEOUT", "10")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(br#"{"session_id":"s","tool_name":"Bash"}"#);
    let out = c.wait_with_output().unwrap();
    (String::from_utf8(out.stdout).unwrap(), t.elapsed())
}

#[test]
fn permission_daemon_releases_connection() {
    // Answered elsewhere: the daemon sends an empty line, the terminal prompt shows at once.
    let (out, t) = held("p-release", |l| {
        let (mut c, _) = l.accept().unwrap();
        writeln!(c).unwrap();
    });
    assert!(out.is_empty() && t < Duration::from_secs(2), "{out:?} {t:?}");
}

#[test]
fn permission_survives_daemon_restart() {
    // A bare EOF means the daemon died: the hook sends the request again and takes the next daemon's answer.
    let (out, _) = held("p-restart", |l| {
        drop(l.accept().unwrap());
        let (mut c, _) = l.accept().unwrap();
        let mut line = String::new();
        BufReader::new(c.try_clone().unwrap()).read_line(&mut line).unwrap();
        assert!(line.contains("PermissionRequest"));
        writeln!(c, "allow").unwrap();
        std::thread::sleep(Duration::from_millis(500));
    });
    assert!(out.contains(r#""behavior":"allow""#), "{out:?}");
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

/// Run `event` with a config.toml (None = no file) and no env timeout override.
/// The fake daemon replies `reply` if it gets a request; returns (stdout, elapsed, whether the daemon saw a request).
fn with_cfg(name: &str, cfg: Option<&str>, event: &str, stdin: &str, reply: Option<&str>) -> (String, Duration, bool) {
    let dir = rt(name);
    let cdir = rt(&format!("{name}-cfg"));
    if let Some(c) = cfg {
        std::fs::create_dir_all(format!("{cdir}/agent-huddle")).unwrap();
        std::fs::write(format!("{cdir}/agent-huddle/config.toml"), c).unwrap();
    }
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    l.set_nonblocking(true).unwrap();
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg(event)
        .env("XDG_RUNTIME_DIR", &dir)
        .env("XDG_CONFIG_HOME", &cdir)
        .env_remove("HUDDLE_PERMISSION_TIMEOUT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin_pipe = c.stdin.take().unwrap();
    let _ = stdin_pipe.write_all(stdin.as_bytes());
    drop(stdin_pipe);
    let mut seen = false;
    let mut conn = None;
    while c.try_wait().unwrap().is_none() && t.elapsed() < Duration::from_secs(5) {
        if let Ok((s, _)) = l.accept() {
            seen = true;
            let mut s2 = s.try_clone().unwrap();
            BufReader::new(s).read_line(&mut String::new()).unwrap();
            if let Some(r) = reply {
                let _ = writeln!(s2, "{r}");
            }
            conn = Some(s2);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(conn);
    let out = c.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    (String::from_utf8(out.stdout).unwrap(), t.elapsed(), seen)
}

const BASH: &str = r#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#;

#[test]
fn permission_tools_excludes_other_tools_instantly() {
    let cfg = Some("permission_tools = [\"Write\"]\n");
    let (out, t, seen) = with_cfg("pt-skip", cfg, "PermissionRequest", BASH, Some("allow"));
    assert!(out.is_empty() && !seen && t < Duration::from_millis(500), "{out} {seen} {t:?}");
    let w = BASH.replace("Bash", "Write");
    let (out, _, seen) = with_cfg("pt-hit", cfg, "PermissionRequest", &w, Some("allow"));
    assert!(seen && out.contains("allow"), "{out}");
    // empty list = every tool
    let (out, _, seen) = with_cfg("pt-empty", Some("permission_tools = []\n"), "PermissionRequest", BASH, Some("allow"));
    assert!(seen && out.contains("allow"));
}

#[test]
fn config_timeouts_split_permission_and_question() {
    let cfg = Some("permission_timeout_secs = 0.3\nquestion_timeout_secs = 0.6\n");
    // daemon accepts but never replies: the hook must give up after its configured wait (shorter for permissions)
    let (out, t, _) = with_cfg("to-perm", cfg, "PermissionRequest", BASH, None);
    assert!(out.is_empty() && t > Duration::from_millis(250) && t < Duration::from_millis(550), "{t:?}");
    let (out, t, _) = with_cfg("to-ask", cfg, "PreToolUse", ASK, None);
    assert!(out.is_empty() && t > Duration::from_millis(550) && t < Duration::from_millis(1000), "{t:?}");
}

#[test]
fn broken_or_missing_config_falls_back_and_stays_fail_open() {
    for (n, c) in [("cfg-garbage", Some("\u{1}\u{2} = = [[[\nsound = banana\npermission_tools = nope\n")), ("cfg-missing", None), ("cfg-binary", Some("\u{0}\u{0}"))] {
        let (out, t, seen) = with_cfg(n, c, "PermissionRequest", BASH, Some("allow"));
        assert!(seen && out.contains("allow") && t < Duration::from_secs(2), "{n}: {out} {t:?}");
        let (out, t, _) = with_cfg(&format!("{n}-stop"), c, "Stop", BASH, None);
        assert!(out.is_empty() && t < Duration::from_millis(500));
    }
}

/// Run `huddle-hook statusline` with a previous command stored in a temp state dir; returns (stdout bytes, exit code, elapsed).
fn sl(name: &str, prev: Option<&str>, rt_dir: &str, stdin: &[u8]) -> (Vec<u8>, Option<i32>, Duration) {
    let st = rt(&format!("{name}-state"));
    if let Some(p) = prev {
        std::fs::create_dir_all(format!("{st}/agent-huddle")).unwrap();
        std::fs::write(format!("{st}/agent-huddle/statusline.prev.json"), serde_json::json!({"command": p, "type": "command"}).to_string()).unwrap();
    }
    let t = Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"))
        .arg("statusline")
        .env("XDG_RUNTIME_DIR", rt_dir)
        .env("XDG_STATE_HOME", &st)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = c.stdin.take().unwrap().write_all(stdin);
    let out = c.wait_with_output().unwrap();
    (out.stdout, out.status.code(), t.elapsed())
}

#[test]
fn statusline_chains_previous_output_byte_for_byte() {
    let (out, code, _) = sl("chain", Some(r"printf '\033[32mA\033[0m\nB'"), &rt("chain"), br#"{"session_id":"s"}"#);
    assert_eq!((out.as_slice(), code), (&b"\x1b[32mA\x1b[0m\nB"[..], Some(0)));
}

#[test]
fn statusline_propagates_exit_code() {
    assert_eq!(sl("exit", Some("echo x; exit 3"), &rt("exit"), b"{}").1, Some(3));
}

#[test]
fn statusline_without_previous_prints_nothing() {
    let (out, code, _) = sl("none", None, &rt("none"), br#"{"session_id":"s"}"#);
    assert!(out.is_empty() && code == Some(0));
}

#[test]
fn statusline_daemon_down_still_prints_fast() {
    let (out, _, t) = sl("down", Some("printf hi"), &rt("down"), br#"{"session_id":"s"}"#);
    assert_eq!(out, b"hi");
    assert!(t < Duration::from_millis(200), "{t:?}");
}

#[test]
fn statusline_passes_raw_stdin_to_previous() {
    let (out, _, _) = sl("raw", Some("cat"), &rt("raw"), b"{ \"session_id\" :\"s\" }\n");
    assert_eq!(out, b"{ \"session_id\" :\"s\" }\n");
}

#[test]
fn statusline_forwards_json_to_socket() {
    let dir = rt("fwd");
    let l = UnixListener::bind(format!("{dir}/huddle.sock")).unwrap();
    sl("fwd", Some("true"), &dir, br#"{"session_id":"sl9","model":{"display_name":"Opus"}}"#);
    let (c, _) = l.accept().unwrap();
    let mut line = String::new();
    BufReader::new(c).read_line(&mut line).unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!((v["event"].as_str(), v["session_id"].as_str()), (Some("StatusLine"), Some("sl9")));
}

#[test]
fn statusline_prev_flag_beats_the_state_file() {
    let st = rt("flag-state");
    std::fs::create_dir_all(format!("{st}/agent-huddle")).unwrap();
    std::fs::write(format!("{st}/agent-huddle/statusline.prev.json"), r#"{"command":"printf FILE"}"#).unwrap();
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook")).arg("statusline").args(args).env("XDG_RUNTIME_DIR", rt("flag-rt")).env("XDG_STATE_HOME", &st).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let _ = c.stdin.take().unwrap().write_all(b"{}");
        c.wait_with_output().unwrap().stdout
    };
    assert_eq!(run(&["--prev", "printf FLAG"]), b"FLAG");
    assert_eq!(run(&["--prev", ""]), b"", "an empty --prev means no previous command");
    assert_eq!(run(&[]), b"FILE", "no flag: fall back to the state file");
}

fn session_start(attended: Option<&str>) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_huddle-hook"));
    c.arg("SessionStart").env("XDG_RUNTIME_DIR", rt("start")).env_remove("CLAUDE_CODE_SESSION_ATTENDED").stdin(Stdio::piped()).stdout(Stdio::piped());
    if let Some(a) = attended {
        c.env("CLAUDE_CODE_SESSION_ATTENDED", a);
    }
    let mut c = c.spawn().unwrap();
    let _ = c.stdin.take().unwrap().write_all(br#"{"session_id":"s"}"#);
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn session_start_tells_attended_sessions_about_huddle_todo() {
    for a in [None, Some("1")] {
        let v: serde_json::Value = serde_json::from_str(&session_start(a)).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
        assert!(v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().contains("<huddle-todo>"));
    }
    assert!(session_start(Some("0")).is_empty(), "background sessions are not told");
}
