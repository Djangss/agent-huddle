import type { Session } from "./types";

/** Mic button: Talk on voice agents, dictate on terminal sessions with a tmux pane or vscode target (when a tool is set). */
export const canMic = (dictate: boolean, s: Pick<Session, "voice" | "tmux_pane" | "term_program">) =>
  !!s.voice || (dictate && (!!s.tmux_pane || s.term_program === "vscode"));
