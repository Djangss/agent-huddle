<script lang="ts">
  import { usageView } from "./usage";
  import type { Limit, Usage } from "./types";
  // `active` = the window is visible: the clock re-renders every 60 s only then, never as a background timer.
  let { usage, active, tight = false }: { usage: Usage | null; active: boolean; tight?: boolean } = $props();
  let now = $state(Math.floor(Date.now() / 1000));
  $effect(() => {
    if (!active) return;
    now = Math.floor(Date.now() / 1000);
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 60_000);
    return () => clearInterval(t);
  });
  const reset = (l: Limit | null | undefined, week: boolean) => {
    if (!l || l.resets_at <= now) return "";
    const d = new Date(l.resets_at * 1000);
    const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return `reset ${week ? `${d.toLocaleDateString([], { weekday: "short" })} ` : ""}${hm}`;
  };
  const rows = $derived([
    { name: "5h", l: usage?.five_hour, week: false },
    { name: "week", l: usage?.seven_day, week: true },
  ]);
</script>

<div class="usage" class:tight aria-label="Account usage limits">
  {#each rows as r}
    {@const v = usageView(r.l, now)}
    <div class="row" class:dim={v.dim} title={tight ? v.age || reset(r.l, r.week) || undefined : undefined}>
      <span class="name">{r.name}</span>
      <span class="track"><span class="fill {v.level}" style:width="{v.pct ?? 0}%"></span></span>
      <span class="pct">{v.pct == null ? "—" : `${v.pct}%`}</span>
      <span class="reset">{v.age || reset(r.l, r.week)}</span>
    </div>
  {/each}
</div>

<style>
  .usage { margin: 8px 8px 0; padding: 8px 10px 0; border-top: 1px solid #2e2e2e; display: flex; flex-direction: column; gap: 4px; font-size: 11.5px; }
  .row { display: flex; align-items: center; gap: 8px; color: var(--muted); }
  .row.dim { opacity: 0.55; }
  .name { min-width: 34px; flex: none; }
  .track { flex: 1; height: 5px; background: #333; border-radius: 3px; overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 3px; transition: width 400ms ease-out; }
  .fill.ok { background: var(--lime); }
  .fill.warn { background: #f5a623; }
  .fill.bad { background: #ef5350; }
  .pct { min-width: 34px; text-align: right; color: var(--text); flex: none; }
  .tight .reset { display: none; } /* the sidebar: on hover */
  .reset { min-width: 96px; text-align: right; flex: none; white-space: nowrap; }
</style>
