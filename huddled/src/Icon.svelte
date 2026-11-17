<script lang="ts">
  import { outline, solid as filled } from "./icons";
  // Heroicons SVG inlined as markup; they draw with currentColor, so CSS `color` tints them.
  let { name, size = 16, solid = false }: { name: string; size?: number; solid?: boolean } = $props();
  const svg = $derived((solid ? filled : outline)[name] ?? "");
</script>

<span class="icon" style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html svg}</span>

<style>
  .icon { display: inline-flex; flex: none; vertical-align: -0.2em; }
  .icon :global(svg) { width: 100%; height: 100%; }
</style>
