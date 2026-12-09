// Storyboard v2: flat paper canvas, serif headlines, mono eyebrows, the
// island as the hero on a real-looking MacBook screen. One idea per frame.

import React from "react";
import { AbsoluteFill, Img, staticFile } from "remotion";
import {
  AppBadge, Band, C, DoneMark, FONT, FPS, Island, L, Layout, Lock, measure, noteWidth, NoteRow, Timer, voice, VoiceWave,
} from "./kit";

// ------------------------------------------------------------ brand

const P = {
  canvas: "#F4F1EA",   // paper
  ink: "#16150F",
  muted: "#6E6B63",
  faint: "#A29E94",
  line: "#E1DCD1",
  blue: "#2C3CE6",     // the logo's ink
  screen: "#E4E7EC",
  window: "#FFFFFF",
};
const SERIF = 'ui-serif, "New York", Georgia, serif';
const MONO = 'ui-monospace, "SF Mono", Menlo, monospace';

// ------------------------------------------------------------ type

const Eyebrow: React.FC<{ n?: string; children: React.ReactNode; center?: boolean }> = ({ n, children, center }) => (
  <div style={{ fontFamily: MONO, fontSize: 19, letterSpacing: "0.08em", textTransform: "uppercase", color: P.muted,
    display: "flex", gap: 14, justifyContent: center ? "center" : "flex-start", alignItems: "center" }}>
    {n && <span style={{ color: P.blue }}>{n}</span>}
    {n && <span style={{ width: 28, height: 1, background: P.faint }} />}
    <span>{children}</span>
  </div>
);

const Headline: React.FC<{ children: React.ReactNode; size?: number; center?: boolean }> = ({ children, size = 78, center }) => (
  <div style={{ fontFamily: SERIF, fontSize: size, lineHeight: 1.04, letterSpacing: "-0.025em", color: P.ink, fontWeight: 500,
    textAlign: center ? "center" : "left", marginTop: 18 }}>{children}</div>
);

const Body: React.FC<{ children: React.ReactNode; center?: boolean }> = ({ children, center }) => (
  <div style={{ fontFamily: FONT, fontSize: 27, lineHeight: 1.4, color: P.muted, marginTop: 18, letterSpacing: "-0.01em",
    textAlign: center ? "center" : "left" }}>{children}</div>
);

const Key: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <span style={{ fontFamily: FONT, fontSize: "0.82em", fontWeight: 600, color: P.ink, border: `1.5px solid ${P.line}`, borderBottomWidth: 3,
    borderRadius: 9, padding: "0 10px", margin: "0 2px", background: "#fff", display: "inline-block", lineHeight: 1.3 }}>{children}</span>
);

// ------------------------------------------------------------ the Mac

/** A MacBook screen seen head-on, cropped at the bottom. Children are in points. */
const Mac: React.FC<{ top?: number; scale?: number; island: React.ReactNode; children?: React.ReactNode; menu?: boolean }> = ({ top = 330, scale = 2.4, island, children, menu = true }) => {
  const W = 1600, bezel = 20;
  const inner = W - 2 * bezel;
  return (
    <div style={{ position: "absolute", left: (1920 - W) / 2, top, width: W, height: 1200, background: "#0C0C0D", borderRadius: "54px 54px 0 0", padding: bezel }}>
      <div style={{ position: "relative", width: inner, height: 1200, background: P.screen, borderRadius: "36px 36px 0 0", overflow: "hidden" }}>
        <div style={{ position: "absolute", left: 0, top: 0, width: inner / scale, height: 1200 / scale, transform: `scale(${scale})`, transformOrigin: "0 0" }}>
          {children}
          {menu && <LightMenuBar />}
          {island}
        </div>
      </div>
    </div>
  );
};

