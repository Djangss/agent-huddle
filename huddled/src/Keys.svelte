<script lang="ts">
  let { done }: { done: () => void } = $props();
  const keys = [
    ["↑ ↓", "Move between agents"], ["f", "Open the oldest request"], ["s", "Next request"],
    ["a / d", "Allow or deny, approve or keep planning"], ["A", "Always allow"], ["1 – 9", "Pick an option, or open that row"], ["Enter", "Send the answer"],
    ["r", "Write a reply"], ["t", "Show or hide the terminal"], ["x", "Close the session (press twice)"],
    ["b", "Compact the sidebar"], ["l", "Compact the list"], ["z", "Only this agent"], ["Esc", "Leave the field, else close"], ["Esc Esc", "Leave the terminal"],
  ];
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="shade" onclick={done}>
  <div class="keys" role="dialog" tabindex="-1" aria-modal="true" aria-label="Keys" onclick={(e) => e.stopPropagation()}>
    <h2>Keys</h2>
    <dl>{#each keys as [k, what]}<dt><kbd>{k}</kbd></dt><dd>{what}</dd>{/each}</dl>
    <button onclick={done} {@attach (el) => el.focus()}>Close</button>
  </div>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 30; display: grid; place-items: center; background: #000a; }
  .keys { width: 440px; max-height: 90vh; overflow-y: auto; box-sizing: border-box; background: var(--card); border-radius: 14px; padding: 20px 26px; }
  h2 { margin: 0 0 10px; font-size: 16px; }
  dl { display: grid; grid-template-columns: 80px 1fr; gap: 8px; margin: 0 0 16px; }
  dd { margin: 0; }
  kbd { font: 12px "JetBrains Mono", monospace; border: 1px solid var(--muted); border-radius: 4px; padding: 1px 5px; }
  button { background: var(--btn); color: var(--text); border: 0; border-radius: 8px; padding: 6px 14px; font: inherit; cursor: pointer; }
</style>
