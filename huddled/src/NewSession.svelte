<script lang="ts">
  import { homeDir, invoke, web } from "./transport";
  import { onMount, tick, untrack } from "svelte";
  import { spliced } from "./mic";
  import { keyName, ui, startMic, stopMic } from "./ui.svelte";
  import { action, pressed } from "./keys";
  import Icon from "./Icon.svelte";
  import AgentMark from "./AgentMark.svelte";
  import Mascot from "./Mascot.svelte";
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
  // Dictation, as in a reply (Reply.svelte). No session yet: the words come back to `prompt`, never to a draft.
  const me = Symbol();
  const mic = $derived(ui.mic?.by === me ? ui.mic : null);
  const listening = $derived(!!mic);
  const shown = $derived(mic ? spliced(mic).join("") : prompt);
  let field: HTMLTextAreaElement;
  let gone = false;
  $effect(() => () => { gone = true; if (ui.mic?.by === me) stopMic(fail, false); });
  const finish = async (keep = true) => {
    const at = await stopMic(fail, keep);
    await tick();
    if (at !== null && !gone) field.setSelectionRange(at, at);
    return at !== null;
  };
  const dictate = async () => {
    if (mic) return finish();
    const at = field.selectionStart, end = field.selectionEnd;
    if (!web || matchMedia("(hover: hover)").matches) field.focus(); // on a touch screen the keyboard would open over the words
    await startMic("", prompt.slice(0, at), prompt.slice(end), me, fail, (t) => (prompt = t));
    if (gone && ui.mic?.by === me) stopMic(fail, false); // closed while another recording was still ending
  };
  // The dictation key (App) stops this form's recording.
  $effect(() => {
    if (ui.talk && mic) (ui.talk = null), untrack(dictate);
  });
  // While it listens: Esc throws the recording away from anywhere in the form, Enter stops and starts, m stops. Other fields and buttons keep their keys.
  const micKeys = (e: KeyboardEvent) => {
    const stop = action(ui.keys, pressed(e)) === "m" && !e.repeat;
    if (!mic || (e.key !== "Enter" && e.key !== "Escape" && !stop)) return;
    if (e.key !== "Escape" && e.target !== field && (e.target as HTMLElement).closest("input, textarea, button")) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Enter") submit();
    else finish(stop);
  };
  const submit = async () => {
    if (mic && !(await finish())) return; // what went wrong is on screen: the words wait in the field
    if (!gone && !busy && isPath) go();
  };
</script>

