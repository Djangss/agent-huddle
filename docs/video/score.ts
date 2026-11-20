// The launch film's score: 120 bpm (a beat = 15 frames, every scene cut lands on one), playful and light.
// Recorded CC0 instruments (VCSL: marimba, glockenspiel, vibraphone, shaker, claps, bass drum) and two TokenSynth
// instruments (bass, pad) built from the takes curate.py picked (instruments.gen.json). Times are in seconds.
import { staticFile } from "raea";
import * as Tone from "raea/tone";
import { TIMBRES } from "./timbres";
import PICKS from "./instruments.gen.json";

Tone.getTransport().bpm.value = 120;
const B = 0.5; // a beat, s

const room = new Tone.Reverb({ decay: 2.8, wet: 0.22 }).connect(Tone.buses.music);
const lib = (dir: string, notes: string[]) => Object.fromEntries(notes.map((n) => [n, staticFile(`sounds/${dir}/${n}.wav`)]));
const marimba = new Tone.Sampler({ urls: lib("vcsl-marimba", ["B2", "F3", "C4", "G4", "B4", "F5"]), release: 1, volume: 0 }).connect(room);
const glock = new Tone.Sampler({ urls: lib("vcsl-glockenspiel", ["C5", "G5", "C6", "G6"]), release: 1.5, volume: -2 }).connect(room);
const vibes = new Tone.Sampler({ urls: lib("vcsl-vibraphone", ["C3", "E3", "G3", "B3", "F4", "A4", "C5"]), release: 2, volume: -4 }).connect(room);

/** a TokenSynth instrument from the picked seed of each root (a root with no passing take is left out) */
/** `only`: the roots to use (TokenSynth's C2 and E2 bass takes hold at full level instead of decaying, so the bass
 *  plays from its G#2 and C3 takes) */
function picked(key: keyof typeof TIMBRES, volume: number, release: number, only?: string[]) {
  const { timbre, seconds } = TIMBRES[key];
  const roots = only ?? TIMBRES[key].roots;
  const seeds = (PICKS as Record<string, Record<string, number>>)[timbre] ?? {};
  const midi = (n: string) => String(Tone.Frequency(n).toMidi());
  const urls = Object.assign({}, ...roots.filter((r) => seeds[midi(r)] != null).map((r) => Tone.tokensynth(timbre, [r], { seconds, seed: seeds[midi(r)] })));
  return new Tone.Sampler({ urls, release, volume });
}
const bass = picked("bass", -12, 0.3, ["G#2", "C3"]).connect(Tone.buses.music);
const pad = picked("pad", -24, 2.5).connect(room);

const hits = (dir: string, files: string[], volume: number) => files.map((f) => new Tone.Player({ url: staticFile(`sounds/${dir}/${f}.wav`), volume }).connect(Tone.buses.music));
const kick = hits("vcsl-bass-drum-2", ["bassdrum_hit_pp1", "bassdrum_hit_pp2"], -16);
const clap = hits("vcsl-claps", ["Clap_rr2", "Clap_rr3", "Clap_rr4"], -12);
const shaker = hits("vcsl-shaker-small", ["Mid_Shaker_Slap_rr1", "Mid_ShakerDouble_Down_rr2", "Mid_ShakerDouble_Up_rr2"], -20);
const whoosh = new Tone.NoiseSynth({ noise: { type: "pink" }, envelope: { attack: 0.25, decay: 0.1, sustain: 0, release: 0.2 }, volume: -22 }).connect(new Tone.Filter(1800, "bandpass").connect(Tone.buses.music));

const at = (t: number, fn: (time: number) => void) => Tone.getTransport().schedule(fn, t);
const note = (inst: Tone.Sampler, n: string | string[], t: number, dur: number, vel = 0.8) => at(t, (time) => inst.triggerAttackRelease(n, dur, time, vel));

// Scenes (s): hook 0, problem 5, reveal 9, permission 14, question 19.5, for you 24.5, detail 29.5, subagents 35,
// payoff 40, end 45.5, out 49.5. The chords (pad voicings over the bass): | Cmaj7 | Am | Fmaj7 | G6 |, a bar each (2 s).
const CHORDS = [["E3", "G3", "B3"], ["C3", "E3", "G3"], ["A3", "C4", "E4"], ["B3", "D4", "E4"]];
const ROOTS = ["C3", "A2", "F2", "G2"];
const MOTIF = [["0", "E4"], ["0.75", "G4"], ["1.5", "C5"], ["2.5", "B4"], ["3", "G4"], ["3.5", "E4"]]; // beats into the bar pair

