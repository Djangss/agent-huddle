//! Dictation into the reply box, written by Claude Code's own speech to text. A hidden Claude Code session with voice on ("the ear")
//! records and transcribes; huddled presses its keys and reads its screen. No model turn ever runs there: a UserPromptSubmit hook
//! writes what would be sent to `said` and blocks it. Desktop widget only: the web page has no route to these commands.
//! shortcut: it reads Claude Code's screen (checked on 2.1.357), an update can move things; replace it if Claude Code offers dictation to other programs.
use super::*;
use serde_json::json;
use std::os::unix::fs::DirBuilderExt;
use std::process::Child;
use std::sync::atomic::AtomicBool;

const TICK: Duration = Duration::from_millis(50);
const CLOSED: &str = "Claude's dictation has closed: click the microphone to start it again";

/// How Claude Code's messages about dictation begin. Its other hints show in the same place.
const ABOUT: [&str; 6] = ["No audio", "No speech", "dictation stopped", "Dictation", "Voice", "Microphone"];

#[derive(Default)]
pub struct Dictation {
    /// On in the settings, and it can run here: the widget shows the microphone.
    ready: AtomicBool,
    /// Held while the ear opens or closes and while a recording starts or stops: they never overlap.
    now: Mutex<Now>,
}

/// The last recording's number, and whether it still runs.
#[derive(Default)]
struct Now { ear: Option<Ear>, seq: u64, live: bool }

/// The hidden session: its folder, with the private tmux socket and `said`, and the process that ends it.
/// `guard` waits on a pipe from huddled, so the session closes with huddled however huddled ends.
struct Ear { dir: PathBuf, guard: Child }

/// What the ear's screen says.
#[derive(Debug, Default, PartialEq)]
struct Screen { rec: bool, busy: bool, notice: String, text: String }

/// None: the input box is not there.
fn read(pane: &str) -> Option<Screen> {
    let lines: Vec<&str> = pane.lines().collect();
    let at = lines.iter().rposition(|l| l.starts_with('❯'))?;
    let rule = |l: &&&str| l.starts_with("──");
    let text = lines[at..].iter().take_while(|l| !rule(l)).map(|l| l.trim_start_matches('❯').trim()).collect::<Vec<_>>().join(" ");
    // The state sits at the far right: just above the box, or in the lines below it while Claude Code has something else to tell.
    // What you say is inside the box, and the conversation starts at the left.
    let above = lines[..at].iter().rev().skip_while(rule).find(|l| !l.trim().is_empty());
    let below = lines[at..].iter().skip_while(|l| !rule(l));
    let states: Vec<&str> = above.into_iter().chain(below).filter_map(|l| l.trim_end().rsplit_once(&" ".repeat(100))).map(|(_, s)| s.trim()).collect();
    let shows = |begin: &str| states.iter().any(|s| s.starts_with(begin));
    Some(Screen {
        rec: shows("● REC"),
        busy: shows("Transcribing"),
        // "text kept · enter to send · dictation stopped after 1m with no new words": only the last part is about us
        notice: states.iter().flat_map(|s| s.split(" · ")).find(|p| ABOUT.iter().any(|a| p.starts_with(a))).unwrap_or_default().into(),
        text: if text.starts_with("Try \"") { String::new() } else { text.trim().into() }, // an empty box shows an example
    })
}

/// Claude Code asks once whether to trust a folder, with "No" selected first: the key that leads to "Yes".
fn trust(pane: &str) -> Option<&'static str> {
    let yes = pane.lines().find(|l| l.contains("Yes, I trust this folder"))?;
    Some(if yes.trim_start().starts_with('❯') { "Enter" } else { "Down" })
}

/// `prog` without what a Claude Code or tmux session around huddled left in the environment.
fn clean(prog: &str) -> Command {
    let mut c = Command::new(prog);
    for (k, _) in env::vars_os() {
        if ["CLAUDECODE", "CLAUDE_CODE", "TMUX"].iter().any(|p| k.to_string_lossy().starts_with(p)) {
            c.env_remove(k);
        }
    }
    c
}

/// Why dictation cannot run on this PC, if it cannot. Claude Code's voice takes a claude.ai account, not an API key.
fn missing() -> Option<&'static str> {
    let path = env::var("PATH").unwrap_or_default();
    if act::which(&path, "tmux").is_none() {
        return Some("Dictation needs tmux");
    }
    let Some(claude) = act::which(&path, "claude") else { return Some("Dictation needs Claude Code") };
    let out = clean(&claude.to_string_lossy()).args(["--setting-sources", "", "auth", "status"]).stdin(Stdio::null()).output();
    (!out.is_ok_and(|o| signed_in(&o.stdout))).then_some("Dictation needs Claude Code signed in to a claude.ai account")
}

