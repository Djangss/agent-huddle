<script lang="ts">
  import { invoke, web } from "./transport";
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import Footer from "./Footer.svelte";
  import Refs from "./Refs.svelte";
  import { detailView, pickSub, recap, splitTodo, SUBS_SHOWN } from "./detail";
  import { md, plain } from "./md";
  import Icon from "./Icon.svelte";
  import Mic from "./Mic.svelte";
  import Mascot from "./Mascot.svelte";
  import Ring from "./Ring.svelte";
  import { hop, pop, quiet } from "./pop";
  import Ask from "./Ask.svelte";
  import Perm from "./Perm.svelte";
  import Todo from "./Todo.svelte";
  import Steps from "./Steps.svelte";
  import Changes from "./Changes.svelte";
  import Pr from "./Pr.svelte";
  import Queued from "./Queued.svelte";
  import Reply from "./Reply.svelte";
  import { nick } from "./names";
  import type { Session, State } from "./types";
  import { ui } from "./ui.svelte";
  let { s, answer, flash, fail }: { s: Session; answer: (id: string, choice: string) => void; flash?: string; fail?: (e: unknown) => void } = $props();
  const need = $derived(s.chips[0]?.family === "need" ? s.chips[0] : null);
  const where = $derived(s.voice ?? (s.task ? `${s.dir} · ${s.task}` : s.dir));
  const title = $derived(`${nick(s.id)} · ${where}`);
  const v = $derived(detailView(s));
  // The last exchange's reply is in the main area only on the reply bubble.
  const history = $derived((v.bubble === "reply" ? s.exchanges.slice(0, -1) : s.exchanges).toReversed());
  // Subagent mini shown in the bubble; it lapses when the session changes state or another session is shown.
  let picked = $state<{ id: string; sid: string; st: State } | null>(null);
  let allSubs = $state(false);
  const g = $derived(picked && picked.sid === s.id && picked.st === s.state ? pickSub(s, picked.id) : null);
  // The checklist takes the place of its `<huddle-todo>` block in the reply; below the bubble when the block is not shown there.
  const said = $derived(g ? null : v.bubble === "reply" ? v.text : v.bubble === "request" ? v.context : null);
  const parts = $derived(s.todo.length && said ? splitTodo(said) : null);
  const subs = $derived(allSubs ? s.subs : s.subs.slice(-SUBS_SHOWN));
  let historyOpen = $state(false);
  const RECAP = 8;
  let now = $state(0);
  // The 1 s clock runs only while the bubble shows a running subagent's elapsed time.
  $effect(() => {
    if (!g || g.ended_at) return;
    now = Math.floor(Date.now() / 1000);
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
  // Kind guessed from the todo text: terminal, edit, else file.
  const kind = (t: string) => (/\b(run|test|build|render|install|deploy|export|compile|lint|upload|start)/i.test(t) ? "command-line" : /\b(write|edit|add|fix|update|create|implement|change|rename|refactor|polish)/i.test(t) ? "pencil-square" : "document");
</script>

<div class="detail" data-drop={s.id} data-session={s.id} data-need={need?.icon} in:fly={{ x: 24, duration: quiet() ? 0 : 150, easing: cubicOut }}>
  <div class="top">
    <div class="name"><b class="nick">{nick(s.id)}</b> <span class="where">{where}</span></div>
    {#if s.issue || s.pr}<div class="refs"><Refs issue={s.issue} pr={s.pr} view={s.pr_watch.view} full {fail} /></div>{/if}
    <!-- Capture phase: the mascot stops its own click (petting), and clicking it also brings its own words back. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <span class="hero" onclickcapture={() => (picked = null)}>
      {#key s.id}<Mascot id={s.id} state={s.state} need={need?.icon} follow {s} {flash} shy size={96} />{/key}
    </span>
    {#if !web}<button class="jump" title={s.voice ? "Attach in tmux" : "Jump to terminal"} onclick={() => invoke("jump", { id: s.id }).catch((e) => fail?.(e))}><Icon name="arrow-top-right-on-square" /></button>{/if}
  </div>
  <div class="mid">
    {#if flash}<div class="flash">{flash}</div>{/if}
    <div class="bubble" class:ask={v.bubble === "request"} class:of-sub={!!g}>
      <!-- Re-enters only when what is said changes kind (state or subagent), never on each new subtitle. -->
      {#key g?.id ?? v.bubble}
        <div class="speech" in:fly={{ y: 6, duration: quiet() ? 0 : 180, easing: cubicOut }}>
          {#if g}
            <div class="who-sub"><span class="badge">{g.kind}</span><b>{g.desc || g.kind}</b></div>
            {#if !g.ended_at}
              <div class="caption">running: {g.tool || "starting"} · {fmt(now - g.started_at)}</div>
            {:else if g.result}
              <div class="md">{@html md(g.result)}</div>
            {:else}
              <div class="caption">Done, no result.</div>
            {/if}
          {:else if v.bubble === "request"}
            {#if parts}{@render inline(parts)}{:else if v.context}<div class="md">{@html md(v.context)}</div>{/if}
          {:else if v.bubble === "step"}
            {#if s.steps?.length}<Steps steps={s.steps} {fail} />{:else}<div>{plain(v.text)}</div>{/if}
          {:else}
            {#if v.context}<div class="caption">{plain(v.context)}</div>{/if}
            {#if parts}{@render inline(parts)}{:else}<div class="md">{@html md(v.text)}</div>{/if}
          {/if}
        </div>
      {/key}
      {#if v.bubble === "request"}
        <Perm {s} {answer} />
        <Ask {s} {answer} full />
      {/if}
    </div>
    {#if s.todo.length && !parts}{@render todo()}{/if}
    {#key s.id}<Pr {s} {fail} />{/key}
    {#if v.voice}
      <form class="say" onsubmit={(e) => (e.preventDefault(), typed.trim() && send())}>
        <Mic {s} fail={(e) => fail?.(e)} />
        {#if !web}<button type="button" class="newbtn" title="Start a fresh session and talk" onclick={() => invoke("talk", { id: s.id, fresh: true }).catch((e) => fail?.(e))}>New</button>{/if}
        <input bind:value={typed} placeholder="Type instead…" />
        <button class="newbtn" disabled={!typed.trim()}>Send</button>
      </form>
    {/if}
    {#if s.total}
      <div class="crew">
        <Ring done={s.done} total={s.total} />
        <span class="plabel">{s.progress_label}</span>
      </div>
    {/if}
    {#if s.subs.length}
      <div class="subs">
        {#each subs as m (m.id)}
          <button class="sub" class:on={g?.id === m.id} class:fin={!!m.ended_at} title={g?.id === m.id ? "Back to the session" : "Show its full report"} in:pop out:hop onclick={() => (picked = g?.id === m.id ? null : { id: m.id, sid: s.id, st: s.state })}>
            <Mascot id={m.id} state={m.ended_at ? "done" : "working"} size={20} />
            {#if m.desc && m.desc !== m.kind}<span class="kind">{m.kind}</span>{/if}
            <span class="desc">{m.desc || m.kind}</span>
            <span class="stat">{m.ended_at ? "done" : m.tool || "starting"}</span>
          </button>
        {/each}
        {#if s.subs.length > subs.length}<button class="more" title="Show all subagents" onclick={() => (allSubs = true)}>+{s.subs.length - subs.length} more</button>{/if}
      </div>
    {/if}
    {#if s.steps?.length && !(v.bubble === "step" && !g)}
      {@const what = recap(s.steps)}
      <!-- The turn at a glance, from the steps' own sentences (no LLM); the full list folds below. -->
      {#if what.length}
        <div class="recap">
          <div class="label">What it did</div>
          <ul>{#each what.slice(0, RECAP) as l}<li class:bad={l.startsWith("✗")}>{l}</li>{/each}</ul>
          {#if what.length > RECAP}<div class="label">+{what.length - RECAP} more in Steps</div>{/if}
        </div>
      {/if}
      <details class="fold">
        <summary>Steps ({s.steps.length})</summary>
        <Steps steps={s.steps} {fail} />
      </details>
    {/if}
    {#if s.repo}{#key s.id}<Changes {s} />{/key}{/if}
    <details class="fold" bind:open={historyOpen}>
      <summary>History</summary>
      {#if historyOpen}
        {#each history as x}
          {@render msg("You", x.prompt, false)}
          {#if x.reply}{@render msg("Claude", x.reply, true)}{/if}
        {/each}
        {#if s.todos.length}
          <div class="label">Tasks ({s.done}/{s.total})</div>
          <ul>
            {#each s.todos as t}
              <li class={t.status}>
                <span class="st">{#if t.status === "completed"}<Icon name="check" size={11} />{/if}</span>
                <span class="kind"><Icon name={kind(t.content)} size={14} /></span>
                <span class="txt">{t.content}</span>
              </li>
            {/each}
          </ul>
        {/if}
        <div class="summary">
          <button class="sumbtn" disabled={busy} onclick={summarize}>
            {#if busy}Summarizing…{:else}<Icon name="document-text" size={14} /> Summarize{/if}
          </button>
          {#if sumErr}<div class="err">{sumErr}</div>{/if}
          {#if sum && !busy}
            <div class="out">
              <button class="copy" title="Copy" onclick={() => copy(sum)}><Icon name="clipboard-document" size={14} /></button>
              <div class="md sumtext">{@html md(sum)}</div>
            </div>
          {/if}
        </div>
      {/if}
    </details>
  </div>
  <!-- Pinned: never scrolls away. One row with the model when there is room, else the field sits above it. -->
  <div class="waiting"><Queued {s} {fail} /></div>
  <div class="bottom">
    <!-- keyed: a draft must not follow you to another agent -->
    {#if v.reply}{#key s.id}<Reply {s} fail={(e) => fail?.(e)} focus={ui.reply === s.id} hint={s.pending ? "Request open above: sent when this turn ends" : s.state === "working" ? "Working: sent when this turn ends" : "Reply…"} />{/key}{/if}
    <div class="info"><Footer {s} {fail} refs={false} /></div>
  </div>
</div>

{#snippet todo()}
  {#key s.todo.join("\n")}<Todo {s} can={v.reply && !s.pending} fail={(e) => fail?.(e)} />{/key}
{/snippet}

{#snippet inline([before, after]: [string, string])}
  {#if before.trim()}<div class="md">{@html md(before)}</div>{/if}
  {@render todo()}
  {#if after.trim()}<div class="md">{@html md(after)}</div>{/if}
{/snippet}

{#snippet msg(who: string, text: string, rich: boolean)}
  <div class="who">{who}<button class="copy" title="Copy" onclick={() => copy(text)}><Icon name="clipboard-document" size={13} /></button></div>
  {#if rich}<div class="said md">{@html md(text)}</div>{:else}<div class="said">{text}</div>{/if}
{/snippet}

<style>
  /* Fixed top (mascot) and footer; only the middle scrolls, so the window never grows with content. */
  .detail { padding: 0 12px 4px; display: flex; flex-direction: column; overflow: hidden; }
  .top { flex: none; position: relative; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 2px 28px 0; }
  .hero { display: inline-flex; }
  .jump { position: absolute; top: 2px; right: 0; display: inline-flex; align-items: center; font: inherit; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px 5px; border-radius: 6px; transition: color 150ms ease-out, background 150ms ease-out; }
  .jump:hover { color: var(--text); background: #333; }
  .refs { max-width: 100%; display: flex; justify-content: center; } /* the issue and PR it works on, under its name */
  .name { max-width: 100%; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .waiting { flex: none; max-height: 20vh; overflow-y: auto; scrollbar-width: thin; }
  .bottom { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: 0 12px; padding-top: 6px; }
  .bottom :global(.reply) { flex: 1 1 340px; min-width: 0; margin-top: 0; }
  .info { flex: 0 0 auto; margin-left: auto; }
  .info :global(.footer) { margin-top: 0; }
  .mid { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; padding-top: 8px; scrollbar-width: thin; scrollbar-color: #3a3a3a transparent; }
  .mid > * { flex: none; }
  .flash { color: var(--lime); text-align: center; }
  /* The speech bubble: its tail points up at the mascot. */
  .bubble { position: relative; min-width: 0; background: var(--card); border-radius: 14px; padding: 8px 12px 10px; box-shadow: 0 2px 10px rgba(0, 0, 0, 0.3); }
  .bubble::before { content: ""; position: absolute; top: -6px; left: 50%; width: 12px; height: 12px; background: inherit; border-radius: 2px; transform: translateX(-50%) rotate(45deg); }
  .bubble.ask { background: color-mix(in srgb, var(--need, var(--lime)) 9%, var(--card)); }
  .bubble.of-sub { background: #1f1f1f; outline: 1px dashed #3a3a3a; }
  .speech { position: relative; max-height: 40vh; overflow-y: auto; padding-right: 12px; /* GTK draws its scrollbar over the text: keep text and copy buttons clear of it */ overflow-wrap: anywhere; user-select: text; line-height: 1.45; scrollbar-width: thin; scrollbar-color: #3a3a3a transparent; }
  .speech:hover, .mid:hover { scrollbar-color: var(--lime) transparent; }
  .caption { color: var(--muted); font-size: 12px; margin-bottom: 4px; }
  .who-sub { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; min-width: 0; }
  .badge { font-size: 11px; background: #333; border-radius: 4px; padding: 0 5px; flex: none; }
  .crew { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .plabel { flex: 1; min-width: 0; color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* subagents: one labelled row each, the whole row is the button (its report opens in the bubble) */
  .subs { display: flex; flex-direction: column; gap: 4px; }
  .sub { display: flex; align-items: center; gap: 8px; width: 100%; min-width: 0; text-align: left; font: inherit; color: var(--text); background: #111; border: 0; border-radius: 8px; padding: 5px 10px; cursor: pointer; transition: background 150ms ease-out, box-shadow 150ms ease-out; }
  .sub:hover { background: #1c1c1c; }
  .sub.on { box-shadow: inset 0 0 0 1.5px var(--lime); }
  .sub.fin:not(.on) .desc { color: var(--muted); }
  .sub .kind { white-space: nowrap; font-size: 11px; background: #333; border-radius: 4px; padding: 0 5px; flex: none; width: auto; }
  .sub .desc { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .sub .stat { flex: none; max-width: 40%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); font-size: 11px; }
  .more { align-self: flex-start; font: inherit; font-size: 11px; color: var(--muted); background: #2e2e2e; border: 0; border-radius: 999px; padding: 2px 7px; cursor: pointer; }
  .more:hover { color: var(--text); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 8px; }
  .st {
    box-sizing: border-box; width: 16px; height: 16px; border-radius: 50%; flex: none;
    border: 1.5px solid var(--muted); display: grid; place-items: center;
    font-size: 11px; font-weight: 700; color: #111; transition: background 150ms ease-out, border-color 150ms ease-out;
  }
  .completed .st { background: var(--lime); border-color: var(--lime); }
  .in_progress .st { border-color: var(--lime); }
  .kind { color: var(--muted); width: 14px; text-align: center; flex: none; }
  .txt { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .completed .txt { color: var(--muted); }
  .fold { display: flex; flex-direction: column; gap: 4px; }
  .recap ul { gap: 2px; padding-left: 4px; }
  .recap li { display: list-item; list-style: "· " inside; font-size: 12px; color: var(--muted); }
  .recap li.bad { color: #ff8a80; }
  .who { display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 11px; margin-top: 4px; }
  .who .copy { position: static; opacity: 0.6; }
  .said { user-select: text; white-space: pre-wrap; word-break: break-word; line-height: 1.45; }
  .said.md { white-space: normal; background: #111; border-radius: 8px; padding: 6px 10px; }
  summary { color: var(--muted); font-size: 11px; cursor: pointer; margin-bottom: 4px; }
  summary:hover { color: var(--text); }
  .label { color: var(--muted); font-size: 11px; margin-bottom: 4px; }
  .say { display: flex; align-items: center; gap: 6px; }
  .say input { flex: 1; min-width: 0; background: #111; color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; }
  .newbtn { background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; cursor: pointer; }
  .newbtn:hover:not(:disabled) { color: var(--lime); }
  .newbtn:disabled { color: var(--muted); cursor: default; }
  .sumbtn { display: inline-flex; align-items: center; gap: 6px; background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 5px 10px; font: inherit; cursor: pointer; }
  .sumbtn:hover:not(:disabled) { color: var(--lime); }
  .sumbtn:disabled { color: var(--muted); cursor: default; }
  .err { color: #ff8a80; margin-top: 6px; }
  .out { position: relative; background: #111; border-radius: 8px; padding: 8px 10px; margin-top: 8px; }
  .sumtext { line-height: 1.45; padding-right: 22px; }
  .copy { position: absolute; top: 6px; right: 6px; background: none; border: 0; color: var(--muted); cursor: pointer; padding: 2px; border-radius: 6px; }
  .copy:hover { color: var(--lime); }
  @media (prefers-reduced-motion: reduce) {
    .sub { transition: none; }
  }
</style>
