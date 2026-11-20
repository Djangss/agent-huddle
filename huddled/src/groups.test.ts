import { test } from "node:test";
import assert from "node:assert/strict";
import { byProject } from "./groups.ts";
import type { Session } from "./types.ts";

const s = (id: string, cwd: string, repo: string | null, need = false) => ({ id, cwd, repo, need }) as unknown as Session;
const isNeed = (x: Session) => (x as unknown as { need: boolean }).need;

test("worktrees join their repo, needy groups first, folder when no repo", () => {
  const g = byProject([s("a", "/p/huddle", "/p/huddle"), s("b", "/p/notes", null), s("c", "/p/huddle-89", "/p/huddle", true)], isNeed);
  assert.deepEqual(g.map((x) => [x.name, x.need.map((y) => y.id), x.rest.map((y) => y.id)]), [["huddle", ["c"], ["a"]], ["notes", [], ["b"]]]);
});
