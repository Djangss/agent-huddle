<script lang="ts">
  // What a new session says before its first message. A spark (huddle-core/src/sparks.txt) rotates every 10 s:
  // the bar's animationend drives the change, so hover (which pauses the bar) pauses it too, and a click skips.
  import raw from "../../huddle-core/src/sparks.txt?raw";
  const LINES = raw.trim().split("\n");
  let { text }: { text: string } = $props();
  let k = $state(0);
  const at = $derived(LINES.indexOf(text));
  const line = $derived(at < 0 ? text : LINES[(at + k) % LINES.length]);
  const next = () => k++;
</script>

{#snippet words(t: string)}
  <p>{#each t.split(" ") as w, n}<span style="--n:{n}">{w}</span>{/each}</p>
{/snippet}

{#if at < 0}
  <div class="spark">{@render words(line)}</div>
{:else}
  <button class="spark" title="Next" onclick={next}>
    {#key line}
      <span class="quote">
        <span class="mark" aria-hidden="true">“</span>
        {@render words(line)}
        <span class="mark end" aria-hidden="true">”</span>
      </span>
      <span class="bar" onanimationend={next}></span>
    {/key}
  </button>
{/if}

<style>
  .spark {
    display: flex; flex-direction: column; align-items: center; gap: 14px; width: 100%;
    padding: 12vh 0 4vh; background: none; border: 0; color: var(--text); font: inherit; text-align: center;
  }
  button.spark { cursor: pointer; }
  .quote { display: flex; flex-direction: column; gap: 6px; max-width: 36ch; }
  /* The glyph's ink sits at the top of its line box: a box 0.45em tall holds it whole, with no crop. */
  .mark { align-self: flex-start; color: var(--lime-text); font: 700 56px/1 Inter, sans-serif; height: 0.45em; animation: pop 0.5s cubic-bezier(0.34, 1.56, 0.64, 1) both; }
  .mark.end { align-self: flex-end; animation-delay: 0.35s; }
  p { margin: 0; max-width: 36ch; font-size: 22px; font-weight: 600; line-height: 1.35; letter-spacing: -0.01em; text-wrap: balance; }
  p span { display: inline-block; margin-right: 0.27em; animation: rise 0.55s cubic-bezier(0.22, 1, 0.36, 1) both; animation-delay: calc(var(--n) * 50ms + 120ms); }
  p span:last-child { margin-right: 0; }
  .bar { width: 56px; height: 2px; border-radius: 1px; background: var(--lime); opacity: 0.6; transform-origin: left; animation: fill 10s linear both; }
  button.spark:hover .bar { animation-play-state: paused; }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  @keyframes pop { from { opacity: 0; transform: scale(0.4) rotate(-12deg); } }
  @keyframes fill { from { transform: scaleX(0); } }
  /* No motion: words appear at once, the bar still times the change. */
  @media (prefers-reduced-motion: reduce) { .mark, p span { animation: none; } }
</style>
