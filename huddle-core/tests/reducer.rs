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
fn permission_request_carries_the_whole_command_and_its_risks() {
    let mut v = run(3);
    let id = v[0].id.clone();
    let cmd = "# clean up\ncargo build &&\n  RM  -rf node_modules";
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"session_id": id, "tool_input": {"command": cmd}})), 2000);
    let p = v[0].pending.clone().unwrap();
    assert_eq!((p.detail.as_str(), p.command.as_deref(), p.kind.as_str()), ("# clean up", Some(cmd), "risky"));
    assert_eq!(p.risks, ["rm -r"]);
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"session_id": id, "tool_name": "Read", "tool_input": {"file_path": "/a"}})), 2001);
    let p = v[0].pending.clone().unwrap();
    assert_eq!((p.command, p.risks.len()), (None, 0));
}

#[test]
fn permission_request_sets_pending_and_later_event_clears_it() {
    let mut v = run(3);
    let id = v[0].id.clone();
    let mut e = perm("PermissionRequest", serde_json::json!({}));
    e["session_id"] = id.clone().into();
    apply(&mut v, &e, 2000);
    let p = v[0].pending.clone().unwrap();
    assert_eq!((p.tool.as_str(), p.detail.as_str(), v[0].subtitle.as_str()), ("Bash", "rm -rf node_modules", "risky command"));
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
fn goal_is_the_first_real_prompt() {
    let mut v = vec![];
    for p in ["/model haiku", "Fix the flaky restart test\nlogs below", "continue"] {
        apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": p})), 1);
    }
    assert_eq!(v[0].goal.as_deref(), Some("Fix the flaky restart test"));
    v[0].goal = None; // a session from before the field
    apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": "yes"})), 2);
    assert_eq!(v[0].goal, None);
}

#[test]
fn stop_failure_is_error_until_next_activity() {
    let mut v = vec![];
    apply(&mut v, &ev("UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1);
    apply(&mut v, &ev("StopFailure", serde_json::json!({"error": "rate_limit"})), 2);
    assert_eq!((v[0].state, v[0].subtitle.as_str()), (State::Error, "rate_limit"));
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

#[test]
fn every_needs_you_signal_gets_its_tag() {
    let mut n = 0;
    for l in include_str!("../../tests/fixtures/needs.ndjson").lines() {
        let e: Value = serde_json::from_str(l).unwrap();
        let mut v = vec![];
        apply(&mut v, &e, 1);
        let want = e["_icon"].as_str().unwrap();
        assert_eq!(v[0].need().map(|c| c.icon.as_str()), Some(want), "{}", e["_case"]);
        assert!(v[0].need_key().is_some());
        n += 1;
    }
    assert!(n >= 25);
}

#[test]
fn needs_clear_on_next_activity() {
    for case in ["form-elicitation", "login-auth", "reply"] {
        let e = include_str!("../../tests/fixtures/needs.ndjson").lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).find(|e| e["_case"] == case).unwrap();
        let mut v = vec![];
        apply(&mut v, &e, 1);
        assert!(v[0].need().is_some());
        let next = if case == "reply" { "UserPromptSubmit" } else { "PreToolUse" };
        apply(&mut v, &ev_s("n", next, serde_json::json!({"prompt": "go", "tool_name": "Read"})), 2);
        assert!(v[0].need().is_none(), "{case}");
    }
}

fn ev_s(id: &str, name: &str, extra: Value) -> Value {
    let mut v = serde_json::json!({"session_id": id, "event": name, "cwd": "/x/proj"});
    v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    v
}

fn chips(s: &Session) -> Vec<String> {
    s.chips.iter().map(|c| format!("{}:{}", c.icon, c.label)).collect()
}

#[test]
fn plan_pending_carries_plan_and_risky_flag() {
    let mut v = vec![];
    apply(&mut v, &ev_s("p", "PermissionRequest", serde_json::json!({"tool_name": "ExitPlanMode", "tool_input": {"plan": "# Title\nstep"}})), 1);
    let p = v[0].pending.as_ref().unwrap();
    assert_eq!((p.kind.as_str(), p.plan.as_deref(), p.detail.as_str(), v[0].subtitle.as_str()), ("plan", Some("# Title\nstep"), "Title", "plan ready"));
    apply(&mut v, &ev_s("r", "PermissionRequest", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}})), 1);
    assert_eq!(v[1].pending.as_ref().unwrap().kind, "perm");
    assert_eq!(chips(&v[1])[0], "lock-closed:Permission · Bash");
    assert_eq!(v[1].need_kind(), "perm");
}

#[test]
fn info_chips_follow_their_signals() {
    let mut v = vec![];
    macro_rules! go { ($n:expr, $e:expr, $t:expr) => { apply(&mut v, &ev_s("i", $n, $e), $t) }; }
    go!("SessionStart", serde_json::json!({"permission_mode": "bypassPermissions", "model": "claude-opus-4-7-20251101"}), 1);
    go!("UserPromptSubmit", serde_json::json!({"prompt": "go"}), 2);
    go!("PermissionDenied", serde_json::json!({"tool_name": "Bash"}), 3);
    go!("SubagentStart", serde_json::json!({"agent_id": "a"}), 4);
    go!("PreCompact", serde_json::json!({}), 5);
    go!("PostToolUse", serde_json::json!({"tool_name": "Edit", "tool_input": {"file_path": "/a.rs"}}), 6);
    go!("PostToolUse", serde_json::json!({"tool_name": "Write", "tool_input": {"file_path": "/a.rs"}}), 7);
    go!("PostToolUse", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "git push origin x"}, "tool_response": {"stdout": ""}}), 8);
    go!("PostToolUse", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "Creating...\nhttps://github.com/o/r/pull/12\n"}}), 9);
    go!("PostToolUse", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}, "tool_response": {"stdout": "ok"}}), 10);
    let c = chips(&v[0]);
    for want in ["shield-exclamation:bypass", "beaker:Tests pass", "no-symbol:Auto-denied ×1", "cpu-chip:×1 subagents", "circle-stack:Compacting", "arrow-up-tray:Pushed", "link:PR #12", "sparkles:opus-4-7", "pencil-square:1 file"] {
        assert!(c.contains(&want.to_string()), "{want} in {c:?}");
    }
    assert_eq!(v[0].chips.iter().find(|c| c.icon == "link").unwrap().url.as_deref(), Some("https://github.com/o/r/pull/12"));
    go!("SubagentStop", serde_json::json!({"agent_id": "a"}), 11);
    go!("PostCompact", serde_json::json!({}), 12);
    go!("PostModelSwitch", serde_json::json!({"to_model": "claude-sonnet-5-5"}), 13);
    let c = chips(&v[0]);
    assert!(!c.iter().any(|x| x.starts_with("cpu-chip") || x.contains("Compacting")) && c.contains(&"sparkles:sonnet-5-5".to_string()));
    go!("PostToolUseFailure", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "pytest"}}), 14);
    assert!(chips(&v[0]).contains(&"beaker:Tests fail".to_string()));
    go!("UserPromptSubmit", serde_json::json!({"prompt": "again"}), 15); // per-turn counters reset
    assert!(!chips(&v[0]).iter().any(|x| x.starts_with("beaker") || x.starts_with("no-symbol") || x.starts_with("pencil")));
}

