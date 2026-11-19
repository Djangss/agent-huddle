<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Card from "./Card.svelte";
  import Mascot from "./Mascot.svelte";
  import Menu from "./Menu.svelte";
  import Row from "./Row.svelte";
  import UsageBar from "./UsageBar.svelte";
  import Digest from "./Digest.svelte";
  import Detail from "./Detail.svelte";
  import NewSession from "./NewSession.svelte";
  import { hitArea } from "./hit";
  import Recent from "./Recent.svelte";
  import Settings from "./Settings.svelte";
  import Icon from "./Icon.svelte";
  import type { Session, Usage } from "./types";
  import { oldestNeed, settled } from "./mood";
  import { ui } from "./ui.svelte";
  import { canMic } from "./voice";

  let sessions = $state<Session[]>([]);
  // A removed session lingers 400 ms at its old slot so its mascot can say goodbye; counts use `sessions` only.
  let ghosts = $state<{ i: number; s: Session }[]>([]);
  const alive = $derived(new Set(sessions.map((x) => x.id)));
  const view = $derived.by(() => {
    const v = [...sessions];
    for (const g of ghosts) if (!alive.has(g.s.id)) v.splice(Math.min(g.i, v.length), 0, g.s);
    return v;
  });
  function setSessions(next: Session[]) {
    if (shown && !collapsed && !matchMedia("(prefers-reduced-motion: reduce)").matches)
      sessions.forEach((s, i) => {
        if (next.some((x) => x.id === s.id)) return;
        ghosts = [...ghosts, { i, s }];
        setTimeout(() => (ghosts = ghosts.filter((g) => g.s.id !== s.id)), 400);
      });
    if (settled(sessions, next)) ui.rest++;
    sessions = next;
  }
  let collapsed = $state(false);
  let sel = $state<string | null>(null);
  const cur = $derived(sessions.find((x) => x.id === sel));
  let flash = $state<Record<string, string>>({});
  // A sent reply: the mascot thanks you (any flash but "Denied" is a pet) and the card says what happened.
  $effect(() => {
    const m = ui.sent;
    if (!m) return;
    flash[m.id] = m.queued ? "Queued" : "Sent";
    setTimeout(() => delete flash[m.id], 2000);
    ui.sent = null;
  });
  function answer(id: string, choice: string) {
    if (choice !== "terminal") {
      flash[id] = choice === "allow" ? "Allowed" : choice === "always" ? "Always allowed" : choice === "deny" ? "Denied" : choice === "keep" ? "Still planning" : "Answered";
      setTimeout(() => delete flash[id], 2000);
    }
    invoke("answer", { id, choice });
  }
  // Looping animations repaint a transparent window forever: freeze them whenever nobody can see them.
  let shown = $state(true);
  let docVisible = $state(document.visibilityState === "visible");
  $effect(() => void document.documentElement.classList.toggle("paused", collapsed || !shown || !docVisible));
  let muted = $state(false);
  let needsOnly = $state(false);
  let usage = $state<Usage | null>(null);
  const isNeed = (x: Session) => x.chips[0]?.family === "need";
  const shownSessions = $derived(needsOnly ? view.filter(isNeed) : view);
  const terminals = $derived(shownSessions.filter((x) => !x.voice));
  const needZone = $derived(terminals.filter(isNeed));
  const restZone = $derived(needsOnly ? [] : terminals.filter((x) => !isNeed(x)));
  $effect(() => void (ui.attn = oldestNeed(sessions)));
  const needN = $derived(sessions.filter(isNeed).length);
  const voices = $derived(sessions.filter((x) => x.voice));
  const shownVoices = $derived(shownSessions.filter((x) => x.voice));
  let voiceOff = $state(false);
  let picking = $state(false);
  let recent = $state(false);
  let settings = $state(false);
  let digestIds = $state<string[] | null>(null);
  const needy = (x: Session) => (isNeed(x) ? 0 : 1);
  const openDigest = () => ((sel = null), (picking = false), (recent = false), (settings = false), (digestIds = digestIds ? null : [...shownSessions].sort((a, b) => needy(a) - needy(b)).map((x) => x.id)));
  $effect(() => void (document.documentElement.dataset.size = ui.size));
  const split = $derived((ui.size === "wide" || ui.size === "big" || ui.size === "huge") && !!cur); // wide, big, huge: detail beside the list
  // Keyboard: `hi` is the card the arrows move over (shown as selected); the open detail, when any, is the target.
  let hi = $state<string | null>(null);
  const order = $derived([...needZone, ...restZone, ...(voiceOff ? [] : shownVoices)]);
  // Risky allow and close need the key twice within 3 s, like the buttons.
  let armed = "";
  let armTimer: ReturnType<typeof setTimeout>;
  function twice(tag: string, id: string, hint: string) {
    if (armed === tag + id) return (clearTimeout(armTimer), (armed = ""), true);
    armed = tag + id;
    fail(hint); // toast: rows show no flash
    clearTimeout(armTimer);
    armTimer = setTimeout(() => (armed = ""), 3000);
    return false;
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Escape") return void ((ui.reply = null), (sel = null), (picking = false), (digestIds = null), (recent = false), (settings = false));
    if (e.ctrlKey && (e.key === "=" || e.key === "+" || e.key === "-")) return void (e.preventDefault(), invoke("size_step", { d: e.key === "-" ? -1 : 1 }));
    const el = e.target as HTMLElement;
    if (e.ctrlKey || e.altKey || e.metaKey || el.closest("input, textarea, select, [contenteditable]") || picking || digestIds || recent || settings) return;
    const ids = order.map((x) => x.id);
    const at = ids.indexOf(sel ?? hi ?? "");
    const move = (d: number) => {
      const id = ids[Math.max(0, Math.min(ids.length - 1, at < 0 ? 0 : at + d))];
      if (sel) sel = id; // a detail stays open and follows
      hi = id;
    };
    const s = cur ?? order.find((x) => x.id === (ui.hover ?? hi));
    const k = e.key;
    if (k === "ArrowDown" || k === "j") move(1);
    else if (k === "ArrowUp" || k === "k") move(-1);
    else if (k === "Enter" && hi && !sel) sel = hi;
    else if (/^[1-9]$/.test(k) && ids[+k - 1]) sel = hi = ids[+k - 1];
    else if (!s) return;
    else if (k === "t") invoke("jump", { id: s.id }).catch(fail);
    else if (k === "r" && !s.pending && s.tmux_pane) ui.reply = s.id; // its Reply field (card or open detail) opens, focused
    else if (k === "m" && canMic(ui.dictate, s)) invoke(s.voice ? "talk" : "dictate", { id: s.id, fresh: false }).catch(fail);
    else if (k === "x") { if (twice("x", s.id, "Press x again to close")) invoke("close_session", { id: s.id }).catch(fail); }
    else if ((k === "a" || k === "d") && s.pending && !s.pending.questions) {
      const plan = s.pending.kind === "plan";
      if (k === "d") answer(s.id, plan ? "keep" : "deny");
      else if (s.pending.kind !== "risky" || twice("a", s.id, "Press a again to allow")) answer(s.id, "allow");
    } else return;
    e.preventDefault();
  }
  let toast = $state("");
  function fail(e: unknown) {
    toast = String(e);
    setTimeout(() => (toast = ""), 3000);
  }

  onMount(() => {
    invoke<Session[]>("get_sessions").then(setSessions);
    const theme = (t: Record<string, string>) => {
      const st = document.documentElement.style;
      st.setProperty("--bg", t.bg);
      st.setProperty("--card", t.card);
      st.setProperty("--lime", t.accent);
      st.setProperty("--muted", t.muted);
      for (const k of ["working", "done", "idle"]) st.setProperty(`--${k}`, t[k]);
    };
    invoke<Record<string, string>>("get_theme").then(theme);
    invoke<boolean>("demo_mode").then((d) => void (d && import("./demo").then((m) => m.runDemo())));
    invoke<string>("get_size").then((z) => (ui.size = z));
    invoke<boolean>("get_dictate").then((d) => (ui.dictate = d));
    invoke<boolean>("get_muted").then((m) => (muted = m));
    invoke<boolean>("get_flag", { name: "voice_collapsed" }).then((f) => (voiceOff = f));
    invoke<Usage>("get_usage").then((u) => (usage = u));
    invoke<boolean>("get_filter").then((f) => (needsOnly = f));
    const un = [listen<Record<string, string>>("theme", (e) => theme(e.payload)), listen<Session[]>("sessions", (e) => setSessions(e.payload)), listen<Usage>("usage", (e) => (usage = e.payload)), listen<boolean>("muted", (e) => (muted = e.payload)), listen<boolean>("shown", (e) => (shown = e.payload)), listen<string>("size", (e) => (ui.size = e.payload)), listen<string | null>("recording", (e) => (ui.rec = e.payload)), listen<string>("toast", (e) => fail(e.payload))];
    return () => un.forEach((p) => void p.then((f) => f()));
  });
