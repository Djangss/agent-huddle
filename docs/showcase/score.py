"""Soundtrack of the showcase, synthesized (numpy only): 120 bpm, a chord per bar, plus the sounds of the story. Writes score.wav."""
import wave
from pathlib import Path
import numpy as np

SR, LEN = 48000, 57.0
rng = np.random.default_rng(4)
N = int(SR * LEN)
dry, wet, duck = np.zeros((N, 2)), np.zeros((N, 2)), np.ones(N)

def t_(d): return np.arange(int(SR * d)) / SR
def hz(m): return 440 * 2 ** ((m - 69) / 12)
def put(at, x, gain=1.0, pan=0.0, send=0.0):
    i = int(at * SR)
    if i >= N: return
    x = x[: N - i] * gain
    s = np.stack([x * np.sqrt((1 - pan) / 2), x * np.sqrt((1 + pan) / 2)], 1)
    dry[i : i + len(x)] += s
    if send: wet[i : i + len(x)] += s * send
def band(x, lo, hi):
    f = np.fft.rfft(x); k = np.fft.rfftfreq(len(x), 1 / SR)
    return np.fft.irfft(f * np.clip(k / lo, 0, 1) ** 2 / (1 + (k / hi) ** 4), len(x))

def kick():
    t = t_(0.32); return np.sin(2 * np.pi * (48 * t + 5.2 * (1 - np.exp(-t * 34)))) * np.exp(-t * 11)
def clap():
    t = t_(0.22); e = sum(np.exp(-np.clip(t - d, 0, 9) * 55) * (t >= d) for d in (0, 0.011, 0.023)) / 2
    return band(rng.standard_normal(len(t)), 900, 5200) * e
def hat(d=0.05):
    t = t_(0.12); return band(rng.standard_normal(len(t)), 8500, 15000) * np.exp(-t / d * 2.6)
def mallet(m, d=0.7):
    t = t_(d); f = hz(m)
    return (np.sin(2 * np.pi * f * t) * np.exp(-t * 6) + 0.35 * np.sin(2 * np.pi * 3.93 * f * t) * np.exp(-t * 26) + 0.1 * np.sin(2 * np.pi * 9.2 * f * t) * np.exp(-t * 60)) * np.minimum(1, t * 900)
def bass(m, d):
    t = t_(d); f = hz(m); x = sum(np.sin(2 * np.pi * f * k * t) / k * np.exp(-t * k * 2.2) for k in range(1, 7))
    return np.tanh(x * 1.1) * np.minimum(1, t * 250) * np.minimum(1, (d - t) * 60)
def pad(ms, d):
    t = t_(d); x = np.zeros(len(t))
    for m in ms:
        for det in (-0.06, 0.05): x += sum(np.sin(2 * np.pi * hz(m + det) * k * t + rng.random() * 6) / k ** 1.9 for k in (1, 2, 3, 4))
    return x / len(ms) * np.minimum(1, t / 0.25) * np.minimum(1, (d - t) / 0.3)
def whoosh(d=0.7):
    t = t_(d); x = rng.standard_normal(len(t)); k = np.sin(np.pi * t / d) ** 2
    return (band(x, 300, 1200) * (1 - t / d) + band(x, 1500, 5000) * t / d) * k
def pop(f=620):
    t = t_(0.09); return np.sin(2 * np.pi * (f * t + 1.6 * (1 - np.exp(-t * 70)))) * np.exp(-t * 48)

