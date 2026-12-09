// Synthesizes every sound in the promo (no samples, no licenses): a soft
// music bed and small UI sounds. Writes 48 kHz 16-bit WAVs to public/sfx.
// Run: node scripts/sfx.mjs

import { mkdirSync, writeFileSync } from "node:fs";

const SR = 48000;
const out = new URL("../public/sfx/", import.meta.url);
mkdirSync(out, { recursive: true });

function wav(name, left, right = left) {
  const n = left.length;
  const buf = Buffer.alloc(44 + n * 4);
  buf.write("RIFF", 0); buf.writeUInt32LE(36 + n * 4, 4); buf.write("WAVE", 8);
  buf.write("fmt ", 12); buf.writeUInt32LE(16, 16); buf.writeUInt16LE(1, 20); buf.writeUInt16LE(2, 22);
  buf.writeUInt32LE(SR, 24); buf.writeUInt32LE(SR * 4, 28); buf.writeUInt16LE(4, 32); buf.writeUInt16LE(16, 34);
  buf.write("data", 36); buf.writeUInt32LE(n * 4, 40);
  for (let i = 0; i < n; i++) {
    buf.writeInt16LE(Math.round(Math.max(-1, Math.min(1, left[i])) * 32000), 44 + i * 4);
    buf.writeInt16LE(Math.round(Math.max(-1, Math.min(1, right[i])) * 32000), 46 + i * 4);
  }
  writeFileSync(new URL(name, out), buf);
}

const buf = (sec) => new Float64Array(Math.round(sec * SR));
let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
const env = (t, a, d) => (t < 0 ? 0 : t < a ? t / a : Math.exp(-(t - a) / d));

/** One-pole lowpass/highpass in place. */
function lowpass(x, cutoff) {
  let y = 0;
  for (let i = 0; i < x.length; i++) {
    const c = typeof cutoff === "function" ? cutoff(i / SR) : cutoff;
    const a = 1 - Math.exp((-2 * Math.PI * c) / SR);
    y += a * (x[i] - y); x[i] = y;
  }
  return x;
}
function highpass(x, cutoff) {
  const low = lowpass(Float64Array.from(x), cutoff);
  for (let i = 0; i < x.length; i++) x[i] -= low[i];
  return x;
}
function normalize(x, peak = 0.9) {
  let m = 0; for (const v of x) m = Math.max(m, Math.abs(v));
  if (m > 0) for (let i = 0; i < x.length; i++) x[i] *= peak / m;
  return x;
}
/** A soft bell: a sine with a quiet inharmonic partial. */
function bell(x, start, freq, amp, decay) {
  const s = Math.round(start * SR);
  for (let i = s; i < x.length; i++) {
    const t = (i - s) / SR;
    const e = env(t, 0.004, decay);
    x[i] += amp * e * (Math.sin(2 * Math.PI * freq * t) + 0.18 * Math.sin(2 * Math.PI * freq * 2.76 * t) * Math.exp(-t / (decay * 0.3)));
  }
}
function sweep(x, start, f0, f1, dur, amp, attack = 0.01) {
  const s = Math.round(start * SR);
  let ph = 0;
  for (let i = s; i < Math.min(x.length, s + dur * SR * 3); i++) {
    const t = (i - s) / SR;
    const k = Math.min(1, t / dur);
    const f = f0 * Math.pow(f1 / f0, k);
    ph += (2 * Math.PI * f) / SR;
    x[i] += amp * Math.sin(ph) * env(t, attack, dur * 0.45);
  }
}
function noiseBurst(x, start, dur, amp, hp = 2000) {
  const s = Math.round(start * SR);
  const n = buf(dur * 4);
  for (let i = 0; i < n.length; i++) n[i] = rnd() * env(i / SR, 0.0005, dur);
  highpass(n, hp);
  for (let i = 0; i < n.length && s + i < x.length; i++) x[s + i] += amp * n[i];
}

// ---- UI sounds

{ const x = buf(0.08); noiseBurst(x, 0, 0.006, 0.9, 2500); noiseBurst(x, 0.018, 0.004, 0.45, 3500); sweep(x, 0, 2400, 1800, 0.01, 0.15); wav("click.wav", normalize(x, 0.7)); }

{ const x = buf(0.6); sweep(x, 0, 220, 480, 0.16, 0.8, 0.012); sweep(x, 0, 80, 120, 0.2, 0.5, 0.02);
  const n = buf(0.6); for (let i = 0; i < n.length; i++) n[i] = rnd() * env(i / SR, 0.03, 0.08); lowpass(n, 1800);
  for (let i = 0; i < x.length; i++) x[i] += 0.25 * n[i];
  wav("open.wav", normalize(lowpass(x, 3000), 0.75)); }

