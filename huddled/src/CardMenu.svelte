<script lang="ts">
  import { invoke, web } from "./transport";
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { hitArea } from "./hit";
  import type { Session } from "./types";
  // Right-click menu of one session's actions, at the pointer. Close takes a second click, like the card's ✕.
  let { s, x, y, done, fail }: { s: Session; x: number; y: number; done: () => void; fail: (e: unknown) => void } = $props();
  let sure = $state(false);
  let left = $state(0), top = $state(0);
  const run = (p: Promise<unknown>) => (done(), p.catch(fail));
  const copy = (t: string) => run(navigator.clipboard.writeText(t));
  const close = () => (sure ? run(invoke("close_session", { id: s.id })) : (sure = true));
  // Kept inside the window, and in the click-through hit area (its `pop` class) while open.
  const place = (el: HTMLElement) => {
    left = Math.max(4, Math.min(x, innerWidth - el.offsetWidth - 4));
    top = Math.max(4, Math.min(y, innerHeight - el.offsetHeight - 4));
    tick().then(hitArea);
    return () => void tick().then(hitArea);
  };
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (e.stopPropagation(), done())} onblur={done} />
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="shade" onclick={done} oncontextmenu={(e) => (e.preventDefault(), done())}></div>
<div class="pop ctx" role="menu" style:left="{left}px" style:top="{top}px" {@attach place}>
  {#if !web}<button onclick={() => run(invoke("jump", { id: s.id }))}><Icon name="arrow-top-right-on-square" size={14} /> {s.voice ? "Attach in tmux" : "Jump to terminal"}</button>{/if}
  {#if !s.voice}
    {#if !web}<button onclick={() => run(invoke("open_shell", { id: s.id, cmd: null, go: false }))}><Icon name="command-line" size={14} /> Open terminal here</button>{/if}
    <button onclick={() => run(invoke("new_session", { dir: s.cwd, model: "", prompt: "", agent: s.agent }))}><Icon name="document-duplicate" size={14} /> Duplicate (new session here)</button>
    <button onclick={() => copy(s.cwd)}><Icon name="folder-open" size={14} /> Copy folder path</button>
    <button onclick={() => copy(s.agent === "codex" ? `codex resume --no-daemon -- ${s.id}` : `claude --resume ${s.id}`)}><Icon name="clipboard-document-list" size={14} /> Copy resume command</button>
  {/if}
  <button class="danger" class:sure onclick={close}><Icon name="x-mark" size={14} /> {sure ? (web ? "Tap again to close" : "Click again to close") : s.voice ? "Stop agent" : "Close session"}</button>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 29; }
  .ctx { position: fixed; z-index: 30; min-width: 190px; background: var(--card); border-radius: 10px; padding: 4px; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6); display: flex; flex-direction: column; }
  button { display: flex; align-items: center; gap: 8px; background: none; border: 0; color: var(--text); font: inherit; font-size: 12px; text-align: left; padding: 6px 8px; border-radius: 6px; cursor: pointer; }
  button:hover { background: var(--btn); }
  .danger.sure { color: var(--bad-text); font-weight: 600; }
</style>