const LightMenuBar: React.FC = () => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 0, height: 32, background: "rgba(255,255,255,.62)",
    display: "flex", alignItems: "center", justifyContent: "space-between", padding: "0 18px", fontSize: 13, color: "#1d1d1f", fontFamily: FONT }}>
    <div style={{ display: "flex", gap: 20 }}><b>Docs</b><span>File</span><span>Edit</span><span>Format</span><span>View</span></div>
    <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
      <svg width="12" height="15" viewBox="0 0 14 16"><rect x="4" y="1" width="6" height="9" rx="3" fill="#1d1d1f" />
        <path d="M1.5 7.5a5.5 5.5 0 0 0 11 0M7 13v2.2" stroke="#1d1d1f" strokeWidth="1.4" fill="none" strokeLinecap="round" /></svg>
      <svg width="16" height="12" viewBox="0 0 16 12"><path d="M8 11.2l2.2-2.6a3.2 3.2 0 0 0-4.4 0zM3.2 6a7 7 0 0 1 9.6 0l1.4-1.6a9.2 9.2 0 0 0-12.4 0zM.4 3a11 11 0 0 1 15.2 0L16 2.6" fill="#1d1d1f" /></svg>
      <svg width="25" height="12" viewBox="0 0 25 12"><rect x=".5" y=".5" width="21" height="11" rx="3" stroke="rgba(0,0,0,.4)" fill="none" />
        <rect x="2.5" y="2.5" width="15" height="7" rx="1.5" fill="#1d1d1f" /><rect x="23" y="4" width="1.6" height="4" rx=".8" fill="rgba(0,0,0,.4)" /></svg>
      <span>Wed 9:41</span>
    </div>
  </div>
);

/** A plain document window on the screen, in points. */
const Doc: React.FC<{ top?: number; children?: React.ReactNode; width?: number; height?: number }> = ({ top = 150, children, width = 470, height = 260 }) => (
  <div style={{ position: "absolute", left: "50%", top, width, height, transform: "translateX(-50%)", background: P.window, borderRadius: 12,
    boxShadow: "0 0 0 0.5px rgba(0,0,0,.12), 0 12px 30px rgba(0,0,0,.08)", fontFamily: FONT, overflow: "hidden" }}>
    <div style={{ height: 30, display: "flex", alignItems: "center", gap: 7, padding: "0 12px", borderBottom: "0.5px solid rgba(0,0,0,.08)" }}>
      {["#ff5f57", "#febc2e", "#28c840"].map((c) => <span key={c} style={{ width: 10, height: 10, borderRadius: 5, background: c }} />)}
      <span style={{ marginLeft: 10, fontSize: 12, color: "#86868b", fontWeight: 500 }}>Launch notes</span>
    </div>
    <div style={{ padding: "16px 22px", fontSize: 14, lineHeight: "21px", color: "#1d1d1f" }}>{children}</div>
  </div>
);

const Caret: React.FC = () => <span style={{ display: "inline-block", width: 1.5, height: 17, background: P.blue, verticalAlign: "-3px", marginLeft: 1 }} />;

// ------------------------------------------------------------ island states (static, at time t)

const t = 2.4;
const W = (w: number, h: number, r = 20): Layout => ({ w, h, r, s: 6 });

const Live: React.FC<{ text: string; width: number; top?: number }> = ({ text, width, top = 78 }) => {
  const available = width - 40;
  const lineW = measure(text, "400 14px", 0.1);
  const overflow = Math.max(0, lineW - available);
  return (
    <div style={{ position: "absolute", top, left: 20, width: available, height: 20, overflow: "hidden",
      WebkitMaskImage: overflow ? "linear-gradient(90deg, transparent 0, #000 16%)" : "none" }}>
      <div style={{ position: "absolute", top: 1, left: overflow ? -overflow : (available - lineW) / 2, whiteSpace: "pre", fontSize: 14,
        letterSpacing: 0.1, color: "rgba(255,255,255,.66)" }}>{text}</div>
    </div>
  );
};

const Listening: React.FC<{ text: string; secs?: number; writing?: number }> = ({ text, secs = 4, writing = 0 }) => (
  <Island l={W(440, 110)}>
    <Band height={32} left={<AppBadge />} right={<Timer f={secs * FPS + 10} start={0} end={writing ? 0 + secs * FPS : Infinity} />} />
    <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38 }}>
      <VoiceWave width={440 - 36} t={t} level={(x) => voice(x) * (writing ? 0 : 1)} writing={writing} />
    </div>
    <Live text={text} width={440} />
  </Island>
);

const Done: React.FC = () => (
  <Island l={{ ...L.done }}>
    <Band height={38} left={<AppBadge />} right={<DoneMark />} />
  </Island>
);

