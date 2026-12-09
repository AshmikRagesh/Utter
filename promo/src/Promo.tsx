// Utter promo, v3: dark and flat, serif headlines, the island as the hero
// on a Mac screen, morphing through every state without a cut.

import React from "react";
import { AbsoluteFill, Audio, Img, Sequence, staticFile } from "remotion";
import {
  AppBadge, Band, bloomStyle, C, clamp, DoneMark, easeOut, FONT, FPS, Island, Key as LKey, Keycap, L, Layout, layoutAt,
  lerp, Lock, measure, noteWidth, NoteRow, popStyle, ramp, smooth, S, sp, Timer, useF, voice, VoiceWave,
} from "./kit";

const D = {
  canvas: "#0A0A0B",
  ink: "#F5F5F7",
  muted: "rgba(235,235,245,.56)",
  faint: "rgba(235,235,245,.3)",
  bezel: "#1B1B1E",
  screen: "#2C3039",
  doc: "#1C1D22",
  accent: "#64d2ff",
};
const SERIF = 'ui-serif, "New York", Georgia, serif';
const MONO = 'ui-monospace, "SF Mono", Menlo, monospace';

// ============================================================ timeline (60 fps, 12 s)
const T = {
  hookOut: 46,
  macIn: 44,
  open: 92, type: 100, rate: 44, release: 192, done: 226, paste: 229, closeA: 276,
  hf: 298, lock: 312,
  smart: 356, smartDone: 386,
  card: 414, click: 448, copied: 454,
  quiet: 472, nothing: 498,
  macOut: 524,
  words: [530, 556, 582],
  wordsOut: 604,
  outro: 600,
};

export const Promo: React.FC = () => {
  const f = useF();
  return (
    <AbsoluteFill style={{ background: D.canvas, fontFamily: FONT, overflow: "hidden" }}>
      {f < 64 && <Hook />}
      {f >= T.macIn - 2 && f < T.macOut + 26 && <MacScene />}
      {f >= 522 && f < 616 && <Words />}
      {f >= 596 && <Outro />}
      {f >= 524 && <TopIsland f={f} />}
      <Sound />
    </AbsoluteFill>
  );
};

// ============================================================ shared motion

/** v1's word swap: rise in from below out of a blur, leave upwards into one. */
const swap = (f: number, inAt: number, outAt: number, dist = 50): React.CSSProperties => {
  const p = sp(f, inAt, S.snappy);
  const o = sp(f, outAt, S.snappy);
  return {
    opacity: clamp(p * 1.3) * (1 - clamp(o * 1.6)),
    filter: `blur(${(1 - clamp(p)) * 14 + o * 14}px)`,
    transform: `translateY(${(1 - p) * dist - o * dist}px)`,
  };
};

// ============================================================ 1 · hook

const Hook: React.FC = () => {
  const f = useF();
  const out = sp(f, T.hookOut, S.snappy);
  const line = (at: number, text: string, color: string) => (
    <div style={{ ...swap(f, at, Infinity, 70), color }}>{text}</div>
  );
  return (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", fontFamily: SERIF, fontSize: 150, lineHeight: 1.04,
      letterSpacing: "-0.028em", fontWeight: 500, textAlign: "center",
      opacity: 1 - clamp(out * 1.5), filter: `blur(${out * 16}px)`, transform: `translateY(${-out * 60}px)` }}>
      {line(2, "Typing is slow.", D.ink)}
      {line(16, "Talking isn't.", D.faint)}
    </AbsoluteFill>
  );
};

// ============================================================ 2 · the Mac

