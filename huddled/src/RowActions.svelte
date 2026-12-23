<script lang="ts">
  import { invoke, web } from "./transport";
  import Icon from "./Icon.svelte";
  import Mic from "./Mic.svelte";
  import type { Session } from "./types";
  // The buttons that end the first line of a card and of a row.
  let { s, fail }: { s: Session; fail: (e: unknown) => void } = $props();
  let confirm = $state(false);
  let timer: ReturnType<typeof setTimeout>;
  function close(e: MouseEvent) {
    e.stopPropagation();
    if (!confirm) {
      confirm = true;
      timer = setTimeout(() => (confirm = false), 3000);
      return;
    }
    clearTimeout(timer);
    confirm = false;
    invoke("close_session", { id: s.id }).catch(fail);
  }
  const menu = (e: MouseEvent) => (e.stopPropagation(), e.currentTarget!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: e.clientX, clientY: e.clientY })));
</script>

<Mic {s} {fail} />
{#if web}<button class="ghost go" title="Actions" onclick={menu}><Icon name="ellipsis-horizontal" size={16} /></button>
{:else}
  <button class="ghost go" title={s.voice ? "Attach in tmux" : "Jump to terminal"} onclick={(e) => (e.stopPropagation(), invoke("jump", { id: s.id }).catch(fail))}><Icon name="arrow-top-right-on-square" size={16} /></button>
  <button class="ghost go" class:danger={confirm} title={s.voice ? "Stop agent" : "Close session"} onclick={close}>{#if confirm}Close{:else}<Icon name="x-mark" size={16} />{/if}</button>
{/if}

<style>
  .go { padding: 2px; }
  .go.danger { padding: 0 6px; font-size: 12px; }
  :global(.web) .go { margin: -12px -8px -12px 0; } /* a thumb-sized target, without a thumb-sized line */
</style>
