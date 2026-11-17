// Tiny markdown subset for replies: **bold**, `code`, fenced code, "- " lists, paragraphs.
// Everything is escaped first, so the output only ever contains the tags built here.
const ENT: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const esc = (t: string) => t.replace(/[&<>"']/g, (c) => ENT[c]);

const inline = (t: string) =>
  t
    .split(/(`[^`]+`)/)
    .map((p, i) => (i % 2 ? `<code>${p.slice(1, -1)}</code>` : p.replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")))
    .join("");

export function md(text: string): string {
  const out: string[] = [];
  let para: string[] = [];
  let list: string[] = [];
  let code: string[] | null = null;
  const flush = () => {
    if (para.length) out.push(`<p>${inline(para.join("<br>"))}</p>`);
    if (list.length) out.push(`<ul>${list.map((l) => `<li>${inline(l)}</li>`).join("")}</ul>`);
    para = [];
    list = [];
  };
  for (const line of esc(text).split("\n")) {
    if (line.trimStart().startsWith("```")) {
      if (code) (out.push(`<pre><code>${code.join("\n")}</code></pre>`), (code = null));
      else (flush(), (code = []));
    } else if (code) code.push(line);
    else if (!line.trim()) flush();
    else if (/^\s*- /.test(line)) (para.length && flush(), list.push(line.replace(/^\s*- /, "")));
    else (list.length && flush(), para.push(line));
  }
  if (code) out.push(`<pre><code>${code.join("\n")}</code></pre>`); // unterminated fence while streaming
  flush();
  return out.join("");
}
