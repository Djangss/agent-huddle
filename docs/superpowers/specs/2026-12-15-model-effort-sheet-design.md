# Model and effort sheet (PWA)

Issue: #142. Checked on Claude Code 2.1.347, 2026-12-15.

## Why
Switching a session to another model from the phone means typing a slash command. It also silently changes the default for every new session.

## Goals
- Change the model or effort of one running session in one gesture.
- Leave the defaults for new sessions alone.

## Non-goals
Switching while busy, switching all sessions at once, the desktop widget.

## Interface
- The model name in the detail view's footer becomes a button, `Opus 5.5 · medium`, that opens a bottom sheet.
- Model: three buttons (Haiku, Sonnet, Opus). Switches on tap. Fable was planned and dropped: without usage credits `/model fable` opens a billing dialog, which would leave the session stuck.
- Effort: native range input with five stops (low, medium, high, xhigh, max). Switches on release (`change`, not `input`).
- Disabled while the session is busy or waiting on a dialog. No sheet for voice agents or sessions outside tmux.
- On failure the control goes back to its previous value and the sheet shows the error.

## What the check found
A throwaway session, one run unless noted:
1. The running session kept its new model and effort after the defaults were put back, confirmed by the model and effort in the transcript of the next turn.
2. `/model` in a conversation that already has a turn opens a "Switch model?" dialog with "Yes" selected (two runs). Text sent meanwhile goes into the dialog.
3. `/model` saves to `model`. `/effort` saves to `modelSettings.<model id>.effortLevel`, not to a top-level `effortLevel`.
4. Effort is per model: switching from Opus to Sonnet also moved the effort from medium to Sonnet's saved low.
5. In one run on Haiku the session exited at `/effort low`, after a message had been typed into the open dialog. A second run on Haiku (`/effort low`, `high`, `high`) did not reproduce it. Cause unknown.
6. Each command prints its result under the typed line: `Set model to …`, `Set effort level to …`, or `Kept model as …` when the dialog is cancelled.

## Daemon
One command, `set_model(id, model?, effort?)`, with exactly one of the two set:
1. Check the value against the fixed list, and the session with the same `can_reply` rule as Reply.
2. Remember `model` and `modelSettings` from `settings.json`. One switch at a time, under a lock, so two switches cannot save each other's value as the default.
3. Type `/model <name>` or `/effort <level>` with `act::send_text`.
4. For a model, if the pane shows "Switch model?", press Enter. No other dialog is answered.
5. Wait for the settings file to change, then put back only the key that the command wrote (`model`, or that model's entry in `modelSettings`); remove it if it was absent. Write to the symlink's target, atomically, keeping the file mode.
6. If nothing is saved in time: restore nothing and return an error. If the chosen value already was the default, the file may not change: confirm from the pane's "Set model to" or "Set effort level to" line instead.

Current effort comes from the transcript's `effort` field. After a model switch, show that model's saved effort until the next turn.

## Approaches
- **Buttons plus slider (chosen):** models are separate choices, effort is a scale.
- Buttons for both: five effort buttons are tight on a phone.
- Presets: quickest, but not every combination can be picked.

Defaults: "this session only" was chosen over keeping Claude Code's own behaviour, which changes the default for new sessions.

## Risks
- Another session saving settings during the restore could lose its change. The window is the read and rename of one small file.
- Switching makes Claude Code re-read the whole conversation, so the next reply costs more. The sheet says so.
- The dialog and confirmation lines are Claude Code's own text and can change in an upgrade. A mismatch must give an error, never a blind key press.

## Tests
- Allowed names: each known value passes; free text, newlines and unknown names are refused.
- Restore: key present, key absent, other keys changed meanwhile, symlinked file.
- Dialog match: the captured "Switch model?" screen matches; a permission dialog does not.
