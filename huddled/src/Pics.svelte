<script lang="ts">
  import Icon from "./Icon.svelte";
  import { invoke } from "./transport";
  // The images that go with a reply: small, a click shows one large. Without `remove` they cannot be taken out (while dictating).
  let { pics, remove }: { pics: string[]; remove?: (path: string) => void } = $props();
  const read = (path: string) => invoke<string>("read_paste", { path }); // a data: URL
  let big = $state<string | null>(null);
  let real = $state(false); // at its own size, to read small text; else fitted to the window
  let box = $state<HTMLDialogElement>();
</script>

<div class="pics">
  {#each pics as p, i (p)}
    <span class="pic">
      {#await read(p)}
        <span class="thumb" role="status" aria-label="Loading image {i + 1}"></span>
      {:then src}
        <button type="button" class="thumb" title="See it large" aria-label="See image {i + 1} large" onclick={() => ((real = false), (big = src))}><img {src} alt="" /></button>
      {:catch e}
        <span class="thumb gone" role="img" title={String(e)} aria-label="Image {i + 1} can't be shown"><Icon name="exclamation-triangle" size={18} /></span>
      {/await}
      {#if remove}<button type="button" class="off" title="Remove" aria-label="Remove image {i + 1}" onclick={() => remove(p)}><Icon name="x-mark" size={12} /></button>{/if}
    </span>
  {/each}
</div>

{#if big}
  <!-- Its keys stay here: Esc closes the image, not the agent behind it. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <dialog bind:this={box} class:real aria-label="Image" {@attach (el) => el.showModal()} onclose={() => (big = null)} onkeydown={(e) => e.stopPropagation()} onclick={(e) => e.target === box && box?.close()}>
    <button type="button" class="view" title={real ? "Fit to the window" : "Actual size"} aria-label={real ? "Fit to the window" : "Actual size"} onclick={() => (real = !real)}><img src={big} alt="" /></button>
    <button type="button" class="shut" title="Close (Esc)" aria-label="Close" onclick={() => box?.close()}><Icon name="x-mark" size={20} /></button>
  </dialog>
{/if}

<style>
  .pics { flex: 1 0 100%; min-width: 0; display: flex; flex-wrap: wrap; gap: 8px; padding: 2px; }
  .pic { position: relative; display: inline-flex; }
  .thumb { box-sizing: border-box; width: 72px; height: 56px; padding: 0; display: grid; place-items: center; overflow: hidden; border: 1px solid var(--line); border-radius: 8px; background: var(--btn); color: var(--muted); }
  button.thumb { cursor: zoom-in; }
  button.thumb:hover { border-color: var(--lime); }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .pic .off { min-height: 0; position: absolute; top: -5px; right: -5px; width: 20px; height: 20px; padding: 0; display: grid; place-items: center; border: 1px solid var(--line); border-radius: 50%; background: var(--card); color: var(--text); cursor: pointer; }
  @media (pointer: coarse) { .thumb { width: 88px; height: 72px; } .pic .off { width: 32px; height: 32px; } .pics { gap: 12px; padding-top: 6px; } }
  dialog { box-sizing: border-box; width: 100%; height: 100%; max-width: none; max-height: none; margin: 0; padding: 12px; border: 0; background: rgba(0, 0, 0, 0.88); }
  dialog[open] { display: grid; }
  .view { display: block; min-width: 0; min-height: 0; max-width: 100%; max-height: 100%; margin: auto; padding: 0; border: 0; background: none; cursor: zoom-in; }
  .view img { display: block; max-width: calc(100vw - 24px); max-height: calc(100vh - 24px); object-fit: contain; }
  .real { overflow: auto; }
  .real .view { max-width: none; max-height: none; cursor: zoom-out; }
  .real .view img { max-width: none; max-height: none; }
  .shut { position: fixed; top: calc(8px + env(safe-area-inset-top, 0px)); right: 8px; width: 44px; height: 44px; display: grid; place-items: center; border: 0; border-radius: 50%; background: rgba(0, 0, 0, 0.7); color: #fff; cursor: pointer; }
</style>
