// Shared motion and drawing pieces. The island here is a faithful copy of
// src-tauri/notchkit (IslandView.swift / Controller.swift): same sizes in
// points, same springs, same wave math, same colors.

import React from "react";
import { spring, useCurrentFrame } from "remotion";

export const FPS = 60;

// SwiftUI spring(response, dampingFraction) → mass-spring constants.
const swiftSpring = (response: number, damping: number) => ({
  mass: 1,
  stiffness: (2 * Math.PI / response) ** 2,
  damping: (4 * Math.PI * damping) / response,
});

export const S = {
  open: swiftSpring(0.46, 0.74),
  morph: swiftSpring(0.42, 0.84),
  close: swiftSpring(0.38, 0.94),
  pop: swiftSpring(0.3, 0.55),
  bloom: swiftSpring(0.36, 0.88),
  soft: swiftSpring(0.7, 0.9),
  snappy: swiftSpring(0.32, 0.8),
};
export type SpringCfg = typeof S.open;

export const sp = (frame: number, start: number, cfg: SpringCfg) =>
  frame < start ? 0 : spring({ frame: frame - start, fps: FPS, config: cfg });

export const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const ramp = (f: number, a: number, b: number) => (Number.isFinite(a) ? clamp((f - a) / (b - a)) : 0);
export const smooth = (t: number) => t * t * (3 - 2 * t);
export const easeOut = (t: number) => 1 - (1 - t) ** 3;

export const C = {
  bg: "#070708",
  accent: "#64d2ff",
  blue: "rgb(99,209,255)",
  green: "rgb(48,209,89)",
  orange: "rgb(255,158,10)",
  ink2: "rgba(235,235,245,0.62)",
  ink3: "rgba(235,235,245,0.42)",
};

export const FONT = '-apple-system, BlinkMacSystemFont, "SF Pro Display", "SF Pro Text", system-ui, sans-serif';

// ---- text measuring (the island sizes itself from its text, as in the app)

let ctx: CanvasRenderingContext2D | null = null;
export const measure = (text: string, font: string, tracking = 0) => {
  if (!ctx) ctx = document.createElement("canvas").getContext("2d");
  ctx!.font = `${font} ${FONT}`;
  return ctx!.measureText(text).width + tracking * text.length;
};

// ---- the island

export type Layout = { w: number; h: number; r: number; s: number };

export const L = {
  notch: { w: 185, h: 32, r: 9, s: 0 },
  compact: { w: 345, h: 70, r: 16, s: 6 },
  done: { w: 345, h: 38, r: 16, s: 6 },
};

export const mixLayout = (a: Layout, b: Layout, t: number): Layout => ({
  w: lerp(a.w, b.w, t), h: lerp(a.h, b.h, t), r: lerp(a.r, b.r, t), s: lerp(a.s, b.s, t),
});

/** Layout keyframes, each reached with its own spring (overshoot included). */
export type Key = { at: number; to: Layout | ((f: number) => Layout); cfg: SpringCfg };
export const layoutAt = (f: number, start: Layout, keys: Key[]): Layout => {
  let cur = start;
  for (const k of keys) {
    if (f < k.at) break;
    const to = typeof k.to === "function" ? k.to(f) : k.to;
    cur = mixLayout(cur, to, sp(f, k.at, k.cfg));
  }
  return cur;
};

const shapePath = (W: number, h: number, radius: number, shoulder: number) => {
  const left = shoulder, right = W - shoulder, bottom = h;
  if (bottom < 0.5 || right - left < 1) return "";
  const r = Math.max(0, Math.min(radius, (right - left) / 2, bottom));
  const s = Math.max(0, Math.min(shoulder, bottom - r));
  return [
    `M0 0`, `Q${left} 0 ${left} ${s}`, `L${left} ${bottom - r}`,
    `A${r} ${r} 0 0 0 ${left + r} ${bottom}`, `L${right - r} ${bottom}`,
    `A${r} ${r} 0 0 0 ${right} ${bottom - r}`, `L${right} ${s}`,
    `Q${right} 0 ${W} 0`, "Z",
  ].join(" ");
};

export const Island: React.FC<{ l: Layout; x?: number; children?: React.ReactNode; glow?: number; stroke?: number }> = ({ l, x = 0, children, glow = 0, stroke = 0 }) => {
  const W = l.w + 2 * l.s;
  return (
    <div style={{ position: "absolute", left: `calc(50% + ${x}px)`, top: 0, width: W, height: Math.max(l.h, 0), transform: "translateX(-50%)" }}>
      <svg width={W} height={Math.max(l.h, 1)} style={{ position: "absolute", left: 0, top: 0, overflow: "visible",
        filter: glow > 0 ? `drop-shadow(0 ${6 * glow}px ${18 * glow}px rgba(100,210,255,${0.22 * glow}))` : undefined }}>
        <path d={shapePath(W, l.h, l.r, l.s)} fill="#000" stroke={stroke ? `rgba(255,255,255,${0.16 * stroke})` : "none"} strokeWidth={0.8} />
      </svg>
      <div style={{ position: "absolute", left: l.s, top: 0, width: l.w, height: Math.max(l.h, 0), overflow: "hidden",
        borderBottomLeftRadius: l.r, borderBottomRightRadius: l.r, fontFamily: FONT, color: "#fff" }}>
        {children}
      </div>
    </div>
  );
};

