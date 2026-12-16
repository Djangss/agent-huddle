<script lang="ts">
  import type { Snippet } from "svelte";
  import { md, plain } from "./md";
  import { chapter, kinds, say, when, type Stage } from "./story";
  import type { Session, Turn } from "./types";
  // One message of the user and what the agent did with it. `reply`: how the last chapter renders its reply (with the checklist).
  let { t, id, live, pending, open, toggle, file, reply }: { t: Turn; id: string; live: boolean; pending: Session["pending"]; open: boolean; toggle: () => void; file: (name: string) => void; reply?: Snippet } = $props();
  const evs = $derived(open ? chapter(t, live, pending) : []);
  const bare = (x: string) => x.replace(/<\/?huddle-todo>/g, "");
  const first = $derived(plain(bare(t.reply ?? "")).split("\n").find((l) => l.trim()) ?? "");
  const mark = (ok: boolean | null) => (ok === null ? (live ? "running" : "did not finish") : ok ? "" : "failed");
</script>

<section class="ch" class:open data-turn={id}>
  <button class="head" aria-expanded={open} onclick={toggle}>
    <b>{t.prompt || "(no text)"}</b>
    {#if !open && first}<span class="sum">{first}</span>{/if}
    <small>{when(t, new Date(), live)}</small>
  </button>
  {#if open}
    <div class="in">
      {#if evs.length || t.cut}
        <ul class="tl">
          {#if t.cut}<li class="ev"><div class="line"><i>Earlier</i><span>{t.cut} older steps are not kept</span></div></li>{/if}
          {#each evs as e}
            <li class="ev {e.tone}" data-stage={e.stage}>
              {#if e.acts.length}
                <details>
                  <summary class="line"><i>{e.word}</i><span>{e.text}</span><em>details</em></summary>
                  <ul class="acts">
                    {#each e.acts as a}
                      <li class:bad={a.ok === false}>
                        {#if kinds(a)[0] === "changed"}<button title="Show the diff" onclick={() => file(a.arg)}>{a.tool === "Write" ? "Write" : "Edit"} {a.arg}</button> <span class="add">+{a.add}</span> <span class="del">−{a.del}</span>{:else}{say(a)}{#if a.desc && a.tool === "Bash"}<code>{a.arg}</code>{/if}{/if}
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
  .ch { border: 1px solid #2e2e2e; border-radius: 12px; }
  .head { display: flex; align-items: baseline; gap: 12px; width: 100%; padding: 10px 14px; background: none; border: 0; border-radius: 12px; font: inherit; color: var(--text); text-align: left; cursor: pointer; }
  .head:hover { background: #222; }
  .head b { flex: 0 1 auto; min-width: 0; max-width: 60%; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .open .head b { flex: 1; max-width: none; max-height: 12em; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; scrollbar-width: thin; }
  .sum { flex: 1; min-width: 0; color: #a0a0a0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .head small { flex: none; margin-left: auto; color: #a0a0a0; font-size: 12px; }
  .in { padding: 2px 14px 14px; }
  ul { list-style: none; margin: 0; padding: 0; }
  .tl { margin: 0 0 12px 5px; border-left: 2px solid #3a3a3a; }
  .ev { position: relative; padding-left: 16px; border-radius: 7px; }
  .ev::before { content: ""; position: absolute; left: -5px; top: 13px; width: 8px; height: 8px; border-radius: 50%; background: #777; }
  .ev.good::before { background: var(--done); }
  .ev.bad::before { background: #ef5350; }
  .ev.you::before { background: var(--lime); }
  .ev.live::before { background: #f5a623; }
  .line { display: grid; grid-template-columns: 84px minmax(0, 1fr) auto; gap: 10px; padding: 5px 8px; border-radius: 7px; list-style: none; overflow-wrap: anywhere; user-select: text; }
  .line i { font-style: normal; color: #a0a0a0; }
  .bad .line span { color: #ff8a80; }
  summary { cursor: pointer; }
  summary:hover { background: #222; }
  summary em { font-style: normal; font-size: 12px; color: #a0a0a0; text-decoration: underline; text-underline-offset: 3px; }
  .acts { margin: 2px 0 8px 102px; max-height: 40vh; overflow-y: auto; scrollbar-width: thin; color: #bdbdbd; font-size: 13px; line-height: 1.7; overflow-wrap: anywhere; user-select: text; }
  .acts code { display: block; font: 12px/1.5 "JetBrains Mono", ui-monospace, monospace; color: #a0a0a0; }
  .acts button { background: none; border: 0; padding: 0; font: inherit; color: inherit; text-decoration: underline dotted; text-underline-offset: 3px; cursor: pointer; }
  .acts button:hover { color: var(--text); }
  .acts .bad { color: #ff8a80; }
  .add { color: #7ee787; }
  .del { color: #ff8a80; }
  .think { color: #a0a0a0; padding: 2px 0 4px 8px; }
  .said { font-size: 14.5px; line-height: 1.6; overflow-wrap: anywhere; user-select: text; }
</style>
