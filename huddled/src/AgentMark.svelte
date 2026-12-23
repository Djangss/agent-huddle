<script lang="ts">
  let { agent }: { agent: "claude" | "codex" } = $props();
</script>

<svg width="22" height="22" viewBox="0 0 24 24" fill="none" aria-hidden="true">
  {#if agent === "claude"}
    {#each [0, 30, 60, 90, 120, 150] as angle}
      <path transform="rotate({angle} 12 12)" d="M12 1V23" stroke="var(--claude)" stroke-width="2.3" />
    {/each}
  {:else}
    <g stroke="var(--codex)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <rect x="2" y="2" width="20" height="20" rx="7" />
      <path d="m7 8 4 4-4 4m6 0h4" />
    </g>
  {/if}
</svg>
