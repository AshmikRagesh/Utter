// The promo's music bed: an original, warm Afro/Latin-house groove at 120 bpm.
// Soft four-on-the-floor kick, rolling sub bass, congas, a clave, a 16th-note
// shaker, marimba arpeggios and a pad. No samples, no vocals: all synthesized,
// so it can be used anywhere. Writes public/sfx/music.wav, as long as the video.
// Run: node scripts/music.mjs
//
// The shape follows the video's own timeline (read from src/Promo24.tsx):
//   hook and first header: pad, shaker and marimba only
//   from the first dictation: kick, bass, congas and clave come in
//   the closing words (Free. Private. Open source.): the drums drop out
//   the logo: one last chord, fading out

import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";

/** The video's timeline, bundled from the composition so the music never drifts from it. */
async function timeline() {
  const root = new URL("../", import.meta.url).pathname;
  const outFile = `${root}node_modules/.cache/promo24-timeline.mjs`;
  execFileSync(`${root}node_modules/.bin/esbuild`, [`${root}src/Promo24.tsx`, "--bundle", "--platform=node", "--format=esm",
    "--external:react", "--external:remotion", "--external:@remotion/*", "--log-level=error", `--outfile=${outFile}`]);
  globalThis.document = { createElement: () => ({ getContext: () => ({ measureText: (t) => ({ width: t.length * 7 }), set font(v) {} }) }) };
  const m = await import(`${outFile}?${Date.now()}`);
  return { T: m.T, frames: m.DURATION };
}
const { T, frames } = await timeline();

const SR = 48000, BPM = 120, BEAT = 60 / BPM, STEP = BEAT / 4, BAR = BEAT * 4, DUR = frames / 60 + 0.2;
const snap = (sec) => Math.round(sec / BEAT) * BEAT;
const grooveFrom = Math.floor(T.head1 / 60 / BAR + 1) * BAR; // the first full bar after the first header lands
const dropAt = snap(T.words[0] / 60);                         // the closing words
const lastAt = snap(T.outro / 60);                            // the logo
const inGroove = (t) => t >= grooveFrom - 1e-6 && t < dropAt - 1e-6;
console.log(`music: ${DUR.toFixed(2)} s, groove ${grooveFrom}-${dropAt} s, last chord ${lastAt} s`);
const N = Math.round(DUR * SR);
const L = new Float64Array(N), R = new Float64Array(N);
const sendL = new Float64Array(N), sendR = new Float64Array(N); // into the delay/reverb
const duck = new Float64Array(N).fill(1);                      // sidechain from the kick

let seed = 11;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
const hz = (m) => 440 * 2 ** ((m - 69) / 12);
const at = (bar, step = 0) => bar * BAR + step * STEP;

/** Add a mono voice, panned (-1…1), with an optional send to the space. */
function put(t0, len, fn, gain, pan = 0, send = 0) {
  const s = Math.round(t0 * SR), e = Math.min(N, s + Math.round(len * SR));
  const gl = gain * Math.cos((pan + 1) * Math.PI / 4) * Math.SQRT2, gr = gain * Math.sin((pan + 1) * Math.PI / 4) * Math.SQRT2;
  for (let i = Math.max(0, s); i < e; i++) {
    const v = fn((i - s) / SR);
    L[i] += v * gl; R[i] += v * gr;
    if (send) { sendL[i] += v * gl * send; sendR[i] += v * gr * send; }
  }
}
function lowpass(x, c) { let y = 0; const a = 1 - Math.exp((-2 * Math.PI * c) / SR); for (let i = 0; i < x.length; i++) { y += a * (x[i] - y); x[i] = y; } return x; }

// ---- the harmony: Am7 · Dm9 · Fmaj7 · Em7 · Am7 · Am9, two bars each
const CHORDS = [
  { root: 45, tones: [57, 60, 64, 67] }, // Am7
  { root: 38, tones: [53, 57, 60, 64] }, // Dm9 (no root up top)
  { root: 41, tones: [57, 60, 64, 65] }, // Fmaj7
  { root: 40, tones: [55, 59, 62, 64] }, // Em7
];
const LAST = { root: 45, tones: [59, 60, 64, 67] }; // Am9, for the logo
const chordAt = (bar) => (at(bar) >= lastAt - 1e-6 ? LAST : CHORDS[Math.floor(bar / 2) % CHORDS.length]);

// ---- instruments

