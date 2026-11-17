//! Jump / close helpers: pid walks, tmux and KWin command building. Process spawning stays in huddled.
use crate::Session;
use std::process::Command;
use std::{env, fs};

/// Parent pid from `/proc/<pid>/stat` text. The comm field may contain spaces, so split after the last ')'.
pub fn stat_ppid(stat: &str) -> Option<u64> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

pub fn parent_of(pid: u64) -> Option<u64> {
    stat_ppid(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?).filter(|&p| p > 1)
}

/// `start` and its ancestors, nearest first.
pub fn ancestors(start: u64, parent: impl Fn(u64) -> Option<u64>) -> Vec<u64> {
    let mut v = vec![start];
    while let Some(p) = parent(*v.last().unwrap()).filter(|p| !v.contains(p)) {
        v.push(p);
    }
    v
}

/// The claude process: nearest ancestor of the hook's parent (a shell, usually) whose comm is `claude`.
pub fn claude_pid(ppid: u64, parent: impl Fn(u64) -> Option<u64>, comm: impl Fn(u64) -> Option<String>) -> Option<u64> {
    ancestors(ppid, parent).into_iter().find(|&p| comm(p).is_some_and(|c| c.trim() == "claude"))
}

pub fn proc_comm(pid: u64) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm")).ok()
}

/// Pick the tmux client for a pane: one on the pane's session if any, else the first. Input: `pid tty session_id` lines.
pub fn pick_client<'a>(clients: &'a str, session_id: &str) -> Option<(u64, &'a str)> {
    let rows: Vec<_> = clients.lines().filter_map(|l| {
        let mut f = l.split_whitespace();
        Some((f.next()?.parse().ok()?, f.next()?, f.next()?))
    }).collect();
    let r = rows.iter().find(|r| r.2 == session_id).or(rows.first())?;
    Some((r.0, r.1))
}

/// KWin script: activate the first window owned by one of `pids` (given nearest first). Pids are numeric: no injection.
pub fn kwin_script(pids: &[u64]) -> String {
    let list: Vec<String> = pids.iter().map(u64::to_string).collect();
    format!(
        "const pids = [{}];\nconst ws = workspace.windowList();\nfor (const p of pids) {{ const w = ws.find(w => w.pid === p); if (w) {{ workspace.activeWindow = w; print('huddle-raised ' + w.caption); break; }} }}\n",
        list.join(",")
    )
}

/// Branch and whether `cwd` is a linked worktree (`.git` is a file), found by walking up to the nearest `.git`.
pub fn git_head(cwd: &str) -> Option<(String, bool)> {
    let dot = std::path::Path::new(cwd).ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    let (dir, wt) = match fs::read_to_string(&dot) {
        Ok(f) => (std::path::PathBuf::from(f.strip_prefix("gitdir:")?.trim()), true), // linked worktree: `.git` is a file
        Err(_) => (dot, false),
    };
    Some((crate::head_branch(&fs::read_to_string(dir.join("HEAD")).ok()?), wt))
}

/// Last `n` bytes of a file (transcripts are big; only the tail has the latest usage).
pub fn read_tail(path: &str, n: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(path).ok()?;
    f.seek(SeekFrom::End(-(n.min(f.metadata().ok()?.len()) as i64))).ok()?;
    let mut b = vec![];
    f.take(n).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into())
}

/// First `n` bytes of a file (a transcript's first lines).
pub fn read_head(path: &std::path::Path, n: u64) -> Option<String> {
    use std::io::Read;
    let mut b = vec![];
    fs::File::open(path).ok()?.take(n).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into())
}

pub fn run(cmd: &mut Command) -> Result<String, String> {
    let o = cmd.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().into())
    }
}

/// Raise the KDE window of the first of `pids` that has one: temp KWin script loaded over D-Bus.
pub fn raise(pids: &[u64]) -> Result<(), String> {
    let f = env::temp_dir().join(format!("huddle-raise-{}.js", std::process::id()));
    fs::write(&f, kwin_script(pids)).map_err(|e| e.to_string())?;
    let name = "huddle-raise";
    let q = |a: &[&str]| run(Command::new("qdbus6").arg("org.kde.KWin").args(a));
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", name]);
    let id = q(&["/Scripting", "org.kde.kwin.Scripting.loadScript", &f.to_string_lossy(), name]);
    let ran = id.and_then(|id| q(&[&format!("/Scripting/Script{id}"), "org.kde.kwin.Script.run"]));
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", name]);
    let _ = fs::remove_file(f);
    ran.map(drop)
}

pub fn tmux(args: &[&str]) -> Result<String, String> {
    run(Command::new("tmux").args(args))
}

/// Switch the tmux client to the pane, then raise the terminal window holding that client.
pub fn jump_tmux(pane: &str) -> Result<(), String> {
    let sid = tmux(&["display-message", "-p", "-t", pane, "#{session_id}"])?;
    let clients = tmux(&["list-clients", "-F", "#{client_pid} #{client_tty} #{session_id}"])?;
    let (pid, tty) = pick_client(&clients, &sid).ok_or("no tmux client attached")?;
    tmux(&["switch-client", "-c", tty, "-t", pane])?;
    raise(&ancestors(pid, parent_of))
}

