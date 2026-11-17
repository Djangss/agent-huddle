<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  let { fail, done }: { fail: (e: unknown) => void; done: () => void } = $props();
  let recent = $state<string[]>([]);
  let dir = $state("");
  let model = $state("");
  let prompt = $state("");
  let found = $state<string[]>([]);
  let busy = $state(false);
  // The one box filters recent projects and, once it looks like a path, completes subdirectories.
  const isPath = $derived(/^[/~]/.test(dir));
  const matches = $derived(isPath ? found : recent.filter((d) => d.toLowerCase().includes(dir.toLowerCase())).slice(0, 8));
  $effect(() => {
    if (isPath) invoke<string[]>("complete_path", { typed: dir }).then((f) => (found = f));
  });
  onMount(() => void invoke<string[]>("recent_dirs").then((r) => (recent = r)));
  const short = (d: string) => d.replace(/^\/home\/[^/]+/, "~");
  async function go() {
    busy = true;
    try {
      await invoke("new_session", { dir, model, prompt });
      done();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }
</script>

<div class="new">
  <input placeholder="Search projects or type a path (/…, ~/…)" bind:value={dir} />
  <div class="opts">
    {#each matches as d (d)}
      <button class:sel={d === dir} onclick={() => (dir = d)} title={d}>{short(d)}</button>
    {:else}
      <div class="empty">{dir ? "No match" : "No recent projects"}</div>
    {/each}
  </div>
  <input placeholder="Model (optional, e.g. haiku)" bind:value={model} />
  <textarea rows="2" placeholder="First prompt (optional)" bind:value={prompt}></textarea>
  <button class="go" disabled={busy || !dir.startsWith("/") && !dir.startsWith("~")} onclick={go}>Start Claude Code</button>
</div>

<style>
  .new { display: flex; flex-direction: column; gap: 8px; padding: 0 8px; min-height: 0; overflow-y: auto; }
  input, textarea { background: var(--card); color: var(--text); border: 1px solid #3a3a3a; border-radius: 8px; padding: 6px 8px; font: inherit; resize: none; }
  input:focus, textarea:focus { outline: 0; border-color: var(--lime); }
  .opts { display: flex; flex-direction: column; max-height: 170px; overflow-y: auto; scrollbar-width: thin; }
  .opts button { text-align: left; background: none; border: 0; color: var(--muted); font: inherit; padding: 4px 6px; border-radius: 6px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opts button:hover { color: var(--text); background: var(--card); }
  .opts button.sel { color: var(--lime); }
  .empty { color: var(--muted); text-align: center; padding: 8px 0; }
  .go { background: var(--lime); color: #111; border: 0; border-radius: 8px; padding: 7px; font: inherit; font-weight: 600; cursor: pointer; }
  .go:disabled { opacity: 0.4; cursor: default; }
</style>
