// The story: fake sessions, what happens when, and where each screen stands. Seconds everywhere; the score runs at 120 bpm.
const DURATION = 57;
const LIME = "#d4f53c", SKY = "#8fd0ff", CORAL = "#ff9b7a", VIOLET = "#bda4ff", TEAL = "#4fe0cd", SUN = "#ffd04d";
const $ = (id) => document.getElementById(id);
const unix = () => Math.floor(Date.now() / 1000);

// ---- sessions
const REPO = "/home/you/code/";
const chip = (icon, label, tone = "", family = "info") => ({ icon, label, tone, family, url: null });
const S = {};
function agent(id, repo, task, subtitle, o = {}) {
  S[id] = {
    id, dir: repo, cwd: REPO + repo, repo: REPO + repo, ended_at: null, voice: null, task, subtitle, progress_label: "", done: 0, total: 0, state: "working", question: null, todo: [], pending: null,
    chips: [chip("code-bracket-square", "main")], todos: [], output: [], steps: [], running: null, stopped: false, fails: 0, tests: null, pushed: false, pr_url: null, subs: [], exchanges: [], issue: null, pr: null,
    pr_watch: { view: null, auto: false }, ctx_pct: 34, ctx_exact_at: unix(), mode: "default", model: "Opus 5.5", effort: "high", updated_at: unix(), queued: [], tmux_pane: "%1", term_program: "konsole", ...o,
  };
}
const HERO = "s2", ASKER = "s53", IDS = [HERO, "s15", ASKER, "s11", "s55", "s4"]; // Mochi, Kiwi, Tofu, Juno, Pixel, Waffle
agent(HERO, "shop-web", "New checkout page", "Editing Checkout.tsx", { total: 5, done: 2, progress_label: "Build the payment form", issue: { number: 112, url: "https://github.com/you/shop-web/issues/112", title: "Checkout is too long", state: "open" } });
agent("s15", "shop-web", "Dark mode", "Reading theme.css", { model: "Sonnet 5.5", ctx_pct: 21 });
agent(ASKER, "shop-api", "Invoice export", "Searching for the PDF helper", { ctx_pct: 48 });
agent("s11", "shop-api", "Speed up search", "Running the benchmark", { model: "Sonnet 5.5", ctx_pct: 57 });
agent("s55", "docs", "API guide", "Writing webhooks.md", { model: "Sonnet 5.5", ctx_pct: 12 });
agent("s4", "docs", "Fix broken links", "Checking 214 links", { model: "Haiku 5.5", ctx_pct: 9 });
// What the `story` command answers: one turn per message.
const TURNS = {};
const ask = (id, prompt, at = unix()) => ((TURNS[id] ??= []).push({ prompt, reply: null, at, end: null, acts: [], cut: 0 }), sync(id));
const sync = (id) => (S[id].exchanges = TURNS[id].map(({ prompt, reply, at }) => ({ prompt, reply, at })));
const said = (id, text) => (Object.assign(TURNS[id].at(-1), { reply: text, end: unix() }), sync(id));
const act = (id, tool, arg, desc = "", o = {}) => TURNS[id].at(-1).acts.push({ id: `a${++stepN}`, tool, arg, desc, ok: null, test: false, add: 0, del: 0, at: unix(), ...o });
let stepN = 0;
ask(HERO, "Build the new checkout page", unix() - 1440);
for (const f of ["src/Cart.tsx", "src/api/orders.ts"]) act(HERO, "Read", f, "", { ok: true });
act(HERO, "ExitPlanMode", "", "", { ok: true });
act(HERO, "Edit", "src/api/orders.ts", "", { ok: true, add: 31, del: 8 });
for (const [id, p] of [["s15", "Add a dark mode"], [ASKER, "Export invoices as PDF"], ["s11", "Make search faster"], ["s55", "Write the webhooks guide"], ["s4", "Find and fix broken links"]]) ask(id, p, unix() - 600);
const step = (id, tool, arg, desc = "", o = {}) => (act(id, tool, arg, desc, o), S[id].steps.push({ id: `t${++stepN}`, tool, arg, desc, ok: null, end: null, out: [], at: unix() }), (S[id].running = [tool, unix()]));
const back = (id, out = [], ok = true) => (Object.assign(TURNS[id].at(-1).acts.findLast((x) => x.ok === null), { ok }), Object.assign(S[id].steps.findLast((x) => x.ok === null), { ok, end: unix(), out }), (S[id].running = null));
step(HERO, "Edit", "src/Checkout.tsx", "", { add: 142, del: 57 }); step("s15", "Read", "src/theme.css"); step(ASKER, "Grep", "renderPdf"); step("s11", "Bash", "cargo bench", "Run the search benchmark"); step("s55", "Write", "docs/webhooks.md"); step("s4", "WebFetch", "https://example.com");

