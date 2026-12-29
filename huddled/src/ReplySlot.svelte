<script lang="ts">
  import Icon from "./Icon.svelte";
  import Reply from "./Reply.svelte";
  import { nick } from "./names";
  import type { Session } from "./types";
  import { ticked, ui } from "./ui.svelte";
  import { web } from "./transport";
  import { tick } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  // Any agent we can type into (tmux pane), except while a dialog is pending: keys would land in it.
  // On hover / `r` the field floats over the free part of the card's footer line, next to its tags: the card keeps its height,
  // so nothing below moves. A question card keeps its field open in the flow, as before.
  let { s, fail, hover }: { s: Session; fail: (e: unknown) => void; hover: boolean } = $props();
  let using = $state(false);
  // A touch screen fires pointerenter on tap: hover opens the field only with a real pointer (the widget, or the PWA on a computer).
  const mouse = new MediaQuery("hover: hover");
  const can = $derived(!s.pending && !!s.tmux_pane);
  // Touch has no hover: a microphone on the card opens the field, which stays until the words are sent or erased.
  const touch = $derived(web && !mouse.current);
  const talk = $derived(touch && !s.question && (ui.mic?.id === s.id || (ui.said === s.id && (using || !!ui.drafts[`${s.id}:reply`]?.trim()))));
  let reply = $state<Reply>();
  let slot = $state<HTMLElement>();
  // The field grows with the words: its buttons stay on the screen.
  $effect(() => {
    if (talk && ui.mic) void ui.mic.text, tick().then(() => slot?.scrollIntoView({ block: "nearest" }));
  });
  // Ticks attached: the field stays open, on a line of its own, so that its label shows.
  const own = $derived(!!ticked(s));
  const show = $derived(can && (own || talk || !!s.question || (hover && (!web || mouse.current)) || using || ui.reply === s.id || ui.mic?.id === s.id));
  const hint = $derived(s.state === "working" ? "Working: sent when this turn ends" : "Reply… (↑ recalls your last message)");
</script>

{#if can}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:this={slot} class="slot" class:show class:flow={!!s.question || own || talk} class:own class:talk inert={!show} onfocusin={() => (using = true)} onfocusout={() => ((using = false), ui.reply === s.id && (ui.reply = null))}>
    <Reply bind:this={reply} {s} {fail} multi={talk} focus={ui.reply === s.id} {hint} />
  </div>
  {#if touch && ui.speech && !show}<button class="ghost talk-to" title="Dictate" aria-label="Dictate to {nick(s)}" onclick={(e) => (e.stopPropagation(), (ui.said = s.id), reply?.dictate())}><Icon name="microphone" size={16} /></button>{/if}
{/if}

<style>
  .slot { position: absolute; inset: -4px 0 -4px auto; width: 100%; min-width: 190px; display: flex; align-items: center; z-index: 2; background: var(--slot-bg, var(--lift));
    opacity: 0; transform: translateY(4px); pointer-events: none; transition: opacity 160ms ease-out, transform 200ms cubic-bezier(0.2, 0.9, 0.3, 1.2); }
  .slot.show { opacity: 1; transform: none; pointer-events: auto; }
  .slot.flow { position: static; display: block; min-width: 0; background: none; padding: 0; }
  /* floating: slim enough to sit on the footer line only, clear of the mic / jump / close buttons above it */
  .slot :global(.reply) { flex: 1; min-width: 0; margin-top: 0; gap: 4px; }
  .slot:not(.flow) :global(.reply input) { padding: 1px 7px; font-size: 11.5px; line-height: 16px; }
  .slot:not(.flow) :global(.reply button) { padding: 1px 10px; font-size: 11px; line-height: 16px; }
  .slot.flow :global(.reply) { margin-top: 8px; }
  .slot.own { flex: 1 1 100%; }
  .talk-to { min-width: 44px; min-height: 40px; margin: -12px -8px -12px 4px; } /* a thumb-sized target, without a thumb-sized line */
  @media (prefers-reduced-motion: reduce) { .slot { transition: none; } }
</style>
