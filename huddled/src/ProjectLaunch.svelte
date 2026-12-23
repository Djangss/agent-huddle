<script lang="ts">
  import { invoke } from "./transport";
  import Icon from "./Icon.svelte";
  import AgentMark from "./AgentMark.svelte";
  import sliders from "heroicons/24/outline/adjustments-horizontal.svg?raw";

  let { dir, name, configure, fail }: {
    dir: string; name: string; configure: (dir: string) => void; fail: (e: unknown) => void;
  } = $props();
  const id = $props.id();
  let trigger: HTMLButtonElement;
  let menu: HTMLDivElement;
  let busy = $state(false);
  let open = $state(false);

  function position() {
    const rect = trigger.getBoundingClientRect();
    const below = rect.bottom + 5;
    const top = below + menu.offsetHeight <= innerHeight - 8 ? below : rect.top - menu.offsetHeight - 5;
    menu.style.top = Math.max(8, top) + "px";
    menu.style.left = Math.max(8, Math.min(rect.right - menu.offsetWidth, innerWidth - menu.offsetWidth - 8)) + "px";
  }
  $effect(() => {
    if (!open) return;
    const close = (e: Event) => { if (e.target !== menu) menu.hidePopover(); };
    window.addEventListener("resize", position);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", close, true);
    };
  });

  async function start(agent: "claude" | "codex") {
    if (busy) return;
    menu.hidePopover();
    busy = true;
    try {
      await invoke("new_session", { dir, model: "", prompt: "", agent });
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }
</script>

<button class="sec-act" title="New session in {name}" aria-label="New session in {name}" disabled={busy}
  bind:this={trigger} popovertarget={id} aria-expanded={open}>
  <span><Icon name="plus" size={16} /></span>
</button>
<div class="launch-menu" {id} bind:this={menu} popover="auto" data-open={open || undefined}
  ontoggle={() => {
    open = menu?.matches(":popover-open") ?? false;
    if (open) {
      position();
      menu.querySelector("button")?.focus({ preventScroll: true });
    }
  }}>
  <div title={dir}>New session in {name}</div>
  <button onclick={() => start("claude")}><AgentMark agent="claude" /> Start Claude Code</button>
  <button onclick={() => start("codex")}><AgentMark agent="codex" /> Start Codex</button>
  <hr />
  <button onclick={() => { menu.hidePopover(); configure(dir); }}><span>{@html sliders}</span> Configure session…</button>
</div>

<style>
  .sec-act span { display: flex; padding: 3px; border-radius: 6px; }
  .sec-act[aria-expanded=true] span { background: var(--lime); color: var(--on-lime); }
  .launch-menu { position: fixed; inset: auto; margin: 0; width: min(254px, calc(100vw - 16px)); max-height: calc(100vh - 16px); box-sizing: border-box; padding: 6px; border: 1px solid var(--line); border-radius: 14px; background: var(--lift); color: var(--text); box-shadow: 0 16px 40px #0009, 0 3px 8px #0005; }
  .launch-menu div { color: var(--soft); padding: 9px 12px 6px; font-size: 13px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .launch-menu button { display: flex; align-items: center; gap: 12px; width: 100%; padding: 12px; font: inherit; color: inherit; background: none; border: 0; border-radius: 8px; cursor: pointer; }
  .launch-menu button:hover, .launch-menu button:focus-visible { background: var(--btn); }
  .launch-menu span { display: flex; width: 22px; }
  hr { border: 0; border-top: 1px solid var(--line); margin: 5px; }
</style>
