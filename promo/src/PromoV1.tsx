import React from "react";
import { AbsoluteFill, Img, staticFile } from "remotion";
import {
  AppBadge, Band, bloomStyle, C, clamp, DoneMark, easeOut, FONT, FPS, Island, Key, Keycap, L, layoutAt,
  lerp, Lock, measure, noteWidth, NoteRow, popStyle, ramp, smooth, S, sp, Timer, useF, voice, VoiceWave,
} from "./kit";

// ============================================================ timeline (60 fps)
//   0 – 330  Hero: hold fn → island opens → live words → writing → done → pasted
// 326 – 486  Four island states, side by side
// 482 – 606  Free. Private. Offline. Open source.
// 600 – 720  Logo

export const PromoV1: React.FC = () => {
  const f = useF();
  return (
    <AbsoluteFill style={{ background: C.bg, fontFamily: FONT, overflow: "hidden" }}>
      {f < 345 && <Hero />}
      {f >= 298 && f < 490 && <States />}
      {f >= 478 && f < 610 && <Words />}
      {f >= 596 && <Outro />}
      {f >= 478 && <AbsoluteFill style={{ opacity: ramp(f, 478, 490) }}><TopIsland f={f} openAt={484} doneAt={650} scale={2.4} /></AbsoluteFill>}
    </AbsoluteFill>
  );
};

// ============================================================ shared backdrops

const Wallpaper: React.FC<{ f: number; level?: number }> = ({ f, level = 0 }) => {
  const t = f / FPS;
  return (
    <AbsoluteFill style={{ background: "#07080b" }}>
      <div style={{ position: "absolute", left: 960 - 900 + 80 * Math.sin(t * 0.5), top: -620, width: 1800, height: 1300, borderRadius: "50%",
        background: "radial-gradient(closest-side, rgba(64,110,255,.42), rgba(64,110,255,0))", filter: "blur(20px)" }} />
      <div style={{ position: "absolute", left: 1150 + 60 * Math.cos(t * 0.4), top: 380, width: 1100, height: 900, borderRadius: "50%",
        background: "radial-gradient(closest-side, rgba(126,72,255,.26), rgba(126,72,255,0))" }} />
      <div style={{ position: "absolute", left: -200 + 50 * Math.sin(t * 0.3), top: 520, width: 1000, height: 800, borderRadius: "50%",
        background: "radial-gradient(closest-side, rgba(40,190,255,.16), rgba(40,190,255,0))" }} />
      <div style={{ position: "absolute", left: 960 - 700, top: -300, width: 1400, height: 700, borderRadius: "50%",
        background: `radial-gradient(closest-side, rgba(100,210,255,${0.22 * level}), rgba(100,210,255,0))` }} />
    </AbsoluteFill>
  );
};

const DotGrid: React.FC<{ f: number; opacity?: number }> = ({ f, opacity = 1 }) => (
  <AbsoluteFill style={{ opacity,
    backgroundImage: "radial-gradient(rgba(255,255,255,.09) 1.2px, transparent 1.4px)", backgroundSize: "34px 34px",
    backgroundPosition: `${(f * 0.25) % 34}px ${(f * 0.12) % 34}px`,
    maskImage: "radial-gradient(ellipse 60% 55% at 50% 50%, #000 30%, transparent 100%)" }} />
);

/** A Mac's top edge: menu bar with the notch in the middle, drawn in points. */
const MenuBar: React.FC<{ tray?: boolean }> = ({ tray = true }) => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 0, height: 32, background: "rgba(255,255,255,.055)",
    borderBottom: "0.5px solid rgba(255,255,255,.06)", display: "flex", alignItems: "center", justifyContent: "space-between",
    padding: "0 16px", fontSize: 13, color: "rgba(255,255,255,.88)", fontFamily: FONT }}>
    <div style={{ display: "flex", gap: 20 }}>
      <b style={{ fontWeight: 700 }}>Chat</b><span>File</span><span>Edit</span><span>View</span><span>Window</span>
    </div>
    <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
      {tray && (
        <svg width="14" height="16" viewBox="0 0 14 16"><rect x="4" y="1" width="6" height="9" rx="3" fill="#fff" />
          <path d="M1.5 7.5a5.5 5.5 0 0 0 11 0M7 13v2.2" stroke="#fff" strokeWidth="1.4" fill="none" strokeLinecap="round" /></svg>
      )}
      <svg width="16" height="12" viewBox="0 0 16 12"><path d="M8 11.2l2.2-2.6a3.2 3.2 0 0 0-4.4 0zM3.2 6a7 7 0 0 1 9.6 0l1.4-1.6a9.2 9.2 0 0 0-12.4 0zM.4 3a11 11 0 0 1 15.2 0L16 2.6" fill="#fff" /></svg>
      <svg width="25" height="12" viewBox="0 0 25 12"><rect x=".5" y=".5" width="21" height="11" rx="3" stroke="rgba(255,255,255,.5)" fill="none" />
        <rect x="2.5" y="2.5" width="15" height="7" rx="1.5" fill="#fff" /><rect x="23" y="4" width="1.6" height="4" rx=".8" fill="rgba(255,255,255,.5)" /></svg>
      <span>Wed 9:41</span>
    </div>
  </div>
);

