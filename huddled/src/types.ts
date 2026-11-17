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
  /** unix seconds */
  started_at: number;
  ended_at: number | null;
  tool: string;
  tools: number;
  output: string[];
  result: string;
}
export interface Session {
  id: string;
  dir: string;
  /** whisrs voice agent name */
  voice: string | null;
  task: string | null;
  subtitle: string;
  progress_label: string;
  done: number;
  total: number;
  state: State;
  question: string | null;
  pending: Pending | null;
  chips: Chip[];
  todos: Todo[];
  output: string[];
  subs: Sub[];
}
