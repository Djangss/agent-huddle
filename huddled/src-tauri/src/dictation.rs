//! Demo: dictation into the reply box, written by Claude's own speech to text. An idle Claude Code session with `/voice` on
//! ("the ear", started by scripts/dictation-demo) records and transcribes; huddled presses its keys and reads its screen.
//! No model turn ever runs there: a UserPromptSubmit hook writes what would be sent to `said` and blocks it.
//! shortcut: it reads Claude Code's screen (checked on 2.1.357), an update can move things; replace it if Claude Code offers dictation to other programs.
use super::*;
use serde_json::json;
use std::path::PathBuf;

const TICK: Duration = Duration::from_millis(50);

/// How Claude Code's messages about dictation begin. Its other hints show in the same place.
const ABOUT: [&str; 6] = ["No audio", "No speech", "dictation stopped", "Dictation", "Voice", "Microphone"];

/// The last recording's number, and whether it still runs. Held while one starts or stops: they never overlap.
#[derive(Default)]
pub struct Dictation(Mutex<(u64, bool)>);

/// The ear's folder: `tmux` (a wrapper on its private server) and `said`. Unset (every normal install): no mic button.
#[derive(Clone)]
struct Ear(PathBuf);

/// What the ear's screen says. `text` means something only while `rec`: an idle box shows an example prompt.
#[derive(Debug, Default, PartialEq)]
struct Screen { rec: bool, busy: bool, notice: String, text: String }

fn read(pane: &str) -> Screen {
    let lines: Vec<&str> = pane.lines().collect();
    let Some(at) = lines.iter().rposition(|l| l.starts_with('❯')) else { return Screen::default() };
    let rule = |l: &&&str| l.starts_with("──");
    let text = lines[at..].iter().take_while(|l| !rule(l)).map(|l| l.trim_start_matches('❯').trim()).collect::<Vec<_>>().join(" ");
    // The state sits at the far right, just above the box; the conversation starts at the left.
    let above = lines[..at].iter().rev().skip_while(rule).find(|l| !l.trim().is_empty()).filter(|l| l.starts_with(&" ".repeat(100))).map_or("", |l| l.trim());
    Screen { rec: above.starts_with("● REC"), busy: above.starts_with("Transcribing"), notice: if ABOUT.iter().any(|a| above.starts_with(a)) { above.into() } else { String::new() }, text: text.trim().into() }
}

impl Ear {
    fn new() -> Option<Self> {
        env::var_os("HUDDLE_EAR").filter(|v| !v.is_empty()).map(|v| Self(v.into()))
    }
    fn tmux(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(self.0.join("tmux")).args(args).output().map_err(|e| format!("Claude's dictation: {e}"))?;
        if !out.status.success() {
            return Err("Claude's dictation has closed: start the demo again".into());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into())
    }
    fn screen(&self) -> Result<Screen, String> {
        self.tmux(&["capture-pane", "-p", "-t", "ear"]).map(|p| read(&p))
    }
    fn key(&self, key: &str) -> Result<(), String> {
        self.tmux(&["send-keys", "-t", "ear", key]).map(drop)
    }
    fn said(&self) -> Option<String> {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(self.0.join("said")).ok()?).ok()?;
        Some(v["prompt"].as_str()?.trim().into())
    }
    /// Recording only starts on an empty box.
    fn clear(&self) -> Result<(), String> {
        let _ = std::fs::remove_file(self.0.join("said"));
        self.tmux(&["send-keys", "-t", "ear", "-N", "8", "C-u"])?; // one empties a single row; ten minutes of talk, the most there can be, fill five
        std::thread::sleep(TICK);
        Ok(())
    }
    fn start(&self) -> Result<(), String> {
        for _ in 0..60 {
            if !self.screen()?.busy {
                break;
            }
            std::thread::sleep(TICK); // after Esc Claude still transcribes for a moment, and Space does nothing
        }
        self.clear()?;
        self.key("Space")?;
        let mut s = Screen::default();
        for _ in 0..60 {
            s = self.screen()?;
            if s.rec {
                return Ok(());
            }
            std::thread::sleep(TICK);
        }
        Err(if s.notice.is_empty() { "Claude's dictation did not start".into() } else { s.notice })
    }
    /// Three words or more: Claude submits them itself. Fewer, or a recording that ended by itself, wait for Enter.
    fn finish(&self) -> Result<String, String> {
        if self.screen()?.rec {
            self.key("Space")?;
        }
        let (mut idle, mut notice) = (0, String::new());
        for _ in 0..200 {
            std::thread::sleep(TICK);
            if let Some(text) = self.said() {
                return Ok(text);
            }
            let s = self.screen()?;
            if s.rec || s.busy {
                idle = 0;
                continue;
            }
            idle += 1;
            if !s.notice.is_empty() {
                notice = s.notice;
            }
            if idle == 4 {
                self.key("Enter")?;
            }
            if idle == 14 {
                break;
            }
        }
        if notice.is_empty() { Ok(String::new()) } else { Err(notice) }
    }
}

