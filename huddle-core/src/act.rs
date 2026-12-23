//! Jump / close helpers: pid walks, tmux and KWin command building. Process spawning stays in huddled.
use crate::{Ref, Session};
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

/// The agent process: nearest ancestor of the hook's parent (a shell, or Codex itself) whose comm is `claude` or `codex`.
/// Nearest wins, so a Codex started from a Claude Code shell resolves to Codex.
pub fn agent_pid(ppid: u64, parent: impl Fn(u64) -> Option<u64>, comm: impl Fn(u64) -> Option<String>) -> Option<u64> {
    ancestors(ppid, parent).into_iter().find(|&p| comm(p).is_some_and(|c| matches!(c.trim(), "claude" | "codex")))
}

pub fn proc_comm(pid: u64) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm")).ok()
}

/// Pick the tmux client for a pane: one on the pane's session if any, else the most recently active one.
/// Input: `activity pid tty session_id` lines.
pub fn pick_client<'a>(clients: &'a str, session_id: &str) -> Option<(u64, &'a str)> {
    let on = clients.lines().find_map(|l| {
        let mut f = l.split_whitespace().skip(1);
        let (pid, tty, sid) = (f.next()?.parse().ok()?, f.next()?, f.next()?);
        (sid == session_id).then_some((pid, tty))
    });
    on.or_else(|| current_client(clients).map(|(p, t, _)| (p, t)))
}

/// Which way to stop a tmux session's claude: its pid if known, else the pane, but only when that leaves the tmux session alive.
#[derive(Debug, PartialEq)]
pub enum CloseHow { Pid(u64), KillPane, Refuse }

/// `windows_panes` is tmux `#{session_windows} #{window_panes}`.
pub fn close_how(pid: Option<u64>, windows_panes: &str) -> CloseHow {
    if let Some(p) = pid { return CloseHow::Pid(p); }
    let n: Vec<u32> = windows_panes.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if n.len() == 2 && n[0] + n[1] > 2 { CloseHow::KillPane } else { CloseHow::Refuse }
}

/// Codex sends no hook before the first prompt. Its dedicated launcher pane has
/// no hook PID yet and may be the only pane. Never use this exception for a shell.
pub fn close_codex_launcher(x: &Session, mut run: impl FnMut(&[&str]) -> Result<String, String>) -> Result<bool, String> {
    let Some(name) = x.id.strip_prefix(crate::PLACEHOLDER).filter(|_| x.agent.as_deref() == Some("codex")) else {
        return Ok(false);
    };
    let pane = x.tmux_pane.as_deref().ok_or("missing Codex pane")?;
    if !pane.strip_prefix('%').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err("bad tmux pane".into());
    }
    let info = run(&["display-message", "-p", "-t", pane, "#{pane_id}\t#{session_name}\t#{pane_start_command}"])?;
    let mut fields = info.splitn(3, '\t');
    let (id, session, command) = (fields.next(), fields.next(), fields.next().unwrap_or_default());
    let mut args = command.split_whitespace();
    let codex = args.next() == Some("codex") && matches!(
        (args.next(), args.next()), (Some("--no-daemon"), _) | (Some("resume"), Some("--no-daemon"))
    );
    if id != Some(pane) || session != Some(name) || !codex {
        return Err("can't verify the original Codex pane".into());
    }
    let _ = run(&["set-option", "-t", pane, "detach-on-destroy", "off"]);
    run(&["kill-pane", "-t", pane])?;
    Ok(true)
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
pub fn git_head(cwd: &str) -> Option<(String, Option<String>, String)> {
    let checkout = std::path::Path::new(cwd).ancestors().find(|d| d.join(".git").exists())?;
    let dot = checkout.join(".git");
    let (dir, wt) = match fs::read_to_string(&dot) {
        Ok(f) => (std::path::PathBuf::from(f.strip_prefix("gitdir:")?.trim()), true), // linked worktree: `.git` is a file
        Err(_) => (dot.clone(), false),
    };
    // Main repo root: a worktree's gitdir is `<root>/.git/worktrees/<name>`, so the folder holding that `.git`.
    let root = dir.ancestors().find(|d| d.file_name().is_some_and(|n| n == ".git")).unwrap_or(&dot).parent()?;
    Some((crate::head_branch(&fs::read_to_string(dir.join("HEAD")).ok()?), wt.then(|| checkout.to_string_lossy().into_owned()), root.to_string_lossy().into_owned()))
}