{ const x = buf(0.45); sweep(x, 0, 200, 140, 0.16, 0.6, 0.02);
  const n = buf(0.45); for (let i = 0; i < n.length; i++) n[i] = rnd() * env(i / SR, 0.06, 0.08);
  lowpass(n, (t) => 600 + 2400 * Math.exp(-t * 10));
  for (let i = 0; i < x.length; i++) x[i] += 0.5 * n[i];
  wav("morph.wav", normalize(x, 0.6)); }

{ const x = buf(1.2); bell(x, 0, 880, 0.6, 0.28); bell(x, 0.085, 1318.5, 0.55, 0.42); wav("done.wav", normalize(x, 0.7)); }

{ const x = buf(0.3); const n = buf(0.3); for (let i = 0; i < n.length; i++) n[i] = rnd() * env(i / SR, 0.02, 0.05);
  highpass(lowpass(n, 6000), 1200); for (let i = 0; i < x.length; i++) x[i] = n[i]; wav("paste.wav", normalize(x, 0.5)); }

{ const x = buf(0.5); noiseBurst(x, 0, 0.004, 0.6, 3000); bell(x, 0.01, 1046.5, 0.5, 0.12); bell(x, 0.07, 1568, 0.35, 0.15); wav("lock.wav", normalize(x, 0.6)); }

{ const x = buf(0.2); sweep(x, 0, 520, 980, 0.06, 0.8, 0.003); wav("pop.wav", normalize(x, 0.6)); }

{ const x = buf(0.6);
  for (const [st, f] of [[0, 311], [0.14, 262]]) {
    const s = Math.round(st * SR);
    for (let i = s; i < x.length; i++) { const t = (i - s) / SR; const e = t < 0.11 ? Math.min(1, t / 0.008) * (1 - t / 0.11) : 0;
      x[i] += 0.5 * e * (Math.sin(2 * Math.PI * f * t) + 0.3 * Math.sin(2 * Math.PI * f * 2 * t)); }
  }
  wav("error.wav", normalize(lowpass(x, 2500), 0.55)); }

{ const x = buf(0.7); sweep(x, 0, 90, 42, 0.22, 1, 0.003); noiseBurst(x, 0, 0.01, 0.25, 800); wav("thud.wav", normalize(x, 0.85)); }

{ const x = buf(0.8); for (let i = 0; i < x.length; i++) { const t = i / SR; x[i] = rnd() * Math.sin(Math.PI * Math.min(1, t / 0.6)) ** 2; }
  lowpass(x, (t) => 300 + 3500 * Math.sin(Math.PI * Math.min(1, t / 0.6))); wav("whoosh.wav", normalize(x, 0.6)); }

// typing-like ticks while the words stream in (1.6 s)
{ const x = buf(1.8); let t = 0; while (t < 1.55) { noiseBurst(x, t, 0.003, 0.3 + 0.25 * Math.abs(rnd()), 3000 + 2000 * Math.abs(rnd())); t += 0.055 + 0.04 * Math.abs(rnd()); }
  wav("ticks.wav", normalize(x, 0.5)); }

// the closing chord
{ const x = buf(2.6); [880, 1108.7, 1318.5, 1760].forEach((f, i) => bell(x, i * 0.035, f, 0.4, 0.9)); bell(x, 0, 440, 0.25, 1.2);
  wav("chime.wav", normalize(x, 0.7)); }

// ---- music bed: a warm pad with a soft pulse, 24 s

