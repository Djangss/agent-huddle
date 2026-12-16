// Loaded first in every page of the film: a clock the renderer moves by hand, and a fake huddled for the real app.
(() => {
  const real = { setTimeout: window.setTimeout.bind(window), Date };
  const BASE = new Date(2026, 11, 16, 18, 42, 0).getTime();
  let T = 0, seq = 1, rafs = [];
  const timers = new Map();
  window.Date = class extends real.Date {
    constructor(...a) { a.length ? super(...a) : super(BASE + T); }
    static now() { return Math.floor(BASE + T); }
  };
  performance.now = () => T;
  let seed = 7;
  Math.random = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;
  const add = (fn, ms, every, a) => (timers.set(seq, { at: T + Math.max(0, +ms || 0), every, fn, a }), seq++);
  window.setTimeout = (fn, ms, ...a) => add(fn, ms, 0, a);
  // tick.ts steps the mascots at 15 fps to spare the CPU; here step() below moves them at the film's rate.
  window.setInterval = (fn, ms, ...a) => (Math.abs(ms - 1000 / 15) < 0.01 ? seq++ : add(fn, ms, Math.max(1, ms), a));
  window.clearTimeout = window.clearInterval = (id) => void timers.delete(id);
  window.requestAnimationFrame = (fn) => (rafs.push([seq, fn]), seq++);
  window.cancelAnimationFrame = (id) => void (rafs = rafs.filter((r) => r[0] !== id));
  window.__real = real;
  window.__time = (ms) => {
    const end = T + ms;
    for (;;) {
      let id = 0, t = null;
      for (const [k, x] of timers) if (x.at <= end && (!t || x.at < t.at)) (id = k), (t = x);
      if (!t) break;
      T = Math.max(T, t.at);
      t.every ? (t.at += t.every) : timers.delete(id);
      t.fn(...t.a);
    }
    T = end;
    const q = rafs;
    rafs = [];
    for (const [, fn] of q) fn(T);
  };
  window.__step = (ms) => {
    for (const a of document.getAnimations()) {
      if (a.playState === "finished") continue;
      const m = a.effect?.target?.closest?.(".m.loop");
      if (m?.classList.contains("calm") && a.playState === "paused" && !a.__ours && !/^mo-(blink|wrap)$/.test(a.animationName)) continue;
      if (a.playState === "running") a.pause(), (a.__ours = true);
      const t = (a.currentTime ?? 0) + ms, end = a.effect.getComputedTiming().endTime;
      if (t >= end) a.finish();
      else a.currentTime = t;
    }
  };

  if (window.parent === window) return;
  // ---- the fake daemon, seen from the app
  const hub = window.parent.hub, kind = new URLSearchParams(location.search).get("k");
  const on = {}; // event -> callbacks
  const emit = (event, payload) => (on[event] ?? []).forEach((f) => f(structuredClone(payload)));
  let sw = null;
  hub.join(kind, { win: window, emit, open: (id) => sw?.({ data: { open: id } }) });
  Object.defineProperty(navigator, "serviceWorker", { value: { register: async () => ({}), ready: new Promise(() => {}), addEventListener: (_, f) => (sw = f) } });
  window.fetch = async (url, o) => {
    const body = typeof o?.body === "string" ? JSON.parse(o.body) : {};
    const r = hub.api(String(url).replace("/api/", ""), body, kind);
    return { ok: true, text: async () => JSON.stringify(r ?? null) };
  };
  window.WebSocket = class {
    static CONNECTING = 0; static OPEN = 1; static CLOSING = 2; static CLOSED = 3;
    readyState = 1;
    constructor(url) {
      if (url.includes("/api/term")) hub.term = (s) => this.onmessage?.({ data: new TextEncoder().encode(s).buffer });
      else for (const e of ["sessions", "usage"]) (on[e] ??= []).push((payload) => this.onmessage?.({ data: JSON.stringify({ event: e, payload }) }));
      setTimeout(() => this.onopen?.({}), 1);
    }
    send() {}
    close() { this.readyState = 3; }
    addEventListener(e, f) { this["on" + e] = f; }
  };
  if (kind !== "widget") return;
  const cbs = {};
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    transformCallback: (f) => ((cbs[seq] = f), seq++),
    unregisterCallback() {},
    convertFileSrc: (x) => x,
    invoke: async (cmd, a) => {
      if (cmd === "plugin:event|listen") return (on[a.event] ??= []).push((payload) => cbs[a.handler]({ event: a.event, id: 1, payload })), 1;
      return cmd.startsWith("plugin:") ? null : structuredClone(hub.api(cmd, a ?? {}, kind) ?? null);
    },
  };
})();
