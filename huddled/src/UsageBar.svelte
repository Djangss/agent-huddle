<script lang="ts">
  import { usageView } from "./usage";
  import AgentTag from "./AgentTag.svelte";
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
  const rows = (h: Limit | null | undefined, w: Limit | null | undefined) => [
    { name: "5h", l: h, week: false },
    { name: "week", l: w, week: true },
  ];
  // The Codex block (and the labels) only once a Codex turn reported its limits.
  const codex = $derived(!!(usage?.codex_five_hour || usage?.codex_seven_day));
  const blocks = $derived([
    { agent: null, rows: rows(usage?.five_hour, usage?.seven_day) },
    ...(codex ? [{ agent: "codex", rows: rows(usage?.codex_five_hour, usage?.codex_seven_day) }] : []),
  ]);
</script>

<div class="usage" class:tight aria-label="Account usage limits">
  {#each blocks as b}
  {#if codex}<div class="who"><AgentTag s={b} /></div>{/if}
  {#each b.rows as r}
    {@const v = usageView(r.l, now)}
    <div class="row" class:dim={v.dim} title={tight ? v.age || reset(r.l, r.week) || undefined : undefined}>
      <span class="name">{r.name}</span>
      <span class="track"><span class="fill {v.level}" style:width="{v.pct ?? 0}%"></span></span>
      <span class="pct">{v.pct == null ? "—" : `${v.pct}%`}</span>
      <span class="reset">{v.age || reset(r.l, r.week)}</span>
    </div>
  {/each}
  {/each}
</div>

<style>
  .usage { margin: 8px 8px 0; padding: 8px 10px 0; border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 4px; font-size: 11.5px; }
  .who { line-height: 1; margin-top: 2px; }
  .row { display: flex; align-items: center; gap: 8px; color: var(--muted); }
  .row.dim { opacity: 0.55; }
  .name { min-width: 34px; flex: none; }
  .track { flex: 1; height: 5px; background: var(--btn); border-radius: 3px; overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 3px; transition: width 400ms ease-out; }
  .fill.ok { background: var(--lime); }
  .fill.warn { background: var(--warn); }
  .fill.bad { background: var(--bad); }
  .pct { min-width: 34px; text-align: right; color: var(--text); flex: none; }
  .tight .reset { display: none; } /* the sidebar: on hover */
  .reset { min-width: 96px; text-align: right; flex: none; white-space: nowrap; }
</style>