#[test]
fn same_tool_failing_three_times_is_a_loop() {
    let mut v = vec![];
    let fail = |t: &str| ev_s("l", "PostToolUseFailure", serde_json::json!({"tool_name": t}));
    for _ in 0..2 { apply(&mut v, &fail("Edit"), 1); }
    assert!(chips(&v[0]).contains(&"x-circle:Failures ×2".to_string()));
    apply(&mut v, &fail("Edit"), 2);
    assert!(chips(&v[0]).contains(&"arrow-path:Loop · Edit".to_string()));
    apply(&mut v, &ev_s("l", "PostToolUse", serde_json::json!({"tool_name": "Read"})), 3); // a success breaks the run
    apply(&mut v, &fail("Edit"), 4);
    assert!(!chips(&v[0]).iter().any(|c| c.starts_with("arrow-path")));
}

#[test]
fn long_run_and_stalled_come_from_timestamps_on_tick() {
    let mut v = vec![];
    apply(&mut v, &ev_s("t", "UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1000);
    apply(&mut v, &ev_s("t", "PreToolUse", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "sleep 999"}})), 1000);
    assert!(!tick(&mut v, 1100));
    assert!(tick(&mut v, 1000 + 190));
    assert!(chips(&v[0]).contains(&"clock:Bash 3m".to_string()));
    apply(&mut v, &ev_s("t", "PostToolUse", serde_json::json!({"tool_name": "Bash"})), 1200);
    assert!(tick(&mut v, 1200 + 301));
    assert!(chips(&v[0]).contains(&"pause-circle:Stalled".to_string()));
    apply(&mut v, &ev_s("t", "Stop", serde_json::json!({"last_assistant_message": "All set.\nmore"})), 1600);
    assert!(chips(&v[0]).contains(&"check-circle:All set.".to_string()));
}

#[test]
fn effort_comes_from_the_last_assistant_line() {
    let t = "cut\n{\"type\":\"assistant\",\"effort\":\"low\"}\n{\"type\":\"assistant\",\"effort\":\"high\"}\n{\"type\":\"user\"}\n";
    assert_eq!(huddle_core::tail_effort(t).as_deref(), Some("high"));
    assert_eq!(huddle_core::tail_effort("{\"type\":\"assistant\"}\n"), None);
}

#[test]
fn transcript_tail_gives_model_and_context() {
    let t = "garbage cut line\n{\"type\":\"user\"}\n{\"type\":\"assistant\",\"message\":{\"model\":\"claude-opus-4-7\",\"usage\":{\"input_tokens\":10,\"cache_read_input_tokens\":90000,\"cache_creation_input_tokens\":0,\"output_tokens\":5}}}\n{\"type\":\"system\"}\n";
    let (m, n) = tail_usage(t).unwrap();
    assert_eq!((m.as_str(), n), ("claude-opus-4-7", 90010));
    let mut v = vec![];
    apply(&mut v, &ev_s("u", "SessionStart", serde_json::json!({})), 1);
    set_usage(&mut v, "u", &m, n);
    assert!(chips(&v[0]).contains(&"circle-stack:ctx 45%".to_string()));
    assert_eq!(head_branch("ref: refs/heads/9-supervision-tags\n"), "9-supervision-tags");
    assert_eq!(head_branch("0123456789abcdef"), "0123456");
}

fn sub_ev(name: &str, agent: &str, extra: Value) -> Value {
    let mut e = ev_s("sa", name, extra);
    e["agent_id"] = agent.into();
    e
}

#[test]
fn background_subagent_outlives_parent_stop() {
    let mut v = vec![];
    apply(&mut v, &ev_s("sa", "UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1);
    apply(&mut v, &sub_ev("SubagentStart", "a1", serde_json::json!({})), 2);
    apply(&mut v, &ev_s("sa", "Stop", serde_json::json!({"last_assistant_message": "Started it."})), 3);
    assert_eq!((v[0].state, v[0].subtitle.as_str()), (State::Working, "1 subagent working"));
    apply(&mut v, &sub_ev("PreToolUse", "a1", serde_json::json!({"tool_name": "Read"})), 4);
    apply(&mut v, &sub_ev("SubagentStart", "a1", serde_json::json!({})), 5); // duplicate: no drift
    assert_eq!((v[0].running(), v[0].state), (1, State::Working));
    apply(&mut v, &sub_ev("SubagentStop", "a1", serde_json::json!({})), 6);
    assert_eq!((v[0].state, v[0].subtitle.as_str(), v[0].running()), (State::Done, "Done", 0));
    assert!(chips(&v[0]).contains(&"check-circle:Started it.".to_string()));
}

#[test]
fn two_parallel_subagents_keep_it_working_until_both_stop() {
    let mut v = vec![];
    apply(&mut v, &ev_s("sa", "UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1);
    apply(&mut v, &sub_ev("SubagentStart", "a1", serde_json::json!({})), 2);
    apply(&mut v, &sub_ev("PostToolUse", "a2", serde_json::json!({"tool_name": "Read"})), 3); // no Start seen: any event marks it running
    assert!(chips(&v[0]).contains(&"cpu-chip:×2 subagents".to_string()));
    apply(&mut v, &ev_s("sa", "Stop", serde_json::json!({})), 4);
    assert_eq!(v[0].subtitle, "2 subagents working");
    apply(&mut v, &sub_ev("SubagentStop", "a1", serde_json::json!({})), 5);
    assert_eq!(v[0].state, State::Working);
    apply(&mut v, &sub_ev("SubagentStop", "a2", serde_json::json!({})), 6);
    assert_eq!(v[0].state, State::Done);
}

#[test]
fn needs_you_wins_during_subagent_run() {
    let mut v = vec![];
    apply(&mut v, &sub_ev("SubagentStart", "a1", serde_json::json!({})), 1);
    apply(&mut v, &ev_s("sa", "Stop", serde_json::json!({"last_assistant_message": "Shall I continue?"})), 2);
    assert_eq!((v[0].state, v[0].need().map(|c| c.icon.as_str())), (State::Working, Some("chat-bubble-left-ellipsis")));
    apply(&mut v, &ev_s("sa", "PermissionRequest", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}})), 3);
    assert_eq!((v[0].state, v[0].subtitle.as_str(), v[0].need().map(|c| c.icon.as_str())), (State::Waiting, "needs permission", Some("lock-closed")));
    clear_pending(&mut v, "sa");
    assert_eq!((v[0].state, v[0].subtitle.as_str()), (State::Working, "1 subagent working")); // dialog answered: back to the subagent line, Reply tag still up
}

#[test]
fn internal_agents_are_ignored() {
    let mut v = vec![];
    apply(&mut v, &ev_s("sa", "UserPromptSubmit", serde_json::json!({"prompt": "go"})), 1);
    apply(&mut v, &sub_ev("SubagentStart", "int1", serde_json::json!({"agent_type": ""})), 2);
    apply(&mut v, &ev_s("sa", "Stop", serde_json::json!({})), 3);
    assert_eq!((v[0].running(), v[0].state), (0, State::Done));
    apply(&mut v, &sub_ev("SubagentStart", "a1", serde_json::json!({"agent_type": "Explore"})), 4);
    assert_eq!(v[0].subs.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["a1"]);
}

#[test]
fn background_sessions_drop_unless_voice_agent() {
    let mut v = vec![];
    apply(&mut v, &ev_s("bg", "UserPromptSubmit", serde_json::json!({"attended": "0", "prompt": "x"})), 1);
    assert!(v.is_empty());
    let voice = serde_json::json!({"attended": "0", "voice": "claude", "bg_id": "b0000001", "cwd": "/home/u"});
    apply(&mut v, &ev_s("vo", "UserPromptSubmit", voice.clone()), 2);
    assert_eq!((v[0].voice.as_deref(), v[0].bg_id.as_deref(), v[0].title().as_str(), v[0].state), (Some("claude"), Some("b0000001"), "claude", State::Working));
    apply(&mut v, &ev_s("vo", "Stop", serde_json::json!({"attended": "0", "voice": "claude", "last_assistant_message": "It is sunny.\nMore."})), 3);
    assert_eq!((v[0].subtitle.as_str(), v[0].voice.as_deref()), ("It is sunny.", Some("claude")));
    assert!(v[0].chips.iter().all(|c| c.icon != "check-circle"));
    apply(&mut v, &ev_s("vo", "PermissionRequest", serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "voice": "claude"})), 4);
    assert_eq!((v[0].state, v[0].need().map(|c| c.icon.as_str())), (State::Waiting, Some("lock-closed")));
    // an untagged background event (agent removed from agents.json) drops the card
    apply(&mut v, &ev_s("vo", "PostToolUse", serde_json::json!({"attended": "0"})), 5);
    assert!(v.is_empty());
}

