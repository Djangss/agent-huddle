<script lang="ts">
  import type { Session } from "./types";
  import type { Snippet } from "svelte";
  import { nick } from "./names";
  import AgentMark from "./AgentMark.svelte";
  import SessionHint from "./SessionHint.svelte";

  // row: shown in a list, where clicking the name opens the agent.
  let { s, row = false, children }: { s: Session; row?: boolean; children: Snippet } = $props();
  const agent = $derived(s.agent === "codex" ? "codex" : "claude");
  const provider = $derived(agent === "codex" ? "Codex" : "Claude");
  const details = $derived([s.model, s.effort && `${s.effort} effort`].filter(Boolean).join(" · "));
  const path = $derived(s.worktree_root || (s.worktree ? s.cwd : s.repo) || s.cwd);
</script>

<span class="identity" class:codex={agent === "codex"}>
  <SessionHint through={row} label={[nick(s), provider, details].filter(Boolean).join(", ")}>
    <span class="dot"></span>{@render children()}
    {#snippet content()}
      <strong><AgentMark {agent} />{provider}</strong>{#if details} <span class="meta">{details}</span>{/if}
    {/snippet}
  </SessionHint>{#if s.branch}
    <SessionHint through={row} label={`Branch ${s.branch}, ${path}`}>
      <svg class="branch" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
        <circle cx="6" cy="18" r="3" /><circle cx="18" cy="6" r="3" /><path d="M6 3v12m12-6c0 6-7 4-10 7" />
      </svg>
      {#snippet content()}
        <b>{s.branch}</b>
        {#if path}<code>{path}</code>{/if}
      {/snippet}
    </SessionHint>
  {/if}
</span>

<style>
  .identity { --provider: var(--claude); white-space: nowrap; }
  .identity.codex { --provider: var(--codex); }
  .dot { display: inline-block; width: 8px; height: 8px; margin-right: 7px; vertical-align: middle; border-radius: 50%; background: var(--provider); }
  .branch { width: 15px; height: 15px; vertical-align: middle; color: var(--muted); margin: 0 4px; }
  .branch:hover { color: var(--text); }
  strong { display: inline-flex; align-items: center; gap: 5px; color: var(--provider); vertical-align: middle; }
  strong :global(svg) { width: 15px; height: 15px; margin: 0; }
  .meta { vertical-align: middle; margin-left: 3px; color: var(--soft); }
  code { display: block; color: var(--soft); font-size: 11px; }
</style>
