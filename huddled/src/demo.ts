// Demo mode (huddled started with HUDDLE_DEMO=1, see huddle_core::demo): plays scripted clicks with a fake
// cursor so scripts/record-demo can film the widget without a mouse. Paired with `huddle-sim --demo`, which
// raises the cards these steps wait for. Never loaded otherwise.
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const q = (sel: string, text = "") => [...document.querySelectorAll<HTMLElement>(sel)].find((e) => e.textContent?.includes(text) && e.offsetParent);
async function until(sel: string, text = "") {
  for (;;) {
    const e = q(sel, text);
    if (e) return e;
    await sleep(100);
  }
}

const dot = document.createElement("div");
const style = document.createElement("style");
// Opaque page: the window's transparent margin would otherwise film the desktop behind the widget.
style.textContent = `html,body{background:#141414!important}.demo-dot{position:fixed;left:0;top:0;width:16px;height:16px;margin:-8px 0 0 -8px;border-radius:50%;background:#fff;border:2px solid #111;opacity:.9;z-index:99;pointer-events:none;transition:transform 350ms ease-in-out}
.panel{height:calc(100vh - 16px)!important}.md .code.demo-hover :is(.copy,.run){opacity:1}.demo-dot.tap{animation:demo-tap 300ms ease-out}@keyframes demo-tap{50%{box-shadow:0 0 0 10px #fff6}}`;
dot.className = "demo-dot";
document.head.append(style);
document.body.append(dot);
let at = { x: 300, y: 500 };
dot.style.transform = `translate(${at.x}px,${at.y}px)`;

// Glide the fake cursor and feed the same path to the mascots' gaze (it listens to window pointermove).
async function move(x: number, y: number) {
  dot.style.transform = `translate(${x}px,${y}px)`;
  const from = at;
  for (let i = 1; i <= 8; i++) {
    const k = i / 8;
    window.dispatchEvent(new PointerEvent("pointermove", { clientX: from.x + (x - from.x) * k, clientY: from.y + (y - from.y) * k }));
    await sleep(50);
  }
  at = { x, y };
}

async function click(sel: string, text = "", hold = 0) {
  const e = await until(sel, text);
  await sleep(hold); // let viewers read the target first
  await point(e);
  dot.classList.add("tap");
  await sleep(150);
  e.click();
  dot.classList.remove("tap");
  await sleep(150);
}

async function point(e: HTMLElement) {
  const r = e.getBoundingClientRect();
  await move(r.left + Math.min(r.width / 2, 40), r.top + r.height / 2);
}

// Paired with `huddle-sim --demo` (STORY): each step waits for what the sim raises. Beats as in the launch film
// (docs/video/agent-huddle-launch.script.ts).
export async function runDemo() {
  await click(".allow", "Allow", 1500); // permission: Allow
  // The answered card turns back into a row at once, so thank its mascot there: a pet, and a heart floats up.
  const pet = (await until(".row", "Auth refactor")).querySelector<HTMLElement>(".m")!;
  await point(pet);
  pet.click();
  await click(".ask label", "This week", 1000); // question: pick, Send
  await click(".send", "", 300);
  for (const t of ["Read the new setup page", "Open the preview on a phone", "Approve the screenshots"]) await click(".todo label", t, 450); // For you
  await click(".todo button", "Verified", 400);
  await click(".row[data-state=done] .name", "pixel-forge", 500); // the detail: hover the command, Copy
  const code = await until(".md .code");
  await point(code);
  code.classList.add("demo-hover"); // the fake cursor does not trigger :hover
  await sleep(900);
  const copy = code.querySelector<HTMLElement>(".copy")!;
  await point(copy);
  copy.click();
  copy.classList.add("done"); // a scripted click is not a user gesture: the clipboard may refuse, show the tick anyway
  await sleep(1200);
  await click(".sub.fin", "", 900); // a finished subagent: its full report in the bubble
  await sleep(2000);
  await click(".sub.on");
  await sleep(600);
  await click("button[title=Back]");
  await move(300, 500); // the last agents finish, everyone yawns (the sim times it)
}
