<script lang="ts">
  import Icon from "./Icon.svelte";
  import { tick, type Snippet } from "svelte";
  import { hitArea } from "./hit";
  import { web } from "./transport";
  import { ui } from "./ui.svelte";
  import { pushable, pushOn, setPush } from "./push";
  /** `children`: the lines the sidebar has too; they call `close` on a click. */
  let { fail, muted, onMute, onSize, children }: { fail: (e: unknown) => void; muted: boolean; onMute: () => void; onSize: (d: number) => void; children: Snippet<[close: () => void]> } = $props();
  let open = $state(false);
  let notif = $state(false);
  $effect(() => void (open && pushable && pushOn().then((v) => (notif = v))));
  const togglePush = () => setPush(!notif).then((v) => (notif = v), fail);
  // Short window: a menu that would not fit under the button opens from the window's top instead (covers the header).
  let up = $state(false);
  const fit = (pop: HTMLElement) => void (up = pop.getBoundingClientRect().top + pop.scrollHeight > innerHeight - 8);
  // The popup can hang below a short panel: widen the clickable area while it is open (and after it flips up).
  $effect(() => {
    void [open, up]; // re-run on toggle and on flip
    tick().then(hitArea);
  });
  const sizes: Record<string, string> = { compact: "Compact", wide: "Wide", big: "Big", huge: "Huge", custom: "Custom" };
</script>

{#snippet check(on: boolean)}{#if on}<span class="count"><Icon name="check" size={14} solid /></span>{/if}{/snippet}

<svelte:window onclick={() => (open = false)} onkeydowncapture={(e) => open && e.key === "Escape" && (e.stopPropagation(), (open = false))} />
<div class="menu">
  <button class="ghost" title="Menu" class:on={open} onclick={(e) => (e.stopPropagation(), (open = !open))}><Icon name="ellipsis-horizontal" /></button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="pop popup" class:up {@attach fit} onclick={(e) => e.stopPropagation()}>
      {@render children(() => (open = false))}
      {#if web && pushable}<button title="Notify this device when an agent needs you" aria-pressed={notif} onclick={togglePush}><Icon name={notif ? "bell" : "bell-slash"} /> Notifications {@render check(notif)}</button>{/if}
      {#if !web}
      <button title="Mute" aria-pressed={muted} onclick={() => ((open = false), onMute())}><Icon name={muted ? "speaker-x-mark" : "speaker-wave"} /> Mute {@render check(muted)}</button>
      <div class="size">
        <span><Icon name="arrows-pointing-out" /> Size</span>
        <span class="spacer"></span>
        <button class="ghost" title="Smaller" onclick={() => onSize(-1)}><Icon name="minus" size={14} /></button>
        <b>{sizes[ui.size] ?? ui.size}</b>
        <button class="ghost" title="Larger" onclick={() => onSize(1)}><Icon name="plus" size={14} /></button>
      </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .menu { position: relative; display: inline-flex; }
  .pop { position: absolute; right: 0; top: 100%; z-index: 20; margin-top: 4px; min-width: 180px; display: flex; flex-direction: column; max-height: calc(100vh - 64px); overflow-y: auto; overscroll-behavior: contain; }
  .pop.up { position: fixed; top: 8px; right: 8px; margin: 0; max-height: calc(100vh - 16px); }
  .pop > * { flex: none; } /* short window: the menu scrolls instead of squeezing its rows */
  .size { display: flex; align-items: center; gap: 6px; padding: 4px 6px 4px 10px; }
  .size span:first-child { display: inline-flex; align-items: center; gap: 10px; }
  .size .spacer { flex: 1; }
  .size b { min-width: 26px; text-align: center; font-weight: 600; }
</style>
