//! Demo mode for `scripts/record-demo`: with `HUDDLE_DEMO=1` huddled's UI plays its own click script,
//! summaries are canned (no `claude` call) and the project picker shows fake projects. Off for any other value.

pub fn on() -> bool {
    enabled(std::env::var("HUDDLE_DEMO").ok().as_deref())
}

fn enabled(v: Option<&str>) -> bool {
    v == Some("1")
}

pub const DIRS: [&str; 5] = ["/home/demo/atlas", "/home/demo/pixel-forge", "/home/demo/notes", "/home/demo/site", "/home/demo/api-gateway"];

/// Canned summary for a session working in `cwd` (matched on the demo project name).
pub fn summary(cwd: &str) -> &'static str {
    match cwd.rsplit('/').next() {
        Some("atlas") => "Login moved to the token service; all 16 auth tests pass.\nPR #16 is open for review.",
        Some("pixel-forge") => "Blur, bloom and ACES tone-mapping are in.\nFrame time down from 11.8 ms to 9.3 ms.",
        Some("notes") => "Weekly digest drafted with this week's notes.\nFriday standup notes added.",
        Some("site") => "Docs pages rewritten and built.\nNo broken links left.",
        Some("api-gateway") => "Rate limiter added: 100 requests a minute per key.\nEnded before the load test.",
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
