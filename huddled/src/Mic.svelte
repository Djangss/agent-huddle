<script lang="ts">
  import { invoke, web } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  import { canMic } from "./voice";
  let { s, fail, size = 16 }: { s: Session; fail: (e: unknown) => void; size?: number } = $props();
  const rec = $derived(ui.rec === s.id);
  const label = $derived(rec ? "Stop and send" : s.voice ? "Talk to agent" : "Dictate into this session");
</script>

{#if !web && canMic(ui.dictate, s)}
  <button type="button" class="mic" class:rec title={label} aria-label={label} onclick={(e) => (e.stopPropagation(), invoke(s.voice ? "talk" : "dictate", { id: s.id, fresh: false }).catch(fail))}><Icon name="microphone" {size} /></button>
{/if}

<style>
  .mic { display: inline-flex; align-items: center; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 5px; border-radius: 6px; flex: none; transition: color 150ms ease-out, background 150ms ease-out; }
  .mic:hover { color: var(--text); background: var(--btn); }
  .mic.rec { color: var(--lime-text); animation: pulse 1s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.35; } }
</style>
