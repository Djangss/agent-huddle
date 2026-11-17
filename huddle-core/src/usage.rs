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
}

/// Status-line data older than this yields to the transcript fallback.
pub const FRESH_SECS: u64 = 300;

fn limit(v: &Value, now: u64) -> Option<Limit> {
    Some(Limit { pct: v.get("used_percentage")?.as_f64()? as f32, resets_at: v.get("resets_at")?.as_u64()?, at: now })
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
    x.ctx_window = ev.pointer("/context_window/context_window_size").and_then(Value::as_u64).filter(|&n| n > 0).or(x.ctx_window);
    x.derive(x.updated_at);
}
