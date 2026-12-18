//! Git facts about a project: what a session changed, and the work left behind in it. Read-only, except `clean`.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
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

/// A local branch whose PR is merged, with its worktree if it has one. The widget sends it back whole to `clean`, which
/// removes it only when a fresh check gives the same: what the user confirmed is what goes.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Merged {
    pub name: String,
    /// Worktree folder.
    pub path: Option<String>,
    pub sha: String,
    /// Ignored files that go with the folder; build output is left out.
    pub files: Vec<String>,
    /// Why it stays. None: safe to remove.
    pub kept: Option<String>,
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
pub(crate) fn out(cmd: &mut Command, secs: u64, codes: &[i32]) -> Result<String, String> {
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
        Err(_) => Err(format!("{} took too long", cmd.get_program().to_string_lossy())),
        Ok(b) if st.code().is_some_and(|n| codes.contains(&n)) => Ok(String::from_utf8_lossy(&b).into_owned()),
        Ok(_) => Err(format!("{} failed ({st})", cmd.get_program().to_string_lossy())),
    }
}

/// No optional locks: an agent may run git in the same folder right now.
fn command(dir: &str, args: &[&str]) -> Command {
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
fn default_branch(dir: &str) -> Option<String> {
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pr {
    head_ref_name: String,
    head_ref_oid: String,
    state: String,
    /// From a fork: the same branch name there is another branch.
    is_cross_repository: bool,
}

/// `gh` found in the `path` dirs, run in `root`.
fn gh(path: &str, root: &str, args: &[&str]) -> Option<String> {
    out(Command::new(crate::act::which(path, "gh")?).args(args).current_dir(root), 15, &[0]).ok()
}

// shortcut: the newest 1000 PRs; an older one's branch would show as "no PR", page through them if a repo gets there.
fn prs(path: &str, root: &str) -> Option<Vec<Pr>> {
    serde_json::from_str(&gh(path, root, &["pr", "list", "--state", "all", "--limit", "1000", "--json", "headRefName,headRefOid,state,isCrossRepository"])?).ok()
}

struct Worktree {
    path: String,
    branch: Option<String>,
    locked: bool,
    /// Its folder is missing (an unmounted disk, or deleted by hand).
    gone: bool,
}

/// Every worktree, the main one first.
fn worktrees(root: &str) -> Result<Vec<Worktree>, String> {
    let t = git(root, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(t.split("\0\0").filter_map(|b| {
        let f = |k: &str| b.split('\0').find_map(|l| l.strip_prefix(k));
        Some(Worktree { path: f("worktree ")?.into(), branch: f("branch refs/heads/").map(Into::into), locked: f("locked").is_some(), gone: f("prunable").is_some() })
    }).collect())
}

/// `git`, for an answer that must be complete: `out` cuts at MAX_BYTES.
fn git_all(dir: &str, args: &[&str]) -> Result<String, String> {
    git(dir, args).and_then(|t| if t.len() < MAX_BYTES { Ok(t) } else { Err("too many files to check".into()) })
}

const BUILD: [&str; 3] = ["target", "node_modules", "dist"];
const MAX_IGNORED: usize = 100;

fn holds_repo(dir: &Path) -> bool {
    dir.join(".git").exists() || std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.file_type().is_ok_and(|t| t.is_dir()) && holds_repo(&e.path())))
}

/// A process whose current folder is `dir` or below. One of another user cannot be read, and is not seen.
fn process_in(dir: &Path) -> Result<Option<String>, String> {
    if cfg!(target_os = "macos") {
        return crate::macos::process_in(dir);
    }
    Ok(std::fs::read_dir("/proc").map_err(|e| format!("/proc: {e}"))?.flatten().find_map(|e| {
        std::fs::read_link(e.path().join("cwd")).ok().filter(|c| c.starts_with(dir))?;
        Some(std::fs::read_to_string(e.path().join("comm")).unwrap_or_default().trim().to_string())
    }))
}

/// The ignored files that would go with the worktree at `path`, or why it must stay. `live`: folders and files agents work on.
fn check_folder(path: &str, all: &[Worktree], live: &[String]) -> Result<Vec<String>, String> {
    let dir = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    if live.iter().map(|l| std::fs::canonicalize(l).unwrap_or_else(|_| PathBuf::from(l))).any(|l| l.starts_with(&dir) || dir.starts_with(&l)) {
        return Err("an agent works in it".into());
    }
    if let Some(p) = process_in(&dir)? {
        return Err(format!("{p} is running in it"));
    }
    if all.iter().any(|w| w.path != path && Path::new(&w.path).starts_with(path)) {
        return Err("another worktree is inside it".into());
    }
    let gitdir = PathBuf::from(git(path, &["rev-parse", "--absolute-git-dir"])?.trim_end_matches('\n'));
    if ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG", "rebase-merge", "rebase-apply", "sequencer", "index.lock"].iter().any(|f| gitdir.join(f).exists()) {
        return Err("a git operation is in progress".into());
    }
    // "H 100644 <oid> 0\t<path>"; a lowercase tag (assume-unchanged) or S (skip-worktree) hides edits from `git status`
    for l in git_all(path, &["ls-files", "-s", "-v", "-z"])?.split_terminator('\0') {
        let (meta, file) = l.split_once('\t').ok_or("unexpected git output")?;
        if meta.contains(" 160000 ") {
            return Err("it has a submodule".into());
        }
        if meta.starts_with(|c: char| c.is_ascii_lowercase()) || meta.starts_with('S') && dir.join(file).symlink_metadata().is_ok() {
            return Err(format!("git is told not to look at {file}"));
        }
    }
    if dir.join(".gitmodules").exists() || gitdir.join("modules").exists() {
        return Err("it has a submodule".into());
    }
    // Every option is spelled out: the user's config can hide untracked files.
    let status = git_all(path, &["status", "--porcelain", "-z", "--untracked-files=all", "--ignored=matching", "--ignore-submodules=none"])?;
    let (ignored, changed): (Vec<&str>, Vec<&str>) = status.split_terminator('\0').partition(|l| l.starts_with("!! "));
    if let Some(d) = dirt(&changed.join("\n")) {
        return Err(d);
    }
    let mut files = vec![];
    for f in ignored.iter().map(|l| &l[3..]) {
        let build = f.strip_suffix('/').is_some_and(|d| BUILD.contains(&d.rsplit('/').next().unwrap_or(d)));
        if if build { dir.join(f).join(".git").exists() } else { f.ends_with('/') && holds_repo(&dir.join(f)) } {
            return Err(format!("another git repo is inside it: {f}"));
        }
        if !build {
            files.push(f.to_string());
        }
    }
    if files.len() > MAX_IGNORED {
        return Err(format!("{} ignored files, too many to list", files.len()));
    }
    Ok(files)
}

