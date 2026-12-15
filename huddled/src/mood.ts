import type { Session, State } from "./types";

/** Face that sticks while a reducer signal holds (priority over the state face), or null. */
export function mood(s: Pick<Session, "chips" | "ctx_pct">): "scared" | "mad" | "unsure" | "sick" | null {
  const l = s.chips.map((c) => c.label);
  if (l.includes("Risky")) return "scared";
  const fails = Number(l.find((x) => x.startsWith("Failures"))?.match(/\d+/)?.[0] ?? 0);
  if (l.some((x) => x.startsWith("Loop")) || fails >= 3) return "mad";
  if (fails > 0) return "unsure";
  if (l.includes("Stalled")) return "unsure";
  if (l.includes("Compacting") || (s.ctx_pct ?? 0) > 80) return "sick";
  return null;
}

/** Face worth showing briefly when its signal first appears, or null. */
export function cue(s: Pick<Session, "chips">): "smug" | "wink" | null {
  const l = s.chips.map((c) => c.label);
  if (l.includes("Pushed") || l.some((x) => x.startsWith("PR #"))) return "wink";
  return l.includes("Tests pass") ? "smug" : null;
}

/** Animation budget: working and waiting animate in full; every calm state only blinks (one-shot reactions and hover still play). */
export function motion(st: State): "full" | "blink" {
  return st === "working" || st === "waiting" ? "full" : "blink";
}

/** Id of the session the global shortcut would answer: the needs-you card idle the longest. */
export function oldestNeed(v: Pick<Session, "id" | "chips" | "updated_at">[]): string | null {
  return v.filter((x) => x.chips[0]?.family === "need").reduce<typeof v[number] | null>((a, x) => (!a || x.updated_at < a.updated_at ? x : a), null)?.id ?? null;
}

/** True when nothing works or waits any more but something did: the moment of the collective yawn. */
export function settled(prev: { state: State }[], next: { state: State }[]): boolean {
  const busy = (v: { state: State }[]) => v.some((x) => x.state === "working" || x.state === "waiting");
  return busy(prev) && !busy(next);
}

export type Act = "read" | "search" | "edit" | "run" | "web" | "delegate" | "think";
const ACTS: Record<string, Act> = { Read: "read", Grep: "search", Glob: "search", Edit: "edit", MultiEdit: "edit", NotebookEdit: "edit", Write: "edit", Bash: "run", WebFetch: "web", WebSearch: "web", Task: "delegate", Agent: "delegate" };

/** What a working agent is doing. `running` empties when any of several parallel tools ends: the last open step then tells. */
export function activity(s: Pick<Session, "running" | "stopped"> & { steps?: Session["steps"] }): Act {
  const tool = s.running?.[0] ?? s.steps?.findLast((x) => x.ok === null)?.tool;
  return tool ? (ACTS[tool] ?? "think") : s.stopped ? "delegate" : "think";
}

/** A command running for more than 30 s (`now` in unix seconds): the bounce slows down. */
export const slow = (s: Pick<Session, "running">, now: number) => s.running?.[0] === "Bash" && now - s.running[1] > 30;

type Out = Partial<Pick<Session, "fails" | "tests" | "pushed" | "pr_url" | "steps">>;
export type Shot = "flinch" | "launch" | "puff" | "exhale";

/** One-shot movement for a result that just came in, or null. No `prev` (first sight of the session): nothing replays. */
export function reaction(prev: Out | undefined, next: Out): Shot | null {
  if (!prev) return null;
  if ((next.fails ?? 0) > (prev.fails ?? 0)) return "flinch";
  if ((next.pushed && !prev.pushed) || (next.pr_url && next.pr_url !== prev.pr_url)) return "launch";
  if (next.tests && !prev.tests) return "puff";
  // The newest success, not their count: the list is capped, so the count stops growing.
  const last = (o: Out) => Math.max(0, ...(o.steps ?? []).map((x) => (x.ok ? (x.end ?? 0) : 0)));
  return last(next) > last(prev) ? "exhale" : null;
}

/** How long an idle agent stays up before it falls asleep (ms): 5 min, 1 min from 23:00 to 07:00. */
export const sleepAfter = (hour: number) => (hour >= 23 || hour < 7 ? 60_000 : 300_000);

/** Wait before the next idle fidget (ms), `r` from 0 to 1. */
export const fidgetDelay = (r: number) => 20_000 + r * 40_000;
