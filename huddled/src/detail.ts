import type { Session, Sub } from "./types";

export const SUBS_SHOWN = 6; // mini mascots under the bubble before a "+N" chip

export type DetailView = {
  bubble: "request" | "step" | "reply"; // what the main area shows
  context: string | null; // waiting: last reply before the request; reply: subtitle caption; else null
  text: string; // reply: last reply; step: subtitle; request: "" (Perm/Ask render it)
  reply: boolean; // show the Reply field
  voice: boolean; // show the voice form
};

export function detailView(s: Session): DetailView {
  const voice = !!s.voice;
  const said = s.exchanges.at(-1)?.reply ?? null;
  // Reply: today's condition, extended to error; ended never gets it.
  const reply = !s.voice && !!s.tmux_pane && !s.pending && (!!s.question || s.state === "idle" || s.state === "done" || s.state === "error");
  if (s.state === "waiting") return { bubble: "request", context: said ?? s.subtitle, text: "", reply, voice };
  if (s.state === "working" || !said) return { bubble: "step", context: null, text: s.subtitle, reply, voice };
  return { bubble: "reply", context: s.subtitle, text: said, reply, voice };
}

/** The subagent shown in the bubble, or null (none picked, or it is gone): the bubble then falls back to the session. */
export const pickSub = (s: Session, id: string | null): Sub | null => (id && s.subs.find((g) => g.id === id)) || null;
