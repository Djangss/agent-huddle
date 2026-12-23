import type { PrView, Session, Step, Sub } from "./types";

export const SUBS_SHOWN = 6; // mini mascots under the bubble before a "+N" chip

export type DetailView = {
  bubble: "request" | "step" | "reply"; // what the main area shows
  context: string | null; // waiting: last reply before the request; reply: subtitle caption; else null
  text: string; // reply: last reply; step: subtitle; request: "" (Perm/Ask render it)
  reply: boolean; // show the Reply field
  voice: boolean; // show the voice form
};

export function detailView(s: Session): DetailView {
  const voice = !!s.voice;
  const said = s.exchanges.at(-1)?.reply ?? null;
  // Reply: always there in tmux; the daemon queues it while the agent works or a dialog is open. Ended never gets it.
  const reply = !s.voice && !!s.tmux_pane && s.state !== "ended";
  if (s.state === "waiting") return { bubble: "request", context: said ?? s.subtitle, text: "", reply, voice };
  if (s.state === "working" || !said) return { bubble: "step", context: null, text: s.subtitle, reply, voice };
  return { bubble: "reply", context: s.subtitle, text: said, reply, voice };
}

/** What a finished turn did, one line per step sentence (repeats merged), edited files on one line, failures marked. */
export function recap(steps: Step[]): string[] {
  const out: string[] = [];
  const files = [...new Set(steps.filter((x) => /^(Edit|MultiEdit|Write|NotebookEdit)$/.test(x.tool) && x.ok).map((x) => x.arg))];
  for (const x of steps) {
    const line = x.desc && (x.ok === false ? `✗ ${x.desc}` : x.desc);
    if (line && out.at(-1) !== line) out.push(line);
  }
  if (files.length) out.push(`Edited ${files.join(", ")}`);
  return out;
}

/** CI of a PR in words, "" without checks. */
export const ciWord = (v: Pick<PrView, "ci" | "failed">): string => (v.ci ? `CI ${v.ci}${v.ci === "failed" && v.failed.length ? `: ${v.failed.join(", ")}` : ""}` : "");

/** Review of a PR in words, "" when there is nothing to answer. */
export const reviewWord = (v: Pick<PrView, "threads" | "changes">): string =>
  [v.threads ? `${v.threads} review thread${v.threads > 1 ? "s" : ""}` : "", v.changes ? "changes requested" : ""].filter(Boolean).join(", ");

/** The first sentence of a line, whole, or "" when it is longer than `max`: a bubble never shows cut text. */
export function sentence(line: string, max = 180): string {
  const one = (/^.*?[.!?…](?=\s|$)/.exec(line)?.[0] ?? line).trim();
  return one.length > max ? "" : one;
}

/** Keys for a list that can hold the same thing twice: Svelte stops the whole view on a key it meets again. */
export function distinct(keys: string[]): string[] {
  const seen = new Map<string, number>();
  return keys.map((k) => (seen.set(k, (seen.get(k) ?? 0) + 1), `${seen.get(k)}:${k}`));
}

/** The subagent shown in the bubble, or null (none picked, or it is gone): the bubble then falls back to the session. */
export const pickSub = (s: Session, id: string | null): Sub | null => (id && s.subs.find((g) => g.id === id)) || null;

/** The reply around its last real `<huddle-todo>` block (same rules as the daemon's parser: not in a fence, not `inline code`), so the checklist renders in its place; null when there is none. */
export function splitTodo(text: string): [string, string] | null {
  const [open, close] = ["<huddle-todo>", "</huddle-todo>"];
  let fenced = false;
  const masked = text.split("\n").map((l) => {
    const fence = /^\s*(```|~~~)/.test(l);
    const hide = fenced || fence;
    if (fence) fenced = !fenced;
    return hide ? " ".repeat(l.length) : l; // same length: offsets stay valid in `text`
  }).join("\n");
  for (let end = masked.lastIndexOf(close); end >= 0; end = masked.lastIndexOf(close, end - 1)) {
    const start = masked.lastIndexOf(open, end);
    if (start < 0) return null;
    if (masked[start - 1] !== "`") return [text.slice(0, start), text.slice(end + close.length)];
  }
  return null;
}
