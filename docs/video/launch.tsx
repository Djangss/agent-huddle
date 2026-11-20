// Agent Huddle launch film (docs/video/agent-huddle-launch.script.ts). No voice: on-screen text carries the story.
// Render: raea render docs/video/launch.tsx -o docs/video/out/launch.mp4 --quality master
// media/ is not committed; to rebuild it (from the repo root):
//   scripts/record-demo --capture                                  # media/capture.mp4, the real widget
//   cp huddled/src/assets/fonts/{InterVariable,JetBrainsMono-Regular}.woff2 docs/video/media/fonts/
//   cp huddled/src-tauri/icons/icon.svg docs/video/media/brand/logo.svg
//   cd docs/video && raea sounds get vcsl/marimba --notes C3,E3,G#3,C4,E4,G#4,C5,E5 && raea sounds get vcsl/glockenspiel
//     --notes C5,E5,G#5,C6,E6 && raea sounds get vcsl/vibraphone --notes C3,E3,G#3,C4,E4,G#4,C5
//     && raea sounds get vcsl/shaker-small && raea sounds get vcsl/claps && raea sounds get vcsl/bass-drum-2
// blobs.json: node docs/video/scripts/blobs.mjs (run from huddled/, see its header). The TokenSynth takes are made on
// the first render and picked by instruments.gen.json (candidates.tsx, then tools/tokensynth/curate.py).
import { AbsoluteFill, Composition, Easing, Freeze, Img, Mix, Sequence, Video, interpolate, registerRoot, staticFile, useCurrentFrame } from "raea";
import capture from "./media/capture.mp4";
import BLOBS from "./blobs.json";
import "./score"; // the music: Tone instruments scheduled from frame 0
import { css } from "./styles.gen";

const FPS = 30;
const W = 1920;
const H = 1080;
const LIME = "#d4f53c";
const INK = "#0e0e0e";
const TEXT = "#f2f2f2";
const MUTED = "#9a9a9a";
const SANS = "Inter, sans-serif";
const MONO = "JetBrains Mono, monospace";
const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;
const OUT = Easing.out(Easing.cubic);
const OUT5 = Easing.out(Easing.poly(5));
const IO = Easing.inOut(Easing.cubic);
const IN = Easing.in(Easing.cubic);
/** value at frame f along keys [frame, value][] with one easing per segment (default in-out). */
const keys = (f: number, k: [number, number][], ease = IO) =>
  interpolate(f, k.map((x) => x[0]), k.map((x) => x[1]), { ...clamp, easing: ease });
const mix = (a: string, b: string, t: number) => {
  const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [x, y] = [p(a), p(b)];
  return `rgb(${x.map((v, i) => Math.round(v + (y[i] - v) * t)).join(",")})`;
};
/** a damped spring from 0 to 1 over t frames (overshoots once, settles). */
const spring = (t: number, k = 0.28, damp = 0.16) => (t <= 0 ? 0 : 1 - Math.exp(-damp * t) * Math.cos(k * t));

// ---------- scene lengths (frames) ----------
const LEN = { hook: 150, problem: 120, reveal: 150, perm: 165, ask: 150, todo: 150, detail: 165, subs: 150, payoff: 165, end: 120 }; // all on the beat (120 bpm: 15 frames), so every cut lands on one
const AT: Record<keyof typeof LEN, number> = {} as never;
{
  let t = 0;
  for (const k of Object.keys(LEN) as (keyof typeof LEN)[]) (AT[k] = t), (t += LEN[k]);
}
const TOTAL = Object.values(LEN).reduce((a, b) => a + b, 0);

// ---------- the crew: Blobatars drawn by blobatar, rendered here so the eyes can move ----------
type El = { tag: string; attrs: Record<string, string>; kids: El[] };
type Name = keyof typeof BLOBS;
type Face = "idle" | "happy" | "love" | "sleepy" | "surprised" | "wink" | "smug";
// The demo's four sessions, in the widget's order; seeded from their session ids, so these are the capture's own faces.
const CREW: { name: Name; project: string; nick: string }[] = [
  { name: "sim-0", project: "atlas", nick: "Pip" },
  { name: "sim-3", project: "atlas", nick: "Lumi" },
  { name: "sim-1", project: "pixel-forge", nick: "Dot" },
  { name: "sim-2", project: "notes", nick: "Ziggy" },
];
const NEED = 0; // Pip asks the permission
const camel = (k: string) => k.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
function draw(e: El, i: number, opt: { head?: string; gaze: [number, number]; blink: number; depth: number; fills: string[] }): JSX.Element {
  const a: Record<string, string> = Object.fromEntries(Object.entries(e.attrs).map(([k, v]) => [camel(k), v]));
  const isFill = e.tag === "g" && a.fill;
  if (isFill) opt.fills.push(a.fill);
  const head = isFill && opt.fills.length === 1;
  const eyes = isFill && opt.fills.length === 2;
  if (head && opt.head) a.fill = opt.head;
  const kids = e.kids.map((k, j) => draw(k, j, opt));
  if (eyes) {
    // gaze: the eye group slides; blink: squash it toward the eye line (y ~ 48)
    const s = 1 - 0.9 * opt.blink;
    return <g key={i} transform={`translate(${opt.gaze[0]} ${opt.gaze[1] + 48 * (1 - s)}) scale(1 ${s})`}><g {...a}>{kids}</g></g>;
  }
  const Tag = e.tag as "g";
  return <Tag key={i} {...a}>{kids}</Tag>;
}
function Blob({ name, face = "idle", size, head, gaze = [0, 0], blink = 0, style }: { name: Name; face?: Face; size: number; head?: string; gaze?: [number, number]; blink?: number; style?: React.CSSProperties }) {
  const tree = (BLOBS[name] as Record<Face, El[]>)[face];
  const opt = { head, gaze, blink, depth: 0, fills: [] as string[] };
  return (
    <svg viewBox="0 0 100 100" width={size} height={size} style={{ overflow: "visible", ...style }}>
      {tree.map((e, i) => draw(e, i, opt))}
    </svg>
  );
}
const headOf = (name: Name) => (BLOBS[name] as Record<Face, El[]>).idle.find((e) => e.attrs.fill)?.attrs.fill ?? "#888";
/** blink once every ~3.5 s, offset per index, 6 frames long */
const blinkAt = (f: number, i: number) => {
  const p = (f + i * 37) % 105;
  return p < 3 ? p / 3 : p < 6 ? (6 - p) / 3 : 0;
};