const HEADS = [
  { at: 50, title: "The notch on your Mac now listens.", body: "Meet Utter: free voice dictation for Mac." },
  { at: T.open, title: "Hold fn. Watch your words appear.", body: "Utter types what you say, live, in the notch." },
  { at: T.paste, title: "Let go. It's typed where you are.", body: "Any app, any text field." },
  { at: T.hf, title: "Long thought? Go hands-free.", body: "Double-tap fn and keep talking." },
  { at: T.smart, title: "Say it messy. Get it clean.", body: "Corrections and ums, fixed on your Mac." },
  { at: T.card, title: "No text field? Nothing's lost.", body: "Your words wait in the notch. Copy in one click." },
  { at: T.quiet, title: "Silence stays silent.", body: "Noise never turns into made-up words." },
];

const Header: React.FC<{ f: number }> = ({ f }) => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 84, height: 200 }}>
    {HEADS.map((h, i) => {
      const next = HEADS[i + 1]?.at ?? T.macOut;
      if (f < h.at - 1 || f > next + 24) return null;
      return (
        <div key={h.at} style={{ position: "absolute", left: 0, right: 0, top: 0, textAlign: "center" }}>
          <div style={{ fontFamily: SERIF, fontSize: 80, lineHeight: 1.05, letterSpacing: "-0.026em", fontWeight: 500, color: D.ink, ...swap(f, h.at, next) }}>
            {h.title}
          </div>
          <div style={{ fontSize: 30, color: D.muted, marginTop: 20, letterSpacing: "-0.01em", ...swap(f, h.at + 4, next - 2, 30) }}>
            {h.body}
          </div>
        </div>
      );
    })}
  </div>
);

const MS = 2.4;          // points → pixels on the Mac
const MW = 1600, BEZ = 20;
const INNER = MW - 2 * BEZ;

const MenuBar: React.FC = () => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 0, height: 32, background: "rgba(255,255,255,.07)",
    display: "flex", alignItems: "center", justifyContent: "space-between", padding: "0 18px", fontSize: 13, color: "rgba(255,255,255,.9)" }}>
    <div style={{ display: "flex", gap: 20 }}><b>Docs</b><span>File</span><span>Edit</span><span>Format</span><span>View</span></div>
    <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
      <svg width="12" height="15" viewBox="0 0 14 16"><rect x="4" y="1" width="6" height="9" rx="3" fill="#fff" />
        <path d="M1.5 7.5a5.5 5.5 0 0 0 11 0M7 13v2.2" stroke="#fff" strokeWidth="1.4" fill="none" strokeLinecap="round" /></svg>
      <svg width="16" height="12" viewBox="0 0 16 12"><path d="M8 11.2l2.2-2.6a3.2 3.2 0 0 0-4.4 0zM3.2 6a7 7 0 0 1 9.6 0l1.4-1.6a9.2 9.2 0 0 0-12.4 0zM.4 3a11 11 0 0 1 15.2 0L16 2.6" fill="#fff" /></svg>
      <svg width="25" height="12" viewBox="0 0 25 12"><rect x=".5" y=".5" width="21" height="11" rx="3" stroke="rgba(255,255,255,.45)" fill="none" />
        <rect x="2.5" y="2.5" width="15" height="7" rx="1.5" fill="#fff" /><rect x="23" y="4" width="1.6" height="4" rx=".8" fill="rgba(255,255,255,.45)" /></svg>
      <span>Wed 9:41</span>
    </div>
  </div>
);

const Caret: React.FC<{ f: number }> = ({ f }) => (
  <span style={{ display: "inline-block", width: 1.5, height: 17, background: D.accent, verticalAlign: "-3px", marginLeft: 1,
    opacity: Math.floor(f / 30) % 2 === 0 ? 1 : 0 }} />
);

const PASTED = "Ship the new onboarding Thursday, and loop in Priya on the copy.";
const LIVE = "Ship the new onboarding Thursday and loop in Priya on the copy";

const cascade = (text: string, f: number, at: number, step = 1.2) =>
  text.split(" ").map((w, i) => {
    const p = sp(f, at + i * step, S.bloom);
    return (
      <span key={i} style={{ display: "inline-block", marginRight: 4, opacity: clamp(p * 1.4), filter: `blur(${(1 - clamp(p)) * 4}px)`,
        transform: `translateY(${(1 - p) * 6}px)` }}>{w}</span>
    );
  });

