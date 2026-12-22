//! Status-line data: account-wide rate limits plus exact model/context per session.
use crate::{s, Session};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One account limit window. `at` = when the status line reported it (the UI dims stale values).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Limit {
    pub pct: f32,
    pub resets_at: u64,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Default, Debug)]
pub struct Usage {
    pub five_hour: Option<Limit>,
    pub seven_day: Option<Limit>,
    /// Codex CLI's own account windows, from its rollout file.
    #[serde(default)]
    pub codex_five_hour: Option<Limit>,
    #[serde(default)]
    pub codex_seven_day: Option<Limit>,
}

/// Status-line data older than this yields to the transcript fallback.
pub const FRESH_SECS: u64 = 300;

fn limit(v: &Value, now: u64) -> Option<Limit> {
    Some(Limit { pct: v.get("used_percentage")?.as_f64()? as f32, resets_at: v.get("resets_at")?.as_u64()?, at: now })
}

/// Tokens that make 100 %. `used_percentage` counts against the auto-compact window when one is set (since 2.1.336), which the
/// payload does not name: work it out from the tokens, unless the model's full window already explains the percentage.
fn window(c: &Value) -> Option<u64> {
    let size = c["context_window_size"].as_u64().filter(|&n| n > 0)?;
    let (Some(used), Some(pct)) = (c["total_input_tokens"].as_u64(), c["used_percentage"].as_f64()) else { return Some(size) };
    if (used as f64 * 100.0 / size as f64 - pct).abs() <= 1.0 {
        return Some(size);
    }
    // At 0 % and 100 % the tokens say nothing: keep what is known.
    (1.0..100.0).contains(&pct).then(|| ((used as f64 * 100.0 / pct) as u64).clamp(1, size))
}

/// Fold one `StatusLine` event: account limits (latest wins; absent keys leave them alone) and, for a known session, exact model and context.
pub fn apply_statusline(usage: &mut Usage, sessions: &mut [Session], ev: &Value, now: u64) {
    if let Some(r) = ev.get("rate_limits") {
        usage.five_hour = r.get("five_hour").and_then(|l| limit(l, now)).or(usage.five_hour);
        usage.seven_day = r.get("seven_day").and_then(|l| limit(l, now)).or(usage.seven_day);
    }
    let Some(x) = s(ev, "session_id").and_then(|id| sessions.iter_mut().find(|x| x.id == id)) else { return };
    if let Some(m) = ev.pointer("/model/display_name").and_then(Value::as_str) {
        x.model = Some(m.into());
    }
    if let Some(p) = ev.pointer("/context_window/used_percentage").and_then(Value::as_f64) {
        (x.ctx_pct, x.ctx_exact_at) = (Some(p.round().clamp(0.0, 100.0) as u32), Some(now));
    }
    x.effort = ev.pointer("/effort/level").and_then(Value::as_str).map(Into::into).or(x.effort.take());
    x.ctx_window = window(&ev["context_window"]).or(x.ctx_window);
    x.derive(x.updated_at);
}

/// The last turn measures occupied context. Cumulative usage counts reused input repeatedly.
pub fn codex_context(tail: &str) -> Option<(u32, u64)> {
    tail.lines().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .take_while(|v| v["type"] != "compacted" && v["payload"]["type"] != "context_compacted")
        .find_map(|v| {
        if v["type"] != "event_msg" || v["payload"]["type"] != "token_count" { return None }
        let info = &v["payload"]["info"];
        let used = info["last_token_usage"]["total_tokens"].as_u64()?;
        let window = info["model_context_window"].as_u64()?;
        Some(((used.saturating_mul(100).checked_div(window)?).min(100) as u32, window))
    })
}

/// Codex rate limits from a rollout tail (JSONL; the first line may be cut): the last `token_count` event.
/// The window length says which is which: 300 min = 5h, 10080 min = week.
pub fn apply_codex_tail(usage: &mut Usage, tail: &str, now: u64) {
    let Some(r) = tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|v| (v.pointer("/payload/type")? == "token_count").then(|| v.pointer("/payload/rate_limits").cloned()).flatten()) else { return };
    for w in [&r["primary"], &r["secondary"]] {
        let (Some(pct), Some(resets_at)) = (w["used_percent"].as_f64(), w["resets_at"].as_u64()) else { continue };
        let l = Some(Limit { pct: pct as f32, resets_at, at: now });
        match w["window_minutes"].as_u64() {
            Some(300) => usage.codex_five_hour = l,
            Some(10080) => usage.codex_seven_day = l,
            _ => {}
        }
    }
}
