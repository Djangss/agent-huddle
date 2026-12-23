<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Loose, LooseView, Merged } from "./types";
  // Work left behind in one project; the daemon decides what counts (huddle_core::git). × only hides a line, until that work
  // changes: nothing in git is touched. `hide(null)` shows the hidden ones again.
  // `clean` deletes merged branches and their worktrees; the daemon checks each again and refuses one that differs from `asked`.
  let { view, hide, clean }: { view: LooseView; hide: (item: Loose | null) => void; clean: (items: Merged[]) => Promise<unknown> } = $props();
  const safe = $derived(view.merged.filter((m) => !m.kept));
  /** What the open confirmation lists: a copy, so a refresh cannot change it under the pointer. */
  let asked = $state.raw<Merged[] | null>(null);
  let busy = $state(false);
  async function go() {
    if (!asked || busy) return;
    busy = true;
    await clean(asked);
    busy = false;
    asked = null;
  }
  const age = (t: number | null) => {
    const d = t ? Math.floor((Date.now() / 1000 - t) / 86400) : 0;
    return d > 0 ? ` · ${d} d ago` : "";
  };
</script>

<ul class="loose">
  {#each view.list as l (l.kind + l.name + l.path)}
    <li title={l.path ?? l.name}><b>{l.name}</b><span>{l.text}{age(l.at)}</span><button title="Hide until it changes (deletes nothing)" aria-label="Hide {l.name}" onclick={() => hide(l)}><Icon name="x-mark" size={12} /></button></li>
  {/each}
  {#if view.hidden}<li><button class="back" onclick={() => hide(null)}>{view.hidden} hidden · show again</button></li>{/if}
  {#if view.merged.length}
    <li class="head"><b>Merged</b>{#if safe.length > 1 && !asked}<button class="act" onclick={() => (asked = safe)}>Clean up all {safe.length}</button>{/if}</li>
    {#if asked}
      <li class="ask" role="group" aria-label="Confirm clean up">
        <div>Delete from this computer:</div>
        {#each asked as m (m.name)}
          <div class="goes">
            <div>Branch <b>{m.name}</b> <code>{m.sha.slice(0, 7)}</code></div>
            {#if m.path}<div>Folder <code>{m.path}</code>, build output included</div>{/if}
            {#if m.files.length}<div class="warn">Files git ignores, not saved anywhere else: <code>{m.files.join(", ")}</code></div>{/if}
          </div>
        {/each}
        <div class="pills"><button class="del" disabled={busy} onclick={go}>{busy ? "Deleting…" : `Delete ${asked.length === 1 ? "it" : `these ${asked.length}`}`}</button><button class="act" disabled={busy} onclick={() => (asked = null)}>Cancel</button></div>
      </li>
    {:else}
      {#each view.merged as m (m.name)}
        <li title={m.path ?? m.name}><b>{m.name}</b>{#if m.kept}<span class="why" title={m.kept}>kept: {m.kept}</span>{:else}<button class="act" aria-label="Clean up {m.name}" onclick={() => (asked = [m])}>Clean up</button>{/if}</li>
      {/each}
    {/if}
  {/if}
</ul>

<style>
  .loose { list-style: none; margin: 0; padding: 6px 10px; background: var(--well); border-radius: 8px; display: flex; flex-direction: column; gap: 3px; font-size: 12px; user-select: text; }
  li { display: flex; align-items: center; gap: 8px; min-width: 0; }
  b { flex: 1; min-width: 0; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  span { flex: none; color: var(--muted); }
  button { display: inline-flex; align-items: center; justify-content: center; flex: none; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 4px; border-radius: 6px; font: inherit; }
  button:hover { color: var(--text); background: var(--btn); }
  .head { margin-top: 4px; color: var(--muted); }
  .why { flex: 0 1 auto; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .act { background: var(--btn); color: var(--text); padding: 2px 8px; }
  .ask { flex-direction: column; align-items: stretch; gap: 6px; max-height: 50vh; overflow-y: auto; scrollbar-width: thin; }
  .goes { padding-left: 8px; border-left: 2px solid var(--bad); overflow-wrap: anywhere; }
  .goes b { white-space: normal; }
  .warn { color: var(--bad-text); }
  .pills { display: flex; gap: 6px; }
  .del, .del:hover { background: var(--danger); color: #fff; font-weight: 600; padding: 2px 10px; }
  button:disabled { opacity: 0.6; cursor: default; }
</style>