// ---------- type ----------
/** Big kinetic headline: each word rises out of its own mask, staggered; leaves upward at `out`. */
function Headline({ text, at, out, size = 120, x, y, w = 1400, align = "left", accent = [] }: { text: string; at: number; out?: number; size?: number; x: number; y: number; w?: number; align?: "left" | "center"; accent?: string[] }) {
  const f = useCurrentFrame();
  const words = text.split(" ");
  return (
    <div style={{ position: "absolute", left: x, top: y, width: w, display: "flex", flexWrap: "wrap", justifyContent: align === "center" ? "center" : "flex-start", columnGap: size * 0.26, rowGap: size * 0.02, fontFamily: SANS, fontWeight: 800, fontSize: size, lineHeight: 1.08, letterSpacing: -size * 0.035, color: TEXT }}>
      {words.map((wd, i) => {
        const inY = keys(f, [[at + i * 3, 1.1], [at + i * 3 + 14, 0]], OUT5);
        const outY = out == null ? 0 : keys(f, [[out + i * 2, 0], [out + i * 2 + 10, -1.1]], IN);
        return (
          <span key={i} style={{ display: "flex", overflow: "hidden", paddingBottom: size * 0.12, marginBottom: -size * 0.12 }}>
            <span style={{ display: "flex", opacity: inY > 1.05 || outY < -1.05 ? 0 : 1, transform: `translateY(${(inY + outY) * 100}%)`, color: accent.includes(wd.replace(/[.,]/g, "")) ? LIME : TEXT }}>{wd}</span>
          </span>
        );
      })}
    </div>
  );
}
function Sub({ text, at, out, x, y, w = 1200, size = 44, align = "left", color = MUTED, mono = false }: { text: string; at: number; out?: number; x: number; y: number; w?: number; size?: number; align?: "left" | "center"; color?: string; mono?: boolean }) {
  const f = useCurrentFrame();
  const o = keys(f, [[at, 0], [at + 10, 1]], OUT) * (out == null ? 1 : keys(f, [[out, 1], [out + 8, 0]], IN));
  const dy = keys(f, [[at, 24], [at + 14, 0]], OUT5);
  return <div style={{ position: "absolute", left: x, top: y, width: w, textAlign: align, fontFamily: mono ? MONO : SANS, fontWeight: mono ? 400 : 500, fontSize: size, lineHeight: 1.3, color, opacity: o, transform: `translateY(${dy}px)` }}>{text}</div>;
}
/** small mono pill pinned to a UI part */
function Label({ text, at, out, x, y, dot = LIME }: { text: string; at: number; out?: number; x: number; y: number; dot?: string }) {
  const f = useCurrentFrame();
  const o = keys(f, [[at, 0], [at + 8, 1]], OUT) * (out == null ? 1 : keys(f, [[out, 1], [out + 6, 0]], IN));
  const s = keys(f, [[at, 0.85], [at + 10, 1]], OUT5);
  return (
    <div style={{ position: "absolute", left: x, top: y, display: "flex", alignItems: "center", gap: 12, padding: "10px 20px", borderRadius: 999, background: "rgba(20,20,20,0.86)", border: "1px solid #333", fontFamily: MONO, fontSize: 26, color: TEXT, opacity: o, transform: `scale(${s})`, transformOrigin: "0% 50%" }}>
      <div style={{ width: 12, height: 12, borderRadius: 6, background: dot }} />
      {text}
    </div>
  );
}

// ---------- 1. hook: the crew ----------
function Hook() {
  const f = useCurrentFrame();
  const SIZE = 220, GAP = 44, X0 = (W - (CREW.length * SIZE + (CREW.length - 1) * GAP)) / 2, Y = 430;
  const FLUSH = 78; // the middle one needs you
  const cx = (i: number) => X0 + i * (SIZE + GAP) + SIZE / 2;
  // camera: slow push, then a hard push into the lime one (FULL: it fills the lens into the next shot)
  const s = keys(f, [[0, 1], [120, 1.1], [150, 9]], Easing.in(Easing.quad));
  const ox = keys(f, [[120, 0], [150, cx(NEED) - W / 2]], IN);
  const oy = keys(f, [[120, 0], [150, Y + SIZE / 2 - H / 2]], IN);
  return (
    <AbsoluteFill style={{ background: INK }}>
      <AbsoluteFill style={{ transform: `scale(${s}) translate(${-ox}px, ${-oy}px)`, transformOrigin: `${W / 2}px ${H / 2}px` }}>
        {CREW.map((c, i) => {
          const t0 = 6 + i * 7;
          const drop = spring(f - t0, 0.3, 0.2);
          const land = keys(f, [[t0 + 7, 0], [t0 + 10, 1], [t0 + 18, 0]], OUT);
          const breathe = Math.sin((f + i * 20) / 14) * 0.02;
          const lime = i === NEED ? keys(f, [[FLUSH, 0], [FLUSH + 5, 1]], OUT) : 0;
          // the others turn their eyes to the middle one
          const look = i === NEED ? 0 : keys(f, [[FLUSH + 2, 0], [FLUSH + 6, 1]], OUT5);
          const gaze: [number, number] = [Math.sign(2 - i) * 7 * look, -1.5 * look];
          const hop = i === NEED ? -keys(f, [[FLUSH, 0], [FLUSH + 5, 26], [FLUSH + 14, 0]], OUT) : 0;
          return (
            <div key={c.name} style={{ position: "absolute", left: X0 + i * (SIZE + GAP), top: Y + (1 - drop) * -900 + hop, width: SIZE, height: SIZE, transform: `scale(${1 + land * 0.12 + breathe}, ${1 - land * 0.14 - breathe})`, transformOrigin: "50% 100%" }}>
              <Blob name={c.name} size={SIZE} face={i === NEED && lime > 0.5 ? "surprised" : "idle"} head={i === NEED && lime > 0 ? mix(headOf(c.name), LIME, lime) : undefined} gaze={gaze} blink={look > 0.1 && look < 0.9 ? 0 : blinkAt(f, i)} />
            </div>
          );
        })}
        {/* the "!" bubble over the one that needs you */}
        {(() => {
          const p = spring(f - FLUSH - 2, 0.35, 0.22);
          return (
            <div style={{ position: "absolute", left: cx(NEED) + 46, top: Y - 70, width: 76, height: 76, borderRadius: 38, background: LIME, color: INK, fontFamily: SANS, fontWeight: 900, fontSize: 52, display: "flex", alignItems: "center", justifyContent: "center", transform: `scale(${p})`, opacity: f > FLUSH ? 1 : 0 }}>!</div>
          );
        })()}
        {CREW.map((c, i) => (
          <Sub key={c.name} text={c.project} at={14 + i * 7} x={X0 + i * (SIZE + GAP) - 20} y={Y + SIZE + 28} w={SIZE + 40} size={26} align="center" mono />
        ))}
        <Headline text="You run four agents." at={22} out={68} x={60} y={170} w={W - 120} align="center" size={104} />
        <Headline text="One needs you. Everyone looks." at={82} x={60} y={170} w={W - 120} align="center" size={104} accent={["needs", "you"]} />
      </AbsoluteFill>
    </AbsoluteFill>
  );
}