fn agent_call(desc: &str, kind: &str, bg: bool) -> Value {
    ev_s("sa", "PreToolUse", serde_json::json!({"tool_name": "Agent", "tool_input": {"description": desc, "subagent_type": kind, "run_in_background": bg}}))
}

fn start(id: &str, kind: &str) -> Value {
    sub_ev("SubagentStart", id, serde_json::json!({"agent_type": kind}))
}

fn real(n: usize) -> Vec<Session> {
    let mut v = vec![];
    for (i, l) in include_str!("../../tests/fixtures/subagents.ndjson").lines().take(n).enumerate() {
        apply(&mut v, &serde_json::from_str(l).unwrap(), 1000 + i as u64 * 10);
    }
    v
}

#[test]
fn real_parallel_pair_gets_descriptions_activity_and_reports() {
    let v = real(11); // both started, parent Stop already seen
    let g: Vec<_> = v[0].subs.iter().map(|g| (g.id.as_str(), g.desc.as_str(), g.tool.as_str(), g.tools, g.background)).collect();
    assert_eq!(g, [("agent-a", "Find python files", "...", 1, true), ("agent-b", "Read the readme", "Reading README.md", 1, true)]);
    assert_eq!(v[0].subtitle, "2 subagents working");
    let v = real(17); // agent-b reported, agent-a still running
    assert_eq!((v[0].subs[1].ended_at.is_some(), v[0].subs[1].result.starts_with("The README.md exists")), (true, true));
    assert_eq!((v[0].running(), v[0].state), (1, State::Working)); // internal agents in the stream were ignored
    let v = real(21);
    assert_eq!((v[0].running(), v[0].subs.len(), v[0].subs[0].result.as_str(), v[0].state), (0, 2, "main.py", State::Done));
}

#[test]
fn same_type_pair_pops_descriptions_in_order() {
    let mut v = vec![];
    for (i, e) in [agent_call("first", "Explore", false), agent_call("second", "Explore", true), agent_call("other", "Plan", false), start("a1", "Explore"), start("a2", "Explore"), start("a3", "Plan")].iter().enumerate() {
        apply(&mut v, e, 1 + i as u64);
    }
    let d: Vec<_> = v[0].subs.iter().map(|g| (g.desc.as_str(), g.background)).collect();
    assert_eq!(d, [("first", false), ("second", true), ("other", false)]);
}

#[test]
fn finished_subagents_drop_after_ten_minutes_on_tick() {
    let mut v = vec![];
    apply(&mut v, &start("a1", "Explore"), 100);
    apply(&mut v, &sub_ev("SubagentStop", "a1", serde_json::json!({"agent_type": "Explore", "last_assistant_message": "\nDone it.\nmore"})), 110);
    assert_eq!(v[0].subs[0].result, "Done it.\nmore"); // whole message kept; the UI shows its first line
    assert!(!tick(&mut v, 110 + SUB_KEEP_SECS));
    apply(&mut v, &sub_ev("PostToolUse", "a1", serde_json::json!({"agent_type": "Explore", "tool_name": "Read", "tool_response": "late"})), 200); // late event: stays finished, no output
    assert_eq!((v[0].running(), v[0].subs[0].output.len()), (0, 0));
    assert!(tick(&mut v, 110 + SUB_KEEP_SECS + 1) && v[0].subs.is_empty());
}

#[test]
fn placeholder_replaced_by_first_event_from_its_pane() {
    let mut v = vec![];
    add_placeholder(&mut v, "proj", "/tmp/proj", "%7", None, 100);
    assert_eq!((v[0].id.as_str(), v[0].dir.as_str(), v[0].need().is_some()), ("new:proj", "proj", true));
    assert!(v[0].subtitle.contains("trust"));
    assert_eq!(v[0].pending.as_ref().map(|p| (p.tool.as_str(), p.detail.as_str())), Some(("Trust folder", "/tmp/proj")));
    let ev = |pane: &str| serde_json::json!({"session_id": "real", "event": "SessionStart", "cwd": "/tmp/proj", "tmux_pane": pane});
    apply(&mut v, &ev("%8"), 110);
    assert_eq!(v.len(), 2); // other pane: placeholder stays
    apply(&mut v, &ev("%7"), 120);
    assert_eq!(v.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["real"]);
    add_placeholder(&mut v, "old", "/tmp/old", "%9", None, 100);
    prune(&mut v, 100 + PLACEHOLDER_SECS + 1);
    assert!(v.iter().all(|x| x.id == "real"));
}

#[test]
fn summariser_run_never_shows_and_transcript_is_kept() {
    // Events a `claude -p` summariser really emits (captured: attended "0" on all four).
    let mut v = vec![];
    for e in ["SessionStart", "UserPromptSubmit", "Stop", "SessionEnd"] {
        apply(&mut v, &ev_s("sum", e, serde_json::json!({"attended": "0", "transcript_path": "/t/s.jsonl"})), 1);
        assert!(v.is_empty(), "{e}");
    }
    apply(&mut v, &ev_s("a", "UserPromptSubmit", serde_json::json!({"prompt": "x", "transcript_path": "/t/a.jsonl"})), 1);
    apply(&mut v, &ev_s("a", "Stop", serde_json::json!({})), 2);
    assert_eq!(v[0].transcript.as_deref(), Some("/t/a.jsonl"));
}

fn sl(id: &str, with_limits: bool) -> Value {
    let mut v = serde_json::json!({"event": "StatusLine", "session_id": id, "model": {"display_name": "Opus"}, "context_window": {"used_percentage": 62.4}});
    if with_limits {
        v["rate_limits"] = serde_json::json!({"five_hour": {"used_percentage": 45.0, "resets_at": 5000}, "seven_day": {"used_percentage": 46.0, "resets_at": 90000}});
    }
    v
}