<svelte:window onkeydowncapture={micKeys} onpointerdown={(e) => { if (desk && project && !project.contains(e.target as Node)) close(); }} />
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
      <input id="project-dir" class="field" placeholder="Search projects or type a path (/…, ~/…)" bind:value={dir}
        onclick={() => { expanded = true; showRecent = isPath; browsing = null; }}
        oninput={() => { expanded = true; showRecent = false; browsing = null; }} />
      {#if desk}
        <button class="ghost ic" title="Project suggestions" aria-expanded={expanded || browsing !== null}
          onclick={() => expanded || browsing !== null ? close() : ((showRecent = true), (expanded = true))}><Icon name="chevron-down" /></button>
      {/if}
      <button class="ghost ic" class:on={fav} title={fav ? "Default folder: click to clear" : "Make this the default folder"} aria-pressed={fav} disabled={!isPath} onclick={toggleDef}><Icon name="heart" solid={fav} /></button>
      <button class="ghost ic" title="Browse folders" onclick={() => (browsing === null ? browse(isPath && dir ? dir : "~").catch(fail) : (browsing = null))}><Icon name="folder-open" /></button>
    </div>
    {#if !desk || expanded || browsing !== null}
    <div class="suggestions" class:popup={desk}>
    {#if browsing !== null}
      <div class="crumb">
        <button class="ghost ic" title="Up" disabled={browsing === "/"} onclick={() => browse(up(browsing!)).catch(fail)}><Icon name="arrow-left" /></button>
        <span title={browsing}>{short(browsing)}</span>
        <button class="btn" onclick={() => ((dir = browsing!), close())}>Use this folder</button>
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
    <input id="model" class="field" placeholder={desk ? "Use agent default" : agent === "codex" ? "Model (optional, e.g. o3)" : "Model (optional, e.g. haiku)"} bind:value={model} />
  </div>
  {#if desk}<label for="prompt">First prompt <small>Optional</small></label>{/if}
  <div class="prompt">
    <textarea id="prompt" class="field" class:listening bind:this={field} bind:value={() => shown, (v) => (prompt = v)} readonly={listening} rows={desk ? 5 : 2} placeholder={mic ? (mic.seq ? "Listening…" : "Starting…") : desk ? "What should the agent work on?" : "First prompt (optional)"}
      onkeydown={(e) => e.key === "Enter" && !e.shiftKey && !e.isComposing && (e.preventDefault(), submit())} {@attach (el) => { void shown; if (listening) el.scrollTop = el.scrollHeight; }}></textarea>
    {#if ui.speech}<button type="button" class="ghost mic" class:on={listening} disabled={busy || mic?.ending} aria-pressed={listening} title={listening ? `Stop (${keyName("m")}), Esc discards` : `Dictate (${keyName("m")})`} aria-label={listening ? "Stop dictating" : "Dictate"} onmousedown={(e) => e.preventDefault()} onclick={dictate}><Icon name="microphone" size={16} /></button>{/if}
    {#if web && mic}
      <!-- A touch screen has no Esc, and shows no tooltip. -->
      <div class="hears popup"><span role="status">{mic.ending ? "Writing the last words" : mic.seq ? "Listening" : "Starting: wait to speak"}. Your voice goes to Anthropic.</span><button type="button" class="btn" disabled={mic.ending} onclick={() => finish(false)}>Discard</button></div>
    {/if}
  </div>
  <div class="actions">
    {#if desk}<button class="ghost cancel" disabled={busy} onclick={done}>Cancel</button>{/if}
    <button class="btn primary go" disabled={busy || !isPath} onclick={submit}>
      {busy ? "Starting…" : agent === "codex" ? "Start Codex" : "Start Claude Code"}
      {#if desk}<Icon name="arrow-right" size={18} />{/if}
    </button>
  </div>
</div>

<style>
  .new { display: flex; flex-direction: column; gap: 8px; padding: 0 8px; min-height: 0; overflow-y: auto; }
  textarea { flex: 1; min-width: 0; resize: none; }
  .prompt { position: relative; display: flex; gap: 6px; align-items: flex-end; }
  .opts { display: flex; flex-direction: column; flex: 1; min-height: 120px; max-height: 260px; overflow-y: auto; scrollbar-width: thin; }
  .opts > * { flex-shrink: 0; } /* rows must not be squashed to 0 px when the list overflows */
  .opts button { text-align: left; background: none; border: 0; color: var(--muted); font: inherit; padding: 4px 6px; border-radius: 6px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opts button:hover { color: var(--text); background: var(--card); }
  .opts button.sel { color: var(--lime-text); }
  .agent { display: flex; gap: 4px; }
  .agent button { flex: 1; background: var(--card); color: var(--muted); border: 1px solid var(--line); border-radius: 8px; padding: 5px 8px; font: inherit; cursor: pointer; }
  .agent button.sel { color: var(--lime-text); border-color: var(--lime); }
  .row, .crumb { display: flex; gap: 6px; align-items: center; }
  .row input { flex: 1; min-width: 0; }
  .ic { padding: 4px; }
  .crumb span { flex: 1; min-width: 0; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; }
  .opts button :global(svg) { width: 14px; height: 14px; vertical-align: -2px; }
  .empty { color: var(--muted); text-align: center; padding: 8px 0; }
  .go { padding-block: 7px; } /* the end of a form */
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
  .desktop .row:focus-within, .desktop .model:focus-within, .desktop textarea:focus { border-color: var(--lime-text); }
  .desktop input { flex: 1; min-width: 0; padding: 0; border: 0; background: none; }
  .desktop .suggestions { display: block; position: absolute; top: calc(100% + 6px); left: 0; right: 0; z-index: 2; }
  .desktop .opts { min-height: 0; max-height: min(260px, 35vh); }
  .desktop .opts button { padding: 10px 12px; color: var(--text); }
  .desktop .opts button:hover { background: var(--btn); }
  .desktop .agent { gap: 10px; }
  .desktop .agent button { color: var(--text); font-weight: 550; padding-block: 18px; }
  .desktop .agent button:hover { background: var(--lift); }
  .desktop .agent button.sel { border-color: var(--lime); background: color-mix(in srgb, var(--lime) 8%, var(--bg)); }
  .radio { box-sizing: border-box; margin-left: auto; width: 16px; height: 16px; border: 1px solid var(--muted); border-radius: 50%; }
  .sel .radio { border: 5px solid var(--lime); }
  .desktop textarea { line-height: 1.5; resize: vertical; }
  .desktop .actions { justify-content: flex-end; margin-top: 24px; }
  .desktop .go, .cancel { padding: 12px 18px; border-radius: 9px; }
  .cancel { color: var(--text); }
</style>
