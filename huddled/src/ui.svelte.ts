/** What the reader shows: a plan (`text`), or the file at path `title` of session `id`. */
export type Reading = { id: string; title: string; text?: string };

// Shared UI state: size preset (App sets it, Card and Chips read it; the root `data-size` drives the CSS density),
// `dictate` (a dictation tool exists: terminal mics shown) and `rec` (id of the session being recorded).
// `ask` is a triage key for the open question card: n is the option 1-9, 0 sends (seq changes on each press).
// `drop`: files dropped on a session's card, for its Reply field to insert.
// `drafts`: text typed in a session's Reply field but not sent, kept when the field closes (switching sessions) and across reloads (localStorage).
// `checks`: ticked For-you items per session and list, shared by its card and its detail view.
// `term`: the web terminal (remote.terminal); `on` when the PC allows it.
// `attn` is the oldest needs-you session (the others look at its card); `rest` ticks when nothing needs you any more (everyone yawns).
export const ui = $state({ size: "compact", dictate: false, rec: null as string | null, attn: null as string | null, rest: 0, reply: null as string | null,
  hover: null as string | null, ask: { seq: 0, n: 0 }, last: "", sent: null as { id: string; queued: boolean } | null,
  drop: null as { id: string; paths: string[] } | null, checks: {} as Record<string, boolean[]>,
  drafts: (() => { try { return JSON.parse(localStorage.getItem("drafts") ?? "{}"); } catch { return {}; } })() as Record<string, string>,
  draft: null as string | null, // the session whose Reply field holds text: the page must not leave it by itself
  // mascots: the one that just failed or finished (the others glance at it for 1 s), the session whose Reply is being typed in, and the one just given files (seq changes each time)
  glance: null as string | null, typing: null as string | null, fed: { id: "", seq: 0 },
  read: null as Reading | null, // web: the open reader
  // web terminal: shown or not, and a command a Run / Play button wants typed in a new shell
  term: { on: false, open: false, req: null as { cmd: string; go: boolean; id: string | null; tab?: string } | null } });

export function setDraft(id: string, text: string) {
  if ((ui.drafts[id] ?? "") === text) return;
  if (text) ui.drafts[id] = text; else delete ui.drafts[id]; // sent or emptied: no leftover entry
  try { localStorage.setItem("drafts", JSON.stringify(ui.drafts)); } catch {}
}

/** Pointer enters a card: it becomes the `r` target, and an empty Reply field still focused in another card lets go
 *  (otherwise the `r` would be typed into that old field). A field with text keeps its focus. */
export function hoverCard(id: string, card: HTMLElement) {
  ui.hover = id;
  const a = document.activeElement;
  if (a instanceof HTMLInputElement && !a.value && !card.contains(a)) a.blur();
}
