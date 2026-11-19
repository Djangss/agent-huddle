<script lang="ts">
  import { Blobatar } from "@blobatar/svelte";
  import { gaze } from "@blobatar/svelte/gaze";
  import { happy, idle, love, mad, scared, shy as shyFace, sad, sick, sleepy, smug, surprised, thinking, unsure, wink } from "blobatar/expression";
  import "blobatar/motion.css";
  import "blobatar/gaze.css";
  import { idleSeeds } from "blobatar/idle";
  import { solid } from "./icons";
  import { cue, mood, motion } from "./mood";
  import "./tick";
  import { quiet } from "./pop";
  import { ui } from "./ui.svelte";
  import type { Session, State } from "./types";
  /** need: Heroicons name of the top needs-you tag, shown in the bubble.
   *  follow: eyes track the pointer whatever the state (otherwise only while waiting on you).
   *  s: the session, for the emotions its chips call for. flash: the answer just given ("Allowed", "Denied"...).
   *  bye: the card is leaving. shy: the detail view just opened. title: name shown on hover (the wide/big/huge rail). */
  let { id, state: st, need = "", size = 36, follow = false, s, flash = "", bye = false, shy = false, title }: { id: string; state: State; need?: string; size?: number; follow?: boolean; s?: Session; flash?: string; bye?: boolean; shy?: boolean; title?: string } = $props();

  const FACE = { working: thinking, waiting: surprised, done: happy, idle: sleepy, ended: idle, error: sad };
  const FACES = { mad, wink, smug, unsure, scared, love, shy: shyFace, sick };
  // Minis (< 24px) render static: no idle motion, no gaze, no reactions, so subagent strips add no idle CPU.
  // The driver idles between pointer moves and switches itself off under reduced motion or without a fine pointer.
  const live = $derived(size >= 24);
  const eyes = gaze({ travel: 3 });
  // Breathe and bob run on .w, outside the <svg>, as a GPU transform; Blobatar's seeded offsets keep the crowd out of step.
  const seed = $derived(idleSeeds(id));
  // Waiting agents stare at you; ended ones park their eyes; the rest keep blobatar's idle glance.
  // While another session needs you (the oldest one, as the global shortcut picks), everyone else looks at its card.
  $effect(() => {
    const card = ui.attn && ui.attn !== id && st !== "ended" ? document.querySelector(`[data-sid="${CSS.escape(ui.attn)}"]`) : null;
    eyes.lookAt(card ?? (st === "ended" ? "rest" : follow || st === "waiting" ? "pointer" : null));
  });

  // Everything below is event-driven: a face or a CSS keyframe set once, cleared by one timeout or animationend.
  // Blobatar morphs between expressions itself (CSS transitions), and motion.css disables that under reduced motion.
  let blip = $state<keyof typeof FACES | "">("");
  let anim = $state("");
  let asleep = $state(false);
  let heart = $state(false);
  let root: HTMLElement;
  // The heart lives in <body>, fixed over the mascot: inside the scrolling list it was clipped at the header.
  const lift = (el: Element) => {
    const r = root.getBoundingClientRect(), h = el as SVGElement;
    h.style.left = `${r.left + r.width * 0.25}px`;
    h.style.top = `${r.top - r.height * 0.1}px`;
    document.body.append(h);
    return () => h.remove();
  };
  let blipT: ReturnType<typeof setTimeout>, sleepT: ReturnType<typeof setTimeout>;
  // Petting (click) and thanks (Allow/answer): love face, squish and a heart floating up, all one-shot.
  // A click pets, except in the rail beside an open detail: there the mascot is the whole card, and a click switches agent.
  function pet() {
    blink("love");
    anim = "squish";
    heart = true;
  }
  function blink(face: keyof typeof FACES, ms = 2000) {
    blip = face;
    clearTimeout(blipT);
    blipT = setTimeout(() => (blip = ""), ms);
  }
  const sticky = $derived(s ? mood(s) : null);
  const face = $derived((blip || sticky ? FACES[(blip || sticky) as keyof typeof FACES] : FACE[st]));
  const brief = $derived(s ? cue(s) : null);
  let prev: { st: State; brief: string | null; flash: string; sub?: string } | undefined; // not reactive: only read by the effect below
  let nodAt = 0;
  $effect(() => {
    const now = { st, brief, flash, sub: s?.subtitle };
    if (live && prev) {
      if (st !== prev.st) anim = st === "done" ? "hop" : st === "error" ? "shake" : prev.st === "idle" && st === "working" ? "stretch" : "";
      if (brief && brief !== prev.brief) blink(brief);
      // One tool call = one subtitle change: nod, at most every 2 s, so a stuck agent visibly stops.
      if (st === "working" && prev.st === "working" && now.sub !== prev.sub && Date.now() - nodAt >= 2000 && !quiet()) (anim = "nod"), (nodAt = Date.now());
      if (flash !== prev.flash) flash === "Denied" ? (anim = "slump") : flash && pet();
    }
    if (st !== prev?.st) {
      // Long idle: sleepy deepens to Zzz after 5 min, once; any state change wakes it.
      asleep = false;
      clearTimeout(sleepT);
      if (live && st === "idle") sleepT = setTimeout(() => (asleep = true), 300_000);
    }
    prev = now;
  });
  // Collective rest: nothing needs you any more, everyone yawns once. Mounting mid-session does not replay it.
  let seenRest = ui.rest;
  $effect(() => {
    if (ui.rest === seenRest) return;
    seenRest = ui.rest;
    if (live && st !== "ended" && !anim && !quiet()) anim = "yawn";
  });
  $effect(() => {
    if (live && shy) blink("shy");
    return () => (clearTimeout(blipT), clearTimeout(sleepT));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<span
  bind:this={root}
  class="m {anim}"
  {title}
  class:dim={st === "ended"}
  class:bye
  class:calm={live && motion(st) === "blink" && !anim}
  class:still={!face.p.shake}
  class:pet={live}
  class:loop={live}
  class:asleep
  style:width="{size}px"
  style:height="{size}px"
  onanimationend={(e) => e.target === e.currentTarget && (anim = "")}
  onpointerenter={() => live && !blip && blink("wink", 700)}
  onclick={(e) => live && !e.currentTarget.closest(".list.split") && (e.stopPropagation(), pet())}
>
  {#if live}
    <span class="w" style:animation-delay="-{seed.phase}ms, -{seed.bob}ms, -{seed.phase + seed.bob}ms"><Blobatar {@attach eyes} name={id} {size} animate="always" expression={face} background={false} /></span>
  {:else}
    <Blobatar name={id} {size} expression={face} background={false} />
  {/if}
  {#if need}
    <svg class="bubble" viewBox="0 0 36 36" width={size} height={size}>
      <circle cx="31" cy="7" r="6.5" fill="var(--lime)" />
      <svg x="26" y="2" width="10" height="10" style="color:#111">{@html solid[need] ?? ""}</svg>
    </svg>
  {/if}
  {#if heart}<svg class="heart" {@attach lift} viewBox="0 0 24 24" width={size / 2} height={size / 2} onanimationend={(e) => (e.stopPropagation(), (heart = false))}>{@html solid.heart}</svg>{/if}
  {#if asleep}<b class="z" style:font-size="{size / 3}px">z</b>{/if}
</span>

<style>
  .m { position: relative; display: inline-block; flex: none; line-height: 0; transition: opacity 150ms ease-out; }
  /* Idle loops cost WebKit CPU: calm states keep only the blink (tick.ts). An mo-shake loop with no shake is pure waste. */
  .m.still :global(.mo-root) { animation: none; }
  /* in-SVG idle loops are driven by tick.ts at 15 fps, not by the browser at the display rate */
  .m.loop :global(:is(.mo-root, .mo-eyes, .mo-eye, .mo-eye > *)) { animation-play-state: paused; }
  /* Blobatar's breathe and bob animate inside the <svg>: CPU restyle and repaint every step. .w redoes them as a composited
     transform the browser runs off the main thread (never paused here, or tick.ts would step it). Calm: none, hover: on. */
  .m :global(:is(.mo-breathe, .mo-bob)) { animation: none; }
  /* bottom-centre origin: it squashes onto its base and sways from it, like a little body, not a pulsing icon */
  .w { display: block; width: 100%; height: 100%; transform-origin: 50% 90%; }
  .m.loop:not(.calm) > .w, .m.loop:hover > .w { animation: breathe 1.6s ease-in-out infinite alternate, bob 2.2s ease-in-out infinite alternate, sway 3.1s ease-in-out infinite alternate; will-change: transform, scale, translate, rotate; }
  .dim { opacity: 0.45; }
  .asleep { opacity: 0.7; }
  .pet { cursor: pointer; }
  .bubble { position: absolute; inset: 0; overflow: visible; pointer-events: none; }
  .bubble circle, .bubble svg { transform-box: fill-box; transform-origin: center; animation: pop 150ms ease-out; }
  .z { position: absolute; top: -2px; right: -2px; line-height: 1; color: var(--muted); animation: pop 400ms ease-out; }
  .hop { animation: hop 600ms cubic-bezier(.3, .7, .4, 1); }
  .shake { animation: shake 500ms ease-in-out; }
  .squish { animation: squish 450ms ease-out; }
  .heart { position: fixed; z-index: 50; color: #ff5c8a; pointer-events: none; animation: float 900ms ease-out forwards; }
  .slump { animation: slump 500ms ease-out; }
  .stretch { animation: stretch 500ms ease-out; }
  .nod { animation: nod 350ms ease-out; }
  .yawn { animation: yawn 1100ms ease-in-out; }
  .bye { animation: wave 400ms ease-in-out; }
  /* Blobatar's amplitudes: the bob is 1.1 units of its 100-unit viewBox */
  @keyframes breathe { from { scale: 1.06 0.93; } to { scale: 0.96 1.06; } }
  @keyframes bob { to { translate: 0 -9%; } }
  @keyframes sway { from { rotate: -5deg; } to { rotate: 5deg; } }
  @keyframes pop { from { transform: scale(0.4); opacity: 0; } }
  @keyframes hop { 15% { transform: scale(1.12, 0.88); } 45% { transform: translateY(-45%) scale(0.92, 1.1); } 75% { transform: translateY(0) scale(1.15, 0.85); } 90% { transform: scale(0.97, 1.03); } }
  @keyframes shake { 20%, 60% { transform: translateX(-15%) rotate(-8deg); } 40%, 80% { transform: translateX(15%) rotate(8deg); } }
  @keyframes squish { 30% { transform: scale(1.2, 0.8); } 60% { transform: scale(0.9, 1.12); } }
  @keyframes float { from { transform: translateY(0) scale(0.4); opacity: 0; } 25% { opacity: 1; transform: translateY(-40%) scale(1); } to { transform: translateY(-160%) scale(0.9); opacity: 0; } }
  @keyframes slump { 30% { transform: translateY(12%) scale(1.05, 0.9); } 70% { transform: translateY(10%) scale(1.04, 0.92); } }
  @keyframes stretch { 40% { transform: scaleY(1.15) translateY(-6%); } }
  @keyframes nod { 40% { transform: translateY(8%) scale(1.03, 0.95); } }
  @keyframes yawn { 35%, 65% { transform: scale(0.94, 1.12) translateY(-4%); } }
  @keyframes wave { 25% { transform: rotate(-14deg); } 50% { transform: rotate(14deg); } 75% { transform: rotate(-10deg); } }
  @media (prefers-reduced-motion: reduce) {
    .m, .m * { animation: none !important; transition: none !important; }
  }
</style>