{
  const dur = 24.2;
  const L = buf(dur), R = buf(dur);
  const chords = [
    { at: 0, notes: [110, 164.81, 246.94, 277.18, 329.63] },        // A add9
    { at: 5.6, notes: [92.5, 138.59, 220, 277.18, 329.63] },         // F#m7
    { at: 11.2, notes: [73.42, 146.83, 220, 277.18, 369.99] },       // D maj7
    { at: 16.4, notes: [82.41, 123.47, 207.65, 246.94, 329.63] },    // E
    { at: 20.4, notes: [110, 164.81, 220, 277.18, 329.63, 493.88] }, // A, brighter for the ending
  ];
  for (let c = 0; c < chords.length; c++) {
    const { at, notes } = chords[c];
    const end = chords[c + 1]?.at ?? dur;
    for (const [k, f] of notes.entries()) {
      for (const det of [-0.12, 0.12]) {
        let ph = Math.random() * 6;
        for (let i = Math.round((at - 0.4) * SR); i < Math.min(L.length, Math.round((end + 0.6) * SR)); i++) {
          if (i < 0) continue;
          const t = i / SR;
          const fade = Math.min(1, (t - at + 0.4) / 0.9) * Math.min(1, (end + 0.6 - t) / 0.9);
          if (fade <= 0) continue;
          ph += (2 * Math.PI * f * (1 + det / 100)) / SR;
          // a few soft harmonics, gently moving
          const v = Math.sin(ph) + 0.35 * Math.sin(2 * ph) + 0.12 * Math.sin(3 * ph);
          const amp = 0.055 * fade * (1 - 0.1 * k) * (0.85 + 0.15 * Math.sin(t * 0.7 + k));
          (det < 0 ? L : R)[i] += amp * v;
        }
      }
    }
  }
  lowpass(L, (t) => 900 + 700 * Math.min(1, t / 20)); lowpass(R, (t) => 900 + 700 * Math.min(1, t / 20));
  // soft pulse at 100 bpm from the moment the Mac appears until the logo
  const beat = 60 / 100;
  for (let b = 0.74; b < 21.6; b += beat) {
    const s = Math.round(b * SR); let ph = 0;
    for (let i = s; i < Math.min(L.length, s + 0.4 * SR); i++) {
      const t = (i - s) / SR; const f = 48 + 40 * Math.exp(-t * 30); ph += (2 * Math.PI * f) / SR;
      const v = 0.32 * Math.sin(ph) * Math.exp(-t / 0.12); L[i] += v; R[i] += v;
    }
    // a whisper of a shaker on the off-beat
    const n = buf(0.06); for (let i = 0; i < n.length; i++) n[i] = rnd() * env(i / SR, 0.002, 0.018); highpass(n, 6000);
    const o = Math.round((b + beat / 2) * SR);
    for (let i = 0; i < n.length && o + i < L.length; i++) { L[o + i] += 0.05 * n[i]; R[o + i] += 0.04 * n[i]; }
  }
  // fade the tail
  for (let i = 0; i < L.length; i++) { const t = i / SR; const g = t < 0.3 ? t / 0.3 : t > 22.6 ? Math.max(0, (dur - t) / (dur - 22.6)) : 1; L[i] *= g; R[i] *= g; }
  let m = 0; for (let i = 0; i < L.length; i++) m = Math.max(m, Math.abs(L[i]), Math.abs(R[i]));
  for (let i = 0; i < L.length; i++) { L[i] *= 0.8 / m; R[i] *= 0.8 / m; }
  wav("music.wav", L, R);
}

// ---- the voice, without words: a soft breathy tone that swells and falls
// with the rhythm of each recorded line (src/voice.json), so the island's
// wave has something to follow but nobody hears a robot reading.

{
  const { readFileSync } = await import("node:fs");
  const voice = JSON.parse(readFileSync(new URL("../src/voice.json", import.meta.url), "utf8"));
  const notes = [220, 277.18, 329.63, 440];
  for (const [name, { level }] of Object.entries(voice)) {
    const dur = level.length / 60 + 0.4;
    const L = buf(dur), R = buf(dur);
    // smooth the loudness so syllables become gentle swells
    let e = 0;
    const envAt = new Float64Array(L.length);
    for (let i = 0; i < L.length; i++) {
      const fr = (i / SR) * 60;
      const a = level[Math.floor(fr)] ?? 0, b = level[Math.floor(fr) + 1] ?? 0;
      const target = a + (b - a) * (fr % 1);
      e += (target - e) * (target > e ? 0.0009 : 0.00035);
      envAt[i] = e;
    }
    const breath = buf(dur); for (let i = 0; i < breath.length; i++) breath[i] = rnd();
    highpass(lowpass(breath, 3200), 700);
    const phases = notes.map(() => Math.random() * 6);
    for (let i = 0; i < L.length; i++) {
      const t = i / SR, env = envAt[i];
      let tone = 0;
      notes.forEach((f, k) => {
        phases[k] += (2 * Math.PI * f * (1 + 0.003 * Math.sin(t * 5.2 + k))) / SR;
        tone += Math.sin(phases[k]) * (k === 0 ? 0.5 : 0.28);
      });
      const v = env * (0.55 * tone + 0.6 * breath[i]);
      L[i] = v * (1 + 0.08 * Math.sin(t * 1.3)); R[i] = v * (1 - 0.08 * Math.sin(t * 1.3));
    }
    lowpass(L, (t) => 1400 + 900 * Math.sin(t * 2.1) ** 2); lowpass(R, (t) => 1400 + 900 * Math.cos(t * 2.1) ** 2);
    let m = 0; for (let i = 0; i < L.length; i++) m = Math.max(m, Math.abs(L[i]), Math.abs(R[i]));
    for (let i = 0; i < L.length; i++) { L[i] *= 0.7 / m; R[i] *= 0.7 / m; }
    wav(`voice-${name}.wav`, L, R);
  }
}

console.log("sounds written");
