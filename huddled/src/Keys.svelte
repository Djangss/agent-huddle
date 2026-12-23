<script lang="ts">
  import { web } from "./transport";
  import { ui } from "./ui.svelte";
  // The keys of App's key(): the same on every surface, then what only this one has.
  let { desk, done }: { desk: boolean; done: () => void } = $props();
  const keys = $derived([
    ["↑ ↓", "Move between agents"], ["f", desk ? "Open the oldest request" : "Answer the requests one by one"], ["s", "Next request"],
    ["a / d", "Allow or deny, approve or keep planning"], ["A", "Always allow"], ["1 – 9", "Pick an option, or open that agent"], ["Enter", "Open the agent, or send the answer"],
    ["r", "Write a reply"], ...(ui.speech ? [["m", "Dictate a reply, or stop"]] : []), ["t", web ? "Show or hide the terminal" : "Go to its terminal"], ["x", "Close the session (press twice)"],
    ...(web ? [] : [["Ctrl + / −", "Next or previous size"]]),
    ...(desk ? [["b", "Compact the sidebar"], ["l", "Compact the list"], ["z", "Only this agent"]] : []),
    ["Esc", "Leave the field, else go back"], ...(web ? [["Esc Esc", "Leave the terminal"]] : []), ["?", "Show these keys"],
  ]);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="shade" onclick={done}>
  <div class="keys" role="dialog" tabindex="-1" aria-modal="true" aria-label="Keys" onclick={(e) => e.stopPropagation()}>
    <h2>Keys</h2>
    <dl>{#each keys as [k, what]}<dt><kbd>{k}</kbd></dt><dd>{what}</dd>{/each}</dl>
    <button class="btn" onclick={done} {@attach (el) => el.focus()}>Close</button>
  </div>
</div>

<style>
  .shade { position: fixed; inset: 8px; border-radius: 12px; z-index: 30; display: grid; place-items: center; background: #000a; } /* the panel, not the transparent window around it */
  :global(.web) .shade { inset: 0; border-radius: 0; }
  .keys { width: min(440px, 100% - 24px); max-height: calc(100% - 24px); overflow-y: auto; box-sizing: border-box; background: var(--card); border-radius: 14px; padding: 20px 26px; }
  h2 { margin: 0 0 10px; font-size: 16px; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 8px 16px; margin: 0 0 16px; }
  dd { margin: 0; }
</style>
