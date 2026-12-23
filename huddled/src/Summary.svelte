<script lang="ts">
  import Icon from "./Icon.svelte";
  import { md } from "./md";
  import { invoke } from "./transport";
  let { id, fail }: { id: string; fail?: (e: unknown) => void } = $props();
  let sum = $state("");
  let err = $state("");
  let busy = $state(false);
  async function summarize() {
    busy = true;
    err = "";
    try {
      sum = await invoke<string>("summarize", { id });
    } catch (e) {
      err = String(e);
    }
    busy = false;
  }
</script>

<div class="summary">
  <button class="btn" disabled={busy} onclick={summarize}>
    {#if busy}Summarizing…{:else}<Icon name="document-text" size={14} /> Summarize{/if}
  </button>
  {#if err}<div class="err">{err}</div>{/if}
  {#if sum && !busy}
    <div class="out box">
      <button class="ghost copy" title="Copy" onclick={() => navigator.clipboard.writeText(sum).catch((e) => fail?.(e))}><Icon name="clipboard-document" size={14} /></button>
      <div class="md sumtext">{@html md(sum)}</div>
    </div>
  {/if}
</div>

<style>
  .err { color: var(--bad-text); margin-top: 6px; }
  .out { position: relative; margin-top: 8px; }
  .sumtext { line-height: 1.45; padding-right: 22px; }
  .copy { position: absolute; top: 6px; right: 6px; }
</style>
