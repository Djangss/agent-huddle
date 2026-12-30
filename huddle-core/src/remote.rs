//! Rules for the opt-in remote server (huddled `web.rs`): config, auth, the command allowlist, the path root.
use std::{
    fs,
    io::Read,
    net::SocketAddr,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Remote {
    pub enabled: bool,
    pub bind: String,
    pub force_bind: bool,
    pub secret: String,
    /// Stored lowercase.
    pub secret_header: String,
    /// The only tree `new_session` and `complete_path` accept from the web; may start with `~`.
    pub root: Option<String>,
    pub allowed_users: Vec<String>,
    /// Stored lowercase.
    pub user_header: String,
    /// Serve a shell on the PC to the web page (`GET /api/term`). Off unless set: it is a full login.
    pub terminal: bool,
    /// A second listener for a browser on this PC: loopback only, no secret, the `Host` must be a loopback name.
    pub local_bind: Option<String>,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            enabled: false,
            bind: "127.0.0.1:7878".into(),
            force_bind: false,
            secret: String::new(),
            secret_header: "x-huddle-secret".into(),
            root: None,
            allowed_users: vec![],
            user_header: "x-auth-request-email".into(),
            terminal: false,
            local_bind: None,
        }
    }
}

pub const COMMANDS: &[&str] = &[
    "get_sessions", "get_usage", "codex_models", "get_theme", "get_recent", "demo_mode", "get_filter", "set_filter", "answer", "say", "summarize", "digest", "recent_dirs",
    "complete_path", "new_session", "close_session", "save_paste", "read_paste", "home_dir",
    // The send-to-all panel (added after the spec); same power as `say`, kept for parity.
    "say_all", "broadcast_targets", "get_instruction", "set_instruction", "set_draft",
    // The web terminal's tabs (each a tmux session); they answer an error while `terminal` is off.
    "dictation_ready", "term_enabled", "term_list", "term_close", "term_copy",
    // Web Push (#128); the subscription itself goes to POST /api/push_subscribe, which needs the Origin header.
    "push_key", "push_unsubscribe",
    // Model or effort of one session (#142): fixed names only, typed like `say`.
    "set_model",
    // Message queue, diff (under `root` only) and loose ends (#146).
    "unqueue", "changes", "loose_ends", "hide_loose",
    // Slash commands of a session (#184): names and descriptions only.
    "slash_commands",
    // CI of the agent's PR (#151): a fixed message typed like `say`, and its switch.
    "send_ci", "set_ci_auto",
    // Its review comments (#152): the ones chosen by id, quoted by the daemon.
    "send_review",
    // Merge its PR (#154), under `root` only; the daemon checks the commit and GitHub's go-ahead again.
    "merge_pr",
    // Removes merged branches and their worktrees (#155), under `root` only.
    "clean_merged",
    // The last turns of one session (#160): prompts, replies and step names, like get_sessions.
    "story",
];

/// tmux sessions behind the web terminal's tabs are named with this prefix.
pub const TERM_PREFIX: &str = "huddle-web-";

/// A tab name the web may pick: 1 to 32 of `[A-Za-z0-9_-]`, so it is safe in a tmux target.
pub fn term_name(n: &str) -> Result<String, String> {
    if (1..=32).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        Ok(format!("{TERM_PREFIX}{n}"))
    } else {
        Err("bad terminal name".into())
    }
}

pub const PASTE_MAX: usize = 10 * 1024 * 1024;

pub fn check_bind(bind: &str, force: bool) -> Result<SocketAddr, String> {
    let a: SocketAddr = bind.parse().map_err(|e| format!("remote.bind `{bind}`: {e}"))?;
    if a.ip().is_unspecified() && !force {
        return Err("remote.bind 0.0.0.0/[::] exposes huddled to every network; set force_bind = true if you mean it".into());
    }
    Ok(a)
}

/// `local_bind` takes a loopback address only: without the secret, anything else would open huddled to the network.
pub fn check_local(bind: &str) -> Result<SocketAddr, String> {
    let a: SocketAddr = bind.parse().map_err(|e| format!("remote.local_bind `{bind}`: {e}"))?;
    if !a.ip().is_loopback() {
        return Err(format!("remote.local_bind `{bind}` is not a loopback address (127.0.0.1 or [::1])"));
    }
    Ok(a)
}

/// The web view's address on this PC; None when `local_bind` is unset or refused.
pub fn local_url(bind: Option<&str>) -> Option<String> {
    // localhost, not the IP: an app installed from the browser belongs to one origin, and the docs name this one.
    check_local(bind?).ok().map(|a| format!("http://localhost:{}", a.port()))
}