#[test]
fn statusline_sets_exact_model_and_context() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut u = Usage::default();
    apply_statusline(&mut u, &mut v, &sl(&id, false), 3000);
    assert_eq!((v[0].model.as_deref(), v[0].ctx_pct, v[0].ctx_exact_at), (Some("Opus"), Some(62), Some(3000)));
}

#[test]
fn statusline_updates_account_usage() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut u = Usage::default();
    apply_statusline(&mut u, &mut v, &sl(&id, true), 3000);
    let f = u.five_hour.unwrap();
    assert_eq!((f.pct, f.resets_at, f.at), (45.0, 5000, 3000));
    assert_eq!(u.seven_day.unwrap().pct, 46.0);
}

#[test]
fn statusline_without_rate_limits_keeps_usage() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut u = Usage::default();
    apply_statusline(&mut u, &mut v, &sl(&id, true), 3000);
    let before = u;
    apply_statusline(&mut u, &mut v, &sl(&id, false), 3100);
    assert_eq!(u, before);
}

#[test]
fn transcript_usage_ignored_while_statusline_fresh() {
    let mut v = run(2);
    let id = v[0].id.clone();
    apply_statusline(&mut Usage::default(), &mut v, &sl(&id, false), 3000);
    v[0].updated_at = 3200; // 200 s after the status line
    set_usage(&mut v, &id, "claude-haiku-4-5", 20_000);
    assert_eq!((v[0].model.as_deref(), v[0].ctx_pct), (Some("Opus"), Some(62)));
    v[0].updated_at = 3301;
    set_usage(&mut v, &id, "claude-haiku-4-5", 20_000);
    assert_eq!((v[0].model.as_deref(), v[0].ctx_pct), (Some("haiku-4-5"), Some(10)));
}

#[test]
fn statusline_for_unknown_session_only_updates_usage() {
    let mut v = run(2);
    let mut u = Usage::default();
    apply_statusline(&mut u, &mut v, &sl("nope", true), 3000);
    assert_eq!(v.len(), 1);
    assert!(u.five_hour.is_some() && v[0].ctx_exact_at.is_none());
}

fn evk(id: &str, name: &str, k: &str, v: &str) -> Value {
    serde_json::json!({"session_id": id, "event": name, k: v})
}

#[test]
fn prompt_and_reply_form_exchanges() {
    let mut v = vec![];
    apply(&mut v, &evk("e", "UserPromptSubmit", "prompt", "fix the bug"), 10);
    assert_eq!((v[0].exchanges.len(), v[0].exchanges[0].reply.clone()), (1, None));
    apply(&mut v, &evk("e", "Stop", "last_assistant_message", "Fixed.\n\nSee `a.rs`."), 20);
    let x = &v[0].exchanges[0];
    assert_eq!((x.prompt.as_str(), x.reply.as_deref(), x.at), ("fix the bug", Some("Fixed.\n\nSee `a.rs`."), 10));
}

#[test]
fn exchanges_keep_last_three() {
    let mut v = vec![];
    for i in 0..5 {
        apply(&mut v, &evk("e", "UserPromptSubmit", "prompt", &format!("p{i}")), i);
        apply(&mut v, &evk("e", "Stop", "last_assistant_message", &format!("r{i}")), i);
    }
    let p: Vec<_> = v[0].exchanges.iter().map(|x| x.prompt.as_str()).collect();
    assert_eq!(p, ["p2", "p3", "p4"]);
}

#[test]
fn reply_capped_at_4096_bytes_on_char_boundary() {
    let mut v = vec![];
    apply(&mut v, &evk("e", "UserPromptSubmit", "prompt", "go"), 1);
    apply(&mut v, &evk("e", "Stop", "last_assistant_message", &"é".repeat(3000)), 2); // 6000 bytes
    let r = v[0].exchanges[0].reply.as_deref().unwrap();
    assert!(r.len() <= 4096 && r.len() > 4090 && r.chars().all(|c| c == 'é'));
}

#[test]
fn set_git_reports_branch_change_once_and_derives_issue() {
    let mut v = vec![];
    apply(&mut v, &evk("g", "SessionStart", "cwd", "/a/b"), 1);
    assert!(set_git(&mut v, "g", Some("13-new-session".into()), None, None));
    assert_eq!(v[0].issue.as_ref().map(|r| r.number), Some(13));
    assert!(!set_git(&mut v, "g", Some("13-new-session".into()), None, None), "same branch: no second gh lookup");
    set_git(&mut v, "g", Some("13-new-session".into()), None, Some("/r".into()));
    assert_eq!(v[0].repo.as_deref(), Some("/r"));
    assert!(set_git(&mut v, "g", Some("main".into()), None, None));
    assert!(v[0].issue.is_none() && v[0].pr.is_none());
    assert!(!set_git(&mut v, "g", None, None, None) || v[0].branch.is_none());
}

#[test]
fn refs_from_gh_apply_only_to_the_same_branch() {
    let mut v = vec![];
    apply(&mut v, &evk("g", "SessionStart", "cwd", "/a/b"), 1);
    set_git(&mut v, "g", Some("13-x".into()), None, None);
    let r = Ref { number: 16, url: Some("u".into()), title: Some("t".into()), state: Some("open".into()) };
    set_refs(&mut v, "g", "other", None, Some(r.clone()));
    assert!(v[0].pr.is_none());
    set_refs(&mut v, "g", "13-x", None, Some(r));
    assert_eq!(v[0].pr.as_ref().map(|r| r.number), Some(16));
    assert_eq!(v[0].issue.as_ref().map(|r| r.number), Some(13), "an absent gh issue keeps the branch-derived one");
}

#[test]
fn gh_pr_create_output_sets_pr_ref() {
    let mut v = vec![];
    let e = serde_json::json!({"session_id": "p", "event": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "gh pr create"}, "tool_response": {"stdout": "https://github.com/o/r/pull/22\n"}});
    apply(&mut v, &e, 1);
    let pr = v[0].pr.as_ref().unwrap();
    assert_eq!((pr.number, pr.url.as_deref(), pr.state.as_deref()), (22, Some("https://github.com/o/r/pull/22"), Some("open")));
}

fn fam<'a>(s: &'a Session, label: &str) -> &'a str {
    &s.chips.iter().find(|c| c.label == label).unwrap_or_else(|| panic!("no chip {label}: {:?}", s.chips)).family
}

