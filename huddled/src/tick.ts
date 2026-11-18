// Mascot idle loops run at FPS instead of the display rate: their CSS animations stay paused (Mascot.svelte) and this
// one timer moves them forward, so WebKit restyles and repaints them FPS times a second, not 60-180.
export const FPS = 15;
const STEP = 1000 / FPS;

setInterval(() => {
  const root = document.documentElement;
  if (root.classList.contains("paused") || document.hidden) return; // hidden, collapsed or game mode: frozen, as before
  for (const m of document.querySelectorAll(".m.loop")) {
    const calm = m.classList.contains("calm") && !m.matches(":hover"); // calm: only the blink keeps going
    for (const a of m.getAnimations({ subtree: true })) {
      const name = (a as CSSAnimation).animationName;
      if (a.playState === "paused" && (!calm || name === "mo-blink" || name === "mo-wrap")) a.currentTime = ((a.currentTime as number) ?? 0) + STEP;
    }
  }
}, STEP);
