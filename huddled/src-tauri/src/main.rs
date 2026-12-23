use huddle_core::act::{self, Game, Target};
use huddle_core::demo;
use huddle_core::git;
use huddle_core::keys;
use huddle_core::config::{self, clamp_size, Config, Size};
use huddle_core::launch;
use huddle_core::pr;
use huddle_core::story::{self, Stories};
use huddle_core::summarize::{self, Cache};
use huddle_core::voice::{self, agents_path, Voices};
use huddle_core::{push_recent, write_atomic, add_placeholder, apply, apply_codex_tail, apply_statusline, Usage, PLACEHOLDER, clear_pending, end_session, holds, prune, set_git, set_refs, set_usage, tail_codex_model, tail_effort, tail_usage, tail_version, newer_than_checked, tick, Session, State};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::{env, fs, path::{Path, PathBuf}, thread, time::Duration};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Listener, LogicalSize, Manager, WindowEvent};

mod dictation;
mod push;
mod web;

type Shared = Arc<Mutex<Vec<Session>>>;
/// Account-wide limits from the status line (latest event wins; not persisted: unknown until the next one).
type UsageState = Arc<Mutex<Usage>>;
type Summaries = Arc<Mutex<Cache>>;
/// Blocked PermissionRequest hooks: session id -> (request_id, connection awaiting one reply line).
type Waiting = Arc<Mutex<HashMap<String, (String, UnixStream)>>>;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn state_file() -> PathBuf {
    let home = env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", env::var("HOME").unwrap_or_default()));
    PathBuf::from(home).join("agent-huddle/state.json")
}

/// Ended sessions for the Recent list, newest first (persisted in the state dir as `recent.json`).
struct Recents(Mutex<Vec<Session>>);

fn projects_dir() -> PathBuf {
    PathBuf::from(env::var("HOME").unwrap_or_default()).join(".claude/projects")
}

fn recent_file() -> PathBuf {
    state_file().with_file_name("recent.json")
}

/// Remember a session that just ended. Skips what cannot be resumed: no transcript, voice agents, launcher placeholders.
fn record_ended(app: &AppHandle, x: Session) {
    if x.transcript.is_none() || x.voice.is_some() || x.id.starts_with(PLACEHOLDER) {
        return;
    }
    let r = app.state::<Recents>();
    let mut l = r.0.lock().unwrap();
    push_recent(&mut l, x, now());
    write_atomic(&recent_file(), &serde_json::to_vec(&*l).unwrap_or_default());
}

/// The live settings: config.toml parsed, replaced whenever the panel, the tray or a shortcut writes it.
struct Live(Mutex<Config>);

fn conf(app: &AppHandle) -> Config {
    app.state::<Live>().0.lock().unwrap().clone()
}

/// Write config.toml atomically (creating it when missing). The temp file and rename keep a crash from truncating the user's file.
fn write_config(text: &str) -> std::io::Result<()> {
    let p = PathBuf::from(config::path());
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?; // may hold [remote] secret
    fs::rename(tmp, p)
}

/// Set keys in config.toml, re-read it into the live config and tell the UI and the tray. Edits are (table, key, TOML value).
fn set_cfg(app: &AppHandle, edits: &[(&str, &str, String)]) -> Result<(), String> {
    static LOCK: Mutex<()> = Mutex::new(()); // the drag debounce thread and the UI can write at once
    let _g = LOCK.lock().unwrap();
    let mut text = fs::read_to_string(config::path()).unwrap_or_default();
    for (t, k, v) in edits {
        // an empty value removes the key
        text = if v.is_empty() { config::remove_value(&text, t, k) } else { config::set_value(&text, t, k, v) };
    }
    write_config(&text).map_err(|e| format!("config.toml: {e}"))?;
    let (c, warnings) = config::load();
    for w in warnings {
        eprintln!("huddled: {w}");
    }
    *app.state::<Live>().0.lock().unwrap() = c.clone();
    let _ = app.emit("config", settings(&c));
    let _ = app.emit("muted", !c.sound);
    let _ = app.emit("theme", c.theme);
    Ok(())
}

fn settings(c: &Config) -> serde_json::Value {
    serde_json::json!({ "size": c.size.name(), "scale": c.scale, "sound": c.sound, "sound_volume": (c.sound_volume as f64 * 100.0).round() / 100.0, "width": c.width, "height": c.height, "permission_timeout_secs": c.permission_timeout_secs, "question_timeout_secs": c.question_timeout_secs, "auto_summary": c.auto_summary, "game_mode": c.game_mode, "always_on_top": c.always_on_top, "accent": c.theme.accent, "sound_attention": c.sound_attention, "sound_done": c.sound_done, "web_url": huddle_core::remote::local_url(c.remote.local_bind.as_deref()) })
}

#[tauri::command]
fn get_settings(app: AppHandle) -> serde_json::Value {
    settings(&conf(&app))
}

/// Apply `always_on_top` and `game_mode`. X11 takes "on top" from the window itself, KDE Wayland from the KWin script.
fn window_options(app: &AppHandle) {
    let c = conf(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(c.always_on_top);
    }
    std::thread::spawn(move || act::kwin_options(c.game_mode, c.always_on_top));
}

/// One settings-panel edit: validate, write, apply at once.
#[tauri::command]
fn set_setting(app: AppHandle, key: String, value: String) -> Result<(), String> {
    let (t, k, v) = config::setting(&key, &value).ok_or_else(|| format!("bad value for {key}"))?;
    set_cfg(&app, &[(t, k, v)])?;
    if ["size", "scale", "width", "height"].contains(&key.as_str()) {
        let c = conf(&app);
        show_size(&app, c.size, clamp_size((c.width, c.height)));
    }
    if ["game_mode", "always_on_top"].contains(&key.as_str()) {
        window_options(&app);
    }
    Ok(())
}

/// The sounds the panel offers: (name, path).
#[tauri::command]
fn list_sounds() -> Vec<(String, String)> {
    config::list_sounds(&config::sound_dirs())
}

/// Choose the attention or done sound; no path = default (key removed). The path must be one `list_sounds` offers.
#[tauri::command]
fn set_sound(app: AppHandle, attention: bool, path: Option<String>) -> Result<(), String> {
    let v = match path {
        Some(p) => format!("{:?}", config::sound_in(&config::sound_dirs(), &p).ok_or("not an allowed sound")?.to_string_lossy()),
        None => String::new(),
    };
    set_cfg(&app, &[("", if attention { "sound_attention" } else { "sound_done" }, v)])
}

/// Preview an allowed sound at the configured volume (plays even when sound is off: the user asked for it).
#[tauri::command]
fn preview_sound(app: AppHandle, path: String) -> Result<(), String> {
    play_file(&config::sound_in(&config::sound_dirs(), &path).ok_or("not an allowed sound")?.to_string_lossy(), conf(&app).sound_volume);
    Ok(())
}

/// Open config.toml in the default editor, creating it first when missing.
#[tauri::command]
fn open_config() -> Result<(), String> {
    let p = config::path();
    if !Path::new(&p).exists() {
        write_config("").map_err(|e| e.to_string())?;
    }
    xdg_open(&p)
}

fn set_mute(app: &AppHandle, on: bool) {
    let _ = set_cfg(app, &[("", "sound", (!on).to_string())]);
}

/// Widget size now: (preset, custom dims, logical window dims, when we last set it). Only the window code reads it.
struct Cur(Mutex<(Size, (f64, f64), (f64, f64), std::time::Instant)>);

/// Move the window to the size, zoom it, tell the UI (density) and the tray (checks). Persisting is the caller's job.
fn show_size(app: &AppHandle, z: Size, custom: (f64, f64)) {
    let Some(w) = app.get_webview_window("main") else { return };
    let screen_h = w.current_monitor().ok().flatten().map_or(900.0, |m| m.size().height as f64 / m.scale_factor());
    let d = z.dims(custom, screen_h);
    *app.state::<Cur>().0.lock().unwrap() = (z, custom, d, std::time::Instant::now());
    let _ = app.emit("size", z.name());
    let _ = w.set_size(LogicalSize::new(d.0, d.1));
    let _ = w.set_zoom(conf(app).scale * z.zoom());
}

/// Pick a preset (the tray, Ctrl+= / Ctrl+-): persist `size` and show it. `Custom` uses the width and height in config.toml.
fn apply_size(app: &AppHandle, z: Size) {
    let _ = set_cfg(app, &[("", "size", format!("\"{}\"", z.name()))]);
    let c = conf(app);
    show_size(app, z, clamp_size((c.width, c.height)));
}

