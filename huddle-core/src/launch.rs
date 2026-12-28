//! New session: pick a directory, start `claude` (or `codex`) in its own tmux session. Process spawning stays in huddled except `launch`.
use crate::act::{self, ancestors, current_client, parent_of, raise, tmux};
use std::path::{Path, PathBuf};
use std::{env, fs};

pub const KEEP: usize = 10;

/// tmux session name from a directory: basename restricted to `[A-Za-z0-9_-]` (tmux also dislikes `.` and `:`).
pub fn sanitize(dir: &str) -> String {
    let base = Path::new(dir).file_name().map_or("claude".into(), |n| n.to_string_lossy().into_owned());
    let s: String = base.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' }).collect();
    let s = s.trim_start_matches('-');
    if s.is_empty() { "claude".into() } else { s.into() }
}

/// `name`, `name-2`, `name-3`... first one `taken` rejects.
pub fn unique(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut n = name.to_string();
    for i in 2.. {
        if !taken(&n) {
            break;
        }
        n = format!("{name}-{i}");
    }
    n
}

/// tmux argv: every part separate, so the prompt may hold anything. `--` keeps a prompt that starts with `-` from reading as a flag.
/// `agent` is `claude` or `codex`; Codex resumes with `codex resume --no-daemon -c … [--model M] -- <id> [prompt]`.
/// `--no-daemon`: Codex otherwise runs hooks in its shared background server, whose pane and pid are not this session's.
/// `check_for_update_on_startup=false`: the update dialog starts on "Update now", so a message's Enter updates Codex and closes it.
pub fn argv(agent: &str, name: &str, dir: &str, model: &str, prompt: &str, resume: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = ["new-session", "-d", "-s", name, "-c", dir, agent].map(Into::into).to_vec();
    if agent == "codex" {
        if resume.is_some() {
            a.push("resume".into());
        }
        a.extend(["--no-daemon", "-c", "check_for_update_on_startup=false"].map(Into::into));
        if !model.is_empty() {
            a.extend(["--model".into(), model.into()]);
        }
        if resume.is_some() || !prompt.is_empty() {
            a.push("--".into());
        }
        a.extend(resume.into_iter().map(Into::into));
        if !prompt.is_empty() {
            a.push(prompt.into());
        }
        return a;
    }
    if let Some(id) = resume {
        a.extend(["--resume".into(), id.into()]);
    }
    if !model.is_empty() {
        a.extend(["--model".into(), model.into()]);
    }
    if !prompt.is_empty() {
        a.extend(["--".into(), prompt.into()]);
    }
    a
}

/// `~/.claude/projects` folder name back to a path: `/` became `-`, so try every split and keep one that exists.
/// Lossy for names with `.` or `_` (those became `-` too); `project_cwd` is tried first.
pub fn decode_project(folder: &str, is_dir: &impl Fn(&Path) -> bool) -> Option<PathBuf> {
    fn go(base: &Path, parts: &[&str], is_dir: &impl Fn(&Path) -> bool) -> Option<PathBuf> {
        if parts.is_empty() {
            return Some(base.into());
        }
        (1..=parts.len()).find_map(|k| {
            let p = base.join(parts[..k].join("-"));
            is_dir(&p).then(|| go(&p, &parts[k..], is_dir)).flatten()
        })
    }
    let parts: Vec<&str> = folder.strip_prefix('-')?.split('-').collect();
    go(Path::new("/"), &parts, is_dir)
}

/// The `cwd` recorded in the first lines of the newest transcript of a projects folder.
pub fn project_cwd(folder: &Path) -> Option<String> {
    let newest = fs::read_dir(folder).ok()?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
    transcript_cwd(&newest.path())
}

/// First `cwd` a transcript records: the directory the session started in, which is where `claude --resume` finds it.
pub fn transcript_cwd(path: &Path) -> Option<String> {
    let head = act::read_head(path, 16384)?;
    head.lines().find_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?["cwd"].as_str().map(String::from))
}

/// Where Claude Code keeps session `id`'s transcript: `<projects>/*/<id>.jsonl`. The hook's `transcript_path` is built
/// from the current cwd, so it points nowhere once a session has moved into a worktree after it started.
pub fn find_transcript(projects: &Path, id: &str) -> Option<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None; // an id only, never a path
    }
    fs::read_dir(projects).ok()?.flatten().map(|d| d.path().join(format!("{id}.jsonl"))).find(|p| p.is_file())
}

