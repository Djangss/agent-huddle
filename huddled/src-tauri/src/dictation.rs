//! Dictation into the reply box, written by Claude Code's own speech to text. A hidden Claude Code session with voice on ("the ear")
//! records and transcribes; huddled presses its keys and reads its screen. No model turn ever runs there: a UserPromptSubmit hook
//! writes what would be sent to `said` and blocks it. The widget's session stays open and hears the PC's microphone. The web page gets
//! a second one for each recording, which hears only the sound the page sends.
//! shortcut: it reads Claude Code's screen (checked on 2.1.357), an update can move things; replace it if Claude Code offers dictation to other programs.
use super::*;
use serde_json::json;
use std::os::unix::fs::DirBuilderExt;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;
use tokio::sync::{mpsc::UnboundedSender, Semaphore};

const TICK: Duration = Duration::from_millis(50);
const LOST: &str = "The microphone was lost: what was heard so far is kept";
const CLOSED: &str = "Claude's dictation has closed: click the microphone to start it again";

/// How Claude Code's messages about dictation begin. Its other hints show in the same place.
const ABOUT: [&str; 6] = ["No audio", "No speech", "dictation stopped", "Dictation", "Voice", "Microphone"];

/// The folder of each hidden session. Always the same two: Claude Code remembers each folder it was told to trust.
const WIDGET: &str = "agent-huddle-dictation";
const PAGE: &str = "agent-huddle-dictation-page";

/// A page that sends no sound for this long is gone, even if its connection never closed.
const STALL: Duration = Duration::from_secs(5);
/// One tenth of a second of sound takes this long to play only when PipeWire stands still.
const STUCK: Duration = Duration::from_secs(3);
/// Claude Code stops a recording after ten minutes; this holds if it ever does not.
const LONGEST: Duration = Duration::from_secs(11 * 60);

pub struct Dictation {
    /// On in the settings, and it can run here: the widget shows the microphone.
    ready: AtomicBool,
    /// The same for the web page, which also needs PipeWire.
    pub page_ready: AtomicBool,
    /// One recording at a time for all web pages. Held until its session has closed.
    pub page: Arc<Semaphore>,
    /// Held while the ear opens or closes and while a recording starts or stops: they never overlap.
    now: Mutex<Now>,
}

impl Default for Dictation {
    fn default() -> Self {
        Self { ready: Default::default(), page_ready: Default::default(), page: Arc::new(Semaphore::new(1)), now: Default::default() }
    }
}

/// The last recording's number, and whether it still runs.
#[derive(Default)]
struct Now { ear: Option<Ear>, seq: u64, live: bool }

/// The hidden session: its folder, with the private tmux socket and `said`, and the process that ends it.
/// `guard` waits on a pipe from huddled, so the session closes with huddled however huddled ends. `mic`: where the page's sound goes.
struct Ear { dir: PathBuf, guard: Child, mic: Option<fs::File> }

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

/// In memory (tmpfs), for this user only.
fn dir(name: &str) -> PathBuf {
    PathBuf::from(env::var("XDG_RUNTIME_DIR").unwrap_or_default()).join(name)
}

/// Ends a session that a crash left behind.
fn sweep(name: &str) {
    let dir = dir(name);
    if dir.exists() {
        let _ = Command::new("tmux").arg("-S").arg(dir.join("sock")).arg("kill-server").output();
        let _ = fs::remove_dir_all(dir);
    }
}

/// The page's sound needs a pw-cat that reads raw sound.
fn pipewire() -> bool {
    Command::new("pw-cat").arg("--help").output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--raw"))
}

/// Runs in the ear's folder. When the microphone goes away, the audio library fills stderr without end: that would ruin the
/// screen, so it goes to a pipe that is always read, and the first line leaves the file `lost`.
const RUN: &str = r#"mkfifo err; while grep -qm1 'Audio capture error'; do : > lost; done < err & exec "$@" 2> err"#;

/// Ends the session when huddled closes the pipe. The trap: when systemd stops huddled it signals this process too, and the cleaning
/// is still to be done. With a `sound` pipe, it also plays it as a private stream: no device, so no other program sees a microphone,
/// and linked to nothing (`--target 0`) until Claude Code asks for it by name.
const GUARD: &str = r#"trap '' INT TERM
if [ -p "$0/sound" ]; then pw-cat -p --raw --format s16 --channels 1 --rate "$1" --target 0 -P "{ node.name = $2 node.dont-fallback = true node.dont-reconnect = true }" - < "$0/sound" & fi
cat; tmux -S "$0/sock" kill-server; kill -KILL $!; rm -rf "$0""#;

