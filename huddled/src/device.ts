// Settings of this browser only (the web page's Settings), kept in localStorage. huddled learns `push` with the subscription.
export type Device = { text: number; accent: string; push: string[] };

/** What a device can be told, as huddled names it (`push::KINDS`). */
export const KINDS: [string, string][] = [["perm", "Permissions and plans"], ["question", "Questions and to-dos"], ["error", "Errors and limits"], ["pr", "CI and PR reviews"], ["done", "Agent finished"]];

/** The stored text, or the defaults for whatever is missing or malformed. `accent` "" = the PC's. */
export function parseDevice(raw: string | null): Device {
  let d: Partial<Device> | null = null;
  try { d = JSON.parse(raw ?? "null"); } catch { /* not ours */ }
  return {
    text: typeof d?.text === "number" ? Math.min(150, Math.max(85, d.text)) : 100,
    accent: /^#[0-9a-f]{6}$/i.test(d?.accent ?? "") ? d!.accent! : "",
    push: Array.isArray(d?.push) ? d.push.filter((k) => KINDS.some((x) => x[0] === k)) : ["perm", "question", "error", "pr"],
  };
}

export const device = parseDevice((() => { try { return localStorage.getItem("device"); } catch { return null; } })());

let pc = "";
/** Puts the accent and text size on the page; `accent` is the PC's, when it just came in. */
export function paint(accent?: string) {
  if (accent) pc = accent;
  const st = document.documentElement.style;
  st.setProperty("--lime", device.accent || pc);
  st.setProperty("-webkit-text-size-adjust", device.text === 100 ? "" : `${device.text}%`);
  return device.accent || pc;
}

export function setDevice(p: Partial<Device>) {
  Object.assign(device, p);
  try { localStorage.setItem("device", JSON.stringify(device)); } catch {}
  return paint();
}
