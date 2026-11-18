import type { Session, State } from "./types";

/** Face that sticks while a reducer signal holds (priority over the state face), or null. */
export function mood(s: Pick<Session, "chips" | "ctx_pct">): "scared" | "mad" | "unsure" | "sick" | null {
  const l = s.chips.map((c) => c.label);
  if (l.includes("Risky")) return "scared";
  const fails = Number(l.find((x) => x.startsWith("Failures"))?.match(/\d+/)?.[0] ?? 0);
  if (l.some((x) => x.startsWith("Loop")) || fails >= 3) return "mad";
  if (fails > 0) return "unsure";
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
