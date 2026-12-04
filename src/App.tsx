import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

type Phase = "idle" | "recording" | "transcribing";

type Entry = {
  text: string;
  at_ms: number;
  audio_seconds: number;
  took_ms: number;
};

type Status = {
  phase: Phase;
  model_downloaded: boolean;
  model_ready: boolean;
  model_loading: boolean;
  history: Entry[];
  language: string;
  vocabulary: string;
  model_name: string;
  accessibility: boolean;
  microphone: "not_asked" | "denied" | "allowed";
};

const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["auto", "Detect automatically"],
  ["hi", "Hindi"],
  ["es", "Spanish"],
  ["fr", "French"],
  ["de", "German"],
  ["pt", "Portuguese"],
  ["it", "Italian"],
  ["nl", "Dutch"],
  ["ru", "Russian"],
  ["ar", "Arabic"],
  ["zh", "Chinese"],
  ["ja", "Japanese"],
  ["ko", "Korean"],
  ["ta", "Tamil"],
  ["ml", "Malayalam"],
  ["bn", "Bengali"],
  ["ur", "Urdu"],
  ["tr", "Turkish"],
  ["id", "Indonesian"],
];

const MODEL_MB = 574;

function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [level, setLevel] = useState(0);
  const [history, setHistory] = useState<Entry[]>([]);
  const [download, setDownload] = useState<{ downloaded: number; total: number } | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState<number | null>(null);

  const refresh = async () => {
    const s = await invoke<Status>("get_status");
    setStatus(s);
    setPhase(s.phase);
    setHistory(s.history);
  };

  const needsSetup = !!status && (!status.accessibility || status.microphone !== "allowed");
  useEffect(() => {
    if (!needsSetup) return;
    const id = setInterval(refresh, 1500);
    return () => clearInterval(id);
  }, [needsSetup]);

  useEffect(() => {
    refresh();
    const unlisten = [
      listen<Phase>("phase", (e) => {
        setPhase(e.payload);
        if (e.payload !== "recording") setLevel(0);
        if (e.payload === "recording") setError(null);
      }),
      listen<number>("level", (e) => setLevel(e.payload)),
      listen<Entry>("transcript", (e) => setHistory((h) => [e.payload, ...h].slice(0, 50))),
      listen<{ downloaded: number; total: number }>("download-progress", (e) => setDownload(e.payload)),
      listen<string>("app-error", (e) => setError(e.payload)),
      listen("model-ready", () => refresh()),
    ];
    return () => {
      unlisten.forEach((p) => p.then((fn) => fn()));
    };
  }, []);

  const startDownload = async () => {
    setDownloading(true);
    setError(null);
    try {
      await invoke("download_model");
    } catch (e) {
      setError(String(e));
    } finally {
      setDownloading(false);
      refresh();
    }
  };

  const copy = async (text: string, i: number) => {
    await navigator.clipboard.writeText(text);
    setCopied(i);
    setTimeout(() => setCopied(null), 1200);
  };

  if (!status) return null;

  const ready = status.model_ready;
  const pct = download && download.total ? Math.round((download.downloaded / download.total) * 100) : 0;

  return (
    <main className="app">
      <header className="top">
        <h1>Utter</h1>
        <span className={`pill pill-${ready ? phase : "off"}`}>
          {!ready ? "Not ready" : phase === "recording" ? "Listening" : phase === "transcribing" ? "Writing…" : "Ready"}
        </span>
      </header>

      {!status.model_downloaded && (
        <section className="card setup">
          <h2>One-time setup</h2>
          <p>
            Utter turns speech into text right on this Mac. Nothing you say is sent anywhere. It needs a speech model
            first ({MODEL_MB} MB).
          </p>
          {downloading ? (
            <div className="progress" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
              <div className="progress-bar" style={{ width: `${pct}%` }} />
              <span>{pct}%</span>
            </div>
          ) : (
            <button className="primary" onClick={startDownload}>
              Download speech model
            </button>
          )}
        </section>
      )}

      {status.model_downloaded && !ready && (
        <section className="card">
          <p className="muted">Loading the speech model… The first launch on a Mac can take about 15 seconds.</p>
        </section>
      )}

      {ready && (
        <section className="card hero">
          <div className="keys">
            <kbd>B</kbd>
          </div>
          <p>
            Hold <strong>B</strong>, speak, let go. Your words appear where your cursor is.
          </p>
          <p className="muted small">
            Double-tap B to talk hands-free, then tap B when you're done. Typing a “b” still works as usual.
          </p>
          {status.model_name && <p className="muted small">{status.model_name} · runs on this Mac</p>}
          <div className={`meter ${phase}`} aria-hidden>
            {Array.from({ length: 24 }).map((_, i) => {
              const wave = Math.sin((i / 23) * Math.PI);
              const h = phase === "recording" ? 4 + level * 36 * (0.35 + 0.65 * wave) : 4;
              return <span key={i} style={{ height: `${h}px` }} />;
            })}
          </div>
        </section>
      )}

      {status.microphone !== "allowed" && (
        <div className="error" role="alert">
          {status.microphone === "not_asked" ? (
            <p>
              <strong>Allow the microphone</strong> so Utter can hear you. It only listens while you hold B.
            </p>
          ) : (
            <>
              <p>
                <strong>Microphone access is off,</strong> so Utter can't hear you.
              </p>
              <ol className="steps">
                <li>Click the button below. System Settings opens on the Microphone page.</li>
                <li>Switch on <strong>Utter</strong>.</li>
                <li>Come back here. This message disappears by itself.</li>
              </ol>
            </>
          )}
          <button className="primary" onClick={() => invoke("allow_microphone")}>
            {status.microphone === "not_asked" ? "Allow microphone" : "Open Microphone settings"}
          </button>
        </div>
      )}

      {!status.accessibility && (
        <div className="error" role="alert">
          <p>
            <strong>Turn on Accessibility</strong> so Utter can use the B key and paste your words.
          </p>
          <ol className="steps">
            <li>Click the button below. System Settings opens on the right page.</li>
            <li>Find <strong>Utter</strong> in the list and switch it on. If it isn't listed, click <strong>+</strong>, open
              the Applications folder, choose Utter.</li>
            <li>Come back here. This message disappears by itself.</li>
          </ol>
          <button className="primary" onClick={() => invoke("open_accessibility_settings")}>
            Open Accessibility settings
          </button>
        </div>
      )}

      {error && (
        <div className="error" role="alert">
          {error}
        </div>
      )}

      <section className="card settings">
        <label>
          <span>Language</span>
          <select
            defaultValue={status.language}
            onChange={(e) => invoke("set_language", { language: e.target.value })}
          >
            {LANGUAGES.map(([code, name]) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Words to spell right</span>
          <input
            type="text"
            placeholder="Names, brands, jargon, comma-separated"
            defaultValue={status.vocabulary}
            onBlur={(e) => invoke("set_vocabulary", { vocabulary: e.target.value })}
          />
        </label>
      </section>

      <section className="history">
        <h2>Recent</h2>
        {history.length === 0 ? (
          <p className="muted">Everything you dictate is kept here too, until you quit Utter.</p>
        ) : (
          <ul>
            {history.map((h, i) => (
              <li key={h.at_ms}>
                <p>{h.text}</p>
                <div className="meta">
                  <span>
                    {new Date(h.at_ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })} ·{" "}
                    {h.audio_seconds.toFixed(1)}s spoken · {(h.took_ms / 1000).toFixed(1)}s to write
                  </span>
                  <button className="link" onClick={() => copy(h.text, i)}>
                    {copied === i ? "Copied" : "Copy"}
                  </button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      <footer className="foot muted">Speech is turned into text on this Mac. Nothing you say leaves it.</footer>
    </main>
  );
}

export default App;