/// Local branches with a merged PR, all or `only` one, each checked now. `live` is asked after the slow `gh` calls.
fn merged(root: &str, path: &str, prs: &[Pr], only: Option<&str>, live: &dyn Fn() -> Vec<String>) -> Result<Vec<Merged>, String> {
    let of = |name: &str, state: &str| prs.iter().filter(|p| !p.is_cross_repository && p.state == state && p.head_ref_name == name).map(|p| p.head_ref_oid.as_str()).collect::<Vec<_>>();
    let refs = git_all(root, &["for-each-ref", "--sort=-committerdate", "refs/heads", "--format=%(refname:lstrip=2)%09%(objectname)%09%(symref)"])?;
    let found: Vec<Vec<&str>> = refs.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|c| c.len() == 3 && only.is_none_or(|o| o == c[0]) && !of(c[0], "MERGED").is_empty()).collect();
    if found.is_empty() {
        return Ok(vec![]);
    }
    // origin/HEAD can be missing or old: GitHub's answer counts too, and without it nothing is safe.
    let github = gh(path, root, &["repo", "view", "--json", "defaultBranchRef"]).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["defaultBranchRef"]["name"].as_str().map(String::from)).ok_or("GitHub did not name the default branch")?;
    let local = default_branch(root).unwrap_or_default();
    let default = [github.as_str(), local.strip_prefix("origin/").unwrap_or(&local), "main", "master"];
    let all = worktrees(root)?;
    let stashes = git(root, &["stash", "list", "--format=%gs"])?;
    let common = PathBuf::from(git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?.trim_end_matches('\n'));
    let mut gitdirs: Vec<PathBuf> = std::fs::read_dir(common.join("worktrees")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    gitdirs.push(common);
    let live = live();
    let check = |name: &str, sha: &str, symref: &str, at: &[&Worktree]| -> Result<Vec<String>, String> {
        if default.contains(&name) {
            return Err("default branch".into());
        }
        if !symref.is_empty() {
            return Err("only another name for a branch".into());
        }
        if at.iter().any(|w| w.path == all[0].path) {
            return Err("main checkout".into());
        }
        if at.len() > 1 {
            return Err("checked out in two worktrees".into());
        }
        if at.iter().any(|w| w.locked) {
            return Err("locked worktree".into());
        }
        if at.iter().any(|w| w.gone) {
            return Err("its folder is missing".into());
        }
        if !of(name, "OPEN").is_empty() {
            return Err("it has an open PR".into());
        }
        // An error (the PR's commit is not in this clone) keeps it too.
        if !of(name, "MERGED").iter().any(|oid| *oid == sha || git(root, &["merge-base", "--is-ancestor", sha, oid]).is_ok()) {
            return Err("it has commits that are not in the merged PR".into());
        }
        // "WIP on <branch>: …" or "On <branch>: …"; a branch name holds no ':'
        if stashes.lines().any(|l| l.strip_prefix("WIP on ").or(l.strip_prefix("On ")).and_then(|l| l.split_once(':')).is_some_and(|(b, _)| b == name)) {
            return Err("it has a stash".into());
        }
        // HEAD is detached meanwhile, so `worktree list` does not show the branch.
        let held = |f: PathBuf| std::fs::read_to_string(f).is_ok_and(|t| t.lines().any(|l| l.strip_prefix("refs/heads/").unwrap_or(l) == name));
        if gitdirs.iter().any(|d| ["rebase-merge/head-name", "rebase-merge/update-refs", "rebase-apply/head-name", "BISECT_START"].iter().any(|f| held(d.join(f)))) {
            return Err("a rebase or bisect of it is in progress".into());
        }
        at.first().map_or(Ok(vec![]), |w| check_folder(&w.path, &all, &live))
    };
    Ok(found.into_iter().map(|c| {
        let at: Vec<&Worktree> = all.iter().filter(|w| w.branch.as_deref() == Some(c[0])).collect();
        let (files, kept) = match check(c[0], c[1], c[2], &at) {
            Ok(f) => (f, None),
            Err(e) => (vec![], Some(e)),
        };
        Merged { name: c[0].into(), path: at.first().map(|w| w.path.clone()), sha: c[1].into(), files, kept }
    }).collect())
}

