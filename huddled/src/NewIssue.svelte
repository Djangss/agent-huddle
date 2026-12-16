<script lang="ts">
  import { invoke, web } from "./transport";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import Mic from "./Mic.svelte";
  let { fail, done, dir: initial = "" }: { fail: (e: unknown) => void; done: () => void; dir?: string } = $props();
  type Created = { url: string; number: number; project_error: string | null };
  let dirs = $state<string[]>([]);
  let dir = $state("");
  let title = $state("");
  let body = $state("");
  let projects = $state<{ number: number; title: string }[]>([]);
  let project = $state<number | null>(null);
  let note = $state(""); // why the project list is missing; the issue can still be made
  let busy = $state(false);
  let made = $state<Created | null>(null);
  const short = (d: string) => d.replace(/^\/home\/[^/]+/, "~");
  // The open agent's folder is preselected. The phone's list is cut to the remote root by the server: never add to it here.
  onMount(() => void invoke<string[]>("recent_dirs").then((r) => ((dirs = initial && !web && !r.includes(initial) ? [initial, ...r] : r), (dir = dirs.includes(initial) ? initial : ""))));
  // The project step needs `gh` and the project scope: show what is linked, but never block the issue on it.
  $effect(() => {
    const d = dir;
    projects = [];
    project = null;
    note = "";
    if (d) invoke<[typeof projects, number | null]>("issue_projects", { dir: d }).then(([p, chosen]) => d === dir && ((projects = p), (project = chosen ?? (p.length === 1 ? p[0].number : null))), (e) => d === dir && (note = String(e)));
  });
  async function create() {
    if (busy) return;
    busy = true; // before the first await: a double tap makes one request
    try {
      made = await invoke<Created>("create_issue", { dir, title, body, project });
    } catch (e) {
      fail(e); // the text stays in the fields
    }
    busy = false;
  }
  async function start() {
    if (busy || !made) return;
    busy = true;
    try {
      await invoke("start_issue", { dir, number: made.number, model: "", prompt: `Work on issue #${made.number}. Read it first with: gh issue view ${made.number}`, reuse: false });
      done();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }
  const again = () => ((made = null), (title = body = ""));
</script>

<div class="new">
  {#if made}
    <div class="ok"><Icon name="check" size={16} /> Issue #{made.number} created</div>
    <button class="link" title={made.url} onclick={() => invoke("open_url", { url: made!.url }).catch(fail)}><Icon name="arrow-top-right-on-square" size={14} /> {made.url}</button>
    {#if made.project_error}<div class="warn">Not added to a GitHub Project: {made.project_error}</div>{/if}
    <button class="go" disabled={busy} onclick={start}>Start an agent</button>
    <button class="ghost" onclick={again}>New issue</button>
  {:else}
    <select bind:value={dir} aria-label="Project">
      <option value="" disabled>Project</option>
      {#each dirs as d (d)}<option value={d}>{short(d)}</option>{/each}
    </select>
    {#if projects.length > 1}
      <select bind:value={project} aria-label="GitHub Project">
        <option value={null} disabled>GitHub Project</option>
        {#each projects as p (p.number)}<option value={p.number}>{p.title}</option>{/each}
      </select>
    {/if}
    {#if note}<div class="warn">GitHub Projects unavailable: {note}</div>{/if}
    <input placeholder="Title" bind:value={title} />
    <textarea rows="6" placeholder="Description (optional)" bind:value={body}></textarea>
    <div class="bar">
      <Mic here {fail} />
      <span class="spacer"></span>
      <button class="go" disabled={busy || !dir || !title.trim() || (projects.length > 1 && project === null)} onclick={create}>Create issue</button>
    </div>
  {/if}
</div>

<style>
  .new { display: flex; flex-direction: column; gap: 8px; padding: 0 8px; min-height: 0; overflow-y: auto; }
  input, textarea, select { background: var(--card); color: var(--text); border: 1px solid #3a3a3a; border-radius: 8px; padding: 6px 8px; font: inherit; resize: none; }
  input:focus, textarea:focus, select:focus { outline: 0; border-color: var(--lime); }
  .bar { display: flex; align-items: center; gap: 8px; }
  .spacer { flex: 1; }
  .ok { color: var(--lime); display: flex; align-items: center; gap: 6px; }
  .warn { color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
  .link { display: flex; align-items: center; gap: 6px; background: none; border: 0; color: #5b9cf5; font: inherit; padding: 0; cursor: pointer; text-align: left; overflow-wrap: anywhere; }
  .go { background: var(--lime); color: #111; border: 0; border-radius: 8px; padding: 7px 14px; font: inherit; font-weight: 600; cursor: pointer; }
  .go:disabled { opacity: 0.4; cursor: default; }
  .ghost { background: none; border: 1px solid #3a3a3a; color: var(--muted); border-radius: 8px; padding: 6px; font: inherit; cursor: pointer; }
</style>
