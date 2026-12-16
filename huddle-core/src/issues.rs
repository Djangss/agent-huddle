//! GitHub issues in and out: list them, start an agent in a worktree made for one, create one. Everything runs through `gh` and
//! `git` as argv (never a shell). Titles, bodies and authors are untrusted text: control characters are stripped on the way in.
use crate::act::{issue_from_branch, which};
use crate::git;
use serde::Serialize;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Serialize, Debug, PartialEq)]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub author: String,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Project {
    pub number: u32,
    pub owner: String,
    pub title: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Created {
    pub url: String,
    pub number: u32,
    /// Why the GitHub Project step failed; the issue itself exists.
    pub project_error: Option<String>,
    /// `owner/name`, to remember a project choice under.
    #[serde(skip)]
    pub repo: String,
}

/// Where an issue's agent works.
#[derive(Debug, PartialEq)]
pub struct Started {
    pub main: String,
    pub path: PathBuf,
    pub branch: String,
    /// This call made the worktree and branch (so a later failure may undo them).
    pub made: bool,
    /// The commit the branch was created at: it is deleted only while it is still there.
    pub sha: String,
}

/// Text from outside, one line, no control characters.
fn clean(s: &str, max: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string()
}

/// Branch for issue `n`: `<n>-<slug>`, the slug lowercase ASCII letters, digits and single dashes, at most 40 chars.
/// An empty slug gives `<n>-issue`, so `issue_from_branch` still reads the number.
pub fn branch_name(n: u32, title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.truncate(40);
    let slug = slug.trim_end_matches('-');
    format!("{n}-{}", if slug.is_empty() { "issue" } else { slug })
}

/// The reason from a failed command: first stderr lines, no control characters.
fn reason(prog: &str, err: &[u8]) -> String {
    let t = clean(&String::from_utf8_lossy(err).lines().filter(|l| !l.trim().is_empty()).take(3).collect::<Vec<_>>().join(" "), 300);
    if t.is_empty() { format!("{prog} failed") } else { t }
}

/// stdout of `c`, `input` on its stdin, killed after `secs`. Err carries the reason (stderr), never the output.
fn run(c: &mut Command, input: Option<&str>, secs: u64) -> Result<String, String> {
    let prog = c.get_program().to_string_lossy().into_owned();
    let mut ch = c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{prog}: {e}"))?;
    if let (Some(mut si), Some(t)) = (ch.stdin.take(), input) {
        let t = t.to_owned();
        std::thread::spawn(move || drop(si.write_all(t.as_bytes())));
    }
    let drain = |mut p: Box<dyn Read + Send>| std::thread::spawn(move || { let mut b = vec![]; let _ = p.read_to_end(&mut b); b });
    let (o, e) = (drain(Box::new(ch.stdout.take().ok_or("no stdout")?)), drain(Box::new(ch.stderr.take().ok_or("no stderr")?)));
    // shortcut: poll every 20 ms; these run off the event thread, once per user action.
    let mut left = secs * 50;
    let st = loop {
        if let Some(st) = ch.try_wait().map_err(|e| e.to_string())? {
            break Some(st);
        }
        if left == 0 {
            let _ = ch.kill();
            let _ = ch.wait();
            break None;
        }
        left -= 1;
        std::thread::sleep(Duration::from_millis(20));
    };
    let (out, err) = (o.join().unwrap_or_default(), e.join().unwrap_or_default());
    match st {
        None => Err(format!("{prog} took too long")),
        Some(s) if s.success() => Ok(String::from_utf8_lossy(&out).into_owned()),
        Some(_) => Err(reason(&prog, &err)),
    }
}

/// `gh` found in the `path` dirs, run in `dir`.
fn gh(path: &str, dir: &str, args: &[&str], input: Option<&str>, secs: u64) -> Result<String, String> {
    let bin = which(path, "gh").ok_or("gh is not installed (GitHub CLI)")?;
    run(Command::new(bin).args(args).current_dir(dir).env("GH_PROMPT_DISABLED", "1"), input, secs)
}

fn git_in(dir: &str, args: &[&str], secs: u64) -> Result<String, String> {
    run(&mut git::command(dir, args), None, secs)
}

/// Open issues of the repo `dir` belongs to, newest first.
pub fn list(path: &str, dir: &str) -> Result<Vec<Issue>, String> {
    let out = gh(path, dir, &["issue", "list", "--state", "open", "--limit", "200", "--json", "number,title,author"], None, 30)?;
    let v: Vec<Value> = serde_json::from_str(&out).map_err(|_| "unexpected answer from gh")?;
    Ok(v.iter().filter_map(|i| Some(Issue {
        number: u32::try_from(i["number"].as_u64()?).ok()?,
        title: clean(i["title"].as_str()?, 200),
        author: clean(i["author"]["login"].as_str().unwrap_or("ghost"), 80),
    })).collect())
}

/// The main checkout, the worktree already holding a branch of issue `n` (path, branch), and where a new one goes.
pub struct Located {
    pub main: String,
    pub existing: Option<(String, String)>,
    pub new_path: PathBuf,
}

/// A new worktree is a sibling of the main checkout named `<repo>-<number>`.
pub fn locate(dir: &str, n: u32) -> Result<Located, String> {
    let wts = git::parse_worktrees(&git_in(dir, &["worktree", "list", "--porcelain"], 10).map_err(|_| "not a git folder")?);
    let main = wts.first().ok_or("not a git folder")?.0.clone();
    let existing = wts.iter().find_map(|(p, b)| b.as_ref().filter(|b| issue_from_branch(b) == Some(n)).map(|b| (p.clone(), b.clone())));
    let p = Path::new(&main);
    let name = p.file_name().map_or("repo".into(), |n| n.to_string_lossy().into_owned());
    Ok(Located { new_path: p.with_file_name(format!("{name}-{n}")), main, existing })
}

/// Undo what `start` made, only if still untouched: no `--force` (a worktree with new files stays), and the branch goes only
/// while it is at its creation commit. Best effort.
pub fn undo(s: &Started) {
    if git_in(&s.main, &["worktree", "remove", &s.path.to_string_lossy()], 30).is_ok() {
        let _ = git_in(&s.main, &["update-ref", "-d", &format!("refs/heads/{}", s.branch), &s.sha], 10);
    }
    let _ = git_in(&s.main, &["worktree", "prune"], 10);
}

/// The branch on its own first (an error leaves everything as it was), then its worktree. A failed worktree deletes only the
/// branch this call just made.
fn make(main: &str, branch: &str, path: &Path, base: &str) -> Result<Started, String> {
    let sha = git_in(main, &["rev-parse", "--verify", &format!("{base}^{{commit}}")], 10)?.trim().to_string();
    git_in(main, &["branch", "--no-track", branch, &sha], 10)?;
    if let Err(e) = git_in(main, &["worktree", "add", &path.to_string_lossy(), branch], 60) {
        let _ = git_in(main, &["update-ref", "-d", &format!("refs/heads/{branch}"), &sha], 10);
        return Err(e);
    }
    Ok(Started { main: main.into(), path: path.into(), branch: branch.into(), made: true, sha })
}

/// One start at a time in this process: two overlapping ones (a double tap, phone and desktop) must not both pass the checks.
static START: Mutex<()> = Mutex::new(());

/// The worktree for issue `n`, made if need be. `reuse` opens an existing one; without it that is an error.
/// Fetches and branches from the remote's default branch: no checkout, stash or reset anywhere.
pub fn start(path: &str, dir: &str, n: u32, reuse: bool) -> Result<Started, String> {
    let _one = START.lock().unwrap_or_else(|e| e.into_inner());
    let loc = locate(dir, n)?;
    if let Some((p, branch)) = loc.existing {
        return if reuse { Ok(Started { main: loc.main, path: p.into(), branch, made: false, sha: String::new() }) } else { Err(format!("issue #{n} already has a worktree: {p}")) };
    }
    if loc.new_path.exists() {
        return Err(format!("{} already exists", loc.new_path.display()));
    }
    let info = gh(path, &loc.main, &["issue", "view", &n.to_string(), "--json", "title,state"], None, 30)?;
    let info: Value = serde_json::from_str(&info).map_err(|_| "unexpected answer from gh")?;
    if info["state"].as_str().is_some_and(|s| s != "OPEN") {
        return Err(format!("issue #{n} is closed"));
    }
    let branch = branch_name(n, info["title"].as_str().unwrap_or(""));
    let refs = git_in(&loc.main, &["for-each-ref", "--format=%(refname:short)", "refs/heads/"], 10)?;
    if let Some(b) = refs.lines().find(|b| issue_from_branch(b) == Some(n)) {
        return Err(format!("branch {b} already exists, without a worktree"));
    }
    git_in(&loc.main, &["fetch", "origin"], 120).map_err(|e| format!("git fetch failed: {e}"))?;
    let base = git::default_branch(&loc.main).ok_or("no default branch")?;
    make(&loc.main, &branch, &loc.new_path, &base)
}

/// `owner/name` of the repo of `dir`.
fn repo(path: &str, dir: &str) -> Result<String, String> {
    Ok(gh(path, dir, &["repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"], None, 30)?.trim().to_string())
}

/// Open GitHub Projects linked to the repo of `dir`, and `owner/name`.
pub fn projects(path: &str, dir: &str) -> Result<(String, Vec<Project>), String> {
    let nwo = repo(path, dir)?;
    let (o, n) = nwo.split_once('/').ok_or("bad repository name")?;
    let q = "query($o:String!,$n:String!){repository(owner:$o,name:$n){projectsV2(first:30){nodes{number title closed owner{... on User{login} ... on Organization{login}}}}}}";
    let out = gh(path, dir, &["api", "graphql", "-f", &format!("query={q}"), "-f", &format!("o={o}"), "-f", &format!("n={n}")], None, 30)?;
    let v: Value = serde_json::from_str(&out).map_err(|_| "unexpected answer from gh")?;
    let list = v["data"]["repository"]["projectsV2"]["nodes"].as_array().ok_or("no project list in the answer")?;
    Ok((nwo, list.iter().filter(|p| p["closed"] != true).filter_map(|p| Some(Project { number: u32::try_from(p["number"].as_u64()?).ok()?, owner: clean(p["owner"]["login"].as_str()?, 80), title: clean(p["title"].as_str()?, 120) })).collect()))
}

/// Issues being created right now: a double tap makes one.
static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Busy(String);
impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.lock().unwrap().retain(|k| *k != self.0);
    }
}

