<script lang="ts">
  import Pr from "./Pr.svelte";
  import type { Session } from "./types";
  // Every open PR of the agent, the one it works on first.
  let { s, fail }: { s: Session; fail?: (e: unknown) => void } = $props();
  const open = $derived([s.pr_watch, ...(s.pr_more ?? [])].flatMap((w) => (w.view?.state === "open" ? [{ w, v: w.view }] : [])));
  const ready = $derived(open.filter((p) => p.v.merge).length);
</script>

{#if open.length > 1}<div class="sum">{open.length} open PRs · {ready === open.length ? "all ready to merge" : ready ? `${ready} ready to merge` : "none ready to merge"}</div>{/if}
{#each open as p (p.v.url)}<Pr {s} w={p.w} v={p.v} {fail} />{/each}

<style>
  .sum { color: var(--muted); font-size: 12px; }
</style>
