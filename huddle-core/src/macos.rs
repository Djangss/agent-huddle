use crate::{act, base, git};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

fn ps(field: &str, pid: u64) -> Option<String> {
    act::run(Command::new("ps").args(["-o", field, "-p", &pid.to_string()])).ok().filter(|s| !s.is_empty())
}

pub fn parent_of(pid: u64) -> Option<u64> {
    ps("ppid=", pid)?.parse().ok()
}

pub fn proc_comm(pid: u64) -> Option<String> {
    ps("comm=", pid).map(|c| base(&c).into())
}

pub fn proc_args(pid: u64) -> Option<String> {
    ps("args=", pid)
}

fn app_of(comm: &str) -> Option<&str> {
    match comm.find(".app/") {
        Some(i) => Some(&comm[..i + 4]),
        None => comm.contains("/iTermServer").then_some("iTerm"),
    }
}

pub fn raise(pids: &[u64]) -> Result<(), String> {
    match pids.iter().filter_map(|p| ps("comm=", *p)).find_map(|c| app_of(&c).map(String::from)) {
        Some(app) => act::run(Command::new("open").args(["-a", &app])).map(drop),
        None => Ok(()),
    }
}

fn lsof_in(out: &str, dir: &Path) -> Option<String> {
    let mut name = "";
    out.lines().find_map(|l| {
        if let Some(c) = l.strip_prefix('c') {
            name = c;
        }
        l.strip_prefix('n').filter(|n| Path::new(n).starts_with(dir)).map(|_| name.to_string())
    })
}

pub fn process_in(dir: &Path) -> Result<Option<String>, String> {
    let out = git::out(Command::new("lsof").args(["-w", "+c0", "-a", "-d", "cwd", "-F", "cn"]).env("LC_ALL", "en_US.UTF-8"), 10, &[0, 1])?;
    if !out.lines().any(|l| l.starts_with('n')) {
        return Err("lsof listed no process".into());
    }
    Ok(lsof_in(&out, dir))
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub fn terminal(argv: &[&str]) -> Result<(), String> {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let f = env::temp_dir().join(format!("huddle-{}.command", t.as_nanos()));
    let cmd: Vec<String> = argv.iter().map(|a| quote(a)).collect();
    let mut o = fs::OpenOptions::new().write(true).create_new(true).mode(0o700).open(&f).map_err(|e| e.to_string())?;
    write!(o, "#!/bin/sh\nrm -f \"$0\"\nexec {}\n", cmd.join(" ")).map_err(|e| e.to_string())?;
    drop(o);
    act::run(Command::new("open").arg(&f)).map(drop)
}

pub fn notify_argv<'a>(title: &'a str, body: &'a str) -> Vec<&'a str> {
    vec!["osascript", "-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", "--", title, body]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_is_the_outer_bundle_or_iterm_for_its_server() {
        assert_eq!(app_of("/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper"), Some("/Applications/Visual Studio Code.app"));
        assert_eq!(app_of("/Users/a/Library/Application Support/iTerm2/iTermServer-3.7.9"), Some("iTerm"));
        assert_eq!(app_of("/usr/bin/login"), None);
    }

    #[test]
    fn lsof_names_the_process_in_the_folder_not_next_to_it() {
        let out = "p1\nclaunchd\nfcwd\nn/\np7\ncsleep\nfcwd\nn/w/wt/sub\np8\nczsh\nfcwd\nn/w/wt2\n";
        assert_eq!(lsof_in(out, Path::new("/w/wt")).as_deref(), Some("sleep"));
        assert_eq!(lsof_in(out, Path::new("/w/wt2")).as_deref(), Some("zsh"));
        assert_eq!(lsof_in(out, Path::new("/w/other")), None);
    }

    #[test]
    fn quoted_arguments_reach_the_command_unchanged() {
        let a = "it's $HOME `id` \"x\"";
        assert_eq!(act::run(Command::new("sh").args(["-c", &format!("printf %s {}", quote(a))])).unwrap(), a);
    }
}
