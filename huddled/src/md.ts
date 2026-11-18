// Tiny markdown subset for agent text: **bold**, *italic*, `code`, fenced code, # headings, "- " / "* " / "1. " lists,
// | tables |, paragraphs. Everything is escaped first, so the output only ever contains the tags built here.
const ENT: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
// \u0000 and \u0001 are internal markers (code spans, sub-items): never taken from the text.
const esc = (t: string) => t.replace(/[\u0000\u0001]/g, "").replace(/[&<>"']/g, (c) => ENT[c]);

// Code spans are set aside first, so **bold `with code` inside** still bolds and stars inside code stay literal.
const inline = (t: string) => {
  const codes: string[] = [];
  const s = t.replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(c) - 1}\u0000`);
  return s
    .replace(/\*\*(.+?)\*\*/g, "<b>$1</b>")
    .replace(/(^|[^\w*])\*(\S[^*]*?)\*(?!\w)/g, "$1<i>$2</i>")
    .replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${codes[+i]}</code>`);
};

const cells = (row: string) => row.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
const isRule = (row: string) => /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(row);

function render(text: string): string {
  const out: string[] = [];
  let para: string[] = [];
  let list: string[] = [];
  let ordered = false;
  let table: string[] = [];
  let code: string[] | null = null;
  const flush = () => {
    if (para.length) out.push(`<p>${inline(para.join("<br>"))}</p>`);
    if (list.length) {
      const tag = ordered ? "ol" : "ul";
      out.push(`<${tag}>${list.map((l) => (l.startsWith("\u0001") ? `<li class="sub">${inline(l.slice(1))}</li>` : `<li>${inline(l)}</li>`)).join("")}</${tag}>`);
    }
    if (table.length) {
      // header row only when the second row is a |---| rule
      const head = table.length > 1 && isRule(table[1]);
      const rows = table.filter((_, i) => !(head && i === 1)).map(cells);
      const tr = (r: string[], t: string) => `<tr>${r.map((c) => `<${t}>${inline(c)}</${t}>`).join("")}</tr>`;
      out.push(`<table>${rows.map((r, i) => tr(r, head && i === 0 ? "th" : "td")).join("")}</table>`);
    }
    para = [];
    list = [];
    table = [];
  };
  for (const line of esc(text).split("\n")) {
    const item = line.match(/^(\s*)(?:[-*]|(\d+)[.)])\s+(.*)$/);
    if (line.trimStart().startsWith("```")) {
      if (code) (out.push(`<pre><code>${code.join("\n")}</code></pre>`), (code = null));
      else (flush(), (code = []));
    } else if (code) code.push(line);
    else if (!line.trim()) flush();
    else if (/^\s*\|/.test(line)) ((para.length || list.length) && flush(), table.push(line));
    else if (/^\s*#{1,6}\s/.test(line)) (flush(), out.push(`<p><b>${inline(line.replace(/^\s*#+\s*/, ""))}</b></p>`));
    else if (item) {
      const sub = list.length > 0 && item[1].length >= 2; // indented under a previous item
      if (para.length || table.length || (list.length && !sub && ordered !== !!item[2])) flush();
      if (!sub) ordered = !!item[2];
      list.push((sub ? "\u0001" : "") + item[3]);
    } else ((list.length || table.length) && flush(), para.push(line));
  }
  if (code) out.push(`<pre><code>${code.join("\n")}</code></pre>`); // unterminated fence while streaming
  flush();
  return out.join("");
}

// Sessions arrive as new objects on every hook event; the same reply text is not re-parsed.
export const MD_CACHE_MAX = 64;
const cache = new Map<string, string>();
export const mdCacheSize = () => cache.size;
export function md(text: string): string {
  let h = cache.get(text);
  if (h === undefined) {
    h = render(text);
    cache.set(text, h);
    if (cache.size > MD_CACHE_MAX) cache.delete(cache.keys().next().value!);
  }
  return h;
}

/** One-line text (subtitles, previews): markdown markers removed, nothing rendered. */
export const plain = (t: string) =>
  t.replace(/\*\*([^*]+)\*\*/g, "$1").replace(/(^|[^\w*])\*(\S[^*]*?)\*(?!\w)/g, "$1$2").replace(/`([^`]+)`/g, "$1").replace(/^\s*(#{1,6}|[-*]|\d+[.)])\s+/, "");