/// Move any `size` / `muted` state files of older versions into config.toml, then delete them.
fn migrate_state() {
    let dir = state_file().with_file_name("");
    let (size_f, mute_f) = (dir.join("size"), dir.join("muted"));
    let mut text = fs::read_to_string(config::path()).unwrap_or_default();
    let old = text.clone();
    if let Some((z, w, h)) = fs::read_to_string(&size_f).ok().and_then(|t| {
        let mut p = t.split_whitespace();
        Some((Size::parse(p.next()?)?, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
    }) {
        let (w, h) = clamp_size((w, h));
        for (k, v) in [("size", format!("\"{}\"", z.name())), ("width", w.to_string()), ("height", h.to_string())] {
            text = config::set_value(&text, "", k, &v);
        }
    }
    if mute_f.exists() {
        text = config::set_value(&text, "", "sound", "false");
    }
    if text != old && write_config(&text).is_err() {
        return; // keep the old files: nothing is lost, the next start retries
    }
    let _ = fs::remove_file(size_f);
    let _ = fs::remove_file(mute_f);
}

/// Only this rectangle (CSS px from the page) takes clicks; the transparent rest of the window passes them through.
#[tauri::command]
fn set_hit_area(app: AppHandle, x: f64, y: f64, w: f64, h: f64, vw: f64) {
    use gtk::prelude::WidgetExt;
    let Some(win) = app.get_webview_window("main") else { return };
    // Window px per page px, measured (window width / page innerWidth) rather than guessed from the zoom settings:
    // the window can be wider than config says (window rules, XWayland), and then the guess left buttons unclickable.
    let (Ok(size), Ok(sf)) = (win.inner_size(), win.scale_factor()) else { return };
    if vw <= 0.0 {
        return;
    }
    let z = size.width as f64 / sf / vw;
    let (x0, y0) = ((x * z).floor() as i32, (y * z).floor() as i32);
    let (x1, y1) = (((x + w) * z).ceil() as i32, ((y + h) * z).ceil() as i32);
    if x1 - x0 < 20 || y1 - y0 < 20 {
        return; // never leave a sliver that would make the widget unclickable
    }
    let w2 = win.clone();
    let _ = win.run_on_main_thread(move || {
        if let Ok(g) = w2.gtk_window() {
            g.input_shape_combine_region(Some(&gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(x0, y0, x1 - x0, y1 - y0))));
        }
    });
}

#[tauri::command]
fn get_size(cur: tauri::State<Cur>) -> &'static str {
    cur.0.lock().unwrap().0.name()
}

/// Ctrl+= / Ctrl+-: next preset up or down.
#[tauri::command]
fn size_step(app: AppHandle, d: i32) {
    let (z, ..) = *app.state::<Cur>().0.lock().unwrap();
    apply_size(&app, z.step(d));
}

fn filter_file() -> PathBuf {
    state_file().with_file_name("needs_only")
}

/// "Needs me" header filter, persisted like mute: the existence of a file in the state dir.
#[tauri::command]
fn get_filter() -> bool {
    filter_file().exists()
}

#[tauri::command]
fn set_filter(on: bool) {
    if on {
        if let Some(d) = filter_file().parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::write(filter_file(), "");
    } else {
        let _ = fs::remove_file(filter_file());
    }
}

/// One notice per new Claude Code version: the last version announced is kept in the state dir (`claude_notice`), so a restart does not repeat it.
fn check_version(app: &AppHandle, v: &str) {
    let f = flag_file("claude_notice");
    if !newer_than_checked(v) || fs::read_to_string(&f).is_ok_and(|t| t.trim() == v) {
        return;
    }
    write_atomic(&f, v.as_bytes());
    let msg = format!("Claude Code {v} is newer than the version Agent Huddle was checked on; if something looks off, run the huddle-verify-hooks check.");
    notify("Agent Huddle", &msg); // the 3 s toast is easy to miss, and invisible while the widget is hidden
    let _ = app.emit("toast", msg);
}

fn flag_file(name: &str) -> PathBuf {
    state_file().with_file_name(name)
}

/// UI flags persisted like mute: the existence of a file in the state dir. Only known names.
const FLAGS: [&str; 1] = ["voice_collapsed"];

#[tauri::command]
fn get_flag(name: String) -> bool {
    FLAGS.contains(&name.as_str()) && flag_file(&name).exists()
}

#[tauri::command]
fn set_flag(name: String, on: bool) {
    if !FLAGS.contains(&name.as_str()) {
        return;
    }
    if on {
        if let Some(d) = flag_file(&name).parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::write(flag_file(&name), "");
    } else {
        let _ = fs::remove_file(flag_file(&name));
    }
}

/// Open web links from messages and chips in the default browser.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("only HTTP and HTTPS links".into());
    }
    xdg_open(&url)
}

fn xdg_open(arg: &str) -> Result<(), String> {
    let mut c = Command::new("xdg-open").arg(arg).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    thread::spawn(move || drop(c.wait()));
    Ok(())
}

#[tauri::command]
fn get_muted(app: AppHandle) -> bool {
    !conf(&app).sound
}

#[tauri::command]
fn toggle_mute(app: AppHandle) {
    set_mute(&app, conf(&app).sound);
}

#[tauri::command]
fn get_theme(app: AppHandle) -> config::Theme {
    conf(&app).theme
}

/// Play the configured file, else the bundled thock (`make install` puts it in the data dir), else a freedesktop theme sound,
/// through whichever player exists. Fire and forget.
fn play(app: &AppHandle, attention: bool) {
    let cfg = conf(app);
    if !cfg.sound {
        return;
    }
    let custom = if attention { &cfg.sound_attention } else { &cfg.sound_done };
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env::var("HOME").unwrap_or_default()).join(".local/share"));
    let thock = data.join("agent-huddle/sounds/thock.oga");
    let f = custom.clone().unwrap_or_else(|| match thock.is_file() {
        true => thock.to_string_lossy().into(),
        false => format!("/usr/share/sounds/freedesktop/stereo/{}.oga", if attention { "message-new-instant" } else { "complete" }),
    });
    play_file(&f, cfg.sound_volume);
}

fn play_file(f: &str, volume: f32) {
    for player in ["pw-play", "paplay", "canberra-gtk-play"] {
        let mut c = Command::new(player);
        match player {
            "pw-play" => { c.arg(format!("--volume={}", volume)); }
            "paplay" => { c.arg(format!("--volume={}", (volume * 65536.0) as u32)); }
            _ => { c.arg("-f"); }
        }
        if let Ok(mut child) = c.arg(f).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            thread::spawn(move || drop(child.wait())); // reap: no <defunct> children
            return;
        }
    }
}

/// One desktop notification; the child is reaped so no <defunct> is left behind.
fn notify(title: &str, body: &str) {
    if let Ok(mut c) = Command::new("notify-send").args(["-a", "Agent Huddle", title, body]).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        thread::spawn(move || drop(c.wait()));
    }
}

/// Game mode: true when sound and notify-send must stay silent (a fullscreen window is focused).
/// Also sends the single catch-up notice once the game is left. `fires`: something wants to make noise now.
fn silenced(app: &AppHandle, shared: &Shared, fires: bool) -> bool {
    if !conf(app).game_mode {
        return false;
    }
    let needs = shared.lock().unwrap().iter().filter(|x| x.need_key().is_some()).count();
    let (silent, catch) = app.state::<Mutex<Game>>().lock().unwrap().step(now(), fires, needs, || act::fullscreen_active().is_some_and(|g| g.0));
    if let Some(n) = catch {
        notify("Agent Huddle", &format!("{n} session{} need{} you", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" }));
    }
    silent
}

/// Show or hide the widget and tell the UI, which freezes its animations while hidden.
/// Only the tray and the close button call this: the daemon must never show or focus the window on events
/// (it would steal focus from a fullscreen game; the KWin game-mode script minimizes it there).
fn set_shown(app: &AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = if on { w.show() } else { w.hide() };
    }
    let _ = app.emit("shown", on);
}

/// (identity of the top needs-you tag, just finished): a change of the first is a new request.
fn mark(s: &Session) -> (Option<String>, bool) {
    (s.hook_need(), s.state == State::Done)
}

fn persist_and_emit(app: &AppHandle, sessions: &[Session]) {
    write_atomic(&state_file(), &serde_json::to_vec(sessions).unwrap_or_default());
    let _ = app.emit("sessions", sessions);
}

#[tauri::command]
fn get_usage(u: tauri::State<UsageState>) -> Usage {
    *u.lock().unwrap()
}

#[tauri::command]
fn get_sessions(s: tauri::State<Shared>) -> Vec<Session> {
    s.lock().unwrap().clone()
}

/// Drop the session's blocked hook, if any. It sees EOF and falls back to the terminal prompt.
fn drop_waiting(w: &Waiting, id: &str) -> Option<UnixStream> {
    w.lock().unwrap().remove(id).map(|(_, c)| c)
}

/// Let a held hook go with no decision. The line matters: a bare EOF tells the hook the daemon died, and it would retry.
fn release(mut c: UnixStream) {
    let _ = writeln!(c);
    let _ = c.shutdown(Shutdown::Both);
}

/// Send the hook its reply line and clear the card's dialog. "always" needs a rule the card offered.
fn reply_to(app: &AppHandle, id: &str, choice: &str) {
    let shared = app.state::<Shared>();
    if id.starts_with(PLACEHOLDER) {
        return trust_reply(app, &shared, id, choice);
    }
    if choice == "always" && !shared.lock().unwrap().iter().any(|x| x.id == id && x.pending.as_ref().is_some_and(|p| p.rule.is_some())) {
        return;
    }
    if let Some(mut c) = drop_waiting(&app.state::<Waiting>(), id) {
        let _ = writeln!(c, "{choice}");
        let _ = c.shutdown(Shutdown::Both);
    }
    let mut s = shared.lock().unwrap();
    clear_pending(&mut s, id);
    persist_and_emit(app, &s);
}

/// Codex may emit nothing until the first prompt. Watch startup and any visible
/// trust dialog, including answers made directly in the terminal.
fn watch_codex_trust(app: AppHandle, id: String, pane: String) {
    thread::spawn(move || {
        let shared = app.state::<Shared>();
        let mut seen = false;
        for attempt in 0.. {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(if seen { 500 } else { 250 }));
            }
            let Ok(screen) = act::tmux(&["capture-pane", "-p", "-t", &pane]) else { break };
            let visible = launch::codex_trust_dialog(&screen);
            let mut s = shared.lock().unwrap();
            let Some(card) = s.iter_mut().find(|x| x.id == id && x.tmux_pane.as_ref() == Some(&pane)) else { break };
            // A widget answer may have cleared the request while capture-pane was running.
            if seen && card.pending.is_none() { break }
            if huddle_core::sync_codex_trust(card, visible) {
                persist_and_emit(&app, &s);
            }
            if !visible && (seen || attempt >= 39) { break }
            seen = visible;
        }
    });
}

