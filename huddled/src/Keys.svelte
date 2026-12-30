<script lang="ts">
  import { web } from "./transport";
  import { keyName, setKeys, ui } from "./ui.svelte";
  import { allowed, assign, pressed } from "./keys";
  // The keys of App's key(): the same on every surface, then what only this one has. By default key: the ones to change.
  let { desk, done }: { desk: boolean; done: () => void } = $props();
  const own = $derived<[string, string][]>([
    ["j", "Next agent (also ↓)"], ["k", "Previous agent (also ↑)"], ["f", desk ? "Open the oldest request" : "Answer the requests one by one"], ["s", "Next request"],
    ["a", "Allow, or approve the plan"], ["d", "Deny, or keep planning"], ["A", "Always allow"],
    ["r", "Write a reply"], ...(ui.speech ? [["m", "Dictate a reply, or stop"] as [string, string]] : []), ["t", web ? "Show or hide the terminal" : "Go to its terminal"], ["x", "Close the session (press twice)"],
    ...(web ? [] : [["Ctrl++", "Next size"], ["Ctrl+-", "Previous size"]] as [string, string][]),
    ...(desk ? [["b", "Compact the sidebar"], ["l", "Compact the list"], ["z", "Only this agent"]] as [string, string][] : []),
    ["?", "Show these keys"],
  ]);
  const fixed = [["1 – 9", "Pick an option, or open that agent"], ["Enter", "Open the agent, or send the answer"], ["Esc", "Leave the field, else go back"], ...(web ? [["Esc Esc", "Leave the terminal"]] : [])];
  let asking = $state<string | null>(null); // the action waiting for its new key
  let note = $state("");
  function take(e: KeyboardEvent) {
    if (!asking) return;
    if (e.key === "Tab") return void (asking = null);
    e.preventDefault();
    e.stopPropagation(); // App must not act on it
    const key = pressed(e);
    if (e.repeat || !key) return;
    if (e.key === "Escape") return void ((asking = null), (note = ""));
    if (!allowed(key)) return void (note = `${key === " " ? "Space" : key} keeps its own use: press another key.`);
    const r = assign(ui.keys, asking, key);
    setKeys(r.keys);
    note = r.swapped ? `${key} was in use: “${own.find((x) => x[0] === r.swapped)?.[1] ?? "an action of another screen"}” is now ${keyName(r.swapped)}.` : "";
    asking = null;
  }
</script>

<svelte:window onkeydowncapture={take} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="shade" onclick={done}>
  <div class="keys" role="dialog" tabindex="-1" aria-modal="true" aria-label="Keys" onclick={(e) => e.stopPropagation()}>
    <h2>Keys</h2>
    <p>Click a key to change it, on this device only.{#if !web}{" "}The ones that work from any window are in System Settings &gt; Shortcuts (KDE).{/if}</p>
    <dl>
      {#each own as [k, what] (k)}<dt><button class="ghost" class:on={asking === k} aria-label="{what}: {keyName(k)}. Change" onclick={() => ((asking = asking === k ? null : k), (note = ""))}><kbd>{asking === k ? "Press a key…" : keyName(k)}</kbd></button></dt><dd>{what}</dd>{/each}
      {#each fixed as [k, what]}<dt class="fixed"><kbd>{k}</kbd></dt><dd>{what}</dd>{/each}
    </dl>
    <div class="foot">
      <p role="status">{note}</p>
      <button class="btn" onclick={done} {@attach (el) => el.focus()}>Close</button>
      {#if Object.keys(ui.keys).length}<button class="btn" onclick={() => (setKeys({}), (asking = null), (note = "All keys are back to their defaults."))}>Reset all</button>{/if}
    </div>
  </div>
</div>

<style>
  .shade { position: fixed; inset: 8px; border-radius: 12px; z-index: 30; display: grid; place-items: center; background: #000a; } /* the panel, not the transparent window around it */
  :global(.web) .shade { inset: 0; border-radius: 0; }
  .keys { width: min(440px, 100% - 24px); max-height: calc(100% - 24px); overflow-y: auto; box-sizing: border-box; background: var(--card); border-radius: 14px; padding: 20px 26px; }
  h2 { margin: 0 0 10px; font-size: 16px; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 4px 16px; align-items: center; margin: 0; }
  dt button { min-height: 28px; padding: 0 6px; color: var(--text); }
  .fixed { padding: 4px 6px; color: var(--muted); }
  p { margin: 0 0 10px; color: var(--muted); font-size: 13px; }
  .foot { position: sticky; bottom: -20px; margin-bottom: -20px; padding: 12px 0 20px; background: var(--card); }
  .foot p:empty { display: none; }
  dd { margin: 0; }
</style>