/** Content comes into focus a beat after the shape starts to grow; leaves with a quick fade. */
export const bloomStyle = (f: number, inAt: number, outAt = Infinity): React.CSSProperties => {
  const p = sp(f, inAt + 5, S.bloom);
  const out = 1 - ramp(f, outAt, outAt + 6);
  return { opacity: clamp(p) * out, filter: `blur(${(1 - clamp(p)) * 5}px)`, transform: `scale(${0.86 + 0.14 * p})` };
};
export const popStyle = (f: number, inAt: number, outAt = Infinity): React.CSSProperties => {
  const p = sp(f, inAt + 2, S.pop);
  const out = 1 - ramp(f, outAt, outAt + 6);
  return { opacity: clamp(p * 1.4) * out, transform: `scale(${0.3 + 0.7 * p})` };
};

// ---- the wave

/** A believable speaking voice, 0…1, from a few layered rhythms. */
export const voice = (t: number) => {
  if (t < 0) return 0;
  const syll = 0.22 + 0.78 * Math.max(0, Math.sin(t * 2 * Math.PI * 2.7 + 2.2 * Math.sin(t * 1.3)));
  const phrase = 0.62 + 0.38 * Math.sin(t * 1.9 + 0.5);
  return clamp(syll ** 0.55 * phrase * (0.82 + 0.18 * Math.sin(t * 17.3)));
};

export const VoiceWave: React.FC<{ width: number; t: number; level: (t: number) => number; writing: number }> = ({ width, t, level, writing }) => {
  const barW = 3, gap = 2.6, minH = 3, range = 23;
  let count = Math.max(9, Math.floor((width + gap) / (barW + gap)));
  if (count % 2 === 0) count -= 1;
  const half = Math.floor(count / 2);
  const total = count * barW + (count - 1) * gap;
  const bars = [];
  for (let i = 0; i < count; i++) {
    const n = Math.abs(i - half);
    const d = n / Math.max(half, 1);
    const taper = 1 - 0.5 * d ** 1.6;
    const grain = 0.78 + 0.22 * Math.sin(i * 2.39 + t * 6.1);
    const ripple = 1.6 * (0.5 + 0.5 * Math.sin(t * 3.2 - n * 0.42)) * (1 - d);
    const loud = Math.min(1, level(t - n / 45) ** 0.75 * 1.45);
    const listening = range * loud * taper * grain + ripple;
    const wr = 3 + 8 * (0.5 + 0.5 * Math.sin(t * 7 - d * 9)) * taper;
    const h = minH + listening + (wr - listening) * writing;
    const edge = 1 - 0.6 * d ** 1.5;
    const shimmer = 0.5 + 0.5 * Math.sin(t * 7 - d * 9);
    const room = clamp((width / 2 - Math.abs((i - half) * (barW + gap))) / 10); // bars fade in as the island widens
    const op = edge * room * (1 - writing * (0.5 - 0.5 * shimmer));
    const col = `rgba(${255 * (1 - 0.61 * writing)},${255 * (1 - 0.18 * writing)},255,${op})`;
    bars.push(<rect key={i} x={i * (barW + gap)} y={19 - h / 2} width={barW} height={h} rx={barW / 2} fill={col} />);
  }
  return (
    <svg width={total} height={38} style={{ position: "absolute", left: "50%", top: 0, transform: "translateX(-50%)", overflow: "visible" }}>
      {bars}
    </svg>
  );
};

// ---- band pieces

const GLYPHS: Record<string, React.ReactNode> = {
  chat: <path fill="#fff" d="M4 5.5A3.5 3.5 0 0 1 7.5 2h9A3.5 3.5 0 0 1 20 5.5v7a3.5 3.5 0 0 1-3.5 3.5H11l-4.6 3.7c-.6.5-1.4.1-1.4-.7V16A3.5 3.5 0 0 1 4 12.5z" />,
  mail: <path fill="none" stroke="#fff" strokeWidth="2.2" strokeLinejoin="round" d="M3 6h18v12H3zM3 6l9 7 9-7" />,
  code: <path fill="none" stroke="#fff" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" d="M8 7l-5 5 5 5M16 7l5 5-5 5" />,
  doc: <path fill="none" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" d="M6 3h9l4 4v14H6zM9 11h7M9 15h7" />,
  wa: <path fill="#fff" d="M12 2.5a9.5 9.5 0 0 0-8.2 14.3L2.5 21.5l4.8-1.3A9.5 9.5 0 1 0 12 2.5z" />,
  ta: <path fill="none" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" d="M6 3h9l4 4v14H6zM9 11h7M9 15h7" />,
};
export const APP_COLORS: Record<string, string> = { wa: "#25D366", ta: "#E8A13A", chat: "#6E5BF6", mail: "#2F7BF6", code: "#1E9E8A", doc: "#E8A13A" };

