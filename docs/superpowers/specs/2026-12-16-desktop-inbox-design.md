# Desktop web page: inbox, story and polish (#160)

Status: approved on 2026-12-16, from a clickable mock.

## Why

The web page on a computer (900 px and wider) is the phone page stretched. The main pain is following the work of several agents: the list does not say what each one did, requests show twice, and the detail hides the prompt and the changes in folds.

## Goals

- See what every agent is doing or has just said without opening it.
- See what is new since the last look.
- Answer requests in one place, one after the other.
- Read how a piece of work got to where it is, hours later.

Non-goals: the phone page, the desktop widget, an AI summary of the work, a third column (the work panel was not chosen).
It fails if the page ever moves away from something the user is reading or typing.

## Approaches

1. **Inbox on desktop only** (chosen): compact rows on the left, everything else on the right.
2. Keep cards and only restyle them: smaller, but requests still show twice and push other agents off screen.
3. Inbox plus a work column: shows the most, but takes width from the conversation. Can be added later.

## Design

### List
- One group per project, in a steady order. Agents that need you stay in their place, also in a folded group (changed on 2026-12-16 after use: a group on top was too much).
- A row has two lines: name, task, state and age; then what matters now. Working: the current step. Done: the first line of its last reply. Needs you: the kind of request. The PR and CI status stays on the row.
- A dot and bold name mark a reply not opened yet. Remembered in this browser. On the first visit everything counts as read.
- No answer buttons in the list.

### Detail
- One header line with a small mascot, name, task, issue and PR. The large mascot goes away on desktop.
- The story takes the place of the reply bubble, "What it did", Steps and History (below).
- The last reply has a tint and border from the lightened accent and a "Last reply" label, so it is found at first sight.
- Changes starts folded (changed on 2026-12-16 after use: too many lines). A file clicked in the story opens it at that file.
- A plan shows rendered and in full, with Approve and Keep planning always visible under it. Files still open in the reader.
- Text is at most 900 px wide.

### Story
- **Stage line**, always visible: issue, plan, code, tests, PR, CI, merge. Only stages that happened or are happening show, plus Merge once a PR exists. Tests loses its tick when code changed after the last run. A click opens the chapter and marks the step. No line for work that has none of these.
- **Chapters**, one per message, oldest first, the last one open. The two before it stay in view; older ones sit together in one History fold, closed at first. A folded one shows the message and the first line of the reply.
- A chapter lists what the agent looked at, changed, ran, checked, decided and delivered, then its reply. Steps of the same kind between two checks share one line; a click shows them one by one. Failed tests stay visible.
- Everything is derived by fixed rules from hook events, never guessed: "Tests failed", not why.
- The daemon keeps the last 20 turns of a session, without tool output, in `story/<session>.json` in the state folder. They are not part of the session broadcast: the page asks for the open agent only. Files untouched for 30 days are deleted.

### Flow
- The page opens on the oldest request, else on the agent with the latest activity. A link from a notification still wins.
- After an answer sent from here, the page waits 0.7 s and opens the next request. With none left, it stays on the same agent.
- It never moves by itself in any other case, nor while a reply is being typed.
- The Needs you button and `f` open the oldest request. `s` goes to the next one. The separate Needs you mode and the header pill go away on desktop.
- `1`-`9` pick an option when the open agent asks a question, else open that row. Risky commands still need two presses.

### Polish
- The 44 px controls and 16 px fields apply to touch screens only.
- Usage bars move into the sidebar; they hide when it is compact.
- Forms (New session, Tell all agents) are at most 640 px wide.
- Reply grows up to 8 lines: Enter sends, Shift+Enter adds a line. On touch, Enter keeps its present behaviour.
- `?` lists the keys that work in the browser.

## Constraints and left to the builder

- Phone and widget must look and behave the same.
- A reply with line breaks is pasted into the terminal in one piece (bracketed paste); other control characters stay refused, as an escape could end the paste.
- The rules for the next request, the unread mark and the row's second line are pure functions with tests.
- Needs the reader branch (#150) and PRs #157 and #159, which are not merged yet.