#[test]
fn chip_families() {
    let mut v = vec![];
    apply(&mut v, &serde_json::json!({"session_id": "f", "event": "PostToolUseFailure", "tool_name": "Bash", "tool_input": {"command": "cargo test"}}), 1);
    apply(&mut v, &serde_json::json!({"session_id": "f", "event": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "/a/b.rs"}}), 2);
    set_git(&mut v, "f", Some("main".into()), None, None);
    let s = &v[0];
    assert_eq!((fam(s, "Tests fail"), fam(s, "main"), fam(s, "1 file")), ("status", "info", "info"));
    let mut v = vec![];
    apply(&mut v, &serde_json::json!({"session_id": "f", "event": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": []}, "request_id": "r"}), 1);
    assert_eq!(fam(&v[0], "Choice"), "need");
    // waiting for the next prompt is a status, never a need
    let mut v = vec![];
    apply(&mut v, &serde_json::json!({"session_id": "f", "event": "Notification", "notification_type": "idle_prompt"}), 1);
    assert!(v[0].need().is_none());
    assert_eq!(fam(&v[0], "Waiting"), "status");
}

#[test]
fn stale_statusline_yields_to_transcript_and_marks_it_estimated() {
    let mut v = run(2);
    let id = v[0].id.clone();
    apply_statusline(&mut Usage::default(), &mut v, &sl(&id, false), 3000);
    v[0].updated_at = 3301;
    set_usage(&mut v, &id, "claude-haiku-4-5", 20_000);
    assert_eq!(v[0].ctx_exact_at, None);
}

#[test]
fn statusline_window_size_drives_the_fallback_percentage() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut e = sl(&id, false);
    e["context_window"]["context_window_size"] = serde_json::json!(1_000_000);
    apply_statusline(&mut Usage::default(), &mut v, &e, 3000);
    v[0].updated_at = 3301;
    set_usage(&mut v, &id, "claude-opus-4-7", 150_000); // no "1m" in the id, under 200k: window still 1M
    assert_eq!(v[0].ctx_pct, Some(15));
}

// Real payload shape, checked on Claude Code 2.1.327.
fn suggestion() -> Value {
    serde_json::json!([{"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "rtk git *"}], "behavior": "allow", "destination": "localSettings"}])
}

#[test]
fn always_rule_only_for_plain_allow_rules() {
    assert_eq!(always_rule(&suggestion()).as_deref(), Some("Bash(rtk git *)"));
    assert_eq!(always_rule(&serde_json::json!([{"type": "addRules", "rules": [{"toolName": "WebFetch"}], "behavior": "allow"}])).as_deref(), Some("WebFetch"));
    for bad in [serde_json::json!([]), serde_json::json!("x"), serde_json::json!([{"type": "setMode", "mode": "acceptEdits"}]),
        serde_json::json!([{"type": "addRules", "rules": [{"toolName": "Bash"}], "behavior": "deny"}]),
        serde_json::json!([{"type": "addRules", "rules": [], "behavior": "allow"}])] {
        assert_eq!(always_rule(&bad), None, "{bad}");
    }
}

#[test]
fn always_is_offered_for_plain_permissions_never_for_risky() {
    let mut v = vec![];
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"tool_input": {"command": "git status"}, "permission_suggestions": suggestion()})), 1);
    assert_eq!(v[0].pending.as_ref().unwrap().rule.as_deref(), Some("Bash(rtk git *)"));
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"tool_input": {"command": "rm -rf /x"}, "permission_suggestions": suggestion()})), 2);
    assert_eq!(v[0].pending.as_ref().unwrap().rule, None);
    apply(&mut v, &perm("PermissionRequest", serde_json::json!({"tool_input": {"command": "ls"}})), 3);
    assert_eq!(v[0].pending.as_ref().unwrap().rule, None);
}

#[test]
fn broadcast_reaches_tmux_sessions_at_their_prompt_only() {
    let mut v = run(3); // mid-turn
    v[0].tmux_pane = Some("%1".into());
    assert!(!v[0].takes_broadcast(), "working: a native dialog may be up");
    let id = v[0].id.clone();
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}), 4);
    assert!(!v[0].takes_broadcast(), "a dialog would get the keys");
    clear_pending(&mut v, &id); // timeout or "terminal": the dialog is still up in the terminal
    assert!(!v[0].takes_broadcast());
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "Stop", "last_assistant_message": "Done."}), 3000);
    assert!(v[0].takes_broadcast(), "at its prompt");
    v[0].tmux_pane = None;
    assert!(!v[0].takes_broadcast(), "not in tmux");
}

#[test]
fn reply_only_when_session_is_not_busy() {
    let mut v = run(3); // mid-turn
    assert!(!v[0].can_reply());
    let id = v[0].id.clone();
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "Stop", "last_assistant_message": "Want me to continue?"}), 3000);
    assert!(v[0].question.is_some() && v[0].can_reply());
    apply(&mut v, &serde_json::json!({"session_id": id, "event": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}), 3001);
    assert!(!v[0].can_reply());
}

#[test]
fn recent_is_newest_first_deduped_and_capped() {
    let mut l = vec![];
    for i in 0..RECENT_KEEP + 5 {
        push_recent(&mut l, Session::new(&format!("s{i}"), 0), 100 + i as u64);
    }
    assert_eq!(l.len(), RECENT_KEEP);
    assert_eq!((l[0].id.clone(), l[0].ended_at), (format!("s{}", RECENT_KEEP + 4), Some(100 + RECENT_KEEP as u64 + 4)));
    // ended again (resumed, then closed): moves to the front, no duplicate
    push_recent(&mut l, Session::new("s10", 0), 999);
    assert_eq!((l.len(), l[0].id.as_str(), l.iter().filter(|x| x.id == "s10").count()), (RECENT_KEEP, "s10", 1));
    assert!(!l.iter().any(|x| x.id == "s0"));
}

#[test]
fn recent_roundtrips_through_json() {
    let mut l = vec![];
    push_recent(&mut l, Session::new("abc", 5), 50);
    let back: Vec<Session> = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!((back[0].id.as_str(), back[0].ended_at), ("abc", Some(50)));
}

#[test]
fn subagent_report_comes_from_its_handback_tool() {
    // 2.1.327: SubagentStop has no last_assistant_message; the report is the SubagentHandback tool's `message`.
    let mut v = vec![];
    apply(&mut v, &start("a1", "general-purpose"), 100);
    let input = serde_json::json!({"agent_type": "general-purpose", "tool_name": "SubagentHandback", "tool_input": {"message": "ligne un\nligne deux"}});
    apply(&mut v, &sub_ev("PreToolUse", "a1", input), 105);
    apply(&mut v, &sub_ev("SubagentStop", "a1", serde_json::json!({"agent_type": "general-purpose"})), 110);
    assert_eq!((v[0].subs[0].result.as_str(), v[0].subs[0].ended_at), ("ligne un\nligne deux", Some(110)));
}

