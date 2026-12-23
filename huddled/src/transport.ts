// One import point for the Tauri API: in the desktop app it is Tauri's own; in a browser (the phone PWA) the same calls go to huddled's HTTP + WebSocket server.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import { homeDir as tauriHomeDir } from "@tauri-apps/api/path";
import { entry } from "./fresh.ts";

export const web = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);

/** Desktop-only getters: a browser has no window size or sound setting. */
export const WEB_DEFAULTS: Record<string, unknown> = { get_size: "compact", get_muted: true };

/** Reconnect delay in ms after `attempt` failed tries. */
export const backoff = (attempt: number) => Math.min(30000, 500 * 2 ** attempt);

async function post<T>(cmd: string, body: BodyInit, type: string, extra: Record<string, string> = {}): Promise<T> {
  const keepalive = cmd === "set_draft" && String(body).length < 16000; // it still arrives when the page closes; a browser allows this for 64 KB
  const r = await fetch(`/api/${cmd}`, { method: "POST", credentials: "include", keepalive, headers: { ...extra, "content-type": type }, body });
  const text = await r.text();
  let data: unknown = null;
  try { data = text ? JSON.parse(text) : null; } catch { /* not JSON: a proxy page */ }
  if (!r.ok) throw (data as { error?: string } | null)?.error ?? (text.slice(0, 120) || r.statusText); // a string, like Tauri's rejections
  return data as T;
}

function webInvoke<T>(cmd: string, args?: unknown, opts?: { headers?: Record<string, string> }): Promise<T> {
  if (cmd in WEB_DEFAULTS) return Promise.resolve(WEB_DEFAULTS[cmd] as T);
  if (cmd === "open_url") return Promise.resolve(void window.open((args as { url: string }).url, "_blank", "noopener") as T);
  if (args instanceof Uint8Array) { const { "x-mime": mime, ...extra } = opts?.headers ?? {}; return post(cmd, args as BodyInit, mime ?? "application/octet-stream", extra); }
  return post(cmd, JSON.stringify(args ?? {}), "application/json");
}

// One shared events socket; listeners are per event name.
const listeners = new Map<string, Set<(e: { payload: any }) => void>>();
const status = new Set<(up: boolean) => void>();
let socket: WebSocket | null = null;
let retry: ReturnType<typeof setTimeout> | undefined;
let downTimer: ReturnType<typeof setTimeout> | undefined;
/** How long the socket may stay down before the banner shows, in ms. */
const DOWN_GRACE = 3000;

/** Calls `cb` with false when the events socket drops and true when it is back. Web only; returns the unsubscribe. */
export function watchOnline(cb: (up: boolean) => void) {
  status.add(cb);
  return () => void status.delete(cb);
}

function connect(attempt = 0, dropped = false) {
  const ws = (socket = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/api/events`));
  ws.onopen = () => {
    attempt = 0;
    clearTimeout(downTimer);
    downTimer = undefined;
    ws.send(document.visibilityState); // huddled skips Web Push while a page is on screen
    status.forEach((f) => f(true));
    // Events carry full snapshots, so a missed one is fixed by fetching the list again.
    if (dropped) fresh();
    if (dropped) webInvoke("get_sessions").then((p) => listeners.get("sessions")?.forEach((f) => f({ payload: p })), () => {});
  };
  ws.onmessage = (m) => {
    try {
      const { event, payload } = JSON.parse(m.data);
      listeners.get(event)?.forEach((f) => f({ payload }));
    } catch { /* malformed frame: ignore */ }
  };
  ws.onclose = () => {
    // A phone drops the socket whenever the PWA sleeps: only a drop that outlasts the grace shows the banner.
    downTimer ??= setTimeout(() => status.forEach((f) => f(false)), DOWN_GRACE);
    retry = setTimeout(() => connect(attempt + 1, true), backoff(attempt));
  };
}

/** huddled was reinstalled while this page stayed open: reload, or calls go out in the old shape (#173).
 *  Not while a field has focus (a reply would be lost): the next reconnect or return to the foreground checks again. */
function fresh() {
  const loaded = entry(document.head.outerHTML);
  // no-store: sw.js lets it through to the network instead of answering with the cached page.
  fetch("/", { cache: "no-store", credentials: "include" }).then((r) => (r.ok ? r.text() : "")).then((html) => {
    const now = entry(html);
    if (loaded && now && now !== loaded && !document.activeElement?.matches("input, textarea, [contenteditable]")) location.reload();
  }, () => {});
}

/** Back in the foreground or online again: retry now instead of waiting out a backoff grown while asleep. */
function wake() {
  if (!socket || socket.readyState < WebSocket.CLOSING || document.visibilityState !== "visible") return;
  clearTimeout(retry);
  connect(0, true);
}
if (web) {
  document.addEventListener("visibilitychange", wake);
  document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && fresh());
  window.addEventListener("online", wake);
}
// huddled mutes Web Push while a page is on screen; the 20 s repeat lets it notice a socket that died without closing.
const tellVisibility = () => void (socket?.readyState === WebSocket.OPEN && socket.send(document.visibilityState));
if (web) document.addEventListener("visibilitychange", tellVisibility), setInterval(() => document.visibilityState === "visible" && tellVisibility(), 20000);

function webListen<T>(event: string, cb: (e: { payload: T }) => void): Promise<() => void> {
  if (!socket) connect();
  const set = listeners.get(event) ?? listeners.set(event, new Set()).get(event)!;
  set.add(cb);
  return Promise.resolve(() => void set.delete(cb));
}

export const invoke: <T>(cmd: string, args?: unknown, opts?: { headers?: Record<string, string> }) => Promise<T> = web ? webInvoke : (tauriInvoke as any);
export const listen: <T>(event: string, cb: (e: { payload: T }) => void) => Promise<() => void> = web ? webListen : (tauriListen as any);
export const homeDir = (): Promise<string> => (web ? invoke<string>("home_dir") : tauriHomeDir());
