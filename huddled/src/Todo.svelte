<script lang="ts">
  import { invoke } from "./transport";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  import { untrack } from "svelte";
  import { links } from "./md";
  // `can`: the session takes text now (same condition as the Reply field).
  let { s, can, fail }: { s: Session; can: boolean; fail: (e: unknown) => void } = $props();
  // Shared by the card and the detail; keyed by the list, which changes with the next Stop (that remounts this).
  const key = untrack(() => `${s.id}\n${s.todo.join("\n")}`);
  ui.checks[key] ??= [];
  const done = ui.checks[key]; // read back: the store's reactive proxy, not the plain [] just assigned
  const verified = () => {
    const pick = (on: boolean) => s.todo.filter((_, i) => !!done[i] === on).join(", ") || "none";
    invoke("say", { id: s.id, text: `verified: ${pick(true)}; not done: ${pick(false)}` })
      .then(() => (ui.sent = { id: s.id, queued: false }))
      .catch(fail);
  };
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="todo" onclick={(e) => e.stopPropagation()}>
  <div class="head">For you</div>
  {#each s.todo as item, i}
    <!-- a link opens in the browser and leaves the checkbox alone -->
    <label><input type="checkbox" bind:checked={done[i]} /> <span>{#each links(item) as p}{#if p.url}<a href={p.url} title={p.url} onclick={(e) => (e.preventDefault(), invoke("open_url", { url: p.url }).catch(fail))}>{p.text}</a>{:else}{p.text}{/if}{/each}</span></label>
  {/each}
  <button disabled={!can} title={can ? "" : "This session cannot take text now: answer in the terminal"} onclick={verified}>Verified</button>
</div>

<style>
  .todo { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; font-size: 12px; }
  .head { color: var(--lime-text); font-weight: 600; }
  label { display: flex; gap: 6px; align-items: baseline; cursor: pointer; }
  a { color: #5b9cf5; text-decoration: underline; overflow-wrap: anywhere; }
  a:hover { filter: brightness(1.3); }
  button { align-self: flex-start; background: var(--lime); color: var(--on-lime); border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