#[test]
fn version_compare_and_parse() {
    use huddle_core::{newer_than_checked, tail_version};
    assert!(newer_than_checked("2.1.360") && newer_than_checked("2.2.0"));
    assert!(!newer_than_checked("2.1.355") && !newer_than_checked("2.1.40") && !newer_than_checked("junk"));
    let t = "cut off\n{\"type\":\"user\",\"version\":\"2.1.330\"}\n{\"type\":\"summary\"}\n";
    assert_eq!(tail_version(t).as_deref(), Some("2.1.330"));
    assert_eq!(tail_version("{}"), None);
    let sl: serde_json::Value = serde_json::from_str(r#"{"event":"StatusLine","version":"2.2.0"}"#).unwrap();
    assert!(newer_than_checked(sl["version"].as_str().unwrap()));
}

fn stop_with(msg: &str) -> Session {
    let mut v = vec![];
    for (i, e) in [serde_json::json!({"session_id": "t", "event": "UserPromptSubmit", "prompt": "go"}), serde_json::json!({"session_id": "t", "event": "Stop", "last_assistant_message": msg})].iter().enumerate() {
        apply(&mut v, e, i as u64);
    }
    v.remove(0)
}

#[test]
fn huddle_todo_block_tags_the_card_until_next_prompt() {
    let s = stop_with("Done.\n<huddle-todo>\n- check the login page\n- [ ] run `make`\n- [x]  restart  \n</huddle-todo>");
    assert_eq!(s.todo, ["check the login page", "run `make`", "restart"]);
    assert_eq!((s.subtitle.as_str(), s.chips[0].label.as_str(), s.chips[0].family.as_str()), ("check the login page", "For you · 3", "need"));
    assert!(s.need_key().is_some());
    let mut v = vec![s];
    apply(&mut v, &serde_json::json!({"session_id": "t", "event": "UserPromptSubmit", "prompt": "ok"}), 5);
    assert!(v[0].todo.is_empty() && v[0].need().is_none());
}

#[test]
fn huddle_todo_parser_cases() {
    // last of several, text after the block, wins over a trailing question
    let s = stop_with("<huddle-todo>\n- old\n</huddle-todo>\nmore\n<huddle-todo>\n- new\n</huddle-todo>\nAnything else?");
    assert_eq!((s.todo.as_slice(), s.subtitle.as_str(), s.chips[0].label.as_str()), (&["new".to_string()][..], "new", "For you · 1"));
    assert!(s.question.is_some());
    // tags anywhere: inline, mid-sentence, items without a dash
    for (m, want) in [("<huddle-todo>- x</huddle-todo>", vec!["x"]), ("Please: <huddle-todo>- a\n- b</huddle-todo> thanks", vec!["a", "b"]), ("<huddle-todo>\nprose\n</huddle-todo>", vec!["prose"])] {
        assert_eq!(stop_with(m).todo, want, "{m}");
    }
    // nothing changes: inside a code fence, `inline` mention, empty, unclosed, no block, last block empty
    for m in ["```\n<huddle-todo>\n- x\n</huddle-todo>\n```", "end with a `<huddle-todo>- x</huddle-todo>` block", "<huddle-todo>\n</huddle-todo>", "<huddle-todo>\n- x\n", "plain", "<huddle-todo>\n- old\n</huddle-todo>\n<huddle-todo>\n</huddle-todo>"] {
        let s = stop_with(m);
        assert!(s.todo.is_empty() && s.need().is_none() && s.subtitle == "Done", "{m}");
    }
    // a fenced block does not hide a real one; caps on count and length
    let long = "z".repeat(300);
    let many: String = (0..20).map(|i| format!("- i{i}\n")).collect();
    let s = stop_with(&format!("```\n<huddle-todo>\n- fake\n</huddle-todo>\n```\n<huddle-todo>\n- {long}\n{many}</huddle-todo>"));
    assert_eq!((s.todo.len(), s.todo[0].chars().count()), (8, 121));
}

#[test]
fn steps_keep_each_call_and_its_output() {
    let mut v = vec![];
    let ev = |e: &str, id: &str, tool: &str, extra: Value| {
        let mut j = serde_json::json!({"session_id": "s", "event": e, "tool_use_id": id, "tool_name": tool, "tool_input": {"command": "cargo\n  test", "file_path": "/a/lib.rs", "description": "Run tests"}});
        j.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        j
    };
    apply(&mut v, &serde_json::json!({"session_id": "s", "event": "UserPromptSubmit", "prompt": "go"}), 1);
    // Two tools in parallel; the second finishes first.
    apply(&mut v, &ev("PreToolUse", "t1", "Bash", serde_json::json!({})), 2);
    assert_eq!(v[0].subtitle, "Run tests");
    apply(&mut v, &ev("PreToolUse", "t2", "Read", serde_json::json!({})), 2);
    assert_eq!((v[0].steps[0].arg.as_str(), v[0].steps[0].desc.as_str()), ("cargo test", "Run tests"));
    assert_eq!(v[0].steps[0].ok, None);
    assert_eq!(v[0].subtitle, "Reading lib.rs");
    apply(&mut v, &ev("PostToolUse", "t2", "Read", serde_json::json!({"tool_response": {"file": {"content": "a\nb\n"}}})), 3);
    assert_eq!((v[0].steps[0].ok, v[0].steps[1].ok, v[0].steps[1].arg.as_str()), (None, Some(true), "lib.rs"));
    assert_eq!(v[0].steps[1].out, ["2 lines"]);
    let err: String = (1..=25).map(|i| format!("{i}\n")).collect();
    apply(&mut v, &ev("PostToolUseFailure", "t1", "Bash", serde_json::json!({"error": err})), 4);
    assert_eq!((v[0].steps[0].ok, v[0].steps[0].end, v[0].steps[0].out.len(), v[0].steps[0].out[0].as_str()), (Some(false), Some(4), STEP_LINES, "6"));
    // TodoWrite is not a step; the next prompt starts a fresh list.
    apply(&mut v, &ev("PreToolUse", "t3", "TodoWrite", serde_json::json!({})), 5);
    assert_eq!(v[0].steps.len(), 2);
    apply(&mut v, &serde_json::json!({"session_id": "s", "event": "UserPromptSubmit", "prompt": "again"}), 6);
    assert!(v[0].steps.is_empty());
}

#[test]
fn queued_message_waits_for_a_plain_prompt() {
    let mut v = run(2); // working, in tmux
    assert!(v[0].can_queue());
    v[0].enqueue("first".into()).unwrap();
    v[0].enqueue("second".into()).unwrap();
    assert_eq!(v[0].next_queued(2000), None); // mid-turn
    let id = v[0].id.clone();
    let ev = |name: &str, k: &str, t: &str| serde_json::json!({"session_id": id, "event": name, k: t});
    apply(&mut v, &ev("Stop", "last_assistant_message", "Which colour do you want?"), 2001);
    assert!(v[0].question.is_some());
    let marked = v[0].clone().next_queued(2002);
    assert_eq!(marked, Some(format!("{NOT_AN_ANSWER}first"))); // sent, but not as the answer
    let mut slash = v[0].clone();
    slash.queued[0] = "/compact".into();
    assert_eq!(slash.next_queued(2002).as_deref(), Some("/compact"));
    apply(&mut v, &ev("UserPromptSubmit", "prompt", "blue"), 2003);
    apply(&mut v, &ev("Stop", "last_assistant_message", format!("{}\n\nShall I skip it?\n\n💡 [history] A fact.\n   Source: https://x.y", "long ".repeat(EXCHANGE_CAP)).as_str()), 2003);
    assert!(v[0].question.is_none()); // the footer hides it from the card
    assert_eq!(v[0].clone().next_queued(2003), Some(format!("{NOT_AN_ANSWER}first")));
    apply(&mut v, &ev("UserPromptSubmit", "prompt", "yes"), 2003);
    apply(&mut v, &ev("Stop", "last_assistant_message", "All done.\n\n💡 [did you know] Did you know that x?\n   Source: https://x.y"), 2004);
    assert!(!v[0].can_queue());
    assert_eq!(v[0].next_queued(2005).as_deref(), Some("first"));
    assert_eq!(v[0].next_queued(2006), None); // "first" is on its way
    apply(&mut v, &ev("UserPromptSubmit", "prompt", "first"), 2007);
    assert_eq!(v[0].next_queued(2008), None);
    apply(&mut v, &ev("Stop", "last_assistant_message", "All done."), 2009);
    let idle = serde_json::json!({"session_id": id, "event": "Notification", "notification_type": "idle_prompt"});
    apply(&mut v, &idle, 2009);
    assert_eq!((v[0].state, v[0].alert.is_some()), (State::Idle, true)); // a minute idle is still a plain prompt
    assert_eq!(v[0].next_queued(2010).as_deref(), Some("second"));
    v[0].state = State::Error;
    assert!(!v[0].can_queue());
}

#[test]
fn queue_survives_a_restart_and_is_capped() {
    let mut v = run(2);
    for i in 0..QUEUE_MAX {
        v[0].enqueue(i.to_string()).unwrap();
    }
    assert!(v[0].enqueue("one more".into()).is_err());
    let back: Vec<Session> = serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
    assert_eq!(back[0].queued.len(), QUEUE_MAX);
}

#[test]
fn a_new_session_greets_until_its_first_message() {
    let mut v = vec![];
    apply(&mut v, &ev_s("n", "SessionStart", serde_json::json!({})), 1);
    let hello = v[0].subtitle.clone();
    assert!(!hello.is_empty() && hello != "Idle");
    apply(&mut v, &ev_s("n", "SessionStart", serde_json::json!({})), 2);
    assert_eq!(v[0].subtitle, hello, "the same line for the same session");
    apply(&mut v, &ev_s("n", "UserPromptSubmit", serde_json::json!({"prompt": "go"})), 3);
    assert_ne!(v[0].subtitle, hello);
}

/// Real Codex 0.179 session (scrubbed): allowed and denied PermissionRequest, then a turn stopped with Esc.
#[test]
fn codex_recap_keeps_the_handoff_and_does_not_repeat_an_old_reply() {
    let done = huddle_core::summarize::codex_recap(&codex_run(8)[0]).unwrap();
    assert!(done.contains("allowed.txt") && done.contains("For you") && !done.contains("<huddle-todo>"));
    let interrupted = huddle_core::summarize::codex_recap(&codex_run(11)[0]).unwrap();
    assert!(interrupted.contains("sleep 60") && !interrupted.contains("allowed.txt"));
}

#[test]
fn codex_context_uses_last_turn_even_with_a_truncated_tail() {
    let tail = r#"truncated
{"type":"event_msg","payload":{"type":"token_count","info":{"model_context_window":4000,"last_token_usage":{"total_tokens":1000},"total_token_usage":{"total_tokens":9000}}}}
{"type":"event_msg","payload":{"type":"token_count","info":null}}"#;
    use huddle_core::usage::codex_context;
    assert_eq!(codex_context(tail), Some((25, 4000)));
    assert_eq!(codex_context(&tail.replace("4000", "0")), None);
    assert_eq!(codex_context(&tail.replace("last_token_usage", "other")), None);
    assert_eq!(codex_context(&format!("{tail}\n{{\"type\":\"compacted\"}}")), None);
}

#[test]
fn codex_interrupt_keeps_only_this_turn_and_preserves_launch_directory() {
    let mut v = codex_run(10);
    let id = v[0].id.clone();
    let tail = r#"{"type":"turn_context","payload":{"turn_id":"old"}}
{"type":"event_msg","payload":{"type":"agent_message","message":"old answer"}}
{"type":"event_msg","payload":{"type":"task_started","turn_id":"new"}}
{"type":"event_msg","payload":{"type":"agent_message","message":"partial"}}"#;
    let output = r#"{"type":"turn_context","payload":{"turn_id":"new"}}
{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"visible"}]}}"#;
    assert_eq!(huddle_core::story::codex_partial(output, "new").as_deref(), Some("visible"));
    let partial = huddle_core::story::codex_partial(tail, "new");
    assert_eq!(partial.as_deref(), Some("partial"));
    assert_eq!(huddle_core::story::codex_partial(tail, "other"), None);
    apply(&mut v, &serde_json::json!({"session_id":id,"event":"Interrupt","agent":"codex","cwd":"/moved","last_assistant_message":partial}), 1100);
    let recap = huddle_core::summarize::codex_recap(&v[0]).unwrap();
    assert!(recap.contains("partial") && recap.contains("Interrupted"));
    apply(&mut v, &serde_json::json!({"session_id":id,"event":"UserPromptSubmit","prompt":"next"}), 1101);
    let s = &v[0];
    assert_eq!(s.exchanges[1].reply.as_deref(), Some("partial"));
    assert!(s.exchanges[2].reply.is_none());
    let mut resumed = codex_run(1).remove(0);
    resumed.tmux_pane = Some("%42".into());
    resumed.restore_codex(s);
    assert_eq!(resumed.exchanges, s.exchanges);
    assert_eq!(resumed.tmux_pane.as_deref(), Some("%42"));
    let args = huddle_core::launch::argv(s.agent.as_deref().unwrap(), "a", s.start_cwd.as_deref().unwrap(), "", "", Some(&id));
    assert_eq!(&args[5..], ["/home/u/proj", "codex", "resume", "--no-daemon", "--", &id]);
}

