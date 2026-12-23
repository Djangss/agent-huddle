// Runs on the browser's audio thread. Sends the microphone as 16-bit samples, a tenth of a second at a time.
// Speech needs 16,000 samples a second and a phone records 48,000: each `by` samples become one, their average.
const by = Math.max(1, Math.floor(sampleRate / 16000));
registerProcessor("recorder", class extends AudioWorkletProcessor {
  out = new Int16Array(Math.round(sampleRate / by / 10));
  n = 0;
  sum = 0;
  k = 0;
  process([[samples]]) {
    for (const x of samples ?? []) {
      this.sum += x;
      if (++this.k < by) continue;
      this.out[this.n++] = Math.max(-1, Math.min(1, this.sum / by)) * 32767;
      this.sum = this.k = 0;
      if (this.n === this.out.length) this.port.postMessage(this.out.slice()), (this.n = 0);
    }
    return true;
  }
});
