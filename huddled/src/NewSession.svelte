<script lang="ts">
  import { homeDir, invoke } from "./transport";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  let { fail, done }: { fail: (e: unknown) => void; done: () => void } = $props();
  let recent = $state<string[]>([]);
  let dir = $state("");
  let model = $state("");
  let prompt = $state("");
  let found = $state<string[]>([]);
  let busy = $state(false);
  // "From an issue": pick a project, then one of its open issues; the agent starts in a worktree made for it.
  type Issue = { number: number; title: string; author: string };
  let mode = $state<"dir" | "issue">("dir");
  let issues = $state<Issue[] | null>(null);
  let q = $state("");
  let picked = $state<Issue | null>(null);
  let existing = $state<string | null>(null);
  const shown = $derived((issues ?? []).filter((i) => `#${i.number} ${i.title} ${i.author}`.toLowerCase().includes(q.toLowerCase())));
  async function load(d: string) {
    dir = d;
    picked = existing = null;
    checked = false;
    q = "";
    issues = null;
    try {
      const l = await invoke<Issue[]>("issue_list", { dir: d });
      if (d === dir) issues = l; // a slower answer for another project is dropped
    } catch (e) {
      fail(e);
    }
  }
  // Only the number goes in the prompt: the title is text anyone can write, and the agent reads the issue itself.
  const defaultPrompt = (n: number) => `Work on issue #${n}. Read it first with: gh issue view ${n}`;
  let checked = $state(false); // the worktree check for the picked issue has answered
  async function pick(i: Issue) {
    if (!prompt || (picked && prompt === defaultPrompt(picked.number))) prompt = defaultPrompt(i.number); // never over the user's own text
    picked = i;
    existing = null;
    checked = false;
    try {
      const e = await invoke<string | null>("issue_existing", { dir, number: i.number });
      if (picked === i) (existing = e), (checked = true);
    } catch (e) {
      fail(e);
    }
  }
  // The one box filters recent projects and, once it looks like a path, completes subdirectories.
  const isPath = $derived(/^[/~]/.test(dir));
  const matches = $derived(isPath ? found : recent.filter((d) => d.toLowerCase().includes(dir.toLowerCase())).slice(0, 8));
  $effect(() => {
    if (isPath) invoke<string[]>("complete_path", { typed: dir }).then((f) => (found = f));
  });
  onMount(() => void invoke<string[]>("recent_dirs").then((r) => (recent = r)));
  const short = (d: string) => d.replace(/^\/home\/[^/]+/, "~");
  // Folder browser: click a folder to enter it, the back arrow goes up, "Use this folder" picks it.
  let browsing = $state<string | null>(null);
  let subdirs = $state<string[]>([]);
  async function browse(d: string) {
    if (d.startsWith("~")) d = (await homeDir()) + d.slice(1);
    browsing = d.replace(/\/+$/, "") || "/";
    subdirs = await invoke<string[]>("complete_path", { typed: browsing === "/" ? "/" : browsing + "/" });
  }
  const up = (d: string) => d.replace(/\/[^/]+$/, "") || "/";
  async function go() {
    if (busy) return; // a double tap comes before the button is disabled
    busy = true;
    try {
      if (mode === "issue") await invoke("start_issue", { dir, number: picked!.number, model, prompt, reuse: existing !== null });
      else await invoke("new_session", { dir, model, prompt });
      done();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }
</script>

<div class="new">
  <div class="tabs">
    <button class:sel={mode === "dir"} onclick={() => (mode = "dir")}>Folder</button>
    <button class:sel={mode === "issue"} onclick={() => (mode = "issue")}>From an issue</button>
  </div>
  {#if mode === "issue" && issues}
    <div class="crumb">
      <button class="ic" title="Change project" onclick={() => ((issues = null), (picked = existing = null))}><Icon name="arrow-left" /></button>
      <span title={dir}>{short(dir)}</span>
    </div>
    <input placeholder="Search issues" bind:value={q} />
    <div class="opts">
      {#each shown as i (i.number)}
        <button class:sel={picked?.number === i.number} onclick={() => pick(i)} title={i.title}>#{i.number} {i.title} <small>by {i.author}</small></button>
      {:else}
        <div class="empty">{q ? "No match" : "No open issues"}</div>
      {/each}
    </div>
    {#if existing}<div class="note" title={existing}>Issue #{picked?.number} already has a worktree: {short(existing)}</div>{/if}
  {:else}
  <div class="row">
    <input placeholder="Search projects or type a path (/…, ~/…)" bind:value={dir} onkeydown={(e) => e.key === "Enter" && mode === "issue" && load(dir)} />
    <button class="ic" title="Browse folders" onclick={() => (browsing === null ? browse(isPath && dir ? dir : "~") : (browsing = null))}><Icon name="folder-open" /></button>
  </div>
  {#if browsing !== null}
    <div class="crumb">
      <button class="ic" title="Up" disabled={browsing === "/"} onclick={() => browse(up(browsing!))}><Icon name="arrow-left" /></button>
      <span title={browsing}>{short(browsing)}</span>
      <button class="use" onclick={() => ((dir = browsing!), (browsing = null), mode === "issue" && load(dir))}>Use this folder</button>
    </div>
  {/if}
  <div class="opts">
    {#if browsing !== null}
      {#each subdirs as d (d)}
        <button onclick={() => browse(d)} title={d}><Icon name="folder-open" /> {d.slice(d.lastIndexOf("/") + 1)}</button>
      {:else}
        <div class="empty">No subfolders</div>
      {/each}
    {:else}
    {#each matches as d (d)}
      <button class:sel={d === dir} onclick={() => (mode === "issue" ? load(d) : (dir = d))} title={d}>{short(d)}</button>
    {:else}
      <div class="empty">{dir ? "No match" : "No recent projects"}</div>
    {/each}
    {/if}
  </div>
  {/if}
  <input placeholder="Model (optional, e.g. haiku)" bind:value={model} />
  <textarea rows="2" placeholder="First prompt (optional)" bind:value={prompt}></textarea>
  {#if mode === "issue"}
    <button class="go" disabled={busy || !picked || !checked} onclick={go}>{existing ? "Open its worktree" : picked ? `Start on #${picked.number}` : "Pick an issue"}</button>
  {:else}
  <button class="go" disabled={busy || !dir.startsWith("/") && !dir.startsWith("~")} onclick={go}>Start Claude Code</button>
  {/if}
</div>

<style>
  .new { display: flex; flex-direction: column; gap: 8px; padding: 0 8px; min-height: 0; overflow-y: auto; }
  input, textarea { background: var(--card); color: var(--text); border: 1px solid #3a3a3a; border-radius: 8px; padding: 6px 8px; font: inherit; resize: none; }
  input:focus, textarea:focus { outline: 0; border-color: var(--lime); }
  .opts { display: flex; flex-direction: column; flex: 1; min-height: 120px; max-height: 260px; overflow-y: auto; scrollbar-width: thin; }
  .opts > * { flex-shrink: 0; } /* rows must not be squashed to 0 px when the list overflows */
  .opts button { text-align: left; background: none; border: 0; color: var(--muted); font: inherit; padding: 4px 6px; border-radius: 6px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opts button:hover { color: var(--text); background: var(--card); }
  .opts button.sel { color: var(--lime); }
  .row, .crumb { display: flex; gap: 6px; align-items: center; }
  .row input { flex: 1; min-width: 0; }
  .ic { background: none; border: 0; color: var(--muted); cursor: pointer; padding: 4px; display: flex; }
  .ic:hover:not(:disabled) { color: var(--lime); }
  .ic:disabled { opacity: 0.3; cursor: default; }
  .crumb span { flex: 1; min-width: 0; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; unicode-bidi: plaintext; text-align: left; }
  .use { background: none; border: 1px solid var(--lime); color: var(--lime); border-radius: 6px; padding: 2px 8px; font: inherit; cursor: pointer; }
  .opts button :global(svg) { width: 14px; height: 14px; vertical-align: -2px; }
  .tabs { display: flex; gap: 6px; }
  .tabs button { flex: 1; background: none; border: 1px solid #3a3a3a; color: var(--muted); border-radius: 8px; padding: 4px; font: inherit; cursor: pointer; }
  .tabs button.sel { color: var(--lime); border-color: var(--lime); }
  .opts small { color: var(--muted); }
  .note { color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
  .empty { color: var(--muted); text-align: center; padding: 8px 0; }
  .go { background: var(--lime); color: #111; border: 0; border-radius: 8px; padding: 7px; font: inherit; font-weight: 600; cursor: pointer; }
  .go:disabled { opacity: 0.4; cursor: default; }
</style>
