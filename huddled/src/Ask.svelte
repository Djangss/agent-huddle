<script lang="ts">
  import type { Question, Session } from "./types";
  import { ui, setDraft } from "./ui.svelte";
  import { web } from "./transport";
  // full: descriptions as text, not on hover; cards: the desktop page, options as bordered cards with the key that picks them
  let { s, answer, full = false, cards = false }: { s: Session; answer: (id: string, choice: string) => void; full?: boolean; cards?: boolean } = $props();
  const qs = $derived<Question[]>(s.pending?.questions ?? []);
  let picked = $state<Record<string, string[]>>({}); // question text -> chosen labels
  // question text -> free-text "Other" answer, kept as the session's "ask" draft (JSON) so it survives switching sessions
  const other = $derived.by((): Record<string, string> => { try { return JSON.parse(ui.drafts[`${s.id}:ask`] || "{}"); } catch { return {}; } });
  const setOther = (q: string, v: string) => {
    const o = { ...other, [q]: v };
    if (!v) delete o[q];
    setDraft(s.id, "ask", Object.keys(o).length ? JSON.stringify(o) : "");
  };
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
    setDraft(s.id, "ask", "");
  };
  // The question the digit keys answer now: the first one without an answer, else the first multi-select.
  const keyed = $derived(qs.find((x) => !picked[x.question]?.length && !other[x.question]?.trim()) ?? qs.find((x) => x.multiSelect) ?? (cards ? qs.at(-1) : undefined));
  // Keys (App): a digit picks that option, Enter sends.
  let seen = ui.ask.seq;
  $effect(() => {
    if (ui.ask.seq === seen) return;
    seen = ui.ask.seq;
    if (ui.ask.id !== s.id) return;
    if (!ui.ask.n) return void (ready && send());
    const q = keyed;
    const o = q?.options[ui.ask.n - 1];
    if (q && o) pick(q, o.label);
  });
</script>

{#if s.pending?.questions}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="ask" class:cards onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Enter" && ready && (e.target as HTMLElement).tagName === "INPUT" && (e.preventDefault(), send(e))}>
    {#each qs as q}
      <div class="tag">{q.header}</div>
      <div class="q">{q.question}</div>
      {#each q.options as o, i}
        <label class:full class:on={picked[q.question]?.includes(o.label)} title={full ? undefined : o.description}>
          <input type={q.multiSelect ? "checkbox" : "radio"} name={q.question} checked={picked[q.question]?.includes(o.label)} onchange={() => pick(q, o.label)} />
          {#if full && o.description}<span><b>{o.label}</b><small>{o.description}</small></span>{:else}{o.label}{/if}
          {#if cards && q === keyed && i < 9}<kbd>{i + 1}</kbd>{/if}
        </label>
      {/each}
      <input class="other" placeholder="Other…" bind:value={() => other[q.question] ?? "", (v) => setOther(q.question, v)} />
    {/each}
    <div class="pills">
      <button class="send" disabled={!ready} onclick={send}>{#if cards}Send answer<kbd>Enter</kbd>{:else}Send{/if}</button>
      {#if !web}<button onclick={(e) => { e.stopPropagation(); answer(s.id, "terminal"); }}>Type in terminal</button>{/if}
    </div>
  </div>
{/if}

<style>
  .ask { margin-top: 8px; display: flex; flex-direction: column; gap: 4px; }
  .tag { align-self: flex-start; margin-top: 4px; padding: 1px 7px; border-radius: 4px; background: var(--lime); color: var(--on-lime); font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; }
  .q { font-weight: 600; padding-bottom: 6px; margin-bottom: 2px; border-bottom: 1px solid var(--line); } /* separates the question from its choices */
  label { display: flex; gap: 6px; align-items: center; font-size: 12.5px; cursor: pointer; }
  label.full { align-items: flex-start; padding: 3px 0; }
  label.full span { min-width: 0; overflow-wrap: anywhere; }
  label small { display: block; color: var(--muted); font-size: 12px; line-height: 1.4; }
  input { accent-color: var(--lime); margin: 0; }
  input.other { background: var(--well); color: var(--text); border: 1px solid var(--line); border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  .cards { margin: 0; gap: 8px; }
  .cards .q { border: 0; padding: 0; margin: 0 0 2px; font-size: 15px; }
  .cards label { gap: 12px; padding: 10px 14px; border: 1px solid var(--line); border-radius: 10px; font-size: 14px; line-height: 1.5; }
  .cards label > input { margin-top: 4px; flex: none; }
  .cards label:hover { background: var(--lift); }
  .cards label.on { border-color: var(--lime); background: color-mix(in srgb, var(--lime) 11%, var(--well)); }
  .cards label small { font-size: 13px; color: var(--muted); }
  .cards input.other { padding: 8px 12px; border-radius: 8px; }
  .cards button { font-size: 14px; padding: 6px 14px; border-radius: 8px; }
  kbd { font: 11px "JetBrains Mono", monospace; border: 1px solid currentColor; border-radius: 4px; padding: 0 4px; opacity: 0.65; margin-left: auto; }
  button kbd { margin-left: 6px; }
  .pills { display: flex; gap: 6px; margin-top: 6px; }
  button {
    background: var(--btn); color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px;
    font: inherit; font-size: 12px; cursor: pointer; transition: filter 150ms ease-out;
  }
  button:hover:not(:disabled) { filter: brightness(1.25); }
  button:disabled { opacity: 0.4; cursor: default; }
  .send { background: var(--lime); color: var(--on-lime); font-weight: 600; }
</style>