// ---- the fake daemon (shim.js asks it)
const hub = {
  apps: {}, term: null,
  join(k, a) { this.apps[k] = a; },
  push() { for (const a of Object.values(this.apps)) a.emit("sessions", IDS.map((i) => S[i])); },
  api(cmd, a) {
    switch (cmd) {
      case "get_sessions": return IDS.map((i) => S[i]);
      case "get_theme": return { bg: "#1a1a1a", card: "#242424", accent: LIME, muted: "#8a8a8a", working: "#e8e8e8", done: "#2dd4bf", idle: "#7d7d7d" };
      case "get_usage": return { five_hour: { pct: 38, resets_at: unix() + 7800, at: unix() }, seven_day: { pct: 22, resets_at: unix() + 300000, at: unix() } };
      case "get_size": return "wide";
      case "term_enabled": return true;
      case "term_list": case "recent_dirs": return [];
      case "loose_ends": return { list: [], hidden: 0, merged: [] };
      case "story": return TURNS[a.id].filter((t) => t.at >= a.since);
      case "changes": return { base: "main", files: [], cut: false };
      case "demo_mode": case "get_flag": case "get_filter": case "get_muted": case "get_dictate": return false;
      case "home_dir": return "/home/you";
      case "save_paste": return "~/photos/sketch.jpg";
      case "say": setTimeout(() => (S[a.id].queued.push(a.text.trim()), this.push()), 60); return true;
      case "answer": setTimeout(() => answered(a.id), 60); return null;
      case "merge_pr": setTimeout(merged, 700); return null;
    }
    return null;
  },
};
window.hub = hub;
const set = (id, o) => (Object.assign(S[id], o, { updated_at: unix() }), hub.push());

function answered(id) {
  if (id === HERO) { set(HERO, { state: "working", pending: null, chips: [chip("code-bracket-square", "checkout")], subtitle: "Install the payment library" }); }
  else set(ASKER, { state: "working", pending: null, chips: [chip("code-bracket-square", "main")], subtitle: "Writing the PDF export" });
}
function merged() {
  const v = S[HERO].pr_watch.view;
  act(HERO, "PR", "", "Merged", { ok: true });
  said(HERO, "**Merged.** The new checkout is on `main`. 🎉"), set(HERO, { state: "done", pr: { ...S[HERO].pr, state: "merged" }, pr_watch: { auto: false, view: { ...v, state: "merged", merge: null } } });
}