impl Ear {
    /// `rate`: it hears `mic`, at this many samples a second, instead of the PC's microphone.
    fn open(name: &str, language: &str, rate: Option<u32>) -> Result<Self, String> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        sweep(name);
        let dir = dir(name);
        let io = |e: std::io::Error| format!("Claude's dictation: {e}");
        fs::DirBuilder::new().mode(0o700).create(&dir).map_err(io)?;
        fs::write(dir.join("conf"), "set -g status off\nset -g focus-events on\nset -g remain-on-exit on\n").map_err(io)?;
        let settings = json!({
            "voice": { "enabled": true, "mode": "tap" }, "language": language.to_lowercase(), "prefersReducedMotion": true, "spinnerTipsEnabled": false,
            "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "cat > said.tmp && mv said.tmp said; exit 2" }] }] },
        });
        fs::write(dir.join("settings.json"), settings.to_string()).map_err(io)?;
        let mut tmux = clean("tmux");
        let stream = format!("{name}-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        if rate.is_some() {
            Command::new("mkfifo").arg(dir.join("sound")).output().map_err(io)?;
            // Three locks against the PC's real microphone: this audio config knows no other device than PipeWire, PipeWire may only link
            // our stream and fails without it, and PulseAudio is out of reach.
            fs::write(dir.join("asound.conf"), "pcm.!default { type pipewire }\nctl.!default { type pipewire }\n").map_err(io)?;
            tmux.env("ALSA_CONFIG_PATH", dir.join("asound.conf")).env("PULSE_SERVER", "unix:/nonexistent")
                .env("PIPEWIRE_ALSA", format!(r#"{{ target.object = "{stream}" node.dont-fallback = true node.dont-reconnect = true }}"#));
        }
        let guard = Command::new("sh").args(["-c", GUARD]).arg(&dir).args([&rate.unwrap_or_default().to_string(), &stream]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(io)?;
        let mut ear = Self { dir, guard, mic: None };
        if rate.is_some() {
            ear.mic = Some(fs::OpenOptions::new().write(true).open(ear.dir.join("sound")).map_err(io)?); // waits for the guard's end of it
        }
        // The pane is wide so that the text does not wrap. Were the hook ever to fail: no tools, the smallest model.
        let out = tmux.env("CLAUDE_CODE_SKIP_PROMPT_HISTORY", "1").arg("-S").arg(ear.dir.join("sock")).arg("-f").arg(ear.dir.join("conf"))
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
    /// The words so far; None once it has stopped by itself.
    fn hears(&self) -> Option<String> {
        self.screen().ok().filter(|s| s.rec && !self.lost()).map(|s| s.text)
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
        let mut note = None;
        // Asked at the end: Claude can stop a moment before the lost microphone is noted.
        let why = |note| if self.lost() { Some(LOST.to_string()) } else { note };
        self.halt("Space")?;
        let mut idle = 0;
        for _ in 0..200 {
            thread::sleep(TICK);
            if let Some(text) = self.said() {
                return Ok((text, why(note)));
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
                return Ok((s.text, why(note)));
            }
        }
        Ok((String::new(), why(note)))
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
        d.page_ready.store(on && pipewire(), Ordering::Relaxed);
        let _ = app.emit("dictation-ready", on);
        if std::mem::take(&mut now.live) {
            let _ = app.emit("dictation", json!({ "seq": now.seq, "over": true }));
        }
        now.ear = None;
        sweep(PAGE); // a page that records now gets the words heard so far
        if !on {
            sweep(WIDGET);
        } else {
            match Ear::open(WIDGET, c.dictation_language, None) {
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
    if !id.is_empty() {
        find(&app, &id)?; // "": the New session form, which has none yet
    }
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
                Ear::open(WIDGET, conf(&app).dictation_language, None)?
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
        let Some(text) = ear.hears() else { return drop(app.emit("dictation", json!({ "seq": seq, "over": true }))) };
        if text != last {
            let _ = app.emit("dictation", json!({ "seq": seq, "text": text }));
            last = text;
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

/// One recording for a web page, in a session of its own that has closed when this returns. `sound`: 16-bit mono at `rate`, then None to
/// stop and keep the words. `say` goes to that page only: `listening`, `text` as you talk, then `done` with what `dictation_stop`
/// answers, or `error`. When nobody listens to `say` any more, the recording is thrown away.
pub fn page(app: &AppHandle, rate: u32, sound: Receiver<Option<Vec<u8>>>, say: UnboundedSender<serde_json::Value>) {
    let last = match record(app, rate, sound, &say) {
        Ok(done) => json!({ "done": done }),
        Err(e) => json!({ "error": e }),
    };
    let _ = say.send(last);
}

fn record(app: &AppHandle, rate: u32, sound: Receiver<Option<Vec<u8>>>, say: &UnboundedSender<serde_json::Value>) -> Result<(String, Option<String>), String> {
    let on = || app.state::<Dictation>().page_ready.load(Ordering::Relaxed);
    let mut ear = Ear::open(PAGE, conf(app).dictation_language, Some(rate))?;
    if say.is_closed() || !on() {
        return Err("Dictation is off".into());
    }
    ear.start()?;
    let _ = say.send(json!({ "listening": true }));
    let (over, fed) = channel();
    let mic = ear.mic.take().ok_or(CLOSED)?;
    let writing = Arc::new(Mutex::new(None));
    let since = writing.clone();
    thread::spawn(move || feed(mic, rate, sound, over, &since));
    let (began, mut last, mut told) = (Instant::now(), String::new(), Instant::now());
    let mut why = None;
    while on() && began.elapsed() < LONGEST {
        match fed.recv_timeout(TICK) {
            // The pipe is full and nobody reads: PipeWire's clock is a sound device, and all of its sound stops if that device hangs.
            Err(RecvTimeoutError::Timeout) if writing.lock().unwrap().is_some_and(|t: Instant| t.elapsed() > STUCK) => {
                why = Some("The PC's sound system hangs: check its sound devices, then try again".into());
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
            end => {
                why = end.ok();
                break;
            }
        }
        if say.is_closed() {
            return Ok(Default::default());
        }
        let Some(text) = ear.hears() else { break };
        // At least once a second: that is how the page knows that the connection still works.
        if text != last || told.elapsed() > Duration::from_secs(1) {
            let _ = say.send(json!({ "text": text }));
            (last, told) = (text, Instant::now());
        }
    }
    if !on() {
        return Ok((String::new(), Some("Dictation was switched off".into()))); // its session may be closed already
    }
    let (text, note) = ear.finish()?;
    Ok((text, why.or(note)))
}

/// Plays the page's sound to Claude, and returns once the last of it was heard. Says why if the sound stopped coming.
fn feed(mut mic: impl std::io::Write, rate: u32, sound: Receiver<Option<Vec<u8>>>, over: Sender<String>, writing: &Mutex<Option<Instant>>) {
    let long = |bytes: usize| Duration::from_secs_f64(bytes as f64 / 2.0 / rate as f64);
    let cushion = vec![0; rate as usize * 2 * 3 / 10]; // 0.3 s
    let mut ends = Instant::now();
    let mut play = |s: &[u8]| {
        *writing.lock().unwrap() = Some(Instant::now());
        let played = mic.write_all(s).is_ok();
        *writing.lock().unwrap() = None;
        played
    };
    loop {
        match sound.recv_timeout(STALL) {
            Ok(Some(s)) => {
                // Silence first, at the start and after a gap: then sound that comes a little late leaves no hole in a word.
                if ends <= Instant::now() {
                    if !play(&cushion) { return drop(over.send(LOST.into())) }
                    ends = Instant::now() + long(cushion.len());
                }
                if !play(&s) { return drop(over.send(LOST.into())) }
                ends += long(s.len());
            }
            Err(RecvTimeoutError::Timeout) => return drop(over.send("No more sound came from this device: what was heard so far is kept".into())),
            _ => break,
        }
    }
    thread::sleep(ends.saturating_duration_since(Instant::now()) + TICK * 5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_sound_is_played_to_its_end() {
        let (tx, rx) = channel();
        let (over, fed) = channel();
        let mut out = Vec::new();
        for s in [Some(vec![1; 1600]), Some(vec![2; 1600]), None] {
            tx.send(s).unwrap();
        }
        let began = Instant::now();
        feed(&mut out, 16000, rx, over, &Mutex::new(None));
        assert!(began.elapsed() >= Duration::from_millis(400)); // the cushion and both pieces
        assert_eq!((out.len(), out[9599], out[9600], out[12799]), (9600 + 3200, 0, 1, 2));
        assert!(fed.recv().is_err()); // nothing to complain about
    }

    #[test]
    fn a_stream_that_is_gone_says_so() {
        let (tx, rx) = channel();
        let (over, fed) = channel();
        tx.send(Some(vec![1; 1600])).unwrap();
        feed(&mut [0u8; 0][..], 16000, rx, over, &Mutex::new(None)); // takes no byte, like a pipe that nobody reads any more
        assert_eq!(fed.recv().unwrap(), LOST);
    }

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
