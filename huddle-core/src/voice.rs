//! whisrs voice agents: `agents.json` maps agent names to the background Claude Code session behind them.
use serde_json::Value;
use std::collections::HashMap;
use std::{env, fs, path::PathBuf, time::SystemTime};

/// `<XDG_DATA_HOME or ~/.local/share>/whisrs/agents.json`.
pub fn agents_path() -> PathBuf {
    let base = env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{}/.local/share", env::var("HOME").unwrap_or_default()));
    PathBuf::from(base).join("whisrs/agents.json")
}

/// session_id -> (agent name, bg_id). Garbage or a missing `agents` object gives an empty map.
/// Current bg id of the named agent in whisrs' agents.json.
pub fn bg_id_of(text: &str, name: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    v.get("agents")?.get(name)?.get("bg_id")?.as_str().filter(|b| !b.is_empty()).map(Into::into)
}

/// `whisrs agent <name> [--new] [--text=<msg>]`: no shell, the name is validated, and `--text=` keeps a message starting with '-' a value.
pub fn agent_argv(name: &str, new: bool, text: Option<&str>) -> Result<Vec<String>, String> {
    if !crate::act::plain(name) {
        return Err("bad agent name".into());
    }
    let mut v: Vec<String> = ["whisrs", "agent", name].map(Into::into).into();
    if new {
        v.push("--new".into());
    }
    if let Some(t) = text {
        let t = t.trim();
        if t.is_empty() {
            return Err("empty message".into());
        }
        v.push(format!("--text={t}"));
    }
    Ok(v)
}

pub fn is_whisrs(argv0: &str) -> bool {
    std::path::Path::new(argv0).file_name().is_some_and(|n| n == "whisrs")
}

/// `whisrs status` prints `idle`, `recording` or `transcribing` (first word; a profile may follow).
pub fn recording(status: &str) -> bool {
    status.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("recording"))
}

/// Does this click stop a recording? whisrs tells (`status`, read around the click); other tools: our own toggle.
pub fn stopping(local: bool, argv0: &str, status: Option<&str>) -> bool {
    status.filter(|_| is_whisrs(argv0)).map_or(local, recording)
}

pub fn parse(text: &str) -> HashMap<String, (String, String)> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let agents = v.get("agents").and_then(Value::as_object).into_iter().flatten();
    agents.filter_map(|(n, a)| Some((a.get("session_id")?.as_str()?.into(), (n.clone(), a.get("bg_id").and_then(Value::as_str).unwrap_or("").into())))).collect()
}

/// agents.json re-read only when its mtime changed, checked on demand (no polling).
pub struct Voices {
    path: PathBuf,
    mtime: Option<SystemTime>,
    map: HashMap<String, (String, String)>,
}

impl Voices {
    pub fn new(path: PathBuf) -> Self {
        Voices { path, mtime: None, map: HashMap::new() }
    }

    /// Marks a background session's event with `voice` (agent name) and `bg_id` when its session is a whisrs agent.
    pub fn tag(&mut self, ev: &mut Value) {
        if ev.get("attended").and_then(Value::as_str) != Some("0") {
            return;
        }
        let m = fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if m != self.mtime {
            self.mtime = m;
            self.map = if m.is_some() { fs::read_to_string(&self.path).map(|t| parse(&t)).unwrap_or_default() } else { HashMap::new() };
        }
        if let Some((n, b)) = ev.get("session_id").and_then(Value::as_str).and_then(|id| self.map.get(id)) {
            ev["voice"] = n.clone().into();
            ev["bg_id"] = b.clone().into();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bg_id_of_reads_current_id() {
        let t = r#"{"agents":{"claude":{"bg_id":"5b326a0d","session_id":"x"}}}"#;
        assert_eq!(super::bg_id_of(t, "claude").as_deref(), Some("5b326a0d"));
        assert_eq!(super::bg_id_of(t, "nope"), None);
        assert_eq!(super::bg_id_of("garbage", "claude"), None);
    }

    #[test]
    fn argv_for_talk_new_text() {
        let v = |n, new, t| agent_argv(n, new, t).unwrap();
        assert_eq!(v("claude", false, None), ["whisrs", "agent", "claude"]);
        assert_eq!(v("claude", true, None), ["whisrs", "agent", "claude", "--new"]);
        assert_eq!(v("a_b-1", false, Some("  -rf $(x) \"a\"  ")), ["whisrs", "agent", "a_b-1", "--text=-rf $(x) \"a\""]);
        for n in ["", "-x", "a b", "a;b"] {
            assert!(agent_argv(n, false, None).is_err(), "{n}");
        }
        assert!(agent_argv("claude", false, Some("  ")).is_err());
    }

    #[test]
    fn status_parsing_and_stop_decision() {
        assert!(recording("recording") && recording("Recording\nprofile: base") && !recording("idle") && !recording("transcribing") && !recording(""));
        assert!(is_whisrs("whisrs") && is_whisrs("/usr/bin/whisrs") && !is_whisrs("nerd-dictation"));
        assert!(stopping(false, "whisrs", Some("recording"))); // started by hotkey
        assert!(!stopping(true, "/usr/bin/whisrs", Some("idle"))); // auto-stopped: this click starts
        assert!(stopping(true, "whisrs", None) && !stopping(false, "whisrs", None)); // status unreadable: local
        assert!(stopping(true, "nerd-dictation", Some("idle")) && !stopping(false, "nerd-dictation", Some("recording"))); // other tools: local
    }

    use super::*;
    use serde_json::json;
    use std::time::Duration;

    const FILE: &str = r#"{"version":1,"agents":{"claude":{"harness":"claude","dir":"/x","session_id":"fake-1","bg_id":"b0000001","turn_running":false},"broken":{"bg_id":"b2"}}}"#;

    #[test]
    fn parse_keeps_agents_with_a_session() {
        assert_eq!(parse(FILE).get("fake-1"), Some(&("claude".into(), "b0000001".into())));
        assert_eq!(parse(FILE).len(), 1);
        for t in ["", "{", "[]", r#"{"agents":3}"#, r#"{"agents":{"a":5}}"#] {
            assert!(parse(t).is_empty(), "{t}");
        }
    }

    #[test]
    fn tag_reloads_on_mtime_change_only() {
        let d = env::temp_dir().join(format!("huddle-voice-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("agents.json");
        let mut v = Voices::new(p.clone());
        let tagged = |v: &mut Voices, id: &str, att: &str| {
            let mut e = json!({"session_id": id, "attended": att});
            v.tag(&mut e);
            e.get("voice").is_some()
        };
        assert!(!tagged(&mut v, "fake-1", "0")); // missing file
        fs::write(&p, FILE).unwrap();
        let t0 = fs::metadata(&p).unwrap().modified().unwrap();
        assert!(tagged(&mut v, "fake-1", "0"));
        assert!(!tagged(&mut v, "fake-1", "1")); // interactive sessions are never voice
        assert!(!tagged(&mut v, "other", "0"));
        fs::write(&p, "{garbled").unwrap(); // same mtime as far as the cache knows: still served from cache
        fs::File::options().write(true).open(&p).unwrap().set_modified(t0).unwrap();
        assert!(tagged(&mut v, "fake-1", "0"));
        fs::File::options().write(true).open(&p).unwrap().set_modified(t0 + Duration::from_secs(5)).unwrap();
        assert!(!tagged(&mut v, "fake-1", "0")); // mtime changed, garbled: no voice agents
        let _ = fs::remove_dir_all(d);
    }
}