const kick = (t) => { const f = 46 + 70 * Math.exp(-t * 38); return Math.sin(2 * Math.PI * f * t - 1.4 * Math.exp(-t * 38)) * Math.exp(-t / 0.2) + 0.15 * Math.exp(-t * 400) * rnd(); };
const conga = (f) => (t) => { const g = f * (1 + 0.12 * Math.exp(-t * 60)); return (Math.sin(2 * Math.PI * g * t) + 0.25 * Math.sin(2 * Math.PI * g * 1.58 * t) * Math.exp(-t * 30)) * Math.exp(-t / 0.13) + 0.1 * rnd() * Math.exp(-t * 300); };
const clave = (t) => (Math.sin(2 * Math.PI * 2450 * t) + 0.4 * Math.sin(2 * Math.PI * 3720 * t)) * Math.exp(-t / 0.028);
let shPrev = 0;
const shaker = (len) => (t) => { const n = rnd(); const hp = n - shPrev; shPrev = n; return hp * Math.min(1, t / 0.006) * Math.exp(-t / len); };
const marimba = (f) => (t) => (Math.sin(2 * Math.PI * f * t) + 0.3 * Math.sin(2 * Math.PI * f * 3.99 * t) * Math.exp(-t * 25) + 0.08 * Math.sin(2 * Math.PI * f * 10 * t) * Math.exp(-t * 80)) * Math.min(1, t / 0.002) * Math.exp(-t / 0.42);
const bassNote = (f, len) => (t) => { const g = Math.min(1, t / 0.008) * Math.min(1, Math.max(0, (len - t) / 0.03)); return g * (Math.sin(2 * Math.PI * f * t) + 0.22 * Math.sin(4 * Math.PI * f * t) * Math.exp(-t * 6)); };

// ---- the arrangement

const BARS = Math.ceil(DUR / BAR);

for (let bar = 0; bar < BARS; bar++) {
  const ch = chordAt(bar);
  const groove = inGroove(at(bar));
  const lift = at(bar) >= grooveFrom + 2 * BAR ? 1 : 0.7; // a little fuller once the Mac is on screen a while

  // kick, four on the floor, with a soft duck on everything else
  for (let b = 0; b < 4; b++) {
    const t0 = at(bar, b * 4);
    if (!inGroove(t0)) continue;
    put(t0, 0.45, kick, 0.42);
    const s = Math.round(t0 * SR);
    for (let i = s; i < Math.min(N, s + 0.32 * SR); i++) { const t = (i - s) / SR; duck[i] = Math.min(duck[i], 1 - 0.55 * Math.exp(-t / 0.09)); }
  }

  // shaker: 16ths with an off-beat push, quiet in the hook, wider in the groove
  for (let s = 0; s < 16; s++) {
    if (at(bar, s) >= lastAt) break;
    const acc = s % 4 === 2 ? 1 : s % 2 ? 0.45 : 0.6;
    put(at(bar, s) + (s % 2 ? 0.012 : 0), 0.08, shaker(s % 4 === 2 ? 0.05 : 0.025), 0.16 * acc * (inGroove(at(bar, s)) ? 1 : 0.7), 0.35, 0.1);
  }

  // congas: a rolling, original pattern (step, pitch, velocity, pan)
  for (const [s, f, v, p] of [[3, 330, 0.7, 0.3], [6, 220, 0.8, -0.2], [7, 330, 0.5, 0.3], [10, 330, 0.8, 0.3], [11, 330, 0.45, 0.3], [14, 220, 0.9, -0.2], [15, 247, 0.5, -0.1]])
    if (inGroove(at(bar, s))) put(at(bar, s), 0.5, conga(f), 0.2 * v * lift, p, 0.2);

  // clave, two-bar 3-2 feel
  for (const s of bar % 2 === 0 ? [0, 6, 12] : [4, 8]) if (inGroove(at(bar, s))) put(at(bar, s), 0.15, clave, 0.07, -0.45, 0.35);

  // bass: rolling around the root, never on the kick
  for (const [s, oct, len] of [[3, 0, 0.2], [6, 0, 0.18], [8, 12, 0.1], [10, 0, 0.22], [14, 7, 0.16]])
    if (inGroove(at(bar, s))) put(at(bar, s), len + 0.05, bassNote(hz(ch.root - 12 + oct), len), 0.24 * lift);

  // marimba: an arpeggio through the chord, an octave up, with the delay
  {
    const t = ch.tones.map((m) => m + 12);
    const line = bar % 2 === 0 ? [[0, t[0]], [3, t[2]], [6, t[1]], [8, t[3]], [11, t[2]], [14, t[1]]] : [[2, t[1]], [5, t[2]], [8, t[3]], [10, t[2]], [13, t[0] + 12]];
    for (const [s, m] of line) if (at(bar, s) < lastAt) put(at(bar, s), 1.4, marimba(hz(m)), 0.13 * (groove ? 1 : 0.85), s % 2 ? 0.3 : -0.3, 0.45);
  }
}

// the last chord: marimba roll on the logo
LAST.tones.forEach((m, i) => put(lastAt + i * 0.06, 2.2, marimba(hz(m + 12)), 0.09, i % 2 ? 0.25 : -0.25, 0.6));
put(lastAt, 1.6, bassNote(hz(33), 1.5), 0.17);

