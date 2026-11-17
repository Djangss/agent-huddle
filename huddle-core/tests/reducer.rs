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
    assert!(run(9).is_empty()); // SessionEnd removes the session at once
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
fn prune_drops_leftover_ended_and_stale() {
    let mut v = run(8);
    v[0].ended_at = Some(1);
    prune(&mut v, 2);
    assert!(v.is_empty());
    let mut v = run(8);
    prune(&mut v, 1007 + PRUNE_STALE_SECS);
    assert_eq!(v.len(), 1);
    prune(&mut v, 1008 + PRUNE_STALE_SECS);
    assert!(v.is_empty());
}

#[test]
fn garbage_events_ignored() {
    let mut v = vec![];
    apply(&mut v, &serde_json::json!({"nope": 1}), 0);
    assert!(v.is_empty());
}

// Fixture events 9-11: Bash {stdout,stderr}, Write (no text), Read {file:{content}}.
#[test]
fn bash_output_captured_blank_lines_dropped() {
    assert_eq!(run(10)[0].output, ["compiling", "running 3 tests", "ok", "warning: unused"]);
}

#[test]
fn tools_without_text_leave_output_alone() {
    assert_eq!(run(11)[0].output.len(), 4);
}

#[test]
fn output_keeps_last_five_lines_across_tools() {
    assert_eq!(run(12)[0].output, ["running 3 tests", "ok", "warning: unused", "line one", "line two"]);
}

#[test]
fn output_caps_lines_and_width() {
    let mut v = vec![];
    let big = (0..50).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
    let e = serde_json::json!({"session_id": "s", "event": "PostToolUse", "tool_name": "Bash", "tool_response": {"stdout": big}});
    apply(&mut v, &e, 0);
    assert_eq!(v[0].output, ["l45", "l46", "l47", "l48", "l49"]);
    let e = serde_json::json!({"session_id": "s", "event": "PostToolUse", "tool_name": "Bash", "tool_response": "x".repeat(500)});
    apply(&mut v, &e, 0);
    assert_eq!(v[0].output.last().unwrap().len(), OUT_COLS);
}

#[test]
fn string_and_block_array_responses() {
    let mut v = vec![];
    let e = serde_json::json!({"session_id": "s", "event": "PostToolUse", "tool_name": "mcp__x", "tool_response": [{"type": "text", "text": "a\nb"}]});
    apply(&mut v, &e, 0);
    assert_eq!(v[0].output, ["a", "b"]);
}

fn perm(name: &str, extra: Value) -> Value {
    let mut v = serde_json::json!({"session_id": "s1", "event": name, "tool_name": "Bash", "tool_input": {"command": "rm -rf node_modules"}});
    v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    v
}

#[test]
fn permission_request_sets_pending_and_later_event_clears_it() {
    let mut v = run(3);
    let id = v[0].id.clone();
    let mut e = perm("PermissionRequest", serde_json::json!({}));
    e["session_id"] = id.clone().into();
    apply(&mut v, &e, 2000);
    let p = v[0].pending.clone().unwrap();
    assert_eq!((p.tool.as_str(), p.detail.as_str(), v[0].subtitle.as_str()), ("Bash", "rm -rf node_modules", "needs permission"));
    // Notification(permission_prompt) and subagent events do not answer it
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "Notification", "notification_type": "permission_prompt"}), 2001);
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "PostToolUse", "agent_id": "a", "tool_name": "Read"}), 2002);
    assert!(v[0].pending.is_some());
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "PostToolUse", "tool_name": "Bash"}), 2003);
    assert!(v[0].pending.is_none());
    assert_eq!(v[0].state, State::Working);
}

#[test]
fn clear_pending_and_file_detail() {
    let mut v = vec![];
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"tool_name": "Edit", "tool_input": {"file_path": "/a/b.rs"}})), 1);
    assert_eq!(v[0].pending.as_ref().unwrap().detail, "/a/b.rs");
    clear_pending(&mut v, "s1");
    assert!(v[0].pending.is_none() && v[0].state == State::Working);
}

fn ask_ev(name: &str) -> Value {
    serde_json::json!({"session_id": "s1", "event": name, "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Pick?", "header": "HOOK", "multiSelect": false, "options": [{"label": "A"}, {"label": "B"}]}]}})
}

