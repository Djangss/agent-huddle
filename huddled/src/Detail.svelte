<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import Chips from "./Chips.svelte";
  import Icon from "./Icon.svelte";
  import Mascot from "./Mascot.svelte";
  import Ask from "./Ask.svelte";
  import Perm from "./Perm.svelte";
  import type { Session } from "./types";
  let { s, answer, flash, fail }: { s: Session; answer: (id: string, choice: string) => void; flash?: string; fail?: (e: unknown) => void } = $props();
  const need = $derived(s.chips[0]?.tone.startsWith("need") ? s.chips[0] : null);
  const title = $derived(s.voice ?? (s.task ? `${s.dir} · ${s.task}` : s.dir));
  let openId = $state<string | null>(null);
  let now = $state(Math.floor(Date.now() / 1000));
  // Elapsed time ticks only while this view is open and a subagent runs; no timer otherwise.
  $effect(() => {
    if (!s.subs.some((g) => !g.ended_at)) return;
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(t);
  });
  const fmt = (n: number) => `${Math.floor(Math.max(n, 0) / 60)}:${String(Math.max(n, 0) % 60).padStart(2, "0")}`;
  const pct = $derived(s.total ? (s.done / s.total) * 100 : 0);
  // Kind guessed from the todo text: terminal, edit, else file.
  const kind = (t: string) => (/\b(run|test|build|render|install|deploy|export|compile|lint|upload|start)/i.test(t) ? "command-line" : /\b(write|edit|add|fix|update|create|implement|change|rename|refactor|polish)/i.test(t) ? "pencil-square" : "document");
</script>

<div class="detail" class:live={s.state === "working" || s.state === "waiting"} in:fly={{ x: 24, duration: 150, easing: cubicOut }}>
  <div class="top">
    <Mascot id={s.id} state={s.state} need={need?.icon} />
    <div class="body">
      <div class="name">{title}</div>
      <Chips chips={s.chips} all {fail} />
      <div class="sub" class:lime={!!need || (!!flash && flash !== "Denied")}>{flash ?? s.subtitle}</div>
      <Perm {s} {answer} />
      <Ask {s} {answer} />
      {#if s.total}
        <div class="prog"><span class="n">{s.done}/{s.total}</span> {s.progress_label}</div>
        <div class="bar"><div class="fill" style:width="{pct}%"></div></div>
      {/if}
    </div>
  </div>
  <ul>
    {#each s.todos as t}
      <li class={t.status}>
        <span class="st">{#if t.status === "completed"}<Icon name="check" size={11} />{/if}</span>
        <span class="kind"><Icon name={kind(t.content)} size={14} /></span>
        <span class="txt">{t.content}</span>
      </li>
    {/each}
  </ul>
  {#if s.subs.length}
    <div class="subs">
      <div class="label">Subagents</div>
      {#each s.subs as g (g.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="sub-row" class:fin={!!g.ended_at} onclick={() => (openId = openId === g.id ? null : g.id)}>
          <div class="line">
            <Mascot id={s.id} state={g.ended_at ? "done" : "working"} size={20} />
            <span class="badge">{g.kind}</span>
            <span class="txt">{g.desc || g.kind}</span>
            {#if g.background}<span title="Background"><Icon name="square-2-stack" size={13} /></span>{/if}
            <span class="meta">{g.tools} tool{g.tools === 1 ? "" : "s"} · {fmt((g.ended_at ?? now) - g.started_at)}</span>
          </div>
          <div class="act">{g.ended_at ? g.result || "Done" : g.tool || "Starting"}</div>
          {#if openId === g.id}
            <pre>{#each g.output as l}<div>{l}</div>{:else}<div class="muted">no output yet</div>{/each}</pre>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  <div class="term">
    <div class="label">Terminal</div>
    <pre>{#each s.output as l}<div>{l}</div>{:else}<div class="muted">no output yet</div>{/each}</pre>
  </div>
</div>

<style>
  .detail { padding: 0 12px 4px; display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; gap: 10px; align-items: flex-start; }
  .body { flex: 1; min-width: 0; }
  .name { font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub, .prog { color: var(--muted); margin-top: 2px; }
  .prog { margin-top: 8px; font-size: 12px; }
  .sub.lime { color: var(--lime); }
  .n { color: var(--lime); font-weight: 600; }
  .bar { height: 3px; background: #3a3a3a; border-radius: 2px; margin-top: 5px; overflow: hidden; }
  .fill { height: 100%; background: var(--lime); transition: width 400ms ease-out; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 8px; }
  .st {
    box-sizing: border-box; width: 16px; height: 16px; border-radius: 50%; flex: none;
    border: 1.5px solid var(--muted); display: grid; place-items: center;
    font-size: 11px; font-weight: 700; color: #111; transition: background 150ms ease-out, border-color 150ms ease-out;
  }
  .completed .st { background: var(--lime); border-color: var(--lime); }
  .in_progress .st { border-color: #3a3a3a; border-top-color: var(--lime); }
  .live .in_progress .st { animation: spin 800ms linear infinite; }
  .kind { color: var(--muted); width: 14px; text-align: center; flex: none; }
  .txt { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .completed .txt { color: var(--muted); }
  .subs { display: flex; flex-direction: column; gap: 6px; }
  .sub-row { background: #111; border-radius: 8px; padding: 6px 10px; cursor: pointer; }
  .sub-row .line { display: flex; align-items: center; gap: 6px; }
  .badge { font-size: 11px; background: #333; border-radius: 4px; padding: 0 5px; flex: none; }
  .sub-row .txt { flex: 1; font-weight: 600; }
  .meta { color: var(--muted); font-size: 11px; flex: none; }
  .act { color: var(--muted); font-size: 12px; margin-top: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding-left: 26px; }
  .fin .txt { color: var(--muted); }
  .sub-row pre { margin-top: 6px; }
  .term { background: #111; border-radius: 8px; padding: 8px 10px; }
  .label { color: var(--muted); font-size: 11px; margin-bottom: 4px; }
  pre { margin: 0; font: 11.5px/1.4 "JetBrains Mono", ui-monospace, monospace; user-select: text; }
  pre div { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
