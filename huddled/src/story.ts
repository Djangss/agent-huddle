import type { Act, Session, Sub, Turn } from "./types";

// The story of a session, told by fixed rules from its tool calls: nothing here guesses a reason.
export type Kind = "looked" | "changed" | "ran" | "asked" | "checked" | "decided" | "delivered" | "github";
export type Stage = "issue" | "plan" | "code" | "tests" | "pr" | "ci" | "merge";
export interface Ev { kind: Kind; word: string; text: string; tone: "" | "good" | "bad" | "you" | "live"; acts: Act[]; stage: Stage | null }
export interface Step { key: Stage; name: string; state: "done" | "now" | "bad" | "old" | "next"; title: string }

const NOISE = /^(TodoWrite|Task(Create|Update|List|Get|Output|Stop)|ToolSearch|EnterPlanMode|ScheduleWakeup)$/;
const LOOK = /^(Read|Grep|Glob|LS|WebFetch|WebSearch|NotebookRead|Skill|ReadMcpResourceTool)$/;
const EDIT = /^(Edit|MultiEdit|Write|NotebookEdit)$/;
const LOOK_CMD = /^(cd \S+ ?(&&|;) ?)?(rtk )?(cat|ls|head|tail|grep|rg|sed -n|find|wc|stat|file|tree|pwd|which|git (status|log|diff|show|branch|blame)|gh (pr|issue|run|repo) (view|list|status|checks|diff))\b/;
const SHIP = /\bgit (commit|push)\b|\bgh pr (create|merge)\b/;

/** What a call counts as; a command that tests and then pushes is both. */
export function kinds(a: Act): Kind[] {
  if (NOISE.test(a.tool)) return [];
  if (a.tool === "PR") return ["github"];
  if (a.tool === "ExitPlanMode" || a.tool === "AskUserQuestion") return ["decided"];
  if (EDIT.test(a.tool)) return ["changed"];
  if (LOOK.test(a.tool)) return ["looked"];
  if (a.tool === "Agent" || a.tool === "Task") return ["asked"];
  const ship = a.tool === "Bash" && SHIP.test(a.arg) && a.ok === true;
  if (a.test || ship) return [...(a.test ? ["checked" as const] : []), ...(ship ? ["delivered" as const] : [])];
  return [a.tool === "Bash" && LOOK_CMD.test(a.arg) ? "looked" : "ran"];
}

