<script lang="ts">
  import { Blobatar } from "@blobatar/svelte";
  import { gaze } from "@blobatar/svelte/gaze";
  import { happy, idle, sad, sleepy, surprised, thinking } from "blobatar/expression";
  import "blobatar/motion.css";
  import "blobatar/gaze.css";
  import { solid } from "./icons";
  import type { State } from "./types";
  /** need: Heroicons name of the top needs-you tag, shown in the bubble.
   *  follow: eyes track the pointer whatever the state (otherwise only while waiting on you). */
  let { id, state, need = "", size = 36, follow = false, title }: { id: string; state: State; need?: string; size?: number; follow?: boolean; title?: string } = $props();

  const FACE = { working: thinking, waiting: surprised, done: happy, idle: sleepy, ended: idle, error: sad };
  // Minis (< 24px) render static: no idle motion, no gaze, so subagent strips add no idle CPU.
  // The driver idles between pointer moves and switches itself off under reduced motion or without a fine pointer.
  const eyes = gaze({ travel: 3 });
  // Waiting agents stare at you; ended ones park their eyes; the rest keep blobatar's idle glance.
  $effect(() => eyes.lookAt(state === "ended" ? "rest" : follow || state === "waiting" ? "pointer" : null));
</script>

<span class="m" {title} class:dim={state === "ended"} style:width="{size}px" style:height="{size}px">
  {#if size >= 24}
    <Blobatar {@attach eyes} name={id} {size} animate="always" expression={FACE[state]} background={false} />
  {:else}
    <Blobatar name={id} {size} expression={FACE[state]} background={false} />
  {/if}
  {#if need}
    <svg class="bubble" viewBox="0 0 36 36" width={size} height={size}>
      <circle cx="31" cy="7" r="6.5" fill="var(--lime)" />
      <svg x="26" y="2" width="10" height="10" style="color:#111">{@html solid[need] ?? ""}</svg>
    </svg>
  {/if}
</span>

<style>
  .m { position: relative; display: inline-block; flex: none; line-height: 0; transition: opacity 150ms ease-out; }
  .dim { opacity: 0.45; }
  .bubble { position: absolute; inset: 0; overflow: visible; pointer-events: none; }
  .bubble circle, .bubble svg { transform-box: fill-box; transform-origin: center; animation: pop 150ms ease-out; }
  @keyframes pop { from { transform: scale(0.4); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) {
    .m, .m * { animation: none !important; transition: none !important; }
  }
</style>
