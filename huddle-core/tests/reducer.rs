use huddle_core::*;
use serde_json::Value;

fn events() -> Vec<Value> {
    include_str!("../../tests/fixtures/session.ndjson").lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn run(n: usize) -> Vec<Session> {
    let mut v = vec![];
    for (i, e) in events().iter().take(n).enumerate() {
        apply(&mut v, e, 1000 + i as u64);
    }
    v
}

#[test]
fn prompt_sets_task_and_working() {
    let s = &run(2)[0];
    assert_eq!((s.dir.as_str(), s.task.as_deref(), s.state), ("polish", Some("Polish watch videos"), State::Working));
    assert_eq!(s.tmux_pane.as_deref(), Some("%3"));
}

#[test]
fn read_tool_subtitle() {
    assert_eq!(run(3)[0].subtitle, "Reading style-sheet.md");
}

#[test]
fn todos_drive_progress_and_subtitle() {
    let s = &run(5)[0];
    assert_eq!((s.done, s.total), (1, 3));
    assert_eq!(s.subtitle, "Rendering animations");
    assert_eq!(s.progress_label, "Render animations");
}

#[test]
fn todos_beat_later_tool_subtitle() {
    assert_eq!(run(6)[0].subtitle, "Rendering animations");
}

#[test]
fn notification_stop_end() {
    assert_eq!(run(7)[0].state, State::Waiting);
    assert_eq!(run(8)[0].state, State::Done);
    let s = &run(9)[0];
    assert_eq!((s.state, s.ended_at), (State::Ended, Some(1008)));
}

#[test]
fn rename_wins_over_first_prompt() {
    let mut v = run(2);
    let e: Value = serde_json::json!({"session_id": v[0].id, "event": "UserPromptSubmit", "prompt": "/rename Watch Videos"});
    apply(&mut v, &e, 2000);
    assert_eq!(v[0].task.as_deref(), Some("Watch Videos"));
}

#[test]
fn subagent_events_keep_parent_state() {
    let mut v = run(8); // Done
    let e: Value = serde_json::json!({"session_id": v[0].id, "event": "PreToolUse", "agent_id": "x", "tool_name": "Read"});
    apply(&mut v, &e, 2000);
    assert_eq!(v[0].state, State::Done);
}

#[test]
fn prune_ended_after_10_min() {
    let mut v = run(9);
    prune(&mut v, 1008 + 600);
    assert_eq!(v.len(), 1);
    prune(&mut v, 1008 + 601);
    assert!(v.is_empty());
}

#[test]
fn garbage_events_ignored() {
    let mut v = vec![];
    apply(&mut v, &serde_json::json!({"nope": 1}), 0);
    assert!(v.is_empty());
}
