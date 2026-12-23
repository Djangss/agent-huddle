<script lang="ts">
  import { onMount, tick, untrack, type Snippet } from "svelte";
  import { quiet } from "./pop";
  import Ask from "./Ask.svelte";
  import Changes from "./Changes.svelte";
  import Chapter from "./Chapter.svelte";
  import { detailView, sentence, splitTodo } from "./detail";
  import Footer from "./Footer.svelte";
  import Mascot from "./Mascot.svelte";
  import { md } from "./md";
  import { nick } from "./names";
  import AgentName from "./AgentName.svelte";
  import Perm from "./Perm.svelte";
  import Prs from "./Prs.svelte";
  import Queued from "./Queued.svelte";
  import Refs from "./Refs.svelte";
  import Reply from "./Reply.svelte";
  import { chapter, known, merge, stages, subFor, type Stage } from "./story";
  import { gist, line } from "./inbox";
  import Summary from "./Summary.svelte";
  import Spark from "./Spark.svelte";
  import Todo from "./Todo.svelte";
  import { invoke } from "./transport";
  import type { Session, Turn } from "./types";
  import { ui } from "./ui.svelte";
  // One agent on the desktop web page: where its work is, what it did message by message, and the reply field.
  // Made again for each agent (keyed by the parent). `tools`: the parent's buttons, at the end of the header.
  let { s, answer, flash, fail, tools }: { s: Session; answer: (id: string, choice: string) => void; flash?: string; fail: (e: unknown) => void; tools: Snippet } = $props();
  const need = $derived(s.chips[0]?.family === "need" ? s.chips[0] : null);
  const v = $derived(detailView(s));

  // The daemon's turns over the ones the session carries. Asked again when a step, a reply or the PR changed: only the last turn then.
  let got = $state.raw<Turn[]>([]);
  const turns = $derived(merge(known(s), got));
  const key = $derived(JSON.stringify([s.exchanges.at(-1), s.steps?.map((x) => [x.at, x.ok]), s.pending?.kind, s.state, s.pr_watch.view?.ci, s.pr_watch.view?.state]));
  $effect(() => {
    void key;
    let live = true; // a slow answer must not replace a newer one
    invoke<Turn[]>("story", { id: s.id, since: untrack(() => got.at(-1)?.at ?? 0) }).then((t) => live && (got = merge(got, t)), (e) => live && fail(e));
    return () => void (live = false);
  });
  const live = $derived(s.state === "working" || !!s.pending);
  const way = $derived(stages(s, turns));
  // Two messages can start in the same second.
  const keys = $derived(turns.map((t, i) => `${t.at}${turns[i - 1]?.at === t.at ? `-${i}` : ""}`));
  // On opening, the view goes to what matters: the request, the reply, else the newest step. It follows only while nobody scrolled away.
  let mid: HTMLElement;
  let left = -1; // where the last move left it
  let follow = true;
  $effect.pre(() => {
    void [key, got];
    follow = !mid || left < 0 || Math.abs(mid.scrollTop - left) < 4;
  });
  // The newest chapter opens by itself; the two before it stay in view, older ones go together into History.
  // Not while you read further up: nothing moves under the reader.
  let opened = $state<Record<string, boolean>>({});
  let past = $state(0); // how many chapters are in History
  let history = $state(false);
  // Subagents show on the line of the call that started them, and in the crew above. A box at the bottom keeps those not found in the turns.
  const home = $derived(new Map(turns.flatMap((t, i) => t.acts.filter((a) => a.tool === "Agent" || a.tool === "Task").map((a) => [subFor(a, s.subs)?.id, keys[i]] as const))));
  const loose = $derived(s.subs.filter((g) => !home.has(g.id)));
  const CREW = 6; // subagents in the crew row; older ones are still on their lines
  // What the mascot says: the open request, else the first sentence of its last reply; nothing rather than a raw command or cut text.
  const says = $derived(sentence(s.pending ? gist(s) : line(turns.findLast((t) => t.reply)?.reply ?? "")));
  // The scene folds into one sticky line while you read down the story; both ends of the threshold differ so it cannot flicker.
  let folded = $state(false);
  const words: Record<string, string> = { working: "Working", done: "Done", idle: "Idle", waiting: "Needs you", error: "Error", ended: "Ended" }; // short: never cut
  // Only your own scrolling folds it: the jump to the reply on opening must not shrink the scene under your eyes.
  let yours = false;
  const touched = () => (yours = true);
  const scrolled = () => yours && fold(mid.scrollTop > (folded ? 8 : 80));
  let scene: HTMLElement;
  let hero: HTMLElement;
  const ease = "cubic-bezier(0.22, 1, 0.36, 1)";
  /** From where it was to where it is (FLIP): the mascot moves and scales, the scene slides to its new height, 200 ms. */
  async function fold(v: boolean) {
    if (v === folded) return;
    if (quiet()) return void (folded = v);
    const [h0, r0] = [scene.offsetHeight, hero.getBoundingClientRect()];
    folded = v;
    await tick();
    const [h1, r1] = [scene.offsetHeight, hero.getBoundingClientRect()];
    scene.animate([{ height: `${h0}px` }, { height: `${h1}px` }], { duration: 200, easing: ease });
    hero.animate([{ transform: `translate(${r0.left - r1.left}px, ${r0.top - r1.top}px) scale(${r0.width / r1.width})` }, { transform: "none" }], { duration: 200, easing: ease });
  }
  // Opening an agent: its mascot flies from its row in the list to the scene and grows, then the bubble and the chapters come in one after another.
  onMount(() => {
    if (quiet()) return;
    const from = document.querySelector(`.irow[data-drop="${CSS.escape(s.id)}"] > .m`)?.getBoundingClientRect();
    const to = hero.getBoundingClientRect();
    if (from && from.width && from.bottom > 0 && from.top < innerHeight) {
      hero.animate([{ transform: `translate(${from.left - to.left}px, ${from.top - to.top}px) scale(${from.width / to.width})` }, { transform: "none" }], { duration: 260, easing: ease });
    } else hero.animate([{ transform: "scale(0.85)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 220, easing: "cubic-bezier(0.34, 1.56, 0.64, 1)" });
    const rise = [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }];
    scene.querySelector(".bubble")?.animate([{ opacity: 0, transform: "translateX(-6px)" }, { opacity: 1, transform: "none" }], { duration: 200, delay: 120, easing: ease, fill: "backwards" });
    [...scene.querySelectorAll(".mate"), ...mid.querySelectorAll(".column > *")].slice(0, 8).forEach((el, n) => el.animate(rise, { duration: 220, delay: 160 + n * 30, easing: ease, fill: "backwards" }));
  });
  const running = $derived(s.subs.filter((g) => !g.ended_at));
  /** A crew member's line in the story, opened (its chapter too), else its box at the bottom. */
  async function meet(id: string, from?: EventTarget | null) {
    // the mini that was clicked gives a small hop
    if (!quiet()) (from as Element | null)?.querySelector(".m")?.animate([{ transform: "none" }, { transform: "translateY(-5px)" }, { transform: "none" }], { duration: 260, easing: "ease-out" });
    const k = home.get(id);
    if (k) {
      opened[k] = true;
      if (keys.indexOf(k) < past) history = true;
      await tick();
    }
    const el = mid.querySelector<HTMLElement>(`[data-sub="${CSS.escape(id)}"]`);
    const box = el?.querySelector("details") ?? (el instanceof HTMLDetailsElement ? el : null);
    if (box) box.open = true;
    if (!el) return;
    el.scrollIntoView({ block: "start" }); // its report opens below it: centred, a long one would push the line out of sight
    el.classList.remove("halo");
    void el.offsetWidth; // restarts it
    el.classList.add("halo");
  }
  $effect.pre(() => {
    const ks = keys;
    untrack(() => {
      if (ks.length) opened[ks.at(-1)!] ??= true;
      if (!follow) return;
      const n = Math.max(0, ks.length - 3);
      for (const k of ks.slice(past, n)) opened[k] = false;
      past = n;
    });
  });
  $effect(() => {
    void [key, got];
    if (!follow) return;
    const el = mid.querySelector(".request") ?? (live ? mid.querySelector(".ch:last-of-type .in") : mid.querySelector(".last"));
    el?.scrollIntoView({ block: live && !s.pending ? "end" : "start" });
    left = mid.scrollTop;
  });

  const hit = (el: Element | null | undefined, block: ScrollLogicalPosition = "center") => {
    if (!el) return;
    el.scrollIntoView({ block });
    el.classList.remove("hit");
    void (el as HTMLElement).offsetWidth; // restarts the highlight
    el.classList.add("hit");
  };
  const link = (k: Stage) => (k === "issue" ? s.issue?.url : k === "pr" || k === "ci" ? s.pr?.url : null);
  const where = (k: Stage) => turns.findLastIndex((t, i) => chapter(t, live && i === turns.length - 1, s.pending).some((e) => e.stage === k));
  /** A stage opens its last step; without one, its page on GitHub, or the merge box. */
  async function go(k: Stage) {
    const i = where(k);
    if (i >= 0) {
      opened[keys[i]] = true;
    if (i < past) history = true;
      await tick();
      return hit([...mid.querySelectorAll(`[data-turn="${keys[i]}"] [data-stage="${k}"]`)].at(-1));
    }
    const url = link(k);
    if (url) invoke("open_url", { url }).catch(fail);
    else if (k === "merge") hit(mid.querySelector(`.pr-box[data-url="${s.pr_watch.view?.url}"]`));
  }
  /** Opens a file of the Changes box (the story knows only its name). */
  async function file(name: string) {
    const box = mid.querySelector<HTMLDetailsElement>(".changes");
    if (box && !box.open) {
      box.open = true; // it reads the diff only now
      for (let i = 0; i < 50 && !box.querySelector(".file, .note:not(.reading)"); i++) await new Promise((ok) => setTimeout(ok, 100));
    }
    const sum = [...mid.querySelectorAll<HTMLElement>(".changes .file summary")].find((x) => x.title === name || x.title.endsWith(`/${name}`));
    if (!sum) return fail(`${name} has no change left against the default branch`);
    (sum.parentElement as HTMLDetailsElement).open = true;
    hit(sum.parentElement);
  }

  const parts = $derived(s.todo.length && turns.at(-1)?.reply ? splitTodo(turns.at(-1)!.reply!) : null);
  // What an error or a limit says, unless the reply says it already.
  const note = $derived((s.state === "error" || (need && !s.pending)) && s.subtitle && !turns.at(-1)?.reply?.includes(s.subtitle) ? s.subtitle : "");
  const mark = { done: "✓", now: "•", bad: "✗", old: "?", next: "" };
</script>

<div class="detail desk-detail" data-drop={s.id} data-session={s.id} data-menu={s.id} data-need={need?.icon}>
  <div class="top">
    <div class="who">
      <h2><AgentName {s}>{nick(s)}</AgentName> <span>{s.task ?? s.dir}</span></h2>
      <div class="sub"><span class="dir" title={s.cwd}>{s.dir}</span><Refs issue={s.issue} pr={s.pr} view={s.pr_watch.view} {fail} />{#if flash}<b class="flash">{flash}</b>{/if}</div>
    </div>
    <Footer {s} {fail} refs={false} />
    {@render tools()}
  </div>
  {#if way.length}
    <nav class="way" aria-label="Where this work is">
      {#each way as x, i (x.key)}
        {#if i}<hr class={way[i - 1].state === "done" && x.state !== "next" ? "done" : ""} />{/if}
        <button class={x.state} title={x.title} onclick={() => go(x.key)}><span class="mk" aria-hidden="true">{mark[x.state]}</span>{x.name}<span class="sr">: {x.title}</span></button>
      {/each}
    </nav>
  {/if}
  <!-- The agent and its crew stay in sight above the story: what it says now, and each subagent, live or done. -->
  <div class="scene" class:folded bind:this={scene}>
    <div class="column">
      <div class="stage">
        <span class="hero" bind:this={hero}><Mascot id={s.id} state={s.state} need={need?.icon} follow {s} {flash} size={folded ? 44 : 96} /></span>
        {#if s.pending}<button class="bubble ask" title="Answer it" onclick={() => hit(mid.querySelector(".request"), "start")}>{#if !folded}{@render spoken(says)} {/if}<span class="go">Answer ↓</span></button>
        {:else if says && !folded}<p class="bubble">{@render spoken(says)}</p>
        {:else if folded}<span class="state">{words[s.state] ?? s.state}</span>{/if}
        {#if folded}{#each running as g (g.id)}<button class="dot" title="{g.desc || g.kind}: {g.tool || 'starting'}" onclick={(e) => meet(g.id, e.currentTarget)}><Mascot id={g.id} state="working" size={20} /></button>{/each}{/if}
      </div>
      {#if s.subs.length && !folded}
        <div class="crew">
          {#each s.subs.slice(-CREW) as g (g.id)}
            <button class="mate" class:run={!g.ended_at} title={g.ended_at ? "Show its report" : "Show where it started"} onclick={(e) => meet(g.id, e.currentTarget)}>
              <Mascot id={g.id} state={g.ended_at ? "done" : "working"} size={44} />
              <span class="tx"><b>{g.desc || g.kind}</b><span class="st">{g.ended_at ? "done" : g.tool || "starting"}</span></span>
            </button>
          {/each}
          {#if s.subs.length > CREW}<span class="more">+{s.subs.length - CREW} earlier</span>{/if}
        </div>
      {/if}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions (these only note that you, not the page, moved the story) -->
  <div class="mid" bind:this={mid} onscroll={scrolled} onwheel={touched} ontouchstart={touched} onkeydown={touched} onpointerdown={touched}>
    <div class="column">
      {#if past}
        <button class="hist" aria-expanded={history} onclick={() => (history = !history)}>History <span>{past} earlier message{past === 1 ? "" : "s"}</span></button>
      {/if}
      {#each turns as t, i (keys[i])}
        {@const last = i === turns.length - 1}
        {#if i >= past || history}
          <Chapter {t} id={keys[i]} {file} {meet} subs={s.subs} live={live && last} pending={last ? s.pending : null} open={!!opened[keys[i]]} toggle={() => (opened[keys[i]] = !opened[keys[i]])} reply={last && t.reply ? said : undefined} />
        {/if}
      {:else}<Spark text={s.subtitle} />{/each}
      {#if note}<p class="note" class:bad={s.state === "error"}>{note}</p>{/if}
      {#if s.pending}<div class="request"><Perm {s} {answer} part="what" /><Ask {s} {answer} full cards /></div>{/if}
      {#if s.todo.length && !parts}{@render todo()}{/if}
      <Prs {s} {fail} />
      {#if s.total}
        <details class="box">
          <summary>Tasks {s.done} of {s.total} <span>{s.progress_label}</span></summary>
          <ul>{#each s.todos as t}<li class={t.status}>{t.status === "completed" ? "✓" : t.status === "in_progress" ? "•" : "○"} {t.content}</li>{/each}</ul>
        </details>
      {/if}
      {#each loose as g (g.id)}
        <details class="box" data-sub={g.id}>
          <summary><Mascot id={g.id} state={g.ended_at ? "done" : "working"} size={20} /> {g.kind} <span>{g.desc}</span> <em>{g.ended_at ? "done" : g.tool || "starting"}</em></summary>
          <div class="md">{#if g.result}{@html md(g.result)}{:else}{g.ended_at ? "Done, no result." : "Still running."}{/if}</div>
        </details>
      {/each}
      {#if s.repo}<Changes {s} />{/if}
      <Summary id={s.id} {fail} />
    </div>
  </div>
  {#if s.pending && !s.pending.questions}<div class="act"><div class="column"><Perm {s} {answer} part="buttons" /></div></div>{/if}
  <div class="rep">
    <div class="column">
      <Queued {s} {fail} />
      {#if v.reply}<Reply {s} {fail} multi focus={ui.reply === s.id} hint={s.pending ? "Request open above: sent when this turn ends" : s.state === "working" ? "Working: sent when this turn ends" : `Reply to ${nick(s)}…`} />
      {:else}<p class="note">Not in tmux: answer this agent in its terminal.</p>{/if}
    </div>
  </div>
</div>

{#snippet spoken(t: string)}
  <!-- A new sentence rises word by word, like the spark: 40 ms apart, 300 ms at most. -->
  {#key t}<span class="words">{#each t.split(" ") as w, n}<span style:--n={Math.min(n, 7)}>{w}</span>{/each}</span>{/key}
{/snippet}

{#snippet todo()}
  {#key s.todo.join("\n")}<Todo {s} can={v.reply && !s.pending} {fail} />{/key}
{/snippet}

{#snippet said()}
  <div class="last">
    <div class="tag">Last reply</div>
    {#if parts}
      {#if parts[0].trim()}<div class="md">{@html md(parts[0])}</div>{/if}
      {@render todo()}
      {#if parts[1].trim()}<div class="md">{@html md(parts[1])}</div>{/if}
    {:else}<div class="md">{@html md(turns.at(-1)?.reply ?? "")}</div>{/if}
  </div>
{/snippet}

<style>
  .desk-detail { display: flex; flex-direction: column; overflow: hidden; padding: 0 !important; line-height: 1.5; }
  .top { flex: none; display: flex; align-items: center; gap: 12px; padding: 10px 16px 10px 24px; border-bottom: 1px solid var(--line); }
  .top :global(.footer) { flex: none; margin: 0; font-size: 12px; }
  .who { flex: 1; min-width: 0; }
  h2 { margin: 0; font-size: 15px; line-height: 1.4; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  h2 span { font-weight: 500; color: var(--soft); margin-left: 4px; }
  .sub :global(.refs) { flex-wrap: nowrap; flex: none; }
  .sub { overflow: hidden; display: flex; align-items: center; gap: 10px; min-width: 0; font-size: 13px; color: var(--muted); }
  .dir { flex: 0 1 auto; min-width: 3ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .flash { color: var(--lime-text); }
  @media (max-width: 1150px) { .top :global(.gauge), .top :global(.gauge + span)::before { display: none; } }
  .way { flex: none; display: flex; align-items: center; padding: 8px 18px; border-bottom: 1px solid var(--line); overflow-x: auto; scrollbar-width: none; }
  .way button { flex: none; display: flex; align-items: center; gap: 5px; padding: 3px 5px; background: none; border: 0; border-radius: 7px; font: inherit; font-size: 13px; color: var(--text); white-space: nowrap; cursor: pointer; }
  .way button:hover { background: var(--lift); }
  .way .next { color: var(--muted); }
  .way hr { flex: 1; min-width: 10px; max-width: 46px; margin: 0; border: 0; border-top: 2px solid var(--line); }
  .way hr.done { border-color: color-mix(in srgb, var(--lime) 42%, var(--bg)); }
  .mk { display: grid; place-items: center; width: 16px; height: 16px; box-sizing: border-box; flex: none; border: 1.5px solid var(--muted); border-radius: 50%; font: 700 10px/1 Inter, sans-serif; color: #111; }
  .done > .mk { background: var(--lime); border-color: var(--lime); color: var(--on-lime); }
  .now > .mk { background: var(--warn); border-color: var(--warn); }
  .bad > .mk { background: var(--bad); border-color: var(--bad); }
  .old > .mk { color: var(--soft); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .scene { flex: none; padding: 12px 14px 10px 24px; border-bottom: 1px solid var(--line); scrollbar-gutter: stable; overflow: hidden; }
  .scene .column { gap: 10px; }
  .stage { display: flex; align-items: center; gap: 16px; }
  .stage > :global(*:first-child) { flex: none; }
  .scene.folded { padding-block: 6px; }
  .folded .stage { gap: 10px; }
  .state { color: var(--muted); font-size: 13px; }
  .folded .bubble { flex: none; padding-block: 6px; font-size: 13.5px; }
  .dot { flex: none; display: inline-flex; padding: 0; background: none; border: 0; cursor: pointer; }
  button.bubble { font: inherit; color: var(--text); text-align: left; border: 0; cursor: pointer; }
  .go { color: var(--need-text, var(--lime-text)); font-weight: 600; white-space: nowrap; }
  /* its tail points left at the mascot; the bubble's own corner, so no bubble means no tail */
  .bubble::before { content: ""; position: absolute; left: 0; top: 50%; width: 12px; height: 12px; background: inherit; border-radius: 2px; transform: translate(-50%, -50%) rotate(45deg); }
  .bubble { position: relative; flex: 1; margin: 0; background: var(--card); border-radius: 14px; padding: 10px 14px; font-size: 14.5px; line-height: 1.45; overflow-wrap: anywhere; user-select: text; }
  .bubble.ask { background: color-mix(in srgb, var(--need, var(--lime)) 12%, var(--card)); }
  .crew { display: flex; gap: 8px; align-items: center; overflow-x: auto; scrollbar-width: none; }
  .mate { flex: 0 0 210px; min-width: 0; display: flex; align-items: center; gap: 8px; padding: 4px 10px 4px 6px; background: var(--card); border: 0; border-left: 3px solid var(--done); border-radius: 10px; font: inherit; color: var(--text); text-align: left; cursor: pointer; }
  .mate.run { border-left-color: var(--lime); }
  .mate:hover { background: var(--lift); }
  .mate > :global(*:first-child) { flex: none; }
  .tx { min-width: 0; display: flex; flex-direction: column; }
  .tx b { font-weight: 600; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tx .st { font-size: 12px; color: var(--done); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mate.run .st { color: var(--lime-text); }
  .more { flex: none; font-size: 12px; color: var(--muted); }
  .box summary :global(svg), .box summary > :global(*:first-child) { vertical-align: middle; }
  .mid { flex: 1; min-height: 0; overflow-y: auto; padding: 20px 14px 20px 24px; scrollbar-gutter: stable; scrollbar-width: thin; scrollbar-color: var(--line) transparent; position: relative; }
  .column { max-width: 820px; margin: 0 auto; display: flex; flex-direction: column; gap: 14px; }
  .column > :global(*) { flex: none; min-width: 0; }
  /* Found at first sight: the accent, lightened first so that a dark one shows as well. On this reply only. */
  .last { --hl: color-mix(in oklab, var(--lime) 55%, white); background: color-mix(in oklab, var(--hl) 15%, var(--bg)); border: 1.5px solid color-mix(in oklab, var(--hl) 70%, var(--bg)); border-radius: 10px; padding: 10px 14px 12px; font-size: 14.5px; line-height: 1.6; overflow-wrap: anywhere; user-select: text; scroll-margin-top: 120px; }
  .tag { margin-bottom: 4px; color: var(--hl); font-size: 12px; font-weight: 600; }
  .hist { display: flex; align-items: center; gap: 10px; padding: 8px 14px; background: none; border: 1px dashed var(--line); border-radius: 12px; font: inherit; font-weight: 600; color: var(--text); text-align: left; cursor: pointer; }
  .hist:hover { background: var(--card); }
  .hist span { font-weight: 400; color: var(--muted); }
  .hist::before { content: "▸"; color: var(--muted); }
  .hist[aria-expanded="true"]::before { content: "▾"; }
  .request { scroll-margin-top: 60px; }
  .note { margin: 0; color: var(--muted); overflow-wrap: anywhere; user-select: text; }
  .note.bad { color: var(--bad-text); }
  .box { border: 1px solid var(--line); border-radius: 10px; padding: 8px 14px; }
  .box summary { cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .box summary :is(span, em) { color: var(--muted); font-style: normal; margin-left: 6px; }
  .box :is(ul, .md) { margin: 8px 0 4px; padding: 0; list-style: none; overflow-wrap: anywhere; user-select: text; }
  .box .completed { color: var(--muted); }
  .act { flex: none; padding: 12px 24px; background: var(--card); border-top: 1px solid var(--line); }
  .rep { flex: none; padding: 10px 24px 14px; }
  .rep .column { gap: 6px; }
  .rep :global(.queued) { max-height: 20vh; overflow-y: auto; }
  .hero { display: inline-flex; flex: none; transform-origin: 0 0; }
  .words > span { display: inline-block; margin-right: 0.27em; animation: rise 0.26s cubic-bezier(0.22, 1, 0.36, 1) both; animation-delay: calc(var(--n) * 40ms); }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
  /* a crew card's line: a halo that spreads and fades, the line's own colours stay */
  .mid :global(.halo) { animation: halo 0.8s ease-out; }
  @keyframes halo { from { outline: 2px solid color-mix(in srgb, var(--lime) 70%, transparent); outline-offset: 0; } to { outline: 2px solid transparent; outline-offset: 9px; } }
  @media (prefers-reduced-motion: reduce) { .words > span, .mid :global(.halo) { animation: none; } }
  .mid :global(.hit) { animation: hit 1.4s; }
  @keyframes hit { 0%, 30% { background: color-mix(in srgb, var(--lime) 24%, var(--bg)); } }
  @media (prefers-reduced-motion: reduce) { .mid :global(.hit) { animation: none; background: color-mix(in srgb, var(--lime) 10%, var(--bg)); } }
</style>