const HF_NOTE = "Hands-free on. Tap fn when you're done.";
const HandsFree: React.FC = () => (
  <Island l={W(Math.max(345, noteWidth(HF_NOTE, true, true)), 100)}>
    <Band height={32} left={<AppBadge />} right={<Timer f={84 * FPS} start={0} locked={1} />} />
    <div style={{ position: "absolute", top: 32, left: 0, right: 0, height: 38 }}>
      <VoiceWave width={345 - 36} t={t + 0.7} level={voice} writing={0} />
    </div>
    <NoteRow top={70} text={HF_NOTE} hint icon={<Lock size={10} color="rgba(255,255,255,.5)" />} />
  </Island>
);

const CARD_TEXT = "Pick up milk, eggs and coffee on the way home.";
const Card: React.FC = () => (
  <Island l={{ w: 420, h: 218, r: 26, s: 6 }}>
    <div style={{ position: "absolute", inset: 0, padding: "42px 20px 18px" }}>
      <div style={{ fontSize: 13, fontWeight: 600, color: "rgba(255,255,255,.95)" }}>No text field selected</div>
      <div style={{ fontSize: 12, color: "rgba(255,255,255,.5)", marginTop: 2 }}>Click into any text field to paste it there.</div>
      <div style={{ marginTop: 12, padding: 12, borderRadius: 14, background: "rgba(255,255,255,.08)", boxShadow: "inset 0 0 0 1px rgba(255,255,255,.06)",
        fontSize: 15, lineHeight: "22px", color: "#fff" }}>{CARD_TEXT}</div>
      <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 14 }}>
        <div style={{ height: 30, padding: "0 14px", borderRadius: 15, background: "rgba(255,255,255,.13)", display: "flex", alignItems: "center", gap: 5, fontSize: 13, fontWeight: 600 }}>
          Dismiss <span style={{ fontSize: 10.5, opacity: 0.45, fontWeight: 500 }}>esc</span></div>
        <div style={{ height: 30, padding: "0 14px", borderRadius: 15, background: "rgba(255,255,255,.9)", color: "#000", display: "flex", alignItems: "center", gap: 5, fontSize: 13, fontWeight: 600 }}>
          <svg width="11" height="12" viewBox="0 0 22 24"><rect x="7" y="1" width="14" height="17" rx="3" stroke="#000" strokeWidth="2.4" fill="none" /><path d="M4 6.5A3 3 0 0 0 1 9.5V20a3 3 0 0 0 3 3h9a3 3 0 0 0 3-3" stroke="#000" strokeWidth="2.4" fill="none" /></svg>
          Copy</div>
      </div>
    </div>
  </Island>
);

const Pointer: React.FC<{ x: number; y: number }> = ({ x, y }) => (
  <svg width="16" height="22" viewBox="0 0 16 22" style={{ position: "absolute", left: x, top: y, filter: "drop-shadow(0 1px 2px rgba(0,0,0,.35))" }}>
    <path d="M1 1v17l4.6-4.2 3 6.8 3-1.3-3-6.6H15z" fill="#000" stroke="#fff" strokeWidth="1.4" strokeLinejoin="round" />
  </svg>
);

const NOTHING = "Didn't catch that. Try again.";
const Nothing: React.FC = () => (
  <Island l={W(Math.max(345, noteWidth(NOTHING, false, true)), 63)}>
    <NoteRow top={32} text={NOTHING}
      icon={<svg width="15" height="14" viewBox="0 0 30 28">
        {[4, 10, 16, 22, 28].map((x, i) => <rect key={i} x={x - 1.6} y={14 - [4, 9, 12, 7, 3][i]} width="3.2" height={[8, 18, 24, 14, 6][i]} rx="1.6" fill={C.orange} />)}
        <path d="M3 25L27 3" stroke="#000" strokeWidth="5" /><path d="M3 25L27 3" stroke={C.orange} strokeWidth="2.6" strokeLinecap="round" />
      </svg>} />
  </Island>
);

/** A thin callout line with a mono label, the way product films annotate UI. */
const Callout: React.FC<{ x: number; y: number; dx: number; dy: number; label: string }> = ({ x, y, dx, dy, label }) => (
  <>
    <svg style={{ position: "absolute", left: 0, top: 0, overflow: "visible" }} width="1" height="1">
      <circle cx={x} cy={y} r="6" fill={P.blue} />
      <path d={`M${x} ${y} L${x + dx} ${y + dy}`} stroke={P.blue} strokeWidth="2" />
    </svg>
    <div style={{ position: "absolute", left: x + dx + (dx > 0 ? 14 : -14), top: y + dy - 14, transform: dx > 0 ? "none" : "translateX(-100%)",
      fontFamily: MONO, fontSize: 19, letterSpacing: "0.06em", textTransform: "uppercase", color: P.blue, whiteSpace: "nowrap" }}>{label}</div>
  </>
);

