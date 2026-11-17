import type { Limit } from "./types";

/** A limit older than this many seconds is shown dimmed with its age. */
export const STALE_SECS = 30 * 60;

export type Level = "ok" | "warn" | "bad";
export interface UsageView {
  /** null when unknown or the window already reset: shown as an em dash. */
  pct: number | null;
  level: Level;
  /** "12 min ago" when dimmed, else "". */
  age: string;
  dim: boolean;
}

/** lime < 70 <= amber < 90 <= red */
export const level = (pct: number): Level => (pct >= 90 ? "bad" : pct >= 70 ? "warn" : "ok");

export function usageView(l: Limit | null | undefined, now: number): UsageView {
  if (!l || l.resets_at <= now) return { pct: null, level: "ok", age: "", dim: false };
  const dim = now - l.at > STALE_SECS;
  return { pct: Math.round(l.pct), level: level(l.pct), age: dim ? `${Math.floor((now - l.at) / 60)} min ago` : "", dim };
}
