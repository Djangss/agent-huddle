<script lang="ts">
  import Chips from "./Chips.svelte";
  import Footer from "./Footer.svelte";
  import Icon from "./Icon.svelte";
  import Queued from "./Queued.svelte";
  import RowActions from "./RowActions.svelte";
  import Mascot from "./Mascot.svelte";
  import StatePill from "./StatePill.svelte";
  import { hop, pop } from "./pop";
  import ReplySlot from "./ReplySlot.svelte";
  import { hoverCard, ui } from "./ui.svelte";
  import { nick } from "./names";
  import AgentName from "./AgentName.svelte";
  import type { Session } from "./types";
  let { s, open, fail, flash, selected = false, bye = false }: { s: Session; open: () => void; fail: (e: unknown) => void; flash?: string; selected?: boolean; bye?: boolean } = $props();
  const where = $derived(s.voice ?? s.task ?? s.dir); // the heading above names the project
  const title = $derived(`${nick(s)} · ${where}`);
  const tag = $derived(s.chips.find((c) => c.family === "status"));
  const live = $derived(s.subs.filter((g) => !g.ended_at));
  let hover = $state(false);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="row" class:selected class:bye data-drop={s.id} data-menu={s.id} data-state={s.state} onclick={open} onpointerenter={(e) => ((hover = true), hoverCard(s.id, e.currentTarget))} onpointerleave={() => ((hover = false), ui.hover === s.id && (ui.hover = null))}>
  <Mascot id={s.id} state={s.state} size={44} {s} {flash} {bye} {title} />
  <div class="body">
    <div class="line">
      <span class="name"><AgentName {s} row><b class="nick">{nick(s)}</b></AgentName> {#if s.drafts?.reply?.trim()}<span class="draft" title="Unsent draft"><Icon name="pencil-square" size={12} /></span>{/if} <span class="where">{where}</span></span>
      <StatePill {s} />
      <RowActions {s} {fail} />
    </div>
    <Queued {s} {fail} />
    <Footer {s} {fail}>
      {#snippet tags()}
        {#if live.length}<span class="subs">{#each live.slice(0, 4) as g (g.id)}<span title="{g.kind}: {g.desc}" in:pop out:hop><Mascot id={g.id} state="working" size={16} /></span>{/each}</span>{/if}
        {#if tag}<Chips chips={[tag]} {fail} />{/if}
      {/snippet}
      <ReplySlot {s} {fail} {hover} />
    </Footer>
  </div>
</div>

<style>
  .row { display: flex; gap: 10px; align-items: flex-start; background: var(--card); border-radius: 10px; padding: 8px 10px; border-left: 3px solid var(--st, transparent); cursor: pointer; animation: slide 250ms ease-out; }
  .row.bye { animation: bye 400ms ease-in forwards; pointer-events: none; }
  .row:hover { background: var(--lift); }
  .row.selected { background: var(--lift); }
  .body { flex: 1; min-width: 0; position: relative; } /* the floating Reply field anchors to it */
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .name { font-weight: 700; min-width: 6ch; flex: 1 1 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .subs { display: inline-flex; gap: 3px; }
  @keyframes slide { from { opacity: 0; transform: translateX(24px); } }
  @keyframes bye { to { opacity: 0; transform: scale(0.92); } }
  @media (prefers-reduced-motion: reduce) { .row, .row.bye { animation: none; } }
</style>
