// The "For you" ticks as a message: alone (Verified) or in front of a reply (Send).
export const tickKey = (s: { id: string; todo: string[] }) => `${s.id}\n${s.todo.join("\n")}`;

export function verdict(items: string[], done: boolean[]) {
  const pick = (on: boolean) => items.filter((_, i) => !!done[i] === on).join(", ") || "none";
  return `verified: ${pick(true)}; not done: ${pick(false)}`;
}

// One slash in the first word: a pasted path (/home/…) is not a command.
export const isCommand = (text: string) => /^\/[^\s/]*(\s|$)/.test(text.trim());

/** What Send types: `line` (a verdict, or "" for none), an empty line, the text. A command goes alone. */
export const withTicks = (line: string, text: string) => (!line || isCommand(text) ? text : text.trim() ? `${line}\n\n${text}` : line);