const fadeBetween = (f: number, a: number, b: number) => ramp(f, a, a + 8) * (1 - ramp(f, b, b + 8));

const Doc: React.FC<{ f: number }> = ({ f }) => {
  const focused = 1 - smooth(ramp(f, T.card, T.card + 14)) + smooth(ramp(f, T.quiet, T.quiet + 14));
  const highlight = ramp(f, T.paste, T.paste + 6) * (1 - ramp(f, T.paste + 40, T.paste + 70));
  const strike = (a: number) => easeOut(ramp(f, a, a + 10));
  const S2 = ({ children, at }: { children: string; at: number }) => (
    <span style={{ position: "relative", color: `rgba(235,235,245,${0.5 - 0.22 * strike(at)})` }}>{children}
      <span style={{ position: "absolute", left: 0, top: "55%", height: 1.5, width: `${100 * strike(at)}%`, background: C.orange, borderRadius: 1 }} />
    </span>
  );
  return (
    <div style={{ position: "absolute", left: "50%", top: 112, width: 480, height: 250, transform: `translateX(-50%) scale(${0.97 + 0.03 * focused})`,
      background: D.doc, borderRadius: 12, boxShadow: "0 0 0 0.5px rgba(255,255,255,.12), 0 16px 40px rgba(0,0,0,.35)",
      opacity: 0.3 + 0.7 * focused, overflow: "hidden" }}>
      <div style={{ height: 30, display: "flex", alignItems: "center", gap: 7, padding: "0 12px", borderBottom: "0.5px solid rgba(255,255,255,.08)" }}>
        {["#ff5f57", "#febc2e", "#28c840"].map((c) => <span key={c} style={{ width: 10, height: 10, borderRadius: 5, background: c }} />)}
        <span style={{ marginLeft: 10, fontSize: 12, color: "rgba(235,235,245,.5)", fontWeight: 500 }}>Launch notes</span>
      </div>
      <div style={{ position: "relative", padding: "16px 22px", fontSize: 15, lineHeight: "22px", color: D.ink }}>
        {/* empty, before the first dictation and again at the end */}
        <div style={{ position: "absolute", left: 22, top: 16, opacity: fadeBetween(f, 0, T.paste - 8) + fadeBetween(f, T.quiet, 9999) }}>
          <span style={{ color: "rgba(235,235,245,.32)" }}>Start writing…</span><Caret f={f} />
        </div>
        {/* pasted */}
        <div style={{ position: "absolute", left: 22, right: 22, top: 16, opacity: f < T.paste ? 0 : 1 - ramp(f, T.smart, T.smart + 6) }}>
          <span style={{ background: `rgba(100,210,255,${0.2 * highlight})`, borderRadius: 3 }}>{cascade(PASTED, f, T.paste)}</span><Caret f={f} />
        </div>
        {/* smart formatting */}
        <div style={{ position: "absolute", left: 22, right: 22, top: 16, opacity: f < T.smart ? 0 : fadeBetween(f, T.smart + 7, T.card + 20) }}>
          <div style={{ fontFamily: MONO, fontSize: 9.5, letterSpacing: "0.08em", color: "rgba(235,235,245,.42)", marginBottom: 6 }}>YOU SAID</div>
          <div style={{ color: "rgba(235,235,245,.5)" }}>
            <S2 at={T.smart + 8}>um so</S2> we meet at <S2 at={T.smart + 13}>5, no,</S2> 6 and <S2 at={T.smart + 18}>uh</S2> bring the <S2 at={T.smart + 22}>the</S2> deck
          </div>
          <div style={{ height: 0.5, background: "rgba(255,255,255,.1)", margin: "14px 0" }} />
          <div style={{ fontFamily: MONO, fontSize: 9.5, letterSpacing: "0.08em", color: D.accent, marginBottom: 6, opacity: ramp(f, T.smartDone, T.smartDone + 6) }}>UTTER TYPED</div>
          <div style={{ fontSize: 17, fontWeight: 500 }}>{f >= T.smartDone && cascade("We meet at 6 and bring the deck.", f, T.smartDone + 2)}</div>
        </div>
      </div>
    </div>
  );
};