/// On the local listener the `Host` must name this PC: a site whose DNS points at 127.0.0.1 (DNS rebinding) sends its own name.
pub fn local_host(host: Option<&str>) -> bool {
    let Some(h) = host else { return false };
    let name = match h.strip_prefix('[') {
        Some(v6) => v6.split_once(']').map_or("", |(a, _)| a),
        None => h.split(':').next().unwrap_or(""),
    };
    ["localhost", "127.0.0.1", "::1"].iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// `header(name)` gets a lowercase header name. An empty secret rejects everything.
pub fn authorize(r: &Remote, header: impl Fn(&str) -> Option<String>) -> bool {
    if r.secret.is_empty() || !header(&r.secret_header).is_some_and(|h| same(h.as_bytes(), r.secret.as_bytes())) {
        return false;
    }
    r.allowed_users.is_empty() || header(&r.user_header).is_some_and(|u| r.allowed_users.iter().any(|a| a.eq_ignore_ascii_case(&u)))
}

/// A browser request from another origin is refused: a sibling subdomain shares the SSO cookie, the proxy adds the secret, and a
/// `text/plain` POST or a WebSocket skips CORS preflight. No `Origin` (curl, same-origin GET) passes. `host` is the forwarded host if any.
pub fn same_origin(origin: Option<&str>, host: Option<&str>) -> bool {
    origin.is_none_or(|o| o.split_once("://").is_some_and(|(_, h)| host.is_some_and(|x| x.eq_ignore_ascii_case(h))))
}

/// Constant time for equal lengths; the length itself is not secret.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// `path` resolved (symlinks, `..`) when it lies inside `root`. A missing leaf is judged by its nearest existing ancestor.
pub fn in_root(root: Option<&str>, path: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(crate::launch::expand(root.ok_or("remote.root is not set")?)).map_err(|e| format!("remote.root: {e}"))?;
    let p = crate::launch::expand(path);
    let full = match fs::canonicalize(&p) {
        Ok(f) => f,
        Err(_) => {
            // `a/missing/../..` would pass an ancestor check while escaping: no `..` past what exists.
            let p = Path::new(&p);
            if p.components().any(|c| c == Component::ParentDir) {
                return Err("path outside remote.root".into());
            }
            let mut tail = vec![];
            let mut up = p;
            while !up.exists() {
                tail.push(up.file_name().ok_or("path outside remote.root")?);
                up = up.parent().ok_or("path outside remote.root")?;
            }
            let mut f = fs::canonicalize(up).map_err(|e| e.to_string())?;
            f.extend(tail.iter().rev());
            f
        }
    };
    if full.starts_with(&root) { Ok(full) } else { Err("path outside remote.root".into()) }
}

/// `repo` and every one of `paths` inside `root`.
pub fn all_in_root<'a>(root: Option<&str>, repo: &'a str, paths: impl IntoIterator<Item = &'a String>) -> Result<(), String> {
    std::iter::once(repo).chain(paths.into_iter().map(String::as_str)).try_for_each(|p| in_root(root, p).map(drop))
}

/// Files the web may download (`GET /api/file`). Phones are the target; a bigger file is refused.
pub const DOWNLOAD_MAX: u64 = 200 * 1024 * 1024;

/// The regular file `path` names, inside `root`, for a download. A relative path starts at `cwd`, the session's folder.
pub fn download_path(root: Option<&str>, cwd: &str, path: &str) -> Result<PathBuf, String> {
    let p = crate::launch::expand(path);
    let p = if Path::new(&p).is_absolute() { p } else { format!("{cwd}/{p}") };
    let f = in_root(root, &p)?;
    if !f.is_file() {
        return Err(format!("{path}: not a file"));
    }
    Ok(f)
}

