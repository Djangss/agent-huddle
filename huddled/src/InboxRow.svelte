<script lang="ts">
  import { ciWord } from "./detail";
  import { age, gist } from "./inbox";
  import { glance } from "./glance";
  import Mascot from "./Mascot.svelte";
  import { nick } from "./names";
  import AgentName from "./AgentName.svelte";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  // One agent in the list of the desktop web page: who, on what, and what matters now. Requests are answered in the detail.
  let { s, now, open, fresh = false, flash, selected = false, bye = false }: { s: Session; now: number; open: () => void; fresh?: boolean; flash?: string; selected?: boolean; bye?: boolean } = $props();
  const need = $derived(s.chips[0]?.family === "need" ? s.chips[0] : null);
  const task = $derived(s.voice ?? s.task ?? s.dir);
  const kind = $derived(need && (s.pending ? { plan: "Plan", choice: "Choice", perm: "Permission", risky: "Permission" }[s.pending.kind] : need.label));
  const pr = $derived(s.pr_watch.view);
  // Working rows: goal + step; other rows keep gist (a done reply's first line says more).
  const line = $derived(s.state === "working" && !s.pending ? glance(s, now) : null);
  const live = $derived(s.subs.filter((g) => !g.ended_at)); // its running subagents, as minis before the line
  const status = $derived(s.state === "error" ? "Error" : pr?.state === "open" && pr.ci ? ciWord({ ...pr, failed: [] }) : s.pr ? `PR ${s.pr.state ?? `#${s.pr.number}`}` : "");
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the button inside is what the keyboard reaches) -->
<div class="irow" class:selected class:bye class:fresh data-sid={need ? s.id : undefined} data-drop={s.id} data-menu={s.id} data-state={s.state} data-need={need?.icon} onclick={open}>
  <button class="open" aria-current={selected || undefined} aria-label={`Open ${nick(s)} · ${task}`}></button>
  <Mascot id={s.id} state={s.state} need={need?.icon} size={44} {s} {flash} {bye} title={`${nick(s)} · ${task}`} />
  <span class="t cut"><AgentName {s} row><b>{nick(s)}</b></AgentName> {#if s.drafts?.reply?.trim()}<span class="draft" title="Unsent draft"><Icon name="pencil-square" size={12} /></span>{/if} {task}</span>
  <span class="age">{#if fresh}<i class="new" role="img" aria-label="New reply" title="New reply"></i>{:else if s.state === "working"}<i class="busy" role="img" aria-label="Working" title="Working"></i>{/if}{age(s.updated_at, now)}</span>
  <span class="l cut">{#if !flash && live.length}<span class="minis">{#each live.slice(0, 4) as g (g.id)}<Mascot id={g.id} state="working" size={16} />{/each}</span>{/if}{#if !flash && line}<b class="goal">{line.goal}</b> {line.rest}{:else}{flash ?? gist(s)}{/if}</span>
  {#if kind}<span class="kind">{kind}</span>{:else if status}<span class="st {s.state === 'error' ? 'failed' : (pr?.state === 'open' && pr.ci) || ''}">{status}</span>{/if}
</div>

<style>
  .irow { position: relative; box-sizing: border-box; display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; gap: 0 10px; align-items: center; width: 100%; padding: 8px; background: none; border: 0; border-radius: 10px; font: inherit; line-height: 1.45; color: var(--text); text-align: left; cursor: pointer; }
  .irow:hover { background: var(--card); }
  .irow.selected { background: var(--lift); }
  .irow.bye { opacity: 0; transition: opacity 400ms; pointer-events: none; }
  .open { position: absolute; inset: 0; width: 100%; background: none; border: 0; border-radius: inherit; cursor: pointer; }
  .open:focus-visible { outline: 2px solid var(--lime); outline-offset: -2px; }
  .irow > :global(.m) { grid-row: span 2; }
  .cut { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .t { color: var(--soft); }
  .t b { color: var(--text); font-weight: 600; margin-right: 2px; }
  .fresh .t, .fresh .t b { color: var(--text); font-weight: 700; }
  .l { color: var(--muted); font-size: 13px; }
  .goal { color: var(--text); font-weight: 600; }
  .minis { display: inline-flex; gap: 2px; margin-right: 6px; vertical-align: -3px; }
  .minis { pointer-events: none; display: inline-flex; gap: 2px; margin-right: 6px; vertical-align: -3px; }
  .fresh .l { color: var(--text); }
  .age { display: flex; align-items: center; justify-content: flex-end; gap: 6px; color: var(--muted); font-size: 12px; }
  .age i { width: 8px; height: 8px; border-radius: 50%; }
  .new { background: var(--lime); }
  .busy { background: var(--working); animation: busy 1s infinite alternate; }
  @keyframes busy { to { opacity: 0.25; } }
  .kind { justify-self: end; max-width: 130px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; background: var(--need); color: var(--on-need); border-radius: 99px; padding: 0 8px; font-size: 12px; font-weight: 600; line-height: 19px; }
  .st { justify-self: end; color: var(--muted); font-size: 12px; white-space: nowrap; }
  .st.passed { color: var(--ok); }
  .st.running { color: var(--warn); }
  .st.failed { color: var(--bad-text); }
  @media (prefers-reduced-motion: reduce) { .busy { animation: none; } }
</style>
