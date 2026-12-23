/** A recording for the Reply fields of session `id` (its card and its open view show the same one): the draft before and after the cursor, the words heard so far, and the field that opened it (`by`). */
export type Mic = { id: string; seq: number; pre: string; post: string; text: string; by: symbol; ending: boolean };

/** The draft with the words in it, cut where the cursor goes: after them. Spaces go in where they lack. */
export function spliced(m: Pick<Mic, "pre" | "post" | "text">): [string, string] {
  if (!m.text) return [m.pre, m.post];
  return [m.pre + (m.pre && !/\s$/.test(m.pre) ? " " : "") + m.text, (m.post && !/^\s/.test(m.post) ? " " : "") + m.post];
}