const many = (n: number, one: string, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;
const some = (xs: string[], max = 3) => [...xs.slice(0, max), ...(xs.length > max ? [`${xs.length - max} more`] : [])].join(", ");
/** One call in words. */
export const say = (a: Act) => a.desc || (a.tool === "Bash" ? a.arg : a.arg ? `${a.tool} ${a.arg}` : a.tool);
const lines = (add: number, del: number) => (add || del ? ` +${add} −${del}` : "");

function text(kind: Kind, acts: Act[], live: boolean): string {
  const uniq = (xs: string[]) => [...new Set(xs.filter(Boolean))];
  if (kind === "github") return acts.map((a) => a.desc).join(", ");
  if (kind === "looked") {
    const files = uniq(acts.filter((a) => a.tool === "Read" || a.tool === "NotebookRead").map((a) => a.arg));
    const finds = acts.filter((a) => a.tool === "Grep" || a.tool === "Glob" || a.tool === "LS").length;
    const webs = acts.filter((a) => a.tool.startsWith("Web")).length;
    const rest = acts.filter((a) => !/^(Read|NotebookRead|Grep|Glob|LS|Web.*)$/.test(a.tool));
    return [some(files), finds && many(finds, "search", "searches"), webs && many(webs, "web page"), rest.length === 1 ? say(rest[0]) : rest.length && many(rest.length, "command")].filter(Boolean).join(", ");
  }
  if (kind === "changed") {
    const by = new Map<string, [number, number]>();
    for (const a of acts) {
      const [x, y] = by.get(a.arg) ?? [0, 0];
      by.set(a.arg, [x + a.add, y + a.del]);
    }
    if (by.size <= 2) return [...by].map(([f, [x, y]]) => f + lines(x, y)).join(", ");
    return many(by.size, "file") + lines(...([...by.values()].reduce(([a, b], [x, y]) => [a + x, b + y], [0, 0]) as [number, number]));
  }
  if (kind === "checked") {
    const { ok, unsure } = acts.at(-1)!;
    return ok === null ? (live ? "Tests running" : "Tests did not finish") : `Tests ${unsure ? "ran, the result is not known" : ok ? "passed" : "failed"}${acts.length > 1 ? `, ${acts.length} runs` : ""}`;
  }
  if (kind === "delivered") {
    const all = acts.map((a) => a.arg).join(" ; ");
    const did = [/\bgit commit\b/.test(all) && "committed", /\bgit push\b/.test(all) && "pushed", /\bgh pr create\b/.test(all) && "opened the PR", /\bgh pr merge\b/.test(all) && "merged the PR"].filter(Boolean).join(", ");
    return did[0].toUpperCase() + did.slice(1);
  }
  return acts.length <= 2 ? acts.map(say).join(", ") : `${say(acts[0])}, and ${acts.length - 1} more`;
}

const WORD: Record<Kind, string> = { looked: "Looked at", changed: "Changed", ran: "Ran", asked: "Delegated", checked: "Checked", decided: "Decided", delivered: "Delivered", github: "GitHub" };
const STAGE: Partial<Record<Kind, Stage>> = { changed: "code", checked: "tests" };

/** The lines of one chapter. Calls of one kind share a line until a check, a decision or a delivery; `live`: the turn still runs. */
export function chapter(t: Turn, live: boolean, pending: Session["pending"] = null): Ev[] {
  const out: { kind: Kind; acts: Act[] }[] = [];
  let from = 0; // lines before this one are closed
  for (const a of t.acts)
    for (const kind of kinds(a)) {
      const step = kind === "checked" || kind === "decided" || kind === "delivered" || kind === "github";
      const last = out.at(-1);
      if (kind === "asked") out.push({ kind, acts: [a] }); // one line per subagent: it links to that subagent
      else if (!step) {
        const same = out.slice(from).find((e) => e.kind === kind);
        if (same) same.acts.push(a);
        else out.push({ kind, acts: [a] });
      } else {
        if (last?.kind === kind && kind !== "decided" && kind !== "github" && (kind !== "checked" || (last.acts[0].ok === a.ok && !last.acts[0].unsure === !a.unsure))) last.acts.push(a);
        else out.push({ kind, acts: [a] });
        from = out.length;
      }
    }
  const evs = out.map(({ kind, acts }): Ev => {
    const a = acts.at(-1)!, run = live && a.ok === null;
    const ev: Ev = { kind, word: WORD[kind], text: "", tone: run ? "live" : "", acts, stage: STAGE[kind] ?? null };
    if (kind === "decided") {
      const plan = a.tool === "ExitPlanMode";
      if (plan) ev.stage = "plan";
      if (run && pending) return { ...ev, word: "Waiting", text: plan ? "Plan ready, needs your approval" : "A question for you", acts: [] };
      return { ...ev, tone: a.ok ? "you" : "", text: plan ? (a.ok ? "You approved the plan" : "The plan was not approved") : a.ok ? `You chose ${a.arg || "an answer"}` : "The question was not answered", acts: [] };
    }
    ev.text = text(kind, acts, live);
    if (kind === "checked" && a.ok !== null && !a.unsure) ev.tone = a.ok ? "good" : "bad";
    if (kind === "delivered" && !run) (ev.tone = "good"), (ev.stage = "pr");
    if (kind === "github") (ev.tone = a.ok ? "good" : "bad"), (ev.stage = a.desc.startsWith("CI") ? "ci" : a.desc.startsWith("PR #") ? null : "merge") /* "PR #4: …" is about another PR than the stage line's */, (ev.acts = []);
    return ev;
  });
  if (live && pending && !evs.some((e) => e.word === "Waiting")) evs.push({ kind: "decided", word: "Waiting", text: pending.kind === "choice" ? "A question for you" : pending.kind === "plan" ? "Plan ready, needs your approval" : `Permission for ${pending.tool}`, tone: "live", acts: [], stage: pending.kind === "plan" ? "plan" : null });
  return evs;
}

/** The subagent an Agent call started: same description (the call's arg is cut, the subagent's desc too), started at or just after the call, the closest first. */
export function subFor(a: Act, subs: Sub[]): Sub | undefined {
  const cut = (x: string) => x.replace(/…$/, "").split(/\s+/).join(" ");
  const d = cut(a.arg);
  if (!d) return undefined;
  return subs
    .filter((g) => { const e = cut(g.desc); return !!e && (e.startsWith(d) || d.startsWith(e)) && g.started_at >= a.at - 2 && g.started_at - a.at < 120; })
    .sort((x, y) => x.started_at - y.started_at)[0];
}

/** A background subagent's report, which Claude Code hands back as a message in the user's place: whose it is (its agent id) and the report, un-indented. */
export function handBack(prompt: string): { id: string; report: string } | null {
  const m = /<agent-message from="([^"]+)">\n?([\s\S]*?)(?:<\/agent-message>|$)/.exec(prompt);
  if (!m || !m[2].includes("[Subagent hand-back]")) return null;
  const at = m[2].indexOf("The report follows:");
  const body = at < 0 ? m[2].split("\n").slice(1).join("\n") : m[2].slice(at + "The report follows:".length);
  return { id: m[1], report: body.replace(/^ {2}/gm, "").trim() };
}

