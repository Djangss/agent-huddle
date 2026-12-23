//! Global shortcuts on KDE: kglobalaccel over D-Bus through `gdbus` (same CLI approach as the KWin scripts in `act`).
//! The component stays registered in kglobalaccel after we exit; System Settings > Shortcuts edits the keys.
use crate::{act, Session};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const COMPONENT: &str = "agent-huddle";
/// (action, label, default keys). Keys are Qt codes: Meta 0x10000000 | Alt 0x08000000 | the letter.
pub const ACTIONS: [(&str, &str, u32); 5] = [
    ("allow", "Allow the oldest needs-you card", 0x1800_0041),
    ("deny", "Deny the oldest needs-you card", 0x1800_0044),
    ("jump", "Jump to the oldest needs-you card", 0x1800_004A),
    ("triage", "Answer the needs-you cards one by one", 0x1800_0054),
    ("dictate", "Start or stop dictating a reply", 0x1800_004D),
];

fn call(args: &[&str]) -> Result<String, String> {
    act::run(Command::new("gdbus").args(["call", "--session", "--dest", "org.kde.kglobalaccel"]).args(args))
}

/// Register the actions with their default keys (keys the user already changed are kept). Err when not on KDE or no gdbus.
pub fn register() -> Result<(), String> {
    if !std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE")) {
        return Err("global shortcuts need KDE".into());
    }
    for (name, label, keys) in ACTIONS {
        let id = format!("['{COMPONENT}','{name}','Agent Huddle','{label}']");
        let m = |f: &str| format!("org.kde.KGlobalAccel.{f}");
        call(&["--object-path", "/kglobalaccel", "--method", &m("doRegister"), &id])?;
        // 10 = present + default keys; 2 = present, loading the user's saved keys when there are any.
        for flags in ["10", "2"] {
            call(&["--object-path", "/kglobalaccel", "--method", &m("setShortcut"), &id, &format!("[{keys}]"), flags])?;
        }
    }
    Ok(())
}

/// The action in a `gdbus monitor` line for a pressed shortcut of our component.
pub fn pressed(line: &str) -> Option<&str> {
    let rest = line.split_once("globalShortcutPressed ('agent-huddle', '")?.1;
    rest.split('\'').next().filter(|a| ACTIONS.iter().any(|x| x.0 == *a))
}

/// Block, calling `on` with the action of each press. Returns when the monitor ends.
pub fn listen(on: impl Fn(&str)) -> Result<(), String> {
    let mut c = Command::new("gdbus")
        .args(["monitor", "--session", "--dest", "org.kde.kglobalaccel", "--object-path", "/component/agent_huddle"])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    for line in BufReader::new(c.stdout.take().ok_or("no stdout")?).lines().map_while(Result::ok) {
        if let Some(a) = pressed(&line) {
            on(a);
        }
    }
    c.wait().map(drop).map_err(|e| e.to_string())
}

/// The card shortcuts act on: oldest (least recently updated) session that needs you.
pub fn oldest_need(sessions: &[Session]) -> Option<&Session> {
    sessions.iter().filter(|x| x.need_key().is_some()).min_by_key(|x| x.updated_at)
}

/// Risky Allow needs a second press on the same card within 2 s: true when this press confirms.
pub fn double_press(armed: &mut Option<(String, u64)>, id: &str, now_ms: u64) -> bool {
    let hit = armed.as_ref().is_some_and(|(i, t)| i == id && now_ms.saturating_sub(*t) <= 2000);
    *armed = (!hit).then(|| (id.into(), now_ms));
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply, Session};
    use serde_json::json;

    #[test]
    fn parses_press_of_our_actions_only() {
        let l = "/component/agent_huddle: org.kde.kglobalaccel.Component.globalShortcutPressed ('agent-huddle', 'deny', int64 0)";
        assert_eq!(pressed(l), Some("deny"));
        assert_eq!(pressed(&l.replace("Pressed", "Released")), None);
        assert_eq!(pressed(&l.replace("deny", "triage")), Some("triage"));
        assert_eq!(pressed(&l.replace("deny", "dictate")), Some("dictate"));
        assert_eq!(pressed(&l.replace("deny", "rm")), None);
        assert_eq!(pressed(&l.replace("agent-huddle'", "other'")), None);
    }

    #[test]
    fn oldest_needing_card_wins_and_none_is_none() {
        let mut v: Vec<Session> = vec![];
        let ask = |id: &str| json!({"session_id": id, "event": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}});
        apply(&mut v, &json!({"session_id": "quiet", "event": "SessionStart"}), 1);
        assert!(oldest_need(&v).is_none());
        apply(&mut v, &ask("new"), 50);
        apply(&mut v, &ask("old"), 10);
        assert_eq!(oldest_need(&v).map(|x| x.id.as_str()), Some("old"));
    }

    #[test]
    fn risky_allow_needs_second_press_within_two_seconds() {
        let mut a = None;
        assert!(!double_press(&mut a, "x", 1000));
        assert!(double_press(&mut a, "x", 2500));
        assert!(!double_press(&mut a, "x", 2600)); // fired: armed again from scratch
        assert!(!double_press(&mut a, "y", 3000)); // other card: arms it
        assert!(!double_press(&mut a, "y", 5100)); // too late
    }
}