fn signed_in(status: &[u8]) -> bool {
    serde_json::from_slice(status).is_ok_and(|v: serde_json::Value| v["loggedIn"] == true && v["authMethod"] == "claude.ai")
}

/// Always the same folder: Claude Code remembers each folder it was told to trust. In memory (tmpfs), for this user only.
fn dir() -> PathBuf {
    PathBuf::from(env::var("XDG_RUNTIME_DIR").unwrap_or_default()).join("agent-huddle-dictation")
}

/// Ends a session that a crash left behind.
fn sweep() {
    if dir().exists() {
        let _ = Command::new("tmux").arg("-S").arg(dir().join("sock")).arg("kill-server").output();
        let _ = fs::remove_dir_all(dir());
    }
}

/// Runs in the ear's folder. When the microphone goes away, the audio library fills stderr without end: that would ruin the
/// screen, so it goes to a pipe that is always read, and the first line leaves the file `lost`.
const RUN: &str = r#"mkfifo err; while grep -qm1 'Audio capture error'; do : > lost; done < err & exec "$@" 2> err"#;

impl Ear {
    fn open(language: &str) -> Result<Self, String> {
        sweep();
        let dir = dir();
        let io = |e: std::io::Error| format!("Claude's dictation: {e}");
        fs::DirBuilder::new().mode(0o700).create(&dir).map_err(io)?;
        fs::write(dir.join("conf"), "set -g status off\nset -g focus-events on\nset -g remain-on-exit on\n").map_err(io)?;
        let settings = json!({
            "voice": { "enabled": true, "mode": "tap" }, "language": language.to_lowercase(), "prefersReducedMotion": true, "spinnerTipsEnabled": false,
            "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "cat > said.tmp && mv said.tmp said; exit 2" }] }] },
        });
        fs::write(dir.join("settings.json"), settings.to_string()).map_err(io)?;
        // The trap: when systemd stops huddled it signals this process too, and the cleaning is still to be done.
        let guard = Command::new("sh").args(["-c", r#"trap '' INT TERM; cat; tmux -S "$0/sock" kill-server; rm -rf "$0""#]).arg(&dir).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(io)?;
        let ear = Self { dir, guard };
        // The pane is wide so that the text does not wrap. Were the hook ever to fail: no tools, the smallest model.
        let out = clean("tmux").env("CLAUDE_CODE_SKIP_PROMPT_HISTORY", "1").arg("-S").arg(ear.dir.join("sock")).arg("-f").arg(ear.dir.join("conf"))
            .args(["new-session", "-d", "-s", "ear", "-x", "2000", "-y", "30", "-c"]).arg(&ear.dir)
            .args(["sh", "-c", RUN, "sh", "claude", "--setting-sources", "", "--settings", "settings.json", "--strict-mcp-config", "--tools", "", "--model", "haiku"])
            .output().map_err(io)?;
        if !out.status.success() {
            return Err(format!("Claude's dictation: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        for _ in 0..400 {
            let pane = ear.pane()?;
            if let Some(key) = trust(&pane) {
                ear.key(key)?; // the folder is ours and holds only the files above
                thread::sleep(TICK * 4);
            } else if read(&pane).is_some() {
                return Ok(ear);
            }
            thread::sleep(TICK);
        }
        Err("Claude's dictation did not open: run claude in a terminal to see why".into())
    }
    fn tmux(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new("tmux").arg("-S").arg(self.dir.join("sock")).args(args).output().map_err(|e| format!("Claude's dictation: {e}"))?;
        if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into()) } else { Err(CLOSED.into()) }
    }
    /// The screen, or an error when Claude Code is gone.
    fn pane(&self) -> Result<String, String> {
        let dead = self.tmux(&["display-message", "-p", "-t", "ear", "#{?pane_dead,status #{pane_dead_status} signal #{pane_dead_signal},}"])?;
        if !dead.trim().is_empty() {
            eprintln!("huddled: Claude's dictation closed by itself: {}", dead.trim());
            return Err(CLOSED.into());
        }
        self.tmux(&["capture-pane", "-p", "-t", "ear"])
    }
    fn screen(&self) -> Result<Screen, String> {
        for _ in 0..20 {
            if let Some(s) = read(&self.pane()?) {
                return Ok(s);
            }
            thread::sleep(TICK);
        }
        Err(CLOSED.into()) // no input box for a second: something else is open there
    }
    fn key(&self, key: &str) -> Result<(), String> {
        self.tmux(&["send-keys", "-t", "ear", key]).map(drop)
    }
    fn lost(&self) -> bool {
        self.dir.join("lost").exists()
    }
    /// What Claude submitted. It does not stay on disk.
    fn said(&self) -> Option<String> {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(self.dir.join("said")).ok()?).ok()?;
        let _ = fs::remove_file(self.dir.join("said"));
        Some(v["prompt"].as_str()?.trim().into())
    }
    fn start(&self) -> Result<(), String> {
        for _ in 0..100 {
            if !self.screen()?.busy {
                break;
            }
            thread::sleep(TICK); // after Esc Claude still transcribes for a moment, and Space does nothing
        }
        let _ = fs::remove_file(self.dir.join("said"));
        let _ = fs::remove_file(self.dir.join("lost"));
        self.tmux(&["send-keys", "-t", "ear", "-N", "8", "C-u"])?; // Space records only in an empty box. One C-u empties a single row; ten minutes of talk, the most there can be, fill five
        thread::sleep(TICK);
        self.key("Space")?;
        let mut s = Screen::default();
        for _ in 0..60 {
            s = self.screen()?;
            if s.rec {
                return Ok(());
            }
            thread::sleep(TICK);
        }
        Err(if s.notice.is_empty() { "Claude's dictation did not start: try again".into() } else { s.notice })
    }
    /// Ends the recording: Space submits it, Escape throws it away. Claude does not hear a key in the first 150 ms or so of a
    /// recording, and the microphone would stay open: so again until it stops. Never in an idle session, where a second Escape opens a menu.
    fn halt(&self, key: &str) -> Result<(), String> {
        for i in 0..60 {
            if !self.screen()?.rec {
                return Ok(());
            }
            if i % 5 == 0 {
                self.key(key)?;
            }
            thread::sleep(TICK);
        }
        Err("Claude's dictation did not stop: it was closed".into())
    }
    /// All that was said, and Claude's message if the recording went wrong. Claude submits three words or more by itself. Fewer, or
    /// a recording that ended by itself, stay in the box and are read there: Enter would submit "exit", which closes the session.
    fn finish(&self) -> Result<(String, Option<String>), String> {
        let mut note = self.lost().then(|| "The microphone was lost: what was heard so far is kept".to_string());
        self.halt("Space")?;
        let mut idle = 0;
        for _ in 0..200 {
            thread::sleep(TICK);
            if let Some(text) = self.said() {
                return Ok((text, note));
            }
            let s = self.screen()?;
            if s.rec || s.busy {
                idle = 0;
                continue;
            }
            if !s.notice.is_empty() {
                note.get_or_insert(s.notice);
            }
            idle += 1;
            if idle >= if s.text.is_empty() { 14 } else { 4 } {
                return Ok((s.text, note));
            }
        }
        Ok((String::new(), note))
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        drop(self.guard.stdin.take());
        let _ = self.guard.wait();
    }
}

/// Opens or closes the ear after a change of the settings, and at start. A recording that runs ends with the words heard so far.
pub fn follow_settings(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let d = app.state::<Dictation>();
        let mut now = d.now.lock().unwrap();
        let c = conf(&app); // read under the lock: the last change wins
        let why = if c.dictation { missing() } else { None };
        let on = c.dictation && why.is_none();
        d.ready.store(on, Ordering::Relaxed);
        let _ = app.emit("dictation-ready", on);
        if std::mem::take(&mut now.live) {
            let _ = app.emit("dictation", json!({ "seq": now.seq, "over": true }));
        }
        now.ear = None;
        if !on {
            sweep();
        } else {
            match Ear::open(&c.dictation_language) {
                Ok(ear) => now.ear = Some(ear),
                Err(e) => eprintln!("huddled: {e}"), // the next click tries again
            }
        }
        if let Some(why) = why {
            eprintln!("huddled: {why}");
            let _ = app.emit("toast", why);
        }
    });
}

