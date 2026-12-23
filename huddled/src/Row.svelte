<script lang="ts">
  import { invoke, web } from "./transport";
  import Chips from "./Chips.svelte";
  import Footer from "./Footer.svelte";
  import Icon from "./Icon.svelte";
  import Queued from "./Queued.svelte";
  import Mic from "./Mic.svelte";
  import Mascot from "./Mascot.svelte";
  import StatePill from "./StatePill.svelte";
  import { hop, pop } from "./pop";
  import ReplySlot from "./ReplySlot.svelte";
  import { hoverCard, ui } from "./ui.svelte";
  import { nick } from "./names";
  import AgentName from "./AgentName.svelte";
  import type { Session } from "./types";
  let { s, open, fail, flash, selected = false, bye = false }: { s: Session; open: () => void; fail: (e: unknown) => void; flash?: string; selected?: boolean; bye?: boolean } = $props();
  const where = $derived(s.voice ?? (s.task ? `${s.dir} · ${s.task}` : s.dir));
  const title = $derived(`${nick(s)} · ${where}`);
  const tag = $derived(s.chips.find((c) => c.family === "status"));
  const live = $derived(s.subs.filter((g) => !g.ended_at));
  let hover = $state(false);
  let confirm = $state(false);
  let timer: ReturnType<typeof setTimeout>;
  function close(e: MouseEvent) {
    e.stopPropagation();
    if (!confirm) {
      confirm = true;
      timer = setTimeout(() => (confirm = false), 3000);
      return;
    }
    clearTimeout(timer);
    confirm = false;
    invoke("close_session", { id: s.id }).catch(fail);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="row" class:selected class:bye data-drop={s.id} data-menu={s.id} data-state={s.state} onclick={open} onpointerenter={(e) => ((hover = true), hoverCard(s.id, e.currentTarget))} onpointerleave={() => ((hover = false), ui.hover === s.id && (ui.hover = null))}>
  <Mascot id={s.id} state={s.state} size={44} {s} {flash} {bye} {title} />
  <div class="body">
    <div class="line" class:long={tag && tag.label.length > 16}>
      <span class="name"><AgentName {s} row><b class="nick">{nick(s)}</b></AgentName> {#if s.drafts?.reply?.trim()}<span class="draft" title="Unsent draft"><Icon name="pencil-square" size={12} /></span>{/if} <span class="where">{where}</span></span>
      <StatePill {s} />
      {#if tag}<Chips chips={[tag]} {fail} />{/if}
      <Mic {s} {fail} />
      {#if !web}<button class="go" title="Jump to terminal" onclick={(e) => (e.stopPropagation(), invoke("jump", { id: s.id }).catch(fail))}><Icon name="arrow-top-right-on-square" size={16} /></button>{/if}
      {#if web}<button class="go" title="Actions" onclick={(e) => (e.stopPropagation(), e.currentTarget.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: e.clientX, clientY: e.clientY })))}><Icon name="ellipsis-horizontal" size={16} /></button>{:else}<button class="go" class:danger={confirm} title={s.voice ? "Stop agent" : "Close session"} onclick={close}>{#if confirm}Close{:else}<Icon name="x-mark" size={16} />{/if}</button>{/if}
    </div>
    {#if live.length}<div class="subs">{#each live.slice(0, 4) as g (g.id)}<span title="{g.kind}: {g.desc}" in:pop out:hop><Mascot id={g.id} state="working" size={16} /></span>{/each}</div>{/if}
    <Queued {s} {fail} />
    <Footer {s} {fail} />
    <ReplySlot {s} {fail} {hover} />
  </div>
</div>

<style>
  .row { display: flex; gap: 10px; align-items: flex-start; background: var(--card); border-radius: 10px; padding: 8px 10px; border-left: 3px solid var(--st, transparent); cursor: pointer; animation: slide 250ms ease-out; }
  .row.bye { animation: bye 400ms ease-in forwards; pointer-events: none; }
  .row:hover { background: var(--lift); }
  .row.selected { background: var(--lift); }
  .body { flex: 1; min-width: 0; position: relative; } /* the floating Reply field anchors to it */
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .line :global(.chips) { margin: 0; flex: 0 1 auto; min-width: 0; overflow: hidden; }
  .name { font-weight: 700; min-width: 6ch; flex: 1 1 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* A phone: a long tag goes on its own line, it squeezed the name and the state. */
  @media (max-width: 480px) {
    :global(.web) .line.long { flex-wrap: wrap; row-gap: 0; }
    :global(.web) .line.long :global(.chips) { order: 1; flex-basis: 100%; }
  }
  .go { display: inline-flex; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px; border-radius: 6px; flex: none; }
  .go.danger { color: #fff; background: var(--danger); font: inherit; font-size: 12px; padding: 0 6px; }
  .go:hover { color: var(--text); background: var(--btn); }
  .subs { display: flex; gap: 3px; margin-top: 3px; }
  @keyframes slide { from { opacity: 0; transform: translateX(24px); } }
  @keyframes bye { to { opacity: 0; transform: scale(0.92); } }
  @media (prefers-reduced-motion: reduce) { .row, .row.bye { animation: none; } }
</style>