// ---- the island's whole life on the Mac

const typedAt = (f: number) => clamp(((f - T.type) * T.rate) / FPS, 0, LIVE.length);
const liveW = (f: number) => {
  const n = typedAt(f);
  return Math.min(Math.max(345, measure(LIVE.slice(0, Math.floor(n)), "400 14px", 0.1) + (n % 1) * 8 + 40), 440);
};
const HF_NOTE = "Hands-free on. Tap fn when you're done.";
const NOTHING = "Didn't catch that. Try again.";
const CARD_TEXT = "Pick up milk, eggs and coffee on the way home.";
const R = (w: number, h: number, r = 20): Layout => ({ w, h, r, s: 6 });

const KEYS: LKey[] = [
  { at: T.open, to: L.compact, cfg: S.open },
  { at: T.type, to: (f) => R(liveW(f), 110), cfg: S.morph },
  { at: T.done, to: L.done, cfg: S.morph },
  { at: T.closeA, to: L.notch, cfg: S.close },
  { at: T.hf, to: L.compact, cfg: S.open },
  { at: T.lock, to: R(Math.max(345, noteWidth(HF_NOTE, true, true)), 100), cfg: S.morph },
  { at: T.smart, to: L.compact, cfg: S.morph },
  { at: T.smartDone, to: L.done, cfg: S.morph },
  { at: T.card, to: { w: 420, h: 218, r: 26, s: 6 }, cfg: S.open },
  { at: T.copied, to: R(Math.max(345, noteWidth("Copied to clipboard", false, true, 46)), 63), cfg: S.morph },
  { at: T.quiet, to: L.compact, cfg: S.morph },
  { at: T.nothing, to: R(Math.max(345, noteWidth(NOTHING, false, true)), 63), cfg: S.morph },
  { at: T.macOut - 4, to: L.notch, cfg: S.close },
];

const heroLevel = (t: number) => {
  const fr = t * FPS;
  return voice(t) * ramp(fr, T.open + 4, T.open + 16) * (1 - ramp(fr, T.release - 26, T.release - 8));
};

const LiveLine: React.FC<{ f: number; width: number }> = ({ f, width }) => {
  const typed = typedAt(f);
  const whole = Math.floor(typed), partial = typed - whole;
  const shown = LIVE.slice(0, whole), next = LIVE[whole] ?? "";
  const available = width - 40;
  const lineW = measure(shown, "400 14px", 0.1) + partial * measure(next, "400 14px", 0.1);
  const overflow = Math.max(0, lineW - available);
  return (
    <div style={{ position: "absolute", top: 78, left: 20, width: available, height: 20, overflow: "hidden",
      WebkitMaskImage: overflow > 1 ? "linear-gradient(90deg, transparent 0, #000 16%)" : "none", opacity: 1 - ramp(f, T.done, T.done + 6) }}>
      <div style={{ position: "absolute", top: 1, left: overflow > 0 ? -overflow : (available - lineW) / 2, whiteSpace: "pre", fontSize: 14,
        letterSpacing: 0.1, color: "rgba(255,255,255,.66)" }}>{shown}<span style={{ opacity: partial }}>{next}</span></div>
    </div>
  );
};

const Wave: React.FC<{ f: number; w: number; inAt: number; outAt: number; level: (t: number) => number; writing: number }> = ({ f, w, inAt, outAt, level, writing }) =>
  f >= inAt && f < outAt + 8 ? (
    <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(f, inAt, outAt) }}>
      <VoiceWave width={w - 36} t={f / FPS} level={level} writing={writing} />
    </div>
  ) : null;