// ---------- 2. problem: the buried tab ----------
const LOG = [
  "✓ compiled 214 modules", "› running cargo check", "  Compiling huddle-core v0.1.0", "✓ 64 tests passed", "› reading src/app.ts",
  "› editing src/routes/api.ts", "✓ lint clean", "› git diff --stat", "  3 files changed, 41 insertions(+)", "› searching for \"useSession\"",
  "✓ build ok (2.1 s)", "› writing docs/setup.md", "› running pnpm test", "  PASS src/md.test.ts", "› fetching issue #42",
];
function Terminal({ i, f, prompt }: { i: number; f: number; prompt?: boolean }) {
  const scroll = Math.floor((f + i * 11) / 5);
  const lines = Array.from({ length: 11 }, (_, k) => LOG[(scroll + k + i * 3) % LOG.length]);
  return (
    <div style={{ width: 760, height: 470, borderRadius: 14, background: "#151515", border: `1px solid ${prompt ? "#5a6620" : "#2c2c2c"}`, boxShadow: "0 40px 90px rgba(0,0,0,0.65)", overflow: "hidden", fontFamily: MONO, fontSize: 19, color: "#8d8d8d" }}>
      <div style={{ height: 40, display: "flex", alignItems: "center", gap: 8, padding: "0 16px", background: "#1d1d1d", borderBottom: "1px solid #2a2a2a" }}>
        {["#ff5f57", "#febc2e", "#28c840"].map((c) => <div key={c} style={{ width: 12, height: 12, borderRadius: 6, background: c, opacity: 0.7 }} />)}
        <div style={{ marginLeft: 12, color: "#bdbdbd", fontSize: 17 }}>{`claude — ${CREW[i % CREW.length].project}`}</div>
      </div>
      <div style={{ padding: "14px 20px", display: "flex", flexDirection: "column", gap: 6 }}>
        {(prompt ? lines.slice(0, 7) : lines).map((l, k) => <div key={k} style={{ whiteSpace: "nowrap", color: l.startsWith("✓") ? "#7fb069" : undefined }}>{l}</div>)}
        {prompt && (
          <>
            <div style={{ marginTop: 10, color: TEXT }}>Allow <span style={{ color: LIME }}>Bash(npm test)</span>?</div>
            <div style={{ display: "flex", alignItems: "center", gap: 10, color: TEXT }}>
              (y/n) <div style={{ width: 12, height: 24, background: LIME, opacity: Math.floor(f / 15) % 2 ? 0.2 : 1 }} />
            </div>
          </>
        )}
      </div>
    </div>
  );
}
function Problem() {
  const f = useCurrentFrame();
  // pull back out of the lime cursor (it filled the lens at the end of the hook), then orbit right through the stack
  const s = keys(f, [[0, 16], [28, 1.0], [120, 0.9]], OUT5);
  const ry = keys(f, [[0, 0], [120, -24]], IO);
  const lime = keys(f, [[0, 1], [8, 0]], OUT); // the lens is still lime on the first frames
  const PROMPT = 3; // tab four
  const spread = keys(f, [[10, 0], [44, 1]], OUT5);
  const k = keys(f, [[0, 1], [30, 0]], OUT5); // 1: the prompt's cursor (-290, 65 in the stage) sits on the frame's centre
  // a stage anchored at the frame's centre: the prompt window's cursor sits on CC, where the lime blob was
  return (
    <AbsoluteFill style={{ background: INK, perspective: 1700 }}>
      <div style={{ position: "absolute", left: W / 2 + 290 * k, top: H / 2 - 40 - 65 * k, width: 0, height: 0, transform: `scale(${s}) rotateY(${ry}deg)`, transformOrigin: "-290px 65px", transformStyle: "preserve-3d" }}>
        {Array.from({ length: 8 }, (_, i) => {
          const d = i - PROMPT;
          const depth = 1 - Math.abs(d) * 0.07 * spread;
          return (
            <div key={i} style={{ position: "absolute", left: -380 + d * 105 * spread, top: -235 + d * 22 * spread, transform: `scale(${depth})`, opacity: i === PROMPT ? 1 : keys(f, [[10, 0], [30, 0.8 - Math.abs(d) * 0.08]], OUT), zIndex: 10 - Math.abs(d) }}>
              <Terminal i={i} f={f} prompt={i === PROMPT} />
            </div>
          );
        })}
      </div>
      <AbsoluteFill style={{ background: LIME, opacity: lime }} />
      <Label text={`waiting 00:${String(12 + Math.floor(f / FPS)).padStart(2, "0")}`} at={34} x={W / 2 + 120} y={H / 2 + 160} />
      <Headline text="Without it, it waits in tab four." at={40} x={110} y={880} w={1700} size={96} accent={["four."]} />
    </AbsoluteFill>
  );
}

