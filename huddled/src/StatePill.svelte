<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  let { s }: { s: Session } = $props();
  const icon = $derived(({ done: "check", idle: s.exchanges.length ? "moon" : "sparkles", error: "exclamation-triangle" } as Record<string, string>)[s.state]);
  const label = $derived(s.state === "working" && s.total ? `working ${s.done}/${s.total}` : s.state === "idle" && !s.exchanges.length ? "ready" : s.state);
</script>

<span class="pill" data-state={s.state}>
  {#if s.state === "working" || s.state === "waiting"}<i></i>{:else if icon}<Icon name={icon} size={12} />{/if}{label}
</span>

<style>
  .pill { display: inline-flex; align-items: center; gap: 4px; flex: 0 1 auto; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 11.5px; font-weight: 600; color: var(--st, var(--muted)); }
  i { width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
  [data-state="waiting"] i { animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { [data-state="waiting"] i { animation: none; } }
</style>
