<script lang="ts">
  import { invoke } from "./transport";
  import Icon from "./Icon.svelte";
  import { ciWord, reviewWord } from "./detail";
  import type { PrView, Ref } from "./types";
  // Issue and PR links, with the open PR's CI and review inside its button. full: one line each with the title (detail view);
  // else a small tag with the number, and a PR's state when it is not open.
  let { issue, pr, view = null, full = false, fail }: { issue: Ref | null; pr: Ref | null; view?: PrView | null; full?: boolean; fail?: (e: unknown) => void } = $props();
  // CI: mark and word in the detail view (which checks failed: on hover and in the PR box), the mark alone on a card.
  const ci = $derived(view?.state === "open" ? ciWord(view) : "");
  const review = $derived(view?.state === "open" ? reviewWord(view) : "");
  const marks: Record<string, string> = { running: "clock", passed: "check-circle", failed: "x-circle" };
  const go = (r: Ref) => (e: Event) => (e.stopPropagation(), r.url && invoke("open_url", { url: r.url }).catch((x) => fail?.(x)));
</script>

{#snippet label(r: Ref, kind: string, isPr: boolean)}
  {@const state = r.state && (isPr && r.state !== "open" || full && !r.title) ? r.state : ""}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <svelte:element this={r.url ? "button" : "span"} class="ref {isPr ? (r.state ?? '') : 'issue'}" class:full title={r.title ?? undefined} onclick={r.url ? go(r) : undefined}>
    <span class="tag">
      <svg viewBox="0 0 16 16" aria-hidden="true">
        {#if !isPr}<circle cx="8" cy="8" r="6.2" /><circle cx="8" cy="8" r="1" />
        {:else if r.state === "merged"}<circle cx="4" cy="3.5" r="1.8" /><circle cx="4" cy="12.5" r="1.8" /><circle cx="12" cy="8.5" r="1.8" /><path d="M4 5.3v5.4M4 5.3c.3 2.2 2.4 3.2 6.2 3.2" />
        {:else}<circle cx="4" cy="3.5" r="1.8" /><circle cx="4" cy="12.5" r="1.8" /><circle cx="12" cy="12.5" r="1.8" /><path d="M4 5.3v5.4M12 10.7V6a2 2 0 0 0-2-2H7.6M9.5 2 7.5 4l2 2" />{/if}
      </svg>
      <b>{kind} #{r.number}</b>
      {#if full && r.title}<span class="name">{r.title}</span>{/if}
      {#if state}<span class="state">{state}</span>{/if}
      {#if isPr && ci && view}<span class="ci {view.ci}" title={ci}><Icon name={marks[view.ci]} size={14} /><span class:sr={!full}>CI {view.ci}</span></span>{/if}
      {#if isPr && review && view}<span class="ci review" title={review}><Icon name="chat-bubble-left-right" size={14} /><span>{[view.threads || "", view.changes ? "changes requested" : ""].filter(Boolean).join(" · ")}</span></span>{/if}
    </span>
  </svelte:element>
{/snippet}

{#if issue || pr}
  <span class="refs" class:full>
    {#if issue}{@render label(issue, "Issue", false)}{/if}
    {#if pr}{@render label(pr, "PR", true)}{/if}
  </span>
{/if}

<style>
  .refs { display: inline-flex; flex-wrap: wrap; gap: 6px; min-width: 0; max-width: 100%; }
  .refs.full { flex-direction: column; flex-wrap: nowrap; gap: 4px; width: 100%; max-width: 620px; }
  /* The button is the touch target (44 px on the web), .tag what you see. */
  .ref { --c: #7ab0ff; display: inline-flex; align-items: center; min-width: 0; max-width: 100%; background: none; border: 0; padding: 0; font: inherit; color: var(--text); text-align: left; }
  .ref.issue { --c: var(--soft); } /* colour is for a PR's state */
  .ref.merged { --c: #bd9bff; }
  .ref.closed { --c: var(--muted); }
  .tag { display: flex; align-items: center; gap: 5px; min-width: 0; max-width: 100%; box-sizing: border-box; padding: 2px 8px 2px 6px; border-radius: 7px; font-size: 12px; line-height: 18px; white-space: nowrap; background: color-mix(in srgb, var(--c) 16%, transparent); }
  .full > .tag { width: 100%; min-height: inherit; gap: 8px; padding: 5px 10px; font-size: 13px; }
  button.ref { cursor: pointer; }
  button.ref:hover > .tag { background: color-mix(in srgb, var(--c) 30%, transparent); }
  svg { width: 14px; height: 14px; flex: none; fill: none; stroke: var(--c); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
  .full svg { width: 16px; height: 16px; }
  b { flex: none; font-weight: 700; color: var(--c); }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .state { flex: none; color: var(--c); }
  .ci { position: relative; flex: none; display: inline-flex; align-items: center; gap: 3px; color: var(--warn); }
  .ci.passed { color: var(--ok); }
  .ci.failed { color: var(--bad-text); }
  @media (pointer: fine) { .ref { min-height: 0 !important; } } /* a mouse needs no 44 px */
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
