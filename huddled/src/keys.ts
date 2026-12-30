// The shortcuts of App's key(). An action is named by its default key; `Keys` holds only the ones moved elsewhere.
export type Keys = Record<string, string>;

export const DEFAULTS = ["j", "k", "f", "s", "a", "d", "A", "r", "m", "t", "x", "b", "l", "z", "?", "Ctrl++", "Ctrl+-"];
/** They move, answer, type or leave, in every field and dialog: no action can take them. */
const FIXED = /^((Ctrl|Alt|Meta)\+)*(Escape|Enter|Tab| |Arrow\w+|[1-9])$/;
export const allowed = (key: string) => !!key && !FIXED.test(key);

type Press = Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey"> & { getModifierState?: (k: string) => boolean };
/** The key as it is stored ("m", "A", "F9", "Ctrl+j"), "" for a modifier alone or an accent that waits for its letter. */
export function pressed(e: Press): string {
  if (/^(Control|Shift|Alt|AltGraph|Meta|OS|Super|Hyper|Fn|CapsLock|NumLock|Compose|Dead|Process|Unidentified)$/.test(e.key)) return "";
  const alt = e.getModifierState?.("AltGraph"); // it types a character (Ctrl+Alt on Windows)
  return (alt ? "" : (e.ctrlKey ? "Ctrl+" : "") + (e.altKey ? "Alt+" : "") + (e.metaKey ? "Meta+" : "")) + e.key;
}

export const keyOf = (keys: Keys, action: string) => keys[action] ?? action;

/** The action a pressed key stands for, as its default key; "" for a default that has moved; any other key as it is. */
export function action(keys: Keys, key: string): string {
  const own = Object.keys(keys).find((a) => keys[a] === key);
  if (own) return own;
  if (key === "Ctrl+=") return action(keys, "Ctrl++"); // the same key, without Shift
  return key in keys ? "" : key;
}

/** `key` for this action. An action that had it takes this one's old key: `swapped`. */
export function assign(keys: Keys, act: string, key: string): { keys: Keys; swapped: string | null } {
  const swapped = DEFAULTS.find((a) => a !== act && keyOf(keys, a) === key) ?? null;
  const all: Keys = { ...keys, [act]: key, ...(swapped ? { [swapped]: keyOf(keys, act) } : {}) };
  return { keys: Object.fromEntries(Object.entries(all).filter(([a, k]) => a !== k)), swapped };
}

/** The stored text; whatever is malformed or unknown is left out. */
export function parseKeys(raw: string | null): Keys {
  let d: unknown = null;
  try { d = JSON.parse(raw ?? "null"); } catch { /* not ours */ }
  return Object.fromEntries(Object.entries(d ?? {}).filter(([a, k]) => DEFAULTS.includes(a) && typeof k === "string" && k !== a && allowed(k)));
}
