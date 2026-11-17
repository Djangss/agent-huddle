<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Card from "./Card.svelte";
  import type { Session } from "./types";

  let sessions = $state<Session[]>([]);
  let collapsed = $state(false);
  let muted = $state(false); // phase 1: visual only

  onMount(() => {
    invoke<Session[]>("get_sessions").then((s) => (sessions = s));
    const un = listen<Session[]>("sessions", (e) => (sessions = e.payload));
    return () => void un.then((f) => f());
  });
</script>

<div class="panel">
  <header data-tauri-drag-region>
    <span class="dot" data-tauri-drag-region></span>
    <span class="title" data-tauri-drag-region>Agent Huddle</span>
    <span class="count" data-tauri-drag-region>{sessions.length}</span>
    <span class="spacer" data-tauri-drag-region></span>
    <button title="Mute" onclick={() => (muted = !muted)}>{muted ? "🔇" : "🔔"}</button>
    <button title="Collapse" onclick={() => (collapsed = !collapsed)}>{collapsed ? "⌄" : "⌃"}</button>
    <button title="Close" onclick={() => getCurrentWindow().close()}>✕</button>
  </header>
  {#if !collapsed}
    <div class="list">
      {#each sessions as s (s.id)}
        <Card {s} />
      {:else}
        <div class="empty">No Claude Code sessions</div>
      {/each}
    </div>
  {/if}
</div>
