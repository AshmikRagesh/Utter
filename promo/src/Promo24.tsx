// Utter promo, 24 s: dark and flat, serif headlines, the island as the hero
// on a Mac, changing through every state without a cut. The timeline and
// the wave follow the rhythm of real spoken lines (src/voice.json); what you
// hear is a wordless voice-like tone shaped by that rhythm, not the speech.

import React from "react";
import { AbsoluteFill, Audio, Img, Sequence, staticFile } from "remotion";
import { CameraMotionBlur } from "@remotion/motion-blur";
import {
  AppBadge, Band, bloomStyle, C, clamp, DoneMark, easeOut, FONT, FPS, Island, Key as LKey, Keycap, L, Layout, layoutAt,
  lerp, Lock, measure, noteWidth, NoteRow, popStyle, ramp, smooth, S, sp, Timer, useF, voice, VoiceWave,
} from "./kit";
import VOICE from "./voice.json";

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

// ============================================================ the spoken lines

type Clip = keyof typeof VOICE;
const len = (c: Clip) => VOICE[c].frames;

/** One dictation: the island opens at `a`, the voice starts at `v`, it's done at `done`. */
type Beat = { clip: Clip; text: string; a: number; v: number; done: number; glyph: string };
const beat = (clip: Clip, text: string, a: number, glyph: string, tail = 10): Beat =>
  ({ clip, text, a, v: a + 3, done: a + 3 + len(clip) + tail, glyph });

// ============================================================ timeline (60 fps, 24 s), built from the voice

const MAIN = beat("main", "Ship the new onboarding Thursday and loop in Priya on the copy", 84, "doc", 24);
const closeA = MAIN.done + 36;
const apps = closeA + 6;
const MAIL = beat("mail", "Can you send the copy by Wednesday?", apps + 4, "mail", 8);
const CHAT = beat("chat", "Demo's ready, pushing it now.", MAIL.done + 6, "chat", 8);
const appsClose = CHAT.done + 11;
const hf = appsClose + 6;
const HF = { a: hf, v: hf + 2, lock: hf + 12, end: hf + 70 };
const SMART = beat("messy", "Meet at 5, no, 6, and uh, bring the, the deck", HF.end, "doc");
const LIST = beat("list", "First the deck, second the demo, third the launch post", SMART.done + 8, "doc");
const CARD = { ...beat("card", "Pick up milk and eggs on the way home.", LIST.done + 8, "doc", 0) };
const cardAt = CARD.v + len("card") + 6;
const click = cardAt + 28, copied = click + 6;
const quiet = copied + 14, nothing = quiet + 42;
const macOut = nothing + 34;

export const T = {
  hookOut: 44, macIn: 38, head1: 46,
  closeA, apps, appsClose, cardAt, click, copied, quiet, nothing, macOut,
  words: [macOut + 10, macOut + 34, macOut + 58],
  wordsOut: macOut + 84,
  topOpen: macOut + 6,
  outro: macOut + 80,
};
export const DURATION = 1440;
const SPOKEN: Beat[] = [MAIN, MAIL, CHAT, SMART, LIST, CARD];

/** Motion blur like a real camera shutter (half a frame), so fast moves read as smooth. */
export const Promo24: React.FC<{ blur?: boolean }> = ({ blur = true }) => (
  <AbsoluteFill style={{ background: D.canvas }}>
    {blur ? <CameraMotionBlur shutterAngle={180} samples={6}><Film /></CameraMotionBlur> : <Film />}
    <Sound />
  </AbsoluteFill>
);

const Film: React.FC = () => {
  const f = useF();
  return (
    <AbsoluteFill style={{ background: D.canvas, fontFamily: FONT, overflow: "hidden" }}>
      {f < T.hookOut + 20 && <Hook />}
      {f >= T.macIn - 2 && f < T.macOut + 26 && <MacScene />}
      {f >= T.words[0] - 8 && f < T.wordsOut + 12 && <Words />}
      {f >= T.outro - 4 && <Outro />}
      {f >= T.topOpen - 4 && <TopIsland f={f} />}
    </AbsoluteFill>
  );
};

// ============================================================ shared motion