/// A launcher placeholder's trust dialog: type the answer into its pane, only if the dialog is on screen.
/// Denied: the agent exits, so the card goes.
fn trust_reply(app: &AppHandle, shared: &Shared, id: &str, choice: &str) {
    let pane = shared.lock().unwrap().iter().find(|x| x.id == id).and_then(|x| x.tmux_pane.clone());
    let keys = pane.as_deref().and_then(|p| launch::trust_keys(&act::tmux(&["capture-pane", "-p", "-t", p]).ok()?, choice).map(|k| (p, k)));
    let sent = keys.is_some_and(|(p, k)| act::tmux(&[&["send-keys", "-t", p][..], k].concat()).is_ok());
    let mut s = shared.lock().unwrap();
    if sent && choice == "deny" {
        s.retain(|x| x.id != id);
    } else {
        clear_pending(&mut s, id);
    }
    persist_and_emit(app, &s);
}

#[tauri::command]
fn answer(app: AppHandle, id: String, choice: String) {
    reply_to(&app, &id, &choice);
}

/// Risky Allow by shortcut: (card, ms of the first press).
struct Armed(Mutex<Option<(String, u64)>>);

/// Global shortcut (see `huddle_core::keys`): act on the oldest needs-you card, then toast which session was answered.
fn shortcut(app: &AppHandle, action: &str) {
    let Some(x) = keys::oldest_need(&app.state::<Shared>().lock().unwrap()).cloned() else { return };
    if action == "triage" {
        // The widget needs focus to read the keys; an explicit press is the one time the daemon asks for it.
        if let Some(w) = app.get_webview_window("main").filter(|w| w.is_visible().unwrap_or(false)) {
            let _ = w.set_focus();
        }
        let _ = app.emit("triage", ());
        return;
    }
    let t = x.title();
    let msg = if action == "jump" {
        jump_to(&x).map(|_| format!("Jumped to {t}"))
    } else if let Some(p) = x.pending.as_ref().filter(|p| p.questions.is_none()) {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        if action == "allow" && p.kind == "risky" && !keys::double_press(&mut app.state::<Armed>().0.lock().unwrap(), &x.id, ms) {
            Ok(format!("Risky: press again within 2 s to allow {t}"))
        } else {
            reply_to(app, &x.id, if action == "allow" { "allow" } else if p.kind == "plan" { "keep" } else { "deny" });
            Ok(format!("{} {t}", if action == "allow" { "Allowed" } else { "Denied" }))
        }
    } else {
        Err(format!("{t} needs an answer in its card"))
    };
    let msg = msg.unwrap_or_else(|e| e);
    if !app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false) {
        notify("Agent Huddle", &msg); // the toast is invisible while the widget is hidden
    }
    let _ = app.emit("toast", msg);
}

fn jump_to(x: &Session) -> Result<(), String> {
    if let (Some(n), Some(b)) = (&x.voice, &x.bg_id) {
        return act::jump_voice(n, b);
    }
    match act::target(x) {
        Target::Tmux(p) => act::jump_tmux(&p),
        Target::Vscode(cwd) => act::run(Command::new("code").args(["--reuse-window", &cwd])).map(drop),
        Target::Unknown => Err("can't locate terminal".into()),
    }
}

#[tauri::command]
fn jump(s: tauri::State<Shared>, id: String) -> Result<(), String> {
    jump_to(&s.lock().unwrap().iter().find(|x| x.id == id).cloned().ok_or("unknown session")?)
}

/// Session whose voice turn or dictation is being recorded (one mic). Cleared by the next prompt that session
/// receives, so a silence auto-stop never leaves the button pulsing; no polling.
struct Rec(Mutex<Option<String>>);

fn set_rec(app: &AppHandle, id: Option<String>) {
    *app.state::<Rec>().0.lock().unwrap() = id.clone();
    let _ = app.emit("recording", id);
}

/// The mic buttons do nothing while a fullscreen window is focused.
fn gate(app: &AppHandle) -> Result<(), String> {
    if conf(app).game_mode && act::fullscreen_active().is_some_and(|g| g.0) {
        return Err("Game mode: fullscreen window focused".into());
    }
    Ok(())
}

/// One click on a mic: stop if recording (`whisrs status` decides for whisrs, else our own toggle), else run `before` then start.
fn toggle_rec(app: &AppHandle, id: &str, argv: &[String], before: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let status = voice::is_whisrs(&argv[0]).then(|| act::run(Command::new(&argv[0]).arg("status")).ok()).flatten();
    // Our own toggle only counts for the clicked session: a stale one elsewhere must not turn every click into a stop.
    let stop = voice::stopping(app.state::<Rec>().0.lock().unwrap().as_deref() == Some(id), &argv[0], status.as_deref());
    let argv: Vec<String> = if stop {
        argv.iter().filter(|a| *a != "--new").cloned().collect() // stopping sends the turn; --new would start another
    } else {
        gate(app)?; // a fullscreen window blocks starting, never stopping
        before()?;
        argv.to_vec()
    };
    act::spawn_wait(&argv, 3000)?;
    set_rec(app, (!stop).then(|| id.to_string()));
    Ok(())
}

fn find(app: &AppHandle, id: &str) -> Result<Session, String> {
    app.state::<Shared>().lock().unwrap().iter().find(|x| x.id == id).cloned().ok_or_else(|| "unknown session".into())
}

/// Slash commands for a session's project, for the reply field's suggestions.
#[tauri::command]
fn slash_commands(app: AppHandle, id: String) -> Result<Vec<huddle_core::commands::Command>, String> {
    let x = find(&app, &id)?;
    if x.agent.as_deref() == Some("codex") {
        return Ok(huddle_core::commands::codex_list(codex_models(), x.model.as_deref()));
    }
    Ok(huddle_core::commands::list(std::path::Path::new(&env::var("HOME").unwrap_or_default()), std::path::Path::new(&x.cwd)))
}

#[tauri::command]
fn get_dictate(app: AppHandle) -> bool {
    conf(&app).dictate(&env::var("PATH").unwrap_or_default()).is_some()
}

/// Terminal-session mic: jump to its pane, then toggle the dictation tool (it types at the cursor).
#[tauri::command]
async fn dictate(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let x = find(&app, &id)?;
        let argv = conf(&app).dictate(&env::var("PATH").unwrap_or_default()).ok_or("no dictation tool")?;
        if x.voice.is_some() || matches!(act::target(&x), Target::Unknown) {
            return Err("can't locate terminal".into());
        }
        toggle_rec(&app, &id, &argv, || jump_to(&x))
    }).await.map_err(|e| e.to_string())?
}

/// Voice-agent Talk: `whisrs agent <name>` (again to stop and send); `fresh` adds `--new`.
#[tauri::command]
async fn talk(app: AppHandle, id: String, fresh: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = find(&app, &id)?.voice.ok_or("not a voice agent")?;
        toggle_rec(&app, &id, &voice::agent_argv(&name, fresh, None)?, || Ok(()))
    }).await.map_err(|e| e.to_string())?
}

/// Typed message: a voice agent gets it through whisrs, a tmux session as its next prompt (only when it is not busy).
/// A pasted image (raw body, `x-mime` header) saved to the cache; returns its path for the Reply text.
#[tauri::command]
fn save_paste(req: tauri::ipc::Request) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = req.body() else { return Err("expected image bytes".into()) };
    paste(bytes, req.headers().get("x-mime").and_then(|v| v.to_str().ok()).unwrap_or(""))
}

fn paste(bytes: &[u8], mime: &str) -> Result<String, String> {
    let base = env::var("XDG_CACHE_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.cache", env::var("HOME").unwrap_or_default()));
    act::save_paste(&Path::new(&base).join("agent-huddle/paste"), bytes, mime).map(|p| p.to_string_lossy().into_owned())
}