// ---------- shared props of the loop ----------
const PINK = "#ff8fbf";
const seeded = (i: number) => {
  const x = Math.sin(i * 12.9898) * 43758.5453;
  return x - Math.floor(x);
};
/** an arc from a to b, t 0..1, peaking `h` px above the straight line */
const arc = (a: [number, number], b: [number, number], t: number, h: number): [number, number] => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - h * 4 * t * (1 - t)];
function Cursor({ x, y, press = 0 }: { x: number; y: number; press?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={44} height={44} style={{ position: "absolute", left: x - 6, top: y - 4, transform: `scale(${1 - press * 0.18})`, transformOrigin: "20% 15%", overflow: "visible" }}>
      <path d="M4 2 L4 19 L8.5 15 L11.5 22 L14.5 20.8 L11.6 14 L18 14 Z" fill="#fff" stroke="#111" strokeWidth={1.4} strokeLinejoin="round" />
    </svg>
  );
}
/** cursor that glides from `from` to `to` over [t0, t1] and presses at `click` */
function Glide({ f, from, to, t0, t1, click }: { f: number; from: [number, number]; to: [number, number]; t0: number; t1: number; click: number }) {
  const t = keys(f, [[t0, 0], [t1, 1]], IO);
  const p = arc(from, to, t, 60);
  const press = keys(f, [[click - 2, 0], [click, 1], [click + 5, 0]], OUT);
  return <Cursor x={p[0]} y={p[1]} press={press} />;
}
function Heart({ x, y, s, color = PINK, rot = 0, o = 1 }: { x: number; y: number; s: number; color?: string; rot?: number; o?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={s} height={s} style={{ position: "absolute", left: x - s / 2, top: y - s / 2, transform: `rotate(${rot}deg)`, opacity: o, overflow: "visible" }}>
      <path d="M12 21s-7.5-4.6-9.6-9.2C.9 8.4 3 4.5 6.7 4.5c2.1 0 3.5 1.2 4.3 2.4.8-1.2 2.2-2.4 4.3-2.4 3.7 0 5.8 3.9 4.3 7.3C19.5 16.4 12 21 12 21z" fill={color} />
    </svg>
  );
}
/** speech bubble with a tail toward its speaker (bottom-left) */
function Bubble({ text, x, y, w, at, f, size = 44 }: { text: string; x: number; y: number; w: number; at: number; f: number; size?: number }) {
  const s = spring(f - at, 0.32, 0.2);
  return (
    <div style={{ position: "absolute", left: x, top: y, width: w, padding: "26px 34px", borderRadius: 34, background: TEXT, color: INK, fontFamily: SANS, fontWeight: 700, fontSize: size, lineHeight: 1.15, transform: `scale(${s})`, transformOrigin: "8% 100%", opacity: f >= at ? 1 : 0 }}>
      {text}
      <div style={{ position: "absolute", left: 40, bottom: -18, width: 40, height: 40, background: TEXT, transform: "rotate(45deg)", borderRadius: 6 }} />
    </div>
  );
}
/** a Blobatar standing at (x, y) top-left, with a spring scale-in at `at`, breathing */
function Char({ name, face = "idle", x, y, size, f, at = -99, head, gaze, i = 0, squash = 0, rot = 0 }: { name: Name; face?: Face; x: number; y: number; size: number; f: number; at?: number; head?: string; gaze?: [number, number]; i?: number; squash?: number; rot?: number }) {
  const s = spring(f - at, 0.3, 0.19);
  const br = Math.sin((f + i * 20) / 14) * 0.018;
  return (
    <div style={{ position: "absolute", left: x, top: y, width: size, height: size, transform: `rotate(${rot}deg) scale(${s * (1 + br + squash * 0.12)}, ${s * (1 - br - squash * 0.14)})`, transformOrigin: "50% 100%" }}>
      <Blob name={name} size={size} face={face} head={head} gaze={gaze} blink={blinkAt(f, i)} />
    </div>
  );
}
function Head({ text, at, out, sub, y = 90, w = 1700 }: { text: string; at: number; out?: number; sub?: string; y?: number; w?: number }) {
  return (
    <>
      <Headline text={text} at={at} out={out} x={110} y={y} w={w} size={w < 1200 ? 80 : 96} />
      {sub && <Sub text={sub} at={at + 14} out={out} x={116} y={y + (w < 1200 ? 100 : 122)} w={Math.min(w, 1200)} size={40} />}
    </>
  );
}

// ---------- the widget: the real capture (scripts/record-demo --capture), at its native pixels ----------
// The capture is the window (620x918) with the panel in a 12 px margin; the film crops to the panel.
const PANEL = { w: 596, h: 894, x: 1190, y: 93 };
const SLOT = 60; // a card's mascot, px
// where each crew member's mascot sits (panel px, top-left) in the list at 6.2 s and, all done, at 44 s
const SLOTS_AT: Record<number, [number, number][]> = {
  6.2: [[33, 121], [35, 225], [35, 373], [35, 532]],
  44: [[33, 121], [35, 222], [33, 394], [35, 566]],
};
/** The capture from `at` seconds: frozen there, or playing on. `hide` masks those crew members' mascots (they are
 *  still on their way in); a frozen frame also hides the demo's resting cursor. */
function Widget({ at, play = false, hide = [], mask }: { at: number; play?: boolean; hide?: number[]; mask?: [number, number, number, number] }) {
  const slots = SLOTS_AT[at] ?? SLOTS_AT[6.2];
  const video = <Video src={capture} startFrom={Math.round(at * FPS)} muted style={{ position: "absolute", left: -12, top: -12, width: 620, height: 918 }} />;
  return (
    <div style={{ position: "relative", width: PANEL.w, height: PANEL.h, borderRadius: 24, overflow: "hidden", background: "#191919", boxShadow: "0 60px 140px rgba(0,0,0,0.7)" }}>
      {play ? video : <Freeze frame={0}>{video}</Freeze>}
      {hide.map((i) => <div key={i} style={{ position: "absolute", left: slots[i][0] - 4, top: slots[i][1] - 4, width: SLOT + 8, height: SLOT + 8, borderRadius: 14, background: "#242424" }} />)}
      {mask && <div style={{ position: "absolute", left: mask[0], top: mask[1], width: mask[2], height: mask[3], borderRadius: 16, background: "#242326" }} />}
      {!play && <div style={{ position: "absolute", left: 453 - 12 - 16, top: 752 - 12 - 16, width: 32, height: 32, borderRadius: 16, background: "#191919" }} />}
    </div>
  );
}
const slotXY = (i: number, s = 1, ox = PANEL.x, oy = PANEL.y, at = 6.2): [number, number] => [ox + SLOTS_AT[at][i][0] * s, oy + SLOTS_AT[at][i][1] * s];

