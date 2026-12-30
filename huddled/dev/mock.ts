// The preview's stand-in for huddled: `pnpm dev` runs the real front end on the sample sessions, in a plain browser.
// vite.config.ts puts this script in the dev page only, before main.ts; a build never contains it.
//   /                      the web page: the phone's or the desktop's layout, by window width
//   /?widget&size=wide     the desktop widget: compact, wide, big, huge or custom
//   &accent=%23a97cf5      another accent colour
import { changes, recent, sessions as samples, stories, usage } from "./samples.ts";

const q = new URLSearchParams(location.search);
const accent = q.get("accent") ?? "#d4f53c";
let size = q.get("size") ?? "compact";
let dictation = false;
let sessions = samples;
const pasted = new Map<string, string>(); // path -> object URL

const settings = () => ({
  size, width: 440, height: 680, scale: 1, sound: true, sound_volume: 0.7, permission_timeout_secs: 120, question_timeout_secs: 120, auto_summary: false,
  dictation, dictation_language: "English", dictation_languages: ["English", "French", "German"],
  game_mode: false, always_on_top: true, accent, sound_attention: null, sound_done: null, web_url: null,
});

/** What huddled would answer. The calls that change an agent change the sample, so a click goes somewhere. */
function run(cmd: string, a: Record<string, any> = {}): unknown {
  const edit = (id: string, f: (s: (typeof sessions)[number]) => Partial<(typeof sessions)[number]>) => {
    sessions = sessions.map((s) => (s.id === id ? { ...s, ...f(s), updated_at: Math.floor(Date.now() / 1000) } : s));
    setTimeout(() => emit("sessions", sessions), 300);
  };
  switch (cmd) {
    case "get_sessions": return sessions;
    case "get_theme": return { bg: "#1a1a1a", card: "#242424", accent, muted: "#a0a0a0", working: "#e8e8e8", done: "#2dd4bf", idle: "#a0a0a0" };
    case "get_size": return size;
    case "get_settings": return settings();
    case "get_usage": return usage;
    case "get_filter": case "get_muted": case "demo_mode": return false;
    case "term_enabled": return true;
    case "story": return stories[a.id] ?? [];
    case "changes": return changes;
    case "loose_ends": return { list: [], hidden: 0, merged: [] };
    case "get_recent": return recent;
    case "recent_dirs": return [...new Set(samples.map((s) => s.cwd))];
    case "save_paste": {
      const p = `/home/dev/.cache/agent-huddle/paste/paste-${1767090000 + pasted.size}-000000001.png`;
      return pasted.set(p, URL.createObjectURL(new Blob([a as unknown as BlobPart]))), p;
    }
    case "read_paste": if (!pasted.has(a.path)) throw "No such file"; return pasted.get(a.path);
    case "home_dir": return "/home/dev";
    case "broadcast_targets": return { to: 5, busy: 2 };
    case "get_instruction": return "";
    case "slash_commands": case "codex_models": case "list_sounds": case "term_list": case "complete_path": case "digest": return [];
    case "answer": return edit(a.id, () => ({ state: "working", pending: null, chips: [], subtitle: "Working" }));
    case "say": return edit(a.id, (s) => ({ state: "working", subtitle: "Working", exchanges: [...s.exchanges, { prompt: a.text, reply: null, at: Math.floor(Date.now() / 1000) }] }));
    case "close_session": return (sessions = sessions.filter((s) => s.id !== a.id)), void setTimeout(() => emit("sessions", sessions), 300);
    case "set_setting":
      if (a.key === "size") (size = a.value), emit("size", size);
      if (a.key === "dictation") (dictation = a.value === "true"), emit("dictation-ready", dictation);
      return emit("config", settings());
    default: return null;
  }
}

let emit: (event: string, payload: unknown) => void = () => {};

if (q.has("widget")) {
  // The parts of Tauri's bridge that @tauri-apps/api calls.
  const calls = new Map<number, (e: unknown) => void>();
  const heard: [string, number][] = [];
  let n = 0;
  emit = (event, payload) => heard.forEach(([name, id]) => name === event && calls.get(id)?.({ event, id, payload }));
  Object.assign(window, {
    __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
      transformCallback: (f: (e: unknown) => void) => (calls.set(++n, f), n),
      unregisterCallback: (id: number) => calls.delete(id),
      convertFileSrc: (p: string) => p,
      invoke: async (cmd: string, a: any) => {
        if (cmd === "plugin:event|listen") heard.push([a.event, a.handler]);
        return cmd.startsWith("plugin:path") ? "/home/dev" : cmd.startsWith("plugin:") ? ++n : run(cmd, a);
      },
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
  });
} else if (!("__TAURI_INTERNALS__" in window)) { // `tauri dev` loads this page too, with the real bridge
  const { fetch, WebSocket } = window;
  window.fetch = async (input, init) => {
    const cmd = String(input).match(/^\/api\/(\w+)/)?.[1];
    return cmd ? Response.json(run(cmd, typeof init?.body === "string" ? JSON.parse(init.body) : ((init?.body as any) ?? {})) ?? null) : fetch(input, init);
  };
  // Only huddled's own sockets: Vite's live reload uses one too.
  window.WebSocket = new Proxy(WebSocket, {
    construct(Real, [url, ...rest]: [string, ...string[]]) {
      if (!url.includes("/api/")) return new Real(url, ...rest);
      const ws: any = { readyState: 1, send() {}, close() {} };
      if (url.includes("/api/events")) emit = (event, payload) => ws.onmessage?.({ data: JSON.stringify({ event, payload }) });
      setTimeout(() => (ws.onopen?.(), url.includes("/api/term") && ws.onmessage?.({ data: "The preview has no shell.\r\n" })));
      return ws;
    },
  });
  // sw.js keeps scripts for good: right for hashed files, wrong for files that change while you edit them.
  if ("serviceWorker" in navigator) ServiceWorkerContainer.prototype.register = () => Promise.reject(new Error("off in the preview"));
}
