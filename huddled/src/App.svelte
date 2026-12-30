<script lang="ts">
  import { invoke, listen, watchOnline, web } from "./transport";
  import { syncPush } from "./push";
  import { paint } from "./device";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount, tick, untrack } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import Card from "./Card.svelte";
  import CardMenu from "./CardMenu.svelte";
  import { copyCode, openLink, openPath } from "./md";
  import { byProject, type Group } from "./groups";
  import Mascot from "./Mascot.svelte";
  import { mascotId, nick } from "./names";
  import Menu from "./Menu.svelte";
  import Row from "./Row.svelte";
  import InboxRow from "./InboxRow.svelte";
  import Desk from "./Desk.svelte";
  import Keys from "./Keys.svelte";
  import { first, look, nextNeed, unread, waiting, type Seen } from "./inbox";
  import UsageBar from "./UsageBar.svelte";
  import Digest from "./Digest.svelte";
  import Detail from "./Detail.svelte";
  import ProjectLaunch from "./ProjectLaunch.svelte";
  import NewSession from "./NewSession.svelte";
  import { hitArea } from "./hit";
  import Recent from "./Recent.svelte";
  import Settings from "./Settings.svelte";
  import Broadcast from "./Broadcast.svelte";
  import Icon from "./Icon.svelte";
  import Reader from "./Reader.svelte";
  import Loose from "./Loose.svelte";
  import type { LooseView, Session, Usage } from "./types";
  import { oldestNeed, settled } from "./mood";
  import { land, landed, skip, syncQueue, type Landings } from "./triage";
  import { heard, hoverCard, keyName, leaveMic, syncDrafts, ui } from "./ui.svelte";
  import { action, pressed } from "./keys";
  import { canRecord } from "./webmic";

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
    const animate = shown && !collapsed && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    sessions.forEach((s, i) => {
      const current = next.find((x) => x.id === s.id || mascotId(x) === mascotId(s));
      if (current) {
        if (sel === s.id) sel = current.id;
        if (hi === s.id) hi = current.id;
        if (ui.hover === s.id) ui.hover = current.id;
        return;
      }
      if (!animate) return;
      ghosts = [...ghosts, { i, s }];
      setTimeout(() => (ghosts = ghosts.filter((g) => g.s.id !== s.id)), 400);
    });
    if (settled(sessions, next)) ui.rest++;
    sessions = next;
    syncDrafts(next);
  }
  let collapsed = $state(false);
  let sel = $state<string | null>(null);
  // Triage: the queue of needs-you ids (current first), `handled` answered so far, `held` the answered one kept 0.7 s so its mascot can say thanks.
  let triage = $state<string[] | null>(null);
  let handled = $state(0);
  let held = $state<string | null>(null);
  const cur = $derived(sessions.find((x) => x.id === (triage ? (held ?? triage[0]) : sel)));
  let flash = $state<Record<string, string>>({});
  // A sent reply: the mascot gulps it down and the card says what happened.
  $effect(() => {
    const m = ui.sent;
    if (!m) return;
    flash[m.id] = m.queued ? "Queued" : "Sent";
    setTimeout(() => delete flash[m.id], 2000);
    ui.sent = null;
  });
  // When each request landed where it is: open, or at its height in the list.
  const landings: Landings = new Map();
  $effect(() => {
    void [collapsed, opened]; // the list comes and goes with them
    for (const s of order) {
      if (!s.pending) { landings.delete(s.id); continue; }
      const card = document.querySelector<HTMLElement>(`.list > [data-drop="${s.id}"]`);
      land(landings, s.id, [s.id === cur?.id || card?.offsetTop, JSON.stringify(s.pending)].join(), performance.now());
    }
  });
  function early(id: string) {
    if (landed(landings, id, performance.now())) return false;
    if (landings.get(id)?.where) fail("This request just landed here: press again to answer it"); // empty: answered, this is the second half of a double tap
    return true;
  }
  function answer(id: string, choice: string) {
    if (/^(allow|always|deny|keep)$/.test(choice)) {
      if (early(id)) return;
      landings.set(id, { where: "", at: performance.now() }); // the agent's next request can be waiting before this page shows it
    }
    if (triage && choice !== "terminal" && id === triage[0]) {
      held = id;
      setTimeout(() => (held = null), 700);
    }
    // The inbox: once the answered agent said thanks, the next request opens. Never while something is typed, nor after you moved.
    if (desk && id === sel && choice !== "terminal")
      setTimeout(() => {
        const next = nextNeed(sessions, id);
        if (next && sel === id && !ui.draft && !panel) sel = hi = next;
      }, 700);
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
  let webUrl = $state<string | null>(null); // desktop: the web view on this PC, when local_bind is set
  let needsOnly = $state(false);
  let usage = $state<Usage | null>(null);
  const isNeed = (x: Session) => x.chips[0]?.family === "need";
  const shownSessions = $derived(needsOnly ? view.filter(isNeed) : view);
  // One section per project, even a single one; a folded one still shows what needs you.
  const groups = $derived(byProject(shownSessions, isNeed));
  // Work left behind per repo: asked when a project appears and when one of its agents starts or ends a turn (the daemon caches 30 s).
  let loose = $state<Record<string, LooseView>>({});
  let looseOpen = $state<string | null>(null);
  const readLoose = (repo: string, fresh = false) => invoke<LooseView>("loose_ends", { repo, fresh }).then((l) => (loose[repo] = l));
  const turns = $derived(JSON.stringify([...new Set(sessions.flatMap((x) => x.repo ?? []))].sort().map((r) => [r, sessions.filter((x) => x.repo === r && x.state === "working").length])));
  $effect(() => {
    for (const [repo] of JSON.parse(turns) as [string, number][]) readLoose(repo).catch(() => {}); // only a hint: no toast when git fails
  });
  let folded = $state<string[]>((() => { try { return JSON.parse(localStorage.getItem("folded") ?? "[]"); } catch { return []; } })());
  const shut = (key: string) => folded.includes(key);
  function fold(key: string) {
    folded = folded.includes(key) ? folded.filter((k) => k !== key) : [...folded, key];
    try { localStorage.setItem("folded", JSON.stringify(folded)); } catch {}
  }
  $effect(() => void (ui.attn = triage?.[0] ?? oldestNeed(sessions)));
  const needN = $derived(sessions.filter(isNeed).length);
  // Home-screen icon badge (installed PWA only; iOS shows it once notifications are allowed).
  $effect(() => void (web && "setAppBadge" in navigator && (needN ? navigator.setAppBadge(needN) : navigator.clearAppBadge()).catch(() => {})));
  function openTriage() {
    if (desk) return void openAgent(waiting(sessions)[0]?.id ?? null);
    const q = syncQueue([], sessions);
    if (!q.length) return;
    home(), (handled = 0), (triage = q);
  }
  // Answered elsewhere or new requests: the queue follows the sessions.
  $effect(() => {
    if (!triage) return;
    if (picking || recent || settings || telling || digestIds) return void (triage = null);
    const next = syncQueue(triage, sessions);
    if (next === triage) return;
    handled += triage.filter((id) => !next.includes(id)).length;
    triage = next;
  });
  // Queue empty: everyone yawns once, then back to the list, unless a new request lands first (cleanup cancels the timer).
  $effect(() => {
    if (!triage || triage.length || held) return;
    untrack(() => ui.rest++);
    const t = setTimeout(() => (triage = null), 1500);
    return () => clearTimeout(t);
  });
  const family = $derived(web ? [] : [...sessions].sort((a, b) => (mascotId(a) < mascotId(b) ? -1 : 1))); // the widget only: too small for a thumb
  let picking = $state(false);
  let projectDir = $state("");
  function configure(dir = "") {
    home();
    projectDir = dir;
    picking = true;
  }
  let recent = $state(false);
  let settings = $state(false);
  let telling = $state(false); // the "Tell all agents" panel
  let digestIds = $state<string[] | null>(null);
  const needy = (x: Session) => (isNeed(x) ? 0 : 1);
  const openDigest = () => (home(), (digestIds = [...shownSessions].sort((a, b) => needy(a) - needy(b)).map((x) => x.id)));
  $effect(() => void (document.documentElement.dataset.size = ui.size));
  // The web page on a computer (>= 900 px): a sidebar instead of the menu, the full list beside the detail.
  const wideWeb = new MediaQuery("min-width: 900px");
  const desk = $derived(web && wideWeb.current);
  const snug = new MediaQuery("max-width: 1150px"); // no room for the full sidebar
  $effect(() => void document.documentElement.classList.toggle("term", ui.term.on));
  // The inbox of the desktop page. `seen`: the replies already opened, kept in this browser.
  const panel = $derived(picking || recent || settings || telling || !!digestIds);
  // Everything that takes the place of the list. The widget gives it its full height, so nothing moves from one view to the next.
  const opened = $derived(!!cur || !!triage || panel || (ui.term.open && !desk));
  const title = $derived(ui.term.open && !desk ? "Terminal" : picking ? "New session" : recent ? "Recent" : digestIds ? "Summarize all" : settings ? "Settings" : telling ? "Tell all agents" : "Agent Huddle");
  const openAgent = (id: string | null) => { if (id) home(), (sel = hi = id); };
  let keysOn = $state(false);
  // Where you can go, then what you can set. The sidebar (computer) and the ⋯ menu (widget, phone) show these same lines.
  type Entry = { label: string; icon: string; go: () => void; on?: boolean; check?: boolean; count?: number; need?: boolean; off?: boolean; hint?: string };
  const covered = $derived(ui.term.open && !desk);
  const places = $derived<Entry[]>([
    { label: "Agents", icon: "rectangle-stack", go: () => home(), on: !panel && !triage && !covered, count: sessions.length },
    { label: "Needs you", icon: "hand-raised", go: openTriage, on: !!triage && !covered, count: needN, need: needN > 0, off: !needN, hint: `Needs you (${keyName("f")})` },
    { label: "New session", icon: "plus", go: () => configure(), on: picking && !covered },
    { label: "Recent", icon: "clock", go: () => (home(), (recent = true)), on: recent && !covered, hint: "Recent sessions" },
    { label: "Summarize all", icon: "queue-list", go: openDigest, on: !!digestIds && !covered },
    { label: "Tell all agents", icon: "user-group", go: () => (home(), (telling = true)), on: telling && !covered, hint: "Send a message or a standing instruction to every agent" },
    ...(ui.term.on ? [{ label: "Terminal", icon: "command-line", go: () => (ui.term.open = !desk || !ui.term.open), on: ui.term.open, hint: desk ? `Terminal (${keyName("t")})` : "A shell on the PC" }] : []),
  ]);
  const options = $derived<Entry[]>([
    { label: "Settings", icon: "cog-6-tooth", go: () => (home(), (settings = true)), on: settings && !covered },
    ...(web && !desk ? [] : [{ label: "Keys", icon: "question-mark-circle", go: () => ((collapsed = false), (keysOn = true)), hint: `Keys (${keyName("?")})` }]), // a phone has none
    { label: "Needs me only", icon: "funnel", go: () => invoke("set_filter", { on: (needsOnly = !needsOnly) }), check: needsOnly },
  ]);
  let seen = $state.raw<Seen | null>((() => { try { return JSON.parse(localStorage.getItem("seen") ?? "null"); } catch { return null; } })());
  $effect(() => {
    if (!desk || !sessions.length) return;
    const next = look(untrack(() => seen), sessions, docVisible && !panel ? sel : null);
    if (JSON.stringify(next) === untrack(() => JSON.stringify(seen))) return;
    seen = next;
    try { localStorage.setItem("seen", JSON.stringify(next)); } catch {}
  });
  let now = $state(Math.floor(Date.now() / 1000));
  $effect(() => {
    if (!desk || !docVisible) return;
    now = Math.floor(Date.now() / 1000);
    void sessions; // an agent that just moved is "now", not a minute late
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 30_000);
    return () => clearInterval(t);
  });
  $effect(() => { if (desk && triage) { const id = triage[0] ?? sel; (triage = null), (sel = id); } }); // the window got wider in the middle of the queue
  // Closes whatever is open. The terminal too where it covers the page (phone), and a folded widget unfolds: what you choose next must show.
  const home = () => { (collapsed = false), (sel = null), (picking = false), (recent = false), (settings = false), (telling = false), (digestIds = null), (triage = null); if (!desk) ui.term.open = false; };
  const split = $derived((desk || ui.size === "wide" || ui.size === "big" || ui.size === "huge") && !!cur); // wide, big, huge: detail beside the list
  // On a computer: the sidebar shrinks to icons and the list to the mascot rail (remembered), or one agent takes the page.
  const kept = (k: string) => { try { return localStorage.getItem(k) === "1"; } catch { return false; } };
  const keep = (k: string, on: boolean) => { try { localStorage.setItem(k, on ? "1" : "0"); } catch {} return on; };
  let slimSide = $state(kept("slimSide"));
  let slimList = $state(kept("slimList"));
  let zoom = $state(false);
  const focus = $derived(desk && zoom && !!cur && !picking && !recent && !digestIds && !settings && !telling);
  $effect(() => { if (!cur) zoom = false; }); // the next agent opens beside the list again
  // Keyboard: `hi` is the card the arrows move over (shown as selected); the open detail, when any, is the target.
  let hi = $state<string | null>(null);
  // The desktop list: projects and agents keep their place; a folded project still shows what needs you.
  const projects = $derived(byProject(shownSessions, () => false).map((g) => ({ ...g, n: g.rest.length, rest: shut(g.key) ? g.rest.filter(isNeed) : g.rest })));
  const order = $derived(desk ? projects.flatMap((g) => g.rest) : groups.flatMap((g) => [...g.need, ...(shut(g.key) ? [] : g.rest)]));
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
  function decide(k: string, s: Session) {
    if (early(s.id)) return; // before the first of the two presses of a risky one
    const plan = s.pending?.kind === "plan";
    if (k === "d") answer(s.id, plan ? "keep" : "deny");
    else if (s.pending?.kind !== "risky" || twice("a", s.id, `Press ${keyName("a")} again to allow`)) answer(s.id, "allow");
  }
  // What a key acts on is what looks selected: the open agent, else the card the arrows moved to or the pointer is on, whichever came last.
  let byKeys = $state(false);
  const target = $derived(cur ?? order.find((x) => x.id === ((byKeys ? null : ui.hover) ?? hi)));
  // The pointer points when you move it, press it or turn the wheel. When the list moves under it by itself, the keys stay on the same agent.
  let px = 0, py = 0;
  function aim() {
    const card = document.elementFromPoint(px, py)?.closest<HTMLElement>(":is(.card, .row)[data-drop]") ?? null;
    if (card) hi = null;
    byKeys = false;
    hoverCard(card);
  }
  function pointed(e: PointerEvent) {
    if (e.type === "pointermove" && e.clientX === px && e.clientY === py) return;
    (px = e.clientX), (py = e.clientY), aim();
  }
  function move(d: number) {
    const at = order.findIndex((x) => x.id === target?.id);
    const id = order[Math.max(0, Math.min(order.length - 1, at < 0 ? 0 : at + d))]?.id;
    if (!id) return;
    if (sel) sel = id; // a detail stays open and follows
    (hi = id), (byKeys = true);
    (document.activeElement as HTMLElement | null)?.blur(); // Enter opens the agent, not the button clicked before
    tick().then(() => document.querySelector(`.list > [data-drop="${id}"]`)?.scrollIntoView({ block: "nearest" }));
  }
  // Back brings you to the place in the list you left. The narrow list beside an open agent has its own height: not a place to remember.
  let listTop = 0;
  const place = (narrow: boolean) => (el: HTMLElement) => {
    if (narrow) return;
    el.scrollTop = listTop;
    if (untrack(() => byKeys)) el.querySelector(".selected")?.scrollIntoView({ block: "nearest" }); // the arrows went on in the open agent
    let turned = -Infinity;
    const wheel = () => (turned = performance.now());
    const keep = () => {
      listTop = el.scrollTop;
      if (performance.now() - turned < 300) wheel(), aim(); // still the same turn of the wheel
    };
    el.addEventListener("wheel", wheel, { passive: true });
    el.addEventListener("scroll", keep, { passive: true });
    return () => (el.removeEventListener("wheel", wheel), el.removeEventListener("scroll", keep));
  };
  const ask = (id: string, n: number) => (ui.ask = { seq: ui.ask.seq + 1, n, id }); // n: the option it picks, 0 sends the picked answer
  /** Starts dictating in the reply field of `s`, or stops the recording that runs. */
  async function talk(s?: Session) {
    if (s && !cur && !ui.mic) ui.reply = s.id; // a card opens its field
    ui.talk = { id: s?.id ?? "", open: !!cur };
    await tick();
    if (ui.talk) (ui.talk = null), fail("This agent can't take a reply now"); // no field took it: it must not start later
  }
  /** The same from anywhere on the PC: in the open agent, else the highlighted one, else the first of the list. It opens, to show who you talk to. */
  function talkAnywhere() {
    if (!ui.speech) return fail("Dictation is off, or cannot run: see Settings");
    if (ui.mic) return talk();
    const s = (cur ? [cur] : [target, ...order]).find((x) => x?.tmux_pane && x.state !== "ended");
    if (!s) return fail("No agent here can take a reply");
    keysOn = false;
    if (cur && !panel) collapsed = false;
    else openAgent(s.id);
    talk(s);
  }
  /** The same keys on every surface (Keys.svelte lists them). Only the terminal, the size and the layout differ. */
  function key(e: KeyboardEvent) {
    if (document.querySelector(".launch-menu[data-open]")) return;
    if ((e.target as HTMLElement).closest?.(".xterm")) return; // every key belongs to the shell, Esc included
    if (ui.read) return void (e.key === "Escape" && (ui.read = null)); // no shortcut answers a card hidden behind the reader
    const k = action(ui.keys, pressed(e)); // the default key of what was pressed
    if (keysOn) return void ((e.key === "Escape" || k === "?") && (keysOn = false));
    const typing = (e.target as HTMLElement).closest?.<HTMLElement>("input:not([type=radio], [type=checkbox]), textarea, select");
    if (e.key === "Escape" && typing) return void typing.blur(); // the draft stays
    if (e.key === "Escape" && focus) return void ((ui.reply = null), (zoom = false)); // the next Esc closes the agent
    if (e.key === "Escape") return void (collapsed || ((ui.reply = null), home()));
    if (!web && (k === "Ctrl++" || k === "Ctrl+-") && !(typing && e.key === pressed(e))) return void (e.preventDefault(), invoke("size_step", { d: k === "Ctrl+-" ? -1 : 1 })); // in a field too, unless the key types there
    const el = e.target as HTMLElement;
    if (typing || picking || digestIds || recent || settings || telling) return;
    if (desk && (k === "b" || ((k === "l" || k === "z") && cur))) {
      if (k === "b") slimSide = keep("slimSide", !slimSide);
      else if (k === "l") slimList = keep("slimList", !slimList);
      else zoom = !zoom;
      return void e.preventDefault();
    }
    const own = el.closest(".irow") ? null : el.closest("button, summary, a, input");
    if (own && (k === "Enter" || k === " " || (k.startsWith("Arrow") && own.matches("input")))) return; // the focused control's own keys
    const hidden = collapsed || covered; // no key answers a card you cannot see
    const s = hidden || held ? undefined : target;
    const q = !!s?.pending?.questions;
    const n = /^[1-9]$/.test(k) ? +k : 0;
    if (k === "?") (collapsed = false), (keysOn = true);
    else if (k === "f" && (hidden || !triage)) openTriage();
    else if (triage && !s) return; // answered a moment ago: the next one is on its way
    else if (k === "s" || (k === " " && triage)) triage ? (triage = skip(triage)) : openAgent(nextNeed(sessions, sel));
    else if (k === "t" && web) ui.term.on ? (ui.term.open = !ui.term.open) : fail("The web terminal is off: set terminal = true under [remote] in config.toml");
    else if (n && !(q && (cur || own?.matches("input")))) { if (triage || !order[n - 1]) return; openAgent(order[n - 1].id); }
    else if (k === "ArrowDown" || k === "ArrowUp" || k === "j" || k === "k") { if (triage || hidden) return; move(k === "ArrowDown" || k === "j" ? 1 : -1); }
    else if (k === "m" && ui.speech && (ui.mic || (s?.tmux_pane && (cur || !s.pending)))) e.repeat || talk(s);
    else if (!s) return;
    else if (n) ask(s.id, n);
    else if (k === "Enter" && q && (cur || ui.picks[s.id] || ui.drafts[`${s.id}:ask`])) ask(s.id, 0);
    else if (k === "Enter" && !cur) openAgent(s.id);
    else if ((k === "a" || k === "d") && s.pending && !q) decide(k, s);
    else if (k === "A" && s.pending?.rule) answer(s.id, "always");
    else if (k === "r" && s.tmux_pane && (cur || !s.pending)) ui.reply = s.id; // the daemon queues it behind a request
    else if (k === "t") (invoke("jump", { id: s.id }).catch(fail), (triage = null));
    else if (k === "x") { if (twice("x", s.id, `Press ${keyName("x")} again to close`)) invoke("close_session", { id: s.id }).catch(fail); }
    else return;
    e.preventDefault();
  }
  let toast = $state(""), toasted = 0;
  let down = $state(false); // web: the events socket to the PC is down
  /** A shell in the session's folder: a web terminal tab in the browser, a terminal window on the desktop. */
  function termHere(id: string) {
    if (web) (ui.term.req = { cmd: "", go: false, id }), (ui.term.open = true);
    else invoke("open_shell", { id, cmd: null, go: false }).catch(fail);
  }
  function fail(e: unknown) {
    toast = String(e);
    clearTimeout(toasted); // an older message must not take this one away
    toasted = window.setTimeout(() => (toast = ""), 3000);
  }

  // Files dropped on a card, row or detail open that session's Reply with their paths in it.
  function dropped(paths: string[], at: { x: number; y: number }) {
    const box = (k: number) => document.elementFromPoint(at.x / k, at.y / k)?.closest<HTMLElement>("[data-drop]");
    const el = box(window.devicePixelRatio) ?? box(1); // physical px, but some GTK builds report logical
    const s = sessions.find((x) => x.id === el?.dataset.drop);
    if (!s || !paths.length) return;
    if (s.pending || !s.tmux_pane) return fail("This session can't take a reply now: drop the file in its terminal");
    ui.drop = { id: s.id, paths };
    ui.reply = s.id;
  }

  // Right-click on a card or row: its action menu at the pointer.
  let ctx = $state<{ id: string; x: number; y: number } | null>(null);
  const ctxS = $derived(ctx && sessions.find((x) => x.id === ctx!.id));
  function menu(e: MouseEvent) {
    const id = (e.target as HTMLElement).closest<HTMLElement>("[data-menu]")?.dataset.menu;
    if (!id || (e.target as HTMLElement).closest("input, textarea")) return; // text fields keep the native menu (paste)
    e.preventDefault();
    ctx = { id, x: e.clientX, y: e.clientY };
  }

  onMount(() => {
    invoke<Session[]>("get_sessions").then((l) => {
      setSessions(l);
      if (desk && !l.some((x) => x.id === sel)) sel = hi = first(l); // a notification's agent is already open
    });
    const theme = (t: Record<string, string>) => {
      const st = document.documentElement.style;
      st.setProperty("--bg", t.bg);
      st.setProperty("--card", t.card);
      paint(t.accent);
      st.setProperty("--muted", t.muted);
      for (const k of ["working", "done", "idle"]) st.setProperty(`--${k}`, t[k]);
    };
    invoke<Record<string, string>>("get_theme").then(theme);
    invoke<boolean>("demo_mode").then((d) => void (d && import("./demo").then((m) => m.runDemo())));
    invoke<string>("get_size").then((z) => (ui.size = z));
    invoke<boolean>("get_muted").then((m) => (muted = m));
    if (!web) invoke<{ web_url: string | null }>("get_settings").then((c) => (webUrl = c.web_url));
    invoke<Usage>("get_usage").then((u) => (usage = u));
    invoke<boolean>("get_filter").then((f) => (needsOnly = f));
    // Asked again each time the PC is back: a page opened while huddled restarted (or before the setting changed) catches up.
    const termCheck = () => invoke<boolean>("term_enabled").then((on) => (ui.term.on = on), () => {});
    const speechCheck = () => { if (!web || canRecord) invoke<boolean>("dictation_ready").then((on) => (ui.speech = on), () => {}); };
    if (web) termCheck();
    speechCheck();
    if (web) {
      // Opened from a Web Push notification: show that agent.
      const q = new URLSearchParams(location.search).get("s");
      if (q) (sel = q), history.replaceState(null, "", "/");
      navigator.serviceWorker?.addEventListener("message", (e) => openAgent(e.data?.open ?? null));
      syncPush();
    }
    const off = web ? watchOnline((up) => ((down = !up), up && (termCheck(), speechCheck()))) : () => {};
    const un = [listen<Record<string, string>>("theme", (e) => theme(e.payload)), listen<Session[]>("sessions", (e) => setSessions(e.payload)), listen<Usage>("usage", (e) => (usage = e.payload)), listen<boolean>("muted", (e) => (muted = e.payload)), listen<boolean>("shown", (e) => (shown = e.payload)), listen<string>("size", (e) => (ui.size = e.payload)), listen<string>("toast", (e) => fail(e.payload)), listen("triage", openTriage), ...(web ? [] : [getCurrentWebview().onDragDropEvent((e) => e.payload.type === "drop" && dropped(e.payload.paths, e.payload.position))])];
    // The PC's own microphone; the web page has a socket for its own (webmic.ts).
    if (!web) un.push(listen<boolean>("dictation-ready", (e) => (ui.speech = e.payload)), listen<{ seq: number; text?: string; over?: boolean }>("dictation", (e) => heard(e.payload, fail)), listen("dictate", talkAnywhere));
    return () => (off(), un.forEach((p) => void p.then((f) => f())));
  });
