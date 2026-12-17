import { test } from "node:test";
import assert from "node:assert/strict";
import { entry } from "./fresh.ts";

test("finds the module script", () => assert.equal(entry('<head><script type="module" crossorigin src="/assets/index-F_20DcXA.js"></script></head>'), "/assets/index-F_20DcXA.js"));
test("no module script: nothing", () => assert.equal(entry("<html>proxy login page</html>"), undefined));
