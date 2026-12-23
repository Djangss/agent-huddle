// Films stage.html frame by frame with Chromium (DevTools protocol, no npm dependency) and ffmpeg.
//   node render.mjs --sheet 1,5,9 out.jpg     stills at these seconds, tiled in one image
//   node render.mjs out.mp4 [--fps 60]        the film (audio: score.wav beside this file, when present)
import { spawn, spawnSync } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";

const here = import.meta.dirname, dist = join(here, "../../huddled/dist");
const args = process.argv.slice(2);
const opt = (n) => { const i = args.indexOf(n); return i < 0 ? null : args.splice(i, 2)[1]; };
const sheet = opt("--sheet")?.split(",").map(Number), fps = +(opt("--fps") ?? 60), out = args[0];
if (!out) throw new Error("usage: render.mjs [--sheet s,s,…] [--fps n] <out>");
if (!existsSync(dist)) throw new Error("build the app first: pnpm -C huddled build");

const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".png": "image/png", ".woff2": "font/woff2" };
const css = readdirSync(join(dist, "assets")).filter((f) => f.endsWith(".css")).map((f) => `<link rel="stylesheet" href="/assets/${f}">`).join("");
const server = createServer((q, r) => {
  const p = normalize(new URL(q.url, "http://x").pathname);
  const file = p === "/" ? join(here, "stage.html") : p === "/app" ? join(dist, "index.html") : p === "/shim.js" || p === "/story.js" ? join(here, p) : p === "/logo.svg" ? join(here, "../../huddled/src-tauri/icons/icon.svg") : join(dist, p);
  if (!existsSync(file)) return r.writeHead(404).end();
  let b = readFileSync(file);
  if (p === "/") b = String(b).replace("<!--appcss-->", css);
  if (p === "/app") b = String(b).replace("<head>", '<head><script src="/shim.js"></script>');
  r.writeHead(200, { "content-type": MIME[extname(file)] ?? "application/octet-stream" }).end(b);
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const tmp = mkdtempSync(join(tmpdir(), "showcase-")), procs = [];

async function page(n) {
  const c = spawn(process.env.CHROMIUM ?? "chromium", ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${tmp}/p${n}`, "--hide-scrollbars", "--mute-audio", "--no-first-run", "--window-size=1920,1080", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  procs.push(c);
  const url = await new Promise((ok, no) => { let s = ""; c.stderr.on("data", (d) => { const m = (s += d).match(/ws:\/\/(\S+?)\//); if (m) ok(m[1]); }); c.on("exit", () => no(new Error("chromium stopped: " + s.slice(-400)))); });
  const t = (await (await fetch(`http://${url}/json`)).json()).find((x) => x.type === "page");
  const ws = new WebSocket(t.webSocketDebuggerUrl), wait = new Map();
  let id = 0;
  await new Promise((ok) => (ws.onopen = ok));
  const send = (method, params = {}) => new Promise((ok, no) => (wait.set(++id, [ok, no]), ws.send(JSON.stringify({ id, method, params }))));
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.method === "Runtime.consoleAPICalled" && d.params.type === "error") console.error("page:", ...d.params.args.map((a) => a.value ?? a.description));
    if (d.method === "Runtime.exceptionThrown") console.error("page:", d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
    if (d.id) { const [ok, no] = wait.get(d.id); wait.delete(d.id); d.error ? no(new Error(d.error.message)) : ok(d.result); }
  };
  const run = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/` });
  while (!(await run("document.readyState===\"complete\" && !!window.ready").catch(() => false))) await new Promise((ok) => setTimeout(ok, 50));
  await run("ready()");
  const shot = async () => Buffer.from((await send("Page.captureScreenshot", { format: "jpeg", quality: 95, optimizeForSpeed: true })).data, "base64");
  return { run, shot };
}
const ff = (a) => { const r = spawnSync("ffmpeg", ["-v", "error", "-y", ...a], { stdio: ["ignore", "inherit", "inherit"] }); if (r.status) throw new Error("ffmpeg failed"); };

try {
  const name = (i) => join(tmp, `f${String(i).padStart(5, "0")}.jpg`);
  if (sheet) {
    const p = await page(0);
    let n = 0;
    for (const [i, s] of sheet.entries()) {
      for (; n <= s * 60; n++) await p.run(`frame(${n}, 60)`);
      writeFileSync(name(i), await p.shot());
    }
    const cols = Math.min(3, sheet.length);
    ff(["-framerate", "1", "-i", join(tmp, "f%05d.jpg"), "-vf", `scale=${cols > 1 ? 840 : 1600}:-1,tile=${cols}x${Math.ceil(sheet.length / cols)}:padding=6`, "-frames:v", "1", "-q:v", "3", out]);
  } else {
    // Each browser plays the story from 0 and only photographs its own stretch, so the stretches join exactly.
    const W = 6, first = await page(0), total = Math.round((await first.run("DURATION")) * fps), size = Math.ceil(total / W);
    let done = 0;
    await Promise.all(Array.from({ length: W }, async (_, w) => {
      const p = w ? await page(w) : first;
      for (let n = 0; n < Math.min(total, (w + 1) * size); n++) {
        await p.run(`frame(${n}, ${fps})`);
        if (n < w * size) continue;
        writeFileSync(name(n), await p.shot());
        if (++done % 600 === 0) console.log(`${done}/${total}`);
      }
    }));
    const wav = join(here, "score.wav");
    ff(["-framerate", `${fps}`, "-i", join(tmp, "f%05d.jpg"), ...(existsSync(wav) ? ["-i", wav, "-c:a", "aac", "-b:a", "192k", "-shortest"] : []), "-c:v", "libx264", "-preset", "slow", "-crf", "18", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", out]);
  }
} finally {
  for (const c of procs) c.kill();
  server.close();
  await new Promise((ok) => setTimeout(ok, 300));
  rmSync(tmp, { recursive: true, force: true, maxRetries: 5 });
}
