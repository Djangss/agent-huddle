//! `~/.config/agent-huddle/config.toml`, shared by huddle-hook and huddled.
//! shortcut: parses only the TOML subset used here (`key = value` with string, bool, number, one-line string array,
//! plus `[theme]` and `[remote]` tables); a bad line is skipped with a warning. Swap for the `toml` crate if the format grows.
use crate::remote::Remote;
use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Theme {
    pub bg: String,
    pub card: String,
    pub accent: String,
    pub muted: String,
    pub working: String,
    pub done: String,
    pub idle: String,
}

/// Widget size preset. `Custom` uses an explicit width and height.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Compact,
    Wide,
    Big,
    Huge,
    Custom,
}

impl Size {
    const PRESETS: [Size; 4] = [Size::Compact, Size::Wide, Size::Big, Size::Huge];

    pub fn name(self) -> &'static str {
        match self {
            Size::Compact => "compact",
            Size::Wide => "wide",
            Size::Big => "big",
            Size::Huge => "huge",
            Size::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Size> {
        // Old names from before the rename keep working in config.toml and the persisted size file.
        let s = match s {
            "small" | "medium" | "large" => "compact",
            "xl" => "wide",
            "xxl" => "big",
            s => s,
        };
        [Size::Custom].into_iter().chain(Self::PRESETS).find(|z| z.name() == s)
    }

    /// Logical window size in px. `custom`: (width, height) for `Custom`; `screen_h`: logical height of the monitor (wide takes ~85 %, big ~90 %, huge ~95 %).
    pub fn dims(self, custom: (f64, f64), screen_h: f64) -> (f64, f64) {
        match self {
            Size::Compact => (440.0, 680.0),
            Size::Wide => (620.0, (screen_h * 0.85).round().max(560.0)),
            Size::Big => (900.0, (screen_h * 0.9).round().max(600.0)),
            Size::Huge => (1200.0, (screen_h * 0.95).round().max(640.0)),
            Size::Custom => custom,
        }
    }

    /// UI zoom of the preset, applied on top of the `scale` key: big and huge also draw everything bigger, not just wider.
    pub fn zoom(self) -> f64 {
        match self {
            Size::Big => 1.25,
            Size::Huge => 1.5,
            _ => 1.0,
        }
    }

    /// Next preset up (`d` > 0) or down, stopping at the ends. `Custom` steps from compact.
    pub fn step(self, d: i32) -> Size {
        let i = Self::PRESETS.iter().position(|z| *z == self).unwrap_or(0) as i32;
        Self::PRESETS[(i + d.signum()).clamp(0, Self::PRESETS.len() as i32 - 1) as usize]
    }
}

pub const MIN_SIZE: (f64, f64) = (240.0, 160.0);
pub const MAX_SIZE: (f64, f64) = (2000.0, 3000.0);

pub fn clamp_size((w, h): (f64, f64)) -> (f64, f64) {
    (w.clamp(MIN_SIZE.0, MAX_SIZE.0), h.clamp(MIN_SIZE.1, MAX_SIZE.1))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub size: Size,
    /// Used when `size = "custom"` (logical px, clamped).
    pub width: f64,
    pub height: f64,
    /// UI zoom, 0.75..=1.5.
    pub scale: f64,
    /// How long the hook keeps a permission / question answerable from the widget before the terminal prompt shows (max MAX_WAIT_SECS).
    pub permission_timeout_secs: f64,
    pub question_timeout_secs: f64,
    pub sound: bool,
    pub sound_volume: f32,
    pub sound_attention: Option<String>,
    pub sound_done: Option<String>,
    /// Stay silent (no sound, no notify-send) while a fullscreen window is focused.
    pub game_mode: bool,
    /// Keep the widget above other windows.
    pub always_on_top: bool,
    pub theme: Theme,
    /// Empty = every tool that raises PermissionRequest.
    pub permission_tools: Vec<String>,
    /// Summarize on every Stop (one haiku run per turn end) and show its "current state" bullet as the Done subtitle. Off by default.
    pub auto_summary: bool,
    /// Dictation into the reply box, through Claude Code: the voice goes to Anthropic. Off by default.
    pub dictation: bool,
    /// One of `LANGUAGES`.
    pub dictation_language: &'static str,
    pub remote: Remote,
}

/// What Claude Code's dictation understands (code.claude.com/docs/en/voice-dictation). Any other language would silently become English.
pub const LANGUAGES: [&str; 20] = [
    "Czech", "Danish", "Dutch", "English", "French", "German", "Greek", "Hindi", "Indonesian", "Italian", "Japanese", "Korean", "Norwegian", "Polish", "Portuguese", "Russian", "Spanish", "Swedish",
    "Turkish", "Ukrainian",
];

fn language(v: &str) -> Option<&'static str> {
    LANGUAGES.into_iter().find(|l| l.eq_ignore_ascii_case(v))
}

