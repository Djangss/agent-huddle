//! Read-only git facts about a project: what a session changed, and the work left behind in it.
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// One file of a diff. `lines` is unified diff text from the first `@@` on (or git's one-line note for a binary).
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct FileDiff {
    pub path: String,
    pub add: usize,
    pub del: usize,
    pub lines: Vec<String>,
    /// The file has more lines than we send.
    pub cut: bool,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct Changes {
    /// What it is compared with ("origin/main"), or "HEAD".
    pub base: String,
    pub files: Vec<FileDiff>,
    /// More was changed than `files` shows.
    pub cut: bool,
}

/// Work nobody is looking after. `kind`: "dirty" (worktree), "local" (commits on no remote) or "nopr" (pushed, no PR).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Loose {
    pub kind: String,
    pub name: String,
    pub text: String,
    /// Worktree folder, for "dirty".
    pub path: Option<String>,
    /// Unix secs of the branch's last commit.
    pub at: Option<u64>,
}

/// What the widget shows: the loose ends not hidden, and how many are.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct LooseView {
    pub list: Vec<Loose>,
    pub hidden: usize,
}

/// A hidden loose end matches whole: a new commit or another number of files makes it a new one, shown again.
pub fn view(all: &[Loose], hidden: &[Loose]) -> LooseView {
    let list: Vec<_> = all.iter().filter(|l| !hidden.contains(l)).cloned().collect();
    LooseView { hidden: all.len() - list.len(), list }
}

const MAX_FILES: usize = 100;
const MAX_LINES: usize = 400;
const MAX_COLS: usize = 400;
const MAX_BYTES: usize = 4 << 20;
const MAX_UNTRACKED: usize = 50;

/// stdout of a command, killed after `secs`. A reader thread drains the pipe, so a big output cannot block the child.
/// `codes`: exit codes that count as success.
fn out(cmd: &mut Command, secs: u64, codes: &[i32]) -> Result<String, String> {
    use std::io::Read;
    let mut c = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut pipe = c.stdout.take().ok_or("no stdout")?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        let _ = pipe.by_ref().take(MAX_BYTES as u64).read_to_end(&mut b);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        let _ = tx.send(b);
    });
    let got = rx.recv_timeout(Duration::from_secs(secs));
    if got.is_err() {
        let _ = c.kill();
    }
    let st = c.wait().map_err(|e| e.to_string())?;
    match got {
        Err(_) => Err("git took too long".into()),
        Ok(b) if st.code().is_some_and(|n| codes.contains(&n)) => Ok(String::from_utf8_lossy(&b).into_owned()),
        Ok(_) => Err(format!("{} failed ({st})", cmd.get_program().to_string_lossy())),
    }
}

/// No optional locks: an agent may run git in the same folder right now.
pub(crate) fn command(dir: &str, args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.env("GIT_OPTIONAL_LOCKS", "0").args(["-C", dir, "-c", "core.fsmonitor=false", "-c", "core.quotePath=false"]).args(args);
    c
}

fn git(dir: &str, args: &[&str]) -> Result<String, String> {
    out(&mut command(dir, args), 10, &[0])
}

/// Root of the working tree `cwd` is in.
pub fn top(cwd: &str) -> Result<String, String> {
    git(cwd, &["rev-parse", "--show-toplevel"]).map(|t| t.trim_end().to_string()).map_err(|_| "not a git folder".into())
}

/// The remote's default branch ("origin/main"), else a local main or master.
pub(crate) fn default_branch(dir: &str) -> Option<String> {
    if let Ok(b) = git(dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        return Some(b.trim().to_string());
    }
    ["origin/main", "origin/master", "main", "master"].into_iter().find(|b| git(dir, &["rev-parse", "--verify", "--quiet", &format!("{b}^{{commit}}")]).is_ok()).map(String::from)
}