CH = [(41, [57, 60, 64, 67]), (38, [57, 60, 65, 64]), (46, [58, 62, 65, 69]), (36, [55, 60, 64, 67])]  # F, Dm, Bb, C
PENTA = [65, 67, 69, 72, 74, 77, 79, 81]
MOTIF = [(0, 4), (0.75, 5), (1.5, 3), (2, 4), (2.75, 2), (3.5, 0)]
for bar in range(28):
    at, (root, ch) = bar * 2.0, CH[bar % 4]
    calm, intro, end = at in (8, 10, 12), at < 4, at >= 54          # you leave the desk: the beat stops until the phone is tapped
    full = not calm and not end
    if end and at > 54: continue
    put(at, pad(ch, 4.0 if end else 2.15), 0.075 if not calm else 0.1, 0, 0.5)
    if end: root, ch = CH[0]; put(at, bass(root, 1.6), 0.3)
    for b in range(4):
        x = at + b * 0.5
        if full or (end and b == 0):
            put(x, kick(), 0.62)
            i = int(x * SR); n = int(0.24 * SR); duck[i : i + n] = np.minimum(duck[i : i + n], np.linspace(0.45, 1, n)[: max(0, N - i)])
        if full and not intro and b % 2: put(x, clap(), 0.2, 0.05, 0.25)
        if full and not intro: put(x + 0.25, hat(), 0.11, 0.25); put(x + 0.375, hat(0.03), 0.05, -0.3)
    if full:
        for o, m, d in ((0, 0, 0.4), (0.75, 0, 0.2), (1.0, 12, 0.2), (1.25, 0, 0.3), (1.75, 7, 0.22)): put(at + o, bass(root + m, d), 0.27)
    if not calm and not end:
        for b, n in MOTIF:
            v = PENTA[(n + (bar % 4 == 3)) % 8] + (12 if at >= 28 and b in (0, 2) else 0)
            put(at + b * 0.5, mallet(v), 0.2, 0.35 * np.sin(b * 2), 0.35)
    elif calm: 
        for b in (0, 1.5, 3): put(at + b * 0.5, mallet(ch[int(b) % 4] + 12, 1.2), 0.1, 0.2, 0.8)
for i, m in enumerate((65, 69, 72, 77, 81)): put(54 + i * 0.0625, mallet(m, 1.6), 0.2, i / 5 - 0.4, 0.8)
# the story (seconds as in story.js)
for c in (3.7, 8.3, 17.6, 21.9, 27.7, 39.1, 47.5, 51.7): put(c - 0.1, whoosh(), 0.2, 0.1, 0.3)
for i in range(6): put(0.28 + i * 0.125, pop(420 + 70 * i), 0.22, i / 4 - 0.6, 0.2); put(52.05 + i * 0.125, pop(420 + 70 * i), 0.2, i / 4 - 0.6, 0.2)
for d, m in ((0, 81), (0.13, 86)): put(12.05 + d, mallet(m, 1.3), 0.4, 0.3, 0.9)                       # the push
for c in (13.72, 15.63, 18.13, 19.73, 20.73, 22.53, 26.53, 30.13, 34.73, 43.63, 44.63): put(c, pop(), 0.3, 0.3, 0.1)  # taps
for i in range(22): put(24.7 + i / 26, hat(0.02), 0.09, 0.3)
for i in range(11): put(35.5 + i * 0.06, hat(0.02), 0.1, 0)
for c, ms in ((15.75, (77, 81)), (42.0, (74, 77, 81)), (45.45, (72, 77, 81, 84, 89))):                         # allowed, CI green, merged
    for i, m in enumerate(ms): put(c + i * 0.08, mallet(m, 1.2), 0.26, 0.2, 0.7)

t = t_(1.6); ir = rng.standard_normal((len(t), 2)) * np.exp(-t * 4.2)[:, None]; n = N + len(t)
rev = np.fft.irfft(np.fft.rfft(wet, n, axis=0) * np.fft.rfft(ir, n, axis=0), n, axis=0)[:N] * 0.022
mix = dry * (0.35 + 0.65 * duck[:, None]) + rev
mix *= np.minimum(1, (LEN - np.arange(N) / SR) / 1.2)[:, None]
mix = np.tanh(mix / np.abs(mix).max() * 1.9) * 0.82
with wave.open(str(Path(__file__).with_name("score.wav")), "wb") as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((mix * 32767).astype("<i2").tobytes())