// 1. hook: a glock note per mascot as it lands (frames 6, 13, 20, 27), then the lime one lights up (frame 78)
["E5", "G5", "C6", "E6"].forEach((n, i) => note(glock, n, (6 + i * 7) / 30, 1, 0.6));
note(vibes, ["C4", "E4", "G4"], 0.2, 4, 0.35);
note(glock, ["G6"], 78 / 30, 1.5, 0.9);
note(marimba, ["C4", "G4"], 78 / 30, 1, 0.8);
note(bass, "C3", 78 / 30, 0.8, 0.6);

// 2. problem: waiting. A muted marimba pulse and the shaker ticking, over one low pad note
for (let t = 5; t < 9; t += B / 2) note(marimba, "E3", t, 0.2, 0.25);
for (let t = 5; t < 9; t += B / 2) at(t, (time) => shaker[0].start(time));
note(pad, ["A3", "E4"], 5, 4, 0.5);

// 3. reveal: each knock (frames 16, 22, 28, 34 of the scene) a marimba hit up the scale, then the groove from bar 10 s
["C4", "E4", "G4", "C5"].forEach((n, i) => note(marimba, n, 9 + (16 + i * 6) / 30, 0.6, 0.9));
const GROOVE = [10, 40]; // s
for (let t = GROOVE[0]; t < GROOVE[1]; t += 4 * B) {
  const bar = Math.round((t - GROOVE[0]) / 2) % 4;
  note(pad, CHORDS[bar], t, 2, 0.45);
  note(bass, ROOTS[bar], t, 0.9, 0.85);
  note(bass, ROOTS[bar], t + 3 * B, 0.4, 0.6);
  at(t, (time) => kick[0].start(time));
  at(t + 2 * B, (time) => kick[1].start(time));
  at(t + B, (time) => clap[bar % 3].start(time));
  at(t + 3 * B, (time) => clap[(bar + 1) % 3].start(time));
  for (let k = 0; k < 8; k++) at(t + k * B / 2, (time) => shaker[1 + (k % 2)].start(time));
  if (bar % 2 === 0) for (const [b, n] of MOTIF) note(marimba, n, t + Number(b) * B, 0.4, 0.7);
}
note(vibes, ["C4", "E4", "G4", "B4"], 12.33, 3, 0.6); // the wordmark

// the loop's moments
[["E6", "G6", "C6", "E6", "G6"]].forEach((ns) => ns.forEach((n, i) => note(glock, n, 14 + 84 / 30 + i * 0.07, 0.8, 0.7))); // the hearts burst
note(marimba, ["G4", "C5"], 19.5 + 84 / 30, 0.5, 0.9); // the answer picked
["C6", "E6", "G6"].forEach((n, i) => note(glock, n, 24.5 + [40, 58, 76][i] / 30, 1, 0.8)); // each tick
note(vibes, ["C4", "E4", "G4", "C5"], 24.5 + 104 / 30, 2, 0.7); // Verified
at(29.5 - 0.4, (time) => whoosh.triggerAttackRelease(0.5, time)); // into the eye
note(glock, "C6", 29.5 + 108 / 30, 1.2, 0.9); // copied
at(35 - 0.35, (time) => whoosh.triggerAttackRelease(0.4, time)); // the whip pan
note(marimba, ["E4", "E5"], 35 + 30 / 30, 0.5, 0.8); // the split
note(glock, ["E6", "G6"], 35 + 98 / 30, 1, 0.8); // a helper done

// 9. payoff: drums out, a sleepy vibraphone line down over the pad
note(pad, ["C3", "E3", "G3"], 40, 5, 0.4);
[["G4", 40.5], ["E4", 41.5], ["D4", 42.5], ["C4", 43.5]].forEach(([n, t]) => note(vibes, n as string, t as number, 1.5, 0.45));
// 10. end: the crew pops out of the logo on a last chord, left to ring
note(vibes, ["C3", "G3", "E4", "B4", "D5"], 45.5, 4, 0.6);
note(bass, "C3", 45.5, 1.2, 0.6);
["C6", "E6", "G6", "C6"].forEach((n, i) => note(glock, n, 46.5 + i * 5 / 30, 1.5, 0.6));

Tone.getTransport().start();