// ------------------------------------------------------------ frames

const Header: React.FC<{ n?: string; eyebrow: string; title: React.ReactNode; body?: React.ReactNode }> = ({ n, eyebrow, title, body }) => (
  <div style={{ position: "absolute", left: 0, right: 0, top: 78, display: "flex", flexDirection: "column", alignItems: "center" }}>
    <Eyebrow n={n} center>{eyebrow}</Eyebrow>
    <Headline center size={74}>{title}</Headline>
    {body && <Body center>{body}</Body>}
  </div>
);

const Progress: React.FC<{ at: number }> = ({ at }) => (
  <div style={{ position: "absolute", left: 80, top: 60, display: "flex", gap: 8 }}>
    {[1, 2, 3, 4, 5, 6].map((i) => <span key={i} style={{ width: 26, height: 3, borderRadius: 2, background: i <= at ? P.ink : P.line }} />)}
  </div>
);

const Logo: React.FC = () => (
  <div style={{ position: "absolute", right: 80, top: 46, display: "flex", alignItems: "center", gap: 10, fontFamily: FONT, fontWeight: 650, fontSize: 24, color: P.ink }}>
    <Img src={staticFile("icon.png")} style={{ width: 34, height: 34 }} />Utter
  </div>
);

const LIVE = "Ship the new onboarding Thursday and loop in Priya on the copy";

