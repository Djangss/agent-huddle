// Pasted images are paths at the end of a draft: the agent reads the files itself. The reply field shows them as thumbnails instead.
const PIC = String.raw`/[^\s'"]*/agent-huddle/paste/paste-\d+-\d{9}\.(?:png|jpg|gif|webp)`;
const TAIL = new RegExp(`(?:^| )(${PIC}(?: ${PIC})*)$`);
const ONE = new RegExp(`^${PIC}$`);

export const isPic = (path: string) => ONE.test(path);

/** A draft as the words to edit and the images behind them. Only the one space `joined` puts between them goes, so a space being typed stays. */
export function split(draft: string): { text: string; pics: string[] } {
  const m = TAIL.exec(draft);
  return m ? { text: draft.slice(0, m.index), pics: m[1].split(" ") } : { text: draft, pics: [] };
}

export const joined = (text: string, pics: string[]) => [...(text ? [text] : []), ...pics].join(" ");