#[test]
fn question_sets_pending_and_clears() {
    let mut v = vec![];
    apply(&mut v, &ask_ev("PreToolUse"), 1);
    let p = v[0].pending.clone().unwrap();
    assert_eq!((p.tool.as_str(), p.detail.as_str(), v[0].subtitle.as_str(), v[0].state), ("AskUserQuestion", "HOOK", "asks a question", State::Waiting));
    assert_eq!(p.questions.unwrap()[0]["options"][1]["label"], "B");
    // the PermissionRequest that follows a declined answer must neither replace nor clear the question
    apply(&mut v, &ask_ev("PermissionRequest"), 2);
    apply(&mut v, &serde_json::json!({"session_id": "s1", "event": "Notification", "notification_type": "permission_prompt"}), 3);
    assert_eq!(v[0].pending.as_ref().unwrap().detail, "HOOK");
    apply(&mut v, &ask_ev("PostToolUse"), 4);
    assert!(v[0].pending.is_none() && v[0].state == State::Working);
}

#[test]
fn holds_only_for_blocking_events() {
    assert!(holds(&ask_ev("PreToolUse")));
    assert!(!holds(&ask_ev("PermissionRequest")));
    assert!(holds(&perm("PermissionRequest", serde_json::json!({}))));
    assert!(!holds(&perm("PreToolUse", serde_json::json!({}))));
}

#[test]
fn clear_pending_resolves_question() {
    let mut v = vec![];
    apply(&mut v, &ask_ev("PreToolUse"), 1);
    clear_pending(&mut v, "s1");
    assert!(v[0].pending.is_none() && v[0].state == State::Working);
}

fn ev(name: &str, extra: Value) -> Value {
    let mut v = serde_json::json!({"session_id": "e1", "event": name, "cwd": "/x/proj"});
    v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    v
}

#[test]
fn task_names_drop_filler_and_stay_short() {
    for (prompt, want) in [
        ("Can you please fix the login bug in auth", "fix login bug"),
        ("I want you to add a dark mode", "add dark mode"),
        ("could you refactor parser", "refactor parser"),
        ("Fix bugs", "Fix bugs"),
    ] {
        let mut v = vec![];
        apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": prompt})), 1);
        assert_eq!(v[0].task.as_deref(), Some(want), "{prompt}");
    }
}

#[test]
fn stop_failure_is_error_until_next_activity() {
    let mut v = vec![];
    apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1);
    apply(&mut v, &ev("StopFailure", serde_json::json!({"error": "rate_limit"})), 2);
    assert_eq!((v[0].state, v[0].subtitle.as_str()), (State::Error, "Error"));
    apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": "retry"})), 3);
    assert_eq!(v[0].state, State::Working);
    // subagent failures do not flip the parent
    apply(&mut v, &ev("StopFailure", serde_json::json!({"agent_id": "a"})), 4);
    assert_eq!(v[0].state, State::Working);
}

fn qrun(n: usize) -> Vec<Session> {
    let mut v = vec![];
    for (i, l) in include_str!("../../tests/fixtures/question.ndjson").lines().take(n).enumerate() {
        apply(&mut v, &serde_json::from_str(l).unwrap(), i as u64);
    }
    v
}

#[test]
fn stop_with_question_tags_session_until_next_prompt() {
    assert!(qrun(1)[0].question.is_none());
    let s = &qrun(2)[0];
    assert_eq!((s.question.as_deref(), s.subtitle.as_str(), s.state), (Some("Which color do you prefer?"), "Which color do you prefer?", State::Done));
    assert_eq!(s.title(), "proj · Pick color");
    // markdown around the final sentence is ignored; a `?` that is not last does not count
    assert_eq!(qrun(3)[0].question.as_deref(), Some("Shall I run the tests?"));
    let s = &qrun(4)[0];
    assert_eq!((s.question.as_deref(), s.subtitle.as_str()), (None, "Done"));
    assert!(qrun(5)[0].question.is_none() && qrun(5)[0].state == State::Working);
}

#[test]
fn background_sessions_never_show() {
    let v = qrun(7);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].id, "q1");
}

#[test]
fn session_end_and_widget_close_remove_at_once() {
    assert!(qrun(8).is_empty());
    let mut v = qrun(2);
    end_session(&mut v, "q1");
    assert!(v.is_empty());
}
