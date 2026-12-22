export type State = "working" | "waiting" | "done" | "idle" | "ended" | "error";
export interface Todo {
  content: string;
  status: "pending" | "in_progress" | "completed";
}
export interface Question {
  question: string;
  header: string;
  multiSelect?: boolean;
  options: { label: string; description?: string }[];
}
export interface Pending {
  tool: string;
  detail: string;
  questions: Question[] | null;
  kind: "perm" | "risky" | "plan" | "choice";
  plan: string | null;
  /** rule "Always" would add (plain permissions with a safe suggestion only) */
  rule: string | null;
  /** Claude's plain sentence for the call (Bash description) */
  desc: string | null;
  /** Bash: the whole command (detail is its first line, cut) */
  command: string | null;
  /** the substrings that make it risky, lowercase, single spaces */
  risks: string[];
}
export interface Chip {
  icon: string;
  label: string;
  /** "need" (+ " bad" when risky), "ok", "warn", "bad" or "" */
  tone: string;
  /** need = asks something of you; status = what it is doing; info = branch, files, model */
  family: "need" | "status" | "info";
  url: string | null;
}
export interface Sub {
  id: string;
  kind: string;
  desc: string;
  background: boolean;
  /** Model the Agent call asked for; "" = inherited */
  model: string;
  /** Reasoning effort the call asked for; "" = default */
  effort: string;
  /** unix seconds */
  started_at: number;
  ended_at: number | null;
  tool: string;
  tools: number;
  output: string[];
  result: string;
}
export interface Exchange {
  interrupted?: boolean;
  prompt: string;
  reply: string | null;
  /** unix seconds */
  at: number;
}
/** Issue or PR label. */
export interface Ref {
  number: number;
  url: string | null;
  title: string | null;
  state: "open" | "merged" | "closed" | null;
}
/** The agent's PR as GitHub last described it. */
export interface PrView {
  url: string;
  state: "open" | "merged" | "closed";
  title: string;
  /** head commit */
  sha: string;
  /** "" without checks */
  ci: "" | "running" | "passed" | "failed";
  /** names of the failed checks, at most 5 */
  failed: string[];
  /** unresolved review threads; a reviewer asks for changes */
  threads: number;
  changes: boolean;
  /** the last 30 of them, oldest first */
  comments: { id: string; author: string; /** file:line, "" for a review */ place: string; text: string }[];
  /** target branch */
  base: string;
  /** "squash", "merge" or "rebase" when it can be merged now; else null, and `block` says why */
  merge: string | null;
  block: string;
  /** what it brings: start of the description, files changed, lines added and removed */
  summary: string;
  files: number;
  added: number;
  removed: number;
}
export interface PrWatch {
  url?: string | null;
  view: PrView | null;
  /** send CI failures automatically */
  auto: boolean;
}
export interface Limit {
  pct: number;
  /** unix seconds */
  resets_at: number;
  /** when the status line reported it, unix seconds */
  at: number;
}
export interface Usage {
  five_hour: Limit | null;
  seven_day: Limit | null;
  /** Codex CLI's windows; null until a Codex turn ended. */
  codex_five_hour?: Limit | null;
  codex_seven_day?: Limit | null;
}
/** One tool call of the current turn. `ok` is null while it runs. */
export interface Step {
  id: string;
  tool: string;
  arg: string;
  /** Bash: Claude's one-line description of the call, "" otherwise */
  desc: string;
  ok: boolean | null;
  /** when it finished, unix s */
  end: number | null;
  out: string[];
  at: number;
}
export interface FileDiff {
  path: string;
  add: number;
  del: number;
  lines: string[];
  cut: boolean;
}
export interface Changes {
  base: string;
  files: FileDiff[];
  cut: boolean;
}
/** Work left behind in a project. */
export interface Loose {
  kind: "dirty" | "local" | "nopr";
  name: string;
  text: string;
  path: string | null;
  /** last commit, unix seconds */
  at: number | null;
}
/** A local branch whose PR is merged. */
export interface Merged {
  name: string;
  /** its worktree folder */
  path: string | null;
  sha: string;
  /** ignored files that go with the folder, build output left out */
  files: string[];
  /** why it stays; null: safe to remove */
  kept: string | null;
}
export interface LooseView {
  list: Loose[];
  hidden: number;
  merged: Merged[];
}
/** One tool call of a past or running turn, without its output; `tool` "PR" is news from GitHub (text in `desc`). */
export interface Act {
  id?: string;
  tool: string;
  arg: string;
  desc: string;
  /** null while it runs, and for good when it was interrupted or denied */
  ok: boolean | null;
  /** the command runs tests */
  test: boolean;
  /** the result of the tests is hidden by a pipe */
  unsure?: boolean;
  /** lines of an edit */
  add: number;
  del: number;
  at: number;
}
/** One message of the user and what the agent did with it (the `story` command, at most 20 per session). */
export interface Turn {
  prompt: string;
  reply: string | null;
  at: number;
  end: number | null;
  acts: Act[];
  /** older steps left out */
  cut: number;
}
export interface Session {
  mascot_id?: string;
  id: string;
  dir: string;
  /** full path; resumed in it */
  cwd: string;
  start_cwd?: string;
  /** main git repo root (worktrees too), null outside git: the list groups by it */
  repo: string | null;
  branch?: string | null;
  worktree?: boolean;
  worktree_root?: string | null;
  /** set on Recent entries: when the session ended (unix s) */
  ended_at: number | null;
  /** whisrs voice agent name */
  voice: string | null;
  task: string | null;
  /** the first prompt's first line; missing from an older daemon */
  goal?: string | null;
  subtitle: string;
  progress_label: string;
  done: number;
  total: number;
  state: State;
  question: string | null;
  todo: string[];
  pending: Pending | null;
  chips: Chip[];
  todos: Todo[];
  output: string[];
  steps: Step[];
  /** tool started and not finished: name, unix s */
  running?: [string, number] | null;
  /** the turn is over but subagents still run */
  stopped?: boolean;
  // Counters of the current turn, reset by the next prompt.
  fails?: number;
  tests?: boolean | null;
  pushed?: boolean;
  /** set by `gh pr create` only, unlike `pr` */
  pr_url?: string | null;
  subs: Sub[];
  /** Unsent text per field ("reply", "answer"), kept by huddled */
  drafts?: Record<string, string>;
  exchanges: Exchange[];
  issue: Ref | null;
  pr: Ref | null;
  /** the PR of the work in progress: card and stage line */
  pr_watch: PrWatch;
  /** the agent's other open PRs; missing from an older daemon */
  pr_more?: PrWatch[];
  /** context window fill, percent; "~" in the UI when it is a transcript estimate (ctx_exact_at null) */
  ctx_pct: number | null;
  ctx_exact_at: number | null;
  /** permission mode as sent by Claude Code: default, plan, auto, acceptEdits, bypassPermissions */
  mode: string;
  model: string | null;
  /** low, medium, high, xhigh or max; null when not known */
  effort: string | null;
  /** unix seconds of the last event */
  updated_at: number;
  /** messages the daemon sends one by one, each at a turn's end */
  queued: string[];
  tmux_pane: string | null;
  term_program: string | null;
  /** "codex" for a Codex CLI session; null means Claude Code */
  agent: string | null;
}
