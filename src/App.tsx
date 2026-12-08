import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { call, on } from "./api";
import { fnConflict, keyLabel, setupNeeded, type Entry, type Shortcuts, type Phase, type Status } from "./model";
import { BookIcon, CloseIcon, GearIcon, HomeIcon, Logo } from "./icons";
import { Home } from "./Home";
import { Dictionary } from "./Dictionary";
import { Settings } from "./Settings";
import "./App.css";

export type Page = "home" | "dictionary" | "settings";

export type Toast = {
  id: number;
  text: string;
  tone?: "error";
  action?: { label: string; run: () => void };
};

const NAV: { id: Page; label: string; Icon: typeof HomeIcon; key: string }[] = [
  { id: "home", label: "Home", Icon: HomeIcon, key: "1" },
  { id: "dictionary", label: "Dictionary", Icon: BookIcon, key: "2" },
  { id: "settings", label: "Settings", Icon: GearIcon, key: "3" },
];

/** How long a deleted dictation can be brought back. */
const UNDO_MS = 5000;

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [history, setHistory] = useState<Entry[]>([]);
  const [phase, setPhase] = useState<Phase>("idle");
  const [page, setPage] = useState<Page>("home");
  const [download, setDownload] = useState<number | null>(null);
  const [formatDownload, setFormatDownload] = useState<number | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const [hidden, setHidden] = useState<ReadonlySet<number>>(new Set());
  const pendingDeletes = useRef(new Map<number, number>());
  const scroller = useRef<HTMLDivElement>(null);

  // Each page starts at the top.
  useEffect(() => {
    scroller.current?.scrollTo({ top: 0 });
  }, [page]);

  const refresh = useCallback(async () => {
    const s = await call<Status>("get_status");
    setStatus(s);
    setHistory(s.history);
    setPhase(s.phase);
  }, []);

  const showToast = useCallback((t: Omit<Toast, "id">) => setToast({ ...t, id: Date.now() }), []);

  useEffect(() => {
    if (!toast) return;
    const id = setTimeout(() => setToast(null), toast.tone === "error" ? 8000 : UNDO_MS);
    return () => clearTimeout(id);
  }, [toast]);

  useEffect(() => {
    refresh();
    const unlisten = [
      on<Phase>("phase", setPhase),
      on<Entry>("transcript", (entry) => setHistory((h) => [entry, ...h])),
      on<{ downloaded: number; total: number }>("download-progress", (p) =>
        setDownload(p.total ? p.downloaded / p.total : 0),
      ),
      on<{ downloaded: number; total: number }>("format-download-progress", (p) =>
        setFormatDownload(p.total ? p.downloaded / p.total : 0),
      ),
      on<string>("app-error", (text) => showToast({ text, tone: "error" })),
      on("model-ready", () => refresh()),
    ];
    // Coming back from System Settings: pick up new permissions right away.
    window.addEventListener("focus", refresh);
    return () => {
      unlisten.forEach((p) => p.then((off) => off()));
      window.removeEventListener("focus", refresh);
    };
  }, [refresh, showToast]);

  const needsPermission =
    !!status && (!status.accessibility || status.microphone !== "allowed" || fnConflict(status) !== null);
  useEffect(() => {
    if (!needsPermission) return;
    const id = setInterval(refresh, 1500);
    return () => clearInterval(id);
  }, [needsPermission, refresh]);

  // ⌘1–3 switch pages, ⌘, opens Settings.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.metaKey) return;
      const target = NAV.find((n) => n.key === e.key)?.id ?? (e.key === "," ? "settings" : null);
      if (target) {
        e.preventDefault();
        setPage(target);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const startDownload = async () => {
    setDownload(0);
    try {
      await call("download_model");
    } catch (e) {
      showToast({ text: `The download stopped: ${e}. Check your connection and try again.`, tone: "error" });
    } finally {
      setDownload(null);
      refresh();
    }
  };

  const startFormatDownload = async () => {
    setFormatDownload(0);
    try {
      await call("download_format_model");
      showToast({ text: "Smart formatting is on" });
    } catch (e) {
      showToast({ text: `The download stopped: ${e}. Check your connection and try again.`, tone: "error" });
    } finally {
      setFormatDownload(null);
      refresh();
    }
  };

  const setFormatting = (on: boolean) => {
    setStatus((s) => s && { ...s, formatting: on });
    call("set_formatting", { on });
  };

  const unhide = (atMs: number) =>
    setHidden((h) => {
      const next = new Set(h);
      next.delete(atMs);
      return next;
    });

  // Deleting hides the dictation at once and really deletes it after the undo window.
  const remove = (entry: Entry) => {
    setHidden((h) => new Set(h).add(entry.at_ms));
    const timer = window.setTimeout(async () => {
      pendingDeletes.current.delete(entry.at_ms);
      await call("delete_entry", { atMs: entry.at_ms });
      setHistory((h) => h.filter((e) => e.at_ms !== entry.at_ms));
      unhide(entry.at_ms);
    }, UNDO_MS);
    pendingDeletes.current.set(entry.at_ms, timer);
    showToast({
      text: "Dictation deleted",
      action: {
        label: "Undo",
        run: () => {
          clearTimeout(pendingDeletes.current.get(entry.at_ms));
          pendingDeletes.current.delete(entry.at_ms);
          unhide(entry.at_ms);
          setToast(null);
        },
      },
    });
  };

  const clearHistory = async () => {
    pendingDeletes.current.forEach((timer) => clearTimeout(timer));
    pendingDeletes.current.clear();
    await call("clear_history");
    setHistory([]);
    setHidden(new Set());
    showToast({ text: "History cleared" });
  };

  const setLanguage = (language: string) => {
    setStatus((s) => s && { ...s, language });
    call("set_language", { language });
  };

  const setShortcuts = (shortcuts: Shortcuts) => {
    setStatus((s) => s && { ...s, shortcuts });
    call("set_shortcuts", { shortcuts });
  };

  const setVocabulary = (vocabulary: string) => {
    setStatus((s) => s && { ...s, vocabulary });
    call("set_vocabulary", { vocabulary });
  };

  const visible = useMemo(
    () => history.filter((e) => !hidden.has(e.at_ms)).sort((a, b) => b.at_ms - a.at_ms),
    [history, hidden],
  );

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Utter">
        <div className="drag" data-tauri-drag-region />
        <div className="brand">
          <Logo />
          <span>Utter</span>
        </div>
        <ul className="nav">
          {NAV.map(({ id, label, Icon }) => (
            <li key={id}>
              <button
                className={`nav-item${page === id ? " active" : ""}`}
                aria-current={page === id ? "page" : undefined}
                onClick={() => setPage(id)}
              >
                <Icon size={17} />
                <span>{label}</span>
                {id === "settings" && needsPermission && <span className="attention" aria-label="Needs attention" />}
              </button>
            </li>
          ))}
        </ul>
        <div className="sidebar-foot">{status && <StatusCard status={status} phase={phase} />}</div>
      </nav>

      <main className="panel">
        <div className="panel-bar" data-tauri-drag-region />
        <div className="panel-scroll" ref={scroller}>
          {status && (
            <div className="page" key={page}>
              {page === "home" && (
                <Home status={status} history={visible} download={download} onDownload={startDownload} onRemove={remove} />
              )}
              {page === "dictionary" && <Dictionary vocabulary={status.vocabulary} onChange={setVocabulary} />}
              {page === "settings" && (
                <Settings
                  status={status}
                  count={visible.length}
                  download={download}
                  onDownload={startDownload}
                  formatDownload={formatDownload}
                  onFormatDownload={startFormatDownload}
                  onFormatting={setFormatting}
                  onLanguage={setLanguage}
                  onShortcuts={setShortcuts}
                  onClear={clearHistory}
                />
              )}
            </div>
          )}
        </div>
      </main>

      {toast && (
        <div className={`toast${toast.tone === "error" ? " toast-error" : ""}`} role="status" key={toast.id}>
          <span>{toast.text}</span>
          {toast.action && (
            <button className="toast-action" onClick={toast.action.run}>
              {toast.action.label}
            </button>
          )}
          <button className="icon-btn small" aria-label="Close" onClick={() => setToast(null)}>
            <CloseIcon size={14} />
          </button>
        </div>
      )}
    </div>
  );
}

