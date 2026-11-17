<script lang="ts">
  import { solid } from "./icons";
  import type { State } from "./types";
  /** need: Heroicons name of the top needs-you tag, shown in the bubble. */
  let { id, state, need = "", size = 36 }: { id: string; state: State; need?: string; size?: number } = $props();

  const COLORS = ["#4c8dff", "#ff6fb5", "#ff9a3c", "#a276ff", "#4cd964", "#2ec4b6"];
  const color = $derived(COLORS[[...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length]);
  const up = $derived(state === "waiting"); // eyes look up
  const ink = { stroke: "#111", "stroke-width": 2.2, fill: "none", "stroke-linecap": "round" } as const;
</script>

<svg width={size} height={size} viewBox="0 0 36 36" class:dim={state === "ended"} class:bob={state === "working"}>
  <rect x="3" y="6" width="30" height="26" rx="7" fill={color} />
  <rect x="16" y="2" width="4" height="5" rx="2" fill={color} />
  {#key state}
    <g class="face">
      {#if state === "done"}
        <path d="M9 17q3-5 6 0M21 17q3-5 6 0" {...ink} />
        <path d="M12 24q6 5 12 0" {...ink} />
      {:else if state === "error"}
        <path d="M9.5 13.5l5 5m0-5l-5 5M21.5 13.5l5 5m0-5l-5 5" {...ink} />
        <path d="M12 27q6-5 12 0" {...ink} />
      {:else if state === "idle"}
        <circle cx="12" cy="16" r="2.6" fill="#111" />
        <circle cx="24" cy="16" r="2.6" fill="#111" />
        <rect x="8" y="12" width="8" height="4" fill={color} />
        <rect x="20" y="12" width="8" height="4" fill={color} />
        <path d="M14 25h8" {...ink} />
        <text class="z" x="29" y="10" font-size="8" font-weight="700" fill="#111">z</text>
      {:else if state === "ended"}
        <path d="M9 16h6M21 16h6M14 25h8" {...ink} />
      {:else}
        <g class="eyes" class:up>
          <circle cx="12" cy="15" r="2.6" fill="#111" />
          <circle cx="24" cy="15" r="2.6" fill="#111" />
        </g>
        <path d={up ? "M14 25h8" : "M12 24q6 4 12 0"} {...ink} />
      {/if}
    </g>
  {/key}
  {#if need}
    <g class="bubble">
      <circle cx="31" cy="7" r="6.5" fill="var(--lime)" />
      <svg x="26" y="2" width="10" height="10" style="color:#111">{@html solid[need] ?? ""}</svg>
    </g>
  {/if}
</svg>

<style>
  .dim { opacity: 0.45; }
  svg { transition: opacity 150ms ease-out; }
  .face { animation: fade 150ms ease-out; }
  .eyes { transform-box: fill-box; transform-origin: center; transition: transform 150ms ease-out; }
  .eyes.up { transform: translateY(-3px); }
  .bob { animation: bob 1.4s ease-in-out infinite; }
  .bob .eyes { animation: blink 4s infinite; }
  .bubble { transform-box: fill-box; transform-origin: center; animation: pop 150ms ease-out; }
  @keyframes fade { from { opacity: 0; } }
  @keyframes pop { from { transform: scale(0.4); opacity: 0; } }
  @keyframes bob { 50% { transform: translateY(-1.5px); } }
  @keyframes blink { 0%, 92%, 100% { transform: scaleY(1); } 96% { transform: scaleY(0.1); } }
  @media (prefers-reduced-motion: reduce) {
    svg, svg * { animation: none !important; transition: none !important; }
  }
</style>