// ============================================================ hero

const LIVE = "Ship the new onboarding Thursday and loop in Priya on the copy.";
const PASTED = "Ship the new onboarding Thursday, and loop in Priya on the copy.";
const H = { press: 20, open: 24, speak: 28, type: 50, rate: 37, release: 172, done: 216, paste: 220, close: 284, exit: 304 };
// points → pixels: starts close on the notch, settles back as the island grows
const heroScale = (f: number) => lerp(4.3, 3.25, easeOut(ramp(f, 0, 110)));

const typedAt = (f: number) => clamp(((f - H.type) * H.rate) / FPS, 0, LIVE.length);
const liveFont = "400 14px";
const liveWidth = (f: number) => {
  const n = typedAt(f);
  const w = measure(LIVE.slice(0, Math.floor(n)), liveFont, 0.1) + (n % 1) * 8;
  return Math.min(Math.max(345, w + 40), 440);
};
const heroLevel = (t: number) => {
  const fr = t * FPS;
  return voice(t) * ramp(fr, H.speak, H.speak + 12) * (1 - ramp(fr, 150, 168));
};

const LiveText: React.FC<{ f: number; width: number; text: string; typed: number }> = ({ width, text, typed }) => {
  const whole = Math.floor(typed);
  const partial = typed - whole;
  const shown = text.slice(0, whole);
  const next = whole < text.length ? text[whole] : "";
  const available = width - 40;
  const lineW = measure(shown, liveFont, 0.1) + partial * measure(next, liveFont, 0.1);
  const overflow = Math.max(0, lineW - available);
  const shift = overflow > 0 ? -overflow : (available - lineW) / 2;
  const fade = overflow > 1 ? "linear-gradient(90deg, transparent 0, #000 16%, #000 100%)" : "none";
  return (
    <div style={{ position: "absolute", top: 78, left: 20, width: available, height: 20, overflow: "hidden", WebkitMaskImage: fade }}>
      <div style={{ position: "absolute", left: 0, top: 1, transform: `translateX(${shift}px)`, whiteSpace: "pre", fontSize: 14,
        letterSpacing: 0.1, color: "rgba(255,255,255,.66)" }}>
        {shown}<span style={{ opacity: partial }}>{next}</span>
      </div>
    </div>
  );
};

const heroKeys: Key[] = [
  { at: H.open, to: L.compact, cfg: S.open },
  { at: H.type, to: (f) => ({ w: liveWidth(f), h: 110, r: 20, s: 6 }), cfg: S.morph },
  { at: H.done, to: L.done, cfg: S.morph },
  { at: H.close, to: L.notch, cfg: S.close },
];

const HeroIsland: React.FC<{ f: number }> = ({ f }) => {
  const l = layoutAt(f, L.notch, heroKeys);
  const t = f / FPS;
  const writing = smooth(ramp(f, H.release, H.release + 24));
  const doneP = sp(f, H.done, S.morph);
  const open = f >= H.open && f < H.close + 4;
  return (
    <Island l={l}>
      {open && (
        <>
          <Band height={32 + 6 * doneP}
            left={<div style={bloomStyle(f, H.open, H.close)}><AppBadge /></div>}
            right={f < H.done
              ? <div style={bloomStyle(f, H.open, H.done)}><Timer f={f} start={H.open} end={H.release} /></div>
              : <div style={popStyle(f, H.done, H.close)}><DoneMark /></div>} />
          {f < H.done + 8 && (
            <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(f, H.open, H.done) }}>
              <VoiceWave width={l.w - 36} t={t} level={heroLevel} writing={writing} />
            </div>
          )}
          {f >= H.type && f < H.done + 8 && (
            <div style={{ position: "absolute", inset: 0, opacity: 1 - ramp(f, H.done, H.done + 6) }}>
              <LiveText f={f} width={l.w} text={LIVE} typed={typedAt(f)} />
            </div>
          )}
        </>
      )}
    </Island>
  );
};