export const AppBadge: React.FC<{ style?: React.CSSProperties; glyph?: string }> = ({ style, glyph = "chat" }) => (
  <div style={{ width: 22, height: 22, borderRadius: 6, background: APP_COLORS[glyph] ?? APP_COLORS.chat,
    display: "flex", alignItems: "center", justifyContent: "center", boxShadow: "inset 0 0.5px 0 rgba(255,255,255,.4)", ...style }}>
    <svg width="13" height="13" viewBox="0 0 24 24">{GLYPHS[glyph]}</svg>
  </div>
);

export const Lock: React.FC<{ size?: number; color?: string }> = ({ size = 8.5, color = "rgba(255,255,255,.55)" }) => (
  <svg width={size} height={size * 1.25} viewBox="0 0 16 20"><path fill={color} d="M3 9V6a5 5 0 0 1 10 0v3h.5A2.5 2.5 0 0 1 16 11.5v6a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 0 17.5v-6A2.5 2.5 0 0 1 2.5 9zm2.5 0h5V6a2.5 2.5 0 0 0-5 0z" /></svg>
);

export const Timer: React.FC<{ f: number; start: number; end?: number; locked?: number; lockAt?: number }> = ({ f, start, end = Infinity, locked = 0 }) => {
  const live = f < end;
  const secs = Math.max(0, Math.floor((Math.min(f, end) - start) / FPS));
  const breathe = live ? 0.55 + 0.45 * Math.sin((f / FPS) * 4) : 1;
  const pad = 7 * locked;
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 4, height: 20, padding: `0 ${pad}px`, marginRight: -pad,
      borderRadius: 10, background: `rgba(255,255,255,${0.08 * locked})` }}>
      <div style={{ width: 10, height: 10, position: "relative", display: "flex", alignItems: "center", justifyContent: "center" }}>
        <div style={{ position: "absolute", width: 6, height: 6, borderRadius: 3, background: live ? C.blue : "rgba(255,255,255,.35)",
          opacity: breathe * (1 - locked), transform: `scale(${1 - 0.7 * locked})` }} />
        <div style={{ position: "absolute", opacity: locked, transform: `scale(${0.3 + 0.7 * locked})`, display: "flex" }}><Lock /></div>
      </div>
      <span style={{ fontSize: 12.5, fontWeight: 600, fontVariantNumeric: "tabular-nums",
        color: `rgba(255,255,255,${live ? (locked > 0.5 ? 0.7 : 0.86) : 0.5})` }}>
        {`${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`}
      </span>
    </div>
  );
};

export const DoneMark: React.FC = () => (
  <svg width="22" height="22" viewBox="0 0 24 24">
    <circle cx="12" cy="12" r="11" fill={C.green} />
    <path d="M7 12.4l3.2 3.2L17.2 8.6" fill="none" stroke="#000" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

/** The top row level with the notch: app on the left, timer or check on the right. */
export const Band: React.FC<{ height: number; left?: React.ReactNode; right?: React.ReactNode }> = ({ height, left, right }) => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 0, height, display: "flex", alignItems: "center", justifyContent: "space-between", padding: "0 17px 0 16px" }}>
    <div style={{ width: 64, display: "flex" }}>{left}</div>
    <div style={{ width: 64, display: "flex", justifyContent: "flex-end" }}>{right}</div>
  </div>
);

// ---- notes

export const noteWidth = (text: string, hint: boolean, symbol: boolean, extra = 0) =>
  32 + (symbol ? 23 : 0) + measure(text, hint ? "500 12px" : "500 13px") + 2 + extra;

export const NoteRow: React.FC<{ top: number; text: string; hint?: boolean; icon?: React.ReactNode; tail?: React.ReactNode; style?: React.CSSProperties }> = ({ top, text, hint, icon, tail, style }) => (
  <div style={{ position: "absolute", top, left: 0, right: 0, display: "flex", justifyContent: "center", ...style }}>
    <div style={{ display: "flex", alignItems: "center", gap: 7, height: 26, whiteSpace: "nowrap" }}>
      {icon && <div style={{ width: 16, display: "flex", justifyContent: "center" }}>{icon}</div>}
      <span style={{ fontSize: hint ? 12 : 13, fontWeight: 500, color: hint ? "rgba(255,255,255,.58)" : "rgba(255,255,255,.94)" }}>{text}</span>
      {tail}
    </div>
  </div>
);

export const Keycap: React.FC<{ label: string; small?: boolean }> = ({ label }) => (
  <span style={{ fontSize: 11.5, fontWeight: 600, color: "rgba(255,255,255,.9)", padding: "0 6px", height: 20, display: "inline-flex",
    alignItems: "center", borderRadius: 5, background: "rgba(255,255,255,.14)", boxShadow: "inset 0 0 0 0.5px rgba(255,255,255,.12)", marginLeft: 1 }}>{label}</span>
);

export const useF = () => useCurrentFrame();