// ---------- 3. the crew to the rescue, the reveal ----------
function Reveal() {
  const f = useCurrentFrame();
  // five terminals left in the fan; each mascot bounces up under one and knocks it away
  const TX = [300, 680, 1060, 1440];
  return (
    <AbsoluteFill style={{ background: INK, perspective: 1800 }}>
      {TX.map((x, i) => {
        const hit = 16 + i * 6;
        const t = Math.max(0, f - hit);
        const fall = t * t * 1.6;
        return (
          <div key={i} style={{ position: "absolute", left: x - 160, top: 300 + (i % 2) * 40 + fall, transform: `rotate(${(i % 2 ? 1 : -1) * t * 2.2}deg) scale(0.62)`, transformOrigin: "50% 100%", opacity: keys(f, [[hit + 3, 1], [hit + 11, 0]], OUT) }}>
            <Terminal i={i} f={f} prompt={i === 2} />
          </div>
        );
      })}
      {/* the widget builds on the right; the crew hops in, each to its card */}
      <div style={{ position: "absolute", left: PANEL.x, top: PANEL.y, transform: `scale(${keys(f, [[44, 0.85], [70, 1]], OUT5)}) rotateY(${keys(f, [[44, -18], [150, -6]], OUT)}deg)`, opacity: keys(f, [[44, 0], [56, 1]], OUT) }}>
        <Widget at={6.2} hide={CREW.map((_, i) => i).filter((i) => f < 74 + i * 8 + 21)} />
      </div>
      {CREW.map((c, i) => {
        const up = 4 + i * 6; // bounce up from below the frame, under its terminal
        const bx = TX[i] - 60, by = 760;
        const hop = 74 + i * 8; // then hop into its card
        const t = keys(f, [[hop, 0], [hop + 22, 1]], IO);
        const [x, y] = arc([bx, by - spring(f - up, 0.3, 0.2) * 0 ], slotXY(i), t, 260);
        const size = 170 + (SLOT - 170) * t;
        const rise = (1 - spring(f - up, 0.3, 0.2)) * 500;
        const squash = keys(f, [[up + 8, 0], [up + 11, 1], [up + 18, 0]], OUT) + keys(f, [[hop + 20, 0], [hop + 23, 1], [hop + 30, 0]], OUT);
        return <Char key={c.name} name={c.name} face={t > 0 && t < 1 ? "happy" : "idle"} x={x} y={y + (t > 0 ? 0 : rise)} size={size} f={f} i={i} squash={squash} />;
      })}
      <Img src={staticFile("brand/logo.svg")} style={{ position: "absolute", left: 120, top: 360, width: 110, height: 110, transform: `scale(${spring(f - 96)})` }} />
      <Headline text="Agent Huddle" at={100} x={110} y={500} w={1000} size={150} />
      <Sub text="Every agent, at a glance." at={104} x={118} y={690} w={1000} size={48} />
    </AbsoluteFill>
  );
}

// ---------- 4. permission: a mascot pops out of its card; hearts ----------
function Permission() {
  const f = useCurrentFrame();
  const out = spring(f - 4, 0.24, 0.17); // pops out of the big card toward camera
  const [sx, sy] = slotXY(NEED);
  const x = sx + (150 - sx) * out, y = sy + (470 - sy) * out, size = SLOT + (380 - SLOT) * out;
  const CLICK = 82;
  const loved = f >= CLICK + 2;
  const hop = -keys(f, [[CLICK + 2, 0], [CLICK + 8, 40], [CLICK + 18, 0]], OUT);
  // hearts burst from the mascot, then one big heart fills the lens
  const cx = 150 + 190, cy = 470 + 190;
  const fill = keys(f, [[138, 0], [165, 1]], Easing.in(Easing.quad));
  return (
    <AbsoluteFill style={{ background: INK }}>
      <div style={{ position: "absolute", left: PANEL.x, top: PANEL.y, transform: "rotateY(-6deg)" }}><Widget at={6.6} play hide={out > 0.05 && f < 18 ? [NEED] : []} mask={f >= 18 ? [14, 112, 108, 100] : undefined} /></div>
      <Char name="sim-0" face={loved ? "love" : "surprised"} x={x} y={y + hop} size={size} f={f} i={NEED} head={LIME} gaze={loved ? [0, 0] : [6 * out, -2]} />
      <Bubble text="Can I run npm test?" x={560} y={430} w={500} at={20} f={f} />
      <Head text="Approve without switching." at={8} out={130} sub="Allow, deny, or allow it for good." w={1020} />
      {loved && Array.from({ length: 34 }, (_, i) => {
        const t = f - CLICK - 2 - (i % 6);
        if (t < 0) return null;
        const a = seeded(i) * Math.PI * 2, v = 9 + seeded(i + 50) * 16;
        return <Heart key={i} x={cx + Math.cos(a) * v * t} y={cy + Math.sin(a) * v * t - t * 3} s={34 + seeded(i + 9) * 60 + t * 1.2} rot={(seeded(i + 3) - 0.5) * 50} color={i % 3 ? PINK : LIME} />;
      })}
      {fill > 0 && <Heart x={cx} y={cy} s={60 + fill * 5200} />}
    </AbsoluteFill>
  );
}

// ---------- 5. question: out of the hearts, a thinking mascot ----------
function Question() {
  const f = useCurrentFrame();
  const pink = keys(f, [[0, 1], [12, 0]], OUT);
  const OPTS = ["This week", "Two weeks", "Everything"];
  const CLICK = 84;
  const fly = keys(f, [[CLICK + 6, 0], [CLICK + 30, 1]], IO);
  const flip = keys(f, [[128, 0], [150, 90]], Easing.in(Easing.quad)); // the widget's card flips into the next scene
  return (
    <AbsoluteFill style={{ background: INK, perspective: 2000 }}>
      <div style={{ position: "absolute", left: PANEL.x, top: PANEL.y, transform: `rotateY(${-6 + flip}deg)` }}><Widget at={9.2} play /></div>
      <Char name="sim-2" face={f > CLICK ? "happy" : "thinking"} x={130} y={460} size={340} f={f} at={6} i={1} gaze={[4, -3]} />
      <Bubble text="Which notes go in the digest?" x={520} y={380} w={560} at={18} f={f} size={40} />
      {OPTS.map((o, i) => {
        const at = 34 + i * 6;
        const s = spring(f - at, 0.3, 0.2);
        const picked = i === 0 && f >= CLICK;
        const [x, y] = i === 0 ? arc([600, 580], [PANEL.x + 120, PANEL.y + 330], fly, 160) : [600 + i * 26, 580 + i * 96];
        return (
          <div key={o} style={{ position: "absolute", left: x, top: y, padding: "18px 34px", borderRadius: 999, background: picked ? LIME : "#262626", border: `2px solid ${picked ? LIME : "#3a3a3a"}`, color: picked ? INK : TEXT, fontFamily: SANS, fontWeight: 700, fontSize: 36, transform: `scale(${s * (i === 0 ? 1 - fly * 0.5 : 1)})`, transformOrigin: "0% 50%", opacity: i === 0 ? 1 - keys(f, [[CLICK + 26, 0], [CLICK + 32, 1]], OUT) : 1 - keys(f, [[120, 0], [130, 1]], OUT) }}>{o}</div>
        );
      })}
      <Glide f={f} from={[300, 1000]} to={[640, 610]} t0={56} t1={80} click={CLICK} />
      <Head text="Answer in place." at={8} out={124} sub="Pick an option, or just reply." w={1020} />
      <AbsoluteFill style={{ background: PINK, opacity: pink }} />
    </AbsoluteFill>
  );
}