/** A real-looking fn key that you can see being held down. */
const FnKey: React.FC<{ press: number; scale?: number }> = ({ press, scale = 1 }) => (
  <div style={{ width: 132 * scale, height: 120 * scale, position: "relative" }}>
    <div style={{ position: "absolute", inset: 0, top: 10 * scale, borderRadius: 26 * scale, background: "#050506" }} />
    <div style={{ position: "absolute", inset: 0, bottom: 10 * scale, transform: `translateY(${8 * press * scale}px)`, borderRadius: 24 * scale,
      background: "linear-gradient(180deg,#34343a 0%,#1e1e22 100%)",
      boxShadow: `inset 0 ${1.5 * scale}px 0 rgba(255,255,255,.16), 0 0 ${40 * press * scale}px rgba(100,210,255,${0.35 * press})`,
      border: `${1 * scale}px solid rgba(255,255,255,${0.06 + 0.3 * press})`, display: "flex", flexDirection: "column", justifyContent: "space-between",
      padding: `${14 * scale}px ${16 * scale}px` }}>
      <span style={{ fontSize: 30 * scale, fontWeight: 500, color: press > 0.5 ? C.accent : "#e9e9ee", alignSelf: "flex-end", lineHeight: 1 }}>fn</span>
      <svg width={26 * scale} height={26 * scale} viewBox="0 0 24 24" fill="none" stroke={press > 0.5 ? C.accent : "#e9e9ee"} strokeWidth="1.6">
        <circle cx="12" cy="12" r="9.5" /><path d="M2.5 12h19M12 2.5c3 3.2 3 15.8 0 19M12 2.5c-3 3.2-3 15.8 0 19" />
      </svg>
    </div>
  </div>
);

const CAPTIONS = [
  { text: "Hold", at: 4 },
  { text: "Talk.", at: 60 },
  { text: "Let go.", at: H.release },
  { text: "It's typed.", at: H.paste + 4 },
];
const capFont = "600 104px";

const Caption: React.FC<{ f: number }> = ({ f }) => {
  let idx = -1;
  CAPTIONS.forEach((c, i) => { if (f >= c.at) idx = i; });
  // width of the word stack eases from word to word
  let w = 0;
  CAPTIONS.forEach((c, i) => {
    const cw = measure(c.text, capFont, -3.1) + 8;
    w = i === 0 ? cw * clamp(sp(f, c.at, S.morph) * 1.5) : lerp(w, cw, sp(f, c.at, S.morph));
  });
  const press = sp(f, H.press, S.pop) - sp(f, H.release, S.snappy);
  const keyIn = sp(f, 10, S.open) - sp(f, H.paste + 2, S.morph);
  return (
    <div style={{ position: "absolute", top: 470, left: 0, right: 0, height: 140, display: "flex", justifyContent: "center", alignItems: "center" }}>
      <div style={{ position: "relative", width: w, height: 140 }}>
        {CAPTIONS.map((c, i) => {
          if (i < idx - 1 || i > idx) return null;
          const p = sp(f, c.at, S.snappy);
          const next = CAPTIONS[i + 1];
          const out = next ? sp(f, next.at, S.snappy) : 0;
          return (
            <div key={c.text} style={{ position: "absolute", right: 0, top: 0, height: 140, display: "flex", alignItems: "center",
              fontSize: 104, fontWeight: 600, letterSpacing: -3.1, color: "#fff", whiteSpace: "nowrap",
              opacity: clamp(p * 1.3) * (1 - clamp(out * 1.6)),
              filter: `blur(${(1 - clamp(p)) * 14 + out * 14}px)`,
              transform: `translateY(${(1 - p) * 70 - out * 70}px)` }}>
              {c.text}
            </div>
          );
        })}
      </div>
      <div style={{ width: 160 * clamp(keyIn), overflow: "visible", display: "flex", justifyContent: "flex-end", height: 140, alignItems: "center" }}>
        <div style={{ opacity: clamp(keyIn), transform: `scale(${0.6 + 0.4 * keyIn}) translateY(${(1 - keyIn) * 30}px)` }}>
          <FnKey press={clamp(press)} />
        </div>
      </div>
    </div>
  );
};

