<script lang="ts">
  import { invoke } from "./transport";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { md } from "./md";
  let { ids, fail }: { ids: string[]; fail: (e: unknown) => void } = $props();
  interface Line { id: string; title: string; ok: boolean; text: string }
  let lines = $state<Line[]>([]);
  let busy = $state(true);
  let err = $state("");
  onMount(() => {
    invoke<Line[]>("digest", { ids })
      .then((l) => (lines = l))
      .catch((e) => (err = String(e)))
      .finally(() => (busy = false));
  });
  const copy = () => navigator.clipboard.writeText(lines.map((l) => `${l.title}: ${l.text}`).join("\n")).catch(fail);
</script>

<div class="digest">
  {#if busy}
    <div class="empty"><span class="spin"><Icon name="arrow-path" size={14} /></span> Summarizing…</div>
  {:else if err}
    <div class="err">{err}</div>
  {:else}
    <button class="copy" title="Copy" onclick={copy}><Icon name="clipboard-document-list" size={14} /></button>
    {#each lines as l (l.id)}
      <div class="row"><div class="t">{l.title}</div><div class="md" class:err={!l.ok}>{@html md(l.text)}</div></div>
    {:else}
      <div class="empty">No sessions</div>
    {/each}
  {/if}
</div>

<style>
  .digest { position: relative; display: flex; flex-direction: column; gap: 8px; padding: 0 12px; min-height: 0; overflow-y: auto; scrollbar-width: thin; user-select: text; }
  .row { background: var(--well); border-radius: 8px; padding: 6px 10px; }
  .t { font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .err { color: var(--bad-text); }
  .empty { color: var(--muted); text-align: center; padding: 24px 0; }
  .spin { display: inline-flex; animation: spin 800ms linear infinite; }
  .copy { align-self: flex-end; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px; border-radius: 6px; }
  .copy:hover { color: var(--lime-text); }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
