use huddle_core::{apply, prune, Session};
use std::io::{BufRead, BufReader};
use std::os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}};
use std::sync::{Arc, Mutex};
use std::{env, fs, path::PathBuf, thread, time::Duration};
use tauri::{AppHandle, Emitter};

type Shared = Arc<Mutex<Vec<Session>>>;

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

fn serve(app: AppHandle, shared: Shared, listener: UnixListener) {
    for conn in listener.incoming().flatten() {
        let (app, shared) = (app.clone(), shared.clone());
        thread::spawn(move || {
            for line in BufReader::new(conn).lines().map_while(Result::ok) {
                let Ok(ev) = serde_json::from_str(&line) else { continue };
                let mut s = shared.lock().unwrap();
                apply(&mut s, &ev, now());
                persist_and_emit(&app, &s);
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

    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![get_sessions])
        .setup(move |app| {
            let h = app.handle().clone();
            let (h2, s2) = (h.clone(), shared.clone());
            thread::spawn(move || serve(h2, s2, listener));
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
