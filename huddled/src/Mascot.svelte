<script lang="ts">
  import { Blobatar } from "@blobatar/svelte";
  import { gaze } from "@blobatar/svelte/gaze";
  import { happy, idle, love, mad, scared, shy as shyFace, sad, sick, sleepy, smug, surprised, thinking, unsure, wink } from "blobatar/expression";
  import "blobatar/motion.css";
  import "blobatar/gaze.css";
  import { idleSeeds } from "blobatar/idle";
  import { solid } from "./icons";
  import { activity, cue, fidgetDelay, mood, motion, reaction, sleepAfter, slow, type Act } from "./mood";
  import { character } from "./names";
  import { inSight } from "./tick";
  import { untrack } from "svelte";
  import { quiet } from "./pop";
  import { ui } from "./ui.svelte";
  import type { Session, State } from "./types";
  /** need: Heroicons name of the top needs-you tag, shown in the bubble.
   *  follow: eyes track the pointer whatever the state (otherwise only while waiting on you).
   *  s: the session, for the emotions its chips call for. flash: the answer just given ("Allowed", "Denied"...).
   *  bye: the card is leaving. shy: the detail view just opened. title: name shown on hover (the wide/big/huge rail). */
  let { id: rawId, state: rawSt, need = "", size = 36, follow = false, s, flash = "", bye = false, shy = false, title }: { id: string; state: State; need?: string; size?: number; follow?: boolean; s?: Session; flash?: string; bye?: boolean; shy?: boolean; title?: string } = $props();

  // Every event replaces all the sessions. Derived, so an effect reading these restarts its timers only on a real change.
  const id = $derived(rawId);
  const st = $derived(rawSt);

  const FACE = { working: thinking, waiting: surprised, done: happy, idle: sleepy, ended: idle, error: sad };
  const FACES = { mad, wink, smug, unsure, scared, love, shy: shyFace, sick };
  // Minis (< 24px) render static: no idle motion, no gaze, no reactions, so subagent strips add no idle CPU.
  // The driver idles between pointer moves and switches itself off under reduced motion or without a fine pointer.
  const live = $derived(size >= 24);
  const eyes = gaze({ travel: 7 });
  // Breathe and bob run on .w, outside the <svg>, as a GPU transform; Blobatar's seeded offsets keep the crowd out of step.
  const appearance = $derived(s?.mascot_id ?? id);
  const seed = $derived(idleSeeds(appearance));
  // Its own temperament; a nearly full context makes it heavier and slower.
  const own = $derived(character(appearance));
  const heavy = $derived((s?.ctx_pct ?? 0) > 80);
  const tempo = $derived(heavy ? own.tempo / 1.4 : own.tempo);
  const amp = $derived(heavy ? own.amp * 0.7 : own.amp);
  // What the agent does sets its movement. Tools often last milliseconds: each activity stays at least 1.5 s.
  let act = $state<Act>("think");
  let actAt = 0;
  const want = $derived(st === "working" && s ? activity(s) : "think");
  $effect(() => {
    if (!live) return;
    const next = want;
    const t = setTimeout(() => {
      if (act !== next) (act = next), (actAt = Date.now());
    }, untrack(() => act) === "think" ? 0 : Math.max(0, 1500 - (Date.now() - actAt))); // thinking gives way at once, or a short tool is missed
    return () => clearTimeout(t);
  });
  let long = $state(false);
  const since = $derived(s?.running?.[0] === "Bash" ? s.running[1] : 0);
  $effect(() => {
    long = false;
    if (!live || !since) return;
    const t = setTimeout(() => (long = slow({ running: ["Bash", since] }, Date.now() / 1000)), Math.max(0, (since + 31) * 1000 - Date.now()));
    return () => clearTimeout(t);
  });
  // Where the eyes go per activity, in mascot sizes from its centre, and how long each stop lasts (ms). run: own glance.
  const LOOK: Partial<Record<Act, { ms: number; at: [number, number][] }>> = {
    read: { ms: 700, at: [[-2, 0.8], [0, 0.8], [2, 0.8]] },
    search: { ms: 900, at: [[-3, 0], [3, 0]] },
    edit: { ms: 0, at: [[0, 3]] },
    web: { ms: 0, at: [[0, -3]] },
    delegate: { ms: 0, at: [[0, 3]] },
  };
  const look = (x: number, y: number) => {
    const r = root.getBoundingClientRect();
    eyes.lookAt({ x: r.left + r.width * (0.5 + x), y: r.top + r.height * (0.5 + y) });
  };
  /** Eyes follow the activity until the returned cleanup runs. */
  function scan(a: Act) {
    const l = LOOK[a];
    if (a !== "think" && !l) return void eyes.lookAt(null);
    if (l && !l.ms) return void look(...l.at[0]);
    let i = 0, t: ReturnType<typeof setTimeout>;
    const go = () => {
      if (!quiet()) l ? look(...l.at[i++ % l.at.length]) : look(Math.random() * 6 - 3, Math.random() * 4 - 2);
      t = setTimeout(go, l ? l.ms / tempo : 2000 + Math.random() * 2000);
    };
    go();
    return () => clearTimeout(t);
  }
  const writing = $derived(ui.typing === id);
  let aside = $state(0); // idle fidget: a look to the left (-1) or the right (1)
  // Waiting agents stare at you; ended ones park their eyes; the rest keep blobatar's idle glance.
  // While another session needs you (the oldest one, as the global shortcut picks), everyone else looks at its card,
  // except a follow mascot (the detail hero): it keeps watching you.
  $effect(() => {
    if (!live) return;
    const card = ui.attn && ui.attn !== id && st !== "ended" && !follow ? document.querySelector(`[data-sid="${CSS.escape(ui.attn)}"]`) : null;
    if (!card && writing && document.activeElement) return void eyes.lookAt(document.activeElement);
    const other = ui.glance && ui.glance !== id && st !== "waiting" && st !== "ended" ? document.querySelector(`[data-drop="${CSS.escape(ui.glance)}"]`) : null;
    if (!card && other) return void eyes.lookAt(other);
    if (!card && aside) return look(aside * 4, 0);
    if (!card && st === "working" && !follow) return scan(act);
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
  // A click pets, except in a list: there it opens the agent, like the rest of its row.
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
  let prev: { st: State; brief: string | null; flash: string; out?: Session } | undefined; // not reactive: only read by the effect below
  let exhaleAt = 0;
  $effect(() => {
    const now = { st, brief, flash, out: s };
    if (live && prev) {
      if (st !== prev.st && untrack(() => anim) !== "gulp") anim = st === "done" ? "hop" : st === "error" ? "shake" : prev.st === "idle" && st === "working" ? "stretch" : "";
      if (brief && brief !== prev.brief) blink(brief);
      // What just came out. A finished tool exhales at most every 2 s, and never over another reaction.
      const shot = s && !quiet() ? reaction(prev.out, s) : null;
      if (shot === "exhale") st === "working" && !untrack(() => anim) && Date.now() - exhaleAt >= 2000 && ((anim = shot), (exhaleAt = Date.now()));
      else if (shot) anim = shot;
      if (s && !quiet() && (shot === "flinch" || (st === "done" && prev.st !== "done"))) {
        ui.glance = id;
        setTimeout(() => ui.glance === id && (ui.glance = null), 1000);
      }
      if (flash !== prev.flash) flash === "Denied" ? (anim = "slump") : flash === "Sent" || flash === "Queued" ? quiet() || (anim = "gulp") : flash && pet();
    }
    // An answer or a sent message can turn its card into a row: the new mascot finishes the thanks or the gulp.
    if (live && !prev && flash && flash !== "Denied" && !quiet()) flash === "Sent" || flash === "Queued" ? (anim = "gulp") : pet();
    if (st !== prev?.st) {
      // Long idle: sleepy deepens to Zzz after 5 min (1 at night), once; any state change wakes it.
      asleep = false;
      clearTimeout(sleepT);
      if (live && st === "idle") sleepT = setTimeout(() => (asleep = true), sleepAfter(new Date().getHours()));
    }
    prev = now;
  });
  // Stuck in a loop or failing again and again: a tense tremble every 4 s while it lasts.
  $effect(() => {
    if (!live || st !== "working" || sticky !== "mad") return;
    const t = setInterval(() => !anim && !quiet() && (anim = "tremble"), 4000);
    return () => clearInterval(t);
  });
  // Files given to its session: swallowed.
  let seenFed = ui.fed.seq;
  $effect(() => {
    if (ui.fed.seq === seenFed) return;
    seenFed = ui.fed.seq;
    if (live && ui.fed.id === id && !quiet()) anim = "swallow";
  });
  // Idle or done: still, with one small random fidget now and then, until it falls asleep.
  $effect(() => {
    if (!live || asleep || (st !== "idle" && st !== "done")) return;
    let t: ReturnType<typeof setTimeout>;
    const next = () => (t = setTimeout(fidget, fidgetDelay(Math.random())));
    const fidget = () => {
      const r = Math.random();
      if (quiet() || anim) return void next();
      if (r < 0.6) return (anim = r < 0.3 ? "stretch" : "wiggle"), void next();
      aside = r < 0.8 ? -1 : 1;
      t = setTimeout(() => ((aside = 0), next()), 1000);
    };
    next();
    return () => (clearTimeout(t), (aside = 0));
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
  class="m {anim} {live && st === "working" ? `act-${act}` : ""}"
  class:long
  class:writing={live && writing}
  class:listening={live && ui.mic?.id === id}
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
  style:--tempo={tempo}
  style:--amp={amp}
  onanimationend={(e) => e.target === e.currentTarget && (anim = anim === "gulp" ? "stretch" : "")}
  onpointerenter={() => live && !blip && blink("wink", 700)}
  onclick={(e) => live && !e.currentTarget.closest(".card, .row, .irow") && (e.stopPropagation(), pet())}
  {@attach inSight}
>
  {#if live}
    <span class="w" style:animation-delay={act === "search" ? "0s" : `-${seed.phase}ms, -${seed.bob}ms, -${seed.phase + seed.bob}ms`}><Blobatar {@attach eyes} name={appearance} {size} animate="always" expression={face} background={false} /></span>
  {:else}
    <Blobatar name={appearance} {size} expression={face} background={false} />
  {/if}
  {#if need}
    <svg class="bubble" viewBox="0 0 36 36" width={size} height={size}>
      <circle cx="31" cy="7" r="6.5" fill="var(--need)" />
      <svg x="26" y="2" width="10" height="10" style="color: var(--on-need)">{@html solid[need] ?? ""}</svg>
    </svg>
  {/if}
  {#if heart}<svg class="heart" {@attach lift} viewBox="0 0 24 24" width={size / 2} height={size / 2} onanimationend={(e) => (e.stopPropagation(), (heart = false))}>{@html solid.heart}</svg>{/if}
  {#if asleep}<b class="z" style:font-size="{size / 3}px">z</b>{/if}
</span>

<style>
  .m { position: relative; display: inline-block; flex: none; line-height: 0; transition: opacity 150ms ease-out, rotate 200ms ease-out; }
  .writing { rotate: 6deg; }
  .listening { rotate: -10deg; }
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
  /* One loop per activity, on the same composited .w: longer selector than the default loop above, so it wins. */
  .m.loop.act-read:not(.calm) > .w { animation: read calc(2.4s / var(--tempo)) ease-in-out infinite alternate; }
  .m.loop.act-search:not(.calm) > .w { animation: search calc(1.8s / var(--tempo)) ease-in-out infinite; }
  .m.loop.act-edit:not(.calm) > .w { animation: edit calc(1.2s / var(--tempo)) ease-out infinite; }
  .m.loop.act-run:not(.calm) > .w { animation: run calc(0.7s / var(--tempo)) ease-in-out infinite; }
  .m.loop.act-run.long:not(.calm) > .w { animation-duration: calc(1.4s / var(--tempo)); }
  .m.loop.act-web:not(.calm) > .w { animation: web calc(3s / var(--tempo)) ease-in-out infinite alternate; }
  .m.loop.act-delegate:not(.calm) > .w { animation: delegate calc(2s / var(--tempo)) ease-in-out infinite alternate; }
  .m.loop.act-think:not(.calm) > .w { animation: think calc(3.6s / var(--tempo)) ease-in-out infinite alternate; }
  .m:global([data-away]) > .w { animation-play-state: paused !important; } /* tick.ts: out of sight */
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
  .flinch { animation: flinch 350ms ease-out; }
  .launch { animation: launch 700ms cubic-bezier(.3, .7, .4, 1); }
  .puff { animation: puff 800ms ease-in-out; }
  .exhale { animation: exhale 350ms ease-out; }
  .wiggle { animation: wiggle 500ms ease-in-out; }
  .gulp { animation: gulp 600ms ease-in-out; }
  .swallow { animation: swallow 700ms ease-in-out; }
  .tremble { animation: tremble 400ms linear; }
  .yawn { animation: yawn 1100ms ease-in-out; }
  .bye { animation: wave 400ms ease-in-out; }
  /* Blobatar's amplitudes: the bob is 1.1 units of its 100-unit viewBox */
  @keyframes breathe { from { scale: 1.06 0.93; } to { scale: 0.96 1.06; } }
  @keyframes bob { to { translate: 0 -9%; } }
  @keyframes sway { from { rotate: -5deg; } to { rotate: 5deg; } }
  @keyframes read { from { rotate: calc(5deg * var(--amp)); translate: 0 3%; scale: 1.02 0.98; } to { rotate: calc(5deg * var(--amp)); translate: 0 1%; scale: 0.99 1.02; } }
  /* Starts on the left, like the eyes in LOOK.search. */
  @keyframes search { 0%, 40% { rotate: calc(-6deg * var(--amp)); translate: -4% 0; } 50%, 90% { rotate: calc(6deg * var(--amp)); translate: 4% 0; } 100% { rotate: calc(-6deg * var(--amp)); translate: -4% 0; } }
  @keyframes edit { 0%, 16%, 32%, 48%, 100% { translate: 0 0; scale: 1; } 8%, 24%, 40% { translate: 0 calc(5% * var(--amp)); scale: 1.03 0.95; } }
  @keyframes run { 0%, 100% { translate: 0 0; scale: 1.05 0.94; } 50% { translate: 0 calc(-7% * var(--amp)); scale: 0.97 1.04; } }
  @keyframes web { from { translate: 0 calc(-8% - 2% * var(--amp)); rotate: -2deg; } to { translate: 0 calc(-8% + 2% * var(--amp)); rotate: 2deg; } }
  @keyframes delegate { from { rotate: calc(3deg * var(--amp)); scale: 1.03 0.97; } to { rotate: calc(3deg * var(--amp)); scale: 0.98 1.03; } }
  @keyframes think { from { rotate: calc(-4deg * var(--amp)); scale: 1.02 0.98; } to { rotate: calc(4deg * var(--amp)); scale: 0.98 1.02; } }
  @keyframes pop { from { transform: scale(0.4); opacity: 0; } }
  @keyframes hop { 15% { transform: scale(1.12, 0.88); } 45% { transform: translateY(-45%) scale(0.92, 1.1); } 75% { transform: translateY(0) scale(1.15, 0.85); } 90% { transform: scale(0.97, 1.03); } }
  @keyframes shake { 20%, 60% { transform: translateX(-15%) rotate(-8deg); } 40%, 80% { transform: translateX(15%) rotate(8deg); } }
  @keyframes squish { 30% { transform: scale(1.2, 0.8); } 60% { transform: scale(0.9, 1.12); } }
  @keyframes float { from { transform: translateY(0) scale(0.4); opacity: 0; } 25% { opacity: 1; transform: translateY(-40%) scale(1); } to { transform: translateY(-160%) scale(0.9); opacity: 0; } }
  @keyframes slump { 30% { transform: translateY(12%) scale(1.05, 0.9); } 70% { transform: translateY(10%) scale(1.04, 0.92); } }
  @keyframes stretch { 40% { transform: scaleY(1.15) translateY(-6%); } }
  @keyframes flinch { 30% { transform: translateX(-8%) scale(0.88, 1.06) rotate(-6deg); } 60% { transform: translateX(-4%) scale(1.06, 0.92); } }
  @keyframes launch { 20% { transform: translateY(6%) scale(1.16, 0.8); } 50% { transform: translateY(-50%) scale(0.88, 1.16); } 80% { transform: translateY(0) scale(1.12, 0.88); } }
  @keyframes puff { 35%, 70% { transform: scale(1.12) translateY(-3%); } }
  @keyframes exhale { 40% { transform: translateY(4%) scale(1.03, 0.95); } }
  @keyframes wiggle { 20%, 60% { transform: rotate(-5deg); } 40%, 80% { transform: rotate(5deg); } }
  @keyframes gulp { 25% { transform: scale(1.12, 0.9); } 50% { transform: translateY(6%) scale(0.92, 1.08); } 75% { transform: translateY(-8%) scale(0.97, 1.05); } }
  @keyframes swallow { 25% { transform: scale(0.94, 1.15) translateY(-5%); } 55% { transform: translateY(6%) scale(1.15, 0.85); } 80% { transform: scale(0.98, 1.03); } }
  @keyframes tremble { 20%, 60% { transform: translateX(-2%); } 40%, 80% { transform: translateX(2%); } }
  @keyframes yawn { 35%, 65% { transform: scale(0.94, 1.12) translateY(-4%); } }
  @keyframes wave { 25% { transform: rotate(-14deg); } 50% { transform: rotate(14deg); } 75% { transform: rotate(-10deg); } }
  @media (prefers-reduced-motion: reduce) {
    .m, .m * { animation: none !important; transition: none !important; }
    .writing, .listening { rotate: none; }
  }
</style>
