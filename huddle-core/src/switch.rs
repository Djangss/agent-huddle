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

/// Codex efforts the picker shows on its first page; max and ultra sit behind "More reasoning…".
pub const CODEX_EFFORTS: [&str; 7] = ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];
const CODEX_EFFORT_ROWS: [&str; 7] = ["Low", "Medium", "High", "Extra high", "Max", "Ultra", "Persistent"];

/// A model Codex lists in its `/model` picker.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct CodexModel {
    pub slug: String,
    pub efforts: Vec<String>,
    pub name: String,
}

/// The models Codex's picker lists, from its own cache (`$CODEX_HOME/models_cache.json`); empty when it is missing.
pub fn codex_models() -> Vec<CodexModel> {
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"));
    let v: Value = std::fs::read(home.join("models_cache.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    visible_models(&v)
}

fn visible_models(v: &Value) -> Vec<CodexModel> {
    v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").filter_map(|m| {
        let levels = m["supported_reasoning_levels"].as_array();
        let efforts = CODEX_EFFORTS.iter().filter(|&&e| levels.is_some_and(|l| l.iter().any(|r| r["effort"] == e)))
            .map(|&e| e.to_string()).collect();
        Some(CodexModel { slug: m["slug"].as_str()?.into(), name: m["display_name"].as_str()?.into(), efforts })
    }).collect()
}

/// Rows of the open Codex picker titled `title`: (selected, label, current). Lines above the title never count.
pub fn codex_rows(screen: &str, title: &str) -> Option<Vec<(bool, String, bool)>> {
    let lines: Vec<&str> = screen.lines().collect();
    let at = lines.iter().rposition(|l| l.trim().starts_with(title))?;
    Some(lines[at + 1..].iter().filter_map(|l| {
        let l = l.trim();
        let sel = l.starts_with('›');
        let (n, rest) = l.trim_start_matches('›').trim_start().split_once(". ")?;
        n.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
        let label = rest.split("  ").next()?.trim();
        let current = label.ends_with("(current)");
        Some((sel, label.trim_end_matches("(current)").trim_end_matches("(default)").trim().to_string(), current))
    }).collect())
}

/// Move the picker's cursor onto the row `want` accepts, then press `key`.
fn codex_pick(pane: &str, title: &str, want: &dyn Fn(&str, bool) -> bool, key: &str) -> Result<(), String> {
    let (t, mut downs) = (Instant::now(), 0);
    while t.elapsed() < TIMEOUT {
        std::thread::sleep(Duration::from_millis(150));
        let screen = tmux(&["capture-pane", "-p", "-t", pane])?;
        let Some(rows) = codex_rows(&screen, title) else { continue };
        if key == "s" && !screen.contains("s session") {
            return Err("Codex does not offer a session-only switch here".into());
        }
        let (sel, target) = (rows.iter().position(|r| r.0), rows.iter().position(|r| want(&r.1, r.2)));
        let step = match (sel, target) {
            (Some(s), Some(g)) if s == g => return tmux(&["send-keys", "-t", pane, key]).map(drop),
            (Some(s), Some(g)) if g < s => "Up",
            _ if downs < 30 => "Down", // not on screen yet: the list scrolls
            _ => return Err(format!("Codex does not list that choice in {title}")),
        };
        downs += (step == "Down") as u32;
        tmux(&["send-keys", "-t", pane, step])?;
    }
    Err("no answer from the session: check its terminal".into())
}

/// Switch a Codex session to model `name` (as its picker shows it) and `effort`, for this session only
/// (the picker's "s", so config.toml keeps its default). Returns (model slug, effort) as Codex confirms them.
pub fn codex_switch(pane: &str, name: &str, effort: &str) -> Result<(String, String), String> {
    static PICKER: Mutex<()> = Mutex::new(());
    let _guard = PICKER.try_lock().map_err(|_| "another Codex switch is in progress")?;
    let row = CODEX_EFFORTS.iter().position(|e| *e == effort).map(|i| CODEX_EFFORT_ROWS[i]).ok_or("unknown effort")?;
    let run = || {
        send_text(pane, "/model")?;
        codex_pick(pane, "Select Model and Effort", &|l, _| l == name, "Enter")?;
        let title = if matches!(effort, "max" | "ultra") {
            codex_pick(pane, "Select Reasoning Level", &|l, _| l.starts_with("More reasoning"), "Enter")?;
            "Advanced Reasoning"
        } else {
            "Select Reasoning Level"
        };
        codex_pick(pane, title, &|l, _| l == row, "s")?;
        let t = Instant::now();
        while t.elapsed() < TIMEOUT {
            std::thread::sleep(Duration::from_millis(150));
            let screen = tmux(&["capture-pane", "-p", "-t", pane])?;
            if let Some(done) = screen.lines().rev().find_map(|l| l.trim().strip_prefix("• Model changed to ")?.strip_suffix(" for this session only")) {
                let (m, e) = done.rsplit_once(' ').ok_or("unexpected answer")?;
                if e == effort && m.eq_ignore_ascii_case(&name.replace(' ', "-")) {
                    return Ok((m.to_string(), e.to_string()));
                }
            }
        }
        Err("no answer from the session: check its terminal".into())
    };
    run().inspect_err(|_| {
        let screen = tmux(&["capture-pane", "-p", "-t", pane]).unwrap_or_default();
        if ["Select Model and Effort", "Select Reasoning Level", "Advanced Reasoning"].iter().any(|title| codex_rows(&screen, title).is_some()) {
            let _ = tmux(&["send-keys", "-t", pane, "Escape", "Escape", "Escape"]); // close a picker left open
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_cache_filters_hidden_models_and_unsupported_levels() {
        let models = visible_models(&serde_json::json!({"models":[
            {"visibility":"list","slug":"one","display_name":"One","supported_reasoning_levels":[{"effort":"high"},{"effort":"unknown"}]},
            {"visibility":"hide","slug":"two","display_name":"Two"}
        ]}));
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].efforts, ["high"]);
    }

    #[test]
    fn codex_rows_only_below_the_title() {
        let screen = "  1. Old list item  text\n  Select Model and Effort\n› 1. GPT-6.3-Astra (current)  Our most capable.\n  2. GPT-6.1 Terra            Efficient.\n↓\n  enter select · esc back\n";
        let rows = codex_rows(screen, "Select Model and Effort").unwrap();
        assert_eq!(rows, vec![(true, "GPT-6.3-Astra".into(), true), (false, "GPT-6.1 Terra".into(), false)]);
        assert!(codex_rows(screen, "Select Reasoning Level").is_none());
        let eff = codex_rows("  Select Reasoning Level for GPT-6.2-Sol\n› 1. Low (default)    Fast\n  4. Extra high       Extra\n", "Select Reasoning Level").unwrap();
        assert_eq!(eff[0], (true, "Low".into(), false));
        assert_eq!(eff[1].1, "Extra high");
    }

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

    /// Real switches in a Codex session at its prompt, its default left alone: `HUDDLE_REAL_PANE=%N cargo test -p huddle-core real_codex_switch -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_codex_switch() {
        let pane = std::env::var("HUDDLE_REAL_PANE").unwrap();
        let models = codex_models();
        for (m, e) in [(&models[1], "xhigh"), (&models[0], "low"), (&models[2], "high"), (&models[0], "max")] {
            let result = codex_switch(&pane, &m.name, e).unwrap();
            assert_eq!(result, (m.slug.clone(), e.into()));
        }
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
