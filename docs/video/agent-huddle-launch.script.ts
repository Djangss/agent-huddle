import { script } from "raea/brief";

// v2 (note: "same transition every time, boring; not enough mascots"). The crew leads every scene and every scene has
// its own transition, played by a mascot. No voice: `lines` are on-screen text. who = "headline" (big kinetic type),
// "subtitle" (the line under it) or "label" (small, pinned to the UI part). Reading time: 0.3 s a word, 1.2 s min.
// Transitions, one each: dive into the lime blob · the crew knocks the terminals away · a mascot pops out of its card ·
// a burst of hearts · the card flips · a dive through a mascot's eye · a whip pan · a mascot splits in two · the crew
// hops into the corner · the crew pops out of the logo.
export default script({
  title: "Agent Huddle: launch film",
  logline: "One afternoon with five agents: the crew watches them so you don't have to.",
  scenes: [
    {
      heading: "1. Hook: the crew",
      payoff: "In two seconds, muted: these little faces are agents, and when one needs you, everyone looks.",
      beats: [
        { seconds: 2.5, onScreen: "Black. Five Blobatars drop in one after another, squash on landing, blink. A project tag under each.", camera: "slow push in", lines: [{ who: "headline", says: "You run five agents." }] },
        { seconds: 2.5, onScreen: "The middle one flushes lime, a '!' pops over it; the four others snap their eyes to it.", camera: "push continues, then dives into the lime blob until it fills the lens", cut: "FULL: the lime blob fills the lens", lines: [{ who: "headline", says: "One needs you. Everyone looks." }] },
      ],
    },
    {
      heading: "2. The problem",
      payoff: "Without it, the agent that needs you is a buried terminal tab.",
      beats: [
        { seconds: 3.7, onScreen: "Out of the lime: the lime cursor of a terminal. Pull back through a fan of eight terminals; the one asking 'Allow Bash(npm test)? (y/n)' waits, its timer ticking.", camera: "fast pull back, orbit right", cut: "graphic match: lime blob to lime cursor, CC", lines: [{ who: "headline", says: "Without it, it waits in tab four." }, { who: "label", says: "waiting 00:12…" }] },
      ],
    },
    {
      heading: "3. The crew to the rescue, the reveal",
      payoff: "The characters bring the product in: the name, earned.",
      beats: [
        { seconds: 5, onScreen: "The five mascots bounce in from below and knock the terminals off the frame one by one (each window tips and falls). Then they hop, one by one, up into the widget as it builds, each landing in its own card. Wordmark and logo on the left.", camera: "settles into a slow drift", cut: "transition: the crew knocks the terminals away", lines: [{ who: "headline", says: "Agent Huddle" }, { who: "subtitle", says: "Every Claude Code agent, at a glance." }] },
      ],
    },
    {
      heading: "4. Permission",
      payoff: "The agent asks, you answer from the widget, it thanks you.",
      beats: [
        { seconds: 5.5, onScreen: "The lime mascot pops out of its card toward camera, big on the left, a speech bubble: 'Can I run npm test?'. On the right, the real widget: the cursor clicks Allow. The mascot's face turns to love; hearts burst out of it and fill the frame.", camera: "push toward the mascot, then into the hearts", cut: "transition: a mascot pops out of its card", lines: [{ who: "headline", says: "Approve without switching." }, { who: "subtitle", says: "Allow, deny, or allow it for good." }] },
      ],
    },
    {
      heading: "5. Question",
      payoff: "It asks a real question; you pick, it goes on.",
      beats: [
        { seconds: 5, onScreen: "Out of the hearts: a mascot thinking, its bubble 'Which notes go in the digest?'. Three answers fan out of the bubble as pills; the cursor picks 'This week', the pill flies into the real widget's card.", camera: "drift right, following the pill", cut: "transition: a burst of hearts wipes into it", lines: [{ who: "headline", says: "Answer in place." }, { who: "subtitle", says: "Pick an option, or just reply." }] },
      ],
    },
    {
      heading: "6. For you",
      payoff: "It tells you what you must check, and hears back.",
      beats: [
        { seconds: 5, onScreen: "The widget's card flips over in 3D: on its back, the 'For you' checklist, close up. Each tick, the agent's mascot (big, peeking in from the bottom edge) nods; on Verified it hops happily.", camera: "close on the checklist, slight tilt", cut: "transition: the card flips", lines: [{ who: "headline", says: "It tells you what to check." }, { who: "subtitle", says: "Tick it off. The agent gets the answer." }] },
      ],
    },
    {
      heading: "7. Inside an agent: commands",
      payoff: "Open one: it tells you where it is, and what to run.",
      beats: [
        { seconds: 5.5, onScreen: "The camera dives into the peeking mascot's eye (the dark eye fills the lens) and comes out of the big mascot's eye in the detail view. The one-line command slides out of the speech bubble and spans the frame in big mono type, with ▶ ⌨ ⧉ beside it; the cursor clicks Copy, the line turns lime.", camera: "pull out of the eye, then track along the command", cut: "transition: a dive through a mascot's eye", lines: [{ who: "headline", says: "Commands, ready to run." }, { who: "subtitle", says: "Copy it, open it in a terminal, or run it." }] },
      ],
    },
    {
      heading: "8. Subagents",
      payoff: "Its helpers show up as their own little mascots.",
      beats: [
        { seconds: 5, onScreen: "A whip pan lands on the agent's big mascot, which splits in two small ones; they run to their tasks ('Benchmark tone curves', 'Write the ACES shader'), progress filling. One finishes, hops, and its report unfolds.", camera: "whip pan in, then a slow drift", cut: "transition: a whip pan, then a mascot splits in two", lines: [{ who: "headline", says: "Its helpers too." }, { who: "subtitle", says: "Every subagent, and its full report." }] },
      ],
    },
    {
      heading: "9. Nothing needs you",
      payoff: "The relief: the crew is done, and so are you.",
      beats: [
        { seconds: 5, onScreen: "The five, big, in a row: one by one they go sleepy and yawn, a few z's float up. Then they hop one by one into the tiny widget in the top-right corner of a desktop.", camera: "long pull out", cut: "transition: the crew hops into the corner", lines: [{ who: "headline", says: "Nothing needs you." }, { who: "subtitle", says: "Go do something else." }] },
      ],
    },
    {
      heading: "10. End card",
      payoff: "Where to get it, long enough to act on.",
      beats: [
        { seconds: 4, onScreen: "The logo; the crew pops out of it into a row below and waves once.", camera: "near still", cut: "transition: the crew pops out of the logo", lines: [{ who: "headline", says: "Agent Huddle" }, { who: "subtitle", says: "github.com/Djangss/agent-huddle" }, { who: "label", says: "Linux · Best on KDE Plasma" }] },
      ],
    },
  ],
});
