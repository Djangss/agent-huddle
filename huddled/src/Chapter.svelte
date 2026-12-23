<script lang="ts">
  import type { Snippet } from "svelte";
  import { paint } from "./code";
  import { md, plain } from "./md";
  import Mascot from "./Mascot.svelte";
  import { chapter, handBack, kinds, say, subFor, when, type Stage } from "./story";
  import type { Session, Sub, Turn } from "./types";
  // One message of the user and what the agent did with it. `reply`: how the last chapter renders its reply (with the checklist). `subs`: the session's subagents, shown on the line of the call that started them.
  let { t, id, live, pending, open, toggle, file, meet, reply, subs = [] }: { t: Turn; id: string; live: boolean; pending: Session["pending"]; open: boolean; toggle: () => void; file: (name: string) => void; meet?: (id: string) => void; reply?: Snippet; subs?: Sub[] } = $props();
  const evs = $derived(open ? chapter(t, live, pending) : []);
  const bare = (x: string) => x.replace(/<\/?huddle-todo>/g, "");
  const first = $derived(plain(bare(t.reply ?? "")).split("\n").find((l) => l.trim()) ?? "");
  // A subagent's report handed back in the user's place: headed by who sent it, the report folded under it.
  const back = $derived(handBack(t.prompt));
  const from = $derived(back && subs.find((g) => g.id === back.id));
  const mark = (ok: boolean | null) => (ok === null ? (live ? "running" : "did not finish") : ok ? "" : "failed");
</script>

