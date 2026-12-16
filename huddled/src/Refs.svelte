<script lang="ts">
  import { invoke } from "./transport";
  import Icon from "./Icon.svelte";
  import { ciWord, reviewWord } from "./detail";
  import type { PrView, Ref } from "./types";
  // Issue (circle) and PR (square) labels. full: with the title (detail view); else number and, for a PR, a non-open state.
  let { issue, pr, view = null, full = false, fail }: { issue: Ref | null; pr: Ref | null; view?: PrView | null; full?: boolean; fail?: (e: unknown) => void } = $props();
  const text = (kind: string, r: Ref, isPr: boolean) => {
    const tail = full ? (r.title ?? (r.state ?? "")) + (full && r.title && isPr && r.state ? ` · ${r.state}` : "") : isPr && r.state && r.state !== "open" ? r.state : "";
    return `${kind} #${r.number}${tail ? ` · ${tail}` : ""}`;
  };
  // CI of the open PR: mark and word in the detail view, the mark alone on a card.
  const ci = $derived(view?.state === "open" ? ciWord(view) : "");
  const review = $derived(view?.state === "open" ? reviewWord(view) : "");
  const marks: Record<string, string> = { running: "clock", passed: "check-circle", failed: "x-circle" };
  const go = (r: Ref) => (e: Event) => (e.stopPropagation(), r.url && invoke("open_url", { url: r.url }).catch((x) => fail?.(x)));
</script>

{#snippet label(r: Ref, kind: string, isPr: boolean)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <svelte:element this={r.url ? "button" : "span"} class="ref {kind.toLowerCase()} {r.state ?? ''}" title={r.title ?? undefined} onclick={r.url ? go(r) : undefined}>
    <i></i><span>{text(kind, r, isPr)}</span>
  </svelte:element>
{/snippet}

{#if issue || pr}
  <span class="refs">
    {#if issue}{@render label(issue, "Issue", false)}{/if}
    {#if pr}{@render label(pr, "PR", true)}{/if}
    {#if ci && view}<span class="ci {view.ci}" title={ci}><Icon name={marks[view.ci]} size={12} />{#if full}<span>{ci}</span>{:else}<span class="sr">{ci}</span>{/if}</span>{/if}
    {#if review && view}<span class="ci review" title={review}><Icon name="chat-bubble-left-right" size={12} /><span>{full ? review : [view.threads || "", view.changes ? "changes requested" : ""].filter(Boolean).join(" · ")}</span></span>{/if}
  </span>
{/if}

<style>
  .refs { display: inline-flex; flex-wrap: wrap; gap: 8px; min-width: 0; max-width: 100%; }
  .ref { max-width: 100%; display: inline-flex; align-items: center; gap: 4px; background: none; border: 0; padding: 0; font: inherit; font-size: 11px; color: #5b9cf5; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ref span { min-width: 0; overflow: hidden; text-overflow: ellipsis; } /* a bare text node in a flex box never gets the ellipsis */
  button.ref { cursor: pointer; }
  button.ref:hover { filter: brightness(1.3); }
  i { width: 8px; height: 8px; flex: none; border: 1.5px solid currentColor; box-sizing: border-box; }
  .issue i { border-radius: 50%; }
  .pr i { border-radius: 2px; }
  .ci { position: relative; display: inline-flex; align-items: center; gap: 3px; min-width: 0; max-width: 100%; font-size: 11px; color: #f5a623; }
  .ci.passed { color: #6fdc8c; }
  .ci.failed { color: #ef5350; }
  .ci span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ci .sr { position: absolute; width: 1px; height: 1px; clip-path: inset(50%); }
  .ref.merged { color: #a97cf5; }
  .ref.closed { color: var(--muted); }
</style>
