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

/// Run a one-shot KWin script over D-Bus. Its `print()` output goes to the user journal (see `fullscreen_active`).
fn run_script(name: &str, js: &str) -> Result<(), String> {
    let f = env::temp_dir().join(format!("{name}-{}.js", std::process::id()));
    fs::write(&f, js).map_err(|e| e.to_string())?;
    let q = |a: &[&str]| run(Command::new("qdbus6").arg("org.kde.KWin").args(a));
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", name]);
    let id = q(&["/Scripting", "org.kde.kwin.Scripting.loadScript", &f.to_string_lossy(), name]);
    let ran = id.and_then(|id| q(&[&format!("/Scripting/Script{id}"), "org.kde.kwin.Script.run"]));
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", name]);
    let _ = fs::remove_file(f);
    ran.map(drop)
}

/// Raise the KDE window of the first of `pids` that has one.
pub fn raise(pids: &[u64]) -> Result<(), String> {
    run_script("huddle-raise", &kwin_script(pids))
}

/// KWin script: print `huddle-game <nonce> 1|0` (1 = active window is fullscreen and not Agent Huddle) plus its caption.
pub fn game_script(nonce: &str) -> String {
    format!("const a = workspace.activeWindow;\nprint('huddle-game {nonce} ' + (a && a.fullScreen && a.caption !== 'Agent Huddle' ? 1 : 0) + ' ' + (a ? a.caption : ''));\n")
}

/// Find our nonce's line in journal text: `Some((fullscreen, caption))`.
pub fn parse_game(journal: &str, nonce: &str) -> Option<(bool, String)> {
    let l = journal.lines().rev().find_map(|l| l.split_once(&format!("huddle-game {nonce} ")))?.1;
    Some((l.starts_with('1'), l.get(2..).unwrap_or("").into()))
}

