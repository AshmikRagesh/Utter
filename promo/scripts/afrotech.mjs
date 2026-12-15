// The launch video's music: an original Afro tech groove at 123 bpm. Dark and
// hypnotic: a punchy kick, a rolling filtered bass on the off-16ths, tuned
// toms and a talking-drum style pitch-bent tom, open hats, a swung shaker, a
// minor (Phrygian-tinged) pluck hook through a dotted-eighth delay, and a low
// pad. All synthesized, no samples, so it can be used anywhere.
// Writes public/sfx/afrotech.wav, as long as the Launch video.
// Run: node scripts/afrotech.mjs
//
// The shape follows src/Launch.tsx:
//   hook ("Coming soon." → "It's here."): filtered pad, shaker, a riser
//   from the first header: the full groove drops in on the bar
//   the hands-free scene: the hook opens up, more percussion
//   the closing words (Free. Offline. Open source.): kick out, toms and pad
//   the logo: one last stab with a long tail

import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";

async function timeline() {
  const root = new URL("../", import.meta.url).pathname;
  const outFile = `${root}node_modules/.cache/launch-timeline.mjs`;
  execFileSync(`${root}node_modules/.bin/esbuild`, [`${root}src/Launch.tsx`, "--bundle", "--platform=node", "--format=esm",
    "--external:react", "--external:remotion", "--external:@remotion/*", "--log-level=error", `--outfile=${outFile}`]);
  globalThis.document = { createElement: () => ({ getContext: () => ({ measureText: (t) => ({ width: t.length * 7 }), set font(v) {} }) }) };
  const m = await import(`${outFile}?${Date.now()}`);
  return { T: m.T, frames: m.DURATION };
}
const { T, frames } = await timeline();

const SR = 48000, BPM = 123, BEAT = 60 / BPM, STEP = BEAT / 4, BAR = BEAT * 4, DUR = frames / 60 + 0.3;
const N = Math.round(DUR * SR);
const L = new Float64Array(N), R = new Float64Array(N);
const sendL = new Float64Array(N), sendR = new Float64Array(N);
const duck = new Float64Array(N).fill(1);

// The groove drops exactly on the first header; the bar grid is shifted so a downbeat lands there.
const dropT = T.head1 / 60;
const OFFSET = dropT - Math.ceil(dropT / BAR) * BAR; // negative: bar 0 starts before the video
const at = (bar, step = 0) => OFFSET + bar * BAR + step * STEP;
const breakT = T.words[0] / 60 - 0.05;
const logoT = T.outro / 60;
const hfT = (T.appsClose + 6) / 60;
const BARS = Math.ceil((DUR - OFFSET) / BAR) + 1;
const firstBar = Math.round((dropT - OFFSET) / BAR);
const phase = (t) => (t < dropT - 1e-4 ? "intro" : t < breakT ? (t >= hfT ? "peak" : "groove") : t < logoT ? "break" : "logo");
console.log(`afrotech: ${DUR.toFixed(2)} s, drop ${dropT.toFixed(2)}, break ${breakT.toFixed(2)}, logo ${logoT.toFixed(2)}`);

let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
const hz = (m) => 440 * 2 ** ((m - 69) / 12);

function put(t0, len, fn, gain, pan = 0, send = 0) {
  const s = Math.round(t0 * SR), e = Math.min(N, s + Math.round(len * SR));
  const gl = gain * Math.cos((pan + 1) * Math.PI / 4) * Math.SQRT2, gr = gain * Math.sin((pan + 1) * Math.PI / 4) * Math.SQRT2;
  for (let i = Math.max(0, s); i < e; i++) {
    const v = fn((i - s) / SR);
    L[i] += v * gl; R[i] += v * gr;
    if (send) { sendL[i] += v * gl * send; sendR[i] += v * gr * send; }
  }
}

/** A resonant state-variable lowpass whose cutoff follows a function of time. */
function svf(cutoff, q) {
  let lp = 0, bp = 0;
  return (x, t) => {
    const f = 2 * Math.sin(Math.PI * Math.min(cutoff(t), SR / 6) / SR);
    const hp = x - lp - q * bp;
    bp += f * hp; lp += f * bp;
    return lp;
  };
}
const saw = (p) => 2 * (p - Math.floor(p + 0.5));

// ---- kick: punchy, with a click and a short pitch drop
const kick = (t) => {
  const f = 46 + 130 * Math.exp(-t * 32);
  const body = Math.sin(2 * Math.PI * (46 * t + (130 / 32) * (1 - Math.exp(-t * 32)))) * Math.exp(-t * 9.5);
  const click = (t < 0.004 ? rnd() * (1 - t / 0.004) : 0) * 0.5;
  return Math.tanh((body + click) * 1.8) * (f > 0 ? 1 : 0);
};

// ---- tom / talking drum: tuned sine with a pitch bend
const tom = (base, bend, decay) => (t) =>
  Math.sin(2 * Math.PI * (base * t + (bend / 18) * (1 - Math.exp(-t * 18)))) * Math.exp(-t * decay) * (1 + 0.3 * Math.exp(-t * 60));

