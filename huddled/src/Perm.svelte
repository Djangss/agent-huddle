<script lang="ts">
  import type { Session } from "./types";
  let { s, answer }: { s: Session; answer: (id: string, choice: string) => void } = $props();
  const go = (c: string) => (e: Event) => {
    e.stopPropagation();
    answer(s.id, c);
  };
</script>

{#if s.pending && !s.pending.questions}
  <div class="cmd">{s.pending.tool}: {s.pending.detail}</div>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="pills" onclick={(e) => e.stopPropagation()}>
    <button class="allow" onclick={go("allow")}>Allow</button>
    <button onclick={go("deny")}>Deny</button>
    <button onclick={go("terminal")}>In terminal</button>
  </div>
{/if}

<style>
  .cmd {
    margin-top: 8px; padding: 6px 8px; background: #111; border-radius: 6px;
    font: 11.5px/1.4 "JetBrains Mono", ui-monospace, monospace;
    word-break: break-all; max-height: 4.2em; overflow: hidden; user-select: text;
  }
  .pills { display: flex; gap: 6px; margin-top: 8px; }
  button {
    background: #333; color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px;
    font: inherit; font-size: 12px; cursor: pointer; transition: filter 150ms ease-out;
  }
  button:hover { filter: brightness(1.25); }
  .allow { background: var(--lime); color: #111; font-weight: 600; }
</style>
