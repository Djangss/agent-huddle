// The score's TokenSynth instruments, shared by candidates.tsx (the takes to curate) and score.ts (the picked takes).
export const TIMBRES = {
  bass: { timbre: "a round warm synth bass, soft pluck, deep, clean", roots: ["C2", "E2", "G#2", "C3"], seconds: 2 },
  pad: { timbre: "a warm soft analog synth pad, slow attack, airy, gentle", roots: ["C3", "E3", "G#3", "C4", "E4"], seconds: 4 },
} as const;