const swap = (f: number, inAt: number, outAt: number, dist = 50): React.CSSProperties => {
  const p = sp(f, inAt, S.snappy);
  const o = sp(f, outAt, S.snappy);
  return {
    opacity: clamp(p * 1.3) * (1 - clamp(o * 1.6)),
    filter: `blur(${(1 - clamp(p)) * 14 + o * 14}px)`,
    transform: `translateY(${(1 - p) * dist - o * dist}px)`,
  };
};
const fadeBetween = (f: number, a: number, b: number) => ramp(f, a, a + 8) * (1 - ramp(f, b, b + 8));
const shown = (f: number, a: number, b: number) => f >= a && f < b + 8;

const wordIn = (f: number, at: number): React.CSSProperties => {
  const p = sp(f, at, S.bloom);
  return { display: "inline-block", marginRight: 4, opacity: clamp(p * 1.4), filter: `blur(${(1 - clamp(p)) * 4}px)`, transform: `translateY(${(1 - p) * 6}px)` };
};
const cascade = (text: string, f: number, at: number, step = 1.2) =>
  text.split(" ").map((w, i) => <span key={i} style={wordIn(f, at + i * step)}>{w}</span>);

/** Loudness of a recorded line at time t (seconds), 0 outside it. */
const levelOf = (clip: Clip, start: number, until = Infinity) => (t: number) => {
  const fr = t * FPS - start;
  const lv = VOICE[clip].level;
  if (fr < 0 || fr >= lv.length || t * FPS > until) return 0;
  return lv[Math.floor(fr)];
};

/** How much of a beat's text is on screen at frame f: typed along with the voice. */
const typedOf = (b: Beat, f: number) => {
  const start = b.v + 4, end = b.v + len(b.clip) - 2;
  return clamp((f - start) / (end - start)) * b.text.length;
};

// ============================================================ 1 · hook

const Hook: React.FC = () => {
  const f = useF();
  const out = sp(f, T.hookOut, S.snappy);
  return (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", fontFamily: SERIF, fontSize: 150, lineHeight: 1.04,
      letterSpacing: "-0.028em", fontWeight: 500, textAlign: "center",
      opacity: 1 - clamp(out * 1.5), filter: `blur(${out * 16}px)`, transform: `translateY(${-out * 60}px)` }}>
      <div style={{ ...swap(f, 3, Infinity, 70), color: D.ink }}>Typing is slow.</div>
      <div style={{ ...swap(f, 15, Infinity, 70), color: D.faint }}>Talking isn't.</div>
    </AbsoluteFill>
  );
};

// ============================================================ 2 · the Mac

const HEADS = [
  { at: T.head1, title: "The notch on your Mac now listens.", body: "Meet Utter: free voice dictation for Mac." },
  { at: MAIN.a, title: "Hold fn and talk.", body: "Your words appear in the notch as you say them." },
  { at: MAIN.done, title: "Let go. It's typed where you are.", body: "Right at your cursor. No copy and paste." },
  { at: apps, title: "Works in every app.", body: "Mail, chat, code. Anywhere there's a cursor." },
  { at: HF.a, title: "Long thought? Go hands-free.", body: "Double-tap fn and keep talking." },
  { at: SMART.a, title: "Say it messy. Get it clean.", body: "Corrections, ums and repeats, fixed on your Mac." },
  { at: LIST.a, title: "Say a list. Get a list.", body: "First, second, third becomes bullet points." },
  { at: CARD.a, title: "No text field? Nothing's lost.", body: "Your words wait in the notch. Copy in one click." },
  { at: quiet, title: "Silence stays silent.", body: "Noise never turns into made-up words." },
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

const MS = 2.4;
const MW = 1600, BEZ = 20;
const INNER = MW - 2 * BEZ;

const MenuBar: React.FC<{ app: string }> = ({ app }) => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 0, height: 32, background: "rgba(255,255,255,.07)",
    display: "flex", alignItems: "center", justifyContent: "space-between", padding: "0 18px", fontSize: 13, color: "rgba(255,255,255,.9)" }}>
    <div style={{ display: "flex", gap: 20 }}><b>{app}</b><span>File</span><span>Edit</span><span>View</span></div>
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

