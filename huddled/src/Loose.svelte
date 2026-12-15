<script lang="ts">
  import type { Loose } from "./types";
  // Work left behind in one project: read-only, the daemon decides what counts (huddle_core::git).
  let { list }: { list: Loose[] } = $props();
  const age = (t: number | null) => {
    const d = t ? Math.floor((Date.now() / 1000 - t) / 86400) : 0;
    return d > 0 ? ` · ${d} d ago` : "";
  };
</script>

<ul class="loose">
  {#each list as l (l.kind + l.name + l.path)}
    <li title={l.path ?? l.name}><b>{l.name}</b><span>{l.text}{age(l.at)}</span></li>
  {/each}
</ul>

<style>
  .loose { list-style: none; margin: 0; padding: 6px 10px; background: #111; border-radius: 8px; display: flex; flex-direction: column; gap: 3px; font-size: 12px; user-select: text; }
  li { display: flex; gap: 10px; min-width: 0; }
  b { flex: 1; min-width: 0; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  span { flex: none; color: var(--muted); }
</style>
