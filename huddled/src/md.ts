// Tiny markdown subset for agent text: **bold**, *italic*, `code`, HTTP(S) links (bare or [label](url)), fenced code, # headings, "- " / "* " / "1. " lists,
// | tables |, paragraphs. Everything is escaped first, so the output only ever contains the tags built here.
import { esc, FIXED, paint } from "./code.ts";

// Code spans are set aside first, so **bold `with code` inside** still bolds and stars inside code stay literal.
const inline = (t: string) => {
  const codes: string[] = [];
  const s = t.replace(/`([^`]+)`/g, (_, c) => `\u0000${codes.push(c) - 1}\u0000`);
  // Links next, so stars or underscores in a URL stay literal. The text is escaped: a URL ends at an entity of < > " '.
  const as: string[] = [];
  const a = (url: string, label: string) => `\u0002${as.push(`<a class="link" href="${url}" title="${url}" target="_blank" rel="noopener noreferrer">${label}</a>`) - 1}\u0002`;
  return s
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s<>()]+)\)/g, (_, l, u) => a(u, l))
    .replace(/https?:\/\/(?:(?!&(?:lt|gt|quot|#39);)[^\s<>()\u0000\u0002])*(?:(?!&(?:lt|gt|quot|#39);)[^\s<>().,;:!?*\u0000\u0002])/g, (u) => a(u, u))
    .replace(/\*\*(.+?)\*\*/g, "<b>$1</b>")
    .replace(/(^|[^\w*])\*(\S[^*]*?)\*(?!\w)/g, "$1<i>$2</i>")
    .replace(/\u0000(\d+)\u0000/g, (_, i) => `<code${isPath(codes[+i]) ? ' class="path"' : ""}>${codes[+i]}</code>`)
    .replace(/\u0002(\d+)\u0002/g, (_, i) => as[+i]);
};

/** A click on a link in agent text: the browser on the desktop (the widget would navigate itself), a new tab on the web. */
export function openLink(e: MouseEvent, open: (url: string) => void) {
  const a = (e.target as Element | null)?.closest?.<HTMLAnchorElement>("a.link");
  if (!a) return;
  e.preventDefault();
  e.stopPropagation();
  open(a.href);
}

/** A code span that names a file: a path with a `/`, or `name.ext`; `:line` allowed. The phone opens it on tap. */
export const isPath = (c: string) => /^[\w.~@+-]*\/?([\w.@+-]+\/)*[\w@+-][\w.@+-]*(:\d+){0,2}$/.test(c) && (c.includes("/") || /\.[a-z][a-z0-9]{0,4}(:\d+){0,2}$/i.test(c)) && !c.endsWith("/");

/** Web: tapping a file path in a message opens it in the reader (relative to the session's folder). */
export function openPath(e: MouseEvent, read: (id: string, path: string) => void) {
  const c = (e.target as Element | null)?.closest?.("code.path");
  const id = c?.closest<HTMLElement>("[data-session]")?.dataset.session;
  if (!c || !id) return;
  e.stopPropagation();
  read(id, (c.textContent ?? "").replace(/(:\d+){1,2}$/, ""));
}

/** The reader shows files up to this size; a bigger one is only downloaded. */
export const READ_MAX = 1 << 20;
/** A file's bytes as text, null when it is not UTF-8 text. */
export function readable(b: Uint8Array): string | null {
  if (b.includes(0)) return null;
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(b);
  } catch {
    return null;
  }
}

// Code blocks get a copy button (Heroicons square-2-stack); App routes its click to copyCode.
const COPY = `<button class="copy" title="Copy" aria-label="Copy"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M16.5 8.25V6a2.25 2.25 0 0 0-2.25-2.25H6A2.25 2.25 0 0 0 3.75 6v8.25A2.25 2.25 0 0 0 6 16.5h2.25m8.25-8.25H18a2.25 2.25 0 0 1 2.25 2.25V18A2.25 2.25 0 0 1 18 20.25h-7.5A2.25 2.25 0 0 1 8.25 18v-1.5m8.25-8.25h-6a2.25 2.25 0 0 0-2.25 2.25v6"/></svg></button>`;
// One-line blocks also get Run (Heroicons command-line: typed, not run) and Play (runs it): a newline typed into a shell would execute, so never for more.
const RUN = `<button class="run" title="Open in a terminal, typed but not run" aria-label="Open in a terminal"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="m6.75 7.5 3 2.25-3 2.25m4.5 0h3m-9 8.25h13.5A2.25 2.25 0 0 0 21 18V6a2.25 2.25 0 0 0-2.25-2.25H5.25A2.25 2.25 0 0 0 3 6v12a2.25 2.25 0 0 0 2.25 2.25Z"/></svg></button>`;
const PLAY = `<button class="run go" title="Run it in a terminal" aria-label="Run in a terminal"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M5.25 5.653c0-.856.917-1.398 1.667-.986l11.54 6.347a1.125 1.125 0 0 1 0 1.972l-11.54 6.347a1.125 1.125 0 0 1-1.667-.986V5.653Z"/></svg></button>`;
// A tagged block is colored and wraps; an untagged one keeps its columns (diagrams, output). The label sits outside <pre>: Copy and Run read its text.
// A block over FOLD lines opens cut to 15 (app.css), with a button to show the rest.
const FOLD = 20;
const pre = (code: string[], lang: string) => `<div class="code${FIXED.has(lang) ? "" : " wrap"}${code.length > FOLD ? " cut" : ""}">${!FIXED.has(lang) && code.length > 1 ? `<span class="lang">${lang}</span>` : ""}${code.length === 1 && code[0].trim() ? PLAY + RUN : ""}${COPY}<pre><code>${paint(code.join("\n"), lang)}</code></pre>${code.length > FOLD ? `<button class="fold" data-lines="${code.length}" aria-expanded="false">Show all ${code.length} lines</button>` : ""}</div>`;

