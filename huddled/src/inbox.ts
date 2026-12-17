import { plain } from "./md.ts";
import type { Session } from "./types";

const isNeed = (s: Pick<Session, "chips">) => s.chips[0]?.family === "need";

/** The sessions that need you, the one waiting longest first. */
export const waiting = <T extends Pick<Session, "chips" | "updated_at">>(list: T[]): T[] => list.filter(isNeed).sort((a, b) => a.updated_at - b.updated_at);

/** The request after `id`, going round; null when there is no other. */
export function nextNeed(list: Pick<Session, "id" | "chips" | "updated_at">[], id: string | null): string | null {
  const ids = waiting(list).map((x) => x.id);
  const next = ids[(ids.indexOf(id ?? "") + 1) % ids.length];
  return next && next !== id ? next : null;
}

/** What to open when nothing is: the oldest request, else the latest activity. */
export const first = (list: Pick<Session, "id" | "chips" | "updated_at">[]): string | null => (waiting(list)[0] ?? [...list].sort((a, b) => b.updated_at - a.updated_at)[0])?.id ?? null;

export const line = (t: string) => plain(t.replace(/<\/?huddle-todo>/g, "")).split("\n").map((l) => l.trim()).find(Boolean) ?? "";

/** The second line of a row: what matters about this agent now. */
export function gist(s: Session): string {
  const p = s.pending;
  if (p) return p.questions?.[0]?.question ?? (p.kind === "plan" ? p.detail : p.desc || `${p.tool}: ${p.detail}`);
  if (s.state === "working") return [s.subtitle, s.total ? `${s.done} of ${s.total}` : ""].filter(Boolean).join(" · ");
  if (isNeed(s) || s.state === "error") return s.subtitle;
  return line(s.exchanges.at(-1)?.reply ?? "") || s.subtitle;
}

export function age(at: number, now: number): string {
  const m = Math.floor((now - at) / 60);
  return m < 1 ? "now" : m < 60 ? `${m}m` : m < 1440 ? `${Math.floor(m / 60)}h` : `${Math.floor(m / 1440)}d`;
}

/** Replies already opened, by session: when the message they answer was sent. */
export type Seen = Record<string, number>;
const replied = (s: Pick<Session, "exchanges">) => s.exchanges.findLast((e) => e.reply != null)?.at;
export const unread = (s: Pick<Session, "id" | "exchanges">, seen: Seen | null): boolean => !!seen && replied(s) !== undefined && seen[s.id] !== replied(s);
/** `seen` after looking at `open`; null (first visit) counts everything as read. Sessions that are gone are dropped. */
export function look(seen: Seen | null, list: Pick<Session, "id" | "exchanges">[], open: string | null): Seen {
  const out: Seen = {};
  for (const s of list) {
    const at = !seen || s.id === open ? replied(s) : seen[s.id];
    if (at !== undefined) out[s.id] = at;
  }
  return out;
}
