<script lang="ts">
  import type { Snippet } from "svelte";
  // through: in a list, where a click opens the agent like the rest of its row. Elsewhere a click shows the tip, the only way to see it on a touch screen.
  let { label, through = false, children, content }: { label: string; through?: boolean; children: Snippet; content: Snippet } = $props();
  let trigger: HTMLButtonElement;
  let tip: HTMLSpanElement;
  let visible = $state(false);
  let touch = false;

  // Truncated session titles clip ordinary tooltips. Position in the top layer instead.
  function show() {
    const rect = trigger.getBoundingClientRect();
    tip.showPopover();
    tip.style.left = Math.max(4, Math.min(rect.left - 5, innerWidth - tip.offsetWidth - 4)) + "px";
    const above = rect.top - tip.offsetHeight - 4;
    tip.style.top = (above >= 4 ? above : rect.bottom + 4) + "px";
    visible = true;
  }
  function hide() {
    tip.hidePopover();
    visible = false;
  }
  $effect(() => {
    if (!visible) return;
    const outside = (e: Event) => { if (!trigger.contains(e.target as Node)) hide(); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") hide(); };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("keydown", escape);
    };
  });
</script>

<button class="session-hint" class:through bind:this={trigger} aria-label={label} aria-expanded={through ? undefined : visible}
  type="button" onpointerenter={(e) => { if (e.pointerType !== "touch") show(); }}
  onpointerleave={(e) => { if (e.pointerType !== "touch") hide(); }}
  onpointerdown={(e) => { touch = e.pointerType === "touch"; }}
  onfocus={() => { if (trigger.matches(":focus-visible") && !touch) show(); }}
  onblur={() => { touch = false; hide(); }}
  onkeydown={(e) => { touch = false; if (e.key === "Enter" || e.key === " ") e.stopPropagation(); }}
  onclick={(e) => {
    if (through) return;
    e.stopPropagation();
    if (visible && (touch || !e.detail)) hide(); else show();
  }}>{@render children()}</button>
<span class="tip" popover="manual" bind:this={tip} aria-hidden="true">{@render content()}</span>

<style>
  button { position: relative; background: none; color: inherit; border: 0; padding: 0; font: inherit; cursor: help; border-radius: 4px; }
  .through { cursor: inherit; }
  button:focus-visible { outline: 1px solid var(--lime); }
  .tip {
    position: fixed; inset: auto; margin: 0; max-width: calc(100vw - 8px); box-sizing: border-box;
    white-space: normal; overflow-wrap: anywhere; pointer-events: none; padding: 6px 9px;
    color: var(--text); background: var(--lift); border: 1px solid var(--line); border-radius: 9px;
    font: 500 12px/1.45 Inter, system-ui, sans-serif; text-align: left; box-shadow: 0 6px 20px #0008;
  }
</style>
