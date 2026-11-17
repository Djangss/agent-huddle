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
  // Looping animations repaint a transparent window forever: freeze them whenever nobody can see them.
  let shown = $state(true);
  let docVisible = $state(document.visibilityState === "visible");
  $effect(() => void document.documentElement.classList.toggle("paused", collapsed || !shown || !docVisible));
  let muted = $state(false);
  let toast = $state("");
  function fail(e: unknown) {
    toast = String(e);
    setTimeout(() => (toast = ""), 3000);
  }

  onMount(() => {
    invoke<Session[]>("get_sessions").then((s) => (sessions = s));
    invoke<Record<string, string>>("get_theme").then((t) => {
      const st = document.documentElement.style;
      st.setProperty("--bg", t.bg);
      st.setProperty("--card", t.card);
      st.setProperty("--lime", t.accent);
      st.setProperty("--muted", t.muted);
    });
    invoke<boolean>("get_muted").then((m) => (muted = m));
    const un = [listen<Session[]>("sessions", (e) => (sessions = e.payload)), listen<boolean>("muted", (e) => (muted = e.payload)), listen<boolean>("shown", (e) => (shown = e.payload))];
    return () => un.forEach((p) => void p.then((f) => f()));
  });
</script>

<svelte:document onvisibilitychange={() => (docVisible = document.visibilityState === "visible")} />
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
    <button title="Mute" onclick={() => invoke("toggle_mute")}>{muted ? "🔇" : "🔔"}</button>
    <button title="Collapse" onclick={() => (collapsed = !collapsed)}>{collapsed ? "⌄" : "⌃"}</button>
    <button title="Close" onclick={() => getCurrentWindow().close()}>✕</button>
  </header>
  {#if !collapsed && cur}
    <Detail s={cur} {answer} flash={flash[cur.id]} />
  {:else if !collapsed}
    <div class="list">
      {#each sessions as s (s.id)}
        <Card {s} {answer} {fail} flash={flash[s.id]} open={() => (sel = s.id)} />
      {:else}
        <div class="empty">No Claude Code sessions</div>
      {/each}
    </div>
  {/if}
  {#if toast}<div class="toast">{toast}</div>{/if}
</div>
