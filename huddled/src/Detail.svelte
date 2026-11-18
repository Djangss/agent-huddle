<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import Chips from "./Chips.svelte";
  import Footer from "./Footer.svelte";
  import Refs from "./Refs.svelte";
  import { md } from "./md";
  import Icon from "./Icon.svelte";
  import Mic from "./Mic.svelte";
  import Mascot from "./Mascot.svelte";
  import Ask from "./Ask.svelte";
  import Perm from "./Perm.svelte";
  import Reply from "./Reply.svelte";
  import type { Session } from "./types";
  let { s, answer, flash, fail }: { s: Session; answer: (id: string, choice: string) => void; flash?: string; fail?: (e: unknown) => void } = $props();
  const need = $derived(s.chips[0]?.family === "need" ? s.chips[0] : null);
  const last = $derived(s.exchanges.at(-1));
  const older = $derived(s.exchanges.slice(0, -1).reverse());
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
  let sum = $state("");
  let sumErr = $state("");
  let busy = $state(false);
  async function summarize() {
    busy = true;
    sumErr = "";
    try {
      sum = await invoke<string>("summarize", { id: s.id });
    } catch (e) {
      sumErr = String(e);
    }
    busy = false;
  }
  let typed = $state("");
  const send = () => {
    const text = typed;
    typed = ""; // cleared before the call so Enter + Send cannot send it twice
    invoke("say", { id: s.id, text }).catch((e) => ((typed = text), fail?.(e)));
  };
  const copy = (text: string) => navigator.clipboard.writeText(text).catch((e) => fail?.(e));
  const pct = $derived(s.total ? (s.done / s.total) * 100 : 0);
  // Kind guessed from the todo text: terminal, edit, else file.
  const kind = (t: string) => (/\b(run|test|build|render|install|deploy|export|compile|lint|upload|start)/i.test(t) ? "command-line" : /\b(write|edit|add|fix|update|create|implement|change|rename|refactor|polish)/i.test(t) ? "pencil-square" : "document");
</script>

