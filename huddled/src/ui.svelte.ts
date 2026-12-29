import { invoke, web } from "./transport";
import { tickKey } from "./ticks";
import { lastWords, spliced, type Mic } from "./mic";
import { endRecord, record } from "./webmic";
import { keyOf, parseKeys, type Keys } from "./keys";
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
  keys: parseKeys((() => { try { return localStorage.getItem("keys"); } catch { return null; } })()), // the shortcuts moved on this device
  speech: false, mic: null as Mic | null, // dictation can run here, and the recording that runs
  talk: null as { id: string; open: boolean } | null, // a key starts or stops dictating: for the Reply field of the open agent, or of its card
  said: null as string | null, // touch: the session last dictated to from its card, which keeps its field open until the words are sent
  attn: null as string | null, rest: 0, reply: null as string | null,
  hover: null as string | null, ask: { seq: 0, n: 0, id: "" }, last: "", sent: null as { id: string; queued: boolean } | null,
  drop: null as { id: string; paths: string[] } | null, checks: {} as Record<string, boolean[]>,
  attached: {} as Record<string, boolean>, // same key: the ticks go with the next Send
  drafts: {} as Record<string, string>, // "<session id>:reply" or ":ask" -> text
  picks: {} as Record<string, Record<string, string[]>>, // session id -> question text -> options picked, not sent yet: the card, the open agent and the queue show the same
  draft: null as string | null, // the session whose Reply field holds text: the page must not leave it by itself
  // mascots: the one that just failed or finished (the others glance at it for 1 s), the session whose Reply is being typed in, and the one just given files (seq changes each time)
  glance: null as string | null, typing: null as string | null, fed: { id: "", seq: 0 },
  read: null as Reading | null, // web: the open reader
  // web terminal: shown or not, and a command a Run / Play button wants typed in a new shell
  term: { on: false, open: false, req: null as { cmd: string; go: boolean; id: string | null; tab?: string } | null } });

/** The key that runs an action now, for labels. */
export const keyName = (action: string) => keyOf(ui.keys, action);
export function setKeys(keys: Keys) {
  ui.keys = keys;
  try { localStorage.setItem("keys", JSON.stringify(keys)); } catch {}
}

/** Unsent text lives in huddled (`Session.drafts`), so the widget and the phone share it and it survives a restart. */
const touched: Record<string, number> = {};
const timers: Record<string, ReturnType<typeof setTimeout>> = {};
export function setDraft(id: string, field: "reply" | "ask", text: string, wait = 300) {
  const k = `${id}:${field}`;
  if ((ui.drafts[k] ?? "") === text) return;
  ui.drafts[k] = text;
  touched[k] = Date.now();
  clearTimeout(timers[k]);
  const store = () => invoke("set_draft", { id, field, text }).catch(() => (touched[k] = Infinity)); // not stored: huddled's older value must not replace it
  if (wait) timers[k] = setTimeout(store, wait);
  else store(); // a page that closes runs no timer
}

let starting: Promise<unknown> = Promise.resolve();
/** Opens the microphone for a Reply field: the words go between `pre` and `post`. One at a time: another recording ends first, its words stay in its draft.
 *  A form without a session passes `id` "" and `put`: the words go there, and no draft is stored. */
export async function startMic(id: string, pre: string, post: string, by: symbol, fail: (e: unknown) => void, put?: (text: string) => void) {
  if (ui.mic) await stopMic(fail); // no wait otherwise: a browser opens a microphone only inside the click
  ui.mic = { id, seq: 0, pre, post, text: "", by, ending: false, put };
  const m = ui.mic;
  starting = (web ? record(id, (e) => heard(e, fail)) : invoke<number>("dictation_start", { id })).then((seq) => (m.seq = seq), (e) => ((ui.mic = null), fail(e)));
  await starting;
}

/** What a recording tells while it runs. `over`: it stopped by itself, after a minute without a word, ten in all, or without connection or microphone. */
export function heard(e: { seq: number; text?: string; over?: boolean }, fail: (e: unknown) => void) {
  if (ui.mic?.seq !== e.seq) return;
  if (e.over) stopMic(fail);
  else if (e.text) ui.mic.text = e.text;
}

/** The web page is left: the browser may stop it at any moment, so the words on screen are stored now. Claude's final text replaces them if it still comes. */
export function leaveMic(fail: (e: unknown) => void) {
  const m = ui.mic;
  if (!m) return;
  if (m.text) m.put ? m.put(spliced(m).join("")) : setDraft(m.id, "reply", spliced(m).join(""), 0);
  stopMic(fail);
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
  const [got, note] = await (web ? endRecord(keep) : invoke<[string, string | null]>("dictation_stop", { seq: m.seq, keep })).catch((e) => ["", e] as const);
  ui.mic = null;
  if (!keep) return null;
  const [text, wrong] = lastWords(m.text, got, note);
  const [before, after] = spliced({ ...m, text });
  if (text) m.put ? m.put(before + after) : setDraft(m.id, "reply", before + after);
  if (wrong) fail(wrong);
  return wrong ? null : before.length;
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

/** The ticks that go with this session's next reply, or null: none while a request is open. */
export function ticked(s: Session) {
  const key = tickKey(s), done = ui.checks[key];
  return !s.pending && ui.attached[key] && done?.some(Boolean) ? done : null;
}
