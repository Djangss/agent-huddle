//! Claude Code hook shim. Fail-open: any problem means exit 0 with no output.
use serde_json::{json, Value};
use std::io::{Read, Write};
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

fn main() {
    let Some(line) = build() else { return };
    let Ok(dir) = env::var("XDG_RUNTIME_DIR") else { return };
    // Separate thread: connect() itself can block on a full backlog.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let sent = UnixStream::connect(format!("{dir}/huddle.sock")).and_then(|mut s| {
            s.set_write_timeout(Some(TIMEOUT))?;
            s.write_all(&line)
        });
        let _ = tx.send(sent);
    });
    let _ = rx.recv_timeout(TIMEOUT * 2);
    process::exit(0);
}
