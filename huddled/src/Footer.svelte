<script lang="ts">
  import { web } from "./transport";
  import ModelSheet from "./ModelSheet.svelte";
  import Refs from "./Refs.svelte";
  import type { Session } from "./types";
  let { s, fail, refs = true }: { s: Session; fail?: (e: unknown) => void; refs?: boolean } = $props(); // refs: false in the detail view, which shows them at the top
  const modes: Record<string, string> = { plan: "plan", auto: "auto", acceptEdits: "accept", bypassPermissions: "bypass" };
  const mode = $derived(modes[s.mode]);
  const uses = $derived([s.model, s.effort].filter(Boolean).join(" · "));
  let sheet = $state(false); // model and effort, from the web detail view
  const blocks = $derived(s.ctx_pct == null ? 0 : Math.max(1, Math.round(s.ctx_pct / 25)));
</script>

<div class="footer">
  {#if refs}<Refs issue={s.issue} pr={s.pr} view={s.pr_watch.view} {fail} />{/if}
  <span class="meta">
    {#if s.ctx_pct != null}
      <span class="gauge" class:hot={s.ctx_pct > 80} title="Context window">
        {#each [0, 1, 2, 3] as i}<b class:on={i < blocks}></b>{/each}
        {s.ctx_exact_at ? "" : "~"}{s.ctx_pct}%
      </span>
    {/if}
    {#if mode}<span class:bypass={s.mode === "bypassPermissions"}>{mode}</span>{/if}
    {#if (web || s.agent === "codex") && !refs && s.tmux_pane && !s.voice}
      <span><button class="uses" aria-haspopup="dialog" title="Change model or effort" onclick={() => (sheet = true)}>{uses || "Model"}</button></span>
    {:else if uses}<span>{uses}</span>{/if}
  </span>
</div>
{#if sheet}<ModelSheet {s} done={() => (sheet = false)} />{/if}

<style>
  /* Wraps on a phone: the tags keep their size and the meta goes under them. */
  .footer { display: flex; flex-wrap: wrap; align-items: center; gap: 0 8px; margin-top: 6px; font-size: 11px; color: var(--muted); min-width: 0; }
  .meta { display: inline-flex; align-items: center; gap: 0; flex: none; margin-left: auto; }
  .meta > span + span::before { content: "·"; margin: 0 5px; }
  .gauge { display: inline-flex; align-items: center; gap: 2px; }
  .gauge b { width: 5px; height: 9px; border-radius: 1px; background: #3a3a3a; margin: 0; }
  .gauge b.on { background: var(--muted); }
  .gauge b:last-of-type { margin-right: 4px; }
  .gauge.hot { color: #f5a623; }
  .gauge.hot b.on { background: #f5a623; }
  .uses { min-height: 44px; padding: 0 12px; border: 0; border-radius: 999px; background: var(--card); color: var(--text); font: inherit; font-size: 13px; cursor: pointer; }
  .bypass { color: #ef5350; }
</style>