const Composer: React.FC<{ f: number }> = ({ f }) => {
  const appear = sp(f, 2, S.soft);
  const words = PASTED.split(" ");
  const flash = ramp(f, H.paste, H.paste + 4) * (1 - ramp(f, H.paste + 10, H.paste + 40));
  const sent = sp(f, H.paste + 34, S.pop);
  const pasted = f >= H.paste;
  const caretOn = Math.floor(f / 30) % 2 === 0;
  return (
    <div style={{ position: "absolute", left: 960 - 600, top: 690, width: 1200, height: 200, borderRadius: 34,
      background: "rgba(20,21,26,.72)", backdropFilter: "blur(30px)",
      boxShadow: `0 30px 80px rgba(0,0,0,.5), inset 0 0 0 1.5px rgba(${flash > 0 ? "100,210,255" : "255,255,255"},${0.08 + 0.55 * flash}), 0 0 ${60 * flash}px rgba(100,210,255,${0.35 * flash})`,
      opacity: clamp(appear), transform: `translateY(${(1 - appear) * 60}px) scale(${0.96 + 0.04 * appear})`, padding: "26px 34px" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 14, fontSize: 24, color: C.ink3 }}>
        <div style={{ width: 34, height: 34, borderRadius: 17, background: "linear-gradient(135deg,#ff9f6b,#ff5e8a)" }} />
        <span style={{ color: C.ink2, fontWeight: 600 }}>#launch</span>
        <span>· Design team</span>
      </div>
      <div style={{ marginTop: 18, fontSize: 34, lineHeight: "46px", letterSpacing: -0.4, color: "#fff", maxWidth: 960, minHeight: 100 }}>
        {!pasted && <span style={{ color: "rgba(235,235,245,.28)" }}>Message #launch</span>}
        {pasted && words.map((w, i) => {
          const p = sp(f, H.paste + i * 1.4, S.bloom);
          return (
            <span key={i} style={{ display: "inline-block", marginRight: 10, opacity: clamp(p * 1.4), filter: `blur(${(1 - clamp(p)) * 8}px)`,
              transform: `translateY(${(1 - p) * 14}px)` }}>{w}</span>
          );
        })}
        <span style={{ display: "inline-block", width: 3, height: 40, background: C.accent, verticalAlign: "-6px", opacity: caretOn ? 1 : 0, marginLeft: pasted ? -4 : 2 }} />
      </div>
      <div style={{ position: "absolute", right: 26, bottom: 24, width: 56, height: 56, borderRadius: 28,
        background: `rgba(${lerp(255, 100, sent)},${lerp(255, 210, sent)},255,${lerp(0.1, 1, sent)})`, display: "flex", alignItems: "center", justifyContent: "center",
        transform: `scale(${1 + 0.12 * Math.sin(clamp(sent) * Math.PI)})` }}>
        <svg width="24" height="24" viewBox="0 0 24 24"><path d="M12 19V5M5.5 11.5L12 5l6.5 6.5" stroke={sent > 0.5 ? "#000" : "rgba(255,255,255,.5)"} strokeWidth="2.6" fill="none" strokeLinecap="round" strokeLinejoin="round" /></svg>
      </div>
    </div>
  );
};

const Hero: React.FC = () => {
  const f = useF();
  const exit = easeOut(ramp(f, H.exit, H.exit + 22));
  const level = heroLevel(f / FPS) * (f < H.done ? 1 : 0);
  const push = 1.035 - 0.035 * easeOut(ramp(f, 0, 300));
  return (
    <AbsoluteFill style={{ opacity: 1 - exit, filter: `blur(${exit * 14}px)`, transform: `scale(${push - 0.08 * exit})` }}>
      <Wallpaper f={f} level={level * 0.8 + (f >= H.open && f < H.done ? 0.35 : 0)} />
      <div style={{ position: "absolute", left: 0, top: 0, width: 1920 / heroScale(f), height: 1080 / heroScale(f), transform: `scale(${heroScale(f)})`, transformOrigin: "0 0" }}>
        <MenuBar />
        <HeroIsland f={f} />
      </div>
      <Caption f={f} />
      <Composer f={f} />
    </AbsoluteFill>
  );
};

// ============================================================ four states

const PW = 860, PH = 430;

const Panel: React.FC<{ i: number; f: number; ps?: number; title: string; sub: string; children: (lf: number) => React.ReactNode; extra?: (lf: number) => React.ReactNode }> = ({ i, f, ps = 2.05, title, sub, children, extra }) => {
  const start = 302 + i * 5;
  const p = sp(f, start, S.soft);
  const exit = easeOut(ramp(f, 470 + i * 2, 488));
  const lf = f - start - 8;
  const x = 960 + (i % 2 === 0 ? -PW - 18 : 18);
  const y = 540 + (i < 2 ? -PH - 18 : 18);
  return (
    <div style={{ position: "absolute", left: x, top: y, width: PW, height: PH, borderRadius: 38, overflow: "hidden",
      background: "linear-gradient(180deg,#14151b 0%,#0b0b0e 100%)", boxShadow: "inset 0 0 0 1px rgba(255,255,255,.07), 0 30px 70px rgba(0,0,0,.45)",
      opacity: clamp(p * 1.3) * (1 - exit), filter: `blur(${(1 - clamp(p)) * 16 + exit * 12}px)`,
      transform: `translateY(${(1 - p) * 70}px) scale(${0.92 + 0.08 * p + 0.05 * exit})` }}>
      <div style={{ position: "absolute", left: 0, top: -260, width: PW, height: 520, borderRadius: "50%",
        background: "radial-gradient(closest-side, rgba(70,120,255,.35), rgba(70,120,255,0))" }} />
      <div style={{ position: "absolute", left: 0, top: 0, width: PW / ps, height: PH / ps, transform: `scale(${ps})`, transformOrigin: "0 0" }}>
        <div style={{ position: "absolute", left: 0, right: 0, top: 0, height: 32, background: "rgba(255,255,255,.045)" }} />
        {children(lf)}
      </div>
      {extra?.(lf)}
      <div style={{ position: "absolute", left: 36, bottom: 26, display: "flex", alignItems: "baseline", gap: 14, whiteSpace: "nowrap" }}>
        <span style={{ fontSize: 34, fontWeight: 650, letterSpacing: -0.8, color: "#fff" }}>{title}</span>
        <span style={{ fontSize: 24, color: C.ink3, letterSpacing: -0.2 }}>{sub}</span>
      </div>
    </div>
  );
};

const HF_NOTE = "Hands-free on. Tap fn when you're done.";
const HandsFree = (lf: number) => {
  const lockAt = 34;
  const l = layoutAt(lf, L.notch, [
    { at: 4, to: L.compact, cfg: S.open },
    { at: lockAt, to: { w: Math.max(345, noteWidth(HF_NOTE, true, true)), h: 100, r: 20, s: 6 }, cfg: S.morph },
  ]);
  const locked = clamp(sp(lf, lockAt, S.pop));
  return (
    <Island l={l}>
      <Band height={32} left={<div style={bloomStyle(lf, 4)}><AppBadge /></div>}
        right={<div style={bloomStyle(lf, 4)}><Timer f={lf + 70} start={4} locked={locked} /></div>} />
      <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(lf, 4) }}>
        <VoiceWave width={l.w - 36} t={lf / FPS + 3} level={voice} writing={0} />
      </div>
      {lf >= lockAt && <NoteRow top={70} text={HF_NOTE} hint icon={<Lock size={10} color="rgba(255,255,255,.5)" />} style={bloomStyle(lf, lockAt)} />}
    </Island>
  );
};
const MiniFn = (lf: number) => {
  const tap = (a: number) => ramp(lf, a, a + 3) * (1 - ramp(lf, a + 5, a + 9));
  const press = Math.max(tap(16), tap(27));
  return (
    <div style={{ position: "absolute", right: 36, bottom: 24, opacity: clamp(ramp(lf, 0, 10)) * (1 - ramp(lf, 60, 76)) }}>
      <FnKey press={press} scale={0.62} />
    </div>
  );
};

