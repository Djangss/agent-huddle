import type { Session } from "./types";

type Need = Pick<Session, "id" | "chips" | "updated_at">;

/** Triage queue (session ids, current first): those no longer needing you leave, new ones join at the end, oldest first.
 *  Returns `queue` itself when nothing changed, so an effect that stores the result does not loop. */
export function syncQueue(queue: string[], sessions: Need[]): string[] {
  const need = sessions.filter((x) => x.chips[0]?.family === "need");
  const live = new Set(need.map((x) => x.id));
  const kept = queue.filter((id) => live.has(id));
  const fresh = need.filter((x) => !queue.includes(x.id)).sort((a, b) => a.updated_at - b.updated_at).map((x) => x.id);
  return kept.length === queue.length && !fresh.length ? queue : [...kept, ...fresh];
}

/** Where each request is on screen and since when, by agent. */
export type Landings = Map<string, { where: string; at: number }>;
/** `where` names the request and its place: when either changes, it landed again. */
export function land(l: Landings, id: string, where: string, now: number) {
  if (l.get(id)?.where !== where) l.set(id, { where, at: now });
}
/** A request takes an answer half a second after it landed: nobody reads a command faster, so an earlier press was meant for what was there before. */
export const landed = (l: Landings, id: string, now: number) => now - (l.get(id)?.at ?? -Infinity) >= 500;

/** Skip: the current request goes to the end. */
export const skip = (queue: string[]): string[] => (queue.length > 1 ? [...queue.slice(1), queue[0]] : queue);
