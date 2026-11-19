<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  // `can`: the session takes text now (same condition as the Reply field).
  let { s, can, fail }: { s: Session; can: boolean; fail: (e: unknown) => void } = $props();
  let done = $state<boolean[]>([]); // local to the widget; the block changes with the next Stop, which remounts this
  const verified = () => {
    const pick = (on: boolean) => s.todo.filter((_, i) => !!done[i] === on).join(", ") || "none";
    invoke("say", { id: s.id, text: `verified: ${pick(true)}; not done: ${pick(false)}` })
      .then(() => (ui.sent = { id: s.id, queued: false }))
      .catch(fail);
  };
</script>

<div class="todo">
  <div class="head">For you</div>
  {#each s.todo as item, i}
    <label><input type="checkbox" bind:checked={done[i]} /> {item}</label>
  {/each}
  <button disabled={!can} title={can ? "" : "This session cannot take text now: answer in the terminal"} onclick={verified}>Verified</button>
</div>

<style>
  .todo { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; font-size: 12px; }
  .head { color: var(--lime); font-weight: 600; }
  label { display: flex; gap: 6px; align-items: baseline; cursor: pointer; }
  button { align-self: flex-start; background: var(--lime); color: #111; border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
