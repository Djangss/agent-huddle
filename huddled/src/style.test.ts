import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

// Colours live in app.css; these keep a component from going its own way.
const dir = new URL(".", import.meta.url);
const files = readdirSync(dir).filter((f) => /\.(svelte|css)$/.test(f));
const hits = (re: RegExp) => files.flatMap((f) => readFileSync(new URL(f, dir), "utf8").split("\n").flatMap((l, i) => (re.test(l) ? [`${f}:${i + 1}: ${l.trim().slice(0, 100)}`] : [])));

test("the accent can be dark: as text it goes through --lime-text, and the text on it through --on-lime", () => {
  assert.ok(files.length > 30);
  assert.deepEqual(hits(/(?<![-\w])color: var\(--lime\)/), []);
  assert.deepEqual(hits(/background: var\(--lime\);[^}]*(?<![-\w])color: (?!var\(--on-lime\))/), []);
});

test("a component takes its colours from app.css", () => {
  const own = /^#(111|fff|fff3|000.|0b0b0b|ff5c8a|7ab0ff|bd9bff)$/i; // ink on a bright fill, shadows, the terminal, a heart, an open and a merged PR
  const found = files.filter((f) => f !== "app.css").flatMap((f) => {
    const style = readFileSync(new URL(f, dir), "utf8").split("<style>")[1] ?? "";
    return [...style.matchAll(/#[0-9a-f]{3,8}\b/gi)].filter(([hex]) => !own.test(hex)).map(([hex]) => `${f}: ${hex}`);
  });
  assert.deepEqual(found, []);
});