/// A terminal in the session's folder (home when the session is unknown), `cmd` typed; `go` runs it.
#[tauri::command]
async fn open_shell(app: AppHandle, id: Option<String>, cmd: Option<String>, go: Option<bool>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cwd = id.and_then(|id| find(&app, &id).ok()).map(|x| x.cwd).filter(|d| Path::new(d).is_dir()).unwrap_or_else(|| env::var("HOME").unwrap_or_default());
        act::open_shell(&cwd, cmd.as_deref(), go.unwrap_or(false))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn say(app: AppHandle, id: String, text: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(e) = huddle_core::commands::opens_menu(&text) {
            return Err(e);
        }
        // Never queued: switch.rs answers its dialog only while it watches the pane.
        if let Some((model, effort)) = huddle_core::commands::switch_args(&text) {
            return switch_session_model(&app, &id, model, effort).map(|_| false);
        }
        let x = find(&app, &id)?;
        if x.can_queue() && enqueue(&app, &id, &text)? {
            return Ok(true);
        }
        gate(&app)?;
        if let Some(name) = &x.voice {
            return act::spawn_wait(&voice::agent_argv(name, false, Some(&text))?, 3000).map(|_| false);
        }
        let pane = x.tmux_pane.as_deref().ok_or("not a tmux session or voice agent")?;
        if !x.can_reply() {
            return Err("session is busy or waiting on a dialog: answer it or wait".into());
        }
        act::send_text(pane, &text).map(|_| false)
    }).await.map_err(|e| e.to_string())?
}

/// Queue `text` when the session is still busy under the lock; false when its turn just ended (type it now instead).
fn enqueue(app: &AppHandle, id: &str, text: &str) -> Result<bool, String> {
    let text = act::clean_reply(text)?;
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    let Some(x) = s.iter_mut().find(|x| x.id == id && x.can_queue()) else { return Ok(false) };
    x.enqueue(text)?;
    persist_and_emit(app, &s);
    Ok(true)
}

/// Take one message out of the queue; `send` types it now, mid-turn too, but never over a request. `text` must match: the
/// queue may have moved since the click. Removed before it is typed, so the turn's end cannot send it a second time.
#[tauri::command]
async fn unqueue(app: AppHandle, id: String, index: usize, text: String, send: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let shared = app.state::<Shared>();
        let (pane, busy) = {
            let mut s = shared.lock().unwrap();
            let Some(x) = s.iter_mut().find(|x| x.id == id && x.queued.get(index) == Some(&text)) else { return Ok(()) };
            if send && x.tmux_pane.is_none() {
                return Err("not a tmux session".into());
            }
            if send && x.pending.is_some() {
                return Err("a request is open: answer it first".into());
            }
            let busy = !x.can_reply();
            x.queued.remove(index);
            x.queue_sent = send.then(now).or(x.queue_sent);
            let pane = x.tmux_pane.clone().filter(|_| send);
            persist_and_emit(&app, &s);
            (pane, busy)
        };
        let Some(pane) = pane else { return Ok(()) };
        let type_it = if busy { act::send_text_busy } else { act::send_text };
        type_it(&pane, &text).inspect_err(|_| requeue(&app, &id, text.clone()))
    }).await.map_err(|e| e.to_string())?
}

/// A queued message that could not be typed goes back to the head of the queue.
fn requeue(app: &AppHandle, id: &str, text: String) {
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    if let Some(x) = s.iter_mut().find(|x| x.id == id) {
        x.queued.insert(0, text);
    }
    persist_and_emit(app, &s);
}

/// Type the next queued message of every session back at a plain prompt. Off the event thread, after a short wait: the Stop
/// hook that brought us here is still running, and Claude Code shows its prompt only after it. The state is read again then.
fn flush_queues(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        let shared = app.state::<Shared>();
        let due: Vec<_> = {
            let mut s = shared.lock().unwrap();
            let due: Vec<_> = s.iter_mut().filter_map(|x| Some((x.id.clone(), x.tmux_pane.clone()?, x.next_queued(now())?, !x.can_reply()))).collect();
            if !due.is_empty() {
                persist_and_emit(&app, &s);
            }
            due
        };
        for (id, pane, text, busy) in due {
            if let Err(e) = if busy { act::send_text_busy(&pane, &text) } else { act::send_text(&pane, &text) } {
                requeue(&app, &id, text); // the 30 s tick tries again
                let _ = app.emit("toast", format!("Queued message not sent: {e}"));
            }
        }
    });
}

/// One talk with GitHub at a time, so an older answer never replaces a newer one.
static ONE_GH: Mutex<()> = Mutex::new(());

/// Ask GitHub about the PRs that are due and tell what is new. Off the event thread: gh may take seconds.
fn check_prs(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let Ok(_g) = ONE_GH.try_lock() else { return }; // still due: the next event or the 30 s tick asks
        let urls = pr::due(&mut app.state::<Shared>().lock().unwrap(), now());
        if urls.is_empty() || demo::on() {
            return;
        }
        if let Some(views) = act::gh_prs(&env::var("PATH").unwrap_or_default(), &urls) {
            fold_prs(&app, &views);
        }
    });
}

fn fold_prs(app: &AppHandle, views: &[pr::View]) {
    let recent = app.state::<Recents>().0.lock().unwrap().clone();
    let shared = app.state::<Shared>();
    let notes = {
        let mut s = shared.lock().unwrap();
        let was = story::views(&s);
        let notes = pr::update(&mut s, &recent, views, now());
        let state = app.state::<StoryState>();
        let mut st = state.0.lock().unwrap();
        for (key, (current, v)) in story::views(&s) {
            if let Some((text, good)) = story::pr_news(was.get(&key).map(|b| &b.1), &v) {
                // Another PR than the one in the stage line: say which.
                let text = if current { text } else { format!("PR #{}: {}", pr::parse_url(&v.url).map_or(0, |p| p.2), text.trim_start_matches("PR ")) };
                st.note(&key.0, &text, good, now());
            }
        }
        drop(st);
        persist_and_emit(app, &s);
        notes
    };
    flush_queues(app);
    if notes.is_empty() {
        return;
    }
    if conf(app).remote.enabled {
        notes.iter().for_each(|n| push::send(&["pr"], &n.title, &n.body, &n.id));
    }
    if !silenced(app, &shared, true) {
        notes.iter().for_each(|n| notify(&n.title, &n.body));
        play(app, true);
    }
}

/// Hand the PR's CI failure to its agent, through the queue: typed now at a plain prompt, else when the turn ends.
/// True when it has to wait.
#[tauri::command]
fn send_ci(app: AppHandle, id: String, url: String) -> Result<bool, String> {
    send_pr(&app, &id, |x| pr::send_ci(x, &url, now()))
}

/// The same for the review comments the user chose.
#[tauri::command]
fn send_review(app: AppHandle, id: String, url: String, ids: Vec<String>) -> Result<bool, String> {
    send_pr(&app, &id, |x| pr::send_review(x, &url, &ids, now()))
}

fn send_pr(app: &AppHandle, id: &str, put: impl FnOnce(&mut Session) -> Result<(), String>) -> Result<bool, String> {
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    let x = s.iter_mut().find(|x| x.id == id).ok_or("unknown session")?;
    put(x)?;
    let wait = !x.at_plain_prompt();
    persist_and_emit(app, &s);
    drop(s);
    flush_queues(app);
    Ok(wait)
}

/// Merge `url`, one of the session's PRs, at commit `sha`, the one on screen. The page asks for a second click; `act::gh_merge` checks the rest.
#[tauri::command]
async fn merge_pr(app: AppHandle, id: String, url: String, sha: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        pr::watch(&find(&app, &id)?, &url).ok_or(pr::NOT_ITS_PR)?;
        if demo::on() {
            return Err("not in demo mode".into());
        }
        let _g = ONE_GH.lock().unwrap();
        let (view, done) = act::gh_merge(&env::var("PATH").unwrap_or_default(), &url, &sha);
        fold_prs(&app, view.as_slice());
        if done.is_err() {
            pr::again(&mut app.state::<Shared>().lock().unwrap(), &url);
            check_prs(&app);
        }
        done
    }).await.map_err(|e| e.to_string())?
}

/// The "Send CI failures automatically" switch of one session.
#[tauri::command]
fn set_ci_auto(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    s.iter_mut().find(|x| x.id == id).ok_or("unknown session")?.prs_mut().for_each(|w| w.auto = on);
    persist_and_emit(&app, &s);
    Ok(())
}

/// Unsent text of a field, kept here so the widget and the phone share it. No event: the writer already shows it.
#[tauri::command]
fn set_draft(app: AppHandle, id: String, field: String, text: String) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    s.iter_mut().find(|x| x.id == id).ok_or("unknown session")?.set_draft(&field, text);
    persist_and_emit(&app, &s);
    Ok(())
}

/// What the session's folder holds that the default branch does not.
#[tauri::command]
async fn changes(app: AppHandle, id: String) -> Result<git::Changes, String> {
    tauri::async_runtime::spawn_blocking(move || git::changes(&find(&app, &id)?.cwd)).await.map_err(|e| e.to_string())?
}

/// Loose ends and merged branches per repo, and when they were read.
struct LooseCache(Mutex<HashMap<String, (u64, Vec<git::Loose>, Vec<git::Merged>)>>);

#[derive(serde::Serialize)]
struct LooseReply {
    #[serde(flatten)]
    view: git::LooseView,
    merged: Vec<git::Merged>,
}

/// `repo` must be the repo of a listed session.
fn known_repo(app: &AppHandle, repo: &str) -> Result<(), String> {
    app.state::<Shared>().lock().unwrap().iter().any(|x| x.repo.as_deref() == Some(repo)).then_some(()).ok_or_else(|| "unknown project".into())
}

