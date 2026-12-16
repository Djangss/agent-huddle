# Desktop web page: inbox and polish

Status: waiting for approval.

## Why

The web page on a computer (900 px and wider) is the phone page stretched. The main pain is following the work of several agents: the list does not say what each one did, requests show twice, and the detail hides the prompt and the changes in folds.

## Goals

- See what every agent is doing or has just said without opening it.
- See what is new since the last look.
- Answer requests in one place, one after the other.

Non-goals: the phone page, the desktop widget, new daemon commands, a third column (the work panel was not chosen).
It fails if the page ever moves away from something the user is reading or typing.

## Approaches

1. **Inbox on desktop only** (chosen): compact rows on the left, everything else on the right. "Needs you" becomes the top group of the list.
2. Keep cards and only restyle them: smaller, but requests still show twice and push other agents off screen.
3. Inbox plus a work column: shows the most, but takes width from the conversation. Can be added later.

## Design

### List
- First group: Needs you, oldest first. Then one group per project, as now. An agent shows once.
- A row has two lines: name, task, state and age; then what matters now. Working: the current step. Done: the first line of its last reply. Needs you: the kind of request. The PR and CI status stays on the row.
- A dot and bold name mark a reply not opened yet. Remembered in this browser. On the first visit everything counts as read.
- No answer buttons in the list.

### Detail
- One header line with a small mascot, name, task, issue and PR. The large mascot goes away on desktop.
- The last prompt shows above the reply. Earlier exchanges stay in History.
- Changes starts open and shows the file list. Each file's diff stays folded.
- A plan shows rendered and in full, with Approve and Keep planning always visible under it. Files still open in the reader.
- Text is at most 900 px wide.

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

- Frontend only, with existing session data. Phone and widget must look and behave the same.
- The rules for the next request, the unread mark and the row's second line are pure functions with tests.
- Needs the reader branch (#150) and PRs #157 and #159, which are not merged yet.