/// Remove one merged branch and its worktree, after checking everything again: only what `item` says, and only when it is
/// still safe. `path`: dirs to find `gh` in. There is no force.
pub fn clean(root: &str, path: &str, item: &Merged, live: &dyn Fn() -> Vec<String>) -> Result<(), String> {
    let prs = prs(path, root).ok_or("GitHub could not be asked")?;
    let now = merged(root, path, &prs, Some(&item.name), live)?.pop().ok_or("no merged PR")?;
    if let Some(k) = now.kept {
        return Err(format!("kept, {k}"));
    }
    if now != *item {
        return Err("kept, it changed since you confirmed".into());
    }
    if let Some(p) = &now.path {
        // git checks for changes once more itself. A long limit: killed halfway, it would leave half a folder.
        out(&mut command(root, &["-c", "status.showUntrackedFiles=all", "worktree", "remove", "--", p]), 900, &[0]).map_err(|e| format!("folder not removed, branch kept: {e}"))?;
    }
    if worktrees(root)?.iter().any(|w| w.branch.as_ref() == Some(&now.name)) {
        return Err("branch kept, it is checked out".into());
    }
    // Deletes only while the branch is still at the checked commit.
    git(root, &["update-ref", "--no-deref", "-d", &format!("refs/heads/{}", now.name), &now.sha]).map_err(|e| format!("branch kept: {e}"))?;
    // As `git branch -d` does: an old upstream would make new work under this name look merged. Fails when there is none.
    let _ = git(root, &["config", "--local", "--remove-section", &format!("branch.{}", now.name)]);
    Ok(())
}