/** Where the work is: only what happened or is happening, plus the merge of a PR that exists. Empty when there is nothing of it. */
export function stages(s: Pick<Session, "issue" | "pr" | "pr_watch" | "pending" | "state">, turns: Turn[]): Step[] {
  const out: Step[] = [];
  const acts = turns.flatMap((t) => t.acts);
  const add = (key: Stage, name: string, state: Step["state"], title: string) => out.push({ key, name, state, title });
  if (s.issue) add("issue", `Issue #${s.issue.number}`, "done", s.issue.title ?? "The issue it works on");
  if (s.pending?.kind === "plan") add("plan", "Plan", "now", "Needs your approval");
  else if (acts.some((a) => a.tool === "ExitPlanMode" && a.ok)) add("plan", "Plan", "done", "You approved a plan");
  const edit = acts.findLastIndex((a) => EDIT.test(a.tool) && a.ok !== false), test = acts.findLastIndex((a) => a.test);
  const busy = s.state === "working";
  if (edit >= 0) add("code", "Code", busy && edit > test && !s.pr ? "now" : "done", busy && edit > test && !s.pr ? "Being written" : "Files were changed");
  if (test >= 0) {
    const t = acts[test];
    if (t.ok === null && busy) add("tests", "Tests", "now", "Running");
    else if (t.ok === null || t.unsure) add("tests", "Tests", "old", t.unsure ? "Ran, the result is not known" : "The last run did not finish");
    else if (!t.ok) add("tests", "Tests", "bad", "The last run failed");
    else if (edit > test) add("tests", "Tests", "old", "Passed, but files changed since");
    else add("tests", "Tests", "done", "The last run passed");
  }
  const v = s.pr_watch.view, state = v?.state ?? s.pr?.state;
  if (s.pr) {
    add("pr", `PR #${s.pr.number}`, state === "closed" ? "bad" : "done", state === "closed" ? "Closed without a merge" : (s.pr.title ?? "Opened"));
    if (v?.ci) add("ci", "CI", v.ci === "passed" ? "done" : v.ci === "failed" ? "bad" : "now", `CI ${v.ci}`);
    if (state === "merged") add("merge", "Merge", "done", "Merged");
    else if (state === "open") add("merge", "Merge", v?.merge ? "now" : "next", v?.merge ? "Ready to merge" : v?.block ? `Can't merge: ${v.block}` : "Not merged yet");
  }
  return out;
}

/** Turns known until the daemon answers: the messages the session itself carries. */
export const known = (s: Pick<Session, "exchanges">): Turn[] => s.exchanges.map((e) => ({ prompt: e.prompt, reply: e.reply, at: e.at, end: null, acts: [], cut: 0 }));

/** Newer turns over the ones already shown: same start, same turn. */
export function merge(old: Turn[], fresh: Turn[]): Turn[] {
  if (!fresh.length) return old;
  return [...old.filter((t) => t.at < fresh[0].at), ...fresh].slice(-20);
}

export function when(t: Turn, now: Date, live: boolean): string {
  const d = new Date(t.at * 1000);
  const day = d.toDateString() === now.toDateString() ? "" : `${d.toLocaleDateString([], { day: "numeric", month: "short" })} `;
  const min = t.end ? Math.round((t.end - t.at) / 60) : 0;
  const took = live ? "running" : !t.end ? "" : min < 1 ? "under 1 min" : min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${min % 60} min`;
  return [day + d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }), took].filter(Boolean).join(" · ");
}