/// Where agents work now: their folders, and the files they edited this turn (an agent can edit outside its folder).
fn in_use(app: &AppHandle) -> Vec<String> {
    app.state::<Shared>().lock().unwrap().iter().flat_map(|x| std::iter::once(&x.cwd).chain(&x.files).cloned().collect::<Vec<_>>()).collect()
}

/// Work left behind in `repo`, which must be the repo of a listed session. At most 30 s old, or read now with `fresh`.
#[tauri::command]
async fn loose_ends(app: AppHandle, repo: String, fresh: bool) -> Result<LooseReply, String> {
    tauri::async_runtime::spawn_blocking(move || {
        known_repo(&app, &repo)?;
        let cache = app.state::<LooseCache>();
        if let Some((_, l, merged)) = cache.0.lock().unwrap().get(&repo).filter(|c| !fresh && now() < c.0 + 30) {
            return Ok(LooseReply { view: git::view(l, &loose_hidden(&repo)), merged: merged.clone() });
        }
        let (l, merged) = git::loose_ends(&repo, &env::var("PATH").unwrap_or_default(), &|| in_use(&app))?;
        let view = git::view(&l, &loose_hidden(&repo));
        cache.0.lock().unwrap().insert(repo, (now(), l, merged.clone()));
        Ok(LooseReply { view, merged })
    }).await.map_err(|e| e.to_string())?
}

/// Remove the merged branches the user confirmed, with their worktrees. `git::clean` checks each one again just before.
/// One that must stay does not stop the others; the error names it.
#[tauri::command]
async fn clean_merged(app: AppHandle, repo: String, items: Vec<git::Merged>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        static LOCK: Mutex<()> = Mutex::new(()); // the phone and the widget can ask at once
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        known_repo(&app, &repo)?;
        let path = env::var("PATH").unwrap_or_default();
        let kept: Vec<_> = items.iter().filter_map(|m| git::clean(&repo, &path, m, &|| in_use(&app)).err().map(|e| format!("{}: {e}", m.name))).collect();
        app.state::<LooseCache>().0.lock().unwrap().remove(&repo);
        if kept.is_empty() { Ok(()) } else { Err(kept.join("\n")) }
    }).await.map_err(|e| e.to_string())?
}

/// Loose ends the user hid, per repo: `loose_hidden.json` in the state dir.
fn loose_hidden_file() -> PathBuf {
    state_file().with_file_name("loose_hidden.json")
}