/// Longest hook wait: a day, so a request stays answerable from the widget or phone until answered. The installer gives the hook 5 s more.
pub const MAX_WAIT_SECS: f64 = 86400.0;

impl Default for Config {
    fn default() -> Self {
        Config {
            size: Size::Compact,
            width: 340.0,
            height: 560.0,
            scale: 1.0,
            permission_timeout_secs: MAX_WAIT_SECS,
            question_timeout_secs: MAX_WAIT_SECS,
            sound: true,
            sound_volume: 0.4,
            sound_attention: None,
            sound_done: None,
            game_mode: true,
            always_on_top: true,
            theme: Theme { bg: "#1a1a1a".into(), card: "#242424".into(), accent: "#d4f53c".into(), muted: "#a0a0a0".into(), working: "#e8e8e8".into(), done: "#2dd4bf".into(), idle: "#a0a0a0".into() },
            permission_tools: vec![],
            auto_summary: false,
            dictation: false,
            dictation_language: "English",
            remote: Remote::default(),
        }
    }
}

fn dir() -> String {
    let base = env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.config", env::var("HOME").unwrap_or_default()));
    format!("{base}/agent-huddle")
}

pub fn path() -> String {
    format!("{}/config.toml", dir())
}

/// Longest standing instruction, in characters: it rides along with every prompt of every session.
pub const INSTRUCTION_MAX: usize = 2000;

/// The standing instruction the hook adds to every prompt; plain text, next to config.toml.
pub fn instruction_path() -> String {
    format!("{}/instruction.md", dir())
}

/// Trimmed, None when blank, cut at INSTRUCTION_MAX characters (a hand-edited file can be longer).
pub fn clean_instruction(t: &str) -> Option<String> {
    let t = t.trim();
    (!t.is_empty()).then(|| t.chars().take(INSTRUCTION_MAX).collect())
}

/// The standing instruction now; a missing or unreadable file means none.
pub fn instruction() -> Option<String> {
    fs::read_to_string(instruction_path()).ok().and_then(|t| clean_instruction(&t))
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

/// One-line array of strings: `["a", "b"]`.
fn str_array(v: &str) -> Option<Vec<String>> {
    v.strip_prefix('[')?.strip_suffix(']')?.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str_val).collect()
}

fn color(v: &str) -> Option<String> {
    let c = str_val(v)?;
    let h = c.strip_prefix('#')?;
    (matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())).then_some(c)
}

fn secs(v: &str) -> Option<f64> {
    v.parse().ok().filter(|n: &f64| n.is_finite() && *n > 0.0)
}

/// Where a trailing `# comment` starts: a '#' sits in a string when an odd number of quotes precede it.
fn code_len(raw: &str) -> usize {
    raw.char_indices().find(|&(i, c)| c == '#' && raw[..i].matches('"').count() % 2 == 0).map_or(raw.len(), |(i, _)| i)
}

