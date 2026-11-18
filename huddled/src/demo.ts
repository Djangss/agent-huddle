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
.panel{height:calc(100vh - 16px)!important}.demo-dot.tap{animation:demo-tap 300ms ease-out}@keyframes demo-tap{50%{box-shadow:0 0 0 10px #fff6}}`;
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

// Type into a Svelte-bound field one key at a time.
async function type(e: HTMLInputElement, text: string) {
  for (let i = 1; i <= text.length; i++) {
    e.value = text.slice(0, i);
    e.dispatchEvent(new Event("input", { bubbles: true }));
    await sleep(55);
  }
}

// Settings inputs listen to `change`; a color input is never clicked (it would open the native picker).
function change(e: HTMLInputElement, v: string) {
  e.value = v;
  e.dispatchEvent(new Event("change", { bubbles: true }));
}

// Paired with `huddle-sim --demo` (STORY): each step waits for what the sim raises. Beats as in docs/video/scenario.md.
export async function runDemo() {
  await click(".allow", "Allow", 1500); // 2. permission: Allow
  // The answered card turns back into a row at once, so thank its mascot there: a pet, and a heart floats up.
  const pet = (await until(".row", "atlas")).querySelector<HTMLElement>(".m")!;
  await point(pet);
  pet.click();
  await click(".allow.risky", "Allow", 900); // 3. risky: the first click arms
  await sleep(600);
  await click(".allow.risky", "Confirm");
  await click(".pills button", "Always", 1300); // recurring command: allow it for good
  await click(".ask label", "This week", 1000); // 4. question: pick, Send
  await click(".send", "", 300);
  const field = (await until(".reply input")) as HTMLInputElement; // plain-text question: Reply
  await sleep(700);
  await point(field);
  await type(field, "Yes, add them");
  await click(".reply button", "Send", 300);
  await sleep(500);
  await click(".row .name", "pixel-forge"); // 5. detail: big mascot, markdown bubble, progress ring
  await click(".sub.fin", "", 900); // 6. a finished subagent: its full report in the bubble
  await sleep(2300);
  await click(".sub.on");
  await sleep(700);
  await click("button[title=Back]");
  await click("button[title=Menu]", "", 300); // 7. digest, then Recent with Resume (pointed at, never clicked)
  await click("button[title='Summarize all']");
  await until(".digest .row");
  await sleep(1700);
  await click("button[title=Back]");
  await click("button[title=Menu]");
  await click("button[title='Recent sessions']");
  await point(await until(".recent button", "Resume"));
  await sleep(1200);
  await click("button[title=Back]");
  await sleep(300); // 8. the last agent finishes, everyone yawns (the sim times it)
  while (q("[data-state=working], [data-state=waiting]")) await sleep(100);
  await sleep(2600);
  await click("button[title=Menu]"); // 9. settings: sizes (pointed at only: the capture region is fixed), volume, accent
  await click("button[title=Settings]");
  for (const z of ["Compact", "Wide", "Huge"]) {
    await point(await until(".seg button", z));
    await sleep(300);
  }
  const vol = (await until(".settings .item", "Volume")).querySelector("input")!; // not Scale: it would re-zoom the widget
  await point(vol);
  for (const v of ["0.7", "0.8", "0.9"]) {
    change(vol, v);
    await sleep(250);
  }
  const color = (await until(".settings input[type=color]")) as HTMLInputElement;
  await point(color);
  await sleep(300);
  change(color, "#4da3ff");
  await sleep(1700);
  change(color, "#d4f53c");
  await sleep(900);
  await move(300, 500);
}