const TrafficLights: React.FC = () => (
  <>{["#ff5f57", "#febc2e", "#28c840"].map((c) => <span key={c} style={{ width: 10, height: 10, borderRadius: 5, background: c }} />)}</>
);

const Window: React.FC<{ title: string; style?: React.CSSProperties; children?: React.ReactNode; focus?: number; dark?: boolean }> = ({ title, style, children, focus = 0, dark }) => (
  <div style={{ position: "absolute", background: dark ? "#16171B" : D.doc, borderRadius: 12, overflow: "hidden",
    boxShadow: `0 0 0 ${0.5 + 1.5 * focus}px rgba(${focus > 0.05 ? "100,210,255" : "255,255,255"},${0.12 + 0.6 * focus}), 0 16px 40px rgba(0,0,0,.35)`, ...style }}>
    <div style={{ height: 30, display: "flex", alignItems: "center", gap: 7, padding: "0 12px", borderBottom: "0.5px solid rgba(255,255,255,.08)" }}>
      <TrafficLights />
      <span style={{ marginLeft: 10, fontSize: 12, color: "rgba(235,235,245,.5)", fontWeight: 500 }}>{title}</span>
    </div>
    <div style={{ position: "relative", padding: "14px 18px", fontSize: 15, lineHeight: "22px", color: D.ink }}>{children}</div>
  </div>
);

const PASTED = "Ship the new onboarding Thursday, and loop in Priya on the copy.";

/** A word struck out as the formatter drops it. */
const Strike: React.FC<{ f: number; at: number; children: string }> = ({ f, at, children }) => {
  const k = easeOut(ramp(f, at, at + 10));
  return (
    <span style={{ position: "relative", color: `rgba(235,235,245,${0.5 - 0.22 * k})` }}>{children}
      <span style={{ position: "absolute", left: 0, top: "55%", height: 1.5, width: `${100 * k}%`, background: C.orange, borderRadius: 1 }} />
    </span>
  );
};

const Label: React.FC<{ children: string; blue?: boolean; style?: React.CSSProperties }> = ({ children, blue, style }) => (
  <div style={{ fontFamily: MONO, fontSize: 9.5, letterSpacing: "0.08em", color: blue ? D.accent : "rgba(235,235,245,.42)", marginBottom: 6, ...style }}>{children}</div>
);

/** "You said", written in as the voice says it (words marked `~` get struck out once Utter is done). */
const Said: React.FC<{ f: number; b: Beat; words: string[] }> = ({ f, b, words }) => {
  const start = b.v + 2, end = b.v + len(b.clip) - 6;
  let k = 0;
  return (
    <>{words.map((w, i) => {
      const at = start + (i / words.length) * (end - start);
      const cut = w.startsWith("~");
      const text = cut ? w.slice(1) : w;
      const strikeAt = b.done - 8 + 4 * (cut ? k++ : 0);
      return (
        <span key={i} style={{ ...wordIn(f, at), marginRight: 4 }}>
          {cut ? <Strike f={f} at={strikeAt}>{text}</Strike> : text}
        </span>
      );
    })}</>
  );
};

const BeforeAfter: React.FC<{ f: number; b: Beat; said: string[]; typed: React.ReactNode }> = ({ f, b, said, typed }) => (
  <div style={{ display: "flex", gap: 18 }}>
    <div style={{ flex: 1 }}><Label>YOU SAID</Label><div style={{ color: "rgba(235,235,245,.62)" }}><Said f={f} b={b} words={said} /></div></div>
    <div style={{ width: 0.5, background: "rgba(255,255,255,.1)" }} />
    <div style={{ flex: 1 }}><Label blue style={{ opacity: ramp(f, b.done, b.done + 6) }}>UTTER TYPED</Label>
      <div style={{ fontWeight: 500 }}>{f >= b.done && typed}</div></div>
  </div>
);

