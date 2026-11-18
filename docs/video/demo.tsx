// Agent Huddle demo video: the widget capture from scripts/record-demo at its native pixels, with one caption per beat
// (docs/video/scenario.md). Render: raea render docs/video/demo.tsx -o docs/video/out/demo.mp4 --quality master
// The sound is the capture's own (the widget's thock), muxed by scripts/record-demo after the render.
import { AbsoluteFill, Composition, Sequence, Video, interpolate, registerRoot, useCurrentFrame } from "raea";
import capture from "./media/capture.mp4";

const FPS = 30;
const LIME = "#d4f53c";
const BG = "#141414";
const TRIM = 2.2; // seconds of recorder warm-up in the capture (record-demo's DEMO_TRIM)
const SKIP = 0.8; // sim time the video starts at: before it, the Recent entry is set up (record-demo's SKIP)
const IN = 2.4; // video time the widget appears, once the title has been read (record-demo's IN)
const PLAY = 56.2; // sim seconds shown, SKIP to the end of the storyboard (huddle-sim STORY, ~57 s)
const OUTRO = 3;
const TOTAL = Math.round((IN + PLAY + OUTRO) * FPS);
// The capture is the wide preset at scale 1.5 on a 1080p monitor: 620x918, the panel inside a 12 px margin (8 CSS px).
// Drawn 1:1 (never scaled), so the text stays as sharp as the screen.
const W = 620, H = 918, M = 12;

// Beats, in sim seconds (measured on the capture: a caption lands as its beat starts). Each holds until the next.
const BEATS: { at: number; title: string; sub: string }[] = [
  { at: 0.8, title: "One companion per agent", sub: "State, task, progress, model, PR" },
  { at: 5.0, title: "They look at what needs you", sub: "Approve without switching" },
  { at: 8.6, title: "Risky? Confirm twice", sub: "Or allow it for good" },
  { at: 16.0, title: "Answer in place", sub: "Pick an option or just reply" },
  { at: 24.6, title: "Open any agent", sub: "It tells you where it is" },
  { at: 28.8, title: "Its helpers too", sub: "Every subagent and its full report" },
  { at: 36.0, title: "Catch up in seconds", sub: "Summaries, recent sessions, resume" },
  { at: 45.0, title: "Nothing needs you", sub: "Go do something else" },
  { at: 48.8, title: "Make it yours", sub: "Sizes, sounds, colors, timeouts" },
];

const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;
const ease = (f: number, a: number, b: number, from: number, to: number) => interpolate(f, [a, b], [from, to], clamp);
const face = (w: number, px: number) => `${w} ${px}px/1.05 'Inter'`;

function Caption({ title, sub, len }: { title: string; sub: string; len: number }) {
  const f = useCurrentFrame();
  const o = Math.min(ease(f, 0, 9, 0, 1), ease(f, len - 7, len, 1, 0));
  const y = ease(f, 0, 12, 28, 0);
  return (
    <div style={{ position: "absolute", left: 1000, top: 410, width: 840, opacity: o, transform: `translateY(${y}px)` }}>
      <div style={{ font: face(800, 76), color: "#fff", letterSpacing: -1.5 }}>{title}</div>
      <div style={{ font: face(500, 40), color: "#a8a8a8", marginTop: 22, lineHeight: 1.25 }}>{sub}</div>
    </div>
  );
}

function Widget() {
  const f = useCurrentFrame();
  const o = ease(f, 0, 12, 0, 1);
  const x = Math.round(ease(f, 0, 16, 60, 0)); // whole pixels: no resampling once it has landed
  return (
    <div style={{ position: "absolute", left: 260, top: (1080 - (H - 2 * M)) / 2, width: W - 2 * M, height: H - 2 * M, borderRadius: 18, overflow: "hidden", opacity: o,
      transform: `translateX(${x}px)`, boxShadow: `0 40px 90px rgba(0,0,0,0.65), 0 0 0 1px #2c2c2c` }}>
      <Video src={capture} muted startFrom={Math.round((TRIM + SKIP) * FPS)} endAt={Math.round((TRIM + SKIP + PLAY) * FPS)}
        style={{ position: "absolute", left: -M, top: -M, width: W, height: H }} />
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
  // The title opens, then fades as the widget arrives.
  const titleOut = ease(f, inF - 8, inF + 4, 1, 0);
  return (
    <AbsoluteFill style={{ background: `radial-gradient(1200px 800px at 30% 45%, #222 0%, ${BG} 70%)` }}>
      <Sequence from={0} durationInFrames={inF + 6}>
        <div style={{ position: "absolute", inset: 0, opacity: titleOut }}><Title big /></div>
      </Sequence>
      <Sequence from={inF} durationInFrames={outF - inF}>
        <Widget />
        {BEATS.map((b, i) => {
          const from = Math.round((b.at - SKIP) * FPS);
          const to = Math.round(((BEATS[i + 1]?.at ?? SKIP + PLAY) - SKIP) * FPS);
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
