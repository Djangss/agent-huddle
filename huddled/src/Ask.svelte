<script lang="ts">
  import type { Question, Session } from "./types";
  import { ui } from "./ui.svelte";
  import { web } from "./transport";
  let { s, answer, full = false }: { s: Session; answer: (id: string, choice: string) => void; full?: boolean } = $props(); // full: descriptions as text, not on hover
  const qs = $derived<Question[]>(s.pending?.questions ?? []);
  let picked = $state<Record<string, string[]>>({}); // question text -> chosen labels
  let other = $state<Record<string, string>>({}); // question text -> free-text "Other" answer
  const ready = $derived(qs.length > 0 && qs.every((q) => picked[q.question]?.length || other[q.question]?.trim()));
  function pick(q: Question, label: string) {
    const cur = picked[q.question] ?? [];
    picked[q.question] = !q.multiSelect ? [label] : cur.includes(label) ? cur.filter((l) => l !== label) : [...cur, label];
  }
  // Multi-select answers are comma-joined labels (Claude Code's `answers` shape), in option order. Typed text is the answer
  // as is (single choice: instead of the radio; multi: after the labels).
  const send = (e?: Event) => {
    e?.stopPropagation();
    const text = (q: Question) => other[q.question]?.trim();
    const labels = (q: Question) => q.options.map((o) => o.label).filter((l) => picked[q.question]?.includes(l));
    const answers = Object.fromEntries(qs.map((q) => [q.question, (text(q) && !q.multiSelect ? [text(q)] : [...labels(q), ...(text(q) ? [text(q)] : [])]).join(",")]));
    answer(s.id, JSON.stringify({ answers }));
    picked = {};
    other = {};
  };
  // Triage keys (App): a digit picks that option of the first unanswered question (else toggles in the first multi-select), Enter sends.
  let seen = ui.ask.seq;
  $effect(() => {
    if (ui.ask.seq === seen) return;
    seen = ui.ask.seq;
    if (!ui.ask.n) return void (ready && send());
    const q = qs.find((x) => !picked[x.question]?.length && !other[x.question]?.trim()) ?? qs.find((x) => x.multiSelect);
    const o = q?.options[ui.ask.n - 1];
    if (q && o) pick(q, o.label);
  });
</script>

{#if s.pending?.questions}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="ask" onclick={(e) => e.stopPropagation()}>
    {#each qs as q}
      <div class="tag">{q.header}</div>
      <div class="q">{q.question}</div>
      {#each q.options as o}
        <label class:full title={full ? undefined : o.description}>
          <input type={q.multiSelect ? "checkbox" : "radio"} name={q.question} checked={picked[q.question]?.includes(o.label)} onchange={() => pick(q, o.label)} />
          {#if full && o.description}<span><b>{o.label}</b><small>{o.description}</small></span>{:else}{o.label}{/if}
        </label>
      {/each}
      <input class="other" placeholder="Other…" bind:value={other[q.question]} />
    {/each}
    <div class="pills">
      <button class="send" disabled={!ready} onclick={send}>Send</button>
      {#if !web}<button onclick={(e) => { e.stopPropagation(); answer(s.id, "terminal"); }}>Type in terminal</button>{/if}
    </div>
  </div>
{/if}

<style>
  .ask { margin-top: 8px; display: flex; flex-direction: column; gap: 4px; }
  .tag { align-self: flex-start; margin-top: 4px; padding: 1px 7px; border-radius: 4px; background: var(--lime); color: #111; font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; }
  .q { font-weight: 600; padding-bottom: 6px; margin-bottom: 2px; border-bottom: 1px solid #3a3a3a; } /* separates the question from its choices */
  label { display: flex; gap: 6px; align-items: center; font-size: 12.5px; cursor: pointer; }
  label.full { align-items: flex-start; padding: 3px 0; }
  label.full span { min-width: 0; overflow-wrap: anywhere; }
  label small { display: block; color: var(--muted); font-size: 12px; line-height: 1.4; }
  input { accent-color: var(--lime); margin: 0; }
  input.other { background: #111; color: var(--text); border: 1px solid #333; border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  .pills { display: flex; gap: 6px; margin-top: 6px; }
  button {
    background: #333; color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px;
    font: inherit; font-size: 12px; cursor: pointer; transition: filter 150ms ease-out;
  }
  button:hover:not(:disabled) { filter: brightness(1.25); }
  button:disabled { opacity: 0.4; cursor: default; }
  .send { background: var(--lime); color: #111; font-weight: 600; }
</style>
