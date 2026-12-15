<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Loose, LooseView } from "./types";
  // Work left behind in one project; the daemon decides what counts (huddle_core::git). × only hides a line, until that work
  // changes: nothing in git is touched. `hide(null)` shows the hidden ones again.
  let { view, hide }: { view: LooseView; hide: (item: Loose | null) => void } = $props();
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
</ul>

<style>
  .loose { list-style: none; margin: 0; padding: 6px 10px; background: #111; border-radius: 8px; display: flex; flex-direction: column; gap: 3px; font-size: 12px; user-select: text; }
  li { display: flex; align-items: center; gap: 8px; min-width: 0; }
  b { flex: 1; min-width: 0; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  span { flex: none; color: var(--muted); }
  button { display: inline-flex; align-items: center; justify-content: center; flex: none; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 4px; border-radius: 6px; font: inherit; }
  button:hover { color: var(--text); background: #333; }
</style>
