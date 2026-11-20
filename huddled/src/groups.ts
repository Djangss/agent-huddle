import type { Session } from "./types";

export interface Group { key: string; name: string; need: Session[]; rest: Session[] }

/** Sessions by project: the git repo (worktrees join their main repo), else the folder. Groups with a session that
 *  needs you come first; otherwise the order the sessions arrive in, kept inside each group too. */
export function byProject(list: Session[], isNeed: (s: Session) => boolean): Group[] {
  const m = new Map<string, Group>();
  for (const s of list) {
    const key = s.repo ?? s.cwd;
    const g = m.get(key) ?? m.set(key, { key, name: key.split("/").filter(Boolean).pop() ?? key, need: [], rest: [] }).get(key)!;
    (isNeed(s) ? g.need : g.rest).push(s);
  }
  const gs = [...m.values()];
  return [...gs.filter((g) => g.need.length), ...gs.filter((g) => !g.need.length)];
}