/// The file text with `key = value` set in `table` (`""` = top level). `value` is TOML text. Replaces the key's line keeping its
/// trailing comment, else appends to the section (created when missing); every other line is untouched.
pub fn set_value(text: &str, table: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let (mut cur, mut end, mut first_header, mut found) = (String::new(), None, None, false);
    for i in 0..lines.len() {
        let code = lines[i][..code_len(&lines[i])].trim();
        if let Some(t) = code.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            cur = t.trim().into();
            first_header.get_or_insert(i);
            if cur == table {
                end = Some(i + 1);
            }
            continue;
        }
        if cur != table || code.is_empty() {
            continue;
        }
        end = Some(i + 1);
        if code.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            let raw = &lines[i];
            let cut = code_len(raw);
            let ws = &raw[raw[..cut].trim_end().len()..cut];
            found = true;
            lines[i] = format!("{key} = {value}{ws}{}", &raw[cut..]);
        }
    }
    if !found {
        let new = format!("{key} = {value}");
        match (end, table) {
            (Some(at), _) => lines.insert(at, new),
            (None, "") => {
                // No top-level key yet: go before the first table, not after the blank line that separates them.
                let mut at = first_header.unwrap_or(lines.len());
                while at > 0 && lines[at - 1].trim().is_empty() {
                    at -= 1;
                }
                lines.insert(at, new)
            }
            _ => {
                if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.extend([format!("[{table}]"), new]);
            }
        }
    }
    lines.join("\n") + "\n"
}

/// The file text without `key` in `table` (`""` = top level); every other line is untouched.
pub fn remove_value(text: &str, table: &str, key: &str) -> String {
    let mut cur = String::new();
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let code = line[..code_len(line)].trim();
            if let Some(t) = code.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                cur = t.trim().into();
                return true;
            }
            !(cur == table && code.split_once('=').is_some_and(|(k, _)| k.trim() == key))
        })
        .collect();
    kept.join("\n") + "\n"
}

/// Where sounds may be chosen from: `sounds/` next to config.toml, and the freedesktop theme.
pub fn sound_dirs() -> Vec<PathBuf> {
    vec![Path::new(&path()).with_file_name("sounds"), PathBuf::from("/usr/share/sounds/freedesktop/stereo")]
}

/// `p` when it is an existing .oga/.ogg/.wav file inside one of `dirs` (symlinks resolved), else None.
pub fn sound_in(dirs: &[PathBuf], p: &str) -> Option<PathBuf> {
    let f = fs::canonicalize(p).ok()?;
    let ext = f.extension()?.to_str()?.to_ascii_lowercase();
    let inside = dirs.iter().filter_map(|d| fs::canonicalize(d).ok()).any(|d| f.starts_with(d));
    (inside && f.is_file() && ["oga", "ogg", "wav"].contains(&ext.as_str())).then(|| PathBuf::from(p))
}

/// (name without extension, path) of every valid sound in `dirs`, sorted by name.
pub fn list_sounds(dirs: &[PathBuf]) -> Vec<(String, String)> {
    let mut v: Vec<_> = dirs
        .iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flatten()
        .filter_map(|e| {
            let p = e.ok()?.path();
            let f = sound_in(dirs, p.to_str()?)?;
            Some((f.file_stem()?.to_string_lossy().into_owned(), f.to_string_lossy().into_owned()))
        })
        .collect();
    v.sort();
    v
}

/// A settings-panel edit, validated and clamped like the parser: (table, key, TOML value). None: unknown key or bad value.
pub fn setting(key: &str, v: &str) -> Option<(&'static str, &'static str, String)> {
    let k = ["size", "scale", "sound", "sound_volume", "permission_timeout_secs", "question_timeout_secs", "auto_summary", "game_mode", "always_on_top", "dictation", "dictation_language", "accent", "width", "height"].into_iter().find(|k| *k == key)?;
    let num = |lo: f64, hi: f64| v.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n.clamp(lo, hi).to_string());
    let val = match k {
        "size" => format!("\"{}\"", Size::parse(v)?.name()),
        "scale" => num(0.75, 1.5)?,
        "sound_volume" => num(0.0, 1.0)?,
        "width" => v.parse::<f64>().ok().filter(|n| n.is_finite())?.clamp(MIN_SIZE.0, MAX_SIZE.0).round().to_string(),
        "height" => v.parse::<f64>().ok().filter(|n| n.is_finite())?.clamp(MIN_SIZE.1, MAX_SIZE.1).round().to_string(),
        "permission_timeout_secs" | "question_timeout_secs" => num(5.0, MAX_WAIT_SECS)?,
        "dictation_language" => format!("\"{}\"", language(v)?),
        "accent" => format!("\"{}\"", color(&format!("\"{v}\""))?),
        _ => v.parse::<bool>().ok()?.to_string(),
    };
    Some((if k == "accent" { "theme" } else { "" }, k, val))
}