const SmartFormat = (lf: number) => {
  const doneAt = 60;
  const l = layoutAt(lf, L.notch, [
    { at: 4, to: L.compact, cfg: S.open },
    { at: doneAt, to: L.done, cfg: S.morph },
  ]);
  return (
    <Island l={l}>
      <Band height={32 + 6 * sp(lf, doneAt, S.morph)} left={<div style={bloomStyle(lf, 4)}><AppBadge /></div>}
        right={lf < doneAt ? <div style={bloomStyle(lf, 4, doneAt)}><Timer f={lf} start={-80} end={-1} /></div>
          : <div style={popStyle(lf, doneAt)}><DoneMark /></div>} />
      {lf < doneAt + 8 && (
        <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(lf, 4, doneAt) }}>
          <VoiceWave width={l.w - 36} t={lf / FPS} level={() => 0} writing={1} />
        </div>
      )}
    </Island>
  );
};
const SmartText = (lf: number) => {
  const strike = easeOut(ramp(lf, 64, 76));
  const collapse = smooth(ramp(lf, 80, 98));
  const cutW = measure("5, no, ", "500 44px", -0.6);
  const appear = sp(lf, 8, S.soft);
  const six = ramp(lf, 80, 90) * (1 - ramp(lf, 104, 124));
  return (
    <div style={{ position: "absolute", left: 0, right: 0, top: 200, display: "flex", justifyContent: "center", fontSize: 44, fontWeight: 500,
      letterSpacing: -0.6, color: "#fff", whiteSpace: "pre", opacity: clamp(appear), transform: `translateY(${(1 - appear) * 20}px)` }}>
      <span style={{ color: "rgba(255,255,255,.92)" }}>Let's meet at </span>
      <span style={{ position: "relative", display: "inline-block", width: cutW * (1 - collapse), overflow: "hidden", opacity: 1 - collapse * 0.9, color: C.ink3 }}>
        5, no,{" "}
        <span style={{ position: "absolute", left: 0, top: "52%", height: 3, borderRadius: 2, width: (cutW - 14) * strike, background: C.orange }} />
      </span>
      <span style={{ color: `rgb(${lerp(255, 100, six)},${lerp(255, 210, six)},255)` }}>6</span>
      <span> tomorrow{lf > 92 ? "." : ""}</span>
    </div>
  );
};

