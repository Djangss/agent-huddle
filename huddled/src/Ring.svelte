<script lang="ts">
  let { done, total, size = 30 }: { done: number; total: number; size?: number } = $props();
  const r = $derived(size / 2 - 2.5);
  const c = $derived(2 * Math.PI * r);
  const off = $derived(c * (1 - Math.min(Math.max(done / total, 0), 1)));
</script>

<svg class="ring" class:full={done >= total} width={size} height={size} viewBox="0 0 {size} {size}" role="img" aria-label="{done} of {total} tasks done">
  <circle class="track" cx={size / 2} cy={size / 2} {r} />
  <!-- Rotated so progress starts at 12 o'clock; only the offset changes, so the transition runs once per count change. -->
  <circle class="arc" cx={size / 2} cy={size / 2} {r} stroke-dasharray={c} style:stroke-dashoffset={off} transform="rotate(-90 {size / 2} {size / 2})" />
  <text x="50%" y="50%" dominant-baseline="central" text-anchor="middle" font-size={size * (total > 9 ? 0.26 : 0.32)}>{done}/{total}</text>
</svg>

<style>
  .ring { flex: none; display: block; }
  circle { fill: none; stroke-width: 3; }
  .track { stroke: var(--btn); }
  .arc { stroke: var(--lime); transition: stroke-dashoffset 300ms ease-out; }
  .full .arc { stroke: var(--done); }
  text { fill: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; }
  @media (prefers-reduced-motion: reduce) {
    .arc { transition: none; }
  }
</style>
