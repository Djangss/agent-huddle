<script lang="ts">
  import { invoke } from "./transport";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  import { untrack } from "svelte";
  import { links } from "./md";
  import { tickKey, verdict } from "./ticks";
  // `can`: the session takes text now (same condition as the Reply field).
  let { s, can, fail }: { s: Session; can: boolean; fail: (e: unknown) => void } = $props();
  // Shared by the card and the detail; keyed by the list, which changes with the next Stop (that remounts this).
  const key = untrack(() => tickKey(s));
  ui.checks[key] ??= [];
  const done = ui.checks[key]; // read back: the store's reactive proxy, not the plain [] just assigned
  const verified = () => {
    const was = ui.attached[key];
    ui.attached[key] = false; // sent here: the next reply must not carry it again
    invoke("say", { id: s.id, text: verdict(s.todo, done) })
      .then(() => (ui.sent = { id: s.id, queued: false }))
      .catch((e) => ((ui.attached[key] = was), fail(e)));
  };
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="todo" onclick={(e) => e.stopPropagation()}>
  <div class="head">For you</div>
  {#each s.todo as item, i}
    <!-- a link opens in the browser and leaves the checkbox alone -->
    <label><input type="checkbox" bind:checked={done[i]} onchange={() => (ui.attached[key] = true)} /> <span>{#each links(item) as p}{#if p.url}<a class="link" href={p.url} title={p.url} target="_blank" rel="noopener noreferrer">{p.text}</a>{:else}{p.text}{/if}{/each}</span></label>
  {/each}
  <!-- with text in the reply field, Send takes the ticks along -->
  {#if !ui.drafts[`${s.id}:reply`]?.trim()}<button class="btn primary" disabled={!can} title={can ? "" : "This session cannot take text now: answer in the terminal"} onclick={verified}>Verified</button>{/if}
</div>

<style>
  .todo { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; font-size: 12px; }
  .head { color: var(--lime-text); font-weight: 600; }
  label { display: flex; gap: 6px; align-items: baseline; cursor: pointer; }
  label span { min-width: 0; overflow-wrap: anywhere; }
  button { align-self: flex-start; }
</style>
