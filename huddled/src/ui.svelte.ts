import { invoke } from "./transport";
import { spliced, type Mic } from "./mic";
import type { Session } from "./types";

/** What the reader shows: a plan (`text`), or the file at path `title` of session `id`. */
export type Reading = { id: string; title: string; text?: string };

// Shared UI state: size preset (App sets it, Card and Chips read it; the root `data-size` drives the CSS density).
// `ask` is a key for the question card of session `id`: n is the option 1-9, 0 sends (seq changes on each press).
// `drop`: files dropped on a session's card, for its Reply field to insert.
// `drafts`: text typed in a session's Reply field but not sent, kept when the field closes (switching sessions); synced with huddled by `setDraft` / `syncDrafts`.
// `checks`: ticked For-you items per session and list, shared by its card and its detail view.
// `term`: the web terminal (remote.terminal); `on` when the PC allows it.
// `attn` is the oldest needs-you session (the others look at its card); `rest` ticks when nothing needs you any more (everyone yawns).
export const ui = $state({ size: "compact",
  speech: false, mic: null as Mic | null, // desktop only: dictation can run on this PC, and the recording that runs
  attn: null as string | null, rest: 0, reply: null as string | null,
  hover: null as string | null, ask: { seq: 0, n: 0, id: "" }, last: "", sent: null as { id: string; queued: boolean } | null,
  drop: null as { id: string; paths: string[] } | null, checks: {} as Record<string, boolean[]>,
  drafts: {} as Record<string, string>, // "<session id>:reply" or ":ask" -> text
  picks: {} as Record<string, Record<string, string[]>>, // session id -> question text -> options picked, not sent yet: the card, the open agent and the queue show the same
  draft: null as string | null, // the session whose Reply field holds text: the page must not leave it by itself
  // mascots: the one that just failed or finished (the others glance at it for 1 s), the session whose Reply is being typed in, and the one just given files (seq changes each time)
  glance: null as string | null, typing: null as string | null, fed: { id: "", seq: 0 },
  read: null as Reading | null, // web: the open reader
  // web terminal: shown or not, and a command a Run / Play button wants typed in a new shell
  term: { on: false, open: false, req: null as { cmd: string; go: boolean; id: string | null; tab?: string } | null } });

/** Unsent text lives in huddled (`Session.drafts`), so the widget and the phone share it and it survives a restart. */
const touched: Record<string, number> = {};
const timers: Record<string, ReturnType<typeof setTimeout>> = {};
export function setDraft(id: string, field: "reply" | "ask", text: string) {
  const k = `${id}:${field}`;
  if ((ui.drafts[k] ?? "") === text) return;
  ui.drafts[k] = text;
  touched[k] = Date.now();
  clearTimeout(timers[k]);
  timers[k] = setTimeout(() => invoke("set_draft", { id, field, text }).catch(() => (touched[k] = Infinity)), 300); // not stored: huddled's older value must not replace it
}

let starting: Promise<unknown> = Promise.resolve();
/** Opens the microphone for a Reply field: the words go between `pre` and `post`. One at a time: another recording ends first, its words stay in its draft. */
export async function startMic(id: string, pre: string, post: string, by: symbol, fail: (e: unknown) => void) {
  await stopMic(fail);
  ui.mic = { id, seq: 0, pre, post, text: "", by, ending: false };
  const m = ui.mic;
  starting = invoke<number>("dictation_start", { id }).then((seq) => (m.seq = seq), (e) => ((ui.mic = null), fail(e)));
  await starting;
}

let stopping: Promise<number | null> | null = null; // two reasons to stop at once wait for the same last words
/** Ends the recording; what was heard goes into its agent's draft, unless it is thrown away (`keep` false). Answers where the cursor goes, or null when nothing came or something went wrong. */
export const stopMic = (fail: (e: unknown) => void, keep = true) => (stopping ??= stop(fail, keep).finally(() => (stopping = null)));
async function stop(fail: (e: unknown) => void, keep: boolean) {
  const m = ui.mic;
  if (!m) return null;
  m.ending = true;
  await starting;
  if (ui.mic !== m) return null; // it never started
  // Claude's session may be gone: the words already on screen are kept.
  const [got, note] = await invoke<[string, string | null]>("dictation_stop", { seq: m.seq, keep }).catch((e) => ["", e] as const);
  ui.mic = null;
  if (!keep) return null;
  const text = got || m.text;
  const [before, after] = spliced({ ...m, text });
  if (text) setDraft(m.id, "reply", before + after);
  if (note || !text) fail(note ?? "Nothing heard: is the right microphone on?");
  return note || !text ? null : before.length;
}

/** Takes huddled's drafts, except a field typed in the last 2 s: the echo of an older write must not eat what is being typed. */
export function syncDrafts(sessions: Session[]) {
  for (const id in ui.picks) if (!sessions.some((s) => s.id === id && s.pending?.questions)) delete ui.picks[id]; // answered elsewhere
  for (const s of sessions) for (const f of ["reply", "ask"] as const) {
    const k = `${s.id}:${f}`, v = s.drafts?.[f] ?? "";
    if (Date.now() - (touched[k] ?? 0) > 2000 && (ui.drafts[k] ?? "") !== v) ui.drafts[k] = v;
  }
}

/** A session's sent messages, newest first, at most 20 (localStorage: a phone and a PC each keep their own). */
export const history = (id: string): string[] => { try { return JSON.parse(localStorage.getItem("history") ?? "{}")[id] ?? []; } catch { return []; } };
export function pushHistory(id: string, text: string) {
  try {
    const all = JSON.parse(localStorage.getItem("history") ?? "{}");
    all[id] = [text, ...(all[id] ?? []).filter((x: string) => x !== text)].slice(0, 20);
    localStorage.setItem("history", JSON.stringify(all));
  } catch {}
}

/** The pointer goes to a card: the keys act on it, and an empty Reply field still focused in another card lets go
 *  (otherwise the `r` would be typed into that old field). A field with text keeps its focus. */
export function hoverCard(card: HTMLElement | null) {
  const id = card?.dataset.drop ?? null;
  if (id === ui.hover) return;
  ui.hover = id;
  const a = document.activeElement;
  if (card && a instanceof HTMLInputElement && !a.value && !card.contains(a)) a.blur();
}
