<script lang="ts">
  import { invoke } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Chip } from "./types";
  // Three families: need = filled pill (colour per kind, see app.css), status = outlined pill, info = plain text.
  let { chips, fail }: { chips: Chip[]; fail?: (e: unknown) => void } = $props();
  const open = (c: Chip) => (e: Event) => (e.stopPropagation(), invoke("open_url", { url: c.url }).catch((x) => fail?.(x)));
</script>

{#if chips.length}
  <div class="chips">
    {#each chips as c}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <svelte:element this={c.url ? "button" : "span"} class="chip {c.family} {c.tone}" data-need={c.family === "need" ? c.icon : undefined} title={c.url ?? c.label} onclick={c.url ? open(c) : undefined}>
        <Icon name={c.icon} size={12} />{c.label}
      </svelte:element>
    {/each}
  </div>
{/if}

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 4px 6px; margin-top: 5px; }
  .chip { display: inline-flex; align-items: center; gap: 3px; max-width: 100%; border: 0; background: none; font: inherit; font-size: 10.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  button.chip { cursor: pointer; transition: filter 150ms ease-out; }
  button.chip:hover { filter: brightness(1.3); }
  .need { background: var(--need); color: var(--on-need); font-weight: 700; border-radius: 999px; padding: 1px 8px 1px 5px; }
  .status { border: 1px solid #4a4a4a; color: var(--muted); font-weight: 600; border-radius: 999px; padding: 0 7px 0 5px; }
  .status.ok { color: #6fdc8c; border-color: #2f5a3b; }
  .status.warn { color: #f5a623; border-color: #6b4a14; }
  .status.bad { color: #ef5350; border-color: #6e2a29; }
  .info { color: var(--muted); }
</style>