<div class="detail" data-need={need?.icon} class:live={s.state === "working" || s.state === "waiting"} in:fly={{ x: 24, duration: 150, easing: cubicOut }}>
  <div class="top">
    <Mascot id={s.id} state={s.state} need={need?.icon} follow {s} shy />
    <div class="body">
      <div class="name">{title}</div>
      <Refs issue={s.issue} pr={s.pr} full {fail} />
      <Chips chips={s.chips} {fail} />
      <div class="sub" class:lime={!!need || (!!flash && flash !== "Denied")}>{flash ?? s.subtitle}</div>
      <Perm {s} {answer} />
      <Ask {s} {answer} />
      {#if !s.voice && s.tmux_pane && !s.pending && (s.question || s.state === "idle" || s.state === "done")}<Reply {s} fail={(e) => fail?.(e)} />{/if}
      {#if s.total}
        <div class="prog"><span class="n">{s.done}/{s.total}</span> {s.progress_label}</div>
        <div class="bar"><div class="fill" style:width="{pct}%"></div></div>
      {/if}
    </div>
    <button class="jump" title={s.voice ? "Attach in tmux" : "Jump to terminal"} onclick={() => invoke("jump", { id: s.id }).catch((e) => fail?.(e))}><Icon name="arrow-top-right-on-square" /></button>
  </div>
  <Footer {s} {fail} />
  {#if s.voice}
    <form class="say" onsubmit={(e) => (e.preventDefault(), typed.trim() && send())}>
      <Mic {s} fail={(e) => fail?.(e)} />
      <button type="button" class="newbtn" title="Start a fresh session and talk" onclick={() => invoke("talk", { id: s.id, fresh: true }).catch((e) => fail?.(e))}>New</button>
      <input bind:value={typed} placeholder="Type instead…" />
      <button class="newbtn" disabled={!typed.trim()}>Send</button>
    </form>
  {/if}
  {#if last}
    <div class="talk">
      {@render msg("You", last.prompt, false)}
      {#if last.reply}
        {@render msg("Claude", last.reply, true)}
      {:else if s.state === "working"}
        <div class="who">Claude</div>
        <div class="progress">in progress… {s.subtitle}</div>
      {/if}
    </div>
    {#if older.length}
      <details class="fold">
        <summary>Previous exchanges ({older.length})</summary>
        {#each older as x}
          {@render msg("You", x.prompt, false)}
          {#if x.reply}{@render msg("Claude", x.reply, true)}{/if}
        {/each}
      </details>
    {/if}
  {/if}
  <div class="summary">
    <button class="sumbtn" disabled={busy} onclick={summarize}>
      {#if busy}<span class="spin"><Icon name="arrow-path" size={14} /></span> Summarizing…{:else}<Icon name="document-text" size={14} /> Summarize{/if}
    </button>
    {#if sumErr}<div class="err">{sumErr}</div>{/if}
    {#if sum && !busy}
      <div class="out">
        <button class="copy" title="Copy" onclick={() => copy(sum)}><Icon name="clipboard-document" size={14} /></button>
        <pre class="md">{sum}</pre>
      </div>
    {/if}
  </div>
  {#if s.todos.length}
  <details class="fold" open>
    <summary>Tasks ({s.done}/{s.total})</summary>
  <ul>
    {#each s.todos as t}
      <li class={t.status}>
        <span class="st">{#if t.status === "completed"}<Icon name="check" size={11} />{/if}</span>
        <span class="kind"><Icon name={kind(t.content)} size={14} /></span>
        <span class="txt">{t.content}</span>
      </li>
    {/each}
  </ul>
  </details>
  {/if}
  {#if s.subs.length}
    <details class="fold subs" open>
      <summary>Subagents ({s.subs.length})</summary>
      {#each s.subs as g (g.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="sub-row" class:fin={!!g.ended_at} onclick={() => (openId = openId === g.id ? null : g.id)}>
          <div class="line">
            <Mascot id={g.id} state={g.ended_at ? "done" : "working"} size={20} />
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
    </details>
  {/if}
</div>

{#snippet msg(who: string, text: string, rich: boolean)}
  <div class="who">{who}<button class="copy" title="Copy" onclick={() => copy(text)}><Icon name="clipboard-document" size={13} /></button></div>
  {#if rich}<div class="said md">{@html md(text)}</div>{:else}<div class="said">{text}</div>{/if}
{/snippet}

<style>
  .detail { padding: 0 12px 4px; display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; gap: 10px; align-items: flex-start; }
  .body { flex: 1; min-width: 0; }
  .jump { flex: none; display: inline-flex; align-items: center; font: inherit; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 5px; border-radius: 6px; transition: color 150ms ease-out, background 150ms ease-out; }
  .jump:hover { color: var(--text); background: #333; }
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
  .talk, .fold { display: flex; flex-direction: column; gap: 4px; }
  .who { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 11px; margin-top: 4px; }
  .who .copy { position: static; opacity: 0.6; }
  .said { user-select: text; white-space: pre-wrap; word-break: break-word; line-height: 1.45; }
  .said.md { white-space: normal; background: #111; border-radius: 8px; padding: 6px 10px; }
  .said.md :global(p), .said.md :global(ul) { margin: 0 0 6px; }
  .said.md :global(ul) { padding-left: 18px; }
  .said.md :global(pre) { margin: 0 0 6px; background: #1c1c1c; padding: 6px 8px; border-radius: 6px; overflow-x: auto; }
  .said.md :global(code) { font: 11.5px "JetBrains Mono", ui-monospace, monospace; }
  .progress { color: var(--muted); font-style: italic; }
  summary { color: var(--muted); font-size: 11px; cursor: pointer; margin-bottom: 4px; }
  summary:hover { color: var(--text); }
  .label { color: var(--muted); font-size: 11px; margin-bottom: 4px; }
  pre { margin: 0; font: 11.5px/1.4 "JetBrains Mono", ui-monospace, monospace; user-select: text; }
  pre div { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .say { display: flex; align-items: center; gap: 6px; }
  .say input { flex: 1; min-width: 0; background: #111; color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; }
  .newbtn { background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; cursor: pointer; }
  .newbtn:hover:not(:disabled) { color: var(--lime); }
  .newbtn:disabled { color: var(--muted); cursor: default; }
  .sumbtn { display: inline-flex; align-items: center; gap: 6px; background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; cursor: pointer; }
  .sumbtn:hover:not(:disabled) { color: var(--lime); }
  .sumbtn:disabled { color: var(--muted); cursor: default; }
  .spin { display: inline-flex; animation: spin 800ms linear infinite; }
  .err { color: #ff8a80; margin-top: 6px; }
  .out { position: relative; background: #111; border-radius: 8px; padding: 8px 10px; margin-top: 8px; }
  pre.md { white-space: pre-wrap; font: inherit; line-height: 1.45; padding-right: 22px; }
  .copy { position: absolute; top: 6px; right: 6px; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px; border-radius: 6px; }
  .copy:hover { color: var(--lime); }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