#[tauri::command]
pub fn dictation_ready(d: tauri::State<Dictation>) -> bool {
    d.ready.load(Ordering::Relaxed)
}

/// Opens the microphone; answers the number its `dictation` events carry: `text` as you talk, `over` when it stopped by itself.
#[tauri::command]
pub async fn dictation_start(app: AppHandle, id: String) -> Result<u64, String> {
    gate(&app)?;
    find(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let d = app.state::<Dictation>();
        let mut now = d.now.lock().unwrap();
        if !d.ready.load(Ordering::Relaxed) {
            return Err("Dictation is off".into());
        }
        let ear = match now.ear.take() {
            Some(ear) if ear.pane().is_ok() => ear,
            old => {
                drop(old);
                Ear::open(&conf(&app).dictation_language)?
            }
        };
        if std::mem::take(&mut now.live) {
            ear.halt("Escape")?; // one microphone
        }
        ear.start()?; // on an error the ear closes here, and the next click opens a new one
        *now = Now { ear: Some(ear), seq: now.seq + 1, live: true };
        let (seq, app) = (now.seq, app.clone());
        thread::spawn(move || follow(&app, seq));
        Ok(seq)
    }).await.map_err(|e| e.to_string())?
}

/// Tells the widget what recording `seq` hears, until it ends.
fn follow(app: &AppHandle, seq: u64) {
    let mut last = String::new();
    loop {
        thread::sleep(TICK);
        let d = app.state::<Dictation>();
        let now = d.now.lock().unwrap();
        let Some(ear) = now.ear.as_ref().filter(|_| now.live && now.seq == seq) else { return };
        match ear.screen() {
            Ok(s) if s.rec && !ear.lost() => {
                if s.text != last {
                    let _ = app.emit("dictation", json!({ "seq": seq, "text": s.text }));
                    last = s.text;
                }
            }
            _ => return drop(app.emit("dictation", json!({ "seq": seq, "over": true }))),
        }
    }
}