/// Create an issue with the text exactly as given (title as `--title=`, body on stdin), then add it to a linked GitHub Project:
/// `project` when given, else the only linked one. A failing project step leaves the issue and reports why.
pub fn create(path: &str, dir: &str, title: &str, body: &str, project: Option<u32>) -> Result<Created, String> {
    if title.trim().is_empty() {
        return Err("the title is empty".into());
    }
    let key = format!("{dir}\0{title}\0{body}");
    let mut busy = BUSY.lock().unwrap();
    if busy.contains(&key) {
        return Err("this issue is already being created".into());
    }
    busy.push(key.clone());
    drop(busy);
    let _guard = Busy(key);
    let out = gh(path, dir, &["issue", "create", &format!("--title={title}"), "--body-file", "-"], Some(body), 60)?;
    let url = out.lines().rev().map(str::trim).find(|l| l.starts_with("https://")).ok_or("gh did not print the issue's address")?.to_string();
    let number = url.rsplit('/').next().and_then(|n| n.parse().ok()).ok_or("gh printed an unexpected address")?;
    let (repo, project_error) = match add_to_project(path, dir, &url, project) {
        Ok(r) => (r, None),
        Err(e) => (String::new(), Some(e)),
    };
    Ok(Created { url, number, project_error, repo })
}

