import { brief } from "raea/brief";

export default brief({
  title: "Agent Huddle: launch film",
  logline: "Five Claude Code agents, one small crew of companions: the one that needs you lights up, the others turn to look, you answer and go back to what you were doing.",
  for: "Agent Huddle README (GitHub), and the release post",
  audience: "Developers who already run several Claude Code agents at once, watching muted on GitHub, at 1920x1080 then scaled to the README width",
  believe: "My agents never sit waiting on me, and I never have to babysit them.",
  mode: ["pitch"],
  voice: "No voice at all: the README plays muted. On-screen text carries the whole story: each beat has a big kinetic headline (96-140 px, Inter 800) and a one-line subtitle (40-48 px) that says what the picture proves, plus small labels pinned to the UI part that acts. Every line holds at least 0.3 s per word, 1.2 s minimum, before the next replaces it. Calm, confident English. The mascots are the characters.",
  sound: "Optional layer: a built synth bed (Tone.js) and the widget's real thock on each event. Nothing depends on it: the piece must read fully muted.",
  look: "Dark stage (#141414 to #0b0b0b), one light cue: the app's lime (#d4f53c) marks only what needs you. Inter for type, JetBrains Mono for commands. The real widget, captured at native pixels, floats in 2.5D with a camera that never stops: slow dolly and orbit, push-ins on the part that acts. Blobatar mascots drawn by blobatar itself, big, as characters.",
  notDoing: [
    "A feature tour: one loop, one session's day",
    "Template captions, a whoosh on every entrance, glow on everything",
    "Invented numbers, users or quotes",
    "Generated images or video: real captures, built shapes, the real Blobatars",
  ],
  assumed: ["audience", "sound"],
  deliver: [{ name: "agent-huddle-launch", specs: ["16:9", "1920x1080", "about 50 s", "30 fps", "with sound, reads muted"], script: "./agent-huddle-launch.script.ts" }],
  stages: [{ name: "Plan", tasks: [{ text: "storyboard approved", tags: ["gate"], mark: "done" }, { text: "previz approved", tags: ["gate"], mark: "done" }] }],
});
