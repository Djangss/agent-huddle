<script lang="ts">
  import type { Session } from "./types";
  let { s }: { s: Pick<Session, "agent"> } = $props();
  const codex = $derived(s.agent === "codex");
</script>

<span class="agent" class:codex title={codex ? "Codex CLI session" : "Claude Code session"}>{codex ? "Codex" : "Claude"}</span>

<style>
  /* Which tool runs the session, in the colour its agents have next to their name. */
  .agent { display: inline-block; flex: none; font-size: 10px; font-weight: 600; line-height: 1; padding: 2px 5px; border-radius: 999px; vertical-align: 1px; color: var(--claude); background: color-mix(in srgb, currentColor 18%, transparent); }
  .agent.codex { color: var(--codex); }
</style>