/// Closes the microphone of recording `seq`. `keep`: answers all that was said, and a message if something went wrong; without it
/// the recording is thrown away.
#[tauri::command]
pub async fn dictation_stop(app: AppHandle, seq: u64, keep: bool) -> Result<(String, Option<String>), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = app.state::<Dictation>();
        let mut now = d.now.lock().unwrap();
        if !now.live || seq != now.seq {
            return Ok(Default::default());
        }
        now.live = false;
        let Some(ear) = &now.ear else { return Ok(Default::default()) };
        let done = if keep { ear.finish() } else { ear.halt("Escape").map(|()| Default::default()) };
        if done.is_err() {
            now.ear = None; // the microphone must not stay open; the next click opens a new session
        }
        done
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bottom of real screens of Claude Code 2.1.357, taken from the hidden session (2000 columns).
    macro_rules! real {
        ($name:literal) => { read(include_str!(concat!("../../../tests/fixtures/dictation/", $name, ".txt"))).unwrap() };
    }

    #[test]
    fn real_screens() {
        let s = real!("recording");
        assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (true, false, "", "lance les tests et"));
        let s = real!("transcribing");
        assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (false, true, "", "lance les tests et fait un commit."));
        assert_eq!(real!("idle"), Screen::default()); // the example in the box is not something you said
        for (s, rec) in [(real!("recording-footer"), true), (real!("transcribing-footer"), false)] {
            assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (rec, !rec, "", "Lance les tests et fais un commit."));
        }
        let s = real!("message");
        assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (false, false, "dictation stopped: lost the microphone", ""));
        assert_eq!(real!("message-connection").notice.split(':').next(), Some("Voice stream error"));
        let s = real!("message-kept");
        assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (false, false, "dictation stopped after 1m with no new words", "Lance les tests et fais un commit."));
        let s = real!("hint"); // other hints show where the messages do; the words of a blocked prompt come back into the box
        assert_eq!((s.rec, s.busy, s.notice.as_str(), s.text.as_str()), (false, false, "", "corrige le bug."));
        let ask = include_str!("../../../tests/fixtures/dictation/trust.txt");
        assert_eq!((read(ask), trust(ask)), (None, Some("Down")));
        assert_eq!(trust(&ask.replace(" ❯ No", "   No").replace("   Yes", " ❯ Yes")), Some("Enter"));
    }

    #[test]
    fn the_state_is_never_taken_from_what_you_say() {
        let rule = "─".repeat(2000);
        let s = read(&format!("{}\n{rule}\n❯\u{a0}● REC · tap to send\n  Transcribing…\n{rule}\n", " ".repeat(1998))).unwrap();
        assert_eq!((s.rec, s.busy, s.text.as_str()), (false, false, "● REC · tap to send Transcribing…"));
        assert_eq!(read(&format!("● REC\n{rule}\n❯\n")), Some(Screen::default())); // a line of the conversation
        assert_eq!(read("shell gone"), None);
    }

    #[test]
    fn only_a_claude_ai_account() {
        assert!(signed_in(br#"{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}"#));
        for no in [r#"{"loggedIn": true, "authMethod": "api_key"}"#, r#"{"loggedIn": false, "authMethod": "none"}"#, ""] {
            assert!(!signed_in(no.as_bytes()), "{no}");
        }
    }
}
