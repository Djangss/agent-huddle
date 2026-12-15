//! Change the model or effort of one running session: type `/model` or `/effort` into its pane, read the result there,
//! then put back the default for new sessions, which Claude Code overwrites on every switch (checked on 2.1.347).
use crate::act::{send_text, tmux};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// No Fable: without usage credits `/model fable` opens a billing dialog, which nobody can answer from the sheet.
pub const MODELS: [&str; 3] = ["haiku", "sonnet", "opus"];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const TIMEOUT: Duration = Duration::from_secs(6);

/// The slash command for exactly one known model or effort; anything else is refused.
pub fn command(model: Option<&str>, effort: Option<&str>) -> Result<String, String> {
    match (model, effort) {
        (Some(m), None) if MODELS.contains(&m) => Ok(format!("/model {m}")),
        (None, Some(e)) if EFFORTS.contains(&e) => Ok(format!("/effort {e}")),
        _ => Err("unknown model or effort".into()),
    }
}

#[derive(Debug, PartialEq)]
pub enum Seen {
    Pending,
    /// "Switch model?" is open with "Yes" selected.
    Dialog,
    /// What the session now uses, as printed ("Haiku 5.5", "low").
    Done(String),
    Refused(String),
}

/// What the pane says about `cmd`. Only the last typed line counts, so the result of an earlier command is never taken for this one's.
pub fn seen(screen: &str, cmd: &str) -> Seen {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if cmd.starts_with("/model ") && lines.contains(&"Switch model?") && lines.iter().any(|l| l.starts_with("❯ 1. Yes, switch to ")) {
        return Seen::Dialog;
    }
    let typed = |l: &str| l.strip_prefix('❯').map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let Some((at, last)) = lines.iter().enumerate().rev().find_map(|(i, l)| Some((i, typed(l)?))) else { return Seen::Pending };
    let Some(out) = lines.get(at + 1).and_then(|l| l.strip_prefix('⎿')).map(str::trim).filter(|_| last == cmd) else { return Seen::Pending };
    match out.strip_prefix("Set model to ").or(out.strip_prefix("Set effort level to ")) {
        Some(v) => Seen::Done(v.split(" and saved").next().unwrap_or(v).split(" (").next().unwrap_or(v).trim_matches('`').into()),
        None => Seen::Refused(out.into()),
    }
}

fn settings_path() -> PathBuf {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    dir.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude")).join("settings.json")
}

/// The settings object; a missing file is an empty one, a broken one is an error (we could not put it back).
fn read(path: &Path) -> Result<Value, String> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).ok().filter(Value::is_object).ok_or_else(|| "settings.json is not valid JSON".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Object(Map::new())),
        Err(e) => Err(format!("settings.json: {e}")),
    }
}

/// Put `key` back to what it was in `before` (removed when it was absent); every other key stays as it is now.
// shortcut: another session saving between our read and rename loses its change, fix when Claude Code gets a session-only switch.
pub fn restore(path: &Path, before: &Value, key: &str) -> Result<(), String> {
    let mut now = read(path)?;
    if now.get(key) == before.get(key) {
        return Ok(());
    }
    let o = now.as_object_mut().ok_or("settings.json is not an object")?;
    match before.get(key) {
        Some(v) => drop(o.insert(key.into(), v.clone())),
        None => drop(o.shift_remove(key)),
    }
    let target = std::fs::canonicalize(path).map_err(|e| e.to_string())?; // through a symlink, not over it
    let tmp = target.with_extension("json.huddle-tmp");
    let write = || {
        std::fs::write(&tmp, serde_json::to_string_pretty(&now)? + "\n")?;
        std::fs::set_permissions(&tmp, std::fs::metadata(&target)?.permissions())?;
        std::fs::rename(&tmp, &target)
    };
    write().map_err(|e: std::io::Error| {
        let _ = std::fs::remove_file(&tmp);
        format!("could not put your default back in settings.json: {e}")
    })
}

/// Type `cmd` (from `command`) into `pane` and wait for its result. Returns the effort in use afterwards, when known.
pub fn switch(pane: &str, cmd: &str) -> Result<Option<String>, String> {
    static ONE: Mutex<()> = Mutex::new(()); // two switches at once would save each other's value as the default
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let path = settings_path();
    let before = read(&path)?;
    let key = if cmd.starts_with("/model ") { "model" } else { "modelSettings" };
    send_text(pane, cmd)?;
    let result = wait(pane, cmd);
    // The file may be written just after the result shows; it does not change at all when the value already was the default.
    let t = Instant::now();
    while read(&path).is_ok_and(|n| n.get(key) == before.get(key)) && t.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(50));
    }
    restore(&path, &before, key)?;
    let set = result?;
    if key == "modelSettings" {
        return Ok(Some(set));
    }
    let id = format!("claude-{}", set.to_lowercase().replace([' ', '.'], "-"));
    Ok(before["modelSettings"][id.as_str()]["effortLevel"].as_str().map(Into::into))
}

