<script lang="ts">
  import { web } from "./transport";
  import ModelSheet from "./ModelSheet.svelte";
  import Refs from "./Refs.svelte";
  import type { Snippet } from "svelte";
  import type { Session } from "./types";
  // refs: false in the detail view, which shows them at the top. tags: before them. children: the reply field of a card or row, over the rest of the line.
  let { s, fail, refs = true, tags, children }: { s: Session; fail?: (e: unknown) => void; refs?: boolean; tags?: Snippet; children?: Snippet } = $props();
  const modes: Record<string, string> = { plan: "plan", auto: "auto", acceptEdits: "accept", bypassPermissions: "bypass" };
  const mode = $derived(modes[s.mode]);
  const uses = $derived([s.model, s.effort].filter(Boolean).join(" · "));
  let sheet = $state(false); // model and effort, from the web detail view
  const blocks = $derived(s.ctx_pct == null ? 0 : Math.max(1, Math.round(s.ctx_pct / 25)));
</script>

<div class="footer">
  {@render tags?.()}
  {#if refs}<Refs issue={s.issue} pr={s.pr} view={s.pr_watch.view} {fail} />{/if}
  <span class="rest"><span class="meta">
    {#if s.ctx_pct != null}
      <span class="gauge" class:hot={s.ctx_pct > 80} title="Context window">
        {#each [0, 1, 2, 3] as i}<b class:on={i < blocks}></b>{/each}
        {s.ctx_exact_at ? "" : "~"}{s.ctx_pct}%
      </span>
    {/if}
    {#if mode}<span class:bypass={s.mode === "bypassPermissions"}>{mode}</span>{/if}
    {#if (web || s.agent === "codex") && !refs && s.tmux_pane}
      <span><button class="ghost uses" aria-haspopup="dialog" title="Change model or effort" onclick={() => (sheet = true)}>{uses || "Model"}</button></span>
    {/if}
  </span>{@render children?.()}</span>
</div>
{#if sheet}<ModelSheet {s} done={() => (sheet = false)} />{/if}

<style>
  /* Wraps on a phone: the tags keep their size and the meta goes under them. */
  .footer { position: relative; display: flex; flex-wrap: wrap; align-items: center; gap: 0 8px; margin-top: 6px; font-size: 11px; color: var(--muted); min-width: 0; }
  .footer :global(.chips) { margin: 0; }
  .rest { position: relative; display: flex; flex: 1 0 auto; align-self: stretch; align-items: center; justify-content: flex-end; }
  .rest:focus-within { position: static; } /* typing: the reply field takes the whole line */
  .footer:has(.rest:focus-within):not(:has(:global(.slot.own))) > :not(.rest) { visibility: hidden; }
  .rest:has(:global(.slot.own)) { flex: 1 1 100%; flex-wrap: wrap; min-width: 0; } /* ticks attached: the field goes under the meta */
  .rest:has(:global(.slot.talk)) { flex: 1 1 100%; min-width: 0; } /* dictating on a phone: the field gets a line of its own */
  .rest:has(:global(.slot.talk)) .meta { display: none; }
  .meta { display: inline-flex; align-items: center; gap: 0; flex: none; }
  .meta > span + span::before { content: "·"; margin: 0 5px; }
  .gauge { display: inline-flex; align-items: center; gap: 2px; }
  .gauge b { width: 5px; height: 9px; border-radius: 1px; background: var(--btn); margin: 0; }
  .gauge b.on { background: var(--muted); }
  .gauge b:last-of-type { margin-right: 4px; }
  .gauge.hot { color: var(--warn); }
  .gauge.hot b.on { background: var(--warn); }
  .uses { margin: -2px -5px; } /* text, until the pointer is on it */
  .bypass { color: var(--bad-text); }
</style>
