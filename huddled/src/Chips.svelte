<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import type { Chip } from "./types";
  import { ui } from "./ui.svelte";
  // Card: first 3 chips and +N. Detail view: all.
  let { chips, all = false, fail }: { chips: Chip[]; all?: boolean; fail?: (e: unknown) => void } = $props();
  const shown = $derived(all || ui.size === "large" || ui.size === "xl" ? chips : chips.slice(0, 3));
  const open = (c: Chip) => (e: Event) => (e.stopPropagation(), invoke("open_url", { url: c.url }).catch((x) => fail?.(x)));
</script>

{#if chips.length}
  <div class="chips">
    {#each shown as c}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <svelte:element this={c.url ? "button" : "span"} class="chip {c.tone}" title={c.url ?? c.label} onclick={c.url ? open(c) : undefined}>
        <Icon name={c.icon} size={12} />{c.label}
      </svelte:element>
    {/each}
    {#if chips.length > shown.length}<span class="chip more">+{chips.length - shown.length}</span>{/if}
  </div>
{/if}

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 5px; }
  .chip {
    display: inline-flex; align-items: center; gap: 3px; max-width: 100%; border: 0; border-radius: 999px; padding: 1px 7px 1px 5px;
    background: #2e2e2e; color: var(--muted); font: inherit; font-size: 10.5px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  button.chip { cursor: pointer; transition: filter 150ms ease-out; }
  button.chip:hover { filter: brightness(1.3); }
  .need { background: var(--lime); color: #111; }
  .need.bad { background: #d33; color: #fff; }
  .ok { color: #6fdc8c; }
  .warn { color: #f0b429; }
  .bad { color: #ff6b6b; }
  .more { padding-left: 7px; }
</style>