</script>

<svelte:document onclickcapture={(e) => (openLink(e, (url) => void invoke("open_url", { url }).catch(fail)), web && openPath(e, (id, title) => (ui.read = { id, title })), copyCode(e, web ? (ui.term.on ? (cmd, el, go) => ((ui.term.req = { cmd, go, id: el.closest<HTMLElement>("[data-session]")?.dataset.session ?? null }), (ui.term.open = true)) : undefined) : (cmd, el, go) => invoke("open_shell", { id: el.closest<HTMLElement>("[data-session]")?.dataset.session ?? null, cmd, go }).catch(fail)))} onvisibilitychange={() => ((docVisible = document.visibilityState === "visible"), web && !docVisible && leaveMic(fail))} />
<svelte:window
  onkeydown={key}
  onpointermove={pointed}
  onpointerdown={pointed}
  onresize={hitArea}
  onpagehide={() => web && leaveMic(fail)}
/>

{#if keysOn}<Keys {desk} done={() => (keysOn = false)} />{/if}
{#if ui.read}<Reader r={ui.read} done={() => (ui.read = null)} {fail} />{/if}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="panel" class:desk class:keyed={byKeys} class:full={(opened || keysOn) && !collapsed} oncontextmenu={menu} onpointerleave={() => hoverCard(null)} {@attach (el) => { const o = new ResizeObserver(hitArea); o.observe(el); return () => o.disconnect(); }}>
  {#if desk && !focus}
    <nav class="side" class:slim={slimSide || snug.current}>
      <div class="brand"><span class="dot"></span> <span class="lbl">Agent Huddle</span></div>
      {@render entries(places)}
      <span class="spacer"></span>
      {@render entries(options)}
      {#if !snug.current}<button title="{slimSide ? "Expand" : "Compact"} the sidebar ({keyName("b")})" aria-expanded={!slimSide} onclick={() => (slimSide = keep("slimSide", !slimSide))}><Icon name={slimSide ? "chevron-double-right" : "chevron-double-left"} size={16} /> <span class="lbl">Compact</span></button>{/if}
      {#if !slimSide && !snug.current}<UsageBar {usage} active={shown && docVisible} tight />{/if}
    </nav>
  {/if}
  <div class="col">
  {#if !desk || panel}<header data-tauri-drag-region>
    {#if opened}
      <button class="ghost" title="Back" onclick={() => (ui.term.open && !desk ? (ui.term.open = false) : home())}><Icon name="arrow-left" /></button>
    {:else}
      <span class="dot" data-tauri-drag-region></span>
    {/if}
    <span class="title" data-tauri-drag-region>{title}</span>
    {#if needN && !desk}<button class="need-count" title={needN > 1 ? `Answer them one by one (${keyName("f")})` : "Open it"} onclick={() => (needN > 1 ? openTriage() : openAgent(sessions.find(isNeed)?.id ?? null))}><span>{needN} need{needN === 1 ? "s" : ""} you</span></button>{/if}
    <span class="spacer" data-tauri-drag-region></span>
    <!-- the family: one static mini per session (under 24 px: never animated, no CPU). Each keeps its place; a click opens the agent. -->
    {#if family.length}<span class="family">{#each family as x (mascotId(x))}<button tabindex="-1" class:on={x.id === cur?.id} title={`${nick(x)} · ${x.task ? `${x.dir} · ${x.task}` : x.dir}`} onclick={() => openAgent(x.id)}><Mascot id={x.id} s={x} state={x.state} size={x.state === "working" ? 21 : 18} /></button>{/each}</span><span class="spacer" data-tauri-drag-region></span>{/if}
    {#if webUrl}<button class="ghost" title="Open in the browser" aria-label="Open in the browser" onclick={() => invoke("open_url", { url: webUrl }).catch(fail)}><Icon name="arrow-top-right-on-square" /></button>{/if}
    {#if !desk}<Menu {fail} {muted} onMute={() => invoke("toggle_mute")} onSize={(d) => invoke("size_step", { d })}>
      {#snippet children(close)}{@render entries(places, close)}<hr />{@render entries(options, close)}{/snippet}
    </Menu>{/if}
    {#if !web}<button class="ghost" title="Collapse" onclick={() => (collapsed = !collapsed)}><Icon name={collapsed ? "chevron-down" : "chevron-up"} /></button>
    <button class="ghost" title="Close" onclick={() => getCurrentWindow().close()}><Icon name="x-mark" /></button>{/if}
  </header>{/if}
  <!-- An expired proxy sign-in looks the same as a PC that is off; only a reload reaches the sign-in page. -->
  {#if down}<button class="down" onclick={() => location.reload()}>PC unreachable · tap to reload</button>{/if}
  {#if !collapsed && ui.term.open && !desk}
    {@render terminal(true)}
  {:else if !collapsed && settings}
    <Settings {fail} />
  {:else if !collapsed && telling}
    <Broadcast {sessions} {fail} />
  {:else if !collapsed && recent}
    <Recent {fail} done={() => (recent = false)} />
  {:else if !collapsed && digestIds}
    <Digest ids={digestIds} {fail} />
  {:else if !collapsed && picking}
    {#key projectDir}<NewSession {fail} {desk} initialDir={projectDir} done={() => (picking = false)} />{/key}
  {:else if !collapsed && triage && !cur}
    <div class="clear"><Icon name="check-circle" size={40} />All clear</div>
  {:else if !collapsed && desk}
    <div class="main" class:focus>
      <div class="list inbox" class:split={split && slimList} {@attach place(split && slimList)}>
        {#each projects as g (g.key)}
          {@render projectHead(g, g.n, false)}
          {#each g.rest as s (mascotId(s))}{@render irow(s)}{/each}
        {/each}
        {#if !projects.length}<div class="empty">{needsOnly && sessions.length ? "Nothing needs you" : "No active sessions"}</div>{/if}
      </div>
      {#if cur}{#key cur.id}<Desk s={cur} {answer} {fail} flash={flash[cur.id]} {tools} />{/key}
      {:else}<div class="pick">Pick an agent on the left, or use ↑ ↓ and Enter</div>{/if}
    </div>
  {:else if !collapsed && cur && !split}
    {#if triage}{@render strip(triage)}{/if}
    {#key triage ? cur.id : ""}<Detail s={cur} {answer} {fail} flash={flash[cur.id]} />{/key}
  {:else if !collapsed}
    {#if triage && cur}{@render strip(triage)}{/if}
    <div class="main" class:focus>
    <div class="list" class:split={split && (!desk || slimList)} {@attach place(split && (!desk || slimList))}>
      {#each groups as g (g.key)}
        {@render projectHead(g, g.need.length + g.rest.length, g.need.length > 0)}
        {#each g.need as s (mascotId(s))}
          <Card {s} {answer} {fail} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={s.id === target?.id} />
        {/each}
        {#if !shut(g.key)}
          {#each g.rest as s (mascotId(s))}
            <Row {s} {fail} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = s.id)} selected={s.id === target?.id} />
          {/each}
        {/if}
      {/each}
      {#if !groups.length}<div class="empty">{needsOnly && sessions.length ? "Nothing needs you" : "No active sessions"}</div>{/if}
    </div>
    {#if split && cur}{#key triage ? cur.id : ""}<Detail s={cur} {answer} {fail} flash={flash[cur.id]} />{/key}{:else if desk}<div class="pick">Pick an agent on the left, or use ↑ ↓ and Enter</div>{/if}
    </div>
  {/if}
  {#if desk && ui.term.open}{@render terminal()}{/if}
  {#if !collapsed && !picking && !digestIds && !recent && !settings && !telling && !(cur && !split) && !desk && !ui.term.open}<UsageBar {usage} active={shown && docVisible} />{/if}
  {#if toast}<div class="toast">{toast}</div>{/if}
  {#if ctx && ctxS}<CardMenu s={ctxS} x={ctx.x} y={ctx.y} done={() => (ctx = null)} {fail} />{/if}
  </div>
</div>

{#snippet entries(list: Entry[], after = () => {})}
  {#each list as p (p.label)}
    <button title={p.hint ?? p.label} class:on={p.on} class:need={p.need} disabled={p.off} aria-current={p.on ? "page" : undefined} aria-pressed={p.check} onclick={() => (after(), p.go())}>
      <Icon name={p.icon} /> <span class="lbl">{p.label}</span>
      {#if p.count != null}<span class="count">{p.count}</span>{:else if p.check}<span class="count"><Icon name="check" size={14} solid /></span>{/if}
    </button>
  {/each}
{/snippet}

<!-- Half of all the script is the terminal's (xterm), and most pages never open one: it loads when it is opened. -->
{#snippet terminal(full = false)}
  {#await import("./Terminal.svelte")}<div class="empty">Opening the terminal…</div>
  {:then { default: Terminal }}<Terminal {full} id={cur?.id ?? null} {fail} close={() => (ui.term.open = false)} />
  {:catch}<button class="down" onclick={() => location.reload()}>The terminal did not load · tap to reload</button>{/await}
{/snippet}
{#snippet projectHead(g: Group, n: number, need: boolean)}
{@const left = loose[g.key]}
{@const ends = left?.list ?? []}
  <div class="section-row">
    <button class="section" class:need title={g.key} onclick={() => fold(g.key)}>
      <Icon name="folder-open" size={14} /> <span class="pname">{g.name}</span> <span class="count">{n}</span>
      <span class="spacer"></span><Icon name={shut(g.key) ? "chevron-down" : "chevron-up"} size={14} />
    </button>
    {#if ends.length || left?.hidden || left?.merged.length}<button class="sec-act ends" aria-label="Loose ends" title="Work left behind: uncommitted, not pushed, without a PR, or merged and not cleaned up" aria-expanded={looseOpen === g.key} onclick={() => ((looseOpen = looseOpen === g.key ? null : g.key), looseOpen && readLoose(g.key, true).catch(fail))}><Icon name="link-slash" size={14} /> <span>{#if ends.length}{ends.length}<span class="words">{ends.length === 1 ? " loose end" : " loose ends"}</span>{/if}{ends.length && left?.merged.length ? " · " : ""}{left?.merged.length ? `${left.merged.length} merged` : ""}</span></button>{/if}
    <ProjectLaunch dir={g.key} name={g.name} {configure} {fail} />
    {#if !web || ui.term.on}<button class="sec-act" title="Terminal here" aria-label="Terminal here" onclick={() => termHere(shownSessions.find((x) => (x.repo ?? x.cwd) === g.key)!.id)}><Icon name="command-line" size={14} /></button>{/if}
  </div>
{#if left && (ends.length || left.hidden || left.merged.length) && looseOpen === g.key && !(split && (!desk || slimList))}<Loose view={left} hide={(item) => invoke("hide_loose", { repo: g.key, item }).then(() => readLoose(g.key)).catch(fail)} clean={(items) => invoke("clean_merged", { repo: g.key, items }).catch(fail).then(() => readLoose(g.key, true)).catch(fail)} />{/if}
{/snippet}

{#snippet irow(s: Session)}
  <InboxRow {s} {now} {fail} shown={s.id === cur?.id} slim={split && slimList} fresh={unread(s, seen)} flash={flash[s.id]} bye={!alive.has(s.id)} open={() => (sel = hi = s.id)} selected={s.id === target?.id} />
{/snippet}

{#snippet tools()}
  <span class="tools">
    {#if !focus}<button class="ghost" title="{slimList ? "Expand" : "Compact"} the agents list ({keyName("l")})" aria-label="{slimList ? "Expand" : "Compact"} the agents list" aria-expanded={!slimList} onclick={() => (slimList = keep("slimList", !slimList))}><Icon name={slimList ? "chevron-double-right" : "chevron-double-left"} /></button>{/if}
    <button class="ghost" title={focus ? `Leave focus (${keyName("z")} or Esc)` : `Focus on this agent (${keyName("z")})`} aria-label={focus ? "Leave focus" : "Focus on this agent"} aria-pressed={focus} class:on={focus} onclick={() => (zoom = !zoom)}><Icon name={focus ? "arrows-pointing-in" : "arrows-pointing-out"} /></button>
    <button class="ghost" title="Actions" aria-label="Actions" onclick={(e) => e.currentTarget.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: e.clientX, clientY: e.clientY }))}><Icon name="ellipsis-horizontal" /></button>
  </span>
{/snippet}

{#snippet strip(q: string[])}
  <div class="triage" data-sid={q[0]}>
    <b>{handled + 1} / {handled + q.length}</b>
    <span class="next">{#each q.slice(1, 6) as id (id)}{@const s = sessions.find((x) => x.id === id)}<Mascot {id} {s} state={s?.state ?? "waiting"} size={22} title={nick(s ?? id)} />{/each}</span>
    <span class="keys">a allow · d deny · 1-9 pick · Enter send · s skip · t terminal · Esc leave</span>
  </div>
{/snippet}

<style>
  .triage { display: flex; align-items: center; gap: 8px; padding: 0 14px 4px; font-size: 11px; color: var(--muted); }
  .triage b { color: var(--lime-text); }
  .next { display: flex; gap: 2px; }
  .keys { margin-left: auto; text-align: right; }
  .down { display: block; width: 100%; border: 0; background: var(--bad); color: #111; text-align: center; font-size: 12px; font-weight: 600; padding: 4px; }
  .col { display: contents; } /* a column only beside the sidebar */
  .desk .col { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  .side { flex: none; width: 210px; display: flex; flex-direction: column; gap: 2px; padding: 10px 8px; border-right: 1px solid var(--line); }
  .brand { display: flex; align-items: center; gap: 8px; padding: 6px 10px 14px; font-weight: 700; }
  .side button { display: flex; align-items: center; gap: 10px; background: none; border: 0; border-radius: 8px; padding: 8px 10px; min-height: 0; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .side button:hover:not(:disabled) { background: var(--card); }
  .side button.on { background: var(--lift); color: var(--lime-text); }
  .side button:disabled { opacity: 0.45; cursor: default; }
  .side .need { color: var(--lime-text); }
  .side .count { margin-left: auto; color: var(--muted); font-size: 12px; }
  .side .spacer { flex: 1; }
  .tools { flex: none; display: flex; gap: 2px; }
  .tools button { width: 30px; height: 30px; padding: 0; }
  .side.slim { width: 64px; }
  .side.slim .lbl { display: none; }
  .side.slim .brand { justify-content: center; }
  .side.slim button { justify-content: center; gap: 5px; padding-inline: 4px; }
  .side.slim .count { margin-left: 0; }
  .pick { flex: 1; display: grid; place-items: center; color: var(--muted); border-left: 1px solid var(--line); }
  .clear { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; color: var(--lime-text); font-weight: 600; }
</style>
