// Every agent gets a small friendly first name, stable for its session id (the same id always gives the same name),
// shown before the project and task, which stay visible.
export const NAMES = [
  "Mochi", "Pip", "Tofu", "Bean", "Kiwi", "Momo", "Noodle", "Puff", "Juno", "Pebble", "Nimbus", "Biscuit",
  "Olive", "Pickle", "Dot", "Sprout", "Bubbles", "Toffee", "Waffle", "Poppy", "Nugget", "Pudding", "Maple", "Clover",
  "Peanut", "Sushi", "Taco", "Ziggy", "Boba", "Muffin", "Cookie", "Gizmo", "Pixel", "Sunny", "Tater", "Wasabi",
  "Bloop", "Dumpling", "Fizz", "Jelly", "Lumi", "Marbles", "Nori", "Pongo", "Quill", "Remy", "Sesame", "Yuzu",
];

/** FNV-1a over the id. */
function hash(id: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 0x01000193) >>> 0;
  return h;
}

type Identity = { id: string; mascot_id?: string };
export const mascotId = (s: Identity) => s.mascot_id ?? s.id;
export const nick = (s: Identity | string): string => NAMES[hash(typeof s === "string" ? s : mascotId(s)) % NAMES.length];

/** Fixed temperament of an agent: tempo 0.85-1.15 and movement size 0.8-1.2. */
export function character(id: string): { tempo: number; amp: number } {
  const h = hash(id);
  return { tempo: 0.85 + ((h & 0xffff) / 0xffff) * 0.3, amp: 0.8 + ((h >>> 16) / 0xffff) * 0.4 };
}