/// 32 random bytes as 64 lowercase hex chars.
pub fn new_secret() -> std::io::Result<String> {
    let mut b = [0u8; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_refuses_unspecified() {
        assert!(check_bind("0.0.0.0:7878", false).is_err());
        assert!(check_bind("[::]:7878", false).is_err());
        assert!(check_bind("0.0.0.0:7878", true).is_ok());
        assert_eq!(check_bind("100.115.126.77:7878", false).unwrap().port(), 7878);
        assert!(check_bind("nope", false).is_err());
    }

    #[test]
    fn the_web_page_neither_switches_dictation_on_nor_opens_the_pcs_microphone() {
        assert!(!COMMANDS.iter().any(|c| (c.starts_with("dictation") && *c != "dictation_ready") || *c == "set_setting"));
    }

    #[test]
    fn local_url_needs_a_valid_bind() {
        assert_eq!(local_url(Some("127.0.0.1:7879")).as_deref(), Some("http://localhost:7879"));
        assert_eq!(local_url(Some("0.0.0.0:7879")), None);
        assert_eq!(local_url(None), None);
    }

    #[test]
    fn local_bind_loopback_only() {
        assert_eq!(check_local("127.0.0.1:7879").unwrap().port(), 7879);
        assert!(check_local("[::1]:7879").is_ok());
        assert!(check_local("0.0.0.0:7879").is_err());
        assert!(check_local("192.168.1.10:7879").is_err());
        assert!(check_local("nope").is_err());
    }

    #[test]
    fn local_host_names() {
        for h in ["localhost:7879", "LOCALHOST", "127.0.0.1:7879", "[::1]:7879"] {
            assert!(local_host(Some(h)), "{h}");
        }
        for h in ["evil.example:7879", "localhost.evil.example", "127.0.0.2:7879", "[::2]:7879", ""] {
            assert!(!local_host(Some(h)), "{h}");
        }
        assert!(!local_host(None));
    }

    #[test]
    fn empty_secret_rejects_all() {
        let r = Remote { enabled: true, ..Default::default() };
        assert!(!authorize(&r, |_| Some(String::new())));
    }

    #[test]
    fn secret_and_users() {
        let mut r = Remote { secret: "s3".into(), ..Default::default() };
        let h = |m: &'static [(&'static str, &'static str)]| move |k: &str| m.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert!(authorize(&r, h(&[("x-huddle-secret", "s3")])));
        assert!(!authorize(&r, h(&[("x-huddle-secret", "s4")])));
        assert!(!authorize(&r, h(&[])));
        r.allowed_users = vec!["me@x.io".into()];
        assert!(!authorize(&r, h(&[("x-huddle-secret", "s3")])));
        assert!(authorize(&r, h(&[("x-huddle-secret", "s3"), ("x-auth-request-email", "ME@x.io")])));
        assert!(!authorize(&r, h(&[("x-huddle-secret", "s3"), ("x-auth-request-email", "other@x.io")])));
    }

    #[test]
    fn origin_must_match_host() {
        assert!(same_origin(None, Some("huddle.example.com")));
        assert!(same_origin(Some("https://huddle.example.com"), Some("huddle.example.com")));
        assert!(same_origin(Some("http://127.0.0.1:8080"), Some("127.0.0.1:8080")));
        assert!(!same_origin(Some("https://music.example.com"), Some("huddle.example.com")));
        assert!(!same_origin(Some("null"), Some("huddle.example.com")));
        assert!(!same_origin(Some("https://huddle.example.com"), None));
    }

    #[test]
    fn root_contains() {
        let t = std::env::temp_dir().join(format!("huddle-root-{}", std::process::id()));
        std::fs::create_dir_all(t.join("root/a")).unwrap();
        std::fs::create_dir_all(t.join("out")).unwrap();
        let _ = std::os::unix::fs::symlink(t.join("out"), t.join("root/link"));
        let root = t.join("root");
        let root = root.to_str().unwrap();
        assert!(in_root(Some(root), &format!("{root}/a")).is_ok());
        assert!(in_root(Some(root), root).is_ok());
        assert!(in_root(Some(root), &format!("{root}/../out")).is_err());
        assert!(in_root(Some(root), &format!("{root}/link")).is_err());
        assert!(in_root(None, &format!("{root}/a")).is_err());
        assert!(in_root(Some(root), &format!("{root}/a/not-yet")).is_ok()); // missing leaf: its parent decides
        assert!(in_root(Some(root), &format!("{root}/nope/../../out")).is_err()); // `..` after a missing dir
        let (a, out) = (format!("{root}/a"), format!("{root}/../out"));
        assert!(all_in_root(Some(root), &a, [&a]).is_ok());
        assert!(all_in_root(Some(root), &a, [&a, &out]).is_err()); // a worktree outside
        assert!(all_in_root(Some(root), &out, [&a]).is_err());
        assert!(all_in_root(None, &a, &None).is_err());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn download_only_files_in_root() {
        let t = std::env::temp_dir().join(format!("huddle-dl-{}", std::process::id()));
        std::fs::create_dir_all(t.join("root/p/src")).unwrap();
        std::fs::write(t.join("root/p/src/a.rs"), "x").unwrap();
        std::fs::write(t.join("out.txt"), "x").unwrap();
        let root = t.join("root");
        let (root, cwd) = (root.to_str().unwrap(), format!("{}/p", root.to_str().unwrap()));
        assert!(download_path(Some(root), &cwd, "src/a.rs").unwrap().ends_with("p/src/a.rs"));
        assert!(download_path(Some(root), "/", &format!("{cwd}/src/a.rs")).is_ok());
        assert!(download_path(Some(root), &cwd, "../../out.txt").is_err());
        assert!(download_path(Some(root), &cwd, "src").is_err()); // a directory
        assert!(download_path(Some(root), &cwd, "src/missing.rs").is_err());
        assert!(download_path(None, &cwd, "src/a.rs").is_err());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn term_names_are_plain() {
        assert_eq!(term_name("t1").unwrap(), "huddle-web-t1");
        for bad in ["", "a:b", "a.b", "-t x", "a b", &"x".repeat(33)] {
            assert!(term_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn secret_is_64_hex() {
        let s = new_secret().unwrap();
        assert_eq!(s.len(), 64);
        assert!(s.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