/** the dark of a mascot's eye, as a disc that covers the frame at r ~ 1300 (the eye-dive transition) */
function Iris({ x, y, r }: { x: number; y: number; r: number }) {
  return r <= 0 ? null : <div style={{ position: "absolute", left: x - r, top: y - r, width: r * 2, height: r * 2, borderRadius: r, background: "#0a0f12" }} />;
}

// ---------- 6. for you: the card flips; the checklist close up ----------
const TODO = ["Read the new setup page", "Open the preview on a phone", "Approve the screenshots"]; // the demo's own list (huddle-sim SITE_TODO)
function ForYou() {
  const f = useCurrentFrame();
  const flip = keys(f, [[0, -90], [20, 0]], OUT5);
  const ticks = [40, 58, 76];
  const VERIFY = 104;
  const nod = ticks.reduce((a, t) => a + keys(f, [[t, 0], [t + 3, 1], [t + 10, 0]], OUT), 0);
  const hop = -keys(f, [[VERIFY + 2, 0], [VERIFY + 9, 60], [VERIFY + 20, 0]], OUT);
  // dive into the peeking mascot's left eye at the end
  const MX = 140, MY = H - 250, MS = 460;
  const eye: [number, number] = [MX + MS * 0.502, MY + MS * 0.429]; // Lumi's (sim-3) left eye (44.2, 47.9) plus its gaze (6, -5), in % of the blob
  const dive = keys(f, [[124, 1], [150, 10]], Easing.in(Easing.cubic));
  const iris = keys(f, [[138, 0], [150, 1]], Easing.in(Easing.quad));
  return (
    <AbsoluteFill style={{ background: INK, perspective: 2000 }}>
      <AbsoluteFill style={{ transform: `scale(${dive})`, transformOrigin: `${eye[0]}px ${eye[1]}px` }}>
        <div style={{ position: "absolute", left: 760, top: 220, width: 1040, padding: 50, borderRadius: 34, background: "#1f1f1f", border: `2px solid ${LIME}`, transform: `rotateY(${flip}deg)`, boxShadow: "0 50px 120px rgba(0,0,0,0.6)", fontFamily: SANS }}>
          <div style={{ display: "flex", alignItems: "center", gap: 14, color: LIME, fontWeight: 800, fontSize: 34 }}>
            <div style={{ padding: "6px 18px", borderRadius: 999, background: "rgba(212,245,60,0.14)" }}>For you · 3</div>
          </div>
          {TODO.map((t, i) => {
            const on = keys(f, [[ticks[i], 0], [ticks[i] + 6, 1]], OUT5);
            return (
              <div key={t} style={{ display: "flex", alignItems: "center", gap: 24, marginTop: 30, fontSize: 40, color: on > 0.5 ? MUTED : TEXT }}>
                <div style={{ width: 46, height: 46, borderRadius: 10, border: `3px solid ${on > 0 ? LIME : "#555"}`, background: on > 0 ? LIME : "transparent", display: "flex", alignItems: "center", justifyContent: "center", color: INK, fontWeight: 900, fontSize: 34, transform: `scale(${1 + Math.sin(on * Math.PI) * 0.25})` }}>{on > 0.3 ? "✓" : ""}</div>
                {t}
              </div>
            );
          })}
          <div style={{ marginTop: 40, display: "inline-flex", padding: "16px 40px", borderRadius: 999, background: LIME, color: INK, fontWeight: 800, fontSize: 36, transform: `scale(${1 - keys(f, [[VERIFY - 2, 0], [VERIFY, 0.1], [VERIFY + 6, 0]], OUT)})` }}>Verified</div>
        </div>
        <Char name="sim-3" face={f > VERIFY ? "happy" : "idle"} x={MX} y={MY + hop} size={MS} f={f} at={10} i={3} rot={nod * 6} gaze={[6, -5]} />
        <Glide f={f} from={[700, 1040]} to={[815, 360]} t0={22} t1={38} click={40} />
        {f > 40 && f < 104 && <Glide f={f} from={[815, 360]} to={[815, 440]} t0={42} t1={56} click={58} />}
        <Head text="It tells you what to check." at={6} out={120} sub="Tick it off. The agent gets the answer." y={60} />
      </AbsoluteFill>
      <Iris x={W / 2 + (eye[0] - W / 2) * (1 - iris)} y={H / 2 + (eye[1] - H / 2) * (1 - iris)} r={iris * 1300} />
    </AbsoluteFill>
  );
}