/// Is the active window a fullscreen non-huddle window? KWin scripts cannot return values, so the one-shot script
/// prints a nonce-tagged line and we read it back from the user journal (a few retries: journald lags a little).
/// Any failure reads as "no game": a missed silence beats a lost notification.
pub fn fullscreen_active() -> Option<(bool, String)> {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static N: AtomicU32 = AtomicU32::new(0);
    let nonce = format!("{}-{}", std::process::id(), N.fetch_add(1, Relaxed));
    run_script("huddle-game", &game_script(&nonce)).ok()?;
    for _ in 0..10 {
        let j = run(Command::new("journalctl").args(["--user", "-o", "cat", "--since", "-10 seconds", "-g", &format!("huddle-game {nonce} ")])).unwrap_or_default();
        if let Some(r) = parse_game(&j, &nonce) {
            return Some(r);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    None
}

/// Game-mode gate: caches the fullscreen probe for 2 s and remembers silenced events for one catch-up notification.
#[derive(Default)]
pub struct Game {
    cache: Option<(u64, bool)>,
    missed: bool,
}

impl Game {
    /// `fires`: a sound/notification wants to go out now. `needs`: sessions with a needs-you tag now.
    /// Returns (stay silent, catch-up count to announce). Probes only when `fires` or something was missed: no polling.
    pub fn step(&mut self, now: u64, fires: bool, needs: usize, probe: impl FnOnce() -> bool) -> (bool, Option<usize>) {
        if !fires && !self.missed {
            return (false, None);
        }
        let game = match self.cache {
            Some((t, g)) if now.saturating_sub(t) < 2 => g,
            _ => {
                let g = probe();
                self.cache = Some((now, g));
                g
            }
        };
        if game {
            self.missed |= fires;
            return (true, None);
        }
        let catch = std::mem::take(&mut self.missed) && needs > 0;
        (false, catch.then_some(needs))
    }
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
    // whisrs gives the agent a new bg id per session: trust its file at click time over our cached id.
    let fresh = std::fs::read_to_string(crate::voice::agents_path()).ok().and_then(|t| crate::voice::bg_id_of(&t, name));
    let bg_id = fresh.as_deref().filter(|b| plain(b)).unwrap_or(bg_id);
    let (win, target) = (format!("voice:{name}"), format!("{sid}:"));
    let open = tmux(&["list-windows", "-t", &target, "-F", "#{window_id}\t#{window_name}\t#{pane_start_command}"])?;
    match pick_window(&open, &win, bg_id) {
        Some(id) => tmux(&["select-window", "-t", id])?,
        None => tmux(&["new-window", "-t", &target, "-n", &win, "claude", "attach", bg_id])?,
    };
    raise(&ancestors(pid, parent_of))
}

/// The voice window to reuse: same name AND its pane still runs `claude attach <bg_id>`.
/// A same-named window running anything else (e.g. restored by tmux-resurrect as `claude --continue`) is never reused.
pub fn pick_window<'a>(listing: &'a str, win: &str, bg_id: &str) -> Option<&'a str> {
    listing.lines().find_map(|l| {
        let mut f = l.splitn(3, '\t');
        let (id, name, cmd) = (f.next()?, f.next()?, f.next().unwrap_or(""));
        let attached = cmd.split_whitespace().collect::<Vec<_>>().windows(3).any(|w| w[0].ends_with("claude") && w[1] == "attach" && w[2] == bg_id);
        (name == win && attached).then_some(id)
    })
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
    #[test]
    #[ignore] // opens a real tmux window: HUDDLE_TEST_VOICE=<agent name> cargo test -- --ignored voice_jump_real
    fn voice_jump_real() {
        let n = std::env::var("HUDDLE_TEST_VOICE").expect("HUDDLE_TEST_VOICE");
        super::jump_voice(&n, "stale0000").unwrap();
    }

    #[test]
    fn voice_window_reused_only_when_attached_to_this_session() {
        let l = "@1\tvoice:claude\tclaude --continue\n@2\tvoice:claude\tclaude attach old123\n@3\tvoice:claude\tclaude attach 5b326a0d\n";
        assert_eq!(super::pick_window(l, "voice:claude", "5b326a0d"), Some("@3"));
        assert_eq!(super::pick_window(l, "voice:claude", "zzz"), None);
        assert_eq!(super::pick_window("@1\tvoice:claude\tclaude --continue\n", "voice:claude", "5b326a0d"), None);
        assert_eq!(super::pick_window(l, "voice:other", "5b326a0d"), None);
    }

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

    #[test]
    fn game_probe_parse() {
        let j = "noise\nhuddle-game 7-0 0 old\nhuddle-game 7-1 1 Iron Nest: X\n";
        assert_eq!(parse_game(j, "7-1"), Some((true, "Iron Nest: X".into())));
        assert_eq!(parse_game(j, "7-0"), Some((false, "old".into())));
        assert_eq!(parse_game(j, "7-2"), None);
        assert!(game_script("n").contains("huddle-game n "));
    }

    #[test]
    fn game_gate() {
        let mut g = Game::default();
        assert_eq!(g.step(0, false, 3, || panic!("idle must not probe")), (false, None));
        assert_eq!(g.step(10, true, 1, || true), (true, None)); // game: silent, remembered
        assert_eq!(g.step(11, true, 1, || panic!("cached")), (true, None)); // cache hit within 2 s
        assert_eq!(g.step(30, false, 2, || false), (false, Some(2))); // left: one catch-up
        assert_eq!(g.step(60, false, 2, || panic!("nothing missed")), (false, None)); // no repeat
        assert_eq!(g.step(70, true, 1, || true), (true, None));
        assert_eq!(g.step(100, false, 0, || false), (false, None)); // tags gone: none
        let mut g = Game::default();
        assert_eq!(g.step(5, true, 1, || false), (false, None)); // normal fire, nothing missed
        assert_eq!(g.step(6, true, 1, || true), (false, None)); // 1 s old cache still "no game"
        assert_eq!(g.step(8, true, 1, || true), (true, None)); // expired: re-probed
    }

    /// Real probe (read-only): `cargo test -p huddle-core -- --ignored game_real --nocapture`
    #[test]
    #[ignore]
    fn game_real() {
        println!("fullscreen_active = {:?}", fullscreen_active());
    }

    /// Real jump: `HUDDLE_TEST_PANE=%N cargo test -p huddle-core -- --ignored jump_real`
    #[test]
    #[ignore]
    fn jump_real() {
        jump_tmux(&env::var("HUDDLE_TEST_PANE").unwrap()).unwrap();
    }
}
