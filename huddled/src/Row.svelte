<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Chips from "./Chips.svelte";
  import Footer from "./Footer.svelte";
  import Icon from "./Icon.svelte";
  import Mic from "./Mic.svelte";
  import Mascot from "./Mascot.svelte";
  import StatePill from "./StatePill.svelte";
  import { hop, pop } from "./pop";
  import Reply from "./Reply.svelte";
  import { detailView } from "./detail";
  import { ui } from "./ui.svelte";
  import type { Session } from "./types";
  let { s, open, fail, selected = false, bye = false }: { s: Session; open: () => void; fail: (e: unknown) => void; selected?: boolean; bye?: boolean } = $props();
  const title = $derived(s.voice ?? (s.task ? `${s.dir} · ${s.task}` : s.dir));
  const tag = $derived(s.chips.find((c) => c.family === "status"));
  const live = $derived(s.subs.filter((g) => !g.ended_at));
  // Same as Card: Reply opens on hover or `r` for an agent that can take text, and stays while in use.
  let hover = $state(false), using = $state(false);
  const replying = $derived(detailView(s).reply && (hover || using || ui.reply === s.id));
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
<div class="row" class:selected class:bye data-state={s.state} onclick={open} onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} onfocusin={(e) => (using = (e.target as Element).tagName === "INPUT")} onfocusout={() => ((using = false), ui.reply === s.id && (ui.reply = null))}>
  <Mascot id={s.id} state={s.state} size={44} {s} {bye} {title} />
  <div class="body">
    <div class="line">
      <span class="name">{title}</span>
      <StatePill {s} />
      {#if tag}<Chips chips={[tag]} {fail} />{/if}
      <Mic {s} {fail} />
      <button class="go" title="Jump to terminal" onclick={(e) => (e.stopPropagation(), invoke("jump", { id: s.id }).catch(fail))}><Icon name="arrow-top-right-on-square" size={16} /></button>
      <button class="go" class:danger={confirm} title={s.voice ? "Stop agent" : "Close session"} onclick={close}>{#if confirm}Close{:else}<Icon name="x-mark" size={16} />{/if}</button>
    </div>
    {#if live.length}<div class="subs">{#each live.slice(0, 4) as g (g.id)}<span title="{g.kind}: {g.desc}" in:pop out:hop><Mascot id={g.id} state="working" size={16} /></span>{/each}</div>{/if}
    <Footer {s} {fail} />
    {#if replying}<Reply {s} {fail} focus={ui.reply === s.id} />{/if}
  </div>
</div>

<style>
  .row { display: flex; gap: 10px; align-items: flex-start; background: var(--card); border-radius: 10px; padding: 8px 10px; border-left: 3px solid var(--st, transparent); cursor: pointer; animation: slide 250ms ease-out; }
  .row.bye { animation: bye 400ms ease-in forwards; pointer-events: none; }
  .row:hover { background: #292929; }
  .row.selected { background: #2e2e2e; }
  .body { flex: 1; min-width: 0; }
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .line :global(.chips) { margin: 0; flex: 0 1 auto; min-width: 0; overflow: hidden; }
  .name { font-weight: 700; min-width: 6ch; flex: 1 1 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .go { display: inline-flex; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px; border-radius: 6px; flex: none; }
  .go.danger { color: #fff; background: #d33; font: inherit; font-size: 12px; padding: 0 6px; }
  .go:hover { color: var(--text); background: #333; }
  .subs { display: flex; gap: 3px; margin-top: 3px; }
  @keyframes slide { from { opacity: 0; transform: translateX(24px); } }
  @keyframes bye { to { opacity: 0; transform: scale(0.92); } }
  @media (prefers-reduced-motion: reduce) { .row, .row.bye { animation: none; } }
</style>
