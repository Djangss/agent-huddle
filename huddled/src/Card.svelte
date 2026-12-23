<script lang="ts">
  import { invoke, web } from "./transport";
  import Chips from "./Chips.svelte";
  import Footer from "./Footer.svelte";
  import Icon from "./Icon.svelte";
  import { plain } from "./md";
  import { glance } from "./glance";
  import Mic from "./Mic.svelte";
  import Mascot from "./Mascot.svelte";
  import Ask from "./Ask.svelte";
  import Todo from "./Todo.svelte";
  import Queued from "./Queued.svelte";
  import Perm from "./Perm.svelte";
  import ReplySlot from "./ReplySlot.svelte";
  import StatePill from "./StatePill.svelte";
  import { hop, pop } from "./pop";
  import { nick } from "./names";
  import AgentName from "./AgentName.svelte";
  import type { Session } from "./types";
  import { hoverCard, ui } from "./ui.svelte";
  let { s, open, answer, flash, fail, selected = false, bye = false }: { s: Session; open: () => void; answer: (id: string, choice: string) => void; fail: (e: unknown) => void; flash?: string; selected?: boolean; bye?: boolean } = $props();
  const wide = $derived(ui.size !== "custom");
  const where = $derived(s.voice ?? (s.task ? `${s.dir} · ${s.task}` : s.dir));
  const title = $derived(`${nick(s)} · ${where}`);
  const need = $derived(s.chips[0]?.family === "need" ? s.chips[0] : null);
  const tags = $derived(s.chips.filter((c) => c.family !== "info").slice(0, 3));
  const line = $derived(need || flash ? null : glance(s));
  const live = $derived(s.subs.filter((g) => !g.ended_at));
  let hover = $state(false);
  const pct = $derived(s.total ? (s.done / s.total) * 100 : 0);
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
<div class="card" class:attn={!!need} class:selected class:bye data-sid={s.id} data-drop={s.id} data-menu={s.id} data-state={s.state} data-need={need?.icon} onclick={open} onpointerenter={(e) => ((hover = true), hoverCard(s.id, e.currentTarget))} onpointerleave={() => ((hover = false), ui.hover === s.id && (ui.hover = null))}>
  <Mascot id={s.id} state={s.state} need={need?.icon} size={web ? 44 : 64} {s} {flash} {bye} {title} />
  <div class="body">
    <div class="head"><span class="name"><AgentName {s} row><b class="nick">{nick(s)}</b></AgentName> {#if s.drafts?.reply?.trim()}<span class="draft" title="Unsent draft"><Icon name="pencil-square" size={12} /></span>{/if} <span class="where">{where}</span></span>{#if s.state !== "waiting"}<StatePill {s} />{/if}</div>
    <Chips chips={tags} {fail} />
    {#if live.length && wide}
      <div class="subrows">
        {#each live as g (g.id)}<div title="{g.kind}: {g.desc}" in:pop out:hop><Mascot id={g.id} state="working" size={14} /> <b>{g.kind}</b> {g.desc}</div>{/each}
      </div>
    {:else if live.length}
      <div class="minis">
        {#each live.slice(0, 3) as g (g.id)}<span title="{g.kind}: {g.desc}" in:pop out:hop><Mascot id={g.id} state="working" size={18} /></span>{/each}
        {#if live.length > 3}<span class="more">+{live.length - 3}</span>{/if}
      </div>
    {/if}
    {#if flash || !s.todo.length}<div class="sub" class:line={!!line} class:lime={!!need || (!!flash && flash !== "Denied")}>{#if line}<b>{line.goal}</b> {line.rest}{:else}{flash ?? plain(s.subtitle)}{/if}</div>{/if}
    <Perm {s} {answer} />
    <Ask {s} {answer} />
    {#if s.todo.length}{#key s.todo.join("\n")}<Todo {s} can={!s.pending && !!s.tmux_pane} {fail} />{/key}{/if}
    <Queued {s} {fail} />
    <ReplySlot {s} {fail} {hover} />
    {#if s.total}
      <div class="prog"><span class="n">{s.done}/{s.total}</span> {s.progress_label}</div>
      <div class="bar"><div class="fill" style:width="{pct}%"></div></div>
    {/if}
    <Footer {s} {fail} />
  </div>
  <div class="btns">
    <Mic {s} {fail} />
    {#if !web}<button title={s.voice ? "Attach in tmux" : "Jump to terminal"} onclick={(e) => (e.stopPropagation(), invoke("jump", { id: s.id }).catch(fail))}><Icon name="arrow-top-right-on-square" /></button>{/if}
    {#if web}<button title="Actions" onclick={(e) => (e.stopPropagation(), e.currentTarget.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: e.clientX, clientY: e.clientY })))}><Icon name="ellipsis-horizontal" /></button>{:else}<button title={s.voice ? "Stop agent" : "Close session"} class:danger={confirm} onclick={close}>{#if confirm}Close{:else}<Icon name="x-mark" />{/if}</button>{/if}
  </div>
</div>

<style>
  .card {
    display: flex; gap: 10px; align-items: flex-start;
    background: var(--card); border-radius: 10px; padding: 10px;
    border: 1.5px solid transparent; border-left: 3px solid var(--st, transparent); cursor: pointer;
    transition: border-color 150ms ease-out;
    animation: slide 250ms ease-out;
  }
  .card.attn { border-color: var(--need, var(--lime)); }
  .body { flex: 1; min-width: 0; position: relative; } /* the floating Reply field anchors to it */
  .card.bye { animation: bye 400ms ease-in forwards; pointer-events: none; }
  .head { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .name { flex: 1; min-width: 0; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--muted); margin-top: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; transition: color 150ms ease-out; }
  .sub.lime { color: var(--need-text, var(--lime-text)); }
  .sub.line { white-space: normal; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .sub.line b { color: var(--text); font-weight: 600; }
  .n { color: var(--lime-text); }
  .card.selected { background: var(--lift); }
  .subrows { margin-top: 4px; font-size: 11.5px; color: var(--muted); }
  .subrows div { display: flex; align-items: center; gap: 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .subrows b { color: var(--text); font-weight: 600; }
  .minis { display: flex; gap: 3px; align-items: center; margin-top: 4px; }
  .minis span { display: inline-flex; }
  .more { font-size: 11px; color: var(--muted); }
  .prog { margin-top: 8px; font-size: 12px; color: var(--muted); }
  .n { font-weight: 600; }
  .bar { height: 3px; background: var(--btn); border-radius: 2px; margin-top: 5px; overflow: hidden; }
  .fill { height: 100%; background: var(--lime); transition: width 400ms ease-out; }
  .btns { display: flex; gap: 2px; }
  .btns button {
    display: inline-flex; align-items: center; font: inherit; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 5px; border-radius: 6px;
    transition: color 150ms ease-out, background 150ms ease-out;
  }
  .btns button:hover { color: var(--text); background: var(--btn); }
  .btns button.danger { color: #fff; background: var(--danger); }
  @keyframes slide { from { opacity: 0; transform: translateX(24px); } }
  @keyframes bye { to { opacity: 0; transform: scale(0.92); } }
  @media (prefers-reduced-motion: reduce) { .card, .card.bye { animation: none; } }
</style>
