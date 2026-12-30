//! Opt-in HTTP + WebSocket server (`[remote]` in config.toml): the widget's commands and events for a browser.
//! The rules (auth, allowlist, path root) live in `huddle_core::remote`; commands run the same functions the Tauri IPC does.
use super::*;
use axum::{
    body::Bytes,
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, DefaultBodyLimit, Path as UrlPath, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use huddle_core::remote::{self, COMMANDS, PASTE_MAX};
use serde_json::{json, Value};
use tokio::sync::broadcast;

/// The events the app emits that a browser also shows.
const EVENTS: [&str; 6] = ["sessions", "toast", "triage", "usage", "config", "theme"];

#[derive(Clone)]
struct Web {
    app: AppHandle,
    tx: broadcast::Sender<String>,
    /// Served on `local_bind`: no secret, the `Host` must be a loopback name.
    local: bool,
}

pub fn start(app: AppHandle) {
    let r = conf(&app).remote;
    let mut remote_addr = r.enabled.then(|| remote::check_bind(&r.bind, r.force_bind).map_err(|e| eprintln!("huddled: {e}")).ok()).flatten();
    let local_addr = r.local_bind.as_deref().and_then(|b| remote::check_local(b).map_err(|e| eprintln!("huddled: {e}")).ok());
    if remote_addr.is_some() && r.secret.is_empty() {
        let done = remote::new_secret().map_err(|e| e.to_string()).and_then(|s| set_cfg(&app, &[("remote", "secret", format!("\"{s}\""))]));
        match done {
            Ok(()) => eprintln!("huddled: remote: secret generated in {}", config::path()),
            Err(e) => {
                eprintln!("huddled: remote: no secret: {e}");
                remote_addr = None;
            }
        }
    }
    if remote_addr.is_none() && local_addr.is_none() {
        return;
    }
    let (tx, _) = broadcast::channel(64);
    for name in EVENTS {
        let tx = tx.clone();
        app.listen_any(name, move |e| {
            let _ = tx.send(format!(r#"{{"event":"{name}","payload":{}}}"#, e.payload()));
        });
    }
    for (addr, local) in [(remote_addr, false), (local_addr, true)] {
        if let Some(addr) = addr {
            run(addr, Web { app: app.clone(), tx: tx.clone(), local });
        }
    }
}

fn run(addr: std::net::SocketAddr, web: Web) {
    let router = Router::new()
        .route("/api/events", get(events))
        .route("/api/file", get(file))
        .route("/api/term", get(term))
        .route("/api/dictation", get(dictate))
        // a static route wins over /api/{cmd}; its own body limit, bigger than a paste
        .route("/api/save_upload", post(upload).layer(DefaultBodyLimit::max(huddle_core::act::UPLOAD_MAX)))
        .route("/api/push_subscribe", post(push_subscribe))
        .route("/api/{cmd}", post(command))
        .fallback(asset)
        .layer(DefaultBodyLimit::max(PASTE_MAX))
        .layer(middleware::from_fn_with_state(web.clone(), auth))
        .with_state(web);
    tauri::async_runtime::spawn(async move {
        let mut waiting = false;
        let l = loop {
            match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => break l,
                // At boot tailscale0 may not have its IP yet: wait for it instead of giving up (#118).
                Err(e) if e.kind() == std::io::ErrorKind::AddrNotAvailable => {
                    if !waiting {
                        eprintln!("huddled: remote: bind {addr}: {e}; retrying every 5 s");
                        waiting = true;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
                Err(e) => return eprintln!("huddled: remote: bind {addr}: {e}"),
            }
        };
        eprintln!("huddled: remote: listening on {addr}");
        if let Err(e) = axum::serve(l, router).await {
            eprintln!("huddled: remote: {e}");
        }
    });
}

async fn auth(State(w): State<Web>, req: Request, next: Next) -> Response {
    let refused = {
        let h = |n: &str| req.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
        // The local listener has no proxy: a forwarded host there is not trusted.
        let host = if w.local { h("host") } else { h("x-forwarded-host").or_else(|| h("host")) };
        if w.local && !remote::local_host(host.as_deref()) {
            Some((StatusCode::FORBIDDEN, "host refused: open huddled at localhost"))
        } else if !w.local && !remote::authorize(&conf(&w.app).remote, h) {
            Some((StatusCode::UNAUTHORIZED, "unauthorized"))
        } else if !remote::same_origin(h("origin").as_deref(), host.as_deref()) {
            Some((StatusCode::FORBIDDEN, "cross-origin request refused"))
        } else {
            None
        }
    };
    match refused {
        Some(r) => r.into_response(),
        None => next.run(req).await,
    }
}

async fn events(State(w): State<Web>, ws: WebSocketUpgrade) -> Response {
    let rx = w.tx.subscribe();
    ws.on_upgrade(|s| pump(s, rx))
}

async fn pump(mut s: WebSocket, mut rx: broadcast::Receiver<String>) {
    // A ping keeps a quiet socket alive through NATs and proxies with idle timeouts; the browser answers it itself.
    let mut ping = tokio::time::interval(std::time::Duration::from_secs(30));
    // The page says "visible" or "hidden" (document.visibilityState); while any is visible, no Web Push.
    let mut shown = false;
    let flip = |shown: &mut bool, on: bool| {
        if *shown != on {
            *shown = on;
            if on { push::VISIBLE.fetch_add(1, Ordering::Relaxed) } else { push::VISIBLE.fetch_sub(1, Ordering::Relaxed) };
        }
    };
    loop {
        tokio::select! {
            _ = ping.tick() => if s.send(Message::Ping(Default::default())).await.is_err() { break },
            m = rx.recv() => match m {
                Ok(t) => if s.send(Message::Text(t.into())).await.is_err() { break },
                Err(broadcast::error::RecvError::Lagged(_)) => {} // the next sessions event is a full snapshot
                Err(_) => break,
            },
            m = s.recv() => match m {
                Some(Ok(Message::Text(t))) => {
                    let on = t.as_str() == "visible";
                    if on {
                        push::SEEN.store(now(), Ordering::Relaxed);
                    }
                    flip(&mut shown, on);
                }
                Some(Ok(_)) => {}
                _ => break, // closed or broken
            },
        }
    }
    flip(&mut shown, false);
}

/// Keep this device's Web Push subscription; the page's origin becomes the VAPID contact.
async fn push_subscribe(h: HeaderMap, Json(sub): Json<Value>) -> Response {
    let origin = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()).unwrap_or("");
    match push::subscribe(&sub, origin) {
        Ok(()) => Json(Value::Null).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn command(State(w): State<Web>, UrlPath(cmd): UrlPath<String>, h: HeaderMap, body: Bytes) -> Response {
    if !COMMANDS.contains(&cmd.as_str()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let args = if cmd == "save_paste" || body.is_empty() { Value::Null } else { serde_json::from_slice(&body).unwrap_or(Value::Null) };
    let mime = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    match call(w.app, &cmd, args, &body, &mime).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

fn arg<T: serde::de::DeserializeOwned>(a: &Value, k: &str) -> Result<T, String> {
    serde_json::from_value(a.get(k).cloned().unwrap_or(Value::Null)).map_err(|e| format!("{k}: {e}"))
}

fn ok<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

async fn call(app: AppHandle, cmd: &str, a: Value, body: &[u8], mime: &str) -> Result<Value, String> {
    match cmd {
        "say" => ok(say(app, arg(&a, "id")?, arg(&a, "text")?).await?),
        "unqueue" => ok(unqueue(app, arg(&a, "id")?, arg(&a, "index")?, arg(&a, "text")?, arg(&a, "send")?).await?),
        // Under `root` like a download: the diff holds file contents.
        "changes" => {
            let id: String = arg(&a, "id")?;
            repo_in_root(&app, &id).await?;
            ok(changes(app, id).await?)
        }
        // Under `root` too: the web may not act on the other projects' repos.
        "merge_pr" => {
            let id: String = arg(&a, "id")?;
            repo_in_root(&app, &id).await?;
            ok(merge_pr(app, id, arg(&a, "url")?, arg(&a, "sha")?).await?)
        }
        "loose_ends" => {
            let mut l = loose_ends(app.clone(), arg(&a, "repo")?, arg(&a, "fresh")?).await?;
            let repo: String = arg(&a, "repo")?;
            tauri::async_runtime::spawn_blocking(move || {
                let root = conf(&app).remote.root;
                for m in &mut l.merged {
                    if let Err(e) = remote::all_in_root(root.as_deref(), &repo, &m.path) {
                        (m.files, m.kept) = (vec![], Some(e));
                    }
                }
                ok(l)
            }).await.map_err(|e| e.to_string())?
        }
        "clean_merged" => {
            // It deletes: the repo and every folder must be under `root`. `clean` then refuses a path that is not the branch's own.
            let (repo, items): (String, Vec<huddle_core::git::Merged>) = (arg(&a, "repo")?, arg(&a, "items")?);
            let (app2, repo2, paths) = (app.clone(), repo.clone(), items.iter().filter_map(|m| m.path.clone()).collect::<Vec<_>>());
            tauri::async_runtime::spawn_blocking(move || remote::all_in_root(conf(&app2).remote.root.as_deref(), &repo2, &paths)).await.map_err(|e| e.to_string())??;
            ok(clean_merged(app, repo, items).await?)
        }
        "say_all" => say_all(app, arg(&a, "text")?).await,
        "summarize" => ok(summarize(app.state(), app.state(), app.state(), arg(&a, "id")?).await?),
        "digest" => ok(digest(app.state(), app.state(), arg(&a, "ids")?).await?),
        "save_paste" => ok(paste(body, mime)?),
        _ => {
            let cmd = cmd.to_string();
            // new_session and close_session run tmux; the rest is quick, but one path keeps the blocking calls off the server's threads.
            tauri::async_runtime::spawn_blocking(move || blocking(&app, &cmd, &a)).await.map_err(|e| e.to_string())?
        }
    }
}

/// The session's repo must be under `root`; it can start above the session's folder.
async fn repo_in_root(app: &AppHandle, id: &str) -> Result<(), String> {
    let (app, id) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn_blocking(move || {
        remote::in_root(conf(&app).remote.root.as_deref(), &git::top(&find(&app, &id)?.cwd)?).map(drop)
    }).await.map_err(|e| e.to_string())?
}

fn blocking(app: &AppHandle, cmd: &str, a: &Value) -> Result<Value, String> {
    let root = conf(app).remote.root;
    match cmd {
        "get_sessions" => ok(get_sessions(app.state())),
        "slash_commands" => ok(slash_commands(app.clone(), arg(a, "id")?)?),
        "read_paste" => ok(read_paste(arg(a, "path")?)?),
        "get_usage" => ok(get_usage(app.state())),
        "codex_models" => ok(huddle_core::switch::codex_models()),
        "story" => ok(story(app.state(), app.state(), arg(a, "id")?, arg(a, "since")?)),
        "get_theme" => ok(get_theme(app.clone())),
        "get_recent" => ok(get_recent(app.state())),
        "demo_mode" => ok(demo_mode()),
        "get_filter" => ok(get_filter()),
        "set_filter" => {
            set_filter(arg(a, "on")?);
            Ok(Value::Null)
        },
        "answer" => {
            answer(app.clone(), arg(a, "id")?, arg(a, "choice")?);
            Ok(Value::Null)
        },
        "hide_loose" => ok(hide_loose(arg(a, "repo")?, arg(a, "item")?)),
        "recent_dirs" => ok(recent_dirs(app.state())),
        "complete_path" => ok(complete_path(arg(a, "typed")?).into_iter().filter(|p| remote::in_root(root.as_deref(), p).is_ok()).collect::<Vec<_>>()),
        "new_session" => {
            let (dir, resume): (String, Option<String>) = (arg(a, "dir")?, arg(a, "resume")?);
            let agent: Option<String> = arg(a, "agent")?;
            remote::in_root(root.as_deref(), &start_dir(&dir, resume.as_deref(), agent.as_deref()))?; // after resume swaps the dir
            ok(new_session(app.clone(), app.state(), dir, arg(a, "model")?, arg(a, "prompt")?, resume, agent)?)
        }
        "set_model" => ok(switch_session_model(app, &arg::<String>(a, "id")?, arg::<Option<String>>(a, "model")?.as_deref(), arg::<Option<String>>(a, "effort")?.as_deref())?),
        "send_ci" => ok(send_ci(app.clone(), arg(a, "id")?, arg(a, "url")?)?),
        "send_review" => ok(send_review(app.clone(), arg(a, "id")?, arg(a, "url")?, arg(a, "ids")?)?),
        "set_ci_auto" => ok(set_ci_auto(app.clone(), arg(a, "id")?, arg(a, "on")?)?),
        "close_session" => ok(close_session(app.clone(), app.state(), app.state(), arg(a, "id")?)?),
        "home_dir" => ok(home_dir()),
        "broadcast_targets" => ok(broadcast_targets(app.state())),
        "get_instruction" => ok(get_instruction()),
        "push_key" => ok(push::public_key()),
        "push_unsubscribe" => {
            push::unsubscribe(&arg::<String>(a, "endpoint")?);
            Ok(Value::Null)
        }
        "dictation_ready" => ok(app.state::<dictation::Dictation>().page_ready.load(Ordering::Relaxed)),
        "term_enabled" => ok(conf(app).remote.terminal),
        "term_list" | "term_close" | "term_copy" if !conf(app).remote.terminal => Err("remote.terminal is off".into()),
        // Tabs are the tmux sessions with our prefix: they outlive the page, so a reload finds them again.
        "term_list" => ok(act::tmux(&["list-sessions", "-F", "#{session_name}"]).unwrap_or_default().lines().filter_map(|l| l.strip_prefix(remote::TERM_PREFIX)).map(str::to_string).collect::<Vec<_>>()),
        "term_close" => ok(act::tmux(&["kill-session", "-t", &format!("={}", remote::term_name(&arg::<String>(a, "name")?)?)]).map(|_| ())?),
        // The tab's text for the clipboard: its scrollback (TERM_COPY lines) and screen, wrapped lines joined, trailing blanks dropped.
        "term_copy" => {
            let out = act::tmux(&["capture-pane", "-p", "-J", "-S", TERM_COPY, "-t", &format!("={}:", remote::term_name(&arg::<String>(a, "name")?)?)])?;
            ok(out.trim_end().to_string())
        }
        "set_draft" => ok(set_draft(app.clone(), arg(a, "id")?, arg(a, "field")?, arg(a, "text")?)?),
        "set_instruction" => ok(set_instruction(arg(a, "text")?)?),
        _ => Err(format!("{cmd}: not wired")),
    }
}

/// Any file from the web page, saved under its name (header `x-name`, URI-encoded); answers its path on the PC.
async fn upload(h: HeaderMap, body: Bytes) -> Response {
    let name = h.get("x-name").and_then(|v| v.to_str().ok()).map(|n| percent_decode(n)).unwrap_or_default();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let base = env::var("XDG_CACHE_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.cache", env::var("HOME").unwrap_or_default()));
        huddle_core::act::save_upload(&Path::new(&base).join("agent-huddle/upload"), &name, &body).map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    match saved {
        Ok(p) => Json(p).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

/// `encodeURIComponent` undone; invalid UTF-8 is replaced, never refused (it is only a file name).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(v)) => (out.push(v), i += 3),
            (c, _) => (out.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(serde::Deserialize)]
struct FileQuery {
    id: String,
    path: String,
}

/// A file under `remote.root` as a download. Always an attachment and sandboxed: an agent-written .html or .svg
/// shown inline would run on this origin, with the user's sign-in, and could call /api/say.
async fn file(State(w): State<Web>, Query(q): Query<FileQuery>) -> Response {
    let got = tauri::async_runtime::spawn_blocking(move || {
        let cwd = find(&w.app, &q.id)?.cwd;
        let f = remote::download_path(conf(&w.app).remote.root.as_deref(), &cwd, &q.path)?;
        // shortcut: read whole into memory (capped), stream it if big downloads become common.
        if f.metadata().map_err(|e| e.to_string())?.len() > remote::DOWNLOAD_MAX {
            return Err(format!("{}: over {} MB", q.path, remote::DOWNLOAD_MAX >> 20));
        }
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok((name, std::fs::read(&f).map_err(|e| e.to_string())?))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    match got {
        Ok((name, bytes)) => {
            // RFC 5987: any byte outside the safe set is %-encoded, so quotes or non-ASCII cannot break the header.
            let enc: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"._-".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            let h = [
                (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{enc}")),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
                (header::CONTENT_SECURITY_POLICY, "sandbox".into()),
                (header::CACHE_CONTROL, "no-store".into()),
            ];
            (StatusCode::OK, h, bytes).into_response()
        }
        Err(e) => (StatusCode::NOT_FOUND, e).into_response(),
    }
}

#[derive(serde::Deserialize)]
struct DictateQuery {
    id: String,
    rate: u32,
}

/// The most sound in one frame; the page sends a tenth of a second at a time, under 10 KB.
const SOUND_MAX: usize = 16 * 1024;

/// One dictation recording: binary frames of the page's sound come in, the words go out on this socket and nowhere else.
/// The auth layer ran before; nothing has started yet when a request is refused here.
async fn dictate(State(w): State<Web>, Query(q): Query<DictateQuery>, h: HeaderMap, ws: WebSocketUpgrade) -> Response {
    // The auth layer lets a request without Origin through, for curl. A browser always sends one here.
    if !h.contains_key(header::ORIGIN) {
        return (StatusCode::FORBIDDEN, "no Origin").into_response();
    }
    if !(8000..=48000).contains(&q.rate) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if !w.app.state::<dictation::Dictation>().page_ready.load(Ordering::Relaxed) || (!q.id.is_empty() && find(&w.app, &q.id).is_err()) { // "": the New session form
        return StatusCode::NOT_FOUND.into_response();
    }
    ws.max_message_size(SOUND_MAX).max_frame_size(SOUND_MAX).on_upgrade(move |s| record(s, w.app, q.rate))
}

async fn record(mut s: WebSocket, app: AppHandle, rate: u32) {
    use std::sync::mpsc::{sync_channel, TrySendError};
    use std::time::Duration;
    let one = app.state::<dictation::Dictation>().page.clone();
    // The wait is for the page's own last recording, which may still be closing. A browser shows no body of a refused upgrade: say it here.
    let Ok(Ok(turn)) = tokio::time::timeout(Duration::from_secs(3), one.acquire_owned()).await else {
        let _ = s.send(Message::Text(json!({ "error": "Another device is dictating: only one can at a time" }).to_string().into())).await;
        return;
    };
    let (sound, rx) = sync_channel(128); // full: a page that sends faster than it can talk
    let (say, mut said) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        dictation::page(&app, rate, rx, say);
        drop(turn);
    });
    loop {
        tokio::select! {
            m = said.recv() => {
                let Some(m) = m else { break };
                let sent = tokio::time::timeout(Duration::from_secs(5), s.send(Message::Text(m.to_string().into()))).await;
                if !matches!(sent, Ok(Ok(()))) { break }
            }
            m = s.recv() => {
                let m = match m {
                    Some(Ok(Message::Binary(b))) if b.len() % 2 == 0 => Some(b.to_vec()),
                    Some(Ok(Message::Text(t))) if t.as_str() == "stop" => None,
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    _ => break, // closed, broken, or not our page
                };
                if let Err(TrySendError::Full(_)) = sound.try_send(m) { break }
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct TermQuery {
    name: String,
    id: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

const TERM_COPY: &str = "-1000";

/// A shell on the PC for the web terminal: a PTY running `tmux new-session -A`, so a dropped socket or a sleeping
/// phone leaves the shell alive and the next connect re-attaches. Binary frames carry the bytes both ways;
/// a text frame `{"cols":…,"rows":…}` resizes. Off unless `remote.terminal`; the auth layer has checked the origin.
async fn term(State(w): State<Web>, Query(q): Query<TermQuery>, ws: WebSocketUpgrade) -> Response {
    let r = conf(&w.app).remote;
    if !r.terminal {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(name) = remote::term_name(&q.name) else { return StatusCode::BAD_REQUEST.into_response() };
    let home = env::var("HOME").unwrap_or_default();
    // The session's folder, else the root, else home: only where a new tab starts, the shell can go anywhere after.
    let cwd = q.id.and_then(|id| find(&w.app, &id).ok()).map(|x| x.cwd).or(r.root.map(|x| huddle_core::launch::expand(&x))).filter(|d| Path::new(d).is_dir()).unwrap_or(home);
    let size = portable_pty::PtySize { cols: q.cols.unwrap_or(80).max(10), rows: q.rows.unwrap_or(24).max(4), pixel_width: 0, pixel_height: 0 };
    ws.on_upgrade(move |s| async move {
        if let Err(e) = shell(s, name, cwd, size).await {
            eprintln!("huddled: remote: terminal: {e}");
        }
    })
}

async fn shell(mut s: WebSocket, name: String, cwd: String, size: portable_pty::PtySize) -> Result<(), String> {
    use portable_pty::{native_pty_system, CommandBuilder};
    let pair = native_pty_system().openpty(size).map_err(|e| e.to_string())?;
    let tmux = act::detached("tmux");
    let mut cmd = CommandBuilder::new(tmux.get_program());
    cmd.args(tmux.get_args());
    cmd.args(["new-session", "-A", "-s", &name, "-c", &cwd, ";", "set-option", "status", "off"]);
    cmd.cwd(&cwd);
    cmd.env("TERM", "xterm-256color");
    // Same PATH as launch.rs gives tmux: this may start the tmux server that agent sessions later run in.
    cmd.env("PATH", format!("{}:{}/.local/bin", env::var("PATH").unwrap_or_default(), env::var("HOME").unwrap_or_default()));
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let mut writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    // PTY reads block: a thread feeds the socket through a channel; it ends when the PTY closes.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    std::thread::spawn(move || {
        let mut buf = [0u8; 16384];
        while let Ok(n) = std::io::Read::read(&mut reader, &mut buf) {
            if n == 0 || tx.blocking_send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(b) => if s.send(Message::Binary(b.into())).await.is_err() { break },
                None => { let _ = s.send(Message::Close(None)).await; break } // the shell exited
            },
            m = s.recv() => match m {
                Some(Ok(Message::Binary(b))) => if std::io::Write::write_all(&mut writer, &b).is_err() { break },
                Some(Ok(Message::Text(t))) => if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    let n = |k: &str| v.get(k).and_then(Value::as_u64).map(|x| x.clamp(4, 1000) as u16);
                    if let (Some(cols), Some(rows)) = (n("cols"), n("rows")) {
                        let _ = pair.master.resize(portable_pty::PtySize { cols, rows, pixel_width: 0, pixel_height: 0 });
                    }
                },
                Some(Ok(_)) => {}
                _ => break,
            },
        }
    }
    let _ = child.kill(); // only this tmux client: the session (the tab) lives on
    let _ = child.wait();
    Ok(())
}

/// The embedded frontend; unknown paths get index.html so the app can route. Not under assets/: a page from before an
/// update asks for scripts that are gone, and sw.js would keep the page under the script's name.
async fn asset(State(w): State<Web>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let r = w.app.asset_resolver();
    let Some(a) = r.get(path.into()).or_else(|| r.get("index.html".into())) else { return StatusCode::NOT_FOUND.into_response() };
    if path.starts_with("assets/") && a.mime_type == "text/html" {
        return StatusCode::NOT_FOUND.into_response(); // the resolver itself falls back to index.html
    }
    let fresh = matches!(path, "index.html" | "sw.js");
    let mime = if path.ends_with(".webmanifest") { "application/manifest+json".into() } else { a.mime_type }; // the resolver does not know the extension
    let mut res = (StatusCode::OK, [(header::CONTENT_TYPE, mime)], a.bytes).into_response();
    if fresh {
        res.headers_mut().insert(header::CACHE_CONTROL, "no-cache".parse().unwrap());
    }
    res
}