const CARD_TEXT = "Pick up milk, eggs and coffee on the way home.";
const Card = (lf: number) => {
  const copyAt = 72;
  const cw = Math.max(345, noteWidth("Copied to clipboard", false, true, 20 + 26));
  const l = layoutAt(lf, L.notch, [
    { at: 4, to: { w: 420, h: 220, r: 26, s: 6 }, cfg: S.open },
    { at: copyAt + 6, to: { w: cw, h: 63, r: 20, s: 6 }, cfg: S.morph },
  ]);
  const press = ramp(lf, copyAt, copyAt + 3) * (1 - ramp(lf, copyAt + 4, copyAt + 8));
  // the pointer glides in and clicks Copy
  const move = smooth(ramp(lf, 30, 64));
  const cx = lerp(486, 462, move), cy = lerp(250, 156, move);
  return (
    <>
      <Island l={l}>
        {lf < copyAt + 14 && (
          <div style={{ position: "absolute", inset: 0, padding: "42px 20px 18px", ...bloomStyle(lf, 4, copyAt + 6) }}>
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
        {lf >= copyAt + 6 && (
          <NoteRow top={32} text="Copied to clipboard" style={bloomStyle(lf, copyAt + 6)}
            icon={<svg width="13" height="15" viewBox="0 0 20 24"><rect x="1.5" y="3" width="17" height="20" rx="3.5" fill="rgba(255,255,255,.75)" /><rect x="6" y="1" width="8" height="5" rx="2" fill="#fff" /></svg>}
            tail={<Keycap label="⌘V" />} />
        )}
      </Island>
      {lf > 24 && lf < copyAt + 16 && (
        <svg width="16" height="22" viewBox="0 0 16 22" style={{ position: "absolute", left: 286 + (cx - 330), top: cy, opacity: ramp(lf, 24, 32) * (1 - ramp(lf, copyAt + 8, copyAt + 16)),
          transform: `scale(${1 - 0.1 * press})`, filter: "drop-shadow(0 2px 3px rgba(0,0,0,.5))" }}>
          <path d="M1 1v17l4.6-4.2 3 6.8 3-1.3-3-6.6H15z" fill="#000" stroke="#fff" strokeWidth="1.4" strokeLinejoin="round" />
        </svg>
      )}
    </>
  );
};

const NOTHING = "Didn't catch that. Try again.";
const Silence = (lf: number) => {
  const noteAt = 54;
  const nw = Math.max(345, noteWidth(NOTHING, false, true));
  const l = layoutAt(lf, L.notch, [
    { at: 4, to: L.compact, cfg: S.open },
    { at: noteAt, to: { w: nw, h: 63, r: 20, s: 6 }, cfg: S.morph },
  ]);
  const sp6 = ramp(lf, noteAt + 2, noteAt + 27);
  const shake = Math.sin(sp6 * Math.PI * 6) * 5 * (1 - sp6) * (sp6 > 0 && sp6 < 1 ? 1 : 0);
  return (
    <Island l={l} x={shake}>
      {lf < noteAt + 8 && (
        <>
          <Band height={32} left={<div style={bloomStyle(lf, 4, noteAt)}><AppBadge /></div>}
            right={<div style={bloomStyle(lf, 4, noteAt)}><Timer f={lf} start={4} /></div>} />
          <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(lf, 4, noteAt) }}>
            <VoiceWave width={l.w - 36} t={lf / FPS} level={() => 0} writing={0} />
          </div>
        </>
      )}
      {lf >= noteAt && (
        <NoteRow top={32} text={NOTHING} style={bloomStyle(lf, noteAt)}
          icon={<svg width="15" height="14" viewBox="0 0 30 28" style={{ transform: `scale(${1 + 0.25 * Math.sin(ramp(lf, noteAt + 7, noteAt + 19) * Math.PI)})` }}>
            {[4, 10, 16, 22, 28].map((x, i) => <rect key={i} x={x - 1.6} y={14 - [4, 9, 12, 7, 3][i]} width="3.2" height={[8, 18, 24, 14, 6][i]} rx="1.6" fill={C.orange} />)}
            <path d="M3 25L27 3" stroke="#000" strokeWidth="5" /><path d="M3 25L27 3" stroke={C.orange} strokeWidth="2.6" strokeLinecap="round" />
          </svg>} />
      )}
    </Island>
  );
};