/// Most recently active tmux client (the one the user is looking at). Input: `activity pid tty session_id` lines.
pub fn current_client(clients: &str) -> Option<(u64, &str, &str)> {
    clients.lines().filter_map(|l| {
        let mut f = l.split_whitespace();
        Some((f.next()?.parse::<u64>().ok()?, f.next()?.parse::<u64>().ok()?, f.next()?, f.next()?))
    }).max_by_key(|r| r.0).map(|r| (r.1, r.2, r.3))
}

/// Agent names and bg ids come from whisrs' file: refuse anything that could read as a flag.
fn plain(s: &str) -> bool {
    !s.starts_with('-') && !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Open `claude attach <bg_id>` in a tmux window `voice:<name>` of the current client's session (reusing it if open), then raise that terminal.
pub fn jump_voice(name: &str, bg_id: &str) -> Result<(), String> {
    if !plain(name) || !plain(bg_id) {
        return Err("bad agent name or id".into());
    }
    let clients = tmux(&["list-clients", "-F", "#{client_activity} #{client_pid} #{client_tty} #{session_id}"])?;
    let (pid, _, sid) = current_client(&clients).ok_or("no tmux client attached")?;
    let (win, target) = (format!("voice:{name}"), format!("{sid}:"));
    let open = tmux(&["list-windows", "-t", &target, "-F", "#{window_id} #{window_name}"])?;
    match open.lines().find_map(|l| l.split_once(' ').filter(|w| w.1 == win)) {
        Some((id, _)) => tmux(&["select-window", "-t", id])?,
        None => tmux(&["new-window", "-t", &target, "-n", &win, "claude", "attach", bg_id])?,
    };
    raise(&ancestors(pid, parent_of))
}

pub enum Target {
    Tmux(String),
    Vscode(String),
    Unknown,
}

pub fn target(s: &Session) -> Target {
    match (&s.tmux_pane, s.term_program.as_deref()) {
        (Some(p), _) => Target::Tmux(p.clone()),
        (None, Some("vscode")) => Target::Vscode(s.cwd.clone()),
        _ => Target::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_with_spaces_in_comm() {
        assert_eq!(stat_ppid("42 (tmux: client) S 2287 42 42 0"), Some(2287));
        assert_eq!(stat_ppid("garbage"), None);
    }

    #[test]
    fn walk_and_claude() {
        let tree = |p| match p { 5 => Some(4), 4 => Some(3), 3 => Some(2), _ => None };
        assert_eq!(ancestors(5, tree), vec![5, 4, 3, 2]);
        let comm = |p| Some(if p == 4 { "claude\n" } else { "sh" }.to_string());
        assert_eq!(claude_pid(5, tree, comm), Some(4));
        assert_eq!(claude_pid(5, tree, |_| None), None);
        assert_eq!(ancestors(1, |_| Some(1)), vec![1]); // cycle guard
    }

    #[test]
    fn client_pick() {
        let c = "10 /dev/pts/0 $0\n11 /dev/pts/1 $1\n";
        assert_eq!(pick_client(c, "$1"), Some((11, "/dev/pts/1")));
        assert_eq!(pick_client(c, "$9"), Some((10, "/dev/pts/0")));
        assert_eq!(pick_client("", "$0"), None);
    }

    #[test]
    fn current_client_is_most_recent() {
        assert_eq!(current_client("100 10 /dev/pts/0 $0\n300 11 /dev/pts/1 $1\n200 12 /dev/pts/2 $2\n"), Some((11, "/dev/pts/1", "$1")));
        assert_eq!(current_client(""), None);
        assert!(plain("claude") && plain("b208792c") && !plain("-x") && !plain("a b") && !plain(""));
    }

    #[test]
    fn git_head_and_tail() {
        let d = env::temp_dir().join(format!("huddle-git-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("repo/.git")).unwrap();
        fs::create_dir_all(d.join("repo/sub")).unwrap();
        fs::write(d.join("repo/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(git_head(d.join("repo/sub").to_str().unwrap()), Some(("main".into(), false)));
        fs::create_dir_all(d.join("wt")).unwrap();
        fs::create_dir_all(d.join("gd")).unwrap();
        fs::write(d.join("gd/HEAD"), "ref: refs/heads/feat\n").unwrap();
        fs::write(d.join("wt/.git"), format!("gitdir: {}\n", d.join("gd").display())).unwrap();
        assert_eq!(git_head(d.join("wt").to_str().unwrap()), Some(("feat".into(), true)));
        fs::write(d.join("t"), "0123456789").unwrap();
        assert_eq!(read_tail(d.join("t").to_str().unwrap(), 4).as_deref(), Some("6789"));
        assert_eq!(read_tail(d.join("t").to_str().unwrap(), 99).as_deref(), Some("0123456789"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn script_lists_pids() {
        assert!(kwin_script(&[3, 2]).contains("const pids = [3,2];"));
    }

    /// Real jump: `HUDDLE_TEST_PANE=%N cargo test -p huddle-core -- --ignored jump_real`
    #[test]
    #[ignore]
    fn jump_real() {
        jump_tmux(&env::var("HUDDLE_TEST_PANE").unwrap()).unwrap();
    }
}
