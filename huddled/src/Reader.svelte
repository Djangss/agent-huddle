<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import Icon from "./Icon.svelte";
  import { md, READ_MAX, readable } from "./md";
  import { quiet } from "./pop";
  import type { Reading } from "./ui.svelte";
  // Web: a plan, or a file from the PC, in full. Text only (md() escapes everything): an agent wrote it.
  let { r, done, fail }: { r: Reading; done: () => void; fail: (e: unknown) => void } = $props();
  let got = $state<string | null>(null);
  let note = $state("Reading…");
  const text = $derived(r.text ?? got);
  const name = $derived(r.title.split("/").pop() ?? r.title);
  const url = $derived(`/api/file?${new URLSearchParams({ id: r.id, path: r.title })}`);
  const get = async (signal?: AbortSignal) => {
    const a = await fetch(url, { credentials: "include", signal });
    if (!a.ok) throw (await a.text()).slice(0, 120) || a.statusText;
    return a;
  };
  $effect(() => {
    got = null;
    note = "Reading…";
    if (r.text != null) return;
    const stop = new AbortController(); // closed, or another file opened: drop the rest
    (async () => {
      const a = await get(stop.signal);
      if (Number(a.headers.get("content-length")) > READ_MAX) return stop.abort(), void (note = "Too large to show here. Download it to read it.");
      const t = readable(new Uint8Array(await a.arrayBuffer()));
      if (t == null) note = "This file can't be shown as text. Download it to open it.";
      else if (!t.trim()) note = "This file is empty.";
      else got = t;
    })().catch((e) => stop.signal.aborted || (note = String(e)));
    return () => stop.abort();
  });
  const save = async () => {
    const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(await (await get()).blob()), download: name });
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
  };
</script>

<div class="reader" role="dialog" aria-modal="true" aria-label={name} data-session={r.id} transition:fly={{ y: 40, duration: quiet() ? 0 : 150, easing: cubicOut }}>
  <header>
    <b title={r.title}>{name}</b>
    {#if r.text == null}<button onclick={() => save().catch(fail)}>Download</button>{/if}
    <!-- svelte-ignore a11y_autofocus -->
    <button class="x" aria-label="Close" autofocus onclick={done}><Icon name="x-mark" size={20} /></button>
  </header>
  <div class="body">
    {#if text == null}<p class="note" role="status">{note}</p>
    {:else if r.text != null || /\.(md|markdown)$/i.test(name)}<div class="md">{@html md(text)}</div>
    {:else}<pre>{text}</pre>{/if}
  </div>
</div>

<style>
  .reader { position: fixed; inset: 0; z-index: 40; display: flex; flex-direction: column; background: var(--bg); color: var(--text); }
  header { display: flex; align-items: center; gap: 8px; padding: calc(8px + env(safe-area-inset-top, 0px)) 12px 8px 16px; border-bottom: 1px solid var(--line); }
  header b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  button { min-height: 40px; padding: 0 14px; border: 0; border-radius: 999px; background: var(--btn); color: var(--text); font: inherit; font-size: 13px; cursor: pointer; }
  .x { width: 40px; padding: 0; display: grid; place-items: center; }
  .body { flex: 1; min-height: 0; overflow: auto; overscroll-behavior: contain; padding: 16px 16px calc(24px + env(safe-area-inset-bottom, 0px)); user-select: text; }
  .md { max-width: 72ch; margin: 0 auto; font-size: 15px; line-height: 1.55; overflow-wrap: anywhere; }
  .md :global(.run) { display: none; } /* a command in a file is not one the agent asked the user to run */
  pre { margin: 0; font: 12.5px/1.5 "JetBrains Mono", ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
  .note { color: var(--muted); font-size: 14px; }
</style>