const shown = (f: number, a: number, b: number) => f >= a && f < b + 8;

const MacIsland: React.FC<{ f: number }> = ({ f }) => {
  const l = layoutAt(f, L.notch, KEYS);
  const sh = ramp(f, T.nothing + 2, T.nothing + 27);
  const shake = sh > 0 && sh < 1 ? Math.sin(sh * Math.PI * 6) * 5 * (1 - sh) : 0;
  const press = ramp(f, T.click, T.click + 3) * (1 - ramp(f, T.click + 4, T.click + 8));
  const doneA = sp(f, T.done, S.morph) - sp(f, T.closeA, S.close);
  const doneB = sp(f, T.smartDone, S.morph) - sp(f, T.card, S.morph);
  return (
    <Island l={l} x={shake}>
      {/* 1 · talk → done */}
      {shown(f, T.open, T.closeA) && (
        <Band height={32 + 6 * doneA}
          left={<div style={bloomStyle(f, T.open, T.closeA)}><AppBadge /></div>}
          right={f < T.done ? <div style={bloomStyle(f, T.open, T.done)}><Timer f={f} start={T.open} end={T.release} /></div>
            : <div style={popStyle(f, T.done, T.closeA)}><DoneMark /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={T.open} outAt={T.done} level={heroLevel} writing={smooth(ramp(f, T.release, T.release + 24))} />
      {shown(f, T.type, T.done) && <LiveLine f={f} width={l.w} />}

      {/* 2 · hands-free */}
      {shown(f, T.hf, T.smart) && (
        <Band height={32} left={<div style={bloomStyle(f, T.hf)}><AppBadge /></div>}
          right={<div style={bloomStyle(f, T.hf)}><Timer f={f - T.hf + 83 * FPS} start={0} locked={clamp(sp(f, T.lock, S.pop))} /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={T.hf} outAt={T.smart} level={(t) => voice(t + 3)} writing={0} />
      {shown(f, T.lock, T.smart) && <NoteRow top={70} text={HF_NOTE} hint icon={<Lock size={10} color="rgba(255,255,255,.5)" />} style={bloomStyle(f, T.lock, T.smart)} />}

      {/* 3 · smart formatting: writing, then done */}
      {shown(f, T.smart, T.card) && (
        <Band height={32 + 6 * doneB} left={<div style={bloomStyle(f, T.smart, T.card)}><AppBadge /></div>}
          right={f < T.smartDone ? <div style={bloomStyle(f, T.smart, T.smartDone)}><Timer f={f} start={T.smart - 7 * FPS} end={T.smart - 1} /></div>
            : <div style={popStyle(f, T.smartDone, T.card)}><DoneMark /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={T.smart} outAt={T.smartDone} level={() => 0} writing={1} />

      {/* 4 · no text field → copied */}
      {shown(f, T.card, T.copied) && (
        <div style={{ position: "absolute", inset: 0, padding: "42px 20px 18px", ...bloomStyle(f, T.card, T.copied) }}>
          <div style={{ fontSize: 13, fontWeight: 600, color: "rgba(255,255,255,.95)" }}>No text field selected</div>
          <div style={{ fontSize: 12, color: "rgba(255,255,255,.5)", marginTop: 2 }}>Click into any text field to paste it there.</div>
          <div style={{ marginTop: 12, padding: 12, borderRadius: 14, background: "rgba(255,255,255,.08)", boxShadow: "inset 0 0 0 1px rgba(255,255,255,.06)",
            fontSize: 15, lineHeight: "22px", color: "#fff" }}>{CARD_TEXT}</div>
          <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 14 }}>
            <div style={{ height: 30, padding: "0 14px", borderRadius: 15, background: "rgba(255,255,255,.13)", display: "flex", alignItems: "center", gap: 5, fontSize: 13, fontWeight: 600 }}>
              Dismiss <span style={{ fontSize: 10.5, opacity: 0.45, fontWeight: 500 }}>esc</span></div>
            <div style={{ height: 30, padding: "0 14px", borderRadius: 15, background: `rgba(255,255,255,${0.9 + 0.1 * press})`, color: "#000",
              display: "flex", alignItems: "center", gap: 5, fontSize: 13, fontWeight: 600, transform: `scale(${1 - 0.06 * press})` }}>
              <svg width="11" height="12" viewBox="0 0 22 24"><rect x="7" y="1" width="14" height="17" rx="3" stroke="#000" strokeWidth="2.4" fill="none" /><path d="M4 6.5A3 3 0 0 0 1 9.5V20a3 3 0 0 0 3 3h9a3 3 0 0 0 3-3" stroke="#000" strokeWidth="2.4" fill="none" /></svg>
              Copy</div>
          </div>
        </div>
      )}
      {shown(f, T.copied, T.quiet) && (
        <NoteRow top={32} text="Copied to clipboard" style={bloomStyle(f, T.copied, T.quiet)}
          icon={<svg width="13" height="15" viewBox="0 0 20 24"><rect x="1.5" y="3" width="17" height="20" rx="3.5" fill="rgba(255,255,255,.75)" /><rect x="6" y="1" width="8" height="5" rx="2" fill="#fff" /></svg>}
          tail={<Keycap label="⌘V" />} />
      )}

      {/* 5 · silence */}
      {shown(f, T.quiet, T.nothing) && (
        <Band height={32} left={<div style={bloomStyle(f, T.quiet, T.nothing)}><AppBadge /></div>}
          right={<div style={bloomStyle(f, T.quiet, T.nothing)}><Timer f={f} start={T.quiet} /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={T.quiet} outAt={T.nothing} level={() => 0} writing={0} />
      {shown(f, T.nothing, T.macOut - 4) && (
        <NoteRow top={32} text={NOTHING} style={bloomStyle(f, T.nothing, T.macOut - 6)}
          icon={<svg width="15" height="14" viewBox="0 0 30 28">
            {[4, 10, 16, 22, 28].map((x, i) => <rect key={i} x={x - 1.6} y={14 - [4, 9, 12, 7, 3][i]} width="3.2" height={[8, 18, 24, 14, 6][i]} rx="1.6" fill={C.orange} />)}
            <path d="M3 25L27 3" stroke="#000" strokeWidth="5" /><path d="M3 25L27 3" stroke={C.orange} strokeWidth="2.6" strokeLinecap="round" />
          </svg>} />
      )}
    </Island>
  );
};

/** The pointer that clicks Copy, in points on the Mac. */
const Pointer: React.FC<{ f: number }> = ({ f }) => {
  if (f < T.card + 8 || f > T.copied + 14) return null;
  const move = smooth(ramp(f, T.card + 10, T.click - 4));
  const press = ramp(f, T.click, T.click + 3) * (1 - ramp(f, T.click + 4, T.click + 8));
  const x = lerp(590, 483, move), y = lerp(330, 186, move);
  return (
    <svg width="16" height="22" viewBox="0 0 16 22" style={{ position: "absolute", left: x - 1, top: y - 1,
      opacity: ramp(f, T.card + 8, T.card + 14) * (1 - ramp(f, T.copied + 6, T.copied + 14)),
      transform: `scale(${1 - 0.12 * press})`, transformOrigin: "1px 1px", filter: "drop-shadow(0 1px 2px rgba(0,0,0,.5))" }}>
      <path d="M1 1v17l4.6-4.2 3 6.8 3-1.3-3-6.6H15z" fill="#000" stroke="#fff" strokeWidth="1.4" strokeLinejoin="round" />
    </svg>
  );
};

const MacScene: React.FC = () => {
  const f = useF();
  const rise = sp(f, T.macIn, S.soft);
  const out = easeOut(ramp(f, T.macOut, T.macOut + 22));
  return (
    <AbsoluteFill style={{ opacity: 1 - out, filter: `blur(${out * 14}px)`, transform: `scale(${1 - 0.06 * out})` }}>
      <Header f={f} />
      <div style={{ position: "absolute", left: (1920 - MW) / 2, top: 340, width: MW, height: 1200, background: D.bezel, borderRadius: "54px 54px 0 0",
        padding: BEZ, boxShadow: "inset 0 0 0 1px rgba(255,255,255,.07)",
        transform: `translateY(${(1 - rise) * 640}px)`, opacity: clamp(rise * 2) }}>
        <div style={{ position: "relative", width: INNER, height: 1200, background: D.screen, borderRadius: "36px 36px 0 0", overflow: "hidden" }}>
          <div style={{ position: "absolute", left: 0, top: 0, width: INNER / MS, height: 1200 / MS, transform: `scale(${MS})`, transformOrigin: "0 0" }}>
            <Doc f={f} />
            <MenuBar />
            <MacIsland f={f} />
            <Pointer f={f} />
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};

// ============================================================ 3 · Free. Private. Open source.

const WORDS = ["Free", "Private", "Open source"];

const Words: React.FC = () => {
  const f = useF();
  return (
    <AbsoluteFill>
      {WORDS.map((w, i) => {
        const at = T.words[i];
        const next = T.words[i + 1] ?? T.wordsOut;
        const p = sp(f, at, S.snappy);
        const o = sp(f, next, S.snappy);
        if (f < at - 1 || o > 0.999) return null;
        return (
          <div key={w} style={{ position: "absolute", left: 0, right: 0, top: 400, height: 280, overflow: "hidden", display: "flex", justifyContent: "center" }}>
            <div style={{ fontFamily: SERIF, fontSize: 240, fontWeight: 500, letterSpacing: "-0.035em", color: D.ink, lineHeight: "280px", whiteSpace: "nowrap",
              transform: `translateY(${(1 - p) * 100 - o * 100}%)`, filter: `blur(${(1 - clamp(p)) * 10 + o * 10}px)` }}>
              {w}<span style={{ color: D.accent }}>.</span>
            </div>
          </div>
        );
      })}
    </AbsoluteFill>
  );
};

/** The island at the top of the frame for the ending: listening, then done. */
const TopIsland: React.FC<{ f: number }> = ({ f }) => {
  const openAt = 528, doneAt = 650;
  const l = layoutAt(f, L.notch, [
    { at: openAt, to: L.compact, cfg: S.open },
    { at: doneAt, to: L.done, cfg: S.morph },
  ]);
  const writing = smooth(ramp(f, doneAt - 26, doneAt - 4));
  return (
    <div style={{ position: "absolute", left: 0, top: 0, width: 1920 / 2.4, height: 200, transform: "scale(2.4)", transformOrigin: "0 0",
      opacity: ramp(f, 524, 530) }}>
      <Island l={l} stroke={1}>
        <Band height={32 + 6 * sp(f, doneAt, S.morph)} left={<div style={bloomStyle(f, openAt)}><AppBadge /></div>}
          right={f < doneAt ? <div style={bloomStyle(f, openAt, doneAt)}><Timer f={f} start={openAt} /></div> : <div style={popStyle(f, doneAt)}><DoneMark /></div>} />
        {f < doneAt + 8 && (
          <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(f, openAt, doneAt) }}>
            <VoiceWave width={l.w - 36} t={f / FPS} level={(t) => voice(t) * 0.9} writing={writing} />
          </div>
        )}
      </Island>
    </div>
  );
};

// ============================================================ 4 · logo

const Outro: React.FC = () => {
  const f = useF();
  const icon = sp(f, 608, S.pop);
  const drift = 1 + 0.02 * ramp(f, 600, 720);
  const tag = sp(f, 630, S.soft);
  const pill = sp(f, 642, S.soft);
  return (
    <AbsoluteFill style={{ opacity: ramp(f, 598, 606), transform: `scale(${drift})` }}>
      <div style={{ position: "absolute", top: 380, left: 0, right: 0, display: "flex", justifyContent: "center", alignItems: "center", gap: 40 }}>
        <Img src={staticFile("icon.png")} style={{ width: 200, height: 200, transform: `scale(${0.2 + 0.8 * icon}) rotate(${(1 - icon) * -14}deg)`, opacity: clamp(icon * 2) }} />
        <div style={{ display: "flex", fontFamily: SERIF, fontSize: 210, fontWeight: 500, letterSpacing: "-0.035em", color: D.ink, lineHeight: 1 }}>
          {"Utter".split("").map((ch, i) => {
            const p = sp(f, 614 + i * 2.5, S.snappy);
            return <span key={i} style={{ display: "inline-block", opacity: clamp(p * 1.4), transform: `translateY(${(1 - p) * 60}px)`, filter: `blur(${(1 - clamp(p)) * 10}px)` }}>{ch}</span>;
          })}
        </div>
      </div>
      <div style={{ position: "absolute", top: 650, left: 0, right: 0, textAlign: "center", fontSize: 44, letterSpacing: "-0.015em", color: D.muted,
        opacity: clamp(tag * 1.3), transform: `translateY(${(1 - tag) * 30}px)`, filter: `blur(${(1 - clamp(tag)) * 8}px)` }}>
        Voice dictation that lives in your notch.
      </div>
      <div style={{ position: "absolute", top: 760, left: 0, right: 0, display: "flex", justifyContent: "center", opacity: clamp(pill * 1.3), transform: `translateY(${(1 - pill) * 24}px)` }}>
        <div style={{ display: "flex", alignItems: "center", gap: 16, height: 62, padding: "0 30px", borderRadius: 31,
          boxShadow: "inset 0 0 0 1px rgba(255,255,255,.14)", fontFamily: MONO, fontSize: 21, letterSpacing: "0.06em", textTransform: "uppercase", color: "rgba(235,235,245,.8)" }}>
          <span>Free for Mac</span><span style={{ color: D.faint }}>/</span><span>Open source</span><span style={{ color: D.faint }}>/</span>
          <span>Hold <span style={{ border: "1px solid rgba(255,255,255,.3)", borderRadius: 8, padding: "1px 9px", color: D.accent }}>fn</span> to talk</span>
        </div>
      </div>
    </AbsoluteFill>
  );
};

// ============================================================ sound

const CUES: [string, number, number][] = [
  // [file, frame, volume]
  ["music.wav", 0, 0.55],
  ["thud.wav", 2, 0.5], ["thud.wav", 16, 0.4],
  ["whoosh.wav", T.macIn, 0.35],
  ["click.wav", T.open - 4, 0.6], ["open.wav", T.open, 0.6],
  ["ticks.wav", T.type, 0.22],
  ["click.wav", T.release, 0.45], ["done.wav", T.done, 0.55], ["paste.wav", T.paste, 0.35],
  ["open.wav", T.hf, 0.5], ["lock.wav", T.lock, 0.5],
  ["morph.wav", T.smart, 0.4], ["done.wav", T.smartDone, 0.45],
  ["open.wav", T.card, 0.5], ["click.wav", T.click, 0.6], ["pop.wav", T.copied, 0.5],
  ["morph.wav", T.quiet, 0.35], ["error.wav", T.nothing, 0.45],
  ["whoosh.wav", T.macOut - 6, 0.3],
  ["thud.wav", T.words[0], 0.6], ["thud.wav", T.words[1], 0.6], ["thud.wav", T.words[2], 0.65],
  ["chime.wav", 608, 0.55],
];

const Sound: React.FC = () => (
  <>
    {CUES.map(([file, at, volume], i) => (
      <Sequence key={i} from={at} layout="none">
        <Audio src={staticFile(`sfx/${file}`)} volume={volume} />
      </Sequence>
    ))}
  </>
);
