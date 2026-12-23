<script lang="ts">
  import { homeDir, invoke } from "./transport";
  import { onMount, untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import AgentMark from "./AgentMark.svelte";
  import Mascot from "./Mascot.svelte";
  import arrow from "heroicons/24/outline/arrow-right.svg?raw";
  let { fail, done, desk, initialDir }: { desk: boolean; initialDir: string; fail: (e: unknown) => void; done: () => void } = $props();
  let recent = $state<string[]>([]);
  // App keys the form by the initial directory. Editing the path stays local.
  // The default folder (heart button): prefilled when New session opens without a project. Per device (localStorage).
  let def = $state((() => { try { return localStorage.getItem("defaultDir") ?? ""; } catch { return ""; } })());
  let dir = $state(untrack(() => initialDir || def));
  const fav = $derived(!!def && dir === def);
  const toggleDef = () => {
    def = fav ? "" : dir;
    try { def ? localStorage.setItem("defaultDir", def) : localStorage.removeItem("defaultDir"); } catch {}
  };
  let showRecent = $state(false);
  let expanded = $state(false);
  let project: HTMLDivElement;
  function close() {
    expanded = false;
    browsing = null;
  }
  let model = $state("");
  const choices = ["claude", "codex"] as const;
  let agent = $state<"claude" | "codex">("claude");
  let prompt = $state("");
  let found = $state<string[]>([]);
  let busy = $state(false);
  // The one box filters recent projects and, once it looks like a path, completes subdirectories.
  const isPath = $derived(/^[/~]/.test(dir));
  const matches = $derived(desk && showRecent ? recent.slice(0, 8) : isPath ? found : recent.filter((d) => d.toLowerCase().includes(dir.toLowerCase())).slice(0, 8));
  $effect(() => {
    if (!isPath || (desk && (!expanded || showRecent))) return;
    let active = true;
    found = [];
    invoke<string[]>("complete_path", { typed: dir }).then((f) => { if (active) found = f; }, fail);
    return () => { active = false; };
  });
  onMount(() => void invoke<string[]>("recent_dirs").then((r) => (recent = r), fail));
  const short = (d: string) => d.replace(/^\/home\/[^/]+/, "~");
  // Folder browser: click a folder to enter it, the back arrow goes up, "Use this folder" picks it.
  let browsing = $state<string | null>(null);
  let subdirs = $state<string[]>([]);
  async function browse(d: string) {
    if (d.startsWith("~")) d = (await homeDir()) + d.slice(1);
    browsing = d.replace(/\/+$/, "") || "/";
    const folder = browsing;
    subdirs = [];
    const result = await invoke<string[]>("complete_path", { typed: folder === "/" ? "/" : folder + "/" });
    if (folder === browsing) subdirs = result;
  }
  const up = (d: string) => d.replace(/\/[^/]+$/, "") || "/";
  async function go() {
    busy = true;
    try {
      await invoke("new_session", { dir, model, prompt, agent });
      done();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }
</script>

<svelte:window onpointerdown={(e) => { if (desk && project && !project.contains(e.target as Node)) close(); }} />
<div class="new" class:desktop={desk}>
  {#if desk}
    <div class="heading">
      <h1>New session</h1>
      <div class="crew" aria-hidden="true">
        {#each ["Milo", "Pip", "Zoe"] as id}<Mascot {id} state="idle" size={54} />{/each}
      </div>
    </div>
    <label for="project-dir">Project</label>
  {/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="project" bind:this={project}
    onfocusout={(e) => { if (desk && e.relatedTarget && !project.contains(e.relatedTarget as Node)) close(); }}
    onkeydown={(e) => {
      if (desk && e.key === "Escape" && (expanded || browsing !== null)) {
        e.stopPropagation();
        close();
        project.querySelector("input")?.focus();
      }
    }}>
    <div class="row">
      {#if desk}<Icon name="folder-open" size={18} />{/if}
      <input id="project-dir" placeholder="Search projects or type a path (/…, ~/…)" bind:value={dir}
        onclick={() => { expanded = true; showRecent = isPath; browsing = null; }}
        oninput={() => { expanded = true; showRecent = false; browsing = null; }} />
      {#if desk}
        <button class="ic" title="Project suggestions" aria-expanded={expanded || browsing !== null}
          onclick={() => expanded || browsing !== null ? close() : ((showRecent = true), (expanded = true))}><Icon name="chevron-down" /></button>
      {/if}
      <button class="ic" class:fav title={fav ? "Default folder: click to clear" : "Make this the default folder"} aria-pressed={fav} disabled={!isPath} onclick={toggleDef}><Icon name="heart" solid={fav} /></button>
      <button class="ic" title="Browse folders" onclick={() => (browsing === null ? browse(isPath && dir ? dir : "~").catch(fail) : (browsing = null))}><Icon name="folder-open" /></button>
    </div>
    {#if !desk || expanded || browsing !== null}
    <div class="suggestions">
    {#if browsing !== null}
      <div class="crumb">
        <button class="ic" title="Up" disabled={browsing === "/"} onclick={() => browse(up(browsing!)).catch(fail)}><Icon name="arrow-left" /></button>
        <span title={browsing}>{short(browsing)}</span>
        <button class="use" onclick={() => ((dir = browsing!), close())}>Use this folder</button>
      </div>
    {/if}
    <div class="opts">
      {#if browsing !== null}
        {#each subdirs as d (d)}
          <button onclick={() => browse(d).catch(fail)} title={d}><Icon name="folder-open" /> {d.slice(d.lastIndexOf("/") + 1)}</button>
        {:else}
          <div class="empty">No subfolders</div>
        {/each}
      {:else}
      {#each matches as d (d)}
        <button class:sel={d === dir} onclick={() => ((dir = d), close())} title={d}>{short(d)}</button>
      {:else}
        <div class="empty">{dir ? "No match" : "No recent projects"}</div>
      {/each}
      {/if}
    </div>
    </div>
    {/if}
  </div>
  {#if desk}<div class="label">Agent</div>{/if}
  <div class="agent" role="group" aria-label="Agent">
    {#each choices as choice}
      <button aria-pressed={agent === choice} class:sel={agent === choice}
        onclick={() => { if (agent !== choice) model = ""; agent = choice; }}>
        {#if desk}<AgentMark agent={choice} />{/if}
        {choice === "codex" ? "Codex" : "Claude Code"}
        {#if desk}<span class="radio"></span>{/if}
      </button>
    {/each}
  </div>
  {#if desk}<label for="model">Model <small>Optional</small></label>{/if}
  <div class="model">
    {#if desk}<Icon name="cpu-chip" size={18} />{/if}
    <input id="model" placeholder={desk ? "Use agent default" : agent === "codex" ? "Model (optional, e.g. o3)" : "Model (optional, e.g. haiku)"} bind:value={model} />
  </div>
  {#if desk}<label for="prompt">First prompt <small>Optional</small></label>{/if}
  <textarea id="prompt" rows={desk ? 5 : 2} placeholder={desk ? "What should the agent work on?" : "First prompt (optional)"} bind:value={prompt}
    onkeydown={(e) => e.key === "Enter" && !e.shiftKey && !e.isComposing && (e.preventDefault(), !busy && isPath && go())}></textarea>
  <div class="actions">
    {#if desk}<button class="cancel" disabled={busy} onclick={done}>Cancel</button>{/if}
    <button class="go" disabled={busy || !isPath} onclick={go}>
      {busy ? "Starting…" : agent === "codex" ? "Start Codex" : "Start Claude Code"}
      {#if desk}<span>{@html arrow}</span>{/if}
    </button>
  </div>
</div>

<style>
  .new { display: flex; flex-direction: column; gap: 8px; padding: 0 8px; min-height: 0; overflow-y: auto; }
  input, textarea { background: var(--card); color: var(--text); border: 1px solid var(--line); border-radius: 8px; padding: 6px 8px; font: inherit; resize: none; }
  input:focus, textarea:focus { outline: 0; border-color: var(--lime); }
  .opts { display: flex; flex-direction: column; flex: 1; min-height: 120px; max-height: 260px; overflow-y: auto; scrollbar-width: thin; }
  .opts > * { flex-shrink: 0; } /* rows must not be squashed to 0 px when the list overflows */
  .opts button { text-align: left; background: none; border: 0; color: var(--muted); font: inherit; padding: 4px 6px; border-radius: 6px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opts button:hover { color: var(--text); background: var(--card); }
  .ic.fav { color: var(--lime-text); }
  .opts button.sel { color: var(--lime-text); }
  .agent { display: flex; gap: 4px; }
  .agent button { flex: 1; background: var(--card); color: var(--muted); border: 1px solid var(--line); border-radius: 8px; padding: 5px 8px; font: inherit; cursor: pointer; }
  .agent button.sel { color: var(--lime-text); border-color: var(--lime); }
  .row, .crumb { display: flex; gap: 6px; align-items: center; }
  .row input { flex: 1; min-width: 0; }
  .ic { background: none; border: 0; color: var(--muted); cursor: pointer; padding: 4px; display: flex; }
  .ic:hover:not(:disabled) { color: var(--lime-text); }
  .ic:disabled { opacity: 0.3; cursor: default; }
  .crumb span { flex: 1; min-width: 0; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; }
  .use { background: none; border: 1px solid var(--lime); color: var(--lime-text); border-radius: 6px; padding: 2px 8px; font: inherit; cursor: pointer; }
  .opts button :global(svg) { width: 14px; height: 14px; vertical-align: -2px; }
  .empty { color: var(--muted); text-align: center; padding: 8px 0; }
  .go { background: var(--lime); color: var(--on-lime); border: 0; border-radius: 8px; padding: 7px; font: inherit; font-weight: 600; cursor: pointer; }
  .go:disabled { opacity: 0.4; cursor: default; }
  .project, .model, .actions, .suggestions { display: contents; }
  .desktop { flex: 1; padding: clamp(20px, 6vh, 80px) 18px 32px; gap: 0; scrollbar-width: thin; }
  .desktop > * { flex-shrink: 0; }
  .heading, .crew, .desktop .actions, .desktop .go, .desktop .agent button, .desktop .model { display: flex; align-items: center; gap: 12px; }
  .heading { justify-content: space-between; }
  h1 { font-size: 30px; letter-spacing: -1px; margin: 0; font-weight: 620; }
  .crew { gap: 0; }
  .crew :global(.m) { margin-left: -10px; }
  label, .label { margin: 22px 0 9px; font-weight: 550; }
  small { margin-left: 5px; font-size: 13px; font-weight: 400; color: var(--muted); }
  .desktop .project { display: block; position: relative; }
  .desktop .row, .desktop .model, .desktop textarea, .desktop .agent button { background: var(--card); border: 1px solid var(--line); border-radius: 11px; padding: 14px 16px; }
  .desktop .row:focus-within, .desktop .model:focus-within, .desktop textarea:focus { border-color: var(--lime); }
  .desktop input { flex: 1; min-width: 0; padding: 0; border: 0; }
  .desktop ::placeholder { color: var(--muted); }
  .desktop .suggestions { display: block; position: absolute; top: calc(100% + 6px); left: 0; right: 0; z-index: 2; background: var(--lift); padding: 6px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 40px #0009; }
  .desktop .opts { min-height: 0; max-height: min(260px, 35vh); }
  .desktop .opts button { padding: 10px 12px; color: var(--text); }
  .desktop .opts button:hover, .desktop .cancel:hover { background: var(--btn); }
  .desktop .agent { gap: 10px; }
  .desktop .agent button { color: var(--text); font-weight: 550; padding-block: 18px; }
  .desktop .agent button:hover { background: var(--lift); }
  .desktop .agent button.sel { border-color: var(--lime); background: color-mix(in srgb, var(--lime) 8%, var(--bg)); }
  .radio { box-sizing: border-box; margin-left: auto; width: 16px; height: 16px; border: 1px solid var(--muted); border-radius: 50%; }
  .sel .radio { border: 5px solid var(--lime); }
  .desktop textarea { line-height: 1.5; resize: vertical; }
  .desktop .actions { justify-content: flex-end; margin-top: 24px; }
  .desktop .go, .cancel { padding: 12px 18px; border-radius: 9px; }
  .cancel { background: none; color: inherit; border: none; font: inherit; cursor: pointer; }
  .go span { display: flex; width: 18px; }
  .desktop .go:hover:not(:disabled) { background: color-mix(in srgb, var(--lime) 80%, white); }
</style>