// ---- hands
const win = (k) => hub.apps[k].win;
const find = (k, sel, text = "") => [...win(k).document.querySelectorAll(sel)].find((e) => e.textContent.includes(text) && e.getClientRects().length);
function must(k, sel, text) { const e = find(k, sel, text); if (!e) throw new Error(`${now.toFixed(2)} s: no ${sel} "${text ?? ""}" in ${k}`); return e; }
function where(k, e) { // an element of an app, in stage pixels
  const f = win(k).frameElement, F = f.getBoundingClientRect(), r = e.getBoundingClientRect(), z = F.width / f.clientWidth;
  return { x: F.left + (r.left + Math.min(r.width / 2, 120)) * z, y: F.top + (r.top + r.height / 2) * z };
}
let touch = null;
const press = (at, p) => (touch = { t: at, ...p });
const look = (k, e) => { const r = e.getBoundingClientRect(); win(k).dispatchEvent(new (win(k).PointerEvent)("pointermove", { clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 })); };
// A tap: the finger lands at t, the click fires 0.13 s later.
const tap = (t, k, sel, text) => [[t, () => { const e = must(k, sel, text); press(t, where(k, e)); look(k, e); }], [t + 0.13, () => must(k, sel, text).click()]];
const type = (t, k, text, cps = 26) => [...text].map((_, i) => [t + i / cps, () => {
  const f = must(k, ".reply input:not([type=file])"); if (!i) f.focus(), f.dispatchEvent(new (win(k).Event)("focus"));
  f.value += text[i]; f.dispatchEvent(new (win(k).InputEvent)("input", { bubbles: true })); f.scrollLeft = 1e4;
}]);
const shell = (t, s) => [t, () => hub.term(s)];

