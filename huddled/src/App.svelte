<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Card from "./Card.svelte";
  import Detail from "./Detail.svelte";
  import type { Session } from "./types";

  let sessions = $state<Session[]>([]);
  let collapsed = $state(false);
  let sel = $state<string | null>(null);
  const cur = $derived(sessions.find((x) => x.id === sel));
  let flash = $state<Record<string, string>>({});
  function answer(id: string, choice: string) {
    if (choice !== "terminal") {
      flash[id] = choice === "allow" ? "Allowed ✓" : choice === "deny" ? "Denied" : "Answered ✓";
      setTimeout(() => delete flash[id], 2000);
    }
    invoke("answer", { id, choice });
  }
  let muted = $state(false); // phase 1: visual only

  onMount(() => {
    invoke<Session[]>("get_sessions").then((s) => (sessions = s));
    const un = listen<Session[]>("sessions", (e) => (sessions = e.payload));
    return () => void un.then((f) => f());
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (sel = null)} />

<div class="panel">
  <header data-tauri-drag-region>
    {#if cur}
      <button title="Back" onclick={() => (sel = null)}>←</button>
    {:else}
      <span class="dot" data-tauri-drag-region></span>
    {/if}
    <span class="title" data-tauri-drag-region>Agent Huddle</span>
    <span class="count" data-tauri-drag-region>{sessions.length}</span>
    <span class="spacer" data-tauri-drag-region></span>
    <button title="Mute" onclick={() => (muted = !muted)}>{muted ? "🔇" : "🔔"}</button>
    <button title="Collapse" onclick={() => (collapsed = !collapsed)}>{collapsed ? "⌄" : "⌃"}</button>
    <button title="Close" onclick={() => getCurrentWindow().close()}>✕</button>
  </header>
  {#if !collapsed && cur}
    <Detail s={cur} {answer} flash={flash[cur.id]} />
  {:else if !collapsed}
    <div class="list">
      {#each sessions as s (s.id)}
        <Card {s} {answer} flash={flash[s.id]} open={() => (sel = s.id)} />
      {:else}
        <div class="empty">No Claude Code sessions</div>
      {/each}
    </div>
  {/if}
</div>
