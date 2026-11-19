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

/** Skip: the current request goes to the end. */
export const skip = (queue: string[]): string[] => (queue.length > 1 ? [...queue.slice(1), queue[0]] : queue);
