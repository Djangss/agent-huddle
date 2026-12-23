// Dictation in a browser: this device's microphone goes to huddled over its own socket, and the words come back on it.
// It answers like the desktop's `dictation_start` and `dictation_stop`, so everything above it is the same code.
import { web } from "./transport";
import recorder from "./recorder.js?url&no-inline";

/** A browser gives a microphone only to a secure page: HTTPS, or localhost. */
export const canRecord = web && isSecureContext && !!navigator.mediaDevices?.getUserMedia && "audioWorklet" in AudioContext.prototype;

type Done = [string, string | null];
const LOST = "The connection to the PC was lost: what was heard so far is kept";
let seq = 0;
let rec: { ws: WebSocket; mute: () => void; done: Promise<Done> } | null = null;

const refused = (e: unknown) => {
  const name = (e as DOMException)?.name;
  if (name === "NotAllowedError") return "The microphone is blocked for this page: allow it in the browser's settings for this site";
  if (name === "NotFoundError") return "No microphone on this device";
  if (name === "NotReadableError") return "The microphone is busy: another app may be using it";
  return `Microphone: ${(e as Error)?.message ?? e}`;
};

/** Records for session `id`; answers the number its events carry once Claude listens. */
export async function record(id: string, hear: (e: { seq: number; text?: string; over?: boolean }) => void): Promise<number> {
  const mine = ++seq;
  const ctx = new AudioContext(); // before any wait: iOS starts it only inside the tap
  void ctx.resume();
  let stream: MediaStream | undefined, awake: Promise<WakeLockSentinel | undefined> | undefined;
  const mute = () => {
    stream?.getTracks().forEach((t) => t.stop());
    if (ctx.state !== "closed") void ctx.close();
    void awake?.then((w) => w?.release());
  };
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1 } }).catch((e) => { throw refused(e); });
    await ctx.audioWorklet.addModule(recorder);
    if (document.hidden) throw "Dictation did not start: the page was left";
    awake = navigator.wakeLock?.request("screen").catch(() => undefined); // a screen that goes dark would end the recording
    const node = new AudioWorkletNode(ctx, "recorder", { channelCount: 1, channelCountMode: "explicit" });
    ctx.createMediaStreamSource(stream).connect(node).connect(ctx.destination); // it plays silence: some browsers run only what is connected
    const rate = Math.round(ctx.sampleRate / Math.max(1, Math.floor(ctx.sampleRate / 16000))); // as recorder.js does
    const ws = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/api/dictation?id=${encodeURIComponent(id)}&rate=${rate}`);
    await new Promise<void>((listening, no) => {
      let started = false, told = 0;
      const done = new Promise<Done>((yes) => {
        const end = (d: Done) => {
          mute();
          yes(d);
          ws.close();
          if (started) hear({ seq: mine, over: true });
          else no(d[1] ?? "Dictation did not start: try again");
        };
        ws.onmessage = (m) => {
          told = Date.now();
          const e = JSON.parse(m.data) as { listening?: true; text?: string; done?: Done; error?: string };
          if (e.done || e.error) return end(e.done ?? ["", e.error!]);
          if (e.listening) (started = true), listening();
          else hear({ seq: mine, text: e.text });
        };
        ws.onclose = () => end(["", started ? LOST : "The PC refused to dictate: is dictation still on there?"]);
        // Sound recorded before Claude listens is not sent: it would keep every word behind for the whole recording.
        node.port.onmessage = ({ data }) => {
          if (!started || ws.readyState !== WebSocket.OPEN) return;
          if (Date.now() - told > 5000) return end(["", LOST]); // huddled says something every second
          ws.send(data);
        };
        stream!.getAudioTracks()[0].onended = () => started && ws.readyState === WebSocket.OPEN && ws.send("stop"); // a call came in, or the permission was taken back
      });
      rec = { ws, mute, done };
    });
    return mine;
  } catch (e) {
    mute();
    throw e;
  }
}

/** Closes the microphone at once. `keep`: answers all that was said, and a message if something went wrong; without it the recording is thrown away. */
export async function endRecord(keep: boolean): Promise<Done> {
  const r = rec;
  rec = null;
  if (!r) return ["", null];
  r.mute();
  if (!keep) return r.ws.close(), ["", null];
  if (r.ws.readyState === WebSocket.OPEN) r.ws.send("stop");
  let late: ReturnType<typeof setTimeout>;
  const done = await Promise.race([r.done, new Promise<Done>((yes) => (late = setTimeout(yes, 15000, ["", LOST])))]);
  clearTimeout(late!);
  r.ws.close();
  return done;
}