fn codex_run(n: usize) -> Vec<Session> {
    let mut v = vec![];
    for (i, l) in include_str!("../../tests/fixtures/codex.ndjson").lines().take(n).enumerate() {
        apply(&mut v, &serde_json::from_str(l).unwrap(), 1000 + i as u64);
    }
    v
}

#[test]
fn codex_session_is_tagged_and_follows_hooks() {
    let v = codex_run(2);
    assert_eq!((v.len(), v[0].agent.as_deref(), v[0].state.clone()), (1, Some("codex"), State::Working));
    assert_eq!((v[0].tmux_pane.as_deref(), v[0].ppid), (Some("%3"), Some(4242)));
    let v = codex_run(4);
    let p = v[0].pending.as_ref().unwrap();
    assert_eq!((p.tool.as_str(), p.detail.as_str(), v[0].state.clone()), ("Bash", "touch allowed.txt", State::Waiting));
    assert!(codex_run(5)[0].pending.is_none());
    assert_eq!(codex_run(8)[0].state, State::Done);
    assert_eq!(codex_run(10)[0].state, State::Working);
    // Esc in the Codex TUI fires Interrupt, not Stop
    assert_eq!(codex_run(11)[0].state, State::Done);
}

#[test]
fn close_fresh_codex_before_its_first_hook() {
    let mut cards = vec![];
    add_placeholder(&mut cards, "app-2", "/app", "%12", Some("codex"), 10);
    assert!(cards[0].ppid.is_none());
    for command in ["codex --no-daemon", "codex --no-daemon --model test", "codex resume --no-daemon -- abc"] {
        let mut calls = vec![];
        let closed = act::close_codex_launcher(&cards[0], |args| {
            calls.push(args.join(" "));
            Ok(format!("%12\tapp-2\t{command}"))
        });
        assert_eq!(closed, Ok(true));
        assert_eq!(calls, [
            "display-message -p -t %12 #{pane_id}\t#{session_name}\t#{pane_start_command}",
            "set-option -t %12 detach-on-destroy off",
            "kill-pane -t %12",
        ]);
    }
    let failure = act::close_codex_launcher(&cards[0], |args| match args[0] {
        "kill-pane" => Err("close failed".into()),
        _ => Ok("%12\tapp-2\tcodex --no-daemon".into()),
    });
    assert_eq!(failure, Err("close failed".into()));
}

