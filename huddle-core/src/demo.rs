//! Demo mode for `scripts/record-demo`: with `HUDDLE_DEMO=1` huddled's UI plays its own click script,
//! summaries are canned (no `claude` call) and the project picker shows fake projects. Off for any other value.

pub fn on() -> bool {
    enabled(std::env::var("HUDDLE_DEMO").ok().as_deref())
}

fn enabled(v: Option<&str>) -> bool {
    v == Some("1")
}

pub const DIRS: [&str; 3] = ["/home/demo/atlas", "/home/demo/pixel-forge", "/home/demo/notes"];

/// Canned summary for a session working in `cwd` (matched on the demo project name).
pub fn summary(cwd: &str) -> &'static str {
    match cwd.rsplit('/').next() {
        Some("atlas") => "Login moved to the token service; 14 of 16 auth tests pass.",
        Some("pixel-forge") => "Shader pass in progress: blur and bloom done, tone-mapping next.",
        Some("notes") => "Weekly digest drafted; waiting on which notes to include.",
        _ => "Listening for the next voice request.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_unless_exactly_one() {
        assert!(!enabled(None));
        assert!(!enabled(Some("")));
        assert!(!enabled(Some("0")));
        assert!(enabled(Some("1")));
    }

    #[test]
    fn every_demo_dir_has_its_own_summary() {
        assert!(DIRS.iter().all(|d| !summary(d).starts_with("Listening")));
    }
}
