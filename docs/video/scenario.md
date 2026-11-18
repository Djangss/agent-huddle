# Demo video: scenario (draft 2, approved direction)

Goal: show what Agent Huddle has become. It is a companion that watches every Claude Code agent, lets you answer them without leaving your work, and feels alive. Target length: about 55 s, for the GitHub README. The main problem to fix is blur (see "Quality"). The app's own sounds are part of the video. Captions in English, like the README.

Tone: calm and confident. No fast cuts. Each beat holds long enough to read its caption twice.

Format: 1920x1080 (16:9), a dark desktop background, with the widget large and sharp in the frame (see "Quality" at the end).

## Beats

| # | Time | What we see | Caption (title / sub) | Demo data needed |
|---|---|---|---|---|
| 0 | 0-3 s | Title on black: "Agent Huddle". The widget fades in on an empty desktop. | **Every Claude Code agent, at a glance.** | (none) |
| 1 | 3-9 s | Four cards appear one by one. Each mascot wakes up. Working mascots breathe and nod on each tool call; an idle one blinks. | **One companion per agent** / State, task, progress, model, PR | 4 sessions: 2 working, 1 idle, 1 done |
| 2 | 9-15 s | One card turns lime: a permission request. The other mascots turn their eyes toward it. The cursor clicks **Allow**; the mascot gets a heart. | **They look at what needs you** / Approve without switching | `Bash npm test` request |
| 3 | 15-21 s | A risky command (`rm -rf dist`): the first click arms, the second confirms. Then **Allow always** on a recurring command. | **Risky? Confirm twice** / Or allow it for good | risky + suggestion |
| 4 | 21-27 s | An `AskUserQuestion` card: the question, a separator, the options. Pick one, Send. Then a free-text reply to a session that ended its turn with a question. | **Answer in place** / Pick an option or just reply | question + Stop with "?" |
| 5 | 27-37 s | Open a detail (Wide size, so the rail of mascots stays on the left). A big mascot, its speech bubble with the last reply (markdown: a list, some code), and the progress ring. | **Open any agent** / It tells you where it is | session with todos + markdown reply |
| 6 | 37-45 s | Two subagent rows run under the bubble. One finishes and hops; a click shows its full report in the bubble, and a second click goes back. | **Its helpers too** / Every subagent and its full report | 2 subagents, one finishing |
| 7 | 45-51 s | Back to the list. "Summarize all": the digest lists each agent in two lines. Then Recent, where an ended session gets **Resume**. | **Catch up in seconds** / Summaries, recent sessions, resume | canned digest + recent |
| 8 | 51-57 s | The last working agent finishes: done hop, and the whole group yawns together. | **Nothing needs you** / Go do something else | all sessions done |
| 9 | 57-65 s | ⋯ → Settings: switch size Compact → Wide → Huge (the widget grows), sound volume, accent color (the lime turns blue, then back). | **Make it yours** / Sizes, sounds, colors, timeouts | (none) |
| 11 | 70-75 s | End card: the mascots in a row, waving. | **Agent Huddle** / github.com/Djangss/agent-huddle | (none) |

## Cuts for the ~55 s README cut
- Beat 3 (risky double click, Allow always) merges into beat 2, or goes if time is short.
- Game mode is dropped (KDE only).
- Tighten the holds so the whole thing lands at ~55 s; timings in the table are from draft 1.

## Sound
- The widget plays its real sounds (the bundled thock for attention and done) during the capture, so they land exactly on the events.
- Capture only the widget's sound player audio, not the whole desktop. If per-app capture fails, place the thock in raea at the event times instead.
- README videos start muted on GitHub: sound is a bonus, the video must read without it.

## Optional beats (cut if too long)
- Voice agents: talk and dictate into a session (beat between 7 and 8).
- Petting: click a mascot, it squishes and a heart floats up (could merge into beat 2).
- Stalled face: an agent stuck for 5 min looks unsure.

## Quality: why the current video looks bad (to confirm)
- The capture films a small window (340 px wide) that is then enlarged, so the text is upscaled and blurry.
- The GIF is capped at 5 MB, which crushes the colors.

Direction, to be decided in the tools step:
- Record the widget at a large size (Big or Huge with a 1.5 zoom), so its pixels are native at 1080p.
- Keep the MP4 as the main asset; use the GIF only for the README preview.
