// Every agent gets a small friendly first name, stable for its session id (the same id always gives the same name),
// shown before the project and task, which stay visible.
export const NAMES = [
  "Mochi", "Pip", "Tofu", "Bean", "Kiwi", "Momo", "Noodle", "Puff", "Juno", "Pebble", "Nimbus", "Biscuit",
  "Olive", "Pickle", "Dot", "Sprout", "Bubbles", "Toffee", "Waffle", "Poppy", "Nugget", "Pudding", "Maple", "Clover",
  "Peanut", "Sushi", "Taco", "Ziggy", "Boba", "Muffin", "Cookie", "Gizmo", "Pixel", "Sunny", "Tater", "Wasabi",
  "Bloop", "Dumpling", "Fizz", "Jelly", "Lumi", "Marbles", "Nori", "Pongo", "Quill", "Remy", "Sesame", "Yuzu",
];

/** FNV-1a over the id, then a pick from NAMES. */
export function nick(id: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 0x01000193) >>> 0;
  return NAMES[h % NAMES.length];
}