fn wait(pane: &str, cmd: &str) -> Result<String, String> {
    let (t, mut confirmed) = (Instant::now(), false);
    while t.elapsed() < TIMEOUT {
        std::thread::sleep(Duration::from_millis(150));
        match seen(&tmux(&["capture-pane", "-p", "-t", pane])?, cmd) {
            Seen::Dialog if !confirmed => {
                tmux(&["send-keys", "-t", pane, "Enter"])?;
                confirmed = true;
            }
            Seen::Done(v) => return Ok(v),
            Seen::Refused(e) => return Err(e),
            _ => {}
        }
    }
    Err("no answer from the session: check its terminal".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_known_names() {
        for m in MODELS {
            assert_eq!(command(Some(m), None), Ok(format!("/model {m}")));
        }
        for e in EFFORTS {
            assert_eq!(command(None, Some(e)), Ok(format!("/effort {e}")));
        }
        for bad in ["", "Opus", "opus\n", "opus; ls", "claude-opus-5-5", "fable"] {
            assert!(command(Some(bad), None).is_err() && command(None, Some(bad)).is_err(), "{bad:?}");
        }
        assert!(command(None, None).is_err() && command(Some("opus"), Some("low")).is_err());
    }

    #[test]
    fn reads_the_result_under_our_command() {
        let done = "❯ /model haiku\n  ⎿  Set model to Haiku 5.5 and saved as your default for new sessions\n────\n❯ \n────";
        assert_eq!(seen(done, "/model haiku"), Seen::Done("Haiku 5.5".into()));
        assert_eq!(seen(done, "/model opus"), Seen::Pending);
        let effort = "❯ /effort low\n  ⎿  Set effort level to low (saved as your default for new sessions): Quick\n❯\u{a0}\n";
        assert_eq!(seen(effort, "/effort low"), Seen::Done("low".into()));
        // Typed but not run yet, and an older run of the same command above a newer one.
        assert_eq!(seen("────\n❯ /effort low\n────", "/effort low"), Seen::Pending);
        assert_eq!(seen(&format!("{effort}❯ /effort high\n  ⎿  Set effort level to high (x)\n❯ "), "/effort low"), Seen::Pending);
        assert_eq!(seen("❯ /model opus\n  ⎿  Kept model as Haiku 5.5\n❯ ", "/model opus"), Seen::Refused("Kept model as Haiku 5.5".into()));
    }

    #[test]
    fn confirms_only_the_model_dialog() {
        let dialog = "▔▔▔\n  Switch model?\n  Your next response will be slower and use more tokens\n  ❯ 1. Yes, switch to Haiku 5.5\n    2. No, go back\n  enter to confirm · esc to cancel";
        assert_eq!(seen(dialog, "/model haiku"), Seen::Dialog);
        assert_eq!(seen(dialog, "/effort low"), Seen::Pending);
        assert_eq!(seen(&dialog.replace("❯ 1.", "  1.").replace("  2. No", "❯ 2. No"), "/model haiku"), Seen::Pending);
        assert_eq!(seen("Bash command\n rm -rf x\n Do you want to proceed?\n ❯ 1. Yes\n   2. No", "/model haiku"), Seen::Pending);
    }

    /// Real switches in a throwaway session at its prompt: `HUDDLE_REAL_PANE=%N cargo test -p huddle-core real_switch -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_switch() {
        let pane = std::env::var("HUDDLE_REAL_PANE").unwrap();
        let before = read(&settings_path()).unwrap();
        for (m, e) in MODELS.map(|m| (Some(m), None)).into_iter().chain(EFFORTS.map(|e| (None, Some(e)))) {
            let cmd = command(m, e).unwrap();
            println!("{cmd}: {:?}", switch(&pane, &cmd).unwrap());
            assert_eq!(read(&settings_path()).unwrap(), before);
        }
    }

    #[test]
    fn restores_only_its_key_through_a_symlink() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("huddle-switch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (real, link) = (d.join("real.json"), d.join("settings.json"));
        let _ = std::fs::remove_file(&link);
        std::fs::write(&real, "{\"z\":1,\"model\":\"haiku\",\"a\":2}").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        restore(&link, &json!({"z": 0, "model": "opus"}), "model").unwrap();
        let text = std::fs::read_to_string(&real).unwrap();
        assert_eq!(text, "{\n  \"z\": 1,\n  \"model\": \"opus\",\n  \"a\": 2\n}\n"); // other keys and the order are kept
        assert!(link.is_symlink());
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        restore(&link, &json!({}), "model").unwrap(); // absent before: removed again
        assert_eq!(read(&link).unwrap(), json!({"z": 1, "a": 2}));
        std::fs::write(&real, "{ broken").unwrap();
        assert!(restore(&link, &json!({}), "model").is_err());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "{ broken");
        assert_eq!(read(&d.join("none.json")).unwrap(), json!({}));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