const frames: React.FC[] = [
  // 1 — hook
  () => (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center" }}>
      <Eyebrow center>Utter · Voice dictation for Mac</Eyebrow>
      <Headline center size={150}>Typing is slow.<br /><span style={{ color: P.faint }}>Talking isn't.</span></Headline>
    </AbsoluteFill>
  ),
  // 2 — meet the notch
  () => (
    <AbsoluteFill>
      <Header eyebrow="Introducing Utter" title={<>The notch on your Mac<br />now listens.</>} />
      <Mac top={470} island={<Island l={L.notch} />}>
        <Doc top={130}><span style={{ color: "#b0b0b5" }}>Start writing…</span><Caret /></Doc>
      </Mac>
      <Callout x={960 + 200} y={490 + 66} dx={210} dy={-120} label="Your notch" />
    </AbsoluteFill>
  ),
  // 3 — talk
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={1} />
      <Header n="01" eyebrow="Talk" title="Hold fn. Watch your words appear." body={<>Utter grows out of the notch and types out what you say, live.</>} />
      <Mac top={420} island={<Listening text={LIVE} />}>
        <Doc top={150}><span style={{ color: "#b0b0b5" }}>Start writing…</span><Caret /></Doc>
      </Mac>
    </AbsoluteFill>
  ),
  // 4 — let go
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={2} />
      <Header n="02" eyebrow="Let go" title="Let go. It's typed where you are." body="Any app, any text field. No copy and paste." />
      <Mac top={420} island={<Done />}>
        <Doc top={70}>
          <span style={{ background: "rgba(44,60,230,.12)", borderRadius: 3, padding: "1px 0" }}>Ship the new onboarding Thursday, and loop in Priya on the copy.</span><Caret />
        </Doc>
      </Mac>
    </AbsoluteFill>
  ),
  // 5 — hands-free
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={3} />
      <Header n="03" eyebrow="Hands-free" title="Long thought? Let go of the key." body="Double-tap fn and keep talking. Tap again when you're done." />
      <Mac top={420} island={<HandsFree />}>
        <Doc top={150}><span style={{ color: "#b0b0b5" }}>Start writing…</span><Caret /></Doc>
      </Mac>
      <Callout x={960 + 2.4 * 172} y={440 + 2.4 * 10} dx={190} dy={-96} label="Locked on" />
    </AbsoluteFill>
  ),
  // 6 — smart formatting
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={4} />
      <Header n="04" eyebrow="Smart formatting" title="Say it messy. Get it clean." body="Corrections, ums and lists, fixed on your Mac. No cloud." />
      <Mac top={420} island={<Done />}>
        <Doc top={60} height={250}>
          <div style={{ fontFamily: MONO, fontSize: 9.5, letterSpacing: "0.08em", color: "#9a9aa0", marginBottom: 6 }}>YOU SAID</div>
          <div style={{ color: "#8e8e93" }}>
            <s style={{ textDecorationColor: C.orange }}>um so</s> we meet at <s style={{ textDecorationColor: C.orange }}>5, no,</s> 6 and <s style={{ textDecorationColor: C.orange }}>uh</s> bring the <s style={{ textDecorationColor: C.orange }}>the</s> deck
          </div>
          <div style={{ height: 0.5, background: "rgba(0,0,0,.08)", margin: "14px 0" }} />
          <div style={{ fontFamily: MONO, fontSize: 9.5, letterSpacing: "0.08em", color: P.blue, marginBottom: 6 }}>UTTER TYPED</div>
          <div style={{ fontSize: 16, fontWeight: 500 }}>We meet at 6 and bring the deck.<Caret /></div>
        </Doc>
      </Mac>
    </AbsoluteFill>
  ),
  // 7 — no text field
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={5} />
      <Header n="05" eyebrow="Nowhere to type" title="No text field? Nothing's lost." body="Your words wait in the notch. Copy them in one click." />
      <Mac top={420} island={<><Card /><Pointer x={1560 / 2.4 / 2 + 150} y={176} /></>} />
    </AbsoluteFill>
  ),
  // 8 — only your voice
  () => (
    <AbsoluteFill>
      <Logo /><Progress at={6} />
      <Header n="06" eyebrow="Only your voice" title="Silence stays silent." body="Coughs, keyboards and music never turn into made-up text." />
      <Mac top={420} island={<Nothing />}>
        <Doc top={150}><span style={{ color: "#b0b0b5" }}>Start writing…</span><Caret /></Doc>
      </Mac>
    </AbsoluteFill>
  ),
  // 9 — values
  () => (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center" }}>
      <div style={{ display: "flex", gap: 0, borderTop: `1.5px solid ${P.ink}` }}>
        {[
          ["Free", "No subscription.\nNo word limits."],
          ["Private", "Runs on your Mac.\nYour voice never leaves it."],
          ["Open source", "Every line on GitHub.\nRead it, fork it."],
        ].map(([title, body], i) => (
          <div key={title} style={{ width: 540, padding: "34px 40px 0 0", marginLeft: i ? 40 : 0 }}>
            <div style={{ fontFamily: MONO, fontSize: 19, letterSpacing: "0.08em", color: P.blue }}>0{i + 1}</div>
            <div style={{ fontFamily: SERIF, fontSize: 92, letterSpacing: "-0.03em", color: P.ink, marginTop: 20, fontWeight: 500, whiteSpace: "nowrap" }}>{title}</div>
            <div style={{ fontFamily: FONT, fontSize: 27, lineHeight: 1.4, color: P.muted, marginTop: 18, whiteSpace: "pre-line" }}>{body}</div>
          </div>
        ))}
      </div>
    </AbsoluteFill>
  ),
  // 10 — end card
  () => (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center" }}>
      <div style={{ position: "absolute", left: 0, top: 0, width: 1920 / 2.4, height: 200, transform: "scale(2.4)", transformOrigin: "0 0" }}>
        <Done />
      </div>
      <Img src={staticFile("icon.png")} style={{ width: 168, height: 168, marginTop: 40 }} />
      <div style={{ fontFamily: SERIF, fontSize: 132, letterSpacing: "-0.03em", color: P.ink, fontWeight: 500, marginTop: 18 }}>Utter</div>
      <Body center>Voice dictation that lives in your notch.</Body>
      <div style={{ display: "flex", gap: 14, marginTop: 44, fontFamily: MONO, fontSize: 20, letterSpacing: "0.06em", textTransform: "uppercase", color: P.muted }}>
        <span>Free for Mac</span><span style={{ color: P.faint }}>/</span><span>Open source</span><span style={{ color: P.faint }}>/</span><span>Hold <Key>fn</Key> to talk</span>
      </div>
    </AbsoluteFill>
  ),
];

export const Board: React.FC<{ frame: number }> = ({ frame }) => {
  const F = frames[frame - 1];
  return (
    <AbsoluteFill style={{ background: P.canvas, fontFamily: FONT, overflow: "hidden" }}>
      <F />
    </AbsoluteFill>
  );
};
export const BOARD_FRAMES = frames.length;