/// Recent directories, most recent first, duplicates folded (latest time wins), only those that are still directories.
pub fn merge_recent(mut all: Vec<(String, u64)>, is_dir: impl Fn(&str) -> bool) -> Vec<String> {
    all.sort_by(|a, b| b.1.cmp(&a.1));
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|(p, _)| seen.insert(p.clone()) && is_dir(p)).map(|r| r.0).collect()
}

/// Directories of `projects/*` folders with their newest-file mtime (unix secs).
pub fn project_dirs(projects: &Path) -> Vec<(String, u64)> {
    fs::read_dir(projects).into_iter().flatten().flatten().filter_map(|e| {
        let secs = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        let dir = project_cwd(&e.path()).or_else(|| decode_project(&e.file_name().to_string_lossy(), &|p| p.is_dir()).map(|p| p.to_string_lossy().into()))?;
        Some((dir, secs))
    }).collect()
}

/// `~` and `~/x` to the home directory.
pub fn expand(p: &str) -> String {
    match p.strip_prefix('~') {
        Some(r) if r.is_empty() || r.starts_with('/') => format!("{}{r}", env::var("HOME").unwrap_or_default()),
        _ => p.into(),
    }
}

/// Subdirectories matching a typed path (`~` expands). Hidden ones only when the typed fragment starts with `.`.
pub fn complete(typed: &str) -> Vec<String> {
    let t = expand(typed);
    let (parent, frag) = t.rsplit_once('/').unwrap_or(("", &t));
    let parent = if parent.is_empty() { "/" } else { parent };
    let mut v: Vec<String> = fs::read_dir(parent).into_iter().flatten().flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(frag) && (!n.starts_with('.') || frag.starts_with('.')))
        .map(|n| format!("{}/{n}", parent.trim_end_matches('/'))).collect();
    v.sort();
    v.truncate(300); // also feeds the folder browser, so keep whole directories
    v
}

/// Push `dir` to the front of the remembered list (`ts\tpath` lines), keeping `KEEP`.
pub fn remember(list: &str, dir: &str, now: u64) -> String {
    let mut v: Vec<&str> = list.lines().filter(|l| l.split_once('\t').is_some_and(|x| x.1 != dir)).collect();
    let new = format!("{now}\t{dir}");
    v.insert(0, &new);
    v.truncate(KEEP);
    v.join("\n") + "\n"
}

pub fn parse_remembered(list: &str) -> Vec<(String, u64)> {
    list.lines().filter_map(|l| l.split_once('\t').and_then(|(t, p)| Some((p.into(), t.parse().ok()?)))).collect()
}

/// A Claude Code session id: letters, digits and `-` only, so it can never read as a flag or hold a path.
pub fn valid_session_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn codex_trust_dialog(screen: &str) -> bool {
    screen.contains("Trust this folder?") && screen.contains("Trust and continue")
}

/// tmux keys answering Claude Code's or Codex's folder trust dialog shown on `screen` (`capture-pane` text), or None when it is not on screen.
/// "allow" moves the cursor to "Yes, I trust this folder" unless it is already there, then confirms; "deny" is the dialog's esc (exit).
/// Codex (checked on 0.179.0): "› 1. Trust and continue" / "2. Back to Agent Command Center"; its esc goes back, so deny quits with ^C.
pub fn trust_keys(screen: &str, choice: &str) -> Option<&'static [&'static str]> {
    if codex_trust_dialog(screen) {
        let on_yes = screen.lines().any(|l| l.trim_start().starts_with('›') && l.contains("Trust and continue"));
        return match choice {
            "allow" if on_yes => Some(&["Enter"]),
            "allow" => Some(&["Up", "Enter"]),
            "deny" => Some(&["C-c"]),
            _ => None,
        };
    }
    if !screen.contains("trust this folder") {
        return None;
    }
    let on_yes = screen.lines().any(|l| l.contains('❯') && l.contains("Yes, I trust"));
    match choice {
        "allow" if on_yes => Some(&["Enter"]),
        "allow" => Some(&["Down", "Enter"]),
        "deny" => Some(&["Escape"]),
        _ => None,
    }
}

