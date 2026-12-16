<script lang="ts">
  import Icon from "./Icon.svelte";
  import { tick } from "svelte";
  import { hitArea } from "./hit";
  import { web } from "./transport";
  import { ui } from "./ui.svelte";
  import { pushable, pushOn, setPush } from "./push";
  let { fail, muted, needsOnly, onNew, onIssue, onRecent, onTell, onSettings, onDigest, onNeeds, onMute, onSize, onTerm }: { fail: (e: unknown) => void; muted: boolean; needsOnly: boolean; onNew: () => void; onIssue: () => void; onRecent: () => void; onTell: () => void; onSettings: () => void; onDigest: () => void; onNeeds: () => void; onMute: () => void; onSize: (d: number) => void; onTerm?: () => void } = $props();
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
  const run = (f: () => void) => () => ((open = false), f());
  const sizes: Record<string, string> = { compact: "Compact", wide: "Wide", big: "Big", huge: "Huge", custom: "Custom" };
</script>

<svelte:window onclick={() => (open = false)} />
<div class="menu">
  <button title="Menu" class:on={open} onclick={(e) => (e.stopPropagation(), (open = !open))}><Icon name="ellipsis-horizontal" /></button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="pop" class:up {@attach fit} onclick={(e) => e.stopPropagation()}>
      <button title="New session" onclick={run(onNew)}><Icon name="plus" size={14} /> New session</button>
      <button title="Save an idea as a GitHub issue" onclick={run(onIssue)}><Icon name="pencil-square" size={14} /> New issue</button>
      <button title="Recent sessions" onclick={run(onRecent)}><Icon name="clock" size={14} /> Recent</button>
      <button title="Summarize all" onclick={run(onDigest)}><Icon name="queue-list" size={14} /> Summarize all</button>
      <button title="Send a message or a standing instruction to every agent" onclick={run(onTell)}><Icon name="user-group" size={14} /> Tell all agents</button>
      {#if onTerm}<button title="A shell on the PC" onclick={run(onTerm)}><Icon name="command-line" size={14} /> Terminal</button>{/if}
      {#if web && pushable}<button title="Notify this device when an agent needs you" class:on={notif} onclick={togglePush}><Icon name={notif ? "bell" : "bell-slash"} size={14} /> Notifications</button>{/if}
      <button title="Needs me" class:on={needsOnly} onclick={run(onNeeds)}><Icon name="funnel" size={14} /> Needs me only</button>
      {#if !web}
      <button title="Mute" onclick={run(onMute)}><Icon name={muted ? "bell-slash" : "bell"} size={14} /> {muted ? "Unmute" : "Mute"}</button>
      <button title="Settings" onclick={run(onSettings)}><Icon name="cog-6-tooth" size={14} /> Settings</button>
      <div class="size">
        <span><Icon name="arrows-pointing-out" size={14} /> Size</span>
        <span class="spacer"></span>
        <button title="Smaller" onclick={() => onSize(-1)}><Icon name="minus" size={14} /></button>
        <b>{sizes[ui.size] ?? ui.size}</b>
        <button title="Larger" onclick={() => onSize(1)}><Icon name="plus" size={14} /></button>
      </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .menu { position: relative; display: inline-flex; }
  .pop { position: absolute; right: 0; top: 100%; z-index: 20; margin-top: 4px; min-width: 170px; background: var(--card); border-radius: 10px; padding: 4px; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6); display: flex; flex-direction: column; max-height: calc(100vh - 64px); overflow-y: auto; overscroll-behavior: contain; }
  .pop.up { position: fixed; top: 8px; right: 8px; margin: 0; max-height: calc(100vh - 16px); }
  .pop { scrollbar-width: thin; scrollbar-color: var(--lime) transparent; }
  .pop > * { flex: none; } /* short window: the menu scrolls instead of squeezing its rows */
  .pop button { display: flex; align-items: center; gap: 8px; background: none; border: 0; color: var(--text); font: inherit; text-align: left; padding: 6px 8px; border-radius: 6px; cursor: pointer; }
  .pop button:hover { background: #333; }
  .pop button.on { color: var(--lime); }
  .size { display: flex; align-items: center; gap: 6px; padding: 2px 8px; color: var(--text); }
  .size span:first-child { display: inline-flex; align-items: center; gap: 8px; }
  .size .spacer { flex: 1; }
  .size button { padding: 3px; }
  .size b { min-width: 26px; text-align: center; font-weight: 600; }
</style>
