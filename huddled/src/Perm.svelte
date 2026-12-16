<script lang="ts">
  import type { Session } from "./types";
  import { web } from "./transport";
  import { ui } from "./ui.svelte";
  let { s, answer }: { s: Session; answer: (id: string, choice: string) => void } = $props();
  const risky = $derived(s.pending?.kind === "risky");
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
  {#if plan}
    <div class="cmd plan">{s.pending.plan ?? s.pending.detail}</div>
    {#if web && s.pending.plan}<button class="read" onclick={(e) => (e.stopPropagation(), (ui.read = { id: s.id, title: "Plan", text: s.pending!.plan! }))}>Read full plan</button>{/if}
  {:else}
    {#if s.pending.desc}<div class="desc">{s.pending.desc}</div>{/if}
    <div class="cmd" class:risky>{s.pending.tool}: {s.pending.detail}</div>
    {#if s.pending.rule}<div class="rule">Always adds <code>{s.pending.rule}</code></div>{/if}
  {/if}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="pills" onclick={(e) => e.stopPropagation()}>
    <button class="allow" class:risky class:armed onclick={go("allow")}>{plan ? "Approve" : armed ? "Confirm allow" : "Allow"}</button>
    {#if s.pending.rule}<button title="Allow and add the rule {s.pending.rule}" onclick={go("always")}>Always</button>{/if}
    <button onclick={go(plan ? "keep" : "deny")}>{plan ? "Keep planning" : "Deny"}</button>
    {#if !web}<button onclick={go("terminal")}>In terminal</button>{/if}
  </div>
{/if}

<style>
  .cmd {
    margin-top: 8px; padding: 6px 8px; background: #111; border-radius: 6px;
    font: 11.5px/1.4 "JetBrains Mono", ui-monospace, monospace;
    word-break: break-all; max-height: 4.2em; overflow: hidden; user-select: text;
  }
  .cmd.risky { border: 1px solid #d33; }
  .desc { margin-top: 8px; font-weight: 600; }
  .desc + .cmd { margin-top: 4px; }
  .cmd.plan { white-space: pre-wrap; max-height: 11em; overflow-y: auto; scrollbar-width: thin; }
  .rule { margin-top: 4px; font-size: 11px; color: var(--muted); }
  .pills { display: flex; gap: 6px; margin-top: 8px; flex-wrap: wrap; }
  button {
    background: #333; color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px;
    font: inherit; font-size: 12px; cursor: pointer; transition: filter 150ms ease-out;
  }
  button:hover { filter: brightness(1.25); }
  .read { margin-top: 6px; }
  .allow { background: var(--lime); color: #111; font-weight: 600; }
  .allow.risky { background: #d33; color: #fff; }
  .allow.armed { background: #f33; box-shadow: 0 0 0 2px #fff3; }
</style>
