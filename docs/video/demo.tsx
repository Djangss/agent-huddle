// Agent Huddle demo video: the widget capture from scripts/record-demo, enlarged, with one caption per beat.
// Render: raea render docs/video/demo.tsx -o docs/demo.mp4 --quality master
import { AbsoluteFill, Composition, Sequence, Video, interpolate, registerRoot, useCurrentFrame } from "raea";
import capture from "./media/capture.mp4";

const FPS = 30;
const LIME = "#d4f53c";
const BG = "#141414";
const TRIM = 2.2; // seconds of recorder warm-up in the capture (same as record-demo's DEMO_TRIM)
const IN = 2.4; // the widget appears once the title has been read (7 words, ~2.1 s)
const PLAY = 27.5; // capture length used (record-demo's DEMO_LEN)
const OUTRO = 3;
const TOTAL = Math.round((IN + PLAY + OUTRO) * FPS);
const S = 1.75; // widget scale: the 340x560 capture, minus its 8 px shadow margin, becomes 567x952

// Beats: seconds into the trimmed capture, measured on it (a caption lands as its card appears). Each holds until the next.
const BEATS: { at: number; title: string; sub: string }[] = [
  { at: 0.4, title: "Every agent, one card", sub: "State, task, progress, model, PR" },
  { at: 3.2, title: "Approve without switching", sub: "Allow, deny, or jump to its terminal" },
  { at: 6.4, title: "Answer in place", sub: "Pick an option, send, done" },
  { at: 9.4, title: "Risky? Confirm twice", sub: "Plans approved from the card too" },
  { at: 15.0, title: "Open any agent", sub: "Todos, subagents, last replies" },
  { at: 20.2, title: "Voice agents too", sub: "Talk, filter, summarize them all" },
];

const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;
const ease = (f: number, a: number, b: number, from: number, to: number) => interpolate(f, [a, b], [from, to], clamp);
const face = (w: number, px: number) => `${w} ${px}px/1.05 'Inter'`;

function Caption({ title, sub, len }: { title: string; sub: string; len: number }) {
  const f = useCurrentFrame();
  const o = Math.min(ease(f, 0, 9, 0, 1), ease(f, len - 7, len, 1, 0));
  const y = ease(f, 0, 12, 28, 0);
  return (
    <div style={{ position: "absolute", left: 920, top: 400, width: 900, opacity: o, transform: `translateY(${y}px)` }}>
      <div style={{ font: face(800, 76), color: "#fff", letterSpacing: -1.5 }}>{title}</div>
      <div style={{ font: face(500, 40), color: "#a8a8a8", marginTop: 22, lineHeight: 1.25 }}>{sub}</div>
    </div>
  );
}

function Widget() {
  const f = useCurrentFrame();
  const o = ease(f, 0, 12, 0, 1);
  const x = ease(f, 0, 16, 60, 0);
  // Slow push-in over the whole capture so the frame never sits still.
  const z = ease(f, 0, PLAY * FPS, 1, 1.04);
  return (
    <div style={{ position: "absolute", left: 240, top: 64, width: 324 * S, height: 544 * S, borderRadius: 20, overflow: "hidden", opacity: o,
      transform: `translateX(${x}px) scale(${z})`, boxShadow: `0 40px 90px rgba(0,0,0,0.65), 0 0 0 1px #2c2c2c` }}>
      <Video src={capture} muted startFrom={Math.round(TRIM * FPS)} endAt={Math.round((TRIM + PLAY) * FPS)}
        style={{ position: "absolute", left: -8 * S, top: -8 * S, width: 340 * S, height: 560 * S }} />
    </div>
  );
}

function Title({ big }: { big: boolean }) {
  const f = useCurrentFrame();
  const o = ease(f, 0, 10, 0, 1);
  const y = ease(f, 0, 14, 24, 0);
  const z = ease(f, 0, 100, 1, 1.05); // keeps drifting so the card never freezes
  return (
    <AbsoluteFill style={{ justifyContent: "center", alignItems: "center", opacity: o, transform: `translateY(${y}px) scale(${z})` }}>
      <div style={{ display: "flex", alignItems: "center", gap: 22 }}>
        <div style={{ width: 26, height: 26, borderRadius: 13, background: LIME }} />
        <div style={{ font: face(800, big ? 120 : 104), color: "#fff", letterSpacing: -3 }}>Agent Huddle</div>
      </div>
      <div style={{ font: face(500, 44), color: "#a8a8a8", marginTop: 30 }}>
        {big ? "Every Claude Code agent, at a glance." : "github.com/Djangss/agent-huddle"}
      </div>
    </AbsoluteFill>
  );
}

function Demo() {
  const f = useCurrentFrame();
  const inF = Math.round(IN * FPS);
  const outF = Math.round((IN + PLAY) * FPS);
  // The title opens, then slides up and away as the widget arrives.
  const titleOut = ease(f, inF - 8, inF + 4, 1, 0);
  return (
    <AbsoluteFill style={{ background: `radial-gradient(1200px 800px at 30% 45%, #222 0%, ${BG} 70%)` }}>
      <Sequence from={0} durationInFrames={inF + 6}>
        <div style={{ position: "absolute", inset: 0, opacity: titleOut }}><Title big /></div>
      </Sequence>
      <Sequence from={inF} durationInFrames={outF - inF}>
        <Widget />
        {BEATS.map((b, i) => {
          const from = Math.round(b.at * FPS);
          const to = Math.round((BEATS[i + 1]?.at ?? PLAY) * FPS);
          return (
            <Sequence key={b.title} from={from} durationInFrames={to - from}>
              <Caption title={b.title} sub={b.sub} len={to - from} />
            </Sequence>
          );
        })}
      </Sequence>
      <Sequence from={outF} durationInFrames={TOTAL - outF}>
        <Title big={false} />
      </Sequence>
    </AbsoluteFill>
  );
}

registerRoot(() => <Composition id="agent-huddle-demo" width={1920} height={1080} fps={FPS} durationInFrames={TOTAL} component={Demo} />);