/// Adds the issue to the chosen project; answers `owner/name`.
fn add_to_project(path: &str, dir: &str, url: &str, project: Option<u32>) -> Result<String, String> {
    let (nwo, list) = projects(path, dir)?;
    let p = match (project, list.as_slice()) {
        (Some(n), _) => list.iter().find(|p| p.number == n).ok_or("that project is not linked to the repo")?,
        (None, []) => return Ok(nwo),
        (None, [one]) => one,
        _ => return Err("several projects are linked: pick one".into()),
    };
    gh(path, dir, &["project", "item-add", &p.number.to_string(), "--owner", &p.owner, "--url", url], None, 30)?;
    Ok(nwo)
}

/// The project remembered for `repo` in the state file (`owner/name\tnumber` lines).
pub fn remembered_project(list: &str, repo: &str) -> Option<u32> {
    list.lines().find_map(|l| l.split_once('\t').filter(|x| x.0 == repo)?.1.parse().ok())
}

/// `list` with `repo` set to project `n`.
pub fn remember_project(list: &str, repo: &str, n: u32) -> String {
    list.lines().filter(|l| l.split_once('\t').is_some_and(|x| x.0 != repo)).chain([format!("{repo}\t{n}").as_str()]).map(|l| format!("{l}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn branch_names_are_safe() {
        assert_eq!(branch_name(12, "Fix: the \"quoted\" /path; rm -rf $HOME `x`"), "12-fix-the-quoted-path-rm-rf-home-x");
        assert_eq!(branch_name(3, "  --weird--  "), "3-weird");
        assert_eq!(branch_name(4, "日本語 ../.. !!"), "4-issue");
        assert_eq!(branch_name(5, ""), "5-issue");
        let long = branch_name(6, &"word ".repeat(30));
        assert!(long.len() <= 2 + 40 && !long.ends_with('-') && !long.contains("--"), "{long}");
        assert_eq!(issue_from_branch(&branch_name(5, "")), Some(5));
        assert_eq!(issue_from_branch(&long), Some(6));
    }

    #[test]
    fn remembers_a_project_per_repo() {
        let l = remember_project(&remember_project("", "o/a", 1), "o/b", 2);
        let l = remember_project(&l, "o/a", 3);
        assert_eq!((remembered_project(&l, "o/a"), remembered_project(&l, "o/b"), remembered_project(&l, "o/c")), (Some(3), Some(2), None));
        assert_eq!(l.lines().count(), 2);
    }

    #[test]
    fn untrusted_text_is_one_clean_line() {
        assert_eq!(clean("a\u{1b}[31mred\nline\u{7}", 100), "a [31mred line");
        assert_eq!(reason("gh", b"\n\nHTTP 401\x1b[0m: bad credentials\n"), "HTTP 401 [0m: bad credentials");
        assert_eq!(reason("gh", b""), "gh failed");
    }

    /// One test at a time: a fork in another thread while a script is being written would hold it open ("Text file busy").
    static ONE: Mutex<()> = Mutex::new(());

    struct Env(PathBuf, #[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
    impl Env {
        fn new(tag: &str) -> Env {
            let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let d = std::env::temp_dir().join(format!("huddle-issues-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("bin")).unwrap();
            Env(d, guard)
        }
        fn bin(&self) -> String {
            self.0.join("bin").display().to_string()
        }
        /// A fake `gh`: logs argv (one line each call) and stdin, answers from `script`.
        fn gh(&self, script: &str) {
            let f = self.0.join("bin/gh");
            let log = self.0.join("log");
            fs::write(&f, format!("#!/bin/sh\necho \"$*\" >> {log:?}\ncase \"$1 $2\" in\n{script}\n*) echo \"unexpected: $*\" >&2; exit 2;; esac\n")).unwrap();
            fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        fn log(&self) -> String {
            fs::read_to_string(self.0.join("log")).unwrap_or_default()
        }
        fn git(&self, dir: &Path, args: &[&str]) -> String {
            let o = Command::new("git").current_dir(dir).args(args).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().unwrap();
            assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        }
        /// origin (bare) and a clone `repo` with one commit pushed, plus uncommitted work.
        fn repo(&self) -> PathBuf {
            let (o, r) = (self.0.join("origin.git"), self.0.join("repo"));
            self.git(&self.0, &["init", "-q", "--bare", "-b", "main", o.to_str().unwrap()]);
            self.git(&self.0, &["clone", "-q", o.to_str().unwrap(), r.to_str().unwrap()]);
            fs::write(r.join("a"), "1").unwrap();
            self.git(&r, &["add", "a"]);
            self.git(&r, &["commit", "-qm", "one"]);
            self.git(&r, &["push", "-q", "origin", "HEAD:main"]);
            self.git(&r, &["fetch", "-q"]);
            self.git(&r, &["remote", "set-head", "origin", "main"]);
            fs::write(r.join("a"), "dirty").unwrap();
            r
        }
    }
    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const VIEW: &str = "\"issue view\") echo '{\"title\":\"Fix \\\"x\\\"; rm -rf /\",\"state\":\"OPEN\"}';;";

    #[test]
    fn starts_in_a_sibling_worktree_and_leaves_the_main_checkout_alone() {
        let e = Env::new("start");
        e.gh(VIEW);
        let r = e.repo();
        let (head, status) = (e.git(&r, &["rev-parse", "HEAD"]), e.git(&r, &["status", "--porcelain"]));
        let s = start(&e.bin(), r.to_str().unwrap(), 7, false).unwrap();
        assert_eq!((s.path.clone(), s.branch.as_str(), s.made), (e.0.join("repo-7"), "7-fix-x-rm-rf", true));
        assert_eq!(e.git(&s.path, &["branch", "--show-current"]), "7-fix-x-rm-rf");
        assert_eq!(e.git(&s.path, &["rev-parse", "HEAD"]), head);
        assert_eq!((e.git(&r, &["rev-parse", "HEAD"]), e.git(&r, &["status", "--porcelain"]), fs::read_to_string(r.join("a")).unwrap()), (head, status, "dirty".into()));
        assert!(!Command::new("git").current_dir(&r).args(["rev-parse", "7-fix-x-rm-rf@{upstream}"]).output().unwrap().status.success(), "no upstream");
        // second time: refused, or reused on request
        assert!(start(&e.bin(), r.to_str().unwrap(), 7, false).unwrap_err().contains("already has a worktree"));
        let again = start(&e.bin(), s.path.to_str().unwrap(), 7, true).unwrap();
        assert_eq!((again.path, again.made), (s.path, false));
    }

    #[test]
    fn failures_leave_nothing_behind() {
        let e = Env::new("fail");
        e.gh(VIEW);
        let r = e.repo();
        let rs = r.to_str().unwrap();
        let before = e.git(&r, &["worktree", "list"]);
        // offline: origin unreachable
        e.git(&r, &["remote", "set-url", "origin", e.0.join("nowhere").to_str().unwrap()]);
        assert!(start(&e.bin(), rs, 8, false).unwrap_err().starts_with("git fetch failed"));
        assert!(!e.0.join("repo-8").exists() && e.git(&r, &["branch", "--list", "8-*"]).is_empty());
        // folder taken by something else: named in the error, left alone
        fs::create_dir(e.0.join("repo-9")).unwrap();
        fs::write(e.0.join("repo-9/keep"), "").unwrap();
        assert!(start(&e.bin(), rs, 9, false).unwrap_err().contains("repo-9"));
        assert!(e.0.join("repo-9/keep").exists());
        // a branch of the issue without a worktree
        e.git(&r, &["branch", "10-old"]);
        assert!(start(&e.bin(), rs, 10, false).unwrap_err().contains("10-old"));
        assert_eq!(e.git(&r, &["worktree", "list"]), before);
        // no gh
        let empty = e.0.join("none");
        fs::create_dir(&empty).unwrap();
        assert!(start(empty.to_str().unwrap(), rs, 11, false).unwrap_err().contains("gh is not installed"));
        // a closed issue
        e.gh("\"issue view\") echo '{\"title\":\"t\",\"state\":\"CLOSED\"}';;");
        assert!(start(&e.bin(), rs, 12, false).unwrap_err().contains("closed"));
    }

    #[test]
    fn undo_removes_only_what_was_made() {
        let e = Env::new("undo");
        e.gh(VIEW);
        let r = e.repo();
        let s = start(&e.bin(), r.to_str().unwrap(), 7, false).unwrap();
        undo(&s);
        assert!(!s.path.exists() && e.git(&r, &["branch", "--list", "7-*"]).is_empty());
        assert!(r.join("a").exists());
    }

    #[test]
    fn undo_keeps_a_worktree_with_new_work() {
        let e = Env::new("undo-keep");
        e.gh(VIEW);
        let r = e.repo();
        let s = start(&e.bin(), r.to_str().unwrap(), 7, false).unwrap();
        fs::write(s.path.join("new"), "work").unwrap();
        undo(&s);
        assert!(s.path.join("new").exists());
        assert_eq!(e.git(&r, &["branch", "--list", "7-*"]).lines().count(), 1);
    }

    #[test]
    fn a_branch_that_appears_first_survives() {
        let e = Env::new("branch-race");
        let r = e.repo();
        let rs = r.to_str().unwrap();
        e.git(&r, &["branch", "7-x"]);
        fs::write(r.join("b"), "2").unwrap();
        e.git(&r, &["add", "b"]);
        e.git(&r, &["commit", "-qm", "two"]);
        e.git(&r, &["branch", "-f", "7-x", "HEAD"]);
        let at = e.git(&r, &["rev-parse", "7-x"]);
        assert!(make(rs, "7-x", &e.0.join("repo-7"), "origin/main").is_err());
        assert_eq!(e.git(&r, &["rev-parse", "7-x"]), at);
        assert!(!e.0.join("repo-7").exists());
        // the worktree step failing deletes only the branch just made
        fs::create_dir(e.0.join("taken")).unwrap();
        fs::write(e.0.join("taken/f"), "").unwrap();
        assert!(make(rs, "8-y", &e.0.join("taken"), "origin/main").is_err());
        assert!(e.git(&r, &["branch", "--list", "8-y"]).is_empty() && e.0.join("taken/f").exists());
    }

    #[test]
    fn overlapping_starts_make_one_and_destroy_nothing() {
        let e = Env::new("overlap");
        e.gh(VIEW);
        let r = e.repo();
        let (b, d) = (e.bin(), r.display().to_string());
        let go = || { let (b, d) = (b.clone(), d.clone()); std::thread::spawn(move || start(&b, &d, 7, false)) };
        let (x, y) = (go(), go());
        let (x, y) = (x.join().unwrap(), y.join().unwrap());
        assert!(x.is_ok() != y.is_ok(), "one Ok, one Err: {x:?} {y:?}");
        let ok = x.or(y).unwrap();
        assert!(ok.path.join("a").exists());
        assert_eq!(e.git(&r, &["branch", "--list", "7-*"]).lines().count(), 1);
    }

    #[test]
    fn lists_issues_as_plain_text() {
        let e = Env::new("list");
        e.gh("\"issue list\") echo '[{\"number\":4,\"title\":\"a\\u001b[2Jb\",\"author\":{\"login\":\"eve\"}},{\"number\":5,\"title\":\"x\",\"author\":null}]';;");
        let l = list(&e.bin(), "/").unwrap();
        assert_eq!((l[0].title.as_str(), l[0].author.as_str(), l[1].author.as_str()), ("a [2Jb", "eve", "ghost"));
    }

    const OK: &str = "\"issue create\") cat > BODY; echo https://github.com/o/r/issues/42;;\n\"repo view\") echo o/r;;";

    fn create_env(tag: &str, projects: &str, add: &str) -> Env {
        let e = Env::new(tag);
        let ok = OK.replace("BODY", &format!("{:?}", e.0.join("body")));
        e.gh(&format!("{ok}\n\"api graphql\") echo '{projects}';;\n\"project item-add\") {add};;"));
        e
    }

    #[test]
    fn creates_with_the_text_exactly() {
        let e = create_env("create", r#"{"data":{"repository":{"projectsV2":{"nodes":[{"number":3,"title":"Board","closed":false,"owner":{"login":"o"}}]}}}}"#, "exit 0");
        let body = "line one\n  \"quoted\" $(rm -rf /) `x`\n\n-- end\n";
        let c = create(&e.bin(), "/", "-x \"t\" ; ls", body, None).unwrap();
        assert_eq!((c.url.as_str(), c.number, c.project_error), ("https://github.com/o/r/issues/42", 42, None));
        assert_eq!(fs::read_to_string(e.0.join("body")).unwrap(), body);
        let log = e.log();
        assert!(log.contains("issue create --title=-x \"t\" ; ls --body-file -"), "{log}");
        assert!(log.contains("project item-add 3 --owner o --url https://github.com/o/r/issues/42"), "{log}");
        assert!(create(&e.bin(), "/", "  ", "b", None).is_err());
    }

    #[test]
    fn project_step_failure_keeps_the_issue() {
        let e = create_env("scope", r#"{"data":{"repository":{"projectsV2":{"nodes":[{"number":3,"title":"A","closed":false,"owner":{"login":"o"}}]}}}}"#, "echo 'error: your authentication token is missing required scopes [project]' >&2; exit 1");
        let c = create(&e.bin(), "/", "t", "b", None).unwrap();
        assert_eq!(c.number, 42);
        assert!(c.project_error.unwrap().contains("missing required scopes"));
        // several linked and none picked
        drop(e);
        let e = create_env("several", r#"{"data":{"repository":{"projectsV2":{"nodes":[{"number":3,"title":"A","closed":false,"owner":{"login":"o"}},{"number":4,"title":"B","closed":false,"owner":{"login":"o"}},{"number":5,"title":"old","closed":true,"owner":{"login":"o"}}]}}}}"#, "exit 0");
        assert_eq!(projects(&e.bin(), "/").unwrap().1.len(), 2);
        assert!(create(&e.bin(), "/", "t", "b", None).unwrap().project_error.unwrap().contains("pick one"));
        assert!(create(&e.bin(), "/", "t2", "b", Some(4)).unwrap().project_error.is_none());
        assert!(e.log().contains("project item-add 4 "));
        // gh itself fails: nothing created
        e.gh("\"issue create\") echo 'network is down' >&2; exit 1;;");
        assert_eq!(create(&e.bin(), "/", "t3", "b", None).unwrap_err(), "network is down");
    }

    #[test]
    fn a_double_tap_creates_one_issue() {
        let e = create_env("double", r#"{"data":{"repository":{"projectsV2":{"nodes":[]}}}}"#, "exit 0");
        let slow = e.0.join("bin/gh");
        let s = fs::read_to_string(&slow).unwrap().replace("\ncase", "\nsleep 1\ncase");
        fs::write(&slow, s).unwrap();
        let bin = e.bin();
        let t = std::thread::spawn({ let b = bin.clone(); move || create(&b, "/", "double", "b", None) });
        std::thread::sleep(Duration::from_millis(300));
        assert!(create(&bin, "/", "double", "b", None).unwrap_err().contains("already being created"));
        assert!(t.join().unwrap().is_ok());
        assert_eq!(e.log().matches("issue create").count(), 1);
        assert!(create(&bin, "/", "double", "b", None).is_ok(), "the guard is released");
    }
}
