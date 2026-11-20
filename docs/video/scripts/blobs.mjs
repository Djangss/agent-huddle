// The crew's Blobatars as JSON element trees (blobatar draws them; the film renders them as JSX so it can move the eyes).
// Run from huddled/ (where blobatar is installed): node ../docs/video/scripts/blobs.mjs > ../docs/video/blobs.json
import { blobatar } from "blobatar";
import * as E from "blobatar/expression";

// the demo sessions' ids: the widget seeds each mascot from its session id, so these are the very faces in the capture
const CREW = ["sim-0", "sim-1", "sim-2", "sim-3", "a1", "a2"]; // a1, a2: the subagents (seeded from their agent ids)
const FACES = ["idle", "happy", "love", "sleepy", "surprised", "wink", "smug", "thinking"];

// Tiny XML reader for blobatar's output: elements and attributes only, no text.
function parse(svg) {
  const root = { tag: "root", attrs: {}, kids: [] };
  const stack = [root];
  for (const [, close, tag, rest, self] of svg.matchAll(/<(\/?)([a-zA-Z]+)([^>]*?)(\/?)>/g)) {
    if (close) { stack.pop(); continue; }
    const attrs = Object.fromEntries([...rest.matchAll(/([a-zA-Z:-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]));
    const el = { tag, attrs, kids: [] };
    stack.at(-1).kids.push(el);
    if (!self) stack.push(el);
  }
  return root.kids[0];
}

const out = {};
for (const name of CREW) {
  out[name] = {};
  for (const f of FACES) {
    const svg = parse(blobatar(name, { expression: E[f], background: false }));
    out[name][f] = svg.kids; // the <svg> element's children; viewBox is always 0 0 100 100
  }
}
process.stdout.write(JSON.stringify(out));