/// `git diff` output, one entry per file.
pub fn parse_diff(text: &str) -> Vec<FileDiff> {
    let mut v: Vec<FileDiff> = vec![];
    let mut body = false; // past the file header: a deleted "-- x" line must not read as "--- x"
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("diff --git ") {
            // "a/x b/x": the new name; the ---/+++ lines below correct it when a path holds " b/".
            let p = h.rsplit_once(" b/").map_or(h, |x| x.1);
            v.push(FileDiff { path: p.trim_end_matches('"').into(), add: 0, del: 0, lines: vec![], cut: false });
            body = false;
            continue;
        }
        let Some(f) = v.last_mut() else { continue };
        if !body && !l.starts_with("@@") && !l.starts_with("Binary files") {
            if let Some(p) = l.strip_prefix("+++ b/").or(l.strip_prefix("--- a/")) {
                f.path = p.trim_end_matches('\t').into();
            }
            continue;
        }
        body = true;
        match l.as_bytes().first() {
            Some(b'+') => f.add += 1,
            Some(b'-') => f.del += 1,
            _ => {}
        }
        if f.lines.len() < MAX_LINES {
            f.lines.push(if l.chars().count() > MAX_COLS { l.chars().take(MAX_COLS).chain(['…']).collect() } else { l.into() });
        } else {
            f.cut = true;
        }
    }
    v
}

