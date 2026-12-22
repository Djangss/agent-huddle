// Colors for commands and short code. paint() takes raw text and returns escaped HTML: the same text, with <span class="t-…"> around tokens (app.css).
// shortcut: a small tokenizer, wrong colors on unusual syntax; use a highlighting library if whole files or diffs get colored.
const ENT: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
// \u0000, \u0001 and \u0002 are internal markers of md.ts (code spans, sub-items, links): never taken from the text.
export const esc = (t: string) => t.replace(/[\u0000-\u0002]/g, "").replace(/[&<>"']/g, (c) => ENT[c]);

const MAX = 20_000; // characters; a longer block stays plain
const SHELL = new Set(["bash", "sh", "shell", "zsh", "fish"]);
const HASH = new Set(["python", "py", "yaml", "yml", "toml", "ruby", "rb", "makefile", "make", "dockerfile", "ini", "conf"]);
/** Tags of text whose columns matter: not wrapped, like an untagged block (only a diff gets colors). */
export const FIXED = new Set(["", "text", "txt", "plaintext", "plain", "console", "output", "diff", "patch", "mermaid"]);

const span = (kind: string, t: string) => (t ? `<span class="t-${kind}">${esc(t)}</span>` : "");
const VAR = /\$\{[^}\n]*\}?|\$(?:\w+|[@#?$!*-])/g;

/** Double-quoted text: a string, its variables apart. */
function quoted(t: string): string {
  let out = "", at = 0;
  for (const m of t.matchAll(VAR)) {
    out += span("str", t.slice(at, m.index)) + span("var", m[0]);
    at = m.index + m[0].length;
  }
  return out + span("str", t.slice(at));
}

// Words after which a command still follows, and shell words after which none does.
const LEADS = new Set(["sudo", "env", "exec", "command", "nohup", "time", "xargs", "if", "then", "else", "elif", "do", "while", "until", "!", "{"]);
// Tools whose first plain word is a subcommand (`git push`); gh and the like take two (`gh pr create`).
const SUBS: Record<string, number> = { git: 1, gh: 2, npm: 1, pnpm: 1, yarn: 1, bun: 1, npx: 1, cargo: 1, make: 1, go: 1, uv: 1, pip: 1, docker: 1, podman: 1, kubectl: 1, helm: 1, terraform: 1, aws: 2, gcloud: 2, systemctl: 1, brew: 1, apt: 1, pacman: 1, claude: 1, codex: 1, graphify: 1 };
/** An argument: a URL or path, a number, or plain. */
const arg = (t: string) => (/^~|\/|^\.{1,2}$|\w\.[a-z][a-z0-9]{0,4}$/i.test(t) ? span("path", t) : /^\d+(\.\d+)?$/.test(t) ? span("num", t) : esc(t));
const SH = new RegExp(
  [
    /(?<ws>(?:\\\n|[ \t\r])+)/,
    /(?<here><<-?[ \t]*(["']?)(?<end>\w+)\2)/,
    /(?<redir>&>>?|\d*(?:<<<|>>|>\||[<>])(?:&[\d-]+)?)/,
    /(?<open>\$?\()/,
    /(?<op>&&|\|[|&]?|;+|&|\n)/,
    /(?<str>"(?:\\[\s\S]|[^"\\])*"?|\$?'[^']*'?)/,
    /(?<var>\$\{[^}\n]*\}?|\$(?:\w+|[@#?$!*-]))/,
    /(?<word>(?:\\[\s\S]|[^\s;&|<>()"'`$\\])+)/,
    /[\s\S]/,
  ].map((r) => r.source).join("|"),
  "y",
);

function shell(t: string): string {
  let out = "";
  let cmd = true; // the next word is a command name
  let start = true; // at the start of a word
  let subs = 0; // subcommand words still to come
  let tick = false; // inside `…`
  let end = ""; // heredoc delimiter: its body starts on the next line
  const outer: boolean[] = []; // `cmd` outside each open parenthesis
  for (let i = 0; i < t.length; ) {
    if (start && t[i] === "#") {
      const nl = t.indexOf("\n", i);
      const stop = nl < 0 ? t.length : nl;
      out += span("com", t.slice(i, stop));
      i = stop;
      start = false;
      continue;
    }
    SH.lastIndex = i;
    const m = SH.exec(t)!;
    const g = m.groups!;
    const x = m[0];
    i += x.length;
    if (g.ws) (out += esc(x)), (start = true);
    else if (g.here) (out += span("op", x)), (end = g.end), (start = false);
    else if (g.redir) {
      out += span("op", x);
      start = false;
    } else if (g.open) {
      out += span("op", x);
      outer.push(g.open === "$(" && cmd && !start);
      cmd = start = true;
    } else if (x === ")") {
      out += span("op", x);
      subs = 0;
      cmd = outer.pop() ?? true; // no open one: a `case` pattern, its command follows
      start = false;
    } else if (g.op) {
      out += x === "\n" ? x : span("op", x);
      subs = 0;
      cmd = start = true;
      if (x === "\n" && end) {
        const body = t.slice(i).match(new RegExp(`^[\\t ]*${end}$`, "m"));
        const stop = body ? i + body.index! + body[0].length : t.length;
        out += span("str", t.slice(i, stop));
        i = stop;
        end = "";
      }
    } else if (x === "`") {
      out += span("op", x);
      subs = 0;
      cmd = start = tick = !tick;
    } else if (g.str) {
      out += x[0] === '"' ? quoted(x) : span("str", x);
      if (start) cmd = false;
      start = false;
    } else if (g.var) {
      out += span("var", x);
      if (start) cmd = false;
      start = false;
    } else if (g.word) {
      const set = start && cmd && x.match(/^\w+\+?=/);
      const flag = start && x.match(/^--?[A-Za-z0-9][\w-]*/);
      if (set) out += span("var", set[0].slice(0, -1)) + "=" + arg(x.slice(set[0].length)); // VAR=value: the command is still to come
      else if (flag) out += span("flag", flag[0]) + (x[flag[0].length] === "=" ? "=" + arg(x.slice(flag[0].length + 1)) : esc(x.slice(flag[0].length)));
      else if (start && cmd) (out += span("cmd", x)), (cmd = LEADS.has(x)), (subs = Object.hasOwn(SUBS, x) ? SUBS[x] : 0);
      else if (start && subs && /^[a-z][\w:-]*$/.test(x)) (out += span("sub", x)), subs--;
      else (out += arg(x)), (subs = x.includes("/") ? subs : 0); // `git -C ../a status`
      start = false;
    } else (out += esc(x)), (start = false); // a lone `$` (prompt sign) or `\`
  }
  return out;
}

const NUM = /(?<num>\b\d[\d_]*(?:\.\d+)?\b)/;
const DQ = /"(?:\\.|[^"\\\n])*"/;
const lang = (...rs: RegExp[]) => new RegExp(rs.map((r) => r.source).join("|"), rs.some((r) => r.flags.includes("i")) ? "gi" : "g");
const SQL = lang(
  /(?<com>--[^\n]*|\/\*[\s\S]*?(?:\*\/|$))/,
  /(?<str>'[^']*'?)/,
  /(?<cmd>\b(?:select|from|where|and|or|not|in|is|null|as|on|join|left|right|inner|outer|full|cross|group|order|by|having|limit|offset|union|all|distinct|insert|into|values|update|set|delete|create|alter|drop|table|view|index|unique|primary|foreign|key|references|constraint|default|if|exists|add|column|case|when|then|else|end|with|returning|begin|commit|rollback|like|ilike|between|asc|desc|policy|grant|revoke|to|using|function|trigger|returns|language|replace|true|false)\b)/i,
  /(?<skip>[A-Za-z_]\w*)/,
  NUM,
);
const JSON_ = lang(/(?<flag>"(?:\\.|[^"\\\n])*"(?=\s*:))/, new RegExp(`(?<str>${DQ.source})`), /(?<cmd>\b(?:true|false|null)\b)/, /(?<com>\/\/[^\n]*)/, NUM);
// Other languages. Words come first, so an apostrophe in one ("don't") opens no string; a string must close on its line.
const WORD = /(?<skip>https?:\/\/\S*|[A-Za-z_]\w*(?:'(?:t|s|re|ll|ve|m)\b)?)/;
const STR = new RegExp(`(?<str>${DQ.source}|'(?:\\\\.|[^'\\\\\\n])*'|\`[^\`]*\`)`);
const HASHED = lang(WORD, /(?<com>#[^\n]*)/, STR, NUM);
const SLASHED = lang(WORD, /(?<com>\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))/, STR, NUM);
const RUST = lang(WORD, /(?<com>\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))/, new RegExp(`(?<str>${DQ.source})`), NUM); // no '…': lifetimes

// A file header is `---` followed by `+++`: alone, `--- x` is a removed line that starts with `-- `.
const DIFF = /(?<com>^--- .*\n\+\+\+ .*$|^(?:diff|index) .*$)|(?<flag>^@@.*$)|(?<add>^\+.*$)|(?<del>^-.*$)/gm;

function tokens(t: string, re: RegExp): string {
  let out = "", at = 0;
  for (const m of t.matchAll(re)) {
    const kind = Object.entries(m.groups!).find(([, v]) => v !== undefined)?.[0];
    out += esc(t.slice(at, m.index)) + (kind && kind !== "skip" ? span(kind, m[0]) : esc(m[0]));
    at = m.index + m[0].length;
  }
  return out + esc(t.slice(at));
}

/** Escaped HTML of `text`, colored for a fence's language tag. */
export function paint(text: string, tag: string): string {
  const l = tag.toLowerCase();
  if (text.length <= MAX && (l === "diff" || l === "patch")) return tokens(text, DIFF);
  if (text.length > MAX || FIXED.has(l) || l === "markdown" || l === "md") return esc(text);
  if (SHELL.has(l)) return shell(text);
  if (l.endsWith("sql")) return tokens(text, SQL);
  if (l.startsWith("json")) return tokens(text, JSON_);
  if (l === "rust" || l === "rs") return tokens(text, RUST);
  return tokens(text, HASH.has(l) ? HASHED : SLASHED);
}

/** `paint(text, "bash")` with each of `risks` in red, up to the end of its last word (`rm -r` takes `rm -rf`).
 *  Matches like the reducer: any case, any whitespace. */
export function paintRisky(text: string, risks: string[]): string {
  const html = paint(text, "bash");
  if (!risks.length) return html;
  const alt = risks.map((r) => r.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/ /g, "\\s+")).join("|");
  const red: boolean[] = [];
  for (const m of text.replace(/[\u0000-\u0002]/g, "").matchAll(new RegExp(`(?:${alt})[^\\s;&|<>()'"\`]*`, "gi")))
    for (let i = m.index; i < m.index + m[0].length; i++) red[i] = true;
  // A match can start in one token and end in another: each piece of text between tags gets its own mark.
  let at = 0;
  return html.replace(/<[^>]*>|[^<]+/g, (part) => {
    if (part[0] === "<") return part;
    let out = "";
    let on = false;
    for (const c of part.match(/&#?\w+;|[^]/g)!) {
      if (!!red[at++] !== on) out += (on = !on) ? '<mark class="t-risk">' : "</mark>";
      out += c;
    }
    return on ? out + "</mark>" : out;
  });
}
