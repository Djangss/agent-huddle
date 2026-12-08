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
}

pub fn start(app: AppHandle) {
    let r = conf(&app).remote;
    if !r.enabled {
        return;
    }
    let addr = match remote::check_bind(&r.bind, r.force_bind) {
        Ok(a) => a,
        Err(e) => return eprintln!("huddled: {e}"),
    };
    if r.secret.is_empty() {
        let done = remote::new_secret().map_err(|e| e.to_string()).and_then(|s| set_cfg(&app, &[("remote", "secret", format!("\"{s}\""))]));
        if let Err(e) = done {
            return eprintln!("huddled: remote: no secret: {e}");
        }
        eprintln!("huddled: remote: secret generated in {}", config::path());
    }
    let (tx, _) = broadcast::channel(64);
    for name in EVENTS {
        let tx = tx.clone();
        app.listen_any(name, move |e| {
            let _ = tx.send(format!(r#"{{"event":"{name}","payload":{}}}"#, e.payload()));
        });
    }
    let web = Web { app, tx };
    let router = Router::new()
        .route("/api/events", get(events))
        .route("/api/file", get(file))
        // a static route wins over /api/{cmd}; its own body limit, bigger than a paste
        .route("/api/save_upload", post(upload).layer(DefaultBodyLimit::max(huddle_core::act::UPLOAD_MAX)))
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
        if !remote::authorize(&conf(&w.app).remote, h) {
            Some((StatusCode::UNAUTHORIZED, "unauthorized"))
        } else if !remote::same_origin(h("origin").as_deref(), h("x-forwarded-host").or_else(|| h("host")).as_deref()) {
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
    loop {
        tokio::select! {
            m = rx.recv() => match m {
                Ok(t) => if s.send(Message::Text(t.into())).await.is_err() { break },
                Err(broadcast::error::RecvError::Lagged(_)) => {} // the next sessions event is a full snapshot
                Err(_) => break,
            },
            m = s.recv() => if !matches!(m, Some(Ok(_))) { break }, // closed or broken; client frames are ignored
        }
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

fn blocking(app: &AppHandle, cmd: &str, a: &Value) -> Result<Value, String> {
    let root = conf(app).remote.root;
    match cmd {
        "get_sessions" => ok(get_sessions(app.state())),
        "get_usage" => ok(get_usage(app.state())),
        "get_theme" => ok(get_theme(app.clone())),
        "get_recent" => ok(get_recent(app.state())),
        "demo_mode" => ok(demo_mode()),
        "get_filter" => ok(get_filter()),
        "set_filter" => {
            set_filter(arg(a, "on")?);
            Ok(Value::Null)
        },
        "get_flag" => ok(get_flag(arg(a, "name")?)),
        "set_flag" => {
            set_flag(arg(a, "name")?, arg(a, "on")?);
            Ok(Value::Null)
        },
        "answer" => {
            answer(app.clone(), arg(a, "id")?, arg(a, "choice")?);
            Ok(Value::Null)
        },
        "recent_dirs" => ok(recent_dirs(app.state())),
        "complete_path" => ok(complete_path(arg(a, "typed")?).into_iter().filter(|p| remote::in_root(root.as_deref(), p).is_ok()).collect::<Vec<_>>()),
        "new_session" => {
            let (dir, resume): (String, Option<String>) = (arg(a, "dir")?, arg(a, "resume")?);
            remote::in_root(root.as_deref(), &start_dir(&dir, resume.as_deref()))?; // after resume swaps the dir
            ok(new_session(app.clone(), app.state(), dir, arg(a, "model")?, arg(a, "prompt")?, resume)?)
        }
        "close_session" => ok(close_session(app.clone(), app.state(), app.state(), arg(a, "id")?)?),
        "home_dir" => ok(home_dir()),
        "broadcast_targets" => ok(broadcast_targets(app.state())),
        "get_instruction" => ok(get_instruction()),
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

/// The embedded frontend; unknown paths get index.html so the app can route.
async fn asset(State(w): State<Web>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let r = w.app.asset_resolver();
    let Some(a) = r.get(path.into()).or_else(|| r.get("index.html".into())) else { return StatusCode::NOT_FOUND.into_response() };
    let fresh = matches!(path, "index.html" | "sw.js");
    let mime = if path.ends_with(".webmanifest") { "application/manifest+json".into() } else { a.mime_type }; // the resolver does not know the extension
    let mut res = (StatusCode::OK, [(header::CONTENT_TYPE, mime)], a.bytes).into_response();
    if fresh {
        res.headers_mut().insert(header::CACHE_CONTROL, "no-cache".parse().unwrap());
    }
    res
}