// ---- what happens
const PR = { number: 128, url: "https://github.com/you/shop-web/pull/128", title: "New checkout page", state: "open" };
const view = (o) => ({ auto: false, view: { url: PR.url, state: "open", title: PR.title, sha: "8f3c1ad", ci: "running", failed: [], threads: 0, changes: false, comments: [], base: "main", merge: null, block: "checks are running", ...o } });
const CMD = "npm install @stripe/stripe-js";
const events = [
  [4.6, () => (back("s15"), step("s15", "Edit", "src/theme.css"), set("s15", { subtitle: "Editing theme.css" }))],
  [5.5, () => (back(ASKER), step(ASKER, "Read", "src/pdf.rs"), set(ASKER, { subtitle: "Reading pdf.rs" }))],
  [6.5, () => (back("s55"), said("s55", "The webhooks guide is ready."), set("s55", { state: "done", subtitle: "The webhooks guide is ready", chips: [chip("beaker", "Tests pass", "ok", "status")] }))],
  [7.3, () => (back(HERO), set(HERO, { done: 3, subtitle: "Payment form done, wiring it up" }))],
  // the phone rings
  [12, () => {
    step(HERO, "Bash", CMD, "Install the payment library");
    set(HERO, { state: "waiting", subtitle: "Needs your OK to run npm install", chips: [chip("lock-closed", "Permission · run", "need", "need"), chip("code-bracket-square", "checkout")], pending: { tool: "Bash", detail: CMD, questions: null, kind: "perm", plan: null, rule: null, desc: "Install the payment library" } });
  }],
  [13.6, () => { const r = $("push").getBoundingClientRect(); press(13.6, { x: r.left + r.width / 2, y: r.top + r.height / 2 }); }],
  [13.72, () => hub.apps.phone.open(HERO)],
  ...tap(15.5, "phone", "button.allow", "Allow"),
  [16.6, () => (back(HERO, ["added 1 package in 2s"]), set(HERO, { done: 4, progress_label: "Connect the payment button", subtitle: "Editing PayButton.tsx" }))],
  [16.9, () => (step(HERO, "Edit", "src/PayButton.tsx", "", { add: 48, del: 3 }), hub.push())],
  // a question
  [17.5, () => {
    back(ASKER);
    set(ASKER, { state: "waiting", subtitle: "Which invoices should the export cover?", chips: [chip("question-mark-circle", "Choice", "need", "need")], pending: { tool: "AskUserQuestion", detail: "", kind: "choice", plan: null, rule: null, desc: null, questions: [{ header: "Scope", question: "Which invoices should the export cover?", options: [{ label: "This month" }, { label: "This year" }, { label: "Everything" }] }] } });
  }],
  ...tap(18.0, "phone", "button[title=Back]"),
  ...tap(19.6, "phone", ".ask label", "This year"),
  ...tap(20.6, "phone", ".ask .send", "Send"),
  // a photo and a queued message
  ...tap(22.4, "phone", "[data-menu=s2] .name", ""),
  [24.1, async () => {
    const w = win("phone"), i = must("phone", ".attach").querySelector("input"), d = new w.DataTransfer();
    d.items.add(new w.File([new Uint8Array([1])], "sketch.jpg", { type: "image/jpeg" }));
    i.files = d.files; i.dispatchEvent(new w.Event("change", { bubbles: true }));
  }],
  ...type(24.7, "phone", "then match this sketch"),
  ...tap(26.4, "phone", ".reply button", "Send"),
  // the same page on a computer
  [27.4, () => must("desk", ".irow[data-menu=s2]").click()],
  [29.3, () => (back(HERO), said(HERO, "The page works from cart to payment. Next: your sketch."), ask(HERO, "~/photos/sketch.jpg then match this sketch"), (S[HERO].steps = []), step(HERO, "Read", "~/photos/sketch.jpg"), set(HERO, { queued: [], subtitle: "Reading sketch.jpg" }))],
  ...tap(30.0, "desk", ".ch .head", "Build the new"), // fold the finished chapter: the live one moves up
  [30.4, () => (back(HERO), step(HERO, "Edit", "src/PayButton.tsx", "", { add: 22, del: 9 }), set(HERO, { subtitle: "Editing PayButton.tsx" }))],
  [31.3, () => (back(HERO), step(HERO, "Bash", "npx playwright screenshot :5173", "Compared it with your sketch"), set(HERO, { subtitle: "Comparing it with your sketch" }))],
  [32.1, () => (back(HERO), step(HERO, "Bash", "npm test", "Run the tests", { test: true }), set(HERO, { subtitle: "Run the tests" }))],
  [33.1, () => (back(HERO, ["73 passed"]), set(HERO, { tests: true, done: 5, progress_label: "All done", chips: [chip("beaker", "Tests pass", "ok", "status"), chip("code-bracket-square", "checkout")] }))],
  // a terminal
  ...tap(34.6, "desk", ".side button[title^=Terminal]"),
  shell(35.0, "\x1b[38;5;191myou@desk\x1b[0m \x1b[38;5;80m~/code/shop-web\x1b[0m $ "),
  ...[..."npm run dev"].map((c, i) => shell(35.5 + i * 0.06, c)),
  shell(36.4, "\r\n\r\n"),
  shell(37.0, "  \x1b[1;32mVITE\x1b[0m \x1b[32mv8.3.8\x1b[0m  ready in \x1b[1m312 ms\x1b[0m\r\n\r\n"),
  shell(37.3, "  \x1b[32m➜\x1b[0m  \x1b[1mLocal\x1b[0m:   \x1b[36mhttp://localhost:5173/\x1b[0m\r\n"),
  shell(37.5, "  \x1b[32m➜\x1b[0m  \x1b[1mNetwork\x1b[0m: \x1b[36mhttp://192.168.1.20:5173/\x1b[0m\r\n"),
  // the pull request
  [39.3, () => (step(HERO, "Bash", "gh pr create", "Open the pull request"), back(HERO, [PR.url]), said(HERO, "The new checkout page is ready, and the pay button matches your sketch. All 73 tests pass."), set(HERO, { state: "done", pushed: true, pr_url: PR.url, pr: PR, pr_watch: view({}), subtitle: "The new checkout page is ready", chips: [chip("arrow-up-tray", "Pushed", "ok", "status")] }))],
  [42, () => (act(HERO, "PR", "", "CI passed", { ok: true }), set(HERO, { pr_watch: view({ ci: "passed", merge: "squash", block: "" }) }))],
  ...tap(43.5, "phone", ".pr-box .merge", "Merge"),
  ...tap(44.5, "phone", ".pr-box .merge", "Confirm merge"),
  [46, () => (back("s11"), said("s11", "Search is 3× faster."), set("s11", { state: "done", subtitle: "Search is 3× faster" }), back("s4"), said("s4", "All 214 links work."), set("s4", { state: "done", subtitle: "All 214 links work" }))],
  [46.4, () => must("desk", ".side button[title^=Terminal]").click()],
  [46.6, () => (must("phone", "button[title=Back]").click())],
  [48.6, () => (said("s15", "Dark mode is ready."), set("s15", { steps: [], running: null, state: "done", subtitle: "Dark mode is ready" }))],
  [49.6, () => (said(ASKER, "The export is ready."), set(ASKER, { state: "done", subtitle: "The export is ready" }))],
].sort((a, b) => a[0] - b[0]);

