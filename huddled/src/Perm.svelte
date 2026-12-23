<script lang="ts">
  import type { Session } from "./types";
  import { paintRisky } from "./code";
  import { md } from "./md";
  import { web } from "./transport";
  import { ui } from "./ui.svelte";
  // part: the desktop page shows what is asked in full in the page, and keeps the buttons in view under it.
  let { s, answer, part }: { s: Session; answer: (id: string, choice: string) => void; part?: "what" | "buttons" } = $props();
  const risky = $derived(s.pending?.kind === "risky");
  // A long command opens at its first risky part, else at its start.
  const toRisk = (n: HTMLElement) => {
    const m = n.querySelector(".t-risk");
    if (m) n.scrollTop = m.getBoundingClientRect().bottom - n.getBoundingClientRect().bottom + 24;
  };
  const plan = $derived(s.pending?.kind === "plan");
  // Risky commands need a second click: the first arms the red button for 3s.
  let armed = $state(false);
  let timer: ReturnType<typeof setTimeout>;
  const go = (c: string) => (e: Event) => {
    e.stopPropagation();
    if (c === "allow" && risky && !armed) {
      armed = true;
      timer = setTimeout(() => (armed = false), 3000);
      return;
    }
    clearTimeout(timer);
    armed = false;
    answer(s.id, c);
  };
</script>

{#if s.pending && !s.pending.questions}
  {#if part === "buttons"}{:else if plan && part && s.pending.plan}
    <div class="doc md">{@html md(s.pending.plan)}</div>
  {:else if plan}
    <div class="cmd plan">{s.pending.plan ?? s.pending.detail}</div>
    {#if web && s.pending.plan}<button class="read" onclick={(e) => (e.stopPropagation(), (ui.read = { id: s.id, title: "Plan", text: s.pending!.plan! }))}>Read full plan</button>{/if}
  {:else}
    {#if s.pending.desc}<div class="desc">{s.pending.desc}</div>{/if}
    <div class="cmd" class:risky class:full={s.pending.command} class:whole={!!part} use:toRisk>{s.pending.tool}: {#if s.pending.command}{@html paintRisky(s.pending.command, s.pending.risks)}{:else}{s.pending.detail}{/if}</div>
    {#if s.pending.rule}<div class="rule">Always adds <code>{s.pending.rule}</code></div>{/if}
  {/if}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  {#if part !== "what"}<div class="pills" class:big={part} onclick={(e) => e.stopPropagation()}>
    <button class="allow" class:risky class:armed onclick={go("allow")}>{plan ? "Approve" : armed ? "Confirm allow" : "Allow"}{#if part}<kbd>a</kbd>{/if}</button>
    {#if s.pending.rule}<button title="Allow and add the rule {s.pending.rule}" onclick={go("always")}>Always</button>{/if}
    <button onclick={go(plan ? "keep" : "deny")}>{plan ? "Keep planning" : "Deny"}{#if part}<kbd>d</kbd>{/if}</button>
    {#if !web}<button onclick={go("terminal")}>In terminal</button>{/if}
  </div>{/if}
{/if}

<style>
  .cmd {
    margin-top: 8px; padding: 6px 8px; background: var(--well); border-radius: 6px;
    font: 11.5px/1.4 "JetBrains Mono", ui-monospace, monospace;
    word-break: break-all; max-height: 4.2em; overflow: hidden; user-select: text;
  }
  .cmd.risky { border: 1px solid var(--bad); }
  .cmd.full { white-space: pre-wrap; word-break: normal; overflow-wrap: anywhere; max-height: 11em; overflow-y: auto; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
  .cmd.whole { font-size: 12.5px; white-space: pre-wrap; word-break: normal; overflow-wrap: anywhere; max-height: none; padding: 10px 14px; border-radius: 10px; }
  .doc { background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 16px 22px; font-size: 14.5px; line-height: 1.6; overflow-wrap: anywhere; user-select: text; }
  .desc { margin-top: 8px; font-weight: 600; }
  .desc + .cmd { margin-top: 4px; }
  .cmd.plan { white-space: pre-wrap; max-height: 11em; overflow-y: auto; scrollbar-width: thin; }
  .rule { margin-top: 4px; font-size: 11px; color: var(--muted); }
  .pills { display: flex; gap: 6px; margin-top: 8px; flex-wrap: wrap; }
  button {
    background: var(--btn); color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px;
    font: inherit; font-size: 12px; cursor: pointer; transition: filter 150ms ease-out;
  }
  .big { margin: 0; gap: 8px; }
  .big button { font-size: 14px; padding: 6px 14px; border-radius: 8px; }
  kbd { font: 11px "JetBrains Mono", monospace; border: 1px solid currentColor; border-radius: 4px; padding: 0 4px; opacity: 0.65; margin-left: 6px; }
  button:hover { filter: brightness(1.25); }
  .read { margin-top: 6px; }
  .allow { background: var(--lime); color: var(--on-lime); font-weight: 600; }
  .allow.risky { background: var(--danger); color: #fff; }
  .allow.armed { background: var(--danger); box-shadow: 0 0 0 2px #fff3; }
</style>
