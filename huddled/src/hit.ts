import { invoke, web } from "./transport";

// The window keeps its preset height but is transparent below a short panel: only the panel (plus an open menu)
// takes clicks, the rest passes through to whatever is behind. A failed call leaves the whole window clickable.
export function hitArea() {
  if (web) return;
  const r = [".panel", ".pop", ".launch-menu:popover-open", "[data-model-overlay]"].map((q) => document.querySelector(q)?.getBoundingClientRect()).filter((b) => b && b.height);
  if (!r.length) return;
  const x = Math.min(...r.map((b) => b!.left)), y = Math.min(...r.map((b) => b!.top));
  const w = Math.max(...r.map((b) => b!.right)) - x, h = Math.max(...r.map((b) => b!.bottom)) - y;
  invoke("set_hit_area", { x, y, w, h, vw: innerWidth }).catch(() => {});
}
