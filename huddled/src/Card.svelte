<script lang="ts">
  import Mascot from "./Mascot.svelte";
  import Ask from "./Ask.svelte";
  import Perm from "./Perm.svelte";
  import type { Session } from "./types";
  let { s, open, answer, flash }: { s: Session; open: () => void; answer: (id: string, choice: string) => void; flash?: string } = $props();
  const title = $derived(s.task ? `${s.dir} · ${s.task}` : s.dir);
  const pct = $derived(s.total ? (s.done / s.total) * 100 : 0);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="card" class:attn={s.state === "waiting" || !!s.pending} onclick={open}>
  <Mascot id={s.id} state={s.state} />
  <div class="body">
    <div class="name">{title}</div>
    <div class="sub" class:lime={s.state === "waiting" || !!s.pending || flash?.endsWith("✓")}>{flash ?? s.subtitle}</div>
    <Perm {s} {answer} />
    <Ask {s} {answer} />
    {#if s.total}
      <div class="prog"><span class="n">{s.done}/{s.total}</span> {s.progress_label}</div>
      <div class="bar"><div class="fill" style:width="{pct}%"></div></div>
    {/if}
  </div>
  <div class="btns">
    <button title="Jump to terminal" onclick={(e) => e.stopPropagation()}>↗</button>
    <button title="Close session" onclick={(e) => e.stopPropagation()}>✕</button>
  </div>
</div>

<style>
  .card {
    display: flex; gap: 10px; align-items: flex-start;
    background: var(--card); border-radius: 10px; padding: 10px;
    border: 1.5px solid transparent; cursor: pointer;
    transition: border-color 150ms ease-out;
    animation: slide 250ms ease-out;
  }
  .card.attn { border-color: var(--lime); }
  .body { flex: 1; min-width: 0; }
  .name { font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--muted); margin-top: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; transition: color 150ms ease-out; }
  .sub.lime, .n { color: var(--lime); }
  .prog { margin-top: 8px; font-size: 12px; color: var(--muted); }
  .n { font-weight: 600; }
  .bar { height: 3px; background: #3a3a3a; border-radius: 2px; margin-top: 5px; overflow: hidden; }
  .fill { height: 100%; background: var(--lime); transition: width 400ms ease-out; }
  .btns { display: flex; gap: 2px; }
  .btns button {
    background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 5px; border-radius: 6px;
    transition: color 150ms ease-out, background 150ms ease-out;
  }
  .btns button:hover { color: var(--text); background: #333; }
  @keyframes slide { from { opacity: 0; transform: translateX(24px); } }
</style>