const Doc: React.FC<{ f: number }> = ({ f }) => {
  const focused = 1 - smooth(ramp(f, CARD.a, CARD.a + 14)) + smooth(ramp(f, quiet, quiet + 14));
  const present = 1 - smooth(ramp(f, apps, apps + 14)) + smooth(ramp(f, appsClose, appsClose + 14));
  const paste = MAIN.done + 3;
  const highlight = ramp(f, paste, paste + 6) * (1 - ramp(f, paste + 40, paste + 70));
  const layer: React.CSSProperties = { position: "absolute", left: 18, right: 18, top: 14 };
  return (
    <Window title="Launch notes"
      style={{ left: "50%", top: 112, width: 480, height: 250, transform: `translateX(-50%) scale(${0.97 + 0.03 * focused}) translateY(${(1 - present) * 20}px)`,
        opacity: (0.3 + 0.7 * focused) * present }}>
      <div style={{ ...layer, opacity: fadeBetween(f, 0, paste - 8) + fadeBetween(f, appsClose, SMART.a - 4) + fadeBetween(f, quiet, 99999) }}>
        <span style={{ color: "rgba(235,235,245,.32)" }}>Start writing…</span><Caret f={f} />
      </div>
      <div style={{ ...layer, opacity: f < paste ? 0 : 1 - ramp(f, apps, apps + 8) }}>
        <span style={{ background: `rgba(100,210,255,${0.2 * highlight})`, borderRadius: 3 }}>{cascade(PASTED, f, paste)}</span><Caret f={f} />
      </div>
      <div style={{ ...layer, opacity: f < SMART.a ? 0 : fadeBetween(f, SMART.a + 2, LIST.a - 4) }}>
        <BeforeAfter f={f} b={SMART} said={["meet", "at", "~5,", "~no,", "6", "and", "~uh", "bring", "the", "~the", "deck"]}
          typed={cascade("Meet at 6 and bring the deck.", f, SMART.done + 2)} />
      </div>
      <div style={{ ...layer, opacity: f < LIST.a ? 0 : fadeBetween(f, LIST.a + 2, quiet - 6) }}>
        <BeforeAfter f={f} b={LIST} said={["~first", "the", "deck", "~second", "the", "demo", "~third", "the", "launch", "post"]}
          typed={<>
            {["The deck", "The demo", "The launch post"].map((item, i) => {
              const p = sp(f, LIST.done + 2 + i * 5, S.bloom);
              return <div key={item} style={{ opacity: clamp(p * 1.4), transform: `translateX(${(1 - p) * -10}px)` }}><span style={{ color: D.accent, marginRight: 8 }}>•</span>{item}</div>;
            })}
          </>} />
      </div>
    </Window>
  );
};

// ---- works in every app

const APPS = [
  { glyph: "mail", title: "New Message", b: MAIL },
  { glyph: "chat", title: "#launch", b: CHAT },
  { glyph: "code", title: "upload.ts", b: null },
];

const Apps: React.FC<{ f: number }> = ({ f }) => {
  const vis = fadeBetween(f, apps + 4, appsClose);
  if (vis <= 0) return null;
  const w = 200, gap = 12, x0 = (INNER / MS - (3 * w + 2 * gap)) / 2;
  return (
    <>
      {APPS.map((a, i) => {
        const appear = sp(f, apps + 4 + i * 4, S.soft);
        const focus = a.b ? ramp(f, a.b.a - 6, a.b.a) * (1 - ramp(f, a.b.done + 14, a.b.done + 24)) : 0;
        const body = a.b && (f >= a.b.done + 2 ? cascade(a.b.text, f, a.b.done + 2, 0.9) : focus > 0.5 ? <Caret f={f} /> : null);
        return (
          <Window key={a.title} title={a.title} focus={focus} dark={a.glyph === "code"}
            style={{ left: x0 + i * (w + gap), top: 100, width: w, height: 170, opacity: vis * clamp(appear * 1.3),
              transform: `translateY(${(1 - appear) * 30}px)`, fontSize: 13 }}>
            {a.glyph === "mail" && (
              <div style={{ fontSize: 11.5, color: "rgba(235,235,245,.45)", lineHeight: "18px", marginBottom: 6, borderBottom: "0.5px solid rgba(255,255,255,.08)", paddingBottom: 4 }}>
                <div>To: Priya</div><div>Subject: Launch copy</div></div>
            )}
            {a.glyph === "chat" && (
              <div style={{ display: "flex", flexDirection: "column", gap: 5, marginBottom: 8 }}>
                <span style={{ alignSelf: "flex-start", fontSize: 11.5, lineHeight: "16px", padding: "4px 9px", borderRadius: 10, background: "rgba(255,255,255,.08)", color: "rgba(235,235,245,.7)" }}>How's the demo?</span>
              </div>
            )}
            {a.glyph === "code" ? (
              <div style={{ fontFamily: MONO, fontSize: 11, lineHeight: "17px", color: "rgba(235,235,245,.45)" }}>
                <div><span style={{ color: "#c678dd" }}>async</span> <span style={{ color: "#61afef" }}>upload</span>(file) {"{"}</div>
                <div style={{ paddingLeft: 14, color: "#7f848e" }}>// Retry, then fail</div>
                <div style={{ paddingLeft: 14 }}><span style={{ color: "#c678dd" }}>await</span> <span style={{ color: "#61afef" }}>retry</span>(send, 2)</div>
                <div>{"}"}</div>
              </div>
            ) : (
              <div style={{ fontSize: 13, lineHeight: "19px", color: D.ink }}>{body}</div>
            )}
          </Window>
        );
      })}
    </>
  );
};

