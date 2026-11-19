<script lang="ts">
  import Reply from "./Reply.svelte";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  // Any agent we can type into (tmux pane, or a voice agent's question), except while a dialog is pending: keys would land in it.
  // Hidden it takes no room; opening it grows the card while the list's single reserve (App) shrinks by the same
  // height, so the widget keeps its size. A question card keeps its field open and needs no reserve.
  let { s, fail, hover }: { s: Session; fail: (e: unknown) => void; hover: boolean } = $props();
  let using = $state(false);
  const can = $derived(!s.pending && (!!s.tmux_pane || (!!s.question && !!s.voice)));
  const show = $derived(can && (!!s.question || hover || using || ui.reply === s.id));
  const transient = $derived(show && !s.question);
  $effect(() => {
    if (!transient) return;
    ui.open = s.id;
    return () => void (ui.open === s.id && (ui.open = null));
  });
  $effect(() => void (s.state !== "working" && ui.queued[s.id] && delete ui.queued[s.id]));
  const hint = $derived(ui.queued[s.id] ? "Queued: your message waits its turn (↑ recalls it)" : s.state === "working" ? "Working: your message waits its turn, nothing is interrupted" : "Reply… (↑ recalls your last message)");
</script>

{#if can}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="slot" class:show inert={!show} onfocusin={() => (using = true)} onfocusout={() => ((using = false), ui.reply === s.id && (ui.reply = null))}>
    <Reply {s} {fail} focus={ui.reply === s.id} {hint} />
  </div>
{/if}

<style>
  /* --reply-h is shared with the reserve in App.svelte: both animate the same height in opposite directions */
  .slot { height: 0; overflow: hidden; opacity: 0; transform: translateY(6px); transition: height 200ms ease-out, opacity 180ms ease-out, transform 220ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
  .slot.show { height: var(--reply-h); opacity: 1; transform: none; }
  @media (prefers-reduced-motion: reduce) { .slot { transition: none; } }
</style>