// ---------- 7. inside an agent: out of an eye, a command ----------
function Detail() {
  const f = useCurrentFrame();
  const MX = 120, MY = 330, MS = 320;
  const eye: [number, number] = [MX + MS * 0.471, MY + MS * 0.515]; // Dot's (sim-1) left eye (42.1, 49.5) plus its gaze (5, 2)
  const out = keys(f, [[0, 10], [26, 1]], OUT5);
  const iris = keys(f, [[0, 1], [12, 0]], OUT);
  const ext = keys(f, [[52, 0], [74, 1]], OUT5); // the command slides out of the bubble
  const COPY = 108;
  const copied = f >= COPY;
  const whip = keys(f, [[146, 0], [165, 1]], Easing.in(Easing.cubic));
  return (
    <AbsoluteFill style={{ background: INK }}>
      <AbsoluteFill style={{ transform: `translateX(${-whip * W * 1.2}px) scale(${out})`, transformOrigin: `${eye[0]}px ${eye[1]}px`, filter: `blur(${whip * 28}px)` }}>
        <Char name="sim-1" face={copied ? "wink" : "idle"} x={MX} y={MY} size={MS} f={f} i={0} gaze={[5, 2]} />
        <div style={{ position: "absolute", left: 500, top: 330, width: 760, padding: "30px 36px", borderRadius: 30, background: "#202020", border: "1px solid #333", fontFamily: SANS, fontSize: 34, color: TEXT, lineHeight: 1.35 }}>
          Blur and bloom are in. Benchmark the frame:
          <div style={{ marginTop: 18, padding: "14px 20px", borderRadius: 12, background: "#151515", border: "1px solid #333", fontFamily: MONO, fontSize: 28, color: "#cfcfcf", opacity: 1 - ext * 0.6 }}>cargo bench frame</div>
        </div>
        {/* the line, big, spanning the frame, with its three buttons */}
        <div style={{ position: "absolute", left: 300 + (1 - ext) * 260, top: 700 - (1 - ext) * 180, display: "flex", alignItems: "center", gap: 30, opacity: ext, transform: `scale(${0.5 + ext * 0.5})`, transformOrigin: "0% 50%" }}>
          <div style={{ fontFamily: MONO, fontSize: 92, color: copied ? LIME : TEXT, padding: "18px 40px", borderRadius: 22, background: "#151515", border: `2px solid ${copied ? LIME : "#333"}` }}>cargo bench frame</div>
          {ICONS.map((d, i) => (
            <div key={i} style={{ width: 96, height: 96, borderRadius: 22, background: i === 2 && copied ? LIME : "#262626", color: i === 2 && copied ? INK : TEXT, display: "flex", alignItems: "center", justifyContent: "center", transform: `scale(${spring(f - 70 - i * 5, 0.32, 0.2)})` }}>
              <svg viewBox="0 0 24 24" width={50} height={50} fill="none" stroke="currentColor" strokeWidth={1.7}><path strokeLinecap="round" strokeLinejoin="round" d={d} /></svg>
            </div>
          ))}
        </div>
        <Label text="copied" at={COPY + 4} x={1560} y={850} />
        <Glide f={f} from={[900, 1050]} to={[1560 + 30, 740]} t0={84} t1={104} click={COPY} />
        <Head text="Commands, ready to run." at={30} out={140} sub="Copy it, open it in a terminal, or run it." y={70} />
      </AbsoluteFill>
      <Iris x={W / 2 + (eye[0] - W / 2) * (1 - iris)} y={H / 2 + (eye[1] - H / 2) * (1 - iris)} r={iris * 1300} />
    </AbsoluteFill>
  );
}

// ---------- 8. subagents: a mascot splits in two ----------
// Heroicons (outline): play, command-line, square-2-stack — the widget's Play, Run and Copy buttons
const ICONS = [
  "M5.25 5.653c0-.856.917-1.398 1.667-.986l11.54 6.347a1.125 1.125 0 0 1 0 1.972l-11.54 6.347a1.125 1.125 0 0 1-1.667-.986V5.653Z",
  "m6.75 7.5 3 2.25-3 2.25m4.5 0h3m-9 8.25h13.5A2.25 2.25 0 0 0 21 18V6a2.25 2.25 0 0 0-2.25-2.25H5.25A2.25 2.25 0 0 0 3 6v12a2.25 2.25 0 0 0 2.25 2.25Z",
  "M16.5 8.25V6a2.25 2.25 0 0 0-2.25-2.25H6A2.25 2.25 0 0 0 3.75 6v8.25A2.25 2.25 0 0 0 6 16.5h2.25m8.25-8.25H18a2.25 2.25 0 0 1 2.25 2.25V18A2.25 2.25 0 0 1 18 20.25h-7.5A2.25 2.25 0 0 1 8.25 18v-1.5m8.25-8.25h-6a2.25 2.25 0 0 0-2.25 2.25v6",
];
const TASKS = ["Benchmark tone curves", "Write the ACES shader"];
function Subagents() {
  const f = useCurrentFrame();
  const whip = keys(f, [[0, 1], [14, 0]], OUT5);
  const split = keys(f, [[26, 0], [44, 1]], OUT5);
  return (
    <AbsoluteFill style={{ background: INK }}>
      <AbsoluteFill style={{ transform: `translateX(${whip * W * 1.2}px)`, filter: `blur(${whip * 28}px)` }}>
        {/* the parent shrinks as its two helpers pull out of it */}
        <Char name="sim-1" x={420 - 160} y={430} size={320 * (1 - split * 0.35)} f={f} i={0} face={split > 0.2 ? "surprised" : "idle"} />
        {TASKS.map((t, i) => {
          const run = keys(f, [[46, 0], [70 + i * 6, 1]], IO);
          const [x, y] = arc([420 - 70 + (i ? 60 : -60) * split, 520], [860, 420 + i * 220], run, 80);
          const bob = Math.abs(Math.sin(f / 3)) * 18 * (run > 0 && run < 1 ? 1 : 0);
          const fillT = keys(f, [[70, 0], [i ? 140 : 96, 1]], i ? Easing.linear : OUT);
          const done = i === 0 && f >= 98;
          const hop = done ? -keys(f, [[98, 0], [104, 50], [114, 0]], OUT) : 0;
          return (
            <div key={t}>
              <div style={{ position: "absolute", left: x, top: y - bob + hop, opacity: split }}>
                <Blob name={i ? "a2" : "a1"} size={140 * Math.max(0.3, split)} face={done ? "happy" : "idle"} blink={blinkAt(f, i + 7)} />
              </div>
              <div style={{ position: "absolute", left: 1030, top: 440 + i * 220, width: 760, fontFamily: SANS, opacity: keys(f, [[50 + i * 6, 0], [62 + i * 6, 1]], OUT) }}>
                <div style={{ fontSize: 40, fontWeight: 700, color: TEXT }}>{t}</div>
                <div style={{ marginTop: 16, height: 14, borderRadius: 7, background: "#2a2a2a", overflow: "hidden" }}>
                  <div style={{ width: `${fillT * 100}%`, height: 14, borderRadius: 7, background: done ? LIME : "#6b6b6b" }} />
                </div>
                {done && (
                  <div style={{ marginTop: 18, padding: "18px 24px", borderRadius: 16, background: "#1f1f1f", border: `1px solid ${LIME}`, fontFamily: MONO, fontSize: 26, color: TEXT, transform: `scaleY(${keys(f, [[104, 0], [116, 1]], OUT5)})`, transformOrigin: "50% 0%" }}>ACES wins: 0.31 ms</div>
                )}
              </div>
            </div>
          );
        })}
        <Head text="Its helpers too." at={10} out={134} sub="Every subagent, and its full report." y={70} />
      </AbsoluteFill>
    </AbsoluteFill>
  );
}