/// Issue number of a branch named `N-slug`.
pub fn issue_from_branch(branch: &str) -> Option<u32> {
    let n = branch.split_once('-')?.0;
    n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse().ok()).flatten()
}

/// `gh pr|issue view --json number,url,title,state` output.
pub fn parse_gh_pr_view(json: &str) -> Option<Ref> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let f = |k| v.get(k).and_then(|x| x.as_str()).map(String::from);
    Some(Ref { number: v.get("number")?.as_u64()?.try_into().ok()?, url: f("url"), title: f("title"), state: f("state").map(|s| s.to_lowercase()) })
}

fn gh_view(gh: &std::path::Path, cwd: &str, args: &[&str]) -> Option<Ref> {
    let (ok, out, _) = gh_run(Command::new(gh).args(args).args(["--json", "number,url,title,state"]).current_dir(cwd), 5)?;
    ok.then(|| parse_gh_pr_view(&out)).flatten()
}

/// (success, stdout, stderr) of a `gh` command; None when it cannot start or takes more than `secs`.
/// Both pipes are drained meanwhile: past 64 KB of output gh would block on them until the timeout.
fn gh_run(c: &mut Command, secs: u64) -> Option<(bool, String, String)> {
    use std::{io::Read, process::Stdio};
    fn drain(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut b = vec![];
            let _ = r.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into()
        })
    }
    let mut c = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let (out, err) = (drain(c.stdout.take()?), drain(c.stderr.take()?));
    // shortcut: poll try_wait every 20 ms; this runs off the event thread, a few times a minute at most.
    for _ in 0..secs * 50 {
        if let Some(st) = c.try_wait().ok()? {
            return Some((st.success(), out.join().ok()?, err.join().ok()?));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = c.kill();
    let _ = c.wait();
    None
}

/// What GitHub says about the PRs `urls`, in one call. None: no gh, offline or an error, and nothing is known.
pub fn gh_prs(path: &str, urls: &[String]) -> Option<Vec<crate::pr::View>> {
    // One unknown PR makes gh exit 1 with the others in its output: the output decides, not the exit code.
    let (_, out, _) = gh_run(Command::new(which(path, "gh")?).args(crate::pr::query(urls)), 10)?;
    crate::pr::parse(urls, &out)
}

/// Merge the PR if GitHub allows it now and its head is still `sha`: asked again here, whatever the screen showed.
/// Also returns what GitHub said meanwhile, for the label.
pub fn gh_merge(path: &str, url: &str, sha: &str) -> (Option<crate::pr::View>, Result<(), String>) {
    let (Some(gh), Some(mut v)) = (which(path, "gh"), gh_prs(path, &[url.into()]).and_then(|mut v| v.pop())) else {
        return (None, Err("not merged: no answer from GitHub".into()));
    };
    let args = match crate::pr::merge_args(&v, sha) {
        Ok(a) => a,
        Err(e) => return (Some(v), Err(e)),
    };
    let done = match gh_run(Command::new(gh).args(args), 30) {
        Some((true, ..)) => Ok(v.state = "merged".into()),
        Some((_, _, err)) => Err(format!("not merged: {}", crate::pr::clean(&err, 300))),
        None => Err("no answer from GitHub: the PR may be merged, check it there".into()),
    };
    (Some(v), done)
}

/// Executable `name` in the `path` dirs (or `name` itself when it holds a '/').
pub fn which(path: &str, name: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let direct = name.contains('/').then(|| std::path::PathBuf::from(name));
    let mut cands = direct.into_iter().chain(path.split(':').filter(|_| !name.contains('/')).map(|d| std::path::Path::new(d).join(name)));
    cands.find(|g| g.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// (issue, pr) for the branch checked out in `cwd`, asking GitHub through `gh` found in the `path` dirs. No gh: (None, None).
fn lookup(path: &str, cwd: &str, branch: &str) -> (Option<Ref>, Option<Ref>) {
    let Some(gh) = which(path, "gh") else { return (None, None) };
    let issue = issue_from_branch(branch).and_then(|n| gh_view(&gh, cwd, &["issue", "view", &n.to_string()]));
    (issue, gh_view(&gh, cwd, &["pr", "view"]))
}

pub fn gh_lookup(cwd: &str, branch: &str) -> (Option<Ref>, Option<Ref>) {
    lookup(&env::var("PATH").unwrap_or_default(), cwd, branch)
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

/// Run `argv` (no shell). A failure within `wait_ms` returns its stderr; still running after that counts as started
/// (a reaper thread waits for it, so no <defunct>). Recording commands may stay up until the user stops them.
pub fn spawn_wait(argv: &[String], wait_ms: u64) -> Result<(), String> {
    use std::process::Stdio;
    let (prog, args) = argv.split_first().ok_or("no command")?;
    let mut c = Command::new(prog).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{prog}: {e}"))?;
    for _ in 0..wait_ms / 20 {
        if let Some(st) = c.try_wait().map_err(|e| e.to_string())? {
            let mut err = String::new();
            if let Some(mut e) = c.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut e, &mut err);
            }
            return if st.success() { Ok(()) } else { Err(if err.trim().is_empty() { format!("{prog} failed ({st})") } else { err.trim().into() }) };
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Reaper: drain stderr so a chatty long-running tool never blocks on a full pipe, then wait (no <defunct>).
    std::thread::spawn(move || {
        if let Some(mut e) = c.stderr.take() {
            let _ = std::io::copy(&mut e, &mut std::io::sink());
        }
        drop(c.wait())
    });
    Ok(())
}

pub fn run(cmd: &mut Command) -> Result<String, String> {
    let o = cmd.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().into())
    }
}

/// A command for a program that must outlive Huddle. systemd ends everything in a service's group when the service crashes,
/// restarts or stops, and a tmux server born there takes every agent with it: `prog` gets a scope of its own instead.
/// Plain where that cannot work: no systemd user manager, systemd before 254 (no `--expand-environment`), or no `prog`
/// (systemd-run would start, so its caller would see no error).
pub fn detached(prog: &str) -> Command {
    let scope = |prog: &str| {
        let mut c = Command::new("systemd-run");
        // Without --description the arguments (the prompt) land in the journal; without --expand-environment=no systemd rewrites the `$` in them.
        c.args(["--user", "--scope", "--quiet", "--collect", "--description=Agent Huddle terminal", "--expand-environment=no", "--", prog]);
        c
    };
    if which(&env::var("PATH").unwrap_or_default(), prog).is_some() && run(&mut scope("true")).is_ok() {
        scope(prog)
    } else {
        Command::new(prog)
    }
}

/// One KWin script call at a time: see `kwin_options` for how two can clash.
static KWIN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Run a one-shot KWin script over D-Bus. Its `print()` output goes to the user journal (see `fullscreen_active`).
fn run_script(name: &str, js: &str) -> Result<(), String> {
    let _one = KWIN.lock();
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

/// Give `game_mode` and `always_on_top` to the installed KWin script, and load it again so that it reads them.
/// One script does both: KWin numbers a new script by how many are loaded, so with a second resident one, `run_script`'s could get a number in use and never run.
/// `/KWin reconfigure` does not unload a script: unloadScript does, Scripting.start loads the enabled ones.
pub fn kwin_options(game_mode: bool, on_top: bool) {
    const NAME: &str = "agent-huddle-gamemode";
    let home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{}/.local/share", env::var("HOME").unwrap_or_default()));
    if !std::path::Path::new(&home).join("kwin/scripts").join(NAME).is_dir() {
        return; // not KDE, or uninstalled: never enable what is not there
    }
    let _one = KWIN.lock();
    for (group, key, on) in [("Script-agent-huddle-gamemode", "gameMode", game_mode), ("Script-agent-huddle-gamemode", "onTop", on_top), ("Plugins", "agent-huddle-gamemodeEnabled", true)] {
        let _ = run(Command::new("kwriteconfig6").args(["--file", "kwinrc", "--group", group, "--key", key, if on { "true" } else { "false" }]));
    }
    let q = |a: &[&str]| run(Command::new("qdbus6").arg("org.kde.KWin").args(a));
    let _ = q(&["/KWin", "reconfigure"]); // KWin reads kwinrc again
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.unloadScript", NAME]);
    let _ = q(&["/Scripting", "org.kde.kwin.Scripting.start"]);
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
/// tmux clients as `activity pid tty session_id` lines, without the web terminal's tabs (`huddle-web-*`):
/// typing there makes them the most active client, but they are no terminal on the desk to switch or raise.
pub fn desk_clients() -> Result<String, String> {
    let all = tmux(&["list-clients", "-F", "#{client_activity} #{client_pid} #{client_tty} #{session_id}\t#{session_name}"])?;
    Ok(desk_only(&all))
}

fn desk_only(all: &str) -> String {
    all.lines().filter_map(|l| l.split_once('\t')).filter(|(_, n)| !n.starts_with(crate::remote::TERM_PREFIX)).map(|(l, _)| l).collect::<Vec<_>>().join("\n")
}

pub fn jump_tmux(pane: &str) -> Result<(), String> {
    let sid = tmux(&["display-message", "-p", "-t", pane, "#{session_id}"])?;
    let clients = desk_clients()?;
    let Some((pid, tty)) = pick_client(&clients, &sid) else {
        // No terminal shows tmux any more (its window was closed): open one on this pane.
        tmux(&["select-window", "-t", pane])?;
        tmux(&["select-pane", "-t", pane])?;
        return open_terminal(&sid);
    };
    tmux(&["switch-client", "-c", tty, "-t", pane])?;
    raise(&ancestors(pid, parent_of))
}

/// A new Konsole window attached to tmux session `target` (an id like `$3`, or `=name`).
pub fn open_terminal(target: &str) -> Result<(), String> {
    let mut c = detached("konsole").args(["-e", "tmux", "attach", "-t", target]).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || drop(c.wait())); // reap: no <defunct> child
    Ok(())
}

/// A new Konsole on a fresh tmux session in `cwd`, with `cmd` typed at the prompt; `go` also presses Enter, else the user reads it first.
/// The session dies with its window: `destroy-unattached` is set only once Konsole's client is attached (before, it would kill it at once).
/// Every tmux call names its target: an untargeted one would hit the session tmux thinks is current.
pub fn open_shell(cwd: &str, cmd: Option<&str>, go: bool) -> Result<(), String> {
    let cmd = cmd.map(clean_reply).transpose()?;
    if cmd.as_ref().is_some_and(|c| c.contains('\n')) {
        return Err("a command must be one line".into());
    }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let name = format!("huddle-sh-{}{:09}", t.as_secs(), t.subsec_nanos());
    let mut c = detached("konsole").args(["--workdir", cwd, "-e", "tmux", "new-session", "-s", &name, "-c", cwd]).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || drop(c.wait())); // reap: no <defunct> child
    let target = format!("={name}");
    let mut tries = 0;
    while tmux(&["has-session", "-t", &target]).is_err() {
        tries += 1;
        if tries == 50 {
            return Err("the terminal did not open".into()); // 5 s
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let pane = format!("{target}:"); // set-option wants a pane target: a bare `=name` is "no such session"
    tmux(&["set-option", "-t", &pane, "destroy-unattached", "on"])?;
    if let Some(c) = cmd {
        tmux(&["send-keys", "-t", &pane, "-l", "--", &c])?;
        if go {
            tmux(&["send-keys", "-t", &pane, "Enter"])?;
        }
    }
    Ok(())
}

/// Text typed into a pane: no control characters (an ESC could do more than type, or end a paste). Line breaks may stay:
/// `type_text` pastes them, since a typed one would send the first line alone.
pub fn clean_reply(text: &str) -> Result<String, String> {
    let text = text.replace("\r\n", "\n").replace('\t', "    ");
    let t = text.trim();
    if t.is_empty() {
        return Err("empty message".into());
    }
    if t.chars().any(|c| c.is_control() && c != '\n') {
        return Err("message has control characters".into());
    }
    Ok(t.into())
}

/// Text goes in as one bracketed paste (`-p`), line breaks kept (`-r`); a one-line slash command is typed, so its menu runs.
/// Typed text is not safe for the rest: Codex takes fast keys as a paste and, for a few hundred characters or more,
/// the Enter behind them as a line break (checked on codex-cli 0.179.0: 2000 characters needed 1 s).
fn type_text(pane: &str, text: &str) -> Result<(), String> {
    if text.starts_with('/') && !text.contains('\n') {
        tmux(&["send-keys", "-t", pane, "-l", "--", text])?;
    } else {
        let buf = format!("huddle{}", pane.trim_start_matches('%'));
        tmux(&["set-buffer", "-b", &buf, "--", text])?;
        tmux(&["paste-buffer", "-p", "-r", "-d", "-b", &buf, "-t", pane])?;
    }
    std::thread::sleep(std::time::Duration::from_millis(150)); // an Enter right behind a paste can be taken as part of it
    Ok(())
}

/// Does the screen end with Claude Code's input box (`❯` first between two rules)? A dialog has options there instead, and
/// Enter would pick one. Unknown screens count as no.
fn input_box(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let rule = |l: &&str| l.starts_with("───");
    let Some(end) = lines.iter().rposition(rule) else { return false };
    let Some(top) = lines[..end].iter().rposition(rule) else { return false };
    lines[top + 1..end].first().and_then(|l| l.strip_prefix('❯')).is_some_and(|t| {
        let n = t.trim_start().trim_start_matches(|c: char| c.is_ascii_digit());
        n.len() == t.trim_start().len() || !n.starts_with('.') // "❯ 1. Yes"
    }) && !lines[end..].iter().any(|l| l.starts_with('❯'))
}

/// `send_text` while the agent works: Claude Code takes it at the next step. Only when its input box is on the screen.
pub fn send_text_busy(pane: &str, text: &str) -> Result<(), String> {
    if !input_box(&tmux(&["capture-pane", "-p", "-t", pane])?) {
        return Err("its terminal does not show the prompt, a dialog may be open: look there".into());
    }
    send_text(pane, text)
}

/// Type `text` as the next prompt into tmux `pane` and press Enter. Argv only, never a shell.
pub fn send_text(pane: &str, text: &str) -> Result<(), String> {
    if !pane.strip_prefix('%').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err("bad tmux pane".into());
    }
    type_text(pane, &clean_reply(text)?)?;
    tmux(&["send-keys", "-t", pane, "Enter"]).map(drop)
}

/// Biggest pasted image we keep: a 4K screenshot PNG is ~10 MB.
pub const PASTE_MAX: usize = 25 << 20;

/// Save pasted image bytes in `dir` (made 0700) under a name we pick; returns the path to type into the reply.
/// shortcut: files are never deleted, add a prune by age if the dir grows.
pub fn save_paste(dir: &std::path::Path, bytes: &[u8], mime: &str) -> Result<std::path::PathBuf, String> {
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return Err(format!("can't attach {mime}: only PNG, JPEG, GIF or WebP images")),
    };
    if bytes.is_empty() || bytes.len() > PASTE_MAX {
        return Err(format!("image is empty or over {} MB", PASTE_MAX >> 20));
    }
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|e| e.to_string())?;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let path = dir.join(format!("paste-{}-{:09}.{ext}", t.as_secs(), t.subsec_nanos()));
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Biggest file uploaded from the web page (any type, kept in memory while it arrives).
pub const UPLOAD_MAX: usize = 100 << 20;

/// Save an uploaded file under its own name, in a new folder of `dir` per upload (so names never clash or overwrite).
/// The name is reduced to a plain file name: no folders, no leading dot, no control characters.
/// shortcut: files are never deleted, like pastes.
pub fn save_upload(dir: &std::path::Path, name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    if bytes.is_empty() || bytes.len() > UPLOAD_MAX {
        return Err(format!("file is empty or over {} MB", UPLOAD_MAX >> 20));
    }
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|c| !c.is_control()).collect::<String>();
    let base = base.trim().trim_start_matches('.');
    let base = if base.is_empty() { "file" } else { base };
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let sub = dir.join(format!("{}-{:09}", t.as_secs(), t.subsec_nanos()));
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&sub).map_err(|e| e.to_string())?;
    let path = sub.join(base);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Most recently active tmux client (the one the user is looking at). Input: `activity pid tty session_id` lines.
pub fn current_client(clients: &str) -> Option<(u64, &str, &str)> {
    clients.lines().filter_map(|l| {
        let mut f = l.split_whitespace();
        Some((f.next()?.parse::<u64>().ok()?, f.next()?.parse::<u64>().ok()?, f.next()?, f.next()?))
    }).max_by_key(|r| r.0).map(|r| (r.1, r.2, r.3))
}

/// Agent names and bg ids come from whisrs' file: refuse anything that could read as a flag.
pub fn plain(s: &str) -> bool {
    !s.starts_with('-') && !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Open `claude attach <bg_id>` in a tmux window `voice:<name>` of the current client's session (reusing it if open), then raise that terminal.
pub fn jump_voice(name: &str, bg_id: &str) -> Result<(), String> {
    if !plain(name) || !plain(bg_id) {
        return Err("bad agent name or id".into());
    }
    let clients = desk_clients()?;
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
    fn only_the_input_box_takes_keys() {
        let r = "─".repeat(40);
        let ok = |s: String| super::input_box(&s);
        assert!(ok(format!("● Working\n{r}\n❯\u{a0}\n{r}\n  ⏵⏵ auto mode on\n\n")));
        assert!(ok(format!("{r}\n❯ a draft that\n  wraps\n{r}\n")));
        assert!(!ok(format!("{r}\n Bash command\n Do you want to proceed?\n❯ 1. Yes\n  2. No\n Esc to cancel")));
        assert!(!ok(format!("{r}\n ☐ Cache\nWhich cache?\n❯ 1. Redis\n  2. Memory\n{r}\n  3. Chat about this\n")));
        assert!(!ok(format!("{r}\n❯ 1. Yes\n  2. No\n{r}\n")));
        assert!(!ok(format!("{r}\n❯ old\n{r}\n Proceed?\n❯ 1. Yes\n")));
        assert!(!ok("$ ".into()) && !ok(String::new()));
    }
    #[test]
    #[ignore] // types into a real pane: HUDDLE_TEST_PANE=%5 HUDDLE_TEST_TEXT=hi cargo test -- --ignored busy_send_real
    fn busy_send_real() {
        super::send_text_busy(&std::env::var("HUDDLE_TEST_PANE").expect("pane"), &std::env::var("HUDDLE_TEST_TEXT").expect("text")).unwrap();
    }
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
    fn issue_from_branch_parses_number() {
        assert_eq!(issue_from_branch("13-new-session"), Some(13));
        assert_eq!((issue_from_branch("main"), issue_from_branch("fix-13"), issue_from_branch("")), (None, None, None));
    }

    #[test]
    fn parse_gh_pr_view_reads_state() {
        let r = parse_gh_pr_view(r#"{"number":22,"url":"https://github.com/o/r/pull/22","title":"T","state":"MERGED"}"#).unwrap();
        assert_eq!((r.number, r.state.as_deref(), r.title.as_deref()), (22, Some("merged"), Some("T")));
        assert!(parse_gh_pr_view("not json").is_none() && parse_gh_pr_view("{}").is_none());
    }

    /// A `gh` that runs `script`, alone in its folder; the PATH to give.
    fn fake_gh(name: &str, script: &str) -> String {
        let d = std::env::temp_dir().join(format!("huddle-gh-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        // Written by a child: a file this process had open for writing can be "busy" to run, when another test forks meanwhile.
        let gh = d.join("gh");
        run(Command::new("sh").args(["-c", r#"printf '#!/bin/sh\n%s\n' "$1" > "$2" && chmod 755 "$2""#, "sh", script]).arg(&gh)).unwrap();
        d.to_string_lossy().into()
    }

    #[test]
    fn gh_prs_reads_the_answer_even_when_gh_exits_1_and_survives_a_big_one() {
        let urls = ["https://github.com/o/r/pull/1".to_string()];
        let pr = r#"{"data":{"p0":{"pullRequest":{"state":"OPEN","title":"T","headRefOid":"abcdef1234","statusCheckRollup":{"state":"PENDING"}}}}"#;
        let p = fake_gh("ok", &format!("printf '%s' '{pr},\"pad\":\"'; /usr/bin/head -c 200000 /dev/zero | /usr/bin/tr '\\0' x; printf '\"}}'; echo oops >&2; exit 1"));
        assert_eq!(gh_prs(&p, &urls).unwrap()[0].ci, "running");
        assert_eq!(gh_prs(&fake_gh("off", "echo 'error connecting to api.github.com' >&2; exit 1"), &urls), None);
        assert_eq!(gh_prs("", &urls), None);
    }

    /// A `gh` that logs its merges, whose PR has head `sha`, and fails the merge with `refuse`.
    fn merging_gh(name: &str, sha: &str, refuse: &str) -> (String, std::path::PathBuf) {
        let log = env::temp_dir().join(format!("huddle-gh-{name}-{}.log", std::process::id()));
        let _ = fs::remove_file(&log);
        let pr = format!(r#"{{"state":"OPEN","title":"T","headRefOid":"{sha}","baseRefName":"main","isDraft":false,"isMergeQueueEnabled":false,"mergeStateStatus":"CLEAN"}}"#);
        let answer = format!(r#"{{"data":{{"p0":{{"viewerPermission":"WRITE","squashMergeAllowed":true,"pullRequest":{pr}}}}}}}"#);
        let end = if refuse.is_empty() { "exit 0".into() } else { format!("echo '{refuse}' >&2; exit 1") };
        (fake_gh(name, &format!("if [ \"$1\" = api ]; then echo '{answer}'; exit 0; fi\necho \"$@\" >> '{}'\n{end}", log.display())), log)
    }

    #[test]
    fn merge_runs_gh_once_on_the_commit_shown() {
        let (url, sha) = ("https://github.com/o/r/pull/1", "abcdef1234");
        let (p, log) = merging_gh("merge", sha, "");
        let (v, done) = gh_merge(&p, url, sha);
        assert_eq!((done, v.unwrap().state.as_str()), (Ok(()), "merged"));
        assert_eq!(fs::read_to_string(&log).unwrap(), format!("pr merge {url} --squash --match-head-commit {sha}\n"));
    }

    #[test]
    fn merge_is_refused_for_another_commit_by_github_or_without_gh() {
        let url = "https://github.com/o/r/pull/1";
        let (p, log) = merging_gh("moved", "bbbbbb5678", "");
        let (v, done) = gh_merge(&p, url, "abcdef1234");
        assert!(done.is_err_and(|e| e.contains("new commit")) && v.unwrap().sha == "bbbbbb5678");
        assert!(!log.exists(), "gh pr merge never ran");
        let (p, _) = merging_gh("policy", "abcdef1234", "the base branch policy prohibits the merge.");
        let (v, done) = gh_merge(&p, url, "abcdef1234");
        assert_eq!((done, v.unwrap().state.as_str()), (Err("not merged: the base branch policy prohibits the merge.".into()), "open"));
        assert!(gh_merge("", url, "abcdef1234").1.is_err());
    }

    /// Real answer (read-only): `HUDDLE_TEST_PR=https://github.com/o/r/pull/1 cargo test -p huddle-core -- --ignored gh_prs_real --nocapture`
    #[test]
    #[ignore]
    fn gh_prs_real() {
        println!("{:#?}", gh_prs(&env::var("PATH").unwrap(), &[env::var("HUDDLE_TEST_PR").unwrap()]));
    }

    #[test]
    fn no_gh_means_no_lookup() {
        let d = std::env::temp_dir().join(format!("huddle-nogh-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        assert_eq!(lookup(&d.to_string_lossy(), "/tmp", "13-x"), (None, None));
        assert_eq!(lookup("", "/tmp", "13-x"), (None, None));
    }

    #[test]
    fn web_terminal_clients_are_not_desk_clients() {
        let all = "9 100 /dev/pts/1 $1\tagent-huddle\n12 200 /dev/pts/9 $4\thuddle-web-1";
        assert_eq!(desk_only(all), "9 100 /dev/pts/1 $1");
        assert_eq!(current_client(&desk_only(all)), Some((100, "/dev/pts/1", "$1")));
    }

    #[test]
    fn upload_keeps_a_plain_name_inside_dir() {
        let d = std::env::temp_dir().join(format!("huddle-upload-{}", std::process::id()));
        let p = save_upload(&d, "rapport final.pdf", b"%PDF").unwrap();
        assert!(p.starts_with(&d) && p.file_name().unwrap() == "rapport final.pdf");
        assert_eq!(fs::read(&p).unwrap(), b"%PDF");
        for evil in ["../../etc/passwd", "/etc/passwd", "a\\..\\b.txt"] {
            let p = save_upload(&d, evil, b"x").unwrap();
            assert_eq!(p.parent().unwrap().parent().unwrap(), d, "{evil}");
        }
        assert!(save_upload(&d, ".bashrc", b"x").unwrap().ends_with("bashrc"));
        assert!(save_upload(&d, "..", b"x").unwrap().ends_with("file"));
        assert!(save_upload(&d, "a.txt", b"").is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn paste_saves_images_only_with_our_name() {
        let d = std::env::temp_dir().join(format!("huddle-paste-{}", std::process::id()));
        let p = save_paste(&d, b"\x89PNG", "image/png").unwrap();
        assert!(p.starts_with(&d) && p.extension().unwrap() == "png");
        assert_eq!(fs::read(&p).unwrap(), b"\x89PNG");
        assert!(save_paste(&d, b"x", "text/html").is_err());
        assert!(save_paste(&d, b"", "image/png").is_err());
        assert!(save_paste(&d, &vec![0; PASTE_MAX + 1], "image/png").is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn lookup_runs_gh_from_path_and_reaps() {
        let d = fake_gh("view", r#"case "$2" in view) case "$1" in pr) echo '{"number":5,"url":"u","title":"P","state":"OPEN"}';; *) echo '{"number":'$3',"url":"i","title":"I","state":"OPEN"}';; esac;; esac"#);
        let (i, p) = lookup(&d, "/tmp", "13-x");
        assert_eq!((i.map(|r| r.number), p.map(|r| r.number)), (Some(13), Some(5)));
    }

    #[test]
    fn reply_text_is_one_clean_line() {
        assert_eq!(clean_reply("  yes, go ahead \n").as_deref(), Ok("yes, go ahead"));
        assert_eq!(clean_reply("-rf $(x); `y`").as_deref(), Ok("-rf $(x); `y`")); // argv, so nothing to escape
        assert!(clean_reply("   ").is_err());
        assert_eq!(clean_reply("a\r\n\tb\n").as_deref(), Ok("a\n    b"));
        assert!(clean_reply("a\rb").is_err());
        assert!(clean_reply("a\x1b[Ab").is_err());
        assert!(send_text("main:0", "x").is_err());
        assert!(send_text("%", "x").is_err());
    }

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
        assert_eq!(agent_pid(5, tree, comm), Some(4));
        assert_eq!(agent_pid(5, tree, |_| None), None);
        let codex_in_claude = |p| Some(match p { 5 => "codex", 3 => "claude", _ => "sh" }.to_string());
        assert_eq!(agent_pid(5, tree, codex_in_claude), Some(5));
        assert_eq!(ancestors(1, |_| Some(1)), vec![1]); // cycle guard
    }

    #[test]
    fn client_pick() {
        let c = "500 10 /dev/pts/0 $0\n100 11 /dev/pts/1 $1\n";
        assert_eq!(pick_client(c, "$1"), Some((11, "/dev/pts/1")));
        assert_eq!(pick_client(c, "$9"), Some((10, "/dev/pts/0"))); // none on the session: most recent client
        assert_eq!(pick_client("", "$0"), None);
    }

    #[test]
    fn close_choice() {
        assert_eq!(close_how(Some(7), "1 1"), CloseHow::Pid(7));
        assert_eq!(close_how(None, "1 1"), CloseHow::Refuse);
        assert_eq!(close_how(None, "2 1"), CloseHow::KillPane);
        assert_eq!(close_how(None, "1 2"), CloseHow::KillPane);
        assert_eq!(close_how(None, ""), CloseHow::Refuse);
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
        let repo = d.join("repo").to_string_lossy().into_owned();
        assert_eq!(git_head(d.join("repo/sub").to_str().unwrap()), Some(("main".into(), None, repo.clone())));
        fs::create_dir_all(d.join("wt/sub")).unwrap();
        let gd = d.join("repo/.git/worktrees/wt");
        fs::create_dir_all(&gd).unwrap();
        fs::write(gd.join("HEAD"), "ref: refs/heads/feat\n").unwrap();
        fs::write(d.join("wt/.git"), format!("gitdir: {}\n", gd.display())).unwrap();
        assert_eq!(git_head(d.join("wt/sub").to_str().unwrap()), Some(("feat".into(), Some(d.join("wt").to_string_lossy().into_owned()), repo))); // a worktree groups with its repo
        fs::write(d.join("t"), "0123456789").unwrap();
        assert_eq!(read_tail(d.join("t").to_str().unwrap(), 4).as_deref(), Some("6789"));
        assert_eq!(read_tail(d.join("t").to_str().unwrap(), 99).as_deref(), Some("0123456789"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn spawn_wait_reports_failure_and_reaps() {
        let sh = |c: &str| vec!["sh".to_string(), "-c".into(), c.into()];
        assert_eq!(spawn_wait(&sh("exit 0"), 2000), Ok(()));
        assert_eq!(spawn_wait(&sh("echo boom >&2; exit 3"), 2000), Err("boom".into()));
        assert_eq!(spawn_wait(&sh("exit 3"), 2000).unwrap_err(), "sh failed (exit status: 3)");
        assert_eq!(spawn_wait(&sh("sleep 0.3"), 60), Ok(())); // still running: started
        assert!(spawn_wait(&["/nonexistent/x".to_string()], 60).is_err() && spawn_wait(&[], 60).is_err());
    }

    #[test]
    fn which_finds_executables() {
        assert!(which("/usr/bin:/bin", "sh").is_some());
        assert!(which("/nonexistent", "sh").is_none());
        assert!(which("", "/bin/sh").is_some() && which("/bin", "/nope/sh").is_none());
        assert!(which("/usr/bin:/bin", "/bin/sh/..").is_none());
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

    #[test]
    fn detached_program_not_installed() {
        assert!(detached("no-such-program").spawn().is_err());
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
