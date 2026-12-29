/** A recording for the Reply fields of session `id` (its card and its open view show the same one), or with `id` "" and `put` for a field with no session yet: the draft before and after the cursor, the words heard so far, and the field that opened it (`by`). */
export type Mic = { id: string; seq: number; pre: string; post: string; text: string; by: symbol; ending: boolean; put?: (text: string) => void };

/** The draft with the words in it, cut where the cursor goes: after them. Spaces go in where they lack. */
export function spliced(m: Pick<Mic, "pre" | "post" | "text">): [string, string] {
  if (!m.text) return [m.pre, m.post];
  return [m.pre + (m.pre && !/\s$/.test(m.pre) ? " " : "") + m.text, (m.post && !/^\s/.test(m.post) ? " " : "") + m.post];
}

/** What a stopped recording leaves: Claude's final text (`got`), or else the words `heard` on screen; and what to tell when something went wrong (then Enter does not send). */
export const lastWords = (heard: string, got: string, note: string | null): [string, string | null] =>
  [got || heard, note ?? (got ? null : heard ? "Claude did not send the final text: the last words may be missing" : "Nothing heard: is the right microphone on?")];