// ---------- 9. nothing needs you: yawns, then the crew hops into the corner ----------
function Payoff() {
  const f = useCurrentFrame();
  const SIZE = 200, X0 = (W - (CREW.length * SIZE + (CREW.length - 1) * 60)) / 2, Y = 470;
  const desk = keys(f, [[84, 0], [104, 1]], OUT);
  const WS = 0.3, WX = 1660, WY = 40; // the tiny widget in the top-right corner
  return (
    <AbsoluteFill style={{ background: INK }}>
      <AbsoluteFill style={{ opacity: desk, background: "radial-gradient(ellipse at 30% 60%, #20242a 0%, #0e0e0e 70%)" }}>
        <div style={{ position: "absolute", left: 120, top: 200, width: 1250, height: 760, borderRadius: 16, background: "#17191c", border: "1px solid #2a2d31" }} />
      </AbsoluteFill>
      <div style={{ position: "absolute", left: WX, top: WY, transform: `scale(${WS})`, transformOrigin: "0 0", opacity: desk }}><Widget at={44} hide={CREW.map((_, i) => i).filter((i) => f < 100 + i * 7 + 19)} /></div>
      {CREW.map((c, i) => {
        const sleepy = f > 14 + i * 9;
        const yawn = keys(f, [[18 + i * 9, 0], [26 + i * 9, 1], [40 + i * 9, 0]], IO);
        const hop = 100 + i * 7;
        const t = keys(f, [[hop, 0], [hop + 20, 1]], IO);
        const [x, y] = arc([X0 + i * (SIZE + 60), Y], slotXY(i, WS, WX, WY, 44), t, 300);
        const size = SIZE + (SLOT * WS - SIZE) * t;
        return (
          <div key={c.name}>
            <div style={{ position: "absolute", left: x, top: y, transform: `scale(${1 - yawn * 0.06}, ${1 + yawn * 0.14})`, transformOrigin: "50% 100%" }}>
              <Blob name={c.name} size={size} face={sleepy ? "sleepy" : "idle"} blink={0} />
            </div>
            {sleepy && t === 0 && [0, 1].map((z) => {
              const zt = (f - 30 - i * 9 - z * 14) / 40;
              return zt > 0 && zt < 1 ? <div key={z} style={{ position: "absolute", left: x + SIZE * 0.75 + zt * 40, top: y - zt * 120, fontFamily: SANS, fontWeight: 800, fontSize: 40 - z * 10, color: MUTED, opacity: 1 - zt }}>z</div> : null;
            })}
          </div>
        );
      })}
      <Headline text="Nothing needs you." at={20} x={60} y={170} w={W - 120} size={124} align="center" />
      <Sub text="Go do something else." at={36} x={60} y={320} w={W - 120} size={52} align="center" color={TEXT} />
    </AbsoluteFill>
  );
}

// ---------- 10. end card: the crew pops out of the logo ----------
function End() {
  const f = useCurrentFrame();
  const LX = W / 2, LY = 220;
  return (
    <AbsoluteFill style={{ background: INK }}>
      <Img src={staticFile("brand/logo.svg")} style={{ position: "absolute", left: LX - 100, top: LY - 100, width: 200, height: 200, transform: `scale(${spring(f - 2)})` }} />
      <Headline text="Agent Huddle" at={10} x={60} y={350} w={W - 120} align="center" size={132} />
      <Sub text="github.com/Djangss/agent-huddle" at={24} x={60} y={530} w={W - 120} align="center" size={46} color={LIME} mono />
      <Sub text="Linux · Best on KDE Plasma" at={32} x={60} y={600} w={W - 120} align="center" size={32} />
      {CREW.map((c, i) => {
        const t0 = 30 + i * 5;
        const t = keys(f, [[t0, 0], [t0 + 20, 1]], IO);
        const [x, y] = arc([LX - 55, LY - 55], [W / 2 - 330 + i * 140, 760], t, 220);
        const wave = Math.sin((f - t0 - 24) / 4) * keys(f, [[t0 + 24, 0], [t0 + 30, 12], [t0 + 60, 0]], IO);
        return (
          <div key={c.name} style={{ position: "absolute", left: x, top: y, transform: `rotate(${wave}deg) scale(${t})`, transformOrigin: "50% 100%" }}>
            <Blob name={c.name} size={110} face="happy" blink={blinkAt(f, i)} />
          </div>
        );
      })}
    </AbsoluteFill>
  );
}

function Film() {
  return (
    <AbsoluteFill style={{ background: INK, fontFamily: SANS }}>
      <style>{css}</style>
      <Mix lufs={-14} ceiling={-2} />
      <Sequence name="hook" from={AT.hook} durationInFrames={LEN.hook}><Hook /></Sequence>
      <Sequence name="problem" from={AT.problem} durationInFrames={LEN.problem}><Problem /></Sequence>
      <Sequence name="reveal" from={AT.reveal} durationInFrames={LEN.reveal}><Reveal /></Sequence>
      <Sequence name="permission" from={AT.perm} durationInFrames={LEN.perm}><Permission /></Sequence>
      <Sequence name="question" from={AT.ask} durationInFrames={LEN.ask}><Question /></Sequence>
      <Sequence name="for-you" from={AT.todo} durationInFrames={LEN.todo}><ForYou /></Sequence>
      <Sequence name="detail" from={AT.detail} durationInFrames={LEN.detail}><Detail /></Sequence>
      <Sequence name="subagents" from={AT.subs} durationInFrames={LEN.subs}><Subagents /></Sequence>
      <Sequence name="payoff" from={AT.payoff} durationInFrames={LEN.payoff}><Payoff /></Sequence>
      <Sequence name="end" from={AT.end} durationInFrames={LEN.end}><End /></Sequence>
    </AbsoluteFill>
  );
}

registerRoot(() => <Composition id="launch" component={Film} width={W} height={H} fps={FPS} durationInFrames={TOTAL} />);