/// Validate, start the tmux session (`resume`: `claude --resume <id>`), bring it to the user. Returns the session name.
pub fn launch(agent: &str, dir: &str, model: &str, prompt: &str, resume: Option<&str>) -> Result<String, String> {
    if !matches!(agent, "claude" | "codex") {
        return Err("bad agent".into());
    }
    let dir = expand(dir);
    let dir = dir.as_str();
    if !Path::new(dir).is_absolute() || !Path::new(dir).is_dir() {
        return Err(format!("not a directory: {dir}"));
    }
    if model.starts_with('-') || model.contains(char::is_whitespace) {
        return Err("bad model".into());
    }
    if resume.is_some_and(|id| !valid_session_id(id)) {
        return Err("bad session id".into());
    }
    let name = unique(&sanitize(dir), |n| tmux(&["has-session", "-t", &format!("={n}")]).is_ok());
    let path = format!("{}:{}/.local/bin", env::var("PATH").unwrap_or_default(), env::var("HOME").unwrap_or_default());
    let a = argv(agent, &name, dir, model, prompt, resume);
    act::run(act::detached("tmux").args(&a).env("PATH", path))?;
    let clients = act::desk_clients().unwrap_or_default();
    match current_client(&clients) {
        Some((pid, tty, _)) => {
            tmux(&["switch-client", "-c", tty, "-t", &format!("={name}")])?;
            raise(&ancestors(pid, parent_of))?;
        }
        None => act::open_terminal(&format!("={name}"))?,
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_keys_only_when_the_dialog_shows() {
        let screen = " Accessing workspace:\n /tmp/x\n ❯ No, exit\n   Yes, I trust this folder\n enter to confirm · esc to cancel";
        assert_eq!(trust_keys(screen, "allow"), Some(&["Down", "Enter"][..]));
        assert_eq!(trust_keys(&screen.replace("❯ No", "  No").replace("  Yes", "❯ Yes"), "allow"), Some(&["Enter"][..]));
        assert_eq!(trust_keys(screen, "deny"), Some(&["Escape"][..]));
        assert_eq!(trust_keys(screen, "terminal"), None);
        assert_eq!(trust_keys("> ready\n", "allow"), None); // already trusted: claude's own prompt gets no keys
        let codex = "  Folder access\n  /tmp/x\n  Trust this folder? Codex can read, edit, and run files here.\n› 1. Trust and continue\n  2. Back to Agent Command Center\n  enter continue · esc back · ^c quit";
        assert_eq!(trust_keys(codex, "allow"), Some(&["Enter"][..]));
        assert_eq!(trust_keys(&codex.replace("› 1.", "  1.").replace("  2.", "› 2."), "allow"), Some(&["Up", "Enter"][..]));
        assert_eq!(trust_keys(codex, "deny"), Some(&["C-c"][..]));
        assert_eq!(trust_keys("› Ask Codex to do anything\n", "allow"), None);
    }

    #[test]
    fn names() {
        assert_eq!(sanitize("/home/alice/my.app v2"), "my-app-v2");
        assert_eq!(sanitize("/home/alice/.config"), "config");
        assert_eq!(sanitize("/"), "claude");
        let taken = |n: &str| ["gantry", "gantry-2"].contains(&n);
        assert_eq!(unique("gantry", taken), "gantry-3");
        assert_eq!(unique("other", taken), "other");
    }

    #[test]
    fn argv_separate_parts() {
        assert_eq!(argv("claude", "a", "/d", "", "", None), ["new-session", "-d", "-s", "a", "-c", "/d", "claude"]);
        let a = argv("claude", "a", "/d", "haiku", "-x; rm -rf $HOME", None);
        assert_eq!(a[7..], ["--model", "haiku", "--", "-x; rm -rf $HOME"]);
        assert_eq!(argv("claude", "a", "/d", "", "", Some("0a1b2c3d-1111")), ["new-session", "-d", "-s", "a", "-c", "/d", "claude", "--resume", "0a1b2c3d-1111"]);
        let codex = |m, p, r| argv("codex", "a", "/d", m, p, r)[6..].to_vec();
        assert_eq!(codex("", "", None), ["codex", "--no-daemon", "-c", "check_for_update_on_startup=false"]);
        assert_eq!(codex("o3", "-x", None), ["codex", "--no-daemon", "-c", "check_for_update_on_startup=false", "--model", "o3", "--", "-x"]);
        assert_eq!(codex("", "", Some("0a1b2c3d-1111")), ["codex", "resume", "--no-daemon", "-c", "check_for_update_on_startup=false", "--", "0a1b2c3d-1111"]);
        assert_eq!(codex("o3", "go", Some("0a1b2c3d-1111")), ["codex", "resume", "--no-daemon", "-c", "check_for_update_on_startup=false", "--model", "o3", "--", "0a1b2c3d-1111", "go"]);
    }

    #[test]
    fn session_ids() {
        assert!(valid_session_id("6f1c2d3e-0a1b-4c5d-8e9f-001122334455"));
        for bad in ["", "short", "-resume-me-now", "abc def ghi", "a;rm -rf /x", "../../etc/passwd", "ünïcödé-id-1"] {
            assert!(!valid_session_id(bad), "{bad}");
        }
        assert!(launch("claude", "/", "", "", Some("-bad")).is_err());
        assert!(launch("sh", "/", "", "", None).is_err());
    }

    #[test]
    fn transcript_found_by_id_with_its_start_dir() {
        let d = std::env::temp_dir().join(format!("huddle-tr-{}", std::process::id()));
        fs::create_dir_all(d.join("-home-a")).unwrap();
        fs::create_dir_all(d.join("-home-a--claude-worktrees-x")).unwrap();
        let t = d.join("-home-a/abc-1.jsonl");
        fs::write(&t, "{\"type\":\"x\"}\n{\"cwd\":\"/home/a\"}\n{\"cwd\":\"/home/a/.claude/worktrees/x\"}\n").unwrap();
        assert_eq!(find_transcript(&d, "abc-1"), Some(t.clone()));
        assert_eq!(transcript_cwd(&t).as_deref(), Some("/home/a"));
        assert_eq!(find_transcript(&d, "nope"), None);
        assert_eq!(find_transcript(&d, "../-home-a/abc-1"), None);
        assert_eq!(find_transcript(&d, ""), None);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn decode() {
        let dirs = ["/home", "/home/alice", "/home/alice/claude-config", "/home/alice/claude"];
        let is_dir = |p: &Path| dirs.contains(&p.to_str().unwrap());
        assert_eq!(decode_project("-home-alice-claude-config", &is_dir), Some("/home/alice/claude-config".into()));
        assert_eq!(decode_project("-home-alice", &is_dir), Some("/home/alice".into()));
        assert_eq!(decode_project("-home-nope", &is_dir), None);
    }

    #[test]
    fn recent_order_and_dedupe() {
        let all = vec![("/a".into(), 10), ("/b".into(), 30), ("/a".into(), 20), ("/gone".into(), 99)];
        assert_eq!(merge_recent(all, |p| p != "/gone"), ["/b", "/a"]);
    }

    #[test]
    fn remembered_keeps_ten_unique() {
        let mut l = String::new();
        for i in 0..12 {
            l = remember(&l, &format!("/d{i}"), i);
        }
        l = remember(&l, "/d5", 50);
        let r = parse_remembered(&l);
        assert_eq!((r.len(), r[0].clone(), r.iter().filter(|x| x.0 == "/d5").count()), (10, ("/d5".into(), 50), 1));
    }

    #[test]
    fn completes_and_cwd() {
        let d = env::temp_dir().join(format!("huddle-launch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("alpha")).unwrap();
        fs::create_dir_all(d.join("alps/.hid")).unwrap();
        fs::create_dir_all(d.join(".dot")).unwrap();
        fs::write(d.join("alfile"), "").unwrap();
        let p = d.display().to_string();
        assert_eq!(complete(&format!("{p}/al")), [format!("{p}/alpha"), format!("{p}/alps")]);
        assert_eq!(complete(&format!("{p}/")).len(), 2);
        assert_eq!(expand("~x"), "~x");
        fs::write(d.join("alps/t.jsonl"), "{\"type\":\"summary\"}\n{\"cwd\":\"/x/y\"}\n").unwrap();
        assert_eq!(project_cwd(&d.join("alps")).as_deref(), Some("/x/y"));
        let _ = fs::remove_dir_all(d);
    }

    /// Real launch into a temp dir: `cargo test -p huddle-core -- --ignored launch_real --nocapture`
    #[test]
    #[ignore]
    fn launch_real() {
        let d = env::temp_dir().join("huddle-real-launch");
        fs::create_dir_all(&d).unwrap();
        println!("{}", launch("claude", d.to_str().unwrap(), "haiku", "reply ok", None).unwrap());
    }
}
