<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Ref } from "./types";
  // Issue (circle) and PR (square) labels. full: with the title (detail view); else number and, for a PR, a non-open state.
  let { issue, pr, full = false, fail }: { issue: Ref | null; pr: Ref | null; full?: boolean; fail?: (e: unknown) => void } = $props();
  const text = (kind: string, r: Ref, isPr: boolean) => {
    const tail = full ? (r.title ?? (r.state ?? "")) + (full && r.title && isPr && r.state ? ` · ${r.state}` : "") : isPr && r.state && r.state !== "open" ? r.state : "";
    return `${kind} #${r.number}${tail ? ` · ${tail}` : ""}`;
  };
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
  .ref.merged { color: #a97cf5; }
  .ref.closed { color: var(--muted); }
</style>
