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
style.textContent = `.demo-dot{position:fixed;left:0;top:0;width:16px;height:16px;margin:-8px 0 0 -8px;border-radius:50%;background:#fff;border:2px solid #111;opacity:.9;z-index:99;pointer-events:none;transition:transform 350ms ease-in-out}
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
  const r = e.getBoundingClientRect();
  await move(r.left + Math.min(r.width / 2, 40), r.top + r.height / 2);
  dot.classList.add("tap");
  await sleep(150);
  e.click();
  dot.classList.remove("tap");
  await sleep(150);
}

export async function runDemo() {
  await sleep(300);
  await click(".allow", "Allow", 1200); // 2. permission
  await click(".ask label", "Bold claim", 600); // 3. question
  await click(".send");
  await click(".allow.risky", "Allow", 500); // 4. risky command: second click
  await sleep(500);
  await click(".allow.risky", "Confirm");
  await click(".allow", "Approve", 700); // plan
  await until(".card", "Friday"); // 5. plain-text question (Reply tag)
  await sleep(600);
  await click(".row .name", "pixel-forge"); // 6. detail view
  await sleep(700);
  await click(".sub-row");
  await sleep(800);
  await click("button[title=Back]");
  await click("button[title=Menu]"); // 7. filter (in the ⋯ menu), voice section
  await click("button[title='Needs me']");
  await sleep(600);
  await click("button[title=Menu]");
  await click("button[title='Needs me']");
  await click(".section", "Voice agents");
  await sleep(600);
  await click(".section", "Voice agents");
  await click("button[title=Menu]");
  await click("button[title='New session']"); // picker
  await sleep(600);
  await click("button[title=Back]");
  await click("button[title=Menu]");
  await click("button[title='Summarize all']"); // digest
  await until(".digest .row");
  await sleep(1200);
  await click("button[title=Back]");
}
