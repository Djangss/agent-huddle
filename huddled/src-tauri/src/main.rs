use huddle_core::{apply, clear_pending, holds, prune, Session};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}};
use std::sync::{Arc, Mutex};
use std::{env, fs, path::PathBuf, thread, time::Duration};
use tauri::{AppHandle, Emitter};

type Shared = Arc<Mutex<Vec<Session>>>;
/// Blocked PermissionRequest hooks: session id -> (request_id, connection awaiting one reply line).
type Waiting = Arc<Mutex<HashMap<String, (String, UnixStream)>>>;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn state_file() -> PathBuf {
    let home = env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", env::var("HOME").unwrap_or_default()));
    PathBuf::from(home).join("agent-huddle/state.json")
}

fn persist_and_emit(app: &AppHandle, sessions: &[Session]) {
    let p = state_file();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, serde_json::to_vec(sessions).unwrap_or_default()).is_ok() {
        let _ = fs::rename(tmp, p);
    }
    let _ = app.emit("sessions", sessions);
}

#[tauri::command]
fn get_sessions(s: tauri::State<Shared>) -> Vec<Session> {
    s.lock().unwrap().clone()
}

/// Drop the session's blocked hook, if any. It sees EOF and falls back to the terminal prompt.
fn drop_waiting(w: &Waiting, id: &str) -> Option<UnixStream> {
    w.lock().unwrap().remove(id).map(|(_, c)| c)
}

#[tauri::command]
fn answer(app: AppHandle, s: tauri::State<Shared>, w: tauri::State<Waiting>, id: String, choice: String) {
    if let Some(mut c) = drop_waiting(&w, &id) {
        let _ = writeln!(c, "{choice}");
        let _ = c.shutdown(Shutdown::Both);
    }
    let mut s = s.lock().unwrap();
    clear_pending(&mut s, &id);
    persist_and_emit(&app, &s);
}

fn serve(app: AppHandle, shared: Shared, waiting: Waiting, listener: UnixListener) {
    for conn in listener.incoming().flatten() {
        let (app, shared, waiting) = (app.clone(), shared.clone(), waiting.clone());
        thread::spawn(move || {
            let mut mine: Option<(String, String)> = None; // (session, request) of a blocking hook held open here
            let clone = conn.try_clone();
            for line in BufReader::new(conn).lines().map_while(Result::ok) {
                let Ok(ev) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                let (sid, name) = (ev["session_id"].as_str().unwrap_or(""), ev["event"].as_str().unwrap_or(""));
                // Same rule as the reducer: subagent events and Notification do not answer the dialog.
                if !holds(&ev) && name != "PermissionRequest" && name != "Notification" && ev.get("agent_id").is_none() {
                    if let Some(c) = drop_waiting(&waiting, sid) {
                        let _ = c.shutdown(Shutdown::Both);
                    }
                } else if holds(&ev) {
                    if let (Ok(c), Some(rid)) = (&clone, ev["request_id"].as_str()) {
                        if let Ok(c) = c.try_clone() {
                            if let Some((_, old)) = waiting.lock().unwrap().insert(sid.into(), (rid.into(), c)) {
                                let _ = old.shutdown(Shutdown::Both);
                            }
                            mine = Some((sid.into(), rid.into()));
                        }
                    }
                }
                let mut s = shared.lock().unwrap();
                apply(&mut s, &ev, now());
                persist_and_emit(&app, &s);
            }
            // Hook gave up (timeout) or died: the card must not keep offering buttons.
            if let Some((sid, rid)) = mine {
                let ours = waiting.lock().unwrap().get(&sid).is_some_and(|(r, _)| *r == rid);
                if ours {
                    drop_waiting(&waiting, &sid);
                    let mut s = shared.lock().unwrap();
                    clear_pending(&mut s, &sid);
                    persist_and_emit(&app, &s);
                }
            }
        });
    }
}

fn main() {
    let dir = env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR not set");
    let sock = format!("{dir}/huddle.sock");
    if UnixStream::connect(&sock).is_ok() {
        eprintln!("huddled already running");
        return;
    }
    let _ = fs::remove_file(&sock); // stale socket from a crashed run
    let listener = UnixListener::bind(&sock).expect("bind huddle.sock");
    let _ = fs::set_permissions(&sock, fs::Permissions::from_mode(0o600));

    let mut loaded: Vec<Session> = fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    prune(&mut loaded, now());
    let shared: Shared = Arc::new(Mutex::new(loaded));
    let waiting: Waiting = Arc::default();

    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(shared.clone())
        .manage(waiting.clone())
        .invoke_handler(tauri::generate_handler![get_sessions, answer])
        .setup(move |app| {
            let h = app.handle().clone();
            let (h2, s2) = (h.clone(), shared.clone());
            thread::spawn(move || serve(h2, s2, waiting, listener));
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(30));
                let mut s = shared.lock().unwrap();
                let n = s.len();
                prune(&mut s, now());
                if s.len() != n {
                    persist_and_emit(&h, &s);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run huddled");
}
