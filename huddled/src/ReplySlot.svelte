<script lang="ts">
  import Reply from "./Reply.svelte";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  import { web } from "./transport";
  import { MediaQuery } from "svelte/reactivity";
  // Any agent we can type into (tmux pane, or a voice agent's question), except while a dialog is pending: keys would land in it.
  // On hover / `r` the field floats over the bottom of the card (its footer line): the card keeps its height, so nothing
  // below moves. A question card keeps its field open in the flow, as before.
  let { s, fail, hover }: { s: Session; fail: (e: unknown) => void; hover: boolean } = $props();
  let using = $state(false);
  // A touch screen fires pointerenter on tap: hover opens the field only with a real pointer (the widget, or the PWA on a computer).
  const mouse = new MediaQuery("hover: hover");
  const can = $derived(!s.pending && (!!s.tmux_pane || (!!s.question && !!s.voice)));
  const show = $derived(can && (!!s.question || (hover && (!web || mouse.current)) || using || ui.reply === s.id));
  $effect(() => void (s.state !== "working" && ui.queued[s.id] && delete ui.queued[s.id]));
  const hint = $derived(ui.queued[s.id] ? "Queued: your message waits its turn (↑ recalls it)" : s.state === "working" ? "Working: your message waits its turn, nothing is interrupted" : "Reply… (↑ recalls your last message)");
</script>

{#if can}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="slot" class:show class:flow={!!s.question} inert={!show} onfocusin={() => (using = true)} onfocusout={() => ((using = false), ui.reply === s.id && (ui.reply = null))}>
    <Reply {s} {fail} focus={ui.reply === s.id} {hint} />
  </div>
{/if}

<style>
  .slot { position: absolute; left: 0; right: 0; bottom: -5px; z-index: 2; /* into the card's bottom padding */ background: var(--slot-bg, #292929);
    opacity: 0; transform: translateY(4px); pointer-events: none; transition: opacity 160ms ease-out, transform 200ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
  .slot.show { opacity: 1; transform: none; pointer-events: auto; }
  .slot.flow { position: static; background: none; padding: 0; }
  /* floating: slim enough to sit on the footer line only, clear of the mic / jump / close buttons above it */
  .slot :global(.reply) { margin-top: 0; gap: 4px; }
  .slot:not(.flow) :global(.reply input) { padding: 1px 7px; font-size: 11.5px; line-height: 16px; }
  .slot:not(.flow) :global(.reply button) { padding: 1px 10px; font-size: 11px; line-height: 16px; }
  .slot.flow :global(.reply) { margin-top: 8px; }
  @media (prefers-reduced-motion: reduce) { .slot { transition: none; } }
</style>
