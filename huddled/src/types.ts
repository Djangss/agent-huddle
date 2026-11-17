export type State = "working" | "waiting" | "done" | "idle" | "ended";
export interface Todo {
  content: string;
  status: "pending" | "in_progress" | "completed";
}
export interface Session {
  id: string;
  dir: string;
  task: string | null;
  subtitle: string;
  progress_label: string;
  done: number;
  total: number;
  state: State;
  todos: Todo[];
  output: string[];
}