#[tauri::command]
pub fn dictation_ready() -> bool {
    Ear::new().is_some()
}

/// Opens the microphone; answers the number its `dictation` events carry: `text` as you talk, `over` when Claude stopped by itself.
#[tauri::command]
pub async fn dictation_start(app: AppHandle, id: String) -> Result<u64, String> {
    let ear = Ear::new().ok_or("no dictation")?;
    gate(&app)?;
    find(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Dictation>();
        let mut d = state.0.lock().unwrap();
        if std::mem::take(&mut d.1) {
            ear.key("Escape")?; // one microphone
            std::thread::sleep(TICK);
        }
        ear.start()?;
        *d = (d.0 + 1, true);
        let (seq, app) = (d.0, app.clone());
        std::thread::spawn(move || {
            let mut last = String::new();
            while *app.state::<Dictation>().0.lock().unwrap() == (seq, true) {
                match ear.screen() {
                    Ok(s) if s.rec => {
                        if s.text != last {
                            let _ = app.emit("dictation", json!({ "seq": seq, "text": s.text }));
                            last = s.text;
                        }
                    }
                    _ => {
                        let _ = app.emit("dictation", json!({ "seq": seq, "over": true }));
                        return;
                    }
                }
                std::thread::sleep(TICK);
            }
        });
        Ok(seq)
    }).await.map_err(|e| e.to_string())?
}

/// Closes the microphone of recording `seq` (0: whichever runs). `keep`: answers all that was said; without it the recording is thrown away.
#[tauri::command]
pub async fn dictation_stop(app: AppHandle, seq: u64, keep: bool) -> Result<String, String> {
    let ear = Ear::new().ok_or("no dictation")?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Dictation>();
        let mut d = state.0.lock().unwrap();
        if !d.1 || (seq != 0 && seq != d.0) {
            return Ok(String::new());
        }
        d.1 = false;
        if keep { ear.finish() } else { ear.key("Escape").map(|_| String::new()) }
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Laid out like the real screen of Claude Code 2.1.357 in a 2000-column pane.
    fn pane(state: &str, input: &str) -> String {
        let rule = "─".repeat(2000);
        format!("▝▜██████▀  Haiku 5.5\n\n{:>1998}\n{rule}\n❯\u{a0}{input}\n{rule}\n  ⏵⏵ auto mode on (shift+tab to cycle)\n\n", state)
    }

    #[test]
    fn screen_of_the_ear() {
        let s = read(&pane("● REC · tap to send", "corrige le bug\n  dans le middleware"));
        assert_eq!((s.rec, s.busy, s.text.as_str()), (true, false, "corrige le bug dans le middleware"));
        assert_eq!(read(&pane("● REC · tap to send", "")).text, "");
        assert!(read(&pane("Transcribing…", "corrige")).busy);
        let s = read(&pane("dictation stopped: lost the microphone", "Try \"fix lint errors\""));
        assert_eq!((s.rec, s.busy, s.notice.as_str()), (false, false, "dictation stopped: lost the microphone"));
        assert_eq!(read(&pane("ctrl+y to paste deleted text", "")).notice, "");
        // What you say, or an older line of the conversation, is never taken for the state.
        assert!(!read(&pane("", "● REC · tap to send")).rec);
        assert_eq!(read(&format!("● REC\n{}\n❯\n", "─".repeat(2000))), Screen::default());
        assert_eq!(read("shell gone"), Screen::default());
    }
}
