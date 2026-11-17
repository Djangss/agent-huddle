<script lang="ts">
  import type { State } from "./types";
  let { id, state }: { id: string; state: State } = $props();

  const COLORS = ["#4c8dff", "#ff6fb5", "#ff9a3c", "#a276ff", "#4cd964", "#2ec4b6"];
  const color = $derived(COLORS[[...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length]);
  const eyeY = $derived(state === "waiting" ? 12 : 15);
</script>

<svg width="36" height="36" viewBox="0 0 36 36" class:dim={state === "ended"}>
  <rect x="3" y="6" width="30" height="26" rx="7" fill={color} />
  <rect x="16" y="2" width="4" height="5" rx="2" fill={color} />
  {#if state === "done"}
    <path d="M9 17q3-5 6 0M21 17q3-5 6 0" stroke="#111" stroke-width="2.2" fill="none" stroke-linecap="round" />
    <path d="M12 24q6 5 12 0" stroke="#111" stroke-width="2.2" fill="none" stroke-linecap="round" />
  {:else if state === "idle" || state === "ended"}
    <path d="M9 16h6M21 16h6" stroke="#111" stroke-width="2.2" stroke-linecap="round" />
    <path d="M14 25h8" stroke="#111" stroke-width="2.2" stroke-linecap="round" />
  {:else}
    <circle cx="12" cy={eyeY} r="2.6" fill="#111" />
    <circle cx="24" cy={eyeY} r="2.6" fill="#111" />
    <path d={state === "waiting" ? "M14 25h8" : "M12 24q6 4 12 0"} stroke="#111" stroke-width="2.2" fill="none" stroke-linecap="round" />
  {/if}
  {#if state === "waiting"}
    <circle cx="31" cy="7" r="6" fill="var(--lime)" />
    <text x="31" y="10.5" text-anchor="middle" font-size="10" font-weight="700" fill="#111">!</text>
  {/if}
</svg>

<style>
  .dim { opacity: 0.45; }
</style>