/// Everything the folder's working tree holds that the default branch does not: commits, uncommitted edits and untracked files.
pub fn changes(cwd: &str) -> Result<Changes, String> {
    let dir = &top(cwd)?;
    let def = default_branch(dir);
    let fork = def.as_ref().and_then(|d| git(dir, &["merge-base", "HEAD", d]).ok()).map(|b| b.trim().to_string());
    let base = if fork.is_some() { def.unwrap_or_default() } else { "HEAD".into() };
    // no ext-diff, no textconv: a repo's own config must not run programs here
    const DIFF: [&str; 4] = ["diff", "--no-color", "--no-ext-diff", "--no-textconv"];
    let text = git(dir, &[&DIFF[..], &["--src-prefix=a/", "--dst-prefix=b/", fork.as_deref().unwrap_or("HEAD"), "--"]].concat())?;
    let mut cut = text.len() >= MAX_BYTES;
    let mut files = parse_diff(&text);
    let list = git(dir, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let new: Vec<&str> = list.split('\0').filter(|f| !f.is_empty() && !f.ends_with('/')).collect(); // "x/" is a nested repo
    cut |= new.len() > MAX_UNTRACKED;
    for f in new.into_iter().take(MAX_UNTRACKED) {
        let note = |t: &str| FileDiff { path: f.into(), add: 0, del: 0, lines: vec![t.into()], cut: false };
        if Path::new(dir).join(f).symlink_metadata().is_ok_and(|m| m.len() > 1 << 20) {
            files.push(note("New file, over 1 MB"));
            continue;
        }
        // exit code 1 means "they differ"
        let t = out(&mut command(dir, &[&DIFF[..], &["--src-prefix=a/", "--dst-prefix=b/", "--no-index", "--", "/dev/null", f]].concat()), 10, &[0, 1])?;
        files.push(parse_diff(&t).into_iter().next().map_or_else(|| note("New empty file"), |d| FileDiff { path: f.into(), ..d }));
    }
    cut |= files.len() > MAX_FILES;
    files.truncate(MAX_FILES);
    Ok(Changes { base, files, cut })
}

/// `git worktree list --porcelain`: (folder, branch) of each usable worktree.
pub fn parse_worktrees(text: &str) -> Vec<(String, Option<String>)> {
    text.split("\n\n").filter(|b| !b.lines().any(|l| l == "bare" || l.starts_with("prunable"))).filter_map(|b| {
        let f = |k: &str| b.lines().find_map(|l| l.strip_prefix(k)).map(str::to_string);
        Some((f("worktree ")?, f("branch refs/heads/")))
    }).collect()
}

/// "3 uncommitted", "1 new file" or both, from `git status --porcelain`. None when clean.
pub fn dirt(status: &str) -> Option<String> {
    let new = status.lines().filter(|l| l.starts_with("??")).count();
    let old = status.lines().count() - new;
    let s = [(old, "uncommitted".to_string()), (new, format!("new file{}", if new == 1 { "" } else { "s" }))];
    let s: Vec<_> = s.into_iter().filter(|x| x.0 > 0).map(|(n, t)| format!("{n} {t}")).collect();
    (!s.is_empty()).then(|| s.join(", "))
}

pub const REFS: &str = "--format=%(refname:short)%09%(upstream:short)%09%(upstream:track,nobracket)%09%(committerdate:unix)";

/// Branches with work left behind. `refs`: for-each-ref in the `REFS` format. `prs`: head branches that have a PR in any
/// state, None when GitHub could not be asked. `ahead`: commits of a branch that the default branch lacks, `lone`: that no remote has.
pub fn loose_branches(refs: &str, default: &str, prs: Option<&[String]>, ahead: impl Fn(&str) -> usize, lone: impl Fn(&str) -> usize) -> Vec<Loose> {
    let main = default.strip_prefix("origin/").unwrap_or(default);
    let commits = |n: usize| format!("{n} commit{}", if n == 1 { "" } else { "s" });
    refs.lines().filter_map(|l| {
        let mut c = l.split('\t');
        let (name, up, track, at) = (c.next()?, c.next()?, c.next()?, c.next()?.parse().ok());
        // Upstream gone: merged and deleted on the remote. test-* and worktree-agent-* are throwaway local merges.
        if name == main || track == "gone" || name.starts_with("test-") || name.starts_with("worktree-agent-") {
            return None;
        }
        let loose = |kind: &str, text| Some(Loose { kind: kind.into(), name: name.into(), text, path: None, at });
        let n = lone(name);
        if n > 0 {
            return if ahead(name) > 0 { loose("local", format!("{} not pushed", commits(n))) } else { None };
        }
        (!up.is_empty() && !prs?.iter().any(|p| p == name) && ahead(name) > 0).then(|| loose("nopr", "pushed, no PR".into()))?
    }).collect()
}

/// Every loose end of the repo at `root`. Blocking: git per worktree and branch, and one `gh` call.
pub fn loose_ends(root: &str) -> Result<Vec<Loose>, String> {
    let mut v: Vec<Loose> = parse_worktrees(&git(root, &["worktree", "list", "--porcelain"])?).into_iter().filter_map(|(path, branch)| {
        let text = dirt(&git(&path, &["status", "--porcelain"]).ok()?)?;
        let name = branch.unwrap_or_else(|| Path::new(&path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned()));
        Some(Loose { kind: "dirty".into(), name, text, path: Some(path), at: None })
    }).collect();
    let Some(def) = default_branch(root) else { return Ok(v) };
    let count = |args: &[&str]| git(root, &[&["rev-list", "--count"], args].concat()).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let has_remote = git(root, &["remote"]).is_ok_and(|r| !r.trim().is_empty());
    // shortcut: the newest 1000 PRs; an older one's branch would show as "no PR", page through them if a repo gets there.
    let prs = crate::act::which(&std::env::var("PATH").unwrap_or_default(), "gh")
        .and_then(|gh| out(Command::new(gh).args(["pr", "list", "--state", "all", "--limit", "1000", "--json", "headRefName"]).current_dir(root), 15, &[0]).ok())
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .map(|l| l.iter().filter_map(|p| p["headRefName"].as_str().map(String::from)).collect::<Vec<_>>());
    if has_remote {
        let refs = git(root, &["for-each-ref", "--sort=-committerdate", "refs/heads", REFS])?;
        let b = |n: &str| format!("refs/heads/{n}");
        v.extend(loose_branches(&refs, &def, prs.as_deref(), |n| count(&[&b(n), "--not", &def]), |n| count(&[&b(n), "--not", "--remotes"])));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_per_file() {
        let d = "diff --git a/x.rs b/x.rs\nindex 1..2 100644\n--- a/x.rs\n+++ b/x.rs\n@@ -1,2 +1,2 @@\n keep\n--- old\n+++ new\ndiff --git a/i.png b/i.png\nindex 1..2\nBinary files a/i.png and b/i.png differ\n";
        let f = parse_diff(d);
        assert_eq!((f[0].path.as_str(), f[0].add, f[0].del, f[0].lines.len()), ("x.rs", 1, 1, 4)); // "--- old" is a deleted "-- old"
        assert_eq!((f[1].path.as_str(), f[1].lines.len()), ("i.png", 1));
        let long = format!("diff --git a/l b/l\n--- a/l\n+++ b/l\n@@ -0,0 +1,900 @@\n{}", "+x\n".repeat(900));
        let f = &parse_diff(&long)[0];
        assert!(f.cut && f.add == 900 && f.lines.len() == MAX_LINES);
    }

    #[test]
    fn worktrees_and_dirt() {
        let t = "worktree /r\nHEAD 1\nbranch refs/heads/main\n\nworktree /tmp/wt\nHEAD 2\ndetached\nprunable gitdir file points to non-existent location\n\nworktree /r-2\nHEAD 3\ndetached\n";
        assert_eq!(parse_worktrees(t), vec![("/r".into(), Some("main".into())), ("/r-2".into(), None)]);
        assert_eq!(dirt(""), None);
        assert_eq!(dirt(" M a\nD  b\n?? c\n").as_deref(), Some("2 uncommitted, 1 new file"));
    }

    /// The branches of this repo on 2026-12-15, one of each kind.
    #[test]
    fn branches_left_behind() {
        let refs = "142-model-effort-sheet\torigin/142-model-effort-sheet\t\t9\ntest-142-143\t\t\t9\nchecked-2.1.346\torigin/checked-2.1.346\t\t8\nmain\torigin/main\tbehind 3\t7\n120-pwa-files\torigin/120-pwa-files\tgone\t6\n104-film-remotion\t\t\t5\n24-voice-controls\t\t\t4\n";
        let prs = ["142-model-effort-sheet".to_string()];
        let ahead = |n: &str| usize::from(n != "104-film-remotion");
        let lone = |n: &str| usize::from(matches!(n, "24-voice-controls" | "test-142-143"));
        let got = |prs| loose_branches(refs, "origin/main", prs, ahead, lone).into_iter().map(|l| (l.name, l.kind)).collect::<Vec<_>>();
        let voice = ("24-voice-controls".to_string(), "local".to_string());
        assert_eq!(got(Some(&prs[..])), vec![("checked-2.1.346".into(), "nopr".into()), voice.clone()]);
        assert_eq!(got(None), vec![voice]); // no gh: never claim that a PR is missing
    }

    #[test]
    fn hidden_until_it_changes() {
        let l = |text: &str| Loose { kind: "dirty".into(), name: "film".into(), text: text.into(), path: None, at: None };
        assert_eq!(view(&[l("1 new file"), l("x")], &[l("1 new file")]), LooseView { list: vec![l("x")], hidden: 1 });
        assert_eq!(view(&[l("2 new files")], &[l("1 new file")]).list.len(), 1);
    }

    /// Real git in a throwaway repo: a commit, an edit and a new file all show, and the index is left alone.
    #[test]
    fn changes_in_a_repo() {
        let d = std::env::temp_dir().join(format!("huddle-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let p = d.to_str().unwrap();
        let g = |a: &[&str]| git(p, &[&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"], a].concat()).unwrap();
        g(&["init", "-q", "-b", "main"]);
        std::fs::write(d.join("a"), "1\n").unwrap();
        g(&["add", "a"]);
        g(&["commit", "-q", "-m", "a"]);
        g(&["checkout", "-q", "-b", "f"]);
        std::fs::write(d.join("b"), "1\n").unwrap();
        g(&["add", "b"]);
        g(&["commit", "-q", "-m", "b"]);
        std::fs::write(d.join("a"), "2\n").unwrap();
        std::fs::write(d.join("sub/new file"), "<img>\n").unwrap();
        let c = changes(d.join("sub").to_str().unwrap()).unwrap();
        assert_eq!(c.base, "main");
        assert_eq!(c.files.iter().map(|f| (f.path.as_str(), f.add, f.del)).collect::<Vec<_>>(), vec![("a", 1, 1), ("b", 1, 0), ("sub/new file", 1, 0)]);
        assert_eq!(g(&["status", "--porcelain"]), " M a\n?? sub/\n");
        std::fs::remove_dir_all(&d).unwrap();
        assert!(changes("/").is_err());
    }

    /// Read-only, on a real repo: `HUDDLE_TEST_REPO=/path cargo test -p huddle-core -- --ignored loose_real --nocapture`
    #[test]
    #[ignore]
    fn loose_real() {
        for l in loose_ends(&std::env::var("HUDDLE_TEST_REPO").unwrap()).unwrap() {
            println!("{:6} {:32} {}", l.kind, l.name, l.text);
        }
    }
}