/** A command as typed in a shell: without the `! ` (Claude Code's shell escape) or `$ ` prompt sign in front. */
export const shellCmd = (t: string) => t.trim().replace(/^[!$]\s+/, "");

/** Document click (capture): a code block's copy button copies its text, Run hands the command to `run`;
 *  Play (`go`) also runs it; the fold button of a long block opens or cuts it. Either way the click goes no further (no card opens). */
export function copyCode(e: MouseEvent, run?: (cmd: string, block: Element, go: boolean) => void) {
  const b = (e.target as Element | null)?.closest?.(".code > button");
  if (!b) return;
  e.stopPropagation();
  e.preventDefault();
  if (b.classList.contains("fold")) {
    const cut = b.parentElement!.classList.toggle("cut");
    b.setAttribute("aria-expanded", String(!cut));
    b.textContent = cut ? `Show all ${b.getAttribute("data-lines")} lines` : "Show less";
    return;
  }
  const text = b.parentElement?.querySelector("pre")?.textContent ?? "";
  if (b.classList.contains("run")) return run?.(shellCmd(text), b, b.classList.contains("go"));
  navigator.clipboard.writeText(text).then(
    () => (b.classList.add("done"), setTimeout(() => b.classList.remove("done"), 1200)),
    () => b.setAttribute("title", "Copy failed"),
  );
}

const cells = (row: string) => row.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
const isRule = (row: string) => /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(row);

function render(text: string): string {
  const out: string[] = [];
  let para: string[] = [];
  let list: string[] = [];
  let ordered = false;
  let first = 1; // number of the list's first item: a blank line or a code block between items splits the list
  let table: string[] = [];
  let code: string[] | null = null; // raw lines: paint() escapes them
  let lang = "";
  const flush = () => {
    if (para.length) out.push(`<p>${inline(para.join("<br>"))}</p>`);
    if (list.length) {
      const tag = ordered ? "ol" : "ul";
      out.push(`<${tag}${ordered && first !== 1 ? ` start="${first}"` : ""}>${list.map((l) => (l.startsWith("\u0001") ? `<li class="sub">${inline(l.slice(1))}</li>` : `<li>${inline(l)}</li>`)).join("")}</${tag}>`);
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
  for (const raw of text.split("\n")) {
    const line = esc(raw);
    const item = line.match(/^(\s*)(?:[-*]|(\d+)[.)])\s+(.*)$/);
    if (line.trimStart().startsWith("```")) {
      if (code) (out.push(pre(code, lang)), (code = null));
      else (flush(), (code = []), (lang = raw.match(/^\s*`{3,}\s*([\w+#-]*)/)?.[1].toLowerCase() ?? ""));
    } else if (code) code.push(raw);
    else if (!line.trim()) flush();
    else if (/^\s*\|/.test(line)) ((para.length || list.length) && flush(), table.push(line));
    else if (/^\s*#{1,6}\s/.test(line)) (flush(), out.push(`<p><b>${inline(line.replace(/^\s*#+\s*/, ""))}</b></p>`));
    else if (item) {
      const sub = list.length > 0 && item[1].length >= 2; // indented under a previous item
      if (para.length || table.length || (list.length && !sub && ordered !== !!item[2])) flush();
      if (!sub) ordered = !!item[2];
      if (!list.length) first = +(item[2] ?? 1);
      list.push((sub ? "\u0001" : "") + item[3]);
    } else ((list.length || table.length) && flush(), para.push(line));
  }
  if (code) out.push(pre(code, lang)); // unterminated fence while streaming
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

/** Text split into plain parts and HTTP(S) links (bare, or markdown `[label](url)`), for one-line items like todos.
 *  A bare link leaves trailing punctuation as text. */
export function links(t: string): { text: string; url?: string }[] {
  const out: { text: string; url?: string }[] = [];
  let at = 0;
  for (const m of t.matchAll(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|https?:\/\/[^\s<>()]*[^\s<>().,;:!?'"]/g)) {
    if (m.index > at) out.push({ text: t.slice(at, m.index) });
    out.push(m[2] ? { text: m[1], url: m[2] } : { text: m[0], url: m[0] });
    at = m.index + m[0].length;
  }
  if (at < t.length) out.push({ text: t.slice(at) });
  return out;
}