{#if back}
  <!-- The report itself lives on its Delegated line; once the subagent is gone from the session, here. -->
  <div class="back-line">↩ <Mascot id={back.id} state="done" size={20} /><span><b>{from?.desc || "A subagent"}</b> handed its report back</span>
    {#if from && meet}<button onclick={() => meet(from.id)}>See it</button>{/if}
  </div>
  {#if !from}<details class="report"><summary>Its report</summary><div class="md">{@html md(back.report)}</div></details>{/if}
{/if}
<section class="ch" class:open data-turn={id}>
  <button class="head" aria-expanded={open} onclick={toggle}>
    <b>{back ? "Claude picks up" : t.prompt || "(no text)"}</b>
    {#if !open && first}<span class="sum">{first}</span>{/if}
    <small>{when(t, new Date(), live)}</small>
  </button>
  {#if open}
    <div class="in">
      {#if evs.length || t.cut}
        <ul class="tl">
          {#if t.cut}<li class="ev"><div class="line"><i>Earlier</i><span>{t.cut} older steps are not kept</span></div></li>{/if}
          {#each evs as e}
            {@const g = e.kind === "asked" ? subFor(e.acts[0], subs) : undefined}
            <li class="ev {e.tone}" data-sub={g?.id} class:sub={g} class:run={g && !g.ended_at} class:fin={!!g?.ended_at} data-stage={e.stage}>
              {#if g}
                <details>
                  <summary class="line"><i>Delegated</i><span class="who"><Mascot id={g.id} state={g.ended_at ? "done" : "working"} size={32} /><b class="kind">{g.kind}</b><b class="mdl" class:set={!!(g.model || g.effort)} title={g.model || g.effort ? "Set by the call" : "Inherited from the session"}>{g.model || "inherited"}{g.effort ? ` · ${g.effort}` : ""}</b><span class="desc">{g.desc || g.kind}</span></span><em class="st">{g.ended_at ? "✓ report" : g.tool || "starting"}</em></summary>
                  <div class="md rep">{#if g.result}{@html md(g.result)}{:else}{g.ended_at ? "Done, no result." : "Still running."}{/if}</div>
                </details>
              {:else if e.acts.length}
                <details>
                  <summary class="line"><i>{e.word}</i><span>{e.text}</span><em>details</em></summary>
                  <ul class="acts">
                    {#each e.acts as a}
                      <li class:bad={a.ok === false}>
                        {#if kinds(a)[0] === "changed"}<button title="Show the diff" onclick={() => file(a.arg)}>{a.tool === "Write" ? "Write" : "Edit"} {a.arg}</button> <span class="add">+{a.add}</span> <span class="del">−{a.del}</span>{:else}{say(a)}{#if a.desc && a.tool === "Bash"}<code>{@html paint(a.arg, "bash")}</code>{/if}{/if}
                        {mark(a.ok)}
                      </li>
                    {/each}
                  </ul>
                </details>
              {:else}<div class="line"><i>{e.word}</i><span>{e.text}</span></div>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      {#if live && !pending && !evs.some((e) => e.tone === "live")}<div class="think">Working…</div>{/if}
      {#if reply}{@render reply()}{:else if t.reply}<div class="md said">{@html md(bare(t.reply))}</div>{/if}
    </div>
  {/if}
</section>

<style>
  .ch { border: 1px solid var(--line); border-radius: 12px; }
  .head { display: flex; align-items: baseline; gap: 12px; width: 100%; padding: 10px 14px; background: none; border: 0; border-radius: 12px; font: inherit; color: var(--text); text-align: left; cursor: pointer; }
  .head:hover { background: var(--card); }
  .head b { flex: 0 1 auto; min-width: 0; max-width: 60%; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .open .head b { flex: 1; max-width: none; max-height: 12em; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; scrollbar-width: thin; }
  .sum { flex: 1; min-width: 0; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .head small { flex: none; margin-left: auto; color: var(--muted); font-size: 12px; }
  .in { padding: 2px 14px 14px; }
  ul { list-style: none; margin: 0; padding: 0; }
  .tl { margin: 0 0 12px 5px; border-left: 2px solid var(--line); }
  .ev { position: relative; padding-left: 16px; border-radius: 7px; }
  .ev::before { content: ""; position: absolute; left: -5px; top: 13px; width: 8px; height: 8px; border-radius: 50%; background: var(--idle); }
  .ev.good::before { background: var(--done); }
  .ev.bad::before { background: var(--bad); }
  .ev.you::before { background: var(--lime); }
  .ev.live::before { background: var(--warn); }
  .line { display: grid; grid-template-columns: 84px minmax(0, 1fr) auto; gap: 10px; padding: 5px 8px; border-radius: 7px; list-style: none; overflow-wrap: anywhere; user-select: text; }
  .line i { font-style: normal; color: var(--muted); }
  .bad .line span { color: var(--bad-text); }
  summary { cursor: pointer; }
  summary:hover { background: var(--card); }
  summary em { font-style: normal; font-size: 12px; color: var(--muted); text-decoration: underline; text-underline-offset: 3px; }
  .acts { margin: 2px 0 8px 102px; max-height: 40vh; overflow-y: auto; scrollbar-width: thin; color: var(--soft); font-size: 13px; line-height: 1.7; overflow-wrap: anywhere; user-select: text; }
  .acts code { display: block; font: 12px/1.5 "JetBrains Mono", ui-monospace, monospace; color: var(--muted); }
  .acts button { background: none; border: 0; padding: 0; font: inherit; color: inherit; text-decoration: underline dotted; text-underline-offset: 3px; cursor: pointer; }
  .acts button:hover { color: var(--text); }
  .acts .bad { color: var(--bad-text); }
  .add { color: var(--ok); }
  .del { color: var(--bad-text); }
  /* a subagent on the line of the call that started it: lime edge while it runs, teal once done */
  .ev.sub { background: var(--well); margin: 3px 0; box-shadow: inset 3px 0 0 var(--line); }
  .ev.sub.run { box-shadow: inset 3px 0 0 var(--lime); }
  .ev.sub.fin { box-shadow: inset 3px 0 0 var(--done); }
  .ev.sub.run::before { background: var(--lime); }
  .ev.sub.fin::before { background: var(--done); }
  .who { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .who .mdl { flex: none; font-weight: 400; font-size: 12px; border-radius: 4px; padding: 0 5px; color: var(--muted); border: 1px solid var(--line); }
  .who .mdl.set { color: var(--text); font-weight: 600; background: color-mix(in srgb, var(--lime) 25%, transparent); border-color: var(--lime); }
  .who .kind { flex: none; font-weight: 400; font-size: 11px; background: var(--btn); border-radius: 4px; padding: 0 5px; }
  .who .desc { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; color: var(--text); }
  .ev.sub .st { text-decoration: none; white-space: nowrap; }
  .ev.sub.run .st { color: var(--lime-text); }
  .ev.sub.fin .st { color: var(--done); }
  .rep { margin: 2px 8px 8px 102px; color: var(--soft); font-size: 13px; max-height: 40vh; overflow-y: auto; scrollbar-width: thin; user-select: text; overflow-wrap: anywhere; }
  .back-line { display: flex; align-items: center; gap: 8px; padding: 0 14px; color: var(--muted); font-size: 13px; }
  .back-line span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .back-line b { color: var(--text); font-weight: 600; }
  .back-line button { flex: none; background: none; border: 0; padding: 0; font: inherit; color: var(--text); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .report { margin: 0 14px; border-left: 3px solid var(--done); border-radius: 7px; background: var(--well); padding: 4px 10px; }
  .report summary { color: var(--muted); font-size: 13px; padding: 2px 0; }
  .report .md { margin: 4px 0; color: var(--soft); font-size: 13px; max-height: 40vh; overflow-y: auto; scrollbar-width: thin; user-select: text; overflow-wrap: anywhere; }
  .ev.sub .line { align-items: center; }
  .think { color: var(--muted); padding: 2px 0 4px 8px; }
  .said { font-size: 14.5px; line-height: 1.6; overflow-wrap: anywhere; user-select: text; }
</style>
