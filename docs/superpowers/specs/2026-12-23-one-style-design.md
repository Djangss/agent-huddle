# One style for the widget, the phone and the desktop page

## Why

The three surfaces share their components, but each had grown its own look and habits. The same button had two shapes, backgrounds alone used 26 greys, the same key did different things, and going from one view to another could lose your place, your pick or the view you had just asked for. Huddle should feel like one app wherever you open it.

## Goals

- Same colours, buttons, fields, menus, words and keys everywhere.
- A click or a key does what it looks like it will do.
- More agents fit in the default size, with their task readable.
- Lighter to load.

## Non-goals

- One layout. The widget, the phone and the desktop page keep theirs. The second line of the desktop's rows (what the agent does now) stays there.
- New features, new dependencies, a theme editor.

## Must not happen

- Idle CPU goes up, or the window changes size.
- The page moves away from something you are reading or typing.
- A key answers a request you cannot see.

## Approaches considered

1. **Shared names and controls in `app.css`, one commit per decision (chosen).** No new dependency, each decision can be dropped alone, and a test keeps new colours out of the components.
2. **A component library.** Buttons and menus for free, but a second look to fight, more weight, and most of Huddle's parts (cards, mascots, requests) are its own.
3. **The desktop design everywhere.** The calmest of the three, but its rows are too tall for a 440 px widget.

## Design

- **Colours:** five surfaces (`--well`, `--bg`, `--card`, `--lift`, `--btn`), one line colour, three text levels, and names for every meaning. Text in the accent colour, and on it, is adjusted until it reads (4.5:1), whatever accent you pick.
- **Controls:** `.btn`, `.ghost`, `.field`, `.popup`, `.box`, `kbd`. A pill tells you something, a rounded rectangle does something.
- **Clicks:** the name, the mascot, the dot and the branch of an agent open it, in every list.
- **Rows and cards:** two lines, with the task in full where it fits. Nothing is said twice. The usage bars take fewer lines.
- **Views:** a steady header, one height for everything you open, and a choice always closes what would hide it.
- **Places:** the menu and the sidebar list the same places in the same order and mark the open one.
- **Your place:** Back returns to the same spot in the list, and an option picked on a card is still picked in the open agent.
- **Keys:** one handler for every surface. It acts on the agent that looks selected, and never on a hidden one. When the list moves by itself, the keys stay on the same agent.
- **Answers:** a request takes an answer half a second after it appears, moves or is opened. An earlier press was meant for what was there before: it does nothing and says so.
- **Weight:** the terminal (half of all script) loads when you open it, and a mascot scrolled out of sight stands still.

## Changes to earlier decisions

- **Living mascots:** a click on a mascot in a list petted it and did not open the agent. It opens it now. Petting stays in an opened agent.
- **Rows:** a worktree's folder name moved to the hint of the branch icon, as on the desktop page.
- **Esc** in a text field leaves the field first on every surface. In the widget it used to close the agent at once.
- **Digits** on an open question pick an option in the widget too, instead of opening another agent.

Kept on purpose: the coloured edge of rows and cards, the size presets, lime commands in code.

## Tests

`style.test.ts`: text in the accent colour, and text on it, always uses the adjusted colours; no component brings its own hex value. `triage.test.ts`: the half second. `scripts/remote-smoke`: a script of an older build answers 404. Clicks, keys, contrast and scroll position were checked in a browser with throwaway scripts; see "Later".

## Later

- An answer that names its request, so that the daemon can refuse one meant for the request before it. The global Allow and Deny shortcuts need it too: they act on the oldest request, and pressing one twice can answer two.
- One Playwright check in CI for clicks, keys and contrast (a new dev dependency).
- One state for "which view is open" instead of a flag for each view.
- One design for New session, and the same step marks in the widget and on the desktop page.
- One meaning for the accent. It marks requests, the open view, main actions, usage and commands today.