// pad: a soft, slow-breathing chord bed under everything
const padAt = [];
for (let bar = 0; at(bar) < lastAt - 1e-6; bar += 2) padAt.push([at(bar), Math.min(at(bar + 2), lastAt), chordAt(bar)]);
padAt.push([lastAt, DUR, LAST]);
for (const [t0, t1, ch] of padAt) {
  const len = t1 - t0 + 0.5;
  for (const [k, m] of ch.tones.entries()) for (const det of [-0.0018, 0.0018]) {
    const f = hz(m) * (1 + det), ph = rnd() * 6;
    put(t0 - 0.25, len, (t) => {
      const g = Math.min(1, t / 0.8) * Math.min(1, Math.max(0, (len - t) / 0.8));
      return g * (Math.sin(2 * Math.PI * f * t + ph) + 0.25 * Math.sin(4 * Math.PI * f * t + ph)) * (0.8 + 0.2 * Math.sin(t * 1.1 + k));
    }, 0.028, det < 0 ? -0.6 : 0.6, 0.3);
  }
}

// ---- the space: a dotted-eighth echo plus a short diffuse room, both darkened
{
  const wetL = new Float64Array(N), wetR = new Float64Array(N);
  const d = Math.round(BEAT * 0.75 * SR);
  for (let i = 0; i < N; i++) { // ping-pong echo
    wetL[i] = sendL[i] + (i >= d ? 0.38 * wetR[i - d] : 0);
    wetR[i] = sendR[i] + (i >= d ? 0.38 * wetL[i - d] : 0);
  }
  const taps = [[0.029, 0.5], [0.041, 0.42], [0.057, 0.36], [0.073, 0.3], [0.097, 0.24], [0.131, 0.18]];
  const roomL = new Float64Array(N), roomR = new Float64Array(N);
  for (const [k, [sec, g]] of taps.entries()) {
    const o = Math.round(sec * SR);
    for (let i = o; i < N; i++) { roomL[i] += g * (k % 2 ? wetR : wetL)[i - o]; roomR[i] += g * (k % 2 ? wetL : wetR)[i - o]; }
  }
  lowpass(roomL, 3200); lowpass(roomR, 3200); lowpass(wetL, 4200); lowpass(wetR, 4200);
  for (let i = 0; i < N; i++) { L[i] += 0.35 * wetL[i] + 0.3 * roomL[i]; R[i] += 0.35 * wetR[i] + 0.3 * roomR[i]; }
}

// ---- master: sidechain, gentle low-cut wobble guard, soft clip, fades
{
  const kickOnly = new Float64Array(N);
  for (let bar = 0; bar < BARS; bar++) for (let b = 0; b < 4; b++) {
    if (!inGroove(at(bar, b * 4))) continue;
    const s = Math.round(at(bar, b * 4) * SR);
    for (let i = s; i < Math.min(N, s + 0.45 * SR); i++) kickOnly[i] = kick((i - s) / SR) * 0.42;
  }
  for (let i = 0; i < N; i++) {
    const t = i / SR;
    const fade = Math.min(1, t / 0.4) * (t > DUR - 1.6 ? Math.max(0, (DUR - t) / 1.6) : 1);
    // duck everything but the kick itself
    L[i] = (kickOnly[i] + (L[i] - kickOnly[i]) * duck[i]) * fade;
    R[i] = (kickOnly[i] + (R[i] - kickOnly[i]) * duck[i]) * fade;
    L[i] = Math.tanh(L[i] * 1.2) / 1.2; R[i] = Math.tanh(R[i] * 1.2) / 1.2;
  }
  let m = 0; for (let i = 0; i < N; i++) m = Math.max(m, Math.abs(L[i]), Math.abs(R[i]));
  for (let i = 0; i < N; i++) { L[i] *= 0.82 / m; R[i] *= 0.82 / m; }
}

// ---- write
const out = new URL("../public/sfx/", import.meta.url);
mkdirSync(out, { recursive: true });
const b = Buffer.alloc(44 + N * 4);
b.write("RIFF", 0); b.writeUInt32LE(36 + N * 4, 4); b.write("WAVE", 8); b.write("fmt ", 12);
b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(2, 22); b.writeUInt32LE(SR, 24);
b.writeUInt32LE(SR * 4, 28); b.writeUInt16LE(4, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(N * 4, 40);
for (let i = 0; i < N; i++) { b.writeInt16LE(Math.round(L[i] * 32000), 44 + i * 4); b.writeInt16LE(Math.round(R[i] * 32000), 46 + i * 4); }
writeFileSync(new URL("music.wav", out), b);
console.log("music written");
