import { plain } from "./md.ts";
import type { Session } from "./types.ts";

const clip = (t: string, n: number) => (t.length > n ? t.slice(0, n - 1).trimEnd() + "…" : t);
const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

/** The card's status as one sentence: a bold goal, then what it does now or what came out.
 *  Null for states the subtitle already says best (needs, idle, ended). */
// shortcut: "min in" updates when the session does, not on a clock; add a timer if it looks stale.
export function glance(s: Session, now = Date.now() / 1000): { goal: string; rest: string } | null {
  if (s.state !== "working" && s.state !== "done") return null;
  const last = s.exchanges.at(-1);
  // The latest prompt's first line. Not the issue: it comes from the start folder's branch, wrong when the agent works in a worktree.
  const goal = cap(clip(plain(last?.prompt.split("\n").find((l) => l.trim()) ?? "").trim(), 70));
  if (!goal) return null;
  const bits: string[] = [];
  if (s.state === "working") {
    bits.push(`${cap(plain(s.subtitle))} now`);
    if (s.fails) bits.push(`${s.fails} failed run${s.fails > 1 ? "s" : ""}`);
    const min = last ? Math.floor((now - last.at) / 60) : 0;
    if (min >= 1) bits.push(`${min} min in`);
  } else {
    bits.push("Done");
    if (s.tests === false) bits.push("tests failing");
    if (s.pushed) bits.push("pushed");
    if (s.pr) bits.push(`PR #${s.pr.number} ${s.pr.state ?? "open"}`);
  }
  return { goal: /[.!?…]$/.test(goal) ? goal : goal + ".", rest: bits.join(", ") + "." };
}
