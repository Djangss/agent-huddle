// TokenSynth candidates for the launch film's score: each timbre's roots at three seeds, played once each through a
// Sampler, so curate.py (raea share/tools/tokensynth) can pick the clean take per root into instruments.gen.json.
// Render: raea render docs/video/candidates.tsx -o docs/video/out/candidates.wav
import { AbsoluteFill, Composition, registerRoot } from "raea";
import * as Tone from "raea/tone";
import { TIMBRES } from "./timbres";

export const SEEDS = [11, 23, 37];

let t = 0;
for (const { timbre, roots, seconds } of Object.values(TIMBRES)) {
  for (const seed of SEEDS) {
    const s = new Tone.Sampler({ urls: Tone.tokensynth(timbre, [...roots], { seconds, seed }), release: 0.5 }).connect(Tone.buses.music);
    for (const r of roots) {
      const at = t;
      Tone.getTransport().schedule((time) => s.triggerAttackRelease(r, 1, time), at);
      t += 1.2;
    }
  }
}
Tone.getTransport().start();
const LEN = Math.ceil(t + 2);

registerRoot(() => <Composition id="candidates" component={() => <AbsoluteFill style={{ background: "#000" }} />} width={320} height={180} fps={30} durationInFrames={LEN * 30} />);