</script>

<svelte:document onvisibilitychange={() => (docVisible = document.visibilityState === "visible")} />
<svelte:window
  onkeydown={key}
  onresize={hitArea}
/>

<div class="panel" {@attach (el) => { const o = new ResizeObserver(hitArea); o.observe(el); return () => o.disconnect(); }}>
  <header data-tauri-drag-region>
    {#if cur || picking || digestIds || recent || settings}
      <button title="Back" onclick={() => ((picking = false), (sel = null), (digestIds = null), (recent = false), (settings = false))}><Icon name="arrow-left" /></button>
    {:else}
      <span class="dot" data-tauri-drag-region></span>
    {/if}
    <span class="title" data-tauri-drag-region>Agent Huddle</span>
    {#if needN}<span class="need-count" data-tauri-drag-region>{needN} need{needN === 1 ? "s" : ""} you</span>{/if}
    <span class="spacer" data-tauri-drag-region></span>
    <Menu
      {muted}
      {needsOnly}
      onNew={() => ((sel = null), (digestIds = null), (recent = false), (settings = false), (picking = !picking))}
      onRecent={() => ((sel = null), (digestIds = null), (picking = false), (settings = false), (recent = !recent))}
      onSettings={() => ((sel = null), (digestIds = null), (picking = false), (recent = false), (settings = !settings))}
      onDigest={openDigest}
      onNeeds={() => invoke("set_filter", { on: (needsOnly = !needsOnly) })}
      onMute={() => invoke("toggle_mute")}
      onSize={(d) => invoke("size_step", { d })}
    />
    <button title="Collapse" onclick={() => (collapsed = !collapsed)}><Icon name={collapsed ? "chevron-down" : "chevron-up"} /></button>
    <button title="Close" onclick={() => getCurrentWindow().close()}><Icon name="x-mark" /></button>
  </header>
  {#if !collapsed && settings}
    <Settings {fail} />
  {:else if !collapsed && recent}
    <Recent {fail} done={() => (recent = false)} />
  {:else if !collapsed && digestIds}
    <Digest ids={digestIds} {fail} />
  {:else if !collapsed && picking}
    <NewSession {fail} done={() => (picking = false)} />
  {:else if !collapsed && cur && !split}
    <Detail s={cur} {answer} {fail} flash={flash[cur.id]} />
  {:else if !collapsed}
    <div class="main">
    <div class="list" class:split>
      {#each needZone as s (s.id)}
        <Card {s} {answer} {fail} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={sel === s.id || (!sel && hi === s.id)} />
      {/each}
      {#if needZone.length && restZone.length}<div class="zone-label">Others</div>{/if}
      {#each restZone as s (s.id)}
        <Row {s} {fail} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={sel === s.id || (!sel && hi === s.id)} />
      {/each}
      <!-- one reserve for the whole list: it gives its height to whichever card opens its Reply, so the widget never resizes -->
      {#if sessions.some((x) => !x.pending && x.tmux_pane)}<div class="reserve" class:given={!!ui.open}><span class="family">{#each order as x (x.id)}<Mascot id={x.id} state={x.state} size={x.state === "working" ? 16 : 14} title={x.task ? `${x.dir} · ${x.task}` : x.dir} />{/each}</span></div>{/if}
      {#if !needZone.length && !restZone.length && !shownVoices.length}<div class="empty">{needsOnly && sessions.length ? "Nothing needs you" : "No Claude Code sessions"}</div>{/if}
      {#if voices.length}
        <button class="section" onclick={() => invoke("set_flag", { name: "voice_collapsed", on: (voiceOff = !voiceOff) })}>
          <Icon name="microphone" size={14} /> Voice agents <span class="count">{voices.length}</span>
          <span class="spacer"></span><Icon name={voiceOff ? "chevron-down" : "chevron-up"} size={14} />
        </button>
        {#if !voiceOff}
          {#each shownVoices as s (s.id)}
            {#if isNeed(s)}
              <Card {s} {answer} {fail} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={sel === s.id || (!sel && hi === s.id)} />
            {:else}
              <Row {s} {fail} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={sel === s.id || (!sel && hi === s.id)} />
            {/if}
          {/each}
        {/if}
      {/if}
    </div>
    {#if split && cur}<Detail s={cur} {answer} {fail} flash={flash[cur.id]} />{/if}
    </div>
  {/if}
  {#if !collapsed && !picking && !digestIds && !recent && !settings && !(cur && !split)}<UsageBar {usage} active={shown && docVisible} />{/if}
  {#if toast}<div class="toast">{toast}</div>{/if}
</div>
