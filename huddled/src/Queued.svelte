<script lang="ts">
  import { invoke } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  // Messages waiting for this session's turn to end (the daemon sends them one by one); × drops one.
  let { s, fail }: { s: Session; fail?: (e: unknown) => void } = $props();
  const take = (index: number, text: string, send: boolean) => invoke("unqueue", { id: s.id, index, text, send }).catch((x) => fail?.(x));
</script>

{#if s.queued.length}
  <div class="queued">
    {#each s.queued as text, index}
      <div class="q" title={s.pending ? "Sent when this turn ends: answer the request first" : "Sent when this turn ends"}>
        <Icon name="clock" size={12} /> <span class="t">{text}</span>
        {#if !s.pending}<button class="now" title="Type it now: Claude reads it at its next step" onclick={(e) => (e.stopPropagation(), take(index, text, true))}>Send now</button>{/if}
        <button title="Cancel this message" aria-label="Cancel this message" onclick={(e) => (e.stopPropagation(), take(index, text, false))}><Icon name="x-mark" size={12} /></button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .queued { display: flex; flex-direction: column; gap: 2px; margin-top: 4px; font-size: 12px; color: var(--muted); }
  .q { display: flex; align-items: center; gap: 5px; min-width: 0; }
  .t { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  button { display: inline-flex; align-items: center; justify-content: center; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 4px; border-radius: 6px; }
  .now { font: inherit; color: var(--lime-text); }
  button:hover { color: var(--text); background: var(--btn); }
  @media (pointer: coarse) { button { padding: 8px 12px; } }
</style>