/// Every loose end of the repo at `root`, and its merged branches (those are not in the first list).
/// Blocking: git per worktree and branch, and two `gh` calls. `live`: see `check_folder`.
pub fn loose_ends(root: &str, path: &str, live: &dyn Fn() -> Vec<String>) -> Result<(Vec<Loose>, Vec<Merged>), String> {
    let mut v: Vec<Loose> = parse_worktrees(&git(root, &["worktree", "list", "--porcelain"])?).into_iter().filter_map(|(path, branch)| {
        let text = dirt(&git(&path, &["status", "--porcelain"]).ok()?)?;
        let name = branch.unwrap_or_else(|| Path::new(&path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned()));
        Some(Loose { kind: "dirty".into(), name, text, path: Some(path), at: None })
    }).collect();
    let Some(def) = default_branch(root) else { return Ok((v, vec![])) };
    let count = |args: &[&str]| git(root, &[&["rev-list", "--count"], args].concat()).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let has_remote = git(root, &["remote"]).is_ok_and(|r| !r.trim().is_empty());
    let prs = prs(path, root);
    let names = prs.as_ref().map(|l| l.iter().map(|p| p.head_ref_name.clone()).collect::<Vec<_>>());
    if has_remote {
        let refs = git(root, &["for-each-ref", "--sort=-committerdate", "refs/heads", REFS])?;
        let b = |n: &str| format!("refs/heads/{n}");
        v.extend(loose_branches(&refs, &def, names.as_deref(), |n| count(&[&b(n), "--not", &def]), |n| count(&[&b(n), "--not", "--remotes"])));
    }
    let merged = prs.and_then(|p| merged(root, path, &p, None, live).ok()).unwrap_or_default();
    v.retain(|l| !merged.iter().any(|m| m.name == l.name));
    Ok((v, merged))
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

    /// A throwaway clone with `main`, a merged branch `feat` in the worktree `wt`, and a `gh` that answers from files.
    struct Lab(PathBuf);
    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Lab {
        fn new(name: &str) -> Lab {
            let d = std::env::temp_dir().join(format!("huddle-clean-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("repo")).unwrap();
            std::fs::create_dir_all(d.join("bin")).unwrap();
            let l = Lab(std::fs::canonicalize(d).unwrap());
            // Written by a child: a script this process had open for writing can fail to start while other tests fork.
            let make = r#"printf '#!/bin/sh\ncat "$(dirname "$0")/$1.json"\n' > "$0" && chmod +x "$0""#;
            assert!(Command::new("sh").args(["-c", make, &l.p("bin/gh")]).status().unwrap().success());
            l.write("bin/repo.json", r#"{"defaultBranchRef":{"name":"main"}}"#);
            l.g("repo", &["init", "-q", "-b", "main"]);
            l.write("repo/.gitignore", ".env\n/target\nclone\n");
            l.commit("repo", "a");
            l.g("repo", &["worktree", "add", "-q", "-b", "feat", &l.p("wt")]);
            l.commit("wt", "b");
            l.pr("MERGED", &l.tip("feat"), false);
            l
        }
        fn p(&self, f: &str) -> String {
            self.0.join(f).to_str().unwrap().into()
        }
        fn write(&self, f: &str, text: &str) {
            std::fs::create_dir_all(self.0.join(f).parent().unwrap()).unwrap();
            std::fs::write(self.0.join(f), text).unwrap();
        }
        fn try_g(&self, dir: &str, a: &[&str]) -> Result<String, String> {
            git(&self.p(dir), &[&["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "protocol.file.allow=always"], a].concat())
        }
        fn g(&self, dir: &str, a: &[&str]) -> String {
            self.try_g(dir, a).unwrap_or_else(|e| panic!("{a:?}: {e}"))
        }
        fn commit(&self, dir: &str, file: &str) {
            self.write(&format!("{dir}/{file}"), file);
            self.g(dir, &["add", "-A"]);
            self.g(dir, &["commit", "-q", "-m", file]);
        }
        fn tip(&self, b: &str) -> String {
            self.g("repo", &["rev-parse", b]).trim().into()
        }
        fn pr(&self, state: &str, oid: &str, fork: bool) {
            self.write("bin/pr.json", &format!(r#"[{{"headRefName":"feat","headRefOid":"{oid}","state":"{state}","isCrossRepository":{fork}}}]"#));
        }
        fn list(&self, live: &[String]) -> Vec<Merged> {
            loose_ends(&self.p("repo"), &self.p("bin"), &|| live.to_vec()).unwrap().1
        }
        fn clean(&self, m: &Merged, live: &[String]) -> Result<(), String> {
            clean(&self.p("repo"), &self.p("bin"), m, &|| live.to_vec())
        }
        fn there(&self) -> (bool, bool) {
            (self.0.join("wt/b").exists(), self.try_g("repo", &["rev-parse", "--verify", "--quiet", "refs/heads/feat"]).is_ok())
        }
        /// `feat` is listed with a reason holding `why`, and neither that item nor one the widget showed as safe before can go.
        fn keeps(&self, safe: &Merged, live: &[String], why: &str) {
            let before = self.there();
            let now = self.list(live).into_iter().find(|m| m.name == safe.name).unwrap_or_else(|| panic!("{why}: not listed"));
            assert!(now.kept.as_ref().is_some_and(|k| k.contains(why)), "{why}: {:?}", now.kept);
            for m in [safe, &now, &Merged { kept: None, ..now.clone() }] {
                assert!(self.clean(m, live).unwrap_err().contains(why), "{why}");
            }
            assert_eq!(self.there(), before, "{why}");
        }
    }

    /// A lab, and its item as first shown: safe.
    fn lab(name: &str) -> (Lab, Merged) {
        let l = Lab::new(name);
        let m = l.list(&[]).pop().unwrap();
        assert_eq!((m.name.as_str(), m.path.clone(), m.kept.clone()), ("feat", Some(l.p("wt")), None));
        (l, m)
    }

    #[test]
    fn clean_removes_a_squash_merge() {
        let (l, _) = lab("squash");
        l.g("repo", &["merge", "-q", "--squash", "feat"]);
        l.g("repo", &["commit", "-q", "-m", "squashed"]);
        assert!(l.try_g("repo", &["merge-base", "--is-ancestor", "feat", "main"]).is_err());
        l.g("repo", &["config", "branch.feat.remote", "origin"]);
        l.write("wt/target/out", "");
        l.write("wt/.env", "");
        let m = l.list(&[]).pop().unwrap();
        assert_eq!((m.files.clone(), m.kept.clone()), (vec![".env".to_string()], None)); // build output is not named
        l.clean(&m, &[]).unwrap();
        assert_eq!((l.there(), l.0.join("wt").exists(), l.0.join("repo/a").exists()), ((false, false), false, true));
        assert!(l.try_g("repo", &["config", "branch.feat.remote"]).is_err());
        assert!(l.list(&[]).is_empty() && l.clean(&m, &[]).is_err());
    }

    #[test]
    fn clean_removes_a_branch_without_worktree() {
        let (l, _) = lab("branch");
        l.g("repo", &["worktree", "remove", &l.p("wt")]);
        // Behind the PR's last commit: nothing in it is missing from the PR.
        l.g("repo", &["update-ref", "refs/heads/feat", &l.tip("main")]);
        let m = l.list(&[]).pop().unwrap();
        assert_eq!((m.path.clone(), m.kept.clone()), (None, None));
        l.clean(&m, &[]).unwrap();
        assert!(!l.there().1);
    }

    #[test]
    fn clean_keeps_uncommitted_and_untracked() {
        let (l, m) = lab("dirty");
        l.write("wt/new/file", "x");
        l.keeps(&m, &[], "1 new file");
        l.g("repo", &["config", "status.showUntrackedFiles", "no"]);
        l.keeps(&m, &[], "1 new file");
        std::fs::remove_dir_all(l.0.join("wt/new")).unwrap();
        l.write("wt/b", "edited");
        l.keeps(&m, &[], "1 uncommitted");
        l.g("wt", &["add", "b"]);
        l.keeps(&m, &[], "1 uncommitted");
        l.g("wt", &["reset", "-q", "--hard"]);
        for flag in ["--assume-unchanged", "--skip-worktree"] {
            l.g("wt", &["update-index", flag, "b"]);
            l.write("wt/b", "hidden edit");
            l.keeps(&m, &[], "not to look at b");
            l.g("wt", &["update-index", &flag.replace("--", "--no-"), "b"]);
        }
    }

    /// What git itself would still refuse if a file came after our checks, also with untracked files hidden by config.
    #[test]
    fn git_remove_refuses_untracked() {
        let (l, _) = lab("late");
        l.g("repo", &["config", "status.showUntrackedFiles", "no"]);
        l.write("wt/late", "x");
        assert!(l.try_g("repo", &["-c", "status.showUntrackedFiles=all", "worktree", "remove", "--", &l.p("wt")]).is_err());
        assert!(l.0.join("wt/late").exists());
    }

    #[test]
    fn clean_keeps_what_was_not_confirmed() {
        let (l, m) = lab("confirm");
        l.write("wt/.env", "KEY=1"); // ignored, and not in the list the user saw
        assert!(l.clean(&m, &[]).unwrap_err().contains("changed since"));
        assert_eq!(l.there(), (true, true));
        for i in 0..=MAX_IGNORED {
            l.write(&format!("wt/d{i}/.env"), "");
        }
        l.keeps(&m, &[], "too many to list");
    }

    #[test]
    fn clean_keeps_commits_after_the_merge() {
        let (l, m) = lab("later");
        l.commit("wt", "c");
        l.keeps(&m, &[], "not in the merged PR");
        // The name used again for other work, and a PR commit that this clone does not have.
        l.g("wt", &["reset", "-q", "--hard", "main"]);
        l.commit("wt", "b");
        l.g("wt", &["commit", "-q", "--amend", "-m", "other"]);
        l.keeps(&m, &[], "not in the merged PR");
        l.pr("MERGED", &"1".repeat(40), false);
        l.keeps(&m, &[], "not in the merged PR");
    }

    #[test]
    fn clean_needs_a_merged_pr() {
        let (l, m) = lab("pr");
        let tip = l.tip("feat");
        for (state, fork) in [("CLOSED", false), ("OPEN", false), ("MERGED", true)] {
            l.pr(state, &tip, fork);
            assert!(l.list(&[]).is_empty(), "{state}");
            assert!(l.clean(&m, &[]).is_err(), "{state}");
        }
        l.write("bin/pr.json", &format!(r#"[{0}"MERGED"}},{0}"OPEN"}}]"#, format!(r#"{{"headRefName":"feat","headRefOid":"{tip}","isCrossRepository":false,"state":"#)));
        l.keeps(&m, &[], "open PR");
        std::fs::remove_file(l.0.join("bin/repo.json")).unwrap();
        assert!(l.list(&[]).is_empty() && l.clean(&m, &[]).unwrap_err().contains("default branch"));
        std::fs::remove_file(l.0.join("bin/gh")).unwrap();
        assert!(l.list(&[]).is_empty() && l.clean(&m, &[]).unwrap_err().contains("GitHub could not be asked"));
        assert_eq!(l.there(), (true, true));
    }

    #[test]
    fn clean_keeps_the_default_branch_and_the_main_checkout() {
        let (l, m) = lab("main");
        l.write("bin/repo.json", r#"{"defaultBranchRef":{"name":"feat"}}"#);
        l.keeps(&m, &[], "default branch");
        l.write("bin/repo.json", r#"{"defaultBranchRef":{"name":"trunk"}}"#);
        l.g("repo", &["update-ref", "refs/remotes/origin/feat", "feat"]);
        l.g("repo", &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/feat"]);
        l.keeps(&m, &[], "default branch");
        l.g("repo", &["symbolic-ref", "-d", "refs/remotes/origin/HEAD"]);
        l.g("repo", &["worktree", "remove", &l.p("wt")]);
        l.g("repo", &["checkout", "-q", "feat"]);
        l.keeps(&m, &[], "main checkout");
        assert!(l.0.join("repo/b").exists());
        // A branch that is only another name for main: deleting it must not reach main.
        l.g("repo", &["checkout", "-q", "main"]);
        l.g("repo", &["symbolic-ref", "refs/heads/feat", "refs/heads/main"]);
        l.keeps(&m, &[], "another name");
        assert!(l.try_g("repo", &["rev-parse", "main"]).is_ok());
    }

    #[test]
    fn clean_keeps_a_folder_in_use() {
        let (l, m) = lab("live");
        l.write("wt/sub/.env", "");
        for p in ["wt", "wt/sub", "wt/b", ""] {
            l.keeps(&m, &[l.p(p)], "an agent works in it"); // is, below, a file it edited, above
        }
        std::os::unix::fs::symlink(l.p("wt"), l.p("link")).unwrap();
        l.keeps(&m, &[l.p("link")], "an agent works in it");
        assert_eq!(l.list(&[l.p("repo")])[0].kept, None); // an agent next to it does not hold it
        let mut c = Command::new("sleep").arg("60").current_dir(l.p("wt/sub")).spawn().unwrap();
        l.keeps(&m, &[], "sleep is running in it");
        c.kill().unwrap();
        c.wait().unwrap();
        assert_eq!(l.list(&[])[0].kept, None);
    }

    #[test]
    fn clean_keeps_special_worktrees() {
        let (l, m) = lab("special");
        l.g("repo", &["worktree", "lock", &l.p("wt")]);
        l.keeps(&m, &[], "locked");
        l.g("repo", &["worktree", "unlock", &l.p("wt")]);

        l.g("repo", &["worktree", "add", "-q", "--force", &l.p("wt2"), "feat"]);
        l.keeps(&m, &[], "two worktrees");
        l.g("repo", &["worktree", "remove", &l.p("wt2")]);

        l.g("repo", &["worktree", "add", "-q", "--detach", &l.p("wt/target/inner")]);
        l.keeps(&m, &[], "another worktree is inside");
        l.g("repo", &["worktree", "remove", &l.p("wt/target/inner")]);

        for dir in ["wt/clone/deep", "wt/target"] {
            std::fs::create_dir_all(l.0.join(dir)).unwrap();
            l.g(dir, &["init", "-q"]);
            l.keeps(&m, &[], "another git repo is inside");
            std::fs::remove_dir_all(l.0.join(dir)).unwrap();
        }

        std::fs::rename(l.p("wt"), l.p("away")).unwrap();
        l.keeps(&m, &[], "folder is missing");
        std::fs::rename(l.p("away"), l.p("wt")).unwrap();
        assert_eq!(l.list(&[])[0].kept, None);
    }

    #[test]
    fn clean_keeps_a_worktree_with_a_submodule() {
        let (l, m) = lab("submodule");
        l.g("wt", &["submodule", "--quiet", "add", &l.p("repo"), "sub"]);
        l.g("wt", &["commit", "-q", "-m", "sub"]);
        l.pr("MERGED", &l.tip("feat"), false);
        l.keeps(&m, &[], "submodule");
    }

    #[test]
    fn clean_keeps_a_branch_with_a_stash() {
        for msg in [&[][..], &["-m", "later"]] {
            let (l, m) = lab(&format!("stash{}", msg.len()));
            l.write("wt/b", "edited");
            l.g("wt", &[&["stash", "push", "-q"], msg].concat());
            l.keeps(&m, &[], "stash");
        }
    }

    #[test]
    fn clean_keeps_an_operation_in_progress() {
        let (l, m) = lab("op");
        let tip = l.tip("feat");
        l.commit("repo", "c");
        l.write("repo/b", "conflict");
        l.commit("repo", "d");
        l.g("wt", &["merge", "-q", "--no-commit", "-s", "ours", "main"]); // a real one, with nothing to commit in `git status`
        l.keeps(&m, &[], "operation is in progress");
        l.g("wt", &["merge", "--abort"]);
        for f in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG", "rebase-merge/x", "rebase-apply/x", "sequencer/x"] {
            let f = format!("repo/.git/worktrees/wt/{f}");
            l.write(&f, &tip);
            l.keeps(&m, &[], "operation is in progress");
            std::fs::remove_file(l.0.join(&f)).unwrap();
            if f.ends_with("/x") {
                std::fs::remove_dir(l.0.join(&f).parent().unwrap()).unwrap();
            }
        }
        // For real: HEAD is detached, so the branch looks free.
        assert!(l.try_g("wt", &["rebase", "-q", "main"]).is_err());
        l.keeps(&m, &[], "rebase or bisect");
        l.g("wt", &["rebase", "--abort"]);
        l.g("wt", &["bisect", "start", "feat", "main~2"]);
        l.keeps(&m, &[], "bisect");
        l.g("wt", &["bisect", "reset"]);
        assert_eq!(l.list(&[])[0].kept, None);
    }

    /// Read-only, on a real repo: `HUDDLE_TEST_REPO=/path cargo test -p huddle-core -- --ignored loose_real --nocapture`
    #[test]
    #[ignore]
    fn loose_real() {
        let (loose, merged) = loose_ends(&std::env::var("HUDDLE_TEST_REPO").unwrap(), &std::env::var("PATH").unwrap(), &Vec::new).unwrap();
        for l in loose {
            println!("{:6} {:32} {}", l.kind, l.name, l.text);
        }
        for m in merged {
            println!("merged {:32} {} {:?}", m.name, m.kept.unwrap_or("safe".into()), m.files);
        }
    }
}