const States: React.FC = () => {
  const f = useF();
  return (
    <AbsoluteFill>
      <Wallpaper f={f} />
      <AbsoluteFill style={{ background: "rgba(7,8,11,.55)" }} />
      <Panel i={0} f={f} title="Hands-free" sub="Double-tap fn" extra={MiniFn}>{HandsFree}</Panel>
      <Panel i={1} f={f} title="Smart formatting" sub="Keeps what you meant" extra={SmartText}>{SmartFormat}</Panel>
      <Panel i={2} f={f} ps={1.6} title="No text field?" sub="Copy in one click">{Card}</Panel>
      <Panel i={3} f={f} title="Only what you said" sub="Noise stays out">{Silence}</Panel>
    </AbsoluteFill>
  );
};

// ============================================================ words

const WORDS = [
  { text: "Free", at: 486 },
  { text: "Private", at: 514 },
  { text: "Offline", at: 542 },
  { text: "Open source", at: 570 },
];

const TopIsland: React.FC<{ f: number; openAt: number; doneAt?: number; scale: number }> = ({ f, openAt, doneAt = Infinity, scale }) => {
  const l = layoutAt(f, L.notch, [
    { at: openAt, to: L.compact, cfg: S.open },
    { at: doneAt, to: L.done, cfg: S.morph },
  ]);
  const writing = smooth(ramp(f, doneAt - 26, doneAt - 4));
  return (
    <div style={{ position: "absolute", left: 0, top: 0, width: 1920 / scale, height: 200, transform: `scale(${scale})`, transformOrigin: "0 0" }}>
      <Island l={l} glow={1}>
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

const Words: React.FC = () => {
  const f = useF();
  const fadeIn = ramp(f, 478, 490);
  const out = ramp(f, 598, 610);
  return (
    <AbsoluteFill style={{ opacity: fadeIn * (1 - out) }}>
      <AbsoluteFill style={{ background: "radial-gradient(ellipse 70% 60% at 50% 0%, #15203a 0%, #08090c 60%)" }} />
      <DotGrid f={f} />
      {WORDS.map((w, i) => {
        const p = sp(f, w.at, S.snappy);
        const next = WORDS[i + 1];
        const o = next ? sp(f, next.at, S.snappy) : easeOut(ramp(f, 596, 608));
        if (f < w.at - 1 || o > 0.999) return null;
        return (
          <div key={w.text} style={{ position: "absolute", left: 0, right: 0, top: 400, height: 260, overflow: "hidden", display: "flex", justifyContent: "center" }}>
            <div style={{ fontSize: 230, fontWeight: 700, letterSpacing: -9, color: "#fff", lineHeight: "260px", whiteSpace: "nowrap",
              transform: `translateY(${(1 - p) * 100 - o * 100}%)`, filter: `blur(${(1 - clamp(p)) * 10 + o * 10}px)` }}>
              {w.text}<span style={{ color: C.accent }}>.</span>
            </div>
          </div>
        );
      })}
    </AbsoluteFill>
  );
};

// ============================================================ outro

const Outro: React.FC = () => {
  const f = useF();
  const fadeIn = ramp(f, 596, 608);
  const icon = sp(f, 606, S.pop);
  const drift = 1 + 0.025 * ramp(f, 600, 720);
  const letters = "Utter".split("");
  const tag = sp(f, 628, S.soft);
  const pill = sp(f, 640, S.soft);
  return (
    <AbsoluteFill style={{ opacity: fadeIn }}>
      <AbsoluteFill style={{ background: "radial-gradient(ellipse 70% 60% at 50% 0%, #15203a 0%, #08090c 60%)" }} />
      <DotGrid f={f} opacity={0.7} />
      <AbsoluteFill style={{ transform: `scale(${drift})` }}>
        <div style={{ position: "absolute", top: 400, left: 0, right: 0, display: "flex", justifyContent: "center", alignItems: "center", gap: 44 }}>
          <Img src={staticFile("icon.png")} style={{ width: 210, height: 210,
            filter: "drop-shadow(0 24px 50px rgba(60,120,255,.45))",
            transform: `scale(${0.2 + 0.8 * icon}) rotate(${(1 - icon) * -14}deg)`, opacity: clamp(icon * 2) }} />
          <div style={{ display: "flex", fontSize: 200, fontWeight: 700, letterSpacing: -8, color: "#fff", lineHeight: 1 }}>
            {letters.map((ch, i) => {
              const p = sp(f, 612 + i * 2.5, S.snappy);
              return <span key={i} style={{ display: "inline-block", opacity: clamp(p * 1.4), transform: `translateY(${(1 - p) * 60}px)`, filter: `blur(${(1 - clamp(p)) * 10}px)` }}>{ch}</span>;
            })}
          </div>
        </div>
        <div style={{ position: "absolute", top: 668, left: 0, right: 0, textAlign: "center", fontSize: 50, fontWeight: 500, letterSpacing: -1.2,
          color: C.ink2, opacity: clamp(tag * 1.3), transform: `translateY(${(1 - tag) * 30}px)`, filter: `blur(${(1 - clamp(tag)) * 8}px)` }}>
          Voice dictation for Mac. Free, forever.
        </div>
        <div style={{ position: "absolute", top: 780, left: 0, right: 0, display: "flex", justifyContent: "center", opacity: clamp(pill * 1.3), transform: `translateY(${(1 - pill) * 24}px)` }}>
          <div style={{ display: "flex", alignItems: "center", gap: 14, height: 64, padding: "0 30px", borderRadius: 32, background: "rgba(255,255,255,.06)",
            boxShadow: "inset 0 0 0 1px rgba(255,255,255,.1)", fontSize: 28, fontWeight: 500, color: "rgba(255,255,255,.85)" }}>
            <span>Open source</span><span style={{ color: C.ink3 }}>·</span><span>Runs on-device</span><span style={{ color: C.ink3 }}>·</span>
            <span>Hold</span><span style={{ border: "1px solid rgba(255,255,255,.25)", borderRadius: 9, padding: "0 10px", fontSize: 24, color: C.accent }}>fn</span>
          </div>
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