#[test]
fn fresh_codex_close_rejects_reused_panes_and_skips_real_sessions() {
    let mut cards = vec![];
    add_placeholder(&mut cards, "app", "/app", "%3", Some("codex"), 10);
    for info in ["", "%4\tapp\tcodex --no-daemon", "%3\tother\tcodex --no-daemon", "%3\tapp\tfish", "%3\tapp\tsh -c codex --no-daemon"] {
        assert!(act::close_codex_launcher(&cards[0], |args| {
            assert_eq!(args[0], "display-message");
            Ok(info.into())
        }).is_err());
    }
    apply(&mut cards, &serde_json::json!({"event":"UserPromptSubmit","session_id":"real","tmux_pane":"%3","agent":"codex","prompt":"hello"}), 11);
    assert_eq!(cards[0].id, "real");
    assert_eq!(act::close_codex_launcher(&cards[0], |_| panic!("unexpected tmux call")), Ok(false));
    add_placeholder(&mut cards, "other", "/other", "%4", Some("claude"), 12);
    assert_eq!(act::close_codex_launcher(&cards[1], |_| panic!("unexpected tmux call")), Ok(false));
    assert_eq!(act::close_how(None, "1 1"), act::CloseHow::Refuse);
}

#[test]
fn codex_trust_tracks_the_terminal_without_changing_mascot() {
    let mut v = vec![];
    add_placeholder(&mut v, "proj", "/tmp/proj", "%7", Some("codex"), 100);
    let mascot = v[0].mascot_id.clone();
    assert!(v[0].need().is_none() && v[0].state == State::Idle);
    assert!(!sync_codex_trust(&mut v[0], false));
    assert!(sync_codex_trust(&mut v[0], true));
    assert!(!sync_codex_trust(&mut v[0], true));
    assert_eq!((v[0].agent.as_deref(), v[0].pending.as_ref().map(|p| p.tool.as_str())), (Some("codex"), Some("Trust folder")));
    // answered: no "trust this folder?" left while Codex waits for its first prompt
    assert!(sync_codex_trust(&mut v[0], false));
    assert_eq!(v[0].mascot_id, mascot);
    apply(&mut v, &serde_json::json!({"event":"SessionStart","agent":"codex","session_id":"real","tmux_pane":"%7"}), 101);
    assert!(!sync_codex_trust(&mut v[0], true));
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].mascot_id, mascot);
    assert!(v[0].alert.is_none() && v[0].state == State::Idle && v[0].chips.iter().all(|c| c.family != "need"));
}

#[test]
fn codex_first_prompt_keeps_the_launch_mascot_and_uses_the_real_id() {
    let mut v = vec![];
    add_placeholder(&mut v, "proj", "/tmp/proj", "%7", Some("codex"), 100);
    add_placeholder(&mut v, "proj-2", "/tmp/proj", "%8", Some("codex"), 100);
    let mascot = v[0].mascot_id.clone().unwrap();
    assert!(sync_codex_trust(&mut v[0], true));
    clear_pending(&mut v, "new:proj");
    for event in ["UserPromptSubmit", "PreToolUse"] {
        apply(&mut v, &serde_json::json!({"event":event,"session_id":"real","tmux_pane":"%7","agent":"codex","prompt":"hello"}), 101);
    }
    add_placeholder(&mut v, "proj", "/tmp/proj", "%7", Some("codex"), 102);
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].id, "real");
    assert_eq!(v[0].mascot_id.as_ref(), Some(&mascot));
    assert!(v[0].pending.is_none() && v[0].alert.is_none());
    assert_eq!(v[1].id, "new:proj-2");
}

#[test]
fn codex_tail_sets_codex_limits_only() {
    let mut u = Usage::default();
    let tail = r#"cut line {"
{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":40.0,"window_minutes":300,"resets_at":100}}}}
{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":3.0,"window_minutes":300,"resets_at":5000},"secondary":{"used_percent":1.0,"window_minutes":10080,"resets_at":9000}}}}
{"type":"response_item","payload":{"type":"message"}}"#;
    apply_codex_tail(&mut u, tail, 7);
    let (h, w) = (u.codex_five_hour.unwrap(), u.codex_seven_day.unwrap());
    assert_eq!((h.pct, h.resets_at, h.at, w.pct, w.resets_at), (3.0, 5000, 7, 1.0, 9000));
    assert!(u.five_hour.is_none() && u.seven_day.is_none());
    apply_codex_tail(&mut u, "no token_count here", 8);
    assert_eq!(u.codex_five_hour.unwrap().at, 7);
}

#[test]
fn drafts_keep_text_and_drop_empty() {
    let mut s = Session::new("a", 0);
    s.set_draft("reply", "hi".into());
    s.set_draft("answer", "x".into());
    s.set_draft("answer", String::new());
    assert_eq!(s.drafts.len(), 1);
    assert_eq!(s.drafts["reply"], "hi");
    let back: Session = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back.drafts["reply"], "hi");
}

/// Claude Code 2.1.355 with `autoCompactWindow` 200000 on a 1M model: 26 % of 200k, not 5 % of 1M.
#[test]
fn fallback_percentage_keeps_the_status_line_scale() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut e = sl(&id, false);
    e["context_window"] = serde_json::json!({"total_input_tokens": 52_000, "context_window_size": 1_000_000, "used_percentage": 26});
    apply_statusline(&mut Usage::default(), &mut v, &e, 3000);
    e["context_window"] = serde_json::json!({"total_input_tokens": 210_000, "context_window_size": 1_000_000, "used_percentage": 100});
    apply_statusline(&mut Usage::default(), &mut v, &e, 3000); // full: says nothing about the window
    let mut hook = evk(&id, "PreToolUse", "tool_name", "Bash");
    hook["context_window"] = serde_json::json!({"context_window_size": 1_000_000});
    apply(&mut v, &hook, 3001); // the hook's full window must not replace it
    v[0].updated_at = 3301;
    set_usage(&mut v, &id, "claude-opus-5-6", 100_000);
    assert_eq!(v[0].ctx_pct, Some(50));
    apply(&mut v, &evk(&id, "PostModelSwitch", "to_model", "claude-haiku-5-5"), 3302);
    apply(&mut v, &hook, 3303);
    assert_eq!(v[0].ctx_window, Some(1_000_000));
}

#[test]
fn effort_comes_from_status_line_and_hooks_but_not_subagents() {
    let mut v = run(2);
    let id = v[0].id.clone();
    let mut e = sl(&id, false);
    e["effort"] = serde_json::json!({"level": "low"});
    apply_statusline(&mut Usage::default(), &mut v, &e, 3000);
    assert_eq!(v[0].effort.as_deref(), Some("low"));
    let mut hook = evk(&id, "PreToolUse", "tool_name", "Bash");
    hook["effort"] = serde_json::json!({"level": "max"});
    let mut sub = hook.clone();
    (sub["agent_id"], sub["effort"]["level"]) = ("a1".into(), "medium".into());
    apply(&mut v, &hook, 3001);
    apply(&mut v, &sub, 3002);
    apply(&mut v, &evk(&id, "Stop", "last_assistant_message", "ok"), 3003); // absent: kept
    assert_eq!(v[0].effort.as_deref(), Some("max"));
}

#[test]
fn ci_must_go_red() {
    panic!("temporary");
}