// ---- motion
const E = { out: (k) => 1 - (1 - k) ** 4, io: (k) => (k < 0.5 ? 8 * k ** 4 : 1 - (-2 * k + 2) ** 4 / 2), back: (k) => 1 + 2.4 * (k - 1) ** 3 + 1.4 * (k - 1) ** 2, in: (k) => k ** 3 };
const prog = (t, a, d, e = "out") => E[e](Math.min(1, Math.max(0, (t - a) / d)));
// Keys: [start, length, pose, easing]; a pose holds until the next key starts. Pose: x, y from the centre, scale, turns in degrees.
function pose(keys, t) {
  let p = { x: 0, y: 0, s: 1, rx: 0, ry: 0, rz: 0, ...keys[0][2] };
  for (const [a, d, to, e] of keys) if (t >= a) { const k = d ? prog(t, a, d, e) : 1, q = { ...p }; for (const n in to) q[n] = p[n] + (to[n] - p[n]) * k; p = q; }
  return p;
}
const tracks = {
  widget: [[0, 0, { x: 420, y: 1200, s: 1.56, ry: -14, rz: 3 }], [3.75, 0.9, { y: 10 }, "back"], [5, 3.2, { ry: -5, rz: 0 }, "io"], [8.1, 0.6, { y: 1250, rz: 9 }, "in"], [9, 0, { x: -690, y: 1100, s: 1.02, ry: 8, rz: 0 }], [47.7, 0.8, { y: 130 }, "back"], [51.6, 0.5, { y: 1100 }, "in"]],
  phone: [[0, 0, { x: 400, y: 1150, ry: -16, rz: 5, s: 1.12 }], [8.6, 0.9, { y: 20, rz: 0, ry: -9 }, "back"], [12.0, 1.4, { s: 1.16, ry: 0 }, "io"], [14.2, 1.2, { s: 1.5, x: 500, y: 120 }, "io"], [17.4, 0.9, { x: 490, s: 1.5, y: 200 }, "io"], [21.8, 0.9, { x: 490, y: -170, s: 1.42 }, "io"], [27.6, 1.0, { x: 1300, y: 60, s: 1.05, ry: -20 }, "io"], [39.2, 0, { x: 490, y: 1250, s: 1.45, ry: 0 }], [39.5, 0.9, { y: -20 }, "back"], [45.5, 1.4, { s: 1.2, y: 0 }, "io"], [47.5, 0.9, { x: 700, y: 110, s: 0.84, ry: -8 }, "io"], [51.7, 0.5, { y: 1100 }, "in"]],
  desk: [[0, 0, { x: 0, y: 1250, s: 1.22, rx: 14 }], [27.8, 1.1, { y: 120, rx: 0 }, "out"], [29.6, 1.3, { s: 1.75, x: -215, y: 300 }, "io"], [33.3, 1.0, { s: 1.26, x: 0, y: 120 }, "io"], [39.0, 0.6, { y: 1300 }, "in"], [47, 0, { y: 1200, s: 0.86 }], [47.6, 0.8, { y: 100 }, "back"], [51.6, 0.5, { y: 1100 }, "in"]],
};
const fields = [[0, LIME, 50, 50], [3.7, SKY, 72, 100], [8.3, CORAL, 72, 100], [17.6, VIOLET, 72, 30], [21.9, SUN, 72, 80], [27.7, TEAL, 72, 60], [39.1, SKY, 50, 100], [47.5, VIOLET, 72, 50], [51.7, LIME, 50, 60]];
// Captions: from, to, x, y, size, lines
const caps = [
  [0.5, 3.6, 130, 110, 190, ["Six agents."]], [2.0, 3.6, 130, 300, 190, ["One of you."]],
  [4.4, 8.1, 130, 385, 126, ["At your desk,", "a widget."]],
  [8.9, 11.7, 130, 385, 126, ["Now leave", "the desk."]],
  [12.2, 14.9, 130, 385, 126, ["It taps you", "on the shoulder."]],
  [15.2, 17.5, 130, 385, 126, ["Allow it", "from anywhere."]],
  [18.2, 21.7, 130, 385, 126, ["Answer", "its questions."]],
  [22.6, 25.2, 130, 385, 126, ["Send it", "a photo."]],
  [25.5, 27.6, 130, 385, 126, ["Queue", "what’s next."]],
  [28.4, 30.5, 218, 62, 92, ["Same page, full desk."]],
  [30.9, 34.1, 218, 62, 92, ["Read the story of the work."]],
  [34.5, 38.9, 218, 62, 92, ["A real terminal, in the browser."]],
  [39.9, 42.8, 130, 385, 126, ["Watch the CI", "go green."]],
  [43.1, 47.2, 130, 385, 126, ["Merge it", "from the sofa."]],
  [48.0, 51.5, 130, 60, 120, ["One crew. Every screen."]],
  [53.0, 99, 0, 640, 176, ["Agent Huddle"], true], [53.6, 99, 0, 838, 50, ["For everyone running Claude Code"], true],
];
for (const [, c] of fields) { const d = document.createElement("div"); d.className = "field"; d.style.background = c; $("fields").append(d); }
for (const [, , x, y, size, lines, mid] of caps) {
  const d = document.createElement("div");
  d.className = "cap"; d.style.cssText = `left:${x}px;top:${y}px;font-size:${size}px;${mid ? "width:1920px;text-align:center" : ""}`;
  for (const l of lines) { const a = document.createElement("span"), b = document.createElement("span"); a.className = "l"; b.textContent = l; a.append(b); d.append(a); }
  $("caps").append(d);
}
$("push").querySelector("b").textContent = "Mochi needs you"; $("push").querySelector("span").textContent = "Permission: install the payment library";