// ---- noise voices
const hat = (decay, tone) => { let y = 0, x1 = 0; return (t) => { const n = rnd(); const h = n - x1; x1 = n; y += tone * (h - y); return y * Math.exp(-t * decay); }; };

// ---- harmony: A minor with a Bb (Phrygian) colour, 2 bars per chord
const ROOTS = [45, 45, 46, 43]; // A, A, Bb, G (bass, per 2 bars)
const PADS = [[57, 60, 64], [57, 60, 64], [58, 62, 65], [55, 59, 62]];
const rootAt = (bar) => ROOTS[Math.floor(bar / 2) % 4];

for (let bar = 0; bar < BARS; bar++) {
  const t0 = at(bar);
  const p = phase(t0 + 0.01);

  // pad: always (quiet, dark), loudest in the break
  {
    const notes = PADS[Math.floor(bar / 2) % 4];
    const g = p === "intro" ? 0.05 : p === "break" ? 0.07 : p === "logo" ? 0 : 0.035;
    if (g) for (const n of notes) {
      const f = hz(n);
      const flt = svf((t) => 700 + 500 * Math.sin(t * 0.7), 1.2);
      put(t0, BAR + 0.3, (t) => flt((saw(f * t) + saw(f * 1.006 * t)) * 0.5, t) * Math.min(1, t / 0.4) * Math.min(1, (BAR + 0.3 - t) / 0.3), g, (n % 3 - 1) * 0.5, 0.5);
    }
  }

  for (let s = 0; s < 16; s++) {
    const t = at(bar, s);
    const ph = phase(t + 1e-4);
    if (t > DUR) break;
    const groove = ph === "groove" || ph === "peak";
    const swing = s % 2 ? STEP * 0.12 : 0;

    // kick: four on the floor in the groove
    if (groove && s % 4 === 0) {
      put(t, 0.5, kick, 0.62);
      const a = Math.round(t * SR);
      for (let i = a; i < Math.min(N, a + 0.22 * SR); i++) duck[i] = Math.min(duck[i], 0.35 + 0.65 * ((i - a) / (0.22 * SR)) ** 1.5);
    }

    // rolling bass on the three off-16ths of each beat
    if (groove && s % 4 !== 0) {
      const n = rootAt(bar) - 12 + (s % 16 === 14 ? 7 : s % 8 === 6 ? 12 : 0);
      const f = hz(n);
      const flt = svf((tt) => 180 + 1400 * Math.exp(-tt * 22), 0.55);
      put(t + swing, STEP * 0.9, (tt) => Math.tanh(flt(saw(f * tt) + 0.6 * Math.sin(2 * Math.PI * f * tt), tt) * 2) * Math.min(1, (STEP * 0.9 - tt) / 0.01), 0.24);
    }

    // open hat on the off-beat, closed hats/shaker on 16ths
    if (groove && s % 4 === 2) put(t, 0.22, hat(14, 0.55), 0.09, 0.15);
    if (ph !== "logo" && (groove || ph === "intro" || ph === "break")) {
      const acc = s % 4 === 2 ? 1 : s % 2 ? 0.55 : 0.35;
      const g = ph === "intro" ? 0.035 * Math.min(1, (t + 0.4) / 2) : ph === "break" ? 0.03 : 0.05;
      put(t + swing, 0.06, hat(60, 0.75), g * acc, -0.35);
    }

    // clap/rim on 2 and 4
    if (groove && (s === 4 || s === 12)) { const h = hat(26, 0.35); put(t, 0.2, (tt) => h(tt) * (1 + 0.6 * Math.sin(2 * Math.PI * 1400 * tt)), 0.11, 0, 0.25); }

    // toms: an Afro-house pattern, plus a talking-drum bend every other bar
    const TOMS = { 3: [196, 30], 6: [147, 20], 10: [220, 40], 11: [165, 0], 14: [131, 30] };
    if ((groove || ph === "break") && TOMS[s]) {
      const [f, bend] = TOMS[s];
      put(t + swing, 0.35, tom(f, bend, 11), ph === "break" ? 0.16 : 0.12, (s % 3 - 1) * 0.55, 0.2);
    }
    if ((ph === "peak" || ph === "break") && bar % 2 === 1 && s === 15) put(t, 0.5, tom(110, 160, 6), 0.14, 0.3, 0.3);
    if (ph === "peak" && (s === 7 || s === 13)) put(t + swing, 0.12, tom(392, 60, 30), 0.06, 0.6);

    // the hook: a hypnotic minor pluck, A C E Bb A G…, through the delay
    if (groove || ph === "intro") {
      const HOOK = [69, -1, 72, -1, -1, 76, -1, 70, -1, 69, -1, -1, 67, -1, 72, -1];
      const n = HOOK[s];
      if (n > 0 && (ph !== "intro" || t > -0.5)) {
        const f = hz(n + (bar % 4 === 3 && s > 8 ? -2 : 0));
        const open = ph === "peak" ? 4200 : ph === "intro" ? 900 : 2600;
        const flt = svf((tt) => 300 + open * Math.exp(-tt * 14), 0.8);
        const g = ph === "intro" ? 0.05 : ph === "peak" ? 0.09 : 0.07;
        put(t + swing, 0.4, (tt) => flt(saw(f * tt) * 0.6 + Math.sin(2 * Math.PI * f * 2 * tt) * 0.2, tt) * Math.exp(-tt * 7), g, s % 2 ? 0.4 : -0.2, 0.55);
      }
    }
  }
}

