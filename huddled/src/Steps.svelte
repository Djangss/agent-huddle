<script lang="ts">
  import type { Step } from "./types";
  import { paint } from "./code";
  import { distinct } from "./detail";
  import Icon from "./Icon.svelte";
  // The turn's tool calls as Claude Code lists them: `Tool(arg)`, then `⎿ output` once it is back.
  let { steps, fail }: { steps: Step[]; fail?: (e: unknown) => void } = $props();
  const SHOWN = 3; // output lines before the step is opened
  // Without an id, two equal steps can start in the same second.
  const keys = $derived(distinct(steps.map((x) => x.id || x.at + x.tool + x.arg)));
  let wide = $state<Record<string, boolean>>({});
  let done = $state("");
  const dur = (n: number) => (n < 60 ? `${n}s` : `${Math.floor(n / 60)}m ${String(n % 60).padStart(2, "0")}s`);
  // Command and output, ready to paste to an agent.
  const copy = (x: Step) =>
    navigator.clipboard.writeText([x.tool === "Bash" ? `$ ${x.arg}` : `${x.tool}(${x.arg})`, ...x.out].join("\n")).then(() => {
      done = x.id;
      setTimeout(() => (done = ""), 1200);
    }, fail);
  let box = $state<HTMLElement>();
  let open = $state<Record<string, boolean>>({});
  let now = $state(Math.floor(Date.now() / 1000));
  const live = $derived(steps.some((x) => x.ok === null));
  // 1 s clock only while a step runs, for its elapsed time.
  $effect(() => {
    if (!live) return;
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(t);
  });
  // Follow the newest step, unless the user scrolled up to read an older one.
  let stick = true;
  $effect.pre(() => {
    void steps.length;
    if (box) stick = box.scrollHeight - box.scrollTop - box.clientHeight < 24;
  });
  $effect(() => {
    void steps.at(-1)?.out;
    if (box && stick) box.scrollTop = box.scrollHeight;
  });
</script>

<div class="steps" bind:this={box}>
  {#each steps as x, i (keys[i])}
    <div class="step">
      <div class="head">
        <span class="mark" class:run={x.ok === null} class:bad={x.ok === false}>●</span>
        {#if x.desc}<span class="desc">{x.desc}</span>{:else}<b>{x.tool}</b>{#if x.arg && x.tool !== "Bash"}<span class="arg">({x.arg})</span>{/if}{/if}
        {#if x.ok === null}<span class="time">{dur(Math.max(now - x.at, 0))}</span>{:else if x.end && x.end > x.at}<span class="time">{dur(x.end - x.at)}</span>{/if}
        {#if x.ok !== null}<button class="ghost cp" title="Copy command and output" aria-label="Copy command and output" onclick={() => copy(x)}><Icon name={done === x.id ? "check" : "clipboard-document"} size={12} /></button>{/if}
      </div>
      <!-- A Bash command sits in a code block under its title, on one line; a click shows it whole. -->
      {#if x.tool === "Bash" && x.arg}<button class="cmd" class:all={open[x.id]} title={open[x.id] ? "" : x.arg} onclick={() => (open[x.id] = !open[x.id])}>{@html paint(x.arg, "bash")}</button>{/if}
      {#if x.out.length}
        {@const all = wide[x.id] || x.out.length <= SHOWN}
        <div class="out" class:bad={x.ok === false}>
          {#each all ? x.out : x.out.slice(-SHOWN) as l, i}<div><span class="hook">{i ? " " : "⎿"}</span>{l}</div>{/each}
        </div>
        {#if x.out.length > SHOWN}<button class="more" onclick={() => (wide[x.id] = !wide[x.id])}>{all ? "show less" : `+${x.out.length - SHOWN} lines above`}</button>{/if}
      {/if}
    </div>
  {/each}
</div>

<style>
  .steps { max-height: 40vh; overflow-y: auto; font: 12px/1.4 "JetBrains Mono", ui-monospace, monospace; user-select: text; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
  .step + .step { margin-top: 4px; }
  .head { overflow-wrap: anywhere; }
  .mark { color: var(--lime-text); margin-right: 4px; }
  .mark.run { color: var(--muted); animation: blink 1s steps(2) infinite; }
  .mark.bad { color: var(--bad-text); }
  .arg { color: var(--muted); }
  .desc { font: 600 13px/1.4 Inter, system-ui, sans-serif; color: var(--text); }
  /* same look as a code block in a reply (.md pre in app.css) */
  .cmd { display: block; box-sizing: border-box; width: calc(100% - 16px); margin: 3px 0 3px 16px; text-align: left; background: var(--well); border: 1px solid var(--line); border-radius: 6px; padding: 4px 8px; font: 11.5px/1.45 "JetBrains Mono", ui-monospace, monospace; color: var(--text); cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .cmd.all { white-space: pre-wrap; overflow-wrap: anywhere; }
  .time { color: var(--muted); margin-left: 6px; }
  .out { color: var(--muted); white-space: pre-wrap; overflow-wrap: anywhere; padding-left: 2px; }
  .out.bad { color: var(--bad-text); }
  .hook { display: inline-block; width: 16px; }
  .head { position: relative; padding-right: 20px; }
  .cp { position: absolute; top: 0; right: 0; padding: 1px; opacity: 0; }
  .step:hover .cp, .cp:focus-visible { opacity: 1; }
  @media (hover: none) { .cp { opacity: 0.6; } }
  .more { display: block; margin-left: 16px; background: none; border: 0; padding: 0; font: inherit; font-size: 11px; color: var(--muted); cursor: pointer; text-decoration: underline dotted; }
  .more:hover { color: var(--text); }
  @keyframes blink { 50% { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .mark.run { animation: none; } }
</style>
