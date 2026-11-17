//! Claude Code hook shim. Fail-open: any problem means exit 0 with no output.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::{env, process, sync::mpsc, thread, time::Duration};

const TIMEOUT: Duration = Duration::from_millis(50);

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

fn build() -> Option<Vec<u8>> {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).ok()?;
    let mut v: Value = serde_json::from_str(&raw).ok()?;
    let o = v.as_object_mut()?;
    o.get_mut("tool_response").map(trim);
    o.get_mut("tool_input").map(trim);
    let var = |k| env::var(k).ok().map_or(Value::Null, Value::from);
    o.insert("event".into(), env::args().nth(1).map_or(Value::Null, Value::from));
    o.insert("request_id".into(), json!(format!("{}-{}", process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()))));
    o.insert("tmux_pane".into(), var("TMUX_PANE"));
    o.insert("term_program".into(), var("TERM_PROGRAM"));
    o.insert("ppid".into(), json!(std::os::unix::process::parent_id()));
    if !o.contains_key("cwd") {
        o.insert("cwd".into(), env::current_dir().ok().map_or(Value::Null, |p| p.to_string_lossy().into()));
    }
    let mut line = serde_json::to_vec(&v).ok()?;
    line.push(b'\n');
    Some(line)
}

/// Decision JSON for a widget reply; anything but allow/deny means "no decision" (terminal prompt).
fn decision(reply: &str) -> Option<Value> {
    let d = match reply.trim() {
        "allow" => json!({"behavior": "allow"}),
        "deny" => json!({"behavior": "deny", "message": "Denied via Agent Huddle"}),
        _ => return None,
    };
    Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}))
}

fn main() {
    let Some(line) = build() else { return };
    let Ok(dir) = env::var("XDG_RUNTIME_DIR") else { return };
    let perm = env::args().nth(1).as_deref() == Some("PermissionRequest");
    // Blocks for the widget's click; must stay below the hook `timeout` in settings.json (130s).
    let wait = Duration::from_secs_f64(env::var("HUDDLE_PERMISSION_TIMEOUT").ok().and_then(|v| v.parse().ok()).unwrap_or(120.0));
    // Separate thread: connect() itself can block on a full backlog.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let reply = UnixStream::connect(format!("{dir}/huddle.sock")).ok().and_then(|mut s| {
            s.set_write_timeout(Some(TIMEOUT)).ok()?;
            s.write_all(&line).ok()?;
            if !perm {
                return None;
            }
            s.set_read_timeout(Some(wait)).ok()?;
            let mut r = String::new();
            BufReader::new(s).read_line(&mut r).ok()?;
            Some(r)
        });
        let _ = tx.send(reply);
    });
    let reply = rx.recv_timeout(if perm { wait + Duration::from_secs(1) } else { TIMEOUT * 2 }).ok().flatten();
    if let Some(d) = reply.as_deref().and_then(decision) {
        println!("{d}");
    }
    process::exit(0);
}