// ---- the island's whole life on the Mac

const R = (w: number, h: number, r = 20): Layout => ({ w, h, r, s: 6 });
const liveW = (b: Beat, f: number) => {
  const n = typedOf(b, f);
  return Math.min(Math.max(345, measure(b.text.slice(0, Math.floor(n)), "400 14px", 0.1) + (n % 1) * 8 + 40), 440);
};
const HF_NOTE = "Hands-free on. Tap fn when you're done.";
const NOTHING = "Didn't catch that. Try again.";

/** Open, grow with the words, then shrink to the done check. */
const spokenKeys = (b: Beat, opening: boolean, toDone = true): LKey[] => [
  { at: b.a, to: L.compact, cfg: opening ? S.open : S.morph },
  { at: b.v + 4, to: (f) => R(liveW(b, f), 110), cfg: S.morph },
  ...(toDone ? [{ at: b.done, to: L.done, cfg: S.morph }] : []),
];

const KEYS: LKey[] = [
  ...spokenKeys(MAIN, true),
  { at: closeA, to: L.notch, cfg: S.close },
  ...spokenKeys(MAIL, true),
  ...spokenKeys(CHAT, false),
  { at: appsClose, to: L.notch, cfg: S.close },
  { at: HF.a, to: L.compact, cfg: S.open },
  { at: HF.lock, to: R(Math.max(345, noteWidth(HF_NOTE, true, true)), 100), cfg: S.morph },
  ...spokenKeys(SMART, false),
  ...spokenKeys(LIST, false),
  ...spokenKeys(CARD, false, false),
  { at: cardAt, to: { w: 420, h: 196, r: 26, s: 6 }, cfg: S.morph },
  { at: copied, to: R(Math.max(345, noteWidth("Copied to clipboard", false, true, 46)), 63), cfg: S.morph },
  { at: quiet, to: L.compact, cfg: S.morph },
  { at: nothing, to: R(Math.max(345, noteWidth(NOTHING, false, true)), 63), cfg: S.morph },
  { at: macOut - 4, to: L.notch, cfg: S.close },
];

const LiveLine: React.FC<{ f: number; b: Beat; width: number; outAt: number }> = ({ f, b, width, outAt }) => {
  const typed = typedOf(b, f);
  const whole = Math.floor(typed), partial = typed - whole;
  const shownText = b.text.slice(0, whole), next = b.text[whole] ?? "";
  const available = width - 40;
  const lineW = measure(shownText, "400 14px", 0.1) + partial * measure(next, "400 14px", 0.1);
  const overflow = Math.max(0, lineW - available);
  return (
    <div style={{ position: "absolute", top: 78, left: 20, width: available, height: 20, overflow: "hidden",
      WebkitMaskImage: overflow > 1 ? "linear-gradient(90deg, transparent 0, #000 16%)" : "none", opacity: 1 - ramp(f, outAt, outAt + 6) }}>
      <div style={{ position: "absolute", top: 1, left: overflow > 0 ? -overflow : (available - lineW) / 2, whiteSpace: "pre", fontSize: 14,
        letterSpacing: 0.1, color: "rgba(255,255,255,.66)" }}>{shownText}<span style={{ opacity: partial }}>{next}</span></div>
    </div>
  );
};