// ---- riser into the drop, and a sub hit on it
{
  const len = Math.min(2.2, dropT);
  const r0 = dropT - len;
  const flt = svf((t) => 400 + 6000 * (t / len) ** 2, 0.7);
  put(r0, len, (t) => flt(rnd(), t) * (t / len) ** 2, 0.16, 0, 0.3);
  put(dropT, 1.2, (t) => Math.sin(2 * Math.PI * 41 * t) * Math.exp(-t * 3), 0.35);
}

// ---- the logo: one last stab with a long tail
{
  for (const n of [57, 60, 64, 69]) {
    const f = hz(n);
    const flt = svf((t) => 400 + 3000 * Math.exp(-t * 3), 0.9);
    put(logoT, 3.5, (t) => flt(saw(f * t) + saw(f * 1.004 * t), t) * Math.exp(-t * 1.2) * 0.5, 0.07, (n % 3 - 1) * 0.5, 0.7);
  }
  put(logoT, 1.5, (t) => Math.sin(2 * Math.PI * 41 * t) * Math.exp(-t * 2.2), 0.3);
}

// ---- space: dotted-eighth ping-pong delay plus a short room
{
  const d = Math.round(BEAT * 0.75 * SR);
  const dl = new Float64Array(N), dr = new Float64Array(N);
  for (let i = 0; i < N; i++) {
    dl[i] = sendL[i] + (i >= d ? dr[i - d] * 0.42 : 0);
    dr[i] = sendR[i] + (i >= d ? dl[i - d] * 0.42 : 0);
  }
  let yl = 0, yr = 0;
  for (let i = 0; i < N; i++) { yl += 0.25 * (dl[i] - yl); yr += 0.25 * (dr[i] - yr); L[i] += 0.32 * yl; R[i] += 0.32 * yr; }
  const taps = [[0.023, 0.5], [0.037, 0.4], [0.053, 0.3], [0.071, 0.22], [0.097, 0.15]];
  const rl = new Float64Array(N), rr = new Float64Array(N);
  for (const [k, [sec, g]] of taps.entries()) {
    const o = Math.round(sec * SR);
    for (let i = o; i < N; i++) { rl[i] += g * (k % 2 ? sendR : sendL)[i - o]; rr[i] += g * (k % 2 ? sendL : sendR)[i - o]; }
  }
  for (let i = 0; i < N; i++) { L[i] += 0.25 * rl[i]; R[i] += 0.25 * rr[i]; }
}

// ---- master: sidechain everything but the kick, glue, fades, normalise
{
  const kickOnly = new Float64Array(N);
  for (let bar = 0; bar < BARS; bar++) for (let b = 0; b < 4; b++) {
    const t = at(bar, b * 4);
    const ph = phase(t + 1e-4);
    if (ph !== "groove" && ph !== "peak") continue;
    const s = Math.round(t * SR);
    for (let i = Math.max(0, s); i < Math.min(N, s + 0.5 * SR); i++) kickOnly[i] += kick((i - s) / SR) * 0.62 * Math.min(1, (0.5 * SR - (i - s)) / (0.05 * SR));
  }
  for (let i = 0; i < N; i++) {
    const t = i / SR;
    const fade = Math.min(1, t / 0.15) * (t > DUR - 1.4 ? Math.max(0, (DUR - t) / 1.4) : 1);
    L[i] = (kickOnly[i] + (L[i] - kickOnly[i]) * duck[i]) * fade;
    R[i] = (kickOnly[i] + (R[i] - kickOnly[i]) * duck[i]) * fade;
    L[i] = Math.tanh(L[i] * 1.4) / 1.4; R[i] = Math.tanh(R[i] * 1.4) / 1.4;
  }
  let m = 0; for (let i = 0; i < N; i++) m = Math.max(m, Math.abs(L[i]), Math.abs(R[i]));
  for (let i = 0; i < N; i++) { L[i] *= 0.89 / m; R[i] *= 0.89 / m; }
}

const out = new URL("../public/sfx/", import.meta.url);
mkdirSync(out, { recursive: true });
const b = Buffer.alloc(44 + N * 4);
b.write("RIFF", 0); b.writeUInt32LE(36 + N * 4, 4); b.write("WAVE", 8); b.write("fmt ", 12);
b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(2, 22); b.writeUInt32LE(SR, 24);
b.writeUInt32LE(SR * 4, 28); b.writeUInt16LE(4, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(N * 4, 40);
for (let i = 0; i < N; i++) { b.writeInt16LE(Math.round(L[i] * 32000), 44 + i * 4); b.writeInt16LE(Math.round(R[i] * 32000), 46 + i * 4); }
writeFileSync(new URL("afrotech.wav", out), b);
console.log("afrotech written");
