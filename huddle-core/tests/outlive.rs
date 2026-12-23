//! Terminals opened by Huddle live on when Huddle ends: systemd ends everything in a service's group with the service.
//! Real systemd and tmux, in a folder of its own: `cargo test -p huddle-core --test outlive -- --ignored`
use huddle_core::{act, launch};
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command, thread::sleep, time::Duration};

const PROMPT: &str = "a $HOME ${HOME} $$ 100% %h \"q\" \\n é";

/// The private tmux server, by socket path: with only `TMUX_TMPDIR`, tmux falls back to the user's own server when the folder is gone.
fn tmux(d: &Path, args: &[&str]) -> String {
    let uid = act::run(Command::new("id").arg("-u")).unwrap();
    act::run(Command::new("tmux").arg("-S").arg(d.join(format!("tmux-{uid}/default"))).args(args)).unwrap_or_default()
}

fn windows(d: &Path) -> usize {
    tmux(d, &["list-clients"]).lines().count()
}

#[test]
#[ignore]
fn terminals_outlive_huddle() {
    if let Some(d) = env::var_os("HUDDLE_TEST_SERVICE") {
        // In Huddle's place, inside the service: open an agent and a shell, wait for their windows, end.
        let d = Path::new(&d);
        assert!(env::var_os("TMUX").is_none() && env::var_os("TMUX_TMPDIR").is_some_and(|t| t == d) && d.is_dir(), "not the private tmux");
        launch::launch("claude", d.to_str().unwrap(), "", PROMPT, None).unwrap();
        act::open_shell(d.to_str().unwrap(), None, false).unwrap();
        (0..50).take_while(|_| windows(d) < 2).for_each(|_| sleep(Duration::from_millis(100)));
        assert_eq!(windows(d), 2, "the terminals did not open");
        return;
    }
    let d = env::temp_dir().join(format!("huddle-outlive-{}", std::process::id()));
    fs::create_dir_all(d.join("bin")).unwrap();
    // Stand-ins: a real agent would report to the user's own Huddle, a real Konsole would open on their screen.
    for (name, sh) in [
        ("claude", "printf '%s\\n' \"$@\" > \"$HUDDLE_TEST_SERVICE/args\"; exec sleep 60"),
        // Read from a FIFO it also holds open to write: input that ends would type ^D into the shell.
        ("konsole", "while [ \"$1\" != -e ]; do shift; done; shift; in=\"$HUDDLE_TEST_SERVICE/in\"; mkfifo \"$in\"; TERM=xterm exec script -qec \"$*\" /dev/null <> \"$in\""),
    ] {
        let f = d.join("bin").join(name);
        fs::write(&f, format!("#!/bin/sh\n{sh}\n")).unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let set = |k: &str, v: &str| format!("--setenv={k}={v}");
    let p = d.to_str().unwrap();
    // HOME too: the user's tmux.conf may restore or save sessions.
    let service = act::run(
        Command::new("systemd-run")
            .args(["--user", "--wait", "--collect", "--quiet", &format!("--property=StandardOutput=file:{p}/log")])
            .args([set("HUDDLE_TEST_SERVICE", p), set("TMUX_TMPDIR", p), set("HOME", p), set("SHELL", "/bin/sh")])
            .arg(set("PATH", &format!("{p}/bin:{}", env::var("PATH").unwrap())))
            .arg(env::current_exe().unwrap())
            .args(["--ignored", "--exact", "terminals_outlive_huddle"]),
    );
    sleep(Duration::from_millis(500));
    let (open, args, server) = (windows(&d), fs::read_to_string(d.join("args")), tmux(&d, &["display-message", "-p", "#{pid}"]));
    let log = fs::read_to_string(d.join("log")).unwrap_or_default();
    if !server.is_empty() {
        let _ = act::run(Command::new("kill").arg(&server));
    }
    let _ = fs::remove_dir_all(&d);
    assert!(service.is_ok(), "{service:?}\n{log}");
    assert_eq!(open, 2, "terminals still open after the service ended");
    assert!(args.unwrap().ends_with(&format!("{PROMPT}\n")), "the prompt changed on its way");
}