const Wave: React.FC<{ f: number; w: number; inAt: number; outAt: number; level: (t: number) => number; writing: number }> = ({ f, w, inAt, outAt, level, writing }) =>
  f >= inAt && f < outAt + 8 ? (
    <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38, ...bloomStyle(f, inAt, outAt) }}>
      <VoiceWave width={w - 36} t={f / FPS} level={level} writing={writing} />
    </div>
  ) : null;

/** A dictation inside the island: app, timer, the voice's wave, its words, then writing and the check. */
const Spoken: React.FC<{ f: number; w: number; b: Beat; end: number; withDone?: boolean }> = ({ f, w, b, end, withDone = true }) => {
  const spoke = b.v + len(b.clip);
  const doneAt = withDone ? b.done : end;
  const dn = withDone ? sp(f, b.done, S.morph) - sp(f, end, S.morph) : 0;
  return (
    <>
      {shown(f, b.a, end) && (
        <Band height={32 + 6 * dn} left={<div style={bloomStyle(f, b.a, end)}><AppBadge glyph={b.glyph} /></div>}
          right={f < doneAt || !withDone ? <div style={bloomStyle(f, b.a, doneAt)}><Timer f={f} start={b.a} end={spoke + 2} /></div>
            : <div style={popStyle(f, b.done, end)}><DoneMark /></div>} />
      )}
      <Wave f={f} w={w} inAt={b.a} outAt={doneAt} level={levelOf(b.clip, b.v)} writing={withDone ? smooth(ramp(f, spoke + 2, spoke + 14)) : 0} />
      {shown(f, b.v + 4, doneAt) && <LiveLine f={f} b={b} width={w} outAt={doneAt} />}
    </>
  );
};

const CARD_TEXT = CARD.text;