pub fn parse(text: &str) -> (Config, Vec<String>) {
    let (mut c, mut warn, mut table) = (Config::default(), vec![], String::new());
    for (n, raw) in text.lines().enumerate() {
        let line = raw[..code_len(raw)].trim();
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
                ("", "size") => str_val(v).and_then(|x| Size::parse(&x)).map(|x| c.size = x).is_some(),
                ("", "width") => v.parse::<f64>().ok().filter(|n| n.is_finite()).map(|x| c.width = x.clamp(MIN_SIZE.0, MAX_SIZE.0)).is_some(),
                ("", "height") => v.parse::<f64>().ok().filter(|n| n.is_finite()).map(|x| c.height = x.clamp(MIN_SIZE.1, MAX_SIZE.1)).is_some(),
                ("", "scale") => v.parse::<f64>().ok().filter(|n| n.is_finite()).map(|x| c.scale = x.clamp(0.75, 1.5)).is_some(),
                ("", "sound") => v.parse().map(|x| c.sound = x).is_ok(),
                ("", "auto_summary") => v.parse().map(|x| c.auto_summary = x).is_ok(),
                ("", "dictation") => v.parse().map(|x| c.dictation = x).is_ok(),
                ("", "dictation_language") => str_val(v).and_then(|x| language(&x)).map(|x| c.dictation_language = x).is_some(),
                ("", "game_mode") => v.parse().map(|x| c.game_mode = x).is_ok(),
                ("", "always_on_top") => v.parse().map(|x| c.always_on_top = x).is_ok(),
                ("", "sound_volume") => v.parse::<f32>().map(|x| c.sound_volume = x.clamp(0.0, 1.0)).is_ok(),
                ("", "sound_attention") => str_val(v).map(|x| c.sound_attention = Some(x)).is_some(),
                ("", "sound_done") => str_val(v).map(|x| c.sound_done = Some(x)).is_some(),
                ("", "permission_tools") => str_array(v).map(|x| c.permission_tools = x).is_some(),
                ("remote", "enabled") => v.parse().map(|x| c.remote.enabled = x).is_ok(),
                ("remote", "bind") => str_val(v).map(|x| c.remote.bind = x).is_some(),
                ("remote", "force_bind") => v.parse().map(|x| c.remote.force_bind = x).is_ok(),
                ("remote", "secret") => str_val(v).map(|x| c.remote.secret = x).is_some(),
                ("remote", "secret_header") => str_val(v).map(|x| c.remote.secret_header = x.to_lowercase()).is_some(),
                ("remote", "root") => str_val(v).map(|x| c.remote.root = Some(x)).is_some(),
                ("remote", "allowed_users") => str_array(v).map(|x| c.remote.allowed_users = x).is_some(),
                ("remote", "user_header") => str_val(v).map(|x| c.remote.user_header = x.to_lowercase()).is_some(),
                ("remote", "terminal") => v.parse().map(|x| c.remote.terminal = x).is_ok(),
                ("remote", "local_bind") => str_val(v).map(|x| c.remote.local_bind = Some(x)).is_some(),
                ("theme", "bg") => color(v).map(|x| c.theme.bg = x).is_some(),
                ("theme", "card") => color(v).map(|x| c.theme.card = x).is_some(),
                ("theme", "accent") => color(v).map(|x| c.theme.accent = x).is_some(),
                ("theme", "muted") => color(v).map(|x| c.theme.muted = x).is_some(),
                ("theme", "working") => color(v).map(|x| c.theme.working = x).is_some(),
                ("theme", "done") => color(v).map(|x| c.theme.done = x).is_some(),
                ("theme", "idle") => color(v).map(|x| c.theme.idle = x).is_some(),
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
    fn instruction_is_trimmed_capped_and_blank_is_none() {
        assert_eq!(clean_instruction("  \n "), None);
        assert_eq!(clean_instruction("\n Keep going on your own.\n").as_deref(), Some("Keep going on your own."));
        assert_eq!(clean_instruction(&"é".repeat(INSTRUCTION_MAX + 5)).unwrap().chars().count(), INSTRUCTION_MAX);
    }

    const FILE: &str = "# my config\nsize = \"wide\"  # preset\nsound = true\n\n[theme]\n# colours\nbg = \"#000\" # dark # really\n";

    #[test]
    fn set_replaces_and_keeps_comments() {
        let t = set_value(FILE, "", "size", "\"big\"");
        assert_eq!(t, FILE.replace("\"wide\"", "\"big\""));
        assert_eq!(set_value(FILE, "theme", "bg", "\"#fff\""), FILE.replace("\"#000\"", "\"#fff\""));
    }

    #[test]
    fn set_appends_to_section() {
        assert_eq!(set_value(FILE, "", "scale", "1.2"), FILE.replace("sound = true\n", "sound = true\nscale = 1.2\n"));
        assert_eq!(set_value(FILE, "theme", "accent", "\"#f0f\""), format!("{FILE}accent = \"#f0f\"\n"));
        assert_eq!(set_value("# c\n\n[theme]\nbg = \"#000\"\n", "", "sound", "false"), "# c\nsound = false\n\n[theme]\nbg = \"#000\"\n");
        assert_eq!(set_value("", "", "sound", "false"), "sound = false\n");
    }

    #[test]
    fn remove_keeps_other_lines() {
        let t = "# c\nsound_done = \"/a.oga\" # x\nsound = true\n\n[theme]\nsound_done = \"keep\"\n";
        assert_eq!(remove_value(t, "", "sound_done"), "# c\nsound = true\n\n[theme]\nsound_done = \"keep\"\n");
        assert_eq!(remove_value("sound = true\n", "", "sound_done"), "sound = true\n");
    }

    #[test]
    fn sounds_listed_and_validated() {
        let root = env::temp_dir().join(format!("huddle-sounds-{}", std::process::id()));
        let (dir, other) = (root.join("sounds"), root.join("other"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&other).unwrap();
        for f in ["b.oga", "a.WAV", "c.mp3"] {
            fs::write(dir.join(f), "x").unwrap();
        }
        fs::write(other.join("evil.oga"), "x").unwrap();
        fs::create_dir(dir.join("d.oga")).unwrap();
        std::os::unix::fs::symlink(other.join("evil.oga"), dir.join("link.oga")).unwrap();
        let dirs = vec![dir.clone(), root.join("missing")];
        let ok = |p: PathBuf| sound_in(&dirs, p.to_str().unwrap()).is_some();
        assert_eq!(list_sounds(&dirs).iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(ok(dir.join("b.oga")) && ok(dir.join("a.WAV")));
        assert!(!ok(dir.join("c.mp3")) && !ok(dir.join("nope.oga")) && !ok(dir.join("d.oga")));
        assert!(!ok(other.join("evil.oga")) && !ok(dir.join("link.oga")) && !ok(dir.join("../other/evil.oga")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn set_creates_theme() {
        assert_eq!(set_value("sound = true\n", "theme", "accent", "\"#f0f\""), "sound = true\n\n[theme]\naccent = \"#f0f\"\n");
        assert_eq!(parse(&set_value("sound = true", "theme", "accent", "\"#f0f\"")).0.theme.accent, "#f0f");
    }

    #[test]
    fn set_value_with_quotes_and_hash() {
        // the old value holds a '#' inside quotes: the comment after it must survive, not be cut at the string's '#'
        assert_eq!(set_value(FILE, "theme", "bg", "\"#111\"").lines().nth(6), Some("bg = \"#111\" # dark # really"));
        let t = set_value("permission_tools = [\"a\"]\n", "", "sound_done", "\"/x/a \\\"b\\\" #1.oga\"");
        assert_eq!(t, "permission_tools = [\"a\"]\nsound_done = \"/x/a \\\"b\\\" #1.oga\"\n");
    }

    #[test]
    fn panel_settings_validated() {
        assert_eq!(setting("scale", "9"), Some(("", "scale", "1.5".into())));
        assert_eq!(setting("permission_timeout_secs", "1"), Some(("", "permission_timeout_secs", "5".into())));
        assert_eq!(setting("size", "xl"), Some(("", "size", "\"wide\"".into())));
        assert_eq!(setting("accent", "#ABCDEF"), Some(("theme", "accent", "\"#ABCDEF\"".into())));
        assert_eq!(setting("accent", "red\"; x"), None);
        assert_eq!((setting("width", "700.4"), setting("height", "99999")), (Some(("", "width", "700".into())), Some(("", "height", "3000".into()))));
        assert_eq!((setting("sound", "maybe"), setting("nope", "1"), setting("sound", "false").unwrap().2), (None, None, "false".into()));
    }

    #[test]
    fn empty_is_defaults() {
        assert_eq!(parse(""), (Config::default(), vec![]));
    }

    #[test]
    fn full_file() {
        let (c, w) = parse("# c\npermission_timeout_secs = 60\nquestion_timeout_secs = 5.5 # short\nsound = false\nsound_volume = 0.2\nsound_done = \"/a/b.oga\"\npermission_tools = [\"Bash\", \"Write\"]\n[theme]\nbg = \"#000\"\naccent = \"#ff00aa\"\ndone = \"#0f0\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((c.permission_timeout_secs, c.question_timeout_secs, c.sound), (60.0, 5.5, false));
        assert_eq!(c.sound_volume, 0.2);
        assert_eq!((c.sound_done.as_deref(), c.permission_tools), (Some("/a/b.oga"), vec!["Bash".into(), "Write".into()]));
        assert_eq!((c.theme.bg.as_str(), c.theme.accent.as_str(), c.theme.card.as_str()), ("#000", "#ff00aa", "#242424"));
        assert_eq!((c.theme.done.as_str(), c.theme.working.as_str()), ("#0f0", "#e8e8e8"));
    }

    #[test]
    fn dictation_keys() {
        assert_eq!((parse("").0.dictation, parse("").0.dictation_language), (false, "English"));
        assert_eq!(parse("dictation = true\ndictation_language = \"french\"\n"), (Config { dictation: true, dictation_language: "French", ..Config::default() }, vec![]));
        assert_eq!(parse("dictation = 1\ndictation_language = \"Klingon\"\n").1.len(), 2);
        assert_eq!(setting("dictation", "true"), Some(("", "dictation", "true".into())));
        assert_eq!(setting("dictation_language", "French"), Some(("", "dictation_language", "\"French\"".into())));
        assert_eq!(setting("dictation_language", "Klingon"), None);
    }

    #[test]
    fn auto_summary_key() {
        assert!(!parse("").0.auto_summary);
        assert_eq!(parse("auto_summary = true\n"), (Config { auto_summary: true, ..Config::default() }, vec![]));
        assert_eq!(parse("auto_summary = \"yes\"\n").1.len(), 1);
    }

    #[test]
    fn game_mode_key() {
        assert!(parse("").0.game_mode);
        assert_eq!(parse("game_mode = false\n"), (Config { game_mode: false, ..Config::default() }, vec![]));
    }

    #[test]
    fn always_on_top_key() {
        assert!(parse("").0.always_on_top);
        assert_eq!(parse("always_on_top = false\n"), (Config { always_on_top: false, ..Config::default() }, vec![]));
        assert_eq!(setting("always_on_top", "false"), Some(("", "always_on_top", "false".into())));
    }

    #[test]
    fn bad_lines_keep_defaults_and_warn() {
        let (c, w) = parse("permission_timeout_secs = soon\nsound = maybe\nnope = 1\n[theme]\nbg = \"url(x)\"\n\u{0}garbage\ncard = \"#abc\"\n");
        assert_eq!(w.len(), 5, "{w:?}");
        assert_eq!(c.theme.card, "#abc");
        assert_eq!(parse("sound_volume = 9\n").0.sound_volume, 1.0);
        assert_eq!((c.permission_timeout_secs, c.sound, c.theme.bg.as_str()), (MAX_WAIT_SECS, true, "#1a1a1a"));
        assert!(parse("permission_timeout_secs = -3\n").1.len() == 1);
    }

    #[test]
    fn size_keys_clamped() {
        let (c, w) = parse("size = \"xl\"\nwidth = 5000\nheight = 10\nscale = 3\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((c.size, c.width, c.height, c.scale), (Size::Wide, 2000.0, 160.0, 1.5));
        assert_eq!(parse("scale = 0.1\n").0.scale, 0.75);
        assert_eq!(parse("size = \"custom\"\n").0.size, Size::Custom);
        assert_eq!(parse("size = \"huge\"\n").0.size, Size::Huge);
        assert_eq!(parse("size = \"tiny\"\n").1.len(), 1);
        assert_eq!((Config::default().size, Config::default().scale), (Size::Compact, 1.0));
    }

    #[test]
    fn size_presets() {
        assert_eq!(Size::Compact.dims((0.0, 0.0), 1000.0), (440.0, 680.0));
        assert_eq!(Size::Wide.dims((0.0, 0.0), 1000.0), (620.0, 850.0));
        assert_eq!(Size::Wide.dims((0.0, 0.0), 400.0).1, 560.0);
        assert_eq!(Size::Big.dims((0.0, 0.0), 1000.0), (900.0, 900.0));
        assert_eq!(Size::Huge.dims((0.0, 0.0), 1000.0), (1200.0, 950.0));
        assert_eq!(Size::Huge.dims((0.0, 0.0), 400.0).1, 640.0);
        assert_eq!((Size::Compact.zoom(), Size::Wide.zoom(), Size::Big.zoom(), Size::Huge.zoom()), (1.0, 1.0, 1.25, 1.5));
        assert_eq!(Size::Custom.dims((500.0, 300.0), 1000.0), (500.0, 300.0));
        assert_eq!((Size::Compact.step(1), Size::Wide.step(1), Size::Big.step(1), Size::Huge.step(1), Size::Compact.step(-1), Size::Custom.step(-1), Size::Custom.step(1)), (Size::Wide, Size::Big, Size::Huge, Size::Huge, Size::Compact, Size::Compact, Size::Wide));
        assert_eq!([Size::parse("small"), Size::parse("medium"), Size::parse("large"), Size::parse("xl"), Size::parse("xxl")], [Some(Size::Compact), Some(Size::Compact), Some(Size::Compact), Some(Size::Wide), Some(Size::Big)]);
        assert_eq!((Size::parse("huge"), Size::parse("custom"), Size::parse("x")), (Some(Size::Huge), Some(Size::Custom), None));
        assert_eq!(clamp_size((1.0, 9999.0)), (240.0, 3000.0));
    }

    #[test]
    fn remote_table() {
        let (c, w) = parse("[remote]\nenabled = true\nbind = \"100.1.2.3:9000\"\nsecret = \"abc\"\nroot = \"~/Project\"\nallowed_users = [\"me@x.io\"]\nuser_header = \"X-Email\"\nterminal = true\nlocal_bind = \"127.0.0.1:7879\"\n");
        assert!(w.is_empty(), "{w:?}");
        assert!(c.remote.enabled);
        assert_eq!(c.remote.bind, "100.1.2.3:9000");
        assert_eq!(c.remote.root.as_deref(), Some("~/Project"));
        assert_eq!(c.remote.allowed_users, vec!["me@x.io"]);
        assert_eq!(c.remote.user_header, "x-email");
        assert!(c.remote.terminal);
        assert_eq!(c.remote.local_bind.as_deref(), Some("127.0.0.1:7879"));
        assert_eq!(parse("").0.remote, Remote::default());
        assert!(!Remote::default().terminal);
    }
}
