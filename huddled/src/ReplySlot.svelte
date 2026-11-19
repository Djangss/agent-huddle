<script lang="ts">
  import Reply from "./Reply.svelte";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  // Any agent we can type into (tmux pane, or a voice agent's question), except while a dialog is pending: keys would land in it.
  // The slot keeps its height even when hidden, so opening the field never resizes the card or the widget.
  let { s, fail, hover }: { s: Session; fail: (e: unknown) => void; hover: boolean } = $props();
  let using = $state(false);
  const can = $derived(!s.pending && (!!s.tmux_pane || (!!s.question && !!s.voice)));
  const show = $derived(can && (!!s.question || hover || using || ui.reply === s.id));
</script>

{#if can}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="slot" class:show inert={!show} onfocusin={() => (using = true)} onfocusout={() => ((using = false), ui.reply === s.id && (ui.reply = null))}>
    <Reply {s} {fail} focus={ui.reply === s.id} />
  </div>
{/if}

<style>
  .slot { opacity: 0; transform: translateY(6px) scale(0.98); transform-origin: left center; transition: opacity 180ms ease-out, transform 220ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
  .slot.show { opacity: 1; transform: none; }
  @media (prefers-reduced-motion: reduce) { .slot { transition: none; } }
</style>