function StatusCard({ status, phase }: { status: Status; phase: Phase }) {
  const needsSetup = setupNeeded(status);
  let tone: string;
  let title: string;
  let hint: ReactNode;
  if (needsSetup) {
    tone = "warn";
    title = "Finish setting up";
    hint = "A few quick steps on Home.";
  } else if (!status.model_ready) {
    tone = "loading";
    title = "Getting ready…";
    hint = "Loading the speech model.";
  } else if (phase === "recording") {
    tone = "live";
    title = "Listening";
    hint = "Speak naturally.";
  } else if (phase === "transcribing") {
    tone = "think";
    title = "Writing…";
    hint = "Turning speech into text.";
  } else {
    tone = "ready";
    title = "Ready";
    hint = (
      <>
        Hold <kbd>{keyLabel(status)}</kbd> in any app to talk.
      </>
    );
  }
  const live = tone === "live" || tone === "think";
  return (
    <div className={`status status-${tone}`} role="status" aria-live="polite">
      <div className="status-top">
        {live ? (
          <span className="mini-bars" aria-hidden>
            <span />
            <span />
            <span />
            <span />
            <span />
          </span>
        ) : (
          <span className="dot" aria-hidden />
        )}
        <span>{title}</span>
      </div>
      <p>{hint}</p>
    </div>
  );
}