// The crew in the opening and the end: copies of the widget's own mascots, big.
let crowd = [];
function gather(t, spots) {
  $("crowd").replaceChildren();
  crowd = IDS.map((id, i) => {
    const src = win("widget").document.querySelector(`[data-menu=${id}] .m`), box = document.createElement("div"), [x, y, s] = spots[i];
    const m = src.cloneNode(true);
    m.style.zoom = s / (src.getBoundingClientRect().width || 40); // zoom, not scale: drawn sharp at its final size
    box.append(m); $("crowd").append(box);
    return { box, t: t + i * 0.125, x, y, i };
  });
}
events.push([0.1, () => gather(0.25, [[200, 830, 400], [510, 890, 340], [810, 820, 400], [1120, 890, 340], [1420, 820, 400], [1720, 880, 350]])],
  [4.4, () => ((crowd = []), $("crowd").replaceChildren())],
  [51.9, () => gather(52.0, [[285, 410, 330], [555, 350, 330], [825, 410, 330], [1095, 350, 330], [1365, 410, 330], [1635, 350, 330]])]);
events.sort((a, b) => a[0] - b[0]);

let now = 0, next = 0;
function draw(t) {
  for (const e of [document.documentElement, document.body, $("stage"), $("desk"), $("phone").firstElementChild]) e.scrollTop = e.scrollLeft = 0; // the app's scrollIntoView reaches out of its frame
  [...$("fields").children].forEach((d, i) => { const [a, , x, y] = fields[i]; d.style.clipPath = a ? `circle(${prog(t, a, 0.75, "io") * 130}% at ${x}% ${y}%)` : ""; });
  [...$("caps").children].forEach((d, i) => {
    const [a, b] = caps[i];
    d.style.visibility = t < a || t > b + 0.4 ? "hidden" : "visible";
    [...d.children].forEach((l, j) => (l.firstChild.style.transform = `translateY(${(1 - prog(t, a + j * 0.09, 0.6)) * 115 - prog(t, b + j * 0.04, 0.35, "in") * 118}%)`));
  });
  for (const k in tracks) {
    const p = pose(tracks[k], t), e = $(k);
    e.style.visibility = Math.abs(p.y) > 1090 || Math.abs(p.x) > 1290 ? "hidden" : "visible";
    e.style.transform = `translate(${p.x}px,${p.y + Math.sin(t * 1.3 + k.length) * 5}px) rotateX(${p.rx}deg) rotateY(${p.ry}deg) rotateZ(${p.rz}deg) scale(${p.s})`;
  }
  const ring = prog(t, 12, 0.55, "back"), open = prog(t, 13.72, 0.45, "io");
  $("push").style.cssText = `transform:translateY(${(1 - ring) * -60}px) scale(${0.7 + 0.3 * ring - 0.04 * (t > 13.6 && t < 13.75)});opacity:${Math.min(1, ring * 2)}`;
  $("lock").style.cssText = `opacity:${1 - open};transform:scale(${1 + open * 0.25});visibility:${open >= 1 ? "hidden" : "inherit"}`;
  const a = prog(t, 22.9, 0.6, "back"), g = prog(t, 23.75, 0.4, "in");
  $("photo").style.cssText = `opacity:${t > 22.9 && g < 1 ? 1 : 0};left:${980 + g * 520}px;top:${1200 - a * 330 + g * 60}px;transform:rotate(${-9 + a * 3 + g * 16}deg) scale(${1.35 * (1 - g * 0.85)})`;
  const c = touch ? (t - touch.t) / 0.5 : 2;
  if (touch) $("tap").style.cssText = `left:${touch.x}px;top:${touch.y}px;opacity:${c > 1 ? 0 : 1 - c ** 2};transform:scale(${0.5 + 0.9 * E.out(Math.min(1, c))})`;
  for (const m of crowd) {
    const k = prog(t, m.t, 0.6, "back"), bye = prog(t, 3.6 + m.i * 0.03, 0.45, "in") * (t < 10);
    m.box.style.cssText = `left:${m.x}px;top:${m.y + (1 - k) * 500 + bye * 600 - Math.abs(Math.sin((t - m.t) * Math.PI)) * 22 * (t > m.t + 0.5)}px;transform:translate(-50%,-50%) scale(${0.4 + 0.6 * k})`;
  }
}
const pages = () => [window, ...Object.values(hub.apps).map((a) => a.win)];
const settle = (ms = 0) => new Promise((ok) => __real.setTimeout(ok, ms));
async function frame(n, fps) {
  const dt = n ? 1000 / fps : 0;
  now = n / fps;
  for (const w of pages()) w.__time(dt);
  draw(now);
  let slow = false;
  while (next < events.length && events[next][0] <= now + 1e-6) (slow = true), await events[next++][1]();
  await settle(slow ? 25 : 0); // the app reads files and renders in real promises
  for (const w of pages()) w.__step(dt);
  draw(now);
}
window.addEventListener("load", () => (window.ready = ready));
async function ready() {
  await document.fonts.ready;
  for (let i = 0; i < 40; i++) { for (const w of pages()) w.__time(25), w.__step(25); await settle(5); }
  for (const w of pages()) await w.document.fonts.ready;
}
