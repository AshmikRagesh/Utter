// Reads public/voice/*.wav (48 kHz mono 16-bit) and writes src/voice.json:
// each line's length in frames (60 fps) and its loudness per frame, 0…1,
// so the island's wave moves with the actual voice.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";

const dir = new URL("../public/voice/", import.meta.url);
const out = {};
for (const file of readdirSync(dir).filter((f) => f.endsWith(".wav"))) {
  const buf = readFileSync(new URL(file, dir));
  let p = 12, data = null, rate = 48000;
  while (p < buf.length) {
    const id = buf.toString("ascii", p, p + 4), size = buf.readUInt32LE(p + 4);
    if (id === "fmt ") rate = buf.readUInt32LE(p + 12);
    if (id === "data") { data = buf.subarray(p + 8, p + 8 + size); break; }
    p += 8 + size + (size % 2);
  }
  const n = data.length / 2, per = rate / 60, frames = Math.ceil(n / per);
  const rms = [];
  for (let f = 0; f < frames; f++) {
    let s = 0, c = 0;
    for (let i = Math.floor(f * per); i < Math.min(n, Math.floor((f + 1) * per)); i++) { const v = data.readInt16LE(i * 2) / 32768; s += v * v; c++; }
    rms.push(Math.sqrt(s / Math.max(c, 1)));
  }
  const peak = Math.max(...rms);
  out[file.replace(".wav", "")] = { frames, level: rms.map((v) => Math.round(Math.min(1, v / (peak * 0.8)) * 1000) / 1000) };
}
writeFileSync(new URL("../src/voice.json", import.meta.url), JSON.stringify(out));
console.log(Object.entries(out).map(([k, v]) => `${k} ${v.frames}f`).join("\n"));
