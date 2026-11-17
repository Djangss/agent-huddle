//! `~/.config/agent-huddle/config.toml`, shared by huddle-hook and huddled.
//! shortcut: parses only the TOML subset used here (`key = value` with string, bool, number, one-line string array,
//! plus a `[theme]` table); a bad line is skipped with a warning. Swap for the `toml` crate if the format grows.
use serde::Serialize;
use std::{env, fs};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Theme {
    pub bg: String,
    pub card: String,
    pub accent: String,
    pub muted: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub permission_timeout_secs: f64,
    pub question_timeout_secs: f64,
    pub sound: bool,
    pub sound_volume: f32,
    pub sound_attention: Option<String>,
    pub sound_done: Option<String>,
    /// Stay silent (no sound, no notify-send) while a fullscreen window is focused.
    pub game_mode: bool,
    pub theme: Theme,
    /// Empty = every tool that raises PermissionRequest.
    pub permission_tools: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            permission_timeout_secs: 120.0,
            question_timeout_secs: 30.0,
            sound: true,
            sound_volume: 0.4,
            sound_attention: None,
            sound_done: None,
            game_mode: true,
            theme: Theme { bg: "#1a1a1a".into(), card: "#242424".into(), accent: "#d4f53c".into(), muted: "#8a8a8a".into() },
            permission_tools: vec![],
        }
    }
}

pub fn path() -> String {
    let base = env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.config", env::var("HOME").unwrap_or_default()));
    format!("{base}/agent-huddle/config.toml")
}

/// Missing file: defaults, no warning. Unreadable or bad lines: defaults for those keys plus a warning each.
pub fn load() -> (Config, Vec<String>) {
    match fs::read_to_string(path()) {
        Ok(t) => parse(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), vec![]),
        Err(e) => (Config::default(), vec![format!("{}: {e}", path())]),
    }
}

fn str_val(v: &str) -> Option<String> {
    v.strip_prefix('"')?.strip_suffix('"').map(str::to_string)
}

fn color(v: &str) -> Option<String> {
    let c = str_val(v)?;
    let h = c.strip_prefix('#')?;
    (matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())).then_some(c)
}

fn secs(v: &str) -> Option<f64> {
    v.parse().ok().filter(|n: &f64| n.is_finite() && *n > 0.0)
}

pub fn parse(text: &str) -> (Config, Vec<String>) {
    let (mut c, mut warn, mut table) = (Config::default(), vec![], String::new());
    for (n, raw) in text.lines().enumerate() {
        // A '#' starts a comment unless it sits inside a string (odd number of quotes before it).
        let cut = raw.char_indices().find(|&(i, c)| c == '#' && raw[..i].matches('"').count() % 2 == 0).map_or(raw.len(), |(i, _)| i);
        let line = raw[..cut].trim();
        if line.is_empty() {
            continue;
        }
        if let Some(t) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            table = t.trim().into();
            continue;
        }
        let ok = line.split_once('=').is_some_and(|(k, v)| {
            let (k, v) = (k.trim(), v.trim());
            match (table.as_str(), k) {
                ("", "permission_timeout_secs") => secs(v).map(|x| c.permission_timeout_secs = x).is_some(),
                ("", "question_timeout_secs") => secs(v).map(|x| c.question_timeout_secs = x).is_some(),
                ("", "sound") => v.parse().map(|x| c.sound = x).is_ok(),
                ("", "game_mode") => v.parse().map(|x| c.game_mode = x).is_ok(),
                ("", "sound_volume") => v.parse::<f32>().map(|x| c.sound_volume = x.clamp(0.0, 1.0)).is_ok(),
                ("", "sound_attention") => str_val(v).map(|x| c.sound_attention = Some(x)).is_some(),
                ("", "sound_done") => str_val(v).map(|x| c.sound_done = Some(x)).is_some(),
                ("", "permission_tools") => v
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .and_then(|v| v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str_val).collect::<Option<Vec<_>>>())
                    .map(|x| c.permission_tools = x)
                    .is_some(),
                ("theme", "bg") => color(v).map(|x| c.theme.bg = x).is_some(),
                ("theme", "card") => color(v).map(|x| c.theme.card = x).is_some(),
                ("theme", "accent") => color(v).map(|x| c.theme.accent = x).is_some(),
                ("theme", "muted") => color(v).map(|x| c.theme.muted = x).is_some(),
                _ => false,
            }
        });
        if !ok {
            warn.push(format!("config line {}: ignored `{}`", n + 1, raw.trim()));
        }
    }
    (c, warn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_defaults() {
        assert_eq!(parse(""), (Config::default(), vec![]));
    }

    #[test]
    fn full_file() {
        let (c, w) = parse("# c\npermission_timeout_secs = 60\nquestion_timeout_secs = 5.5 # short\nsound = false\nsound_volume = 0.2\nsound_done = \"/a/b.oga\"\npermission_tools = [\"Bash\", \"Write\"]\n[theme]\nbg = \"#000\"\naccent = \"#ff00aa\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((c.permission_timeout_secs, c.question_timeout_secs, c.sound), (60.0, 5.5, false));
        assert_eq!(c.sound_volume, 0.2);
        assert_eq!((c.sound_done.as_deref(), c.permission_tools), (Some("/a/b.oga"), vec!["Bash".into(), "Write".into()]));
        assert_eq!((c.theme.bg.as_str(), c.theme.accent.as_str(), c.theme.card.as_str()), ("#000", "#ff00aa", "#242424"));
    }

    #[test]
    fn game_mode_key() {
        assert!(parse("").0.game_mode);
        assert_eq!(parse("game_mode = false\n"), (Config { game_mode: false, ..Config::default() }, vec![]));
    }

    #[test]
    fn bad_lines_keep_defaults_and_warn() {
        let (c, w) = parse("permission_timeout_secs = soon\nsound = maybe\nnope = 1\n[theme]\nbg = \"url(x)\"\n\u{0}garbage\ncard = \"#abc\"\n");
        assert_eq!(w.len(), 5, "{w:?}");
        assert_eq!(c.theme.card, "#abc");
        assert_eq!(parse("sound_volume = 9\n").0.sound_volume, 1.0);
        assert_eq!((c.permission_timeout_secs, c.sound, c.theme.bg.as_str()), (120.0, true, "#1a1a1a"));
        assert!(parse("permission_timeout_secs = -3\n").1.len() == 1);
    }
}
