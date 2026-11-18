import type { TransitionConfig } from "svelte/transition";

/** Rate limit: true (and the stamp recorded) when fewer than `max` stamps fall within the last `ms`. */
export function allow(stamps: number[], now: number, max: number, ms: number): boolean {
  while (stamps.length && now - stamps[0] > ms) stamps.shift();
  if (stamps.length >= max) return false;
  stamps.push(now);
  return true;
}

/** Reduced motion or game mode / hidden widget (`paused` on <html>): one-shot reactions stay off. */
export const quiet = () => matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.classList.contains("paused");

const stamps: number[] = [];
const go = () => !quiet() && allow(stamps, performance.now(), 3, 1000);

/** Subagent mini enters: scale and opacity. At most 3 per second across the widget, the rest just appear. */
export const pop = (_: Element): TransitionConfig => (go() ? { duration: 250, css: (t) => `transform:scale(${0.4 + 0.6 * t});opacity:${t}` } : { duration: 0 });

/** Subagent mini leaves: a small hop, then fades. Same budget as `pop`. */
export const hop = (_: Element): TransitionConfig =>
  go() ? { duration: 600, css: (t) => { const u = 1 - t; return `transform:translateY(${-45 * Math.sin(Math.PI * Math.min(u / 0.6, 1))}%);opacity:${u < 0.6 ? 1 : t / 0.4}`; } } : { duration: 0 };
