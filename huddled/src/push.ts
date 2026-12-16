// Web Push (#128): this device's subscription, kept by huddled, which pushes each new need while no page is on screen.
// iOS: only in the PWA added to the Home Screen (16.4+); Safari tabs have no PushManager, so the menu hides the switch.
import { device } from "./device";
import { invoke } from "./transport";

export const pushable = typeof window !== "undefined" && "PushManager" in window && "serviceWorker" in navigator && "Notification" in window;

export const b64url = (b: ArrayBuffer | Uint8Array) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const bytes = (s: string) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

const current = async () => (await navigator.serviceWorker.ready).pushManager.getSubscription();

export const pushOn = async () => pushable && Notification.permission === "granted" && !!(await current());

const keep = (s: PushSubscription) => {
  const { endpoint, keys } = s.toJSON();
  return invoke("push_subscribe", { endpoint, keys, kinds: device.push });
};

/** Turn notifications on or off for this device; answers the new state. Call it from the tap itself: iOS asks only then. */
export async function setPush(on: boolean): Promise<boolean> {
  if (!on) {
    const s = await current();
    if (s) await Promise.all([invoke("push_unsubscribe", { endpoint: s.endpoint }).catch(() => {}), s.unsubscribe()]);
    return false;
  }
  if ((await Notification.requestPermission()) !== "granted") throw "Notifications are blocked: allow them for Agent Huddle in the phone's settings";
  const [reg, key] = await Promise.all([navigator.serviceWorker.ready, invoke<string>("push_key")]);
  let s = await reg.pushManager.getSubscription();
  // Made for another key (huddled's push.json was reset): the push service would refuse our pushes.
  const k = s?.options.applicationServerKey;
  if (s && (!k || b64url(k) !== key)) (await s.unsubscribe(), (s = null));
  s ??= await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes(key) });
  await keep(s);
  return true;
}

/** The kinds changed: tell huddled, when this device is subscribed. */
export const resendPush = async () => { const s = (await pushOn()) && (await current()); if (s) await keep(s); };

/** At start: hand huddled this device's subscription again, in case its list was lost. Silent. */
export const syncPush = () => void resendPush().catch(() => {});