const MacIsland: React.FC<{ f: number }> = ({ f }) => {
  const l = layoutAt(f, L.notch, KEYS);
  const sh = ramp(f, nothing + 2, nothing + 27);
  const shake = sh > 0 && sh < 1 ? Math.sin(sh * Math.PI * 6) * 5 * (1 - sh) : 0;
  const press = ramp(f, click, click + 3) * (1 - ramp(f, click + 4, click + 8));
  const noise = (t: number) => { const fr = t * FPS; return fr > quiet + 2 && fr < quiet + 38 ? 0.12 + 0.12 * Math.abs(Math.sin(fr * 1.7)) : 0; };
  return (
    <Island l={l} x={shake}>
      <Spoken f={f} w={l.w} b={MAIN} end={closeA} />
      <Spoken f={f} w={l.w} b={MAIL} end={CHAT.a} />
      <Spoken f={f} w={l.w} b={CHAT} end={appsClose} />

      {/* hands-free */}
      {shown(f, HF.a, SMART.a) && (
        <Band height={32} left={<div style={bloomStyle(f, HF.a, SMART.a)}><AppBadge glyph="doc" /></div>}
          right={<div style={bloomStyle(f, HF.a, SMART.a)}><Timer f={f - HF.a + 83 * FPS} start={0} locked={clamp(sp(f, HF.lock, S.pop))} /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={HF.a} outAt={SMART.a} level={levelOf("handsfree", HF.v, HF.end)} writing={0} />
      {shown(f, HF.lock, SMART.a) && <NoteRow top={70} text={HF_NOTE} hint icon={<Lock size={10} color="rgba(255,255,255,.5)" />} style={bloomStyle(f, HF.lock, SMART.a)} />}

      <Spoken f={f} w={l.w} b={SMART} end={LIST.a} />
      <Spoken f={f} w={l.w} b={LIST} end={CARD.a} />
      <Spoken f={f} w={l.w} b={CARD} end={cardAt} withDone={false} />

      {/* no text field → copied */}
      {shown(f, cardAt, copied) && (
        <div style={{ position: "absolute", inset: 0, padding: "42px 20px 18px", ...bloomStyle(f, cardAt, copied) }}>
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
      {shown(f, copied, quiet) && (
        <NoteRow top={32} text="Copied to clipboard" style={bloomStyle(f, copied, quiet)}
          icon={<svg width="13" height="15" viewBox="0 0 20 24"><rect x="1.5" y="3" width="17" height="20" rx="3.5" fill="rgba(255,255,255,.75)" /><rect x="6" y="1" width="8" height="5" rx="2" fill="#fff" /></svg>}
          tail={<Keycap label="⌘V" />} />
      )}

      {/* silence: only noise, so nothing is written */}
      {shown(f, quiet, nothing) && (
        <Band height={32} left={<div style={bloomStyle(f, quiet, nothing)}><AppBadge glyph="doc" /></div>}
          right={<div style={bloomStyle(f, quiet, nothing)}><Timer f={f} start={quiet} /></div>} />
      )}
      <Wave f={f} w={l.w} inAt={quiet} outAt={nothing} level={noise} writing={0} />
      {shown(f, nothing, macOut - 4) && (
        <NoteRow top={32} text={NOTHING} style={bloomStyle(f, nothing, macOut - 6)}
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
  if (f < cardAt + 4 || f > copied + 14) return null;
  const move = smooth(ramp(f, cardAt + 6, click - 4));
  const press = ramp(f, click, click + 3) * (1 - ramp(f, click + 4, click + 8));
  const x = lerp(590, 483, move), y = lerp(320, 164, move);
  return (
    <svg width="16" height="22" viewBox="0 0 16 22" style={{ position: "absolute", left: x - 1, top: y - 1,
      opacity: ramp(f, cardAt + 4, cardAt + 10) * (1 - ramp(f, copied + 6, copied + 14)),
      transform: `scale(${1 - 0.12 * press})`, transformOrigin: "1px 1px", filter: "drop-shadow(0 1px 2px rgba(0,0,0,.5))" }}>
      <path d="M1 1v17l4.6-4.2 3 6.8 3-1.3-3-6.6H15z" fill="#000" stroke="#fff" strokeWidth="1.4" strokeLinejoin="round" />
    </svg>
  );
};

const appName = (f: number) => {
  if (f >= MAIL.a - 6 && f < CHAT.a - 6) return "Mail";
  if (f >= CHAT.a - 6 && f < appsClose) return "Chat";
  return "Docs";
};

const MacScene: React.FC = () => {
  const f = useF();
  const rise = sp(f, T.macIn, S.soft);
  const out = easeOut(ramp(f, macOut, macOut + 22));
  return (
    <AbsoluteFill style={{ opacity: 1 - out, filter: `blur(${out * 14}px)`, transform: `scale(${1 - 0.06 * out})` }}>
      <Header f={f} />
      <div style={{ position: "absolute", left: (1920 - MW) / 2, top: 340, width: MW, height: 1200, background: D.bezel, borderRadius: "54px 54px 0 0",
        padding: BEZ, boxShadow: "inset 0 0 0 1px rgba(255,255,255,.07)",
        transform: `translateY(${(1 - rise) * 640}px)`, opacity: clamp(rise * 2) }}>
        <div style={{ position: "relative", width: INNER, height: 1200, background: D.screen, borderRadius: "36px 36px 0 0", overflow: "hidden" }}>
          <div style={{ position: "absolute", left: 0, top: 0, width: INNER / MS, height: 1200 / MS, transform: `scale(${MS})`, transformOrigin: "0 0" }}>
            <Doc f={f} />
            <Apps f={f} />
            <MenuBar app={appName(f)} />
            <MacIsland f={f} />
            <Pointer f={f} />
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
};

// ============================================================ 3 · the words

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

const TopIsland: React.FC<{ f: number }> = ({ f }) => {
  const openAt = T.topOpen, doneAt = T.outro + 60;
  const l = layoutAt(f, L.notch, [
    { at: openAt, to: L.compact, cfg: S.open },
    { at: doneAt, to: L.done, cfg: S.morph },
  ]);
  const writing = smooth(ramp(f, doneAt - 26, doneAt - 4));
  return (
    <div style={{ position: "absolute", left: 0, top: 0, width: 1920 / 2.4, height: 200, transform: "scale(2.4)", transformOrigin: "0 0",
      opacity: ramp(f, openAt - 4, openAt + 2) }}>
      <Island l={l} stroke={1}>
        <Band height={32 + 6 * sp(f, doneAt, S.morph)} left={<div style={bloomStyle(f, openAt)}><AppBadge glyph="doc" /></div>}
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
  const o = T.outro;
  const icon = sp(f, o + 10, S.pop);
  const drift = 1 + 0.025 * ramp(f, o, DURATION);
  const tag = sp(f, o + 34, S.soft);
  const pill = sp(f, o + 48, S.soft);
  return (
    <AbsoluteFill style={{ opacity: ramp(f, o - 2, o + 6), transform: `scale(${drift})` }}>
      <div style={{ position: "absolute", top: 380, left: 0, right: 0, display: "flex", justifyContent: "center", alignItems: "center", gap: 40 }}>
        <Img src={staticFile("icon.png")} style={{ width: 200, height: 200, transform: `scale(${0.2 + 0.8 * icon}) rotate(${(1 - icon) * -14}deg)`, opacity: clamp(icon * 2) }} />
        <div style={{ display: "flex", fontFamily: SERIF, fontSize: 210, fontWeight: 500, letterSpacing: "-0.035em", color: D.ink, lineHeight: 1 }}>
          {"Utter".split("").map((ch, i) => {
            const p = sp(f, o + 16 + i * 2.5, S.snappy);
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

/** 0…1: someone is talking at frame f (the music dips under the voice). */
const talking = (f: number) =>
  Math.max(
    ...SPOKEN.map((b) => ramp(f, b.v - 8, b.v) * (1 - ramp(f, b.v + len(b.clip), b.v + len(b.clip) + 12))),
    ramp(f, HF.v - 8, HF.v) * (1 - ramp(f, HF.end - 10, HF.end + 4)),
  );

const UI: [string, number, number][] = [
  ["thud.wav", 3, 0.5], ["thud.wav", 15, 0.4],
  ["whoosh.wav", T.macIn, 0.35],
  ...SPOKEN.flatMap((b, i): [string, number, number][] => [
    ...(i === 0 ? [["click.wav", b.a - 4, 0.55] as [string, number, number]] : []),
    ["open.wav", b.a, i === 0 ? 0.55 : 0.35],
    ...(b === CARD ? [] : [["done.wav", b.done, 0.45] as [string, number, number]]),
  ]),
  ["paste.wav", MAIN.done + 3, 0.35],
  ["open.wav", HF.a, 0.4], ["lock.wav", HF.lock, 0.5],
  ["morph.wav", cardAt, 0.4], ["click.wav", click, 0.6], ["pop.wav", copied, 0.5],
  ["morph.wav", quiet, 0.3], ["ticks.wav", quiet + 2, 0.5], ["error.wav", nothing, 0.45],
  ["whoosh.wav", macOut - 6, 0.3],
  ...T.words.map((w): [string, number, number] => ["thud.wav", w, 0.6]),
  ["chime.wav", T.outro + 10, 0.55],
];

/** The wordless voice: present, never louder than the music's melody. */
const VOICE_VOLUME = 0.42;

const Sound: React.FC = () => (
  <>
    <Audio src={staticFile("sfx/music.wav")} volume={(f) => 0.55 * (1 - 0.3 * talking(f))} />
    {SPOKEN.map((b) => (
      <Sequence key={b.clip} from={b.v} layout="none"><Audio src={staticFile(`sfx/voice-${b.clip}.wav`)} volume={VOICE_VOLUME} /></Sequence>
    ))}
    <Sequence from={HF.v} durationInFrames={HF.end - HF.v + 4} layout="none">
      <Audio src={staticFile("sfx/voice-handsfree.wav")} volume={(f) => VOICE_VOLUME * (1 - ramp(f, HF.end - HF.v - 14, HF.end - HF.v + 2))} />
    </Sequence>
    {UI.map(([file, at, volume], i) => (
      <Sequence key={i} from={at} layout="none">
        <Audio src={staticFile(`sfx/${file}`)} volume={volume} />
      </Sequence>
    ))}
  </>
);
void voice;