fn loose_hidden_all() -> HashMap<String, Vec<git::Loose>> {
    fs::read(loose_hidden_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn loose_hidden(repo: &str) -> Vec<git::Loose> {
    loose_hidden_all().remove(repo).unwrap_or_default()
}

/// Hide one loose end from the list, or show all of the repo's again (`item` null). Git is never touched.
#[tauri::command]
fn hide_loose(repo: String, item: Option<git::Loose>) {
    static LOCK: Mutex<()> = Mutex::new(()); // the phone and the widget can write at once
    let _g = LOCK.lock().unwrap();
    let mut all = loose_hidden_all();
    match item {
        Some(l) => {
            let h = all.entry(repo).or_default();
            h.retain(|x| (&x.kind, &x.name, &x.path) != (&l.kind, &l.name, &l.path)); // its older state
            h.push(l);
        }
        None => drop(all.remove(&repo)),
    }
    write_atomic(&loose_hidden_file(), &serde_json::to_vec(&all).unwrap_or_default());
}

#[tauri::command]
fn codex_models() -> Vec<huddle_core::switch::CodexModel> {
    huddle_core::switch::codex_models()
}

#[tauri::command]
async fn set_model(app: AppHandle, id: String, model: Option<String>, effort: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || switch_session_model(&app, &id, model.as_deref(), effort.as_deref())).await.map_err(|e| e.to_string())?
}

/// Model or effort of one session at its prompt (Reply's rule), from the web page. Waits for the result, a few seconds at most.
fn switch_session_model(app: &AppHandle, id: &str, model: Option<&str>, effort: Option<&str>) -> Result<(), String> {
    let x = find(app, id)?;
    let codex = x.agent.as_deref() == Some("codex");
    let cmd = if codex { String::new() } else { huddle_core::switch::command(model, effort)? };
    gate(app)?;
    let pane = x.tmux_pane.as_deref().filter(|_| x.voice.is_none()).ok_or("not a tmux session")?;
    if !x.can_reply() {
        return Err("session is busy or waiting on a dialog: answer it or wait".into());
    }
    // Codex picks model and effort together: the one not changing is the session's current one.
    let now = if codex {
        let slug = model.or(x.model.as_deref()).ok_or("model unknown until the first turn ends")?;
        let choice = huddle_core::switch::codex_models().into_iter().find(|m| m.slug == slug).ok_or("model unavailable in the Codex cache")?;
        let level = effort.or(x.effort.as_deref()).ok_or("current effort unknown. Choose an effort first")?;
        if !choice.efforts.iter().any(|v| v == level) {
            return Err(format!("{level} is unavailable for {slug} in the Codex picker"));
        }
        let (m, e) = huddle_core::switch::codex_switch(pane, &choice.name, level)?;
        (Some(m), Some(e))
    } else {
        (None, huddle_core::switch::switch(pane, &cmd)?)
    };
    let shared = app.state::<Shared>();
    let mut s = shared.lock().unwrap();
    if let Some(x) = s.iter_mut().find(|x| x.id == id) {
        if codex {
            x.model = now.0;
        }
        x.effort = now.1.or(x.effort.take()); // unknown after `/model`: the status line tells
    }
    persist_and_emit(app, &s);
    Ok(())
}

/// What a "send to all" reaches now: (session id, pane) of each one at its prompt, and the busy ones, which get it queued.
fn reach(s: &[Session]) -> (Vec<(String, String)>, Vec<String>) {
    let to: Vec<_> = s.iter().filter(|x| x.takes_broadcast()).filter_map(|x| Some((x.id.clone(), x.tmux_pane.clone()?))).collect();
    (to, s.iter().filter(|x| x.can_queue()).map(|x| x.id.clone()).collect())
}

/// `{to, busy}`: counts for the panel.
#[tauri::command]
fn broadcast_targets(s: tauri::State<Shared>) -> serde_json::Value {
    let (to, busy) = reach(&s.lock().unwrap());
    serde_json::json!({"to": to.len(), "busy": busy.len()})
}

/// Type `text` into every session at its prompt (Reply's path and rule); busy ones get it at their turn's end.
/// `{sent: [ids], queued, failed, error}`: error is the first failed send's.
#[tauri::command]
async fn say_all(app: AppHandle, text: String) -> Result<serde_json::Value, String> {
    act::clean_reply(&text)?; // a bad message fails once, not once per session
    if let Some(e) = huddle_core::commands::opens_menu(&text) {
        return Err(e);
    }
    if huddle_core::commands::switch_args(&text).is_some() {
        return Err("switch models one session at a time".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        gate(&app)?;
        let (to, busy) = reach(&app.state::<Shared>().lock().unwrap());
        if to.is_empty() && busy.is_empty() {
            return Err("no session can take it now".into());
        }
        let (mut sent, mut queued, mut failed, mut error) = (vec![], 0, 0, None);
        for id in busy {
            match enqueue(&app, &id, &text) {
                Ok(true) => queued += 1,
                // its turn ended in between
                Ok(false) => {
                    failed += 1;
                    error.get_or_insert("a session just became free: send again".to_string());
                }
                Err(e) => {
                    failed += 1;
                    error.get_or_insert(e);
                }
            }
        }
        for (id, pane) in to {
            match act::send_text(&pane, &text) {
                Ok(()) => sent.push(id),
                Err(e) => {
                    failed += 1;
                    error.get_or_insert(e);
                }
            }
        }
        if sent.is_empty() && queued == 0 {
            return Err(error.unwrap_or_default());
        }
        Ok(serde_json::json!({"sent": sent, "queued": queued, "failed": failed, "error": error}))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_instruction() -> String {
    config::instruction().unwrap_or_default()
}

/// Save the standing instruction; blank removes the file, so the hook adds nothing.
#[tauri::command]
fn set_instruction(text: String) -> Result<(), String> {
    let p = PathBuf::from(config::instruction_path());
    let Some(t) = config::clean_instruction(&text) else {
        return match fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    if text.trim().chars().count() > config::INSTRUCTION_MAX {
        return Err(format!("instruction too long: {} characters at most", config::INSTRUCTION_MAX));
    }
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, format!("{t}\n")).and_then(|()| fs::rename(&tmp, &p)).map_err(|e| e.to_string())
}

/// Cached summary when the transcript is unchanged, else one `claude -p` run (nothing locked while it runs).
fn summary_of(cache: &Mutex<Cache>, x: &Session) -> Result<String, String> {
    if x.agent.as_deref() == Some("codex") {
        return summarize::codex_recap(x);
    }
    let p = x.transcript.as_deref().ok_or("no transcript yet")?;
    let found = (!Path::new(p).is_file()).then(|| launch::find_transcript(&projects_dir(), &x.id)).flatten();
    let p = found.as_deref().and_then(Path::to_str).unwrap_or(p);
    let k = summarize::key(p).ok_or("transcript unreadable")?;
    if let Some(t) = cache.lock().unwrap().get(&x.id, k) {
        return Ok(t);
    }
    let t = summarize::summarize(&summarize::input(x, p).ok_or("nothing to summarize yet")?)?;
    cache.lock().unwrap().put(&x.id, k, t.clone());
    Ok(t)
}

#[tauri::command]
async fn summarize(s: tauri::State<'_, Shared>, r: tauri::State<'_, Recents>, c: tauri::State<'_, Summaries>, id: String) -> Result<String, String> {
    let live = s.lock().unwrap().iter().find(|x| x.id == id).cloned();
    let x = live.or_else(|| r.0.lock().unwrap().iter().find(|x| x.id == id).cloned()).ok_or("unknown session")?;
    if demo::on() {
        return Ok(demo::summary(&x.cwd).into());
    }
    let c = c.inner().clone();
    tauri::async_runtime::spawn_blocking(move || summary_of(&c, &x)).await.map_err(|e| e.to_string())?
}

/// One line per requested session, in the order given, at most 3 `claude` runs at once.
#[tauri::command]
async fn digest(s: tauri::State<'_, Shared>, c: tauri::State<'_, Summaries>, ids: Vec<String>) -> Result<Vec<serde_json::Value>, String> {
    let xs: Vec<Session> = { let s = s.lock().unwrap(); ids.iter().filter_map(|i| s.iter().find(|x| x.id == *i).cloned()).collect() };
    if demo::on() {
        thread::sleep(std::time::Duration::from_millis(1200)); // show the spinner
        return Ok(xs.iter().map(|x| serde_json::json!({"id": x.id, "title": x.title(), "ok": true, "text": demo::summary(&x.cwd)})).collect());
    }
    let c = c.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = vec![];
        for chunk in xs.chunks(3) {
            thread::scope(|sc| {
                let hs: Vec<_> = chunk.iter().map(|x| sc.spawn(|| summary_of(&c, x))).collect();
                for (x, h) in chunk.iter().zip(hs) {
                    let r = h.join().unwrap_or_else(|_| Err("summary crashed".into()));
                    out.push(serde_json::json!({"id": x.id, "title": x.title(), "ok": r.is_ok(), "text": r.map_or_else(|e| e, |t| summarize::first_bullet(&t))}));
                }
            });
        }
        out
    }).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn get_recent(r: tauri::State<Recents>) -> Vec<Session> {
    r.0.lock().unwrap().clone()
}

fn launched_file() -> PathBuf {
    state_file().with_file_name("launched")
}

/// Picker list: directories of sessions in state, past `~/.claude/projects` folders and recent launches, newest first.
#[tauri::command]
fn recent_dirs(s: tauri::State<Shared>) -> Vec<String> {
    if demo::on() {
        return demo::DIRS.map(String::from).into();
    }
    let mut all: Vec<(String, u64)> = s.lock().unwrap().iter().map(|x| (x.cwd.clone(), x.updated_at)).collect();
    all.extend(launch::project_dirs(&projects_dir()));
    all.extend(launch::parse_remembered(&fs::read_to_string(launched_file()).unwrap_or_default()));
    launch::merge_recent(all, |p| std::path::Path::new(p).is_dir())
}

/// True when `HUDDLE_DEMO=1`: the UI then plays its recording script (see `huddle_core::demo`).
#[tauri::command]
fn demo_mode() -> bool {
    demo::on()
}

#[tauri::command]
fn complete_path(typed: String) -> Vec<String> {
    launch::complete(&typed)
}

/// Resume where the session started (its transcript's first cwd): a session that moved into a worktree ended there.
fn start_dir(dir: &str, resume: Option<&str>, agent: Option<&str>) -> String {
    if agent == Some("codex") { return dir.into() }
    let start = resume.and_then(|id| launch::find_transcript(&projects_dir(), id)).and_then(|t| launch::transcript_cwd(&t));
    start.filter(|d| Path::new(d).is_dir()).unwrap_or_else(|| dir.into())
}

/// What each listed session did, turn by turn. Lock order: sessions first, then this.
struct StoryState(Mutex<Stories>);

fn seed_of(s: &[Session], id: &str) -> Vec<story::Turn> {
    s.iter().find(|x| x.id == id).map(|x| story::seed(&x.exchanges, &x.steps)).unwrap_or_default()
}

/// The turns of a listed session that began at `since` or later.
#[tauri::command]
fn story(s: tauri::State<Shared>, st: tauri::State<StoryState>, id: String, since: u64) -> Vec<story::Turn> {
    let s = s.lock().unwrap();
    if !s.iter().any(|x| x.id == id) {
        return vec![];
    }
    st.0.lock().unwrap().get(&id, since, || seed_of(&s, &id))
}

#[tauri::command]
fn home_dir() -> String {
    env::var("HOME").unwrap_or_default()
}

#[tauri::command]
fn new_session(app: AppHandle, sh: tauri::State<Shared>, dir: String, model: String, prompt: String, resume: Option<String>, agent: Option<String>) -> Result<String, String> {
    let dir = start_dir(&dir, resume.as_deref(), agent.as_deref());
    let name = launch::launch(agent.as_deref().unwrap_or("claude"), &dir, model.trim(), prompt.trim(), resume.as_deref())?;
    if let Ok(pane) = act::tmux(&["display-message", "-p", "-t", &format!("={name}:"), "#{pane_id}"]) {
        let mut s = sh.lock().unwrap();
        add_placeholder(&mut s, &name, &launch::expand(&dir), &pane, agent.as_deref(), now());
        persist_and_emit(&app, &s);
        drop(s);
        if agent.as_deref() == Some("codex") {
            watch_codex_trust(app.clone(), format!("{PLACEHOLDER}{name}"), pane);
        }
    }
    let f = launched_file();
    if let Some(d) = f.parent() {
        let _ = fs::create_dir_all(d);
    }
    let _ = fs::write(&f, launch::remember(&fs::read_to_string(&f).unwrap_or_default(), &launch::expand(&dir), now()));
    Ok(name)
}

#[tauri::command]
fn close_session(app: AppHandle, s: tauri::State<Shared>, w: tauri::State<Waiting>, id: String) -> Result<(), String> {
    let x = s.lock().unwrap().iter().find(|x| x.id == id).cloned().ok_or("unknown session")?;
    if let Some(n) = x.voice.as_deref().filter(|n| !n.starts_with('-')) {
        act::run(Command::new("whisrs").args(["agent", n, "--stop"]))?;
    } else if act::close_codex_launcher(&x, act::tmux)? {
        // No SessionEnd hook yet. Fall through to the same card cleanup as a normal close.
    } else if let Some(p) = &x.tmux_pane {
        // Stop the agent only. A widget-launched pane runs the agent itself (no shell), so its session dies with it: send the
        // terminal watching that session to another one instead of letting tmux detach it (which closes the terminal).
        let _ = act::tmux(&["set-option", "-t", p, "detach-on-destroy", "off"]);
        let pid = x.ppid.and_then(|q| act::agent_pid(q, act::parent_of, act::proc_comm));
        let wp = act::tmux(&["display-message", "-p", "-t", p, "#{session_windows} #{window_panes}"]).unwrap_or_default();
        match act::close_how(pid, &wp) {
            act::CloseHow::Pid(pid) => { act::run(Command::new("kill").args(["-TERM", &pid.to_string()]))?; }
            act::CloseHow::KillPane => { act::tmux(&["kill-pane", "-t", p])?; }
            act::CloseHow::Refuse => return Err("can't find the agent process (killing the last pane would end the tmux session)".into()),
        }
    } else {
        let pid = x.ppid.and_then(|p| act::agent_pid(p, act::parent_of, act::proc_comm)).ok_or("can't find the agent process")?;
        act::run(Command::new("kill").args(["-TERM", &pid.to_string()]))?;
    }
    drop_waiting(&w, &id).map(release);
    record_ended(&app, x); // SessionEnd will find no card by then
    let mut s = s.lock().unwrap();
    end_session(&mut s, &id);
    persist_and_emit(&app, &s);
    Ok(())
}

fn serve(app: AppHandle, shared: Shared, waiting: Waiting, voices: Arc<Mutex<Voices>>, listener: UnixListener) {
    for conn in listener.incoming().flatten() {
        let (app, shared, waiting, voices) = (app.clone(), shared.clone(), waiting.clone(), voices.clone());
        thread::spawn(move || {
            let mut mine: Option<(String, String)> = None; // (session, request) of a blocking hook held open here
            let clone = conn.try_clone();
            for line in BufReader::new(conn).lines().map_while(Result::ok) {
                let Ok(mut ev) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                if ev["event"] == "PrStatus" {
                    // Not a hook event: huddle-sim's stand-in for GitHub's answer.
                    if let Some(v) = ev["url"].as_str().and_then(|u| pr::parse(&[u.to_string()], &ev["answer"].to_string())) {
                        fold_prs(&app, &v);
                    }
                    continue;
                }
                if ev["event"] == "StatusLine" {
                    // Not a hook event: it must never reach `apply` (it would clear a pending dialog).
                    if let Some(v) = ev["version"].as_str() {
                        check_version(&app, v);
                    }
                    let usage = app.state::<UsageState>();
                    let (mut s, mut u) = (shared.lock().unwrap(), usage.lock().unwrap());
                    let key = |s: &[Session]| s.iter().map(|x| (x.ctx_pct, x.model.clone(), x.effort.clone())).collect::<Vec<_>>();
                    let (before, ub) = (key(&s), *u);
                    apply_statusline(&mut u, &mut s, &ev, now());
                    if *u != ub {
                        let _ = app.emit("usage", *u);
                    }
                    if key(&s) != before {
                        persist_and_emit(&app, &s);
                    }
                    continue;
                }
                voices.lock().unwrap().tag(&mut ev);
                let (sid, name) = (ev["session_id"].as_str().unwrap_or(""), ev["event"].as_str().unwrap_or(""));
                // Same rule as the reducer: subagent events and Notification do not answer the dialog.
                if !holds(&ev) && name != "PermissionRequest" && name != "Notification" && ev.get("agent_id").is_none() {
                    if let Some(c) = drop_waiting(&waiting, sid) {
                        release(c);
                    }
                } else if holds(&ev) {
                    if let (Ok(c), Some(rid)) = (&clone, ev["request_id"].as_str()) {
                        if let Ok(c) = c.try_clone() {
                            if let Some((_, old)) = waiting.lock().unwrap().insert(sid.into(), (rid.into(), c)) {
                                release(old);
                            }
                            mine = Some((sid.into(), rid.into()));
                        }
                    }
                }
                // Disk reads happen before taking the lock. Subagent events (agent_id) carry the parent's session_id: skip them.
                let main_turn = ev.get("agent_id").is_none();
                let codex = ev["agent"] == "codex";
                let tail = (main_turn && (name == "Stop" || (codex && name == "Interrupt"))).then(|| ev["transcript_path"].as_str().and_then(|p| act::read_tail(p, if codex { 1024 * 1024 } else { 65536 }))).flatten();
                let codex_tail = tail.as_deref().filter(|_| codex);
                if let Some(t) = codex_tail {
                    let state = app.state::<UsageState>();
                    let mut u = state.lock().unwrap();
                    let ub = *u;
                    apply_codex_tail(&mut u, t, now());
                    if *u != ub {
                        let _ = app.emit("usage", *u);
                    }
                }
                let partial = codex_tail.filter(|_| name == "Interrupt" && ev["last_assistant_message"].as_str().is_none_or(str::is_empty))
                    .and_then(|t| story::codex_partial(t, ev["turn_id"].as_str()?));
                let enriched = partial.map(|text| {
                    let mut event = ev.clone();
                    event["last_assistant_message"] = text.into();
                    event
                });
                let ev = enriched.as_ref().unwrap_or(&ev);
                let context = codex_tail.and_then(huddle_core::usage::codex_context);
                let claude_tail = tail.as_deref().filter(|_| !codex);
                let usage = claude_tail.and_then(tail_usage);
                let effort = claude_tail.filter(|_| ev.pointer("/effort/level").is_none()).map(tail_effort); // older versions: the hook does not say
                if let Some(v) = claude_tail.and_then(tail_version) {
                    check_version(&app, &v);
                }
                let git = (main_turn && matches!(name, "Stop" | "SessionStart")).then(|| ev["cwd"].as_str().map(act::git_head)).flatten();
                if name == "UserPromptSubmit" && app.state::<Rec>().0.lock().unwrap().as_deref() == Some(sid) {
                    set_rec(&app, None);
                }
                let mut s = shared.lock().unwrap();
                let before = s.iter().find(|x| x.id == sid).map_or((None, false), mark);
                let ended = (name == "SessionEnd" && main_turn).then(|| s.iter().find(|x| x.id == sid).cloned()).flatten();
                // Before `apply`: a story begins with what was known until now. Demo sessions keep none.
                if !demo::on() && s.iter().any(|x| x.id == sid) {
                    let state = app.state::<StoryState>();
                    let mut st = state.0.lock().unwrap();
                    if ended.is_some() { st.forget(sid) } else { st.fold(sid, ev, now(), || seed_of(&s, sid)) }
                }
                apply(&mut s, ev, now());
                if codex && name == "SessionStart" && main_turn {
                    let recent = app.state::<Recents>();
                    let list = recent.0.lock().unwrap();
                    if let (Some(x), Some(old)) = (s.iter_mut().find(|x| x.id == sid), list.iter().find(|r| r.id == sid)) {
                        x.restore_codex(old);
                    }
                }
                if let Some((m, n)) = usage {
                    set_usage(&mut s, sid, &m, n);
                }
                if let (Some(e), Some(x)) = (effort, s.iter_mut().find(|x| x.id == sid)) {
                    x.effort = e;
                }
                if let (Some((m, e)), Some(x)) = (codex_tail.and_then(tail_codex_model), s.iter_mut().find(|x| x.id == sid)) {
                    (x.model, x.effort) = (Some(m), e);
                }
                if codex && main_turn && matches!(name, "Stop" | "Interrupt" | "PostCompact") {
                    if let Some(x) = s.iter_mut().find(|x| x.id == sid) {
                        x.ctx_pct = context.map(|c| c.0);
                        x.ctx_window = context.map(|c| c.1);
                        x.ctx_exact_at = context.map(|_| now());
                    }
                }
                if let Some(g) = git {
                    let (branch, worktree_root, repo) = g.map(|(b, wt, r)| (Some(b), wt, Some(r))).unwrap_or_default();
                    if set_git(&mut s, sid, branch.clone(), worktree_root, repo) {
                        // Once per branch change, off the event thread: gh may take seconds.
                        if let (Some(b), Some(cwd)) = (branch, s.iter().find(|x| x.id == sid).map(|x| x.cwd.clone())) {
                            let (app, shared, sid) = (app.clone(), shared.clone(), sid.to_string());
                            thread::spawn(move || {
                                let (issue, pr) = act::gh_lookup(&cwd, &b);
                                let mut s = shared.lock().unwrap();
                                set_refs(&mut s, &sid, &b, issue, pr); // also when nothing was found: the old PR's watch ends
                                persist_and_emit(&app, &s);
                                drop(s);
                                check_prs(&app);
                            });
                        }
                    }
                }
                let after = s.iter().find(|x| x.id == sid).map_or((None, false), mark);
                let note = s.iter().find(|x| x.id == sid).filter(|_| after.0.is_some() && after.0 != before.0)
                    .map(|x| (x.title(), x.pending.as_ref().map_or_else(|| x.subtitle.clone(), |p| format!("{}: {}", p.tool, p.detail))));
                // The phone can also be told of a finished turn; one that ends on a request is both.
                let finished = after.1 && !before.1 && name != "Interrupt"; // the user stopped it: nothing to tell
                let told = s.iter().find(|x| x.id == sid).and_then(|x| match (&note, finished) {
                    (Some((t, b)), _) => Some((if finished { vec![x.need_kind(), "done"] } else { vec![x.need_kind()] }, t.clone(), b.clone())),
                    (None, true) => Some((vec!["done"], x.title(), x.reply.clone().unwrap_or_else(|| "Finished".into()))),
                    _ => None,
                });
                persist_and_emit(&app, &s);
                let auto = (name == "Stop" && main_turn && conf(&app).auto_summary && !demo::on()).then(|| s.iter().find(|x| x.id == sid).cloned()).flatten();
                let flush = s.iter().any(|x| !x.queued.is_empty());
                let ask = pr::is_due(&s, now());
                drop(s);
                if flush {
                    flush_queues(&app);
                }
                if ask {
                    check_prs(&app);
                }
                if let Some(x) = ended {
                    record_ended(&app, x);
                }
                if name == "SessionStart" {
                    // Resumed: it is a live card again, not a Recent entry.
                    let r = app.state::<Recents>();
    let mut l = r.0.lock().unwrap();
                    if l.iter().any(|x| x.id == sid) {
                        l.retain(|x| x.id != sid);
                        write_atomic(&recent_file(), &serde_json::to_vec(&*l).unwrap_or_default());
                    }
                }
                if let Some(x) = auto {
                    // Opt-in (`auto_summary`): one haiku run per turn end, off the event thread; its "current state" bullet replaces the Done subtitle.
                    let (app, shared) = (app.clone(), shared.clone());
                    thread::spawn(move || {
                        let c = app.state::<Summaries>().inner().clone();
                        if let Ok(t) = summary_of(&c, &x) {
                            let mut s = shared.lock().unwrap();
                            if let Some(y) = s.iter_mut().find(|y| y.id == x.id && y.state == State::Done) {
                                y.subtitle = summarize::state_bullet(&t);
                                persist_and_emit(&app, &s);
                            }
                        }
                    });
                }
                let fires = note.is_some() || finished;
                // The phone is not the PC: game mode does not hold it back.
                if let Some((kinds, t, body)) = told.filter(|_| conf(&app).remote.enabled) {
                    push::send(&kinds, &t, &body, sid);
                }
                if !silenced(&app, &shared, fires) {
                    if let Some((t, body)) = note {
                        notify(&t, &body);
                        play(&app, true);
                    } else if fires {
                        play(&app, false);
                    }
                }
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

/// An edge drag: show it in the UI at once, write config.toml once the drag has been still for a moment.
fn drag_size(app: &AppHandle, custom: (f64, f64), d: (f64, f64)) {
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let at = app.state::<Cur>().0.lock().unwrap().3;
    *app.state::<Cur>().0.lock().unwrap() = (Size::Custom, custom, d, at);
    let _ = app.emit("size", Size::Custom.name());
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(600));
        if GEN.load(Ordering::Relaxed) == n {
            let _ = set_cfg(&app, &[("", "size", "\"custom\"".into()), ("", "width", custom.0.to_string()), ("", "height", custom.1.to_string())]);
        }
    });
}

/// Runs in a child process before the parent starts GTK: the GDK backend is fixed at GTK init, so the check cannot happen in-process.
/// Exit 0 when a GtkGLArea realizes on an RGBA window, 1 with the reason on stderr otherwise.
fn gl_probe() -> ! {
    use gtk::prelude::*;
    if gtk::init().is_err() {
        eprintln!("gtk init failed");
        std::process::exit(1);
    }
    let w = gtk::Window::new(gtk::WindowType::Toplevel);
    if let Some(v) = gtk::prelude::WidgetExt::screen(&w).and_then(|s| s.rgba_visual()) {
        w.set_visual(Some(&v));
    }
    let a = gtk::GLArea::new();
    w.add(&a);
    a.realize(); // realizing alone creates the GL context: the window stays unmapped
    match a.error() {
        Some(e) => {
            eprintln!("{}", e.message());
            std::process::exit(1)
        }
        None => std::process::exit(0),
    }
}

/// On Wayland without an explicit GDK_BACKEND, fall back to XWayland when GTK cannot get GL (some mesa/KWin combinations).
fn gl_fallback() {
    if env::var_os("WAYLAND_DISPLAY").is_none() || env::var_os("GDK_BACKEND").is_some() {
        return;
    }
    let Ok(exe) = env::current_exe() else { return };
    let Ok(mut c) = Command::new(exe).arg("--gl-probe").stdout(Stdio::null()).stderr(Stdio::piped()).spawn() else { return };
    let mut err = c.stderr.take();
    let reader = thread::spawn(move || {
        let mut t = String::new();
        if let Some(e) = err.as_mut() {
            let _ = std::io::Read::read_to_string(e, &mut t);
        }
        t
    });
    let start = std::time::Instant::now();
    let reason = loop {
        match c.try_wait() {
            Ok(Some(st)) if st.success() => return,
            Ok(Some(_)) => break reader.join().unwrap_or_default().trim().to_string(),
            Ok(None) if start.elapsed() < Duration::from_secs(3) => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                break "probe timed out".into();
            }
        }
    };
    eprintln!("huddled: GL unavailable on Wayland ({reason}); using XWayland");
    env::set_var("GDK_BACKEND", "x11");
}

fn main() {
    if env::args().nth(1).as_deref() == Some("--gl-probe") {
        gl_probe();
    }
    gl_fallback();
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
    pr::start(&mut loaded);
    let shared: Shared = Arc::new(Mutex::new(loaded));
    let recents = Recents(Mutex::new(fs::read(recent_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()));
    let waiting: Waiting = Arc::default();
    migrate_state();
    let (cfg, warnings) = config::load();
    for w in warnings {
        eprintln!("huddled: {w}");
    }

    tauri::Builder::default()
        // Size is restored from config.toml (presets depend on the monitor), not by the plugin.
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::SIZE).build())
        .manage(Cur(Mutex::new((Size::Compact, (340.0, 560.0), (440.0, 680.0), std::time::Instant::now()))))
        .manage(shared.clone())
        .manage(UsageState::default())
        .manage(waiting.clone())
        .manage(Summaries::new(Mutex::new(Cache::load(state_file().with_file_name("summaries.json")))))
        .manage(recents)
        .manage(Live(Mutex::new(cfg)))
        .manage(Mutex::new(Game::default()))
        .manage(Rec(Mutex::new(None)))
        .manage(dictation::Dictation::default())
        .manage(StoryState(Mutex::new(Stories::new(state_file().with_file_name("story")))))
        .manage(LooseCache(Mutex::new(HashMap::new())))
        .manage(Armed(Mutex::new(None)))
        .on_window_event(|w, e| {
            // Closing the widget hides it; the tray brings it back.
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                set_shown(w.app_handle(), false);
            }
            // Dragging an edge makes the size custom and keeps it.
            if let WindowEvent::Resized(p) = e {
                let f = w.scale_factor().unwrap_or(1.0);
                let d = (p.width as f64 / f, p.height as f64 / f);
                let (_, _, cur, at) = *w.app_handle().state::<Cur>().0.lock().unwrap();
                // Resizes within 2 s of ours are the window system catching up (including the initial 340x560), not a drag.
                if at.elapsed() > Duration::from_secs(2) && d.0 > 100.0 && ((d.0 - cur.0).abs() > 3.0 || (d.1 - cur.1).abs() > 3.0) {
                    drag_size(w.app_handle(), clamp_size(d), d);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![get_sessions, set_draft, codex_models, set_model, slash_commands, get_usage, answer, jump, get_dictate, dictate, dictation::dictation_ready, dictation::dictation_start, dictation::dictation_stop, talk, say, unqueue, send_ci, set_ci_auto, send_review, merge_pr, changes, loose_ends, hide_loose, say_all, broadcast_targets, get_instruction, set_instruction, save_paste, open_shell, close_session, get_muted, toggle_mute, get_theme, get_settings, set_setting, list_sounds, set_sound, preview_sound, open_config, get_filter, set_filter, get_size, size_step, set_hit_area, get_flag, set_flag, open_url, recent_dirs, complete_path, new_session, get_recent, summarize, digest, demo_mode, home_dir, clean_merged, story])
        .setup(move |app| {
            let h = app.handle().clone();
            let toggle = MenuItem::with_id(app, "toggle", "Show / Hide", true, None::<&str>)?;
            let mute = CheckMenuItem::with_id(app, "mute", "Mute", true, !conf(app.handle()).sound, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mute2 = mute.clone();
            let _ = app.listen("muted", move |e| {
                let _ = mute2.set_checked(e.payload() == "true");
            });
            let c0 = conf(app.handle());
            window_options(app.handle()); // hand-edited values apply at start
            let (z0, c0) = (c0.size, clamp_size((c0.width, c0.height)));
            let sizes = [("Compact", Size::Compact), ("Wide", Size::Wide), ("Big", Size::Big), ("Huge", Size::Huge), ("Custom", Size::Custom)].map(|(l, z)| CheckMenuItem::with_id(app, format!("size-{}", z.name()), l, true, z == z0, None::<&str>));
            let sizes = sizes.into_iter().collect::<Result<Vec<_>, _>>()?;
            let size_menu = Submenu::with_items(app, "Size", true, &sizes.iter().map(|i| i as &dyn tauri::menu::IsMenuItem<_>).collect::<Vec<_>>())?;
            let _ = app.listen("size", move |e| {
                for i in &sizes {
                    let _ = i.set_checked(i.id().as_ref() == format!("size-{}", e.payload().trim_matches('"')));
                }
            });
            let mut tray = TrayIconBuilder::new().menu(&Menu::with_items(app, &[&toggle, &size_menu, &mute, &quit])?).on_menu_event(|app, e| match e.id.as_ref() {
                id if id.starts_with("size-") => {
                    if let Some(z) = Size::parse(&id[5..]) {
                        apply_size(app, z);
                    }
                }
                "toggle" => {
                    if let Some(w) = app.get_webview_window("main") {
                        set_shown(app, !w.is_visible().unwrap_or(false));
                    }
                }
                "mute" => {
                    set_mute(app, conf(app).sound);
                }
                "quit" => app.exit(0),
                _ => {}
            });
            if let Some(i) = app.default_window_icon() {
                tray = tray.icon(i.clone());
            }
            tray.build(app)?;
            show_size(&h, z0, c0);
            if !demo::on() {
                let h3 = h.clone();
                thread::spawn(move || match keys::register() {
                    Ok(()) => drop(keys::listen(|a| shortcut(&h3, a))),
                    Err(e) => eprintln!("huddled: no global shortcuts: {e}"),
                });
            }
            let (h2, s2) = (h.clone(), shared.clone());
            let voices = Arc::new(Mutex::new(Voices::new(agents_path())));
            thread::spawn(move || serve(h2, s2, waiting, voices, listener));
            for card in shared.lock().unwrap().iter().filter(|x| x.id.starts_with(PLACEHOLDER) && x.agent.as_deref() == Some("codex")) {
                if let Some(pane) = &card.tmux_pane {
                    watch_codex_trust(h.clone(), card.id.clone(), pane.clone());
                }
            }
            web::start(h.clone());
            check_prs(&h);
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(30));
                silenced(&h, &shared, false); // catch-up notice after a game, if something was silenced
                let mut s = shared.lock().unwrap();
                let n = s.len();
                prune(&mut s, now());
                // A launched tmux session that vanished (killed before any hook) leaves no card behind.
                s.retain(|x| x.id.strip_prefix(PLACEHOLDER).is_none_or(|n| act::tmux(&["has-session", "-t", &format!("={n}")]).is_ok()));
                // Long-run / stalled chips depend on the clock, not on events: refresh them here instead of polling faster.
                if tick(&mut s, now()) || s.len() != n {
                    persist_and_emit(&h, &s);
                }
                let flush = s.iter().any(|x| !x.queued.is_empty());
                let ask = pr::is_due(&s, now());
                drop(s);
                if flush {
                    flush_queues(&h);
                }
                if ask {
                    check_prs(&h);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run huddled");
}
