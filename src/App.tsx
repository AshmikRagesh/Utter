import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { call, on } from "./api";
import { fnConflict, setupNeeded, tallyOf, type Entry, type Shortcuts, type Status, type Replacement } from "./model";
import { BookIcon, CloseIcon, GearIcon, HomeIcon, Logo } from "./icons";
import { Home } from "./Home";
import { Dictionary } from "./Dictionary";
import { Settings } from "./Settings";
import { Feedback } from "./Feedback";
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
  // In a browser (npm run dev), ?page=settings opens that page: for screenshots.
  const [page, setPage] = useState<Page>(() => {
    const asked = "__TAURI_INTERNALS__" in window ? null : new URLSearchParams(location.search).get("page");
    return asked === "dictionary" || asked === "settings" ? asked : "home";
  });
  const [download, setDownload] = useState<number | null>(null);
  /** Why the last download stopped, in words (no space, no internet). */
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const [feedback, setFeedback] = useState(false);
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
      on<Entry>("transcript", (entry) => {
        setHistory((h) => [entry, ...h]);
        setStatus((s) => s && { ...s, tally: [...s.tally, tallyOf(entry)] });
      }),
      // Utter downloads its models on its own at first launch.
      on<{ downloaded: number; total: number }>("download-progress", (p) => {
        if (p.total && p.downloaded >= p.total) {
          setDownload(null);
          refresh();
        } else {
          setDownload(p.total ? p.downloaded / p.total : 0);
        }
      }),
      on<string>("download-failed", (message) => {
        setDownloadError(message);
        setDownload(null);
        refresh();
      }),
      on<string>("app-error", (text) => showToast({ text, tone: "error" })),
      on("model-ready", () => refresh()),
      on("open-feedback", () => setFeedback(true)),
      on<string>("app-info", (text) => showToast({ text })),
      on("update-available", () => refresh()),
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
    setDownloadError(null);
    try {
      await call("download_model");
    } catch (e) {
      setDownloadError(String(e));
    } finally {
      setDownload(null);
      refresh();
    }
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

  const setLanguages = (languages: string[]) => {
    setStatus((s) => s && { ...s, added_languages: languages });
    call("set_languages", { languages });
  };

  const setShortcuts = (shortcuts: Shortcuts) => {
    setStatus((s) => s && { ...s, shortcuts });
    call("set_shortcuts", { shortcuts });
  };

  const setReplacements = (replacements: Replacement[]) => {
    setStatus((s) => s && { ...s, replacements });
    call("set_replacements", { replacements });
  };

  const setMicrophone = (microphone: string) => {
    setStatus((s) => s && { ...s, mic_choice: microphone });
    call("set_microphone", { microphone });
  };

  const setDuck = (on: boolean) => {
    setStatus((s) => s && { ...s, duck: on });
    call("set_duck", { on });
  };

  const setEnglishLetters = (on: boolean) => {
    setStatus((s) => s && { ...s, english_letters: on });
    call("set_english_letters", { on });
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
        <div className="sidebar-foot">
          {status?.update && <UpdateCard version={status.update} onError={(text) => showToast({ text, tone: "error" })} />}
          {status && <StatusCard status={status} />}
        </div>
      </nav>

      <main className="panel">
        <div className="panel-bar" data-tauri-drag-region />
        <div className="panel-scroll" ref={scroller}>
          {status && (
            <div className="page" key={page}>
              {page === "home" && (
                <Home
                  status={status}
                  history={visible}
                  download={download}
                  downloadError={downloadError}
                  onDownload={startDownload}
                  onLanguages={setLanguages}
                  onRemove={remove}
                />
              )}
              {page === "dictionary" && <Dictionary
                  vocabulary={status.vocabulary}
                  onChange={setVocabulary}
                  replacements={status.replacements}
                  onReplacements={setReplacements}
                />}
              {page === "settings" && (
                <Settings
                  status={status}
                  onMicrophone={setMicrophone}
                  onDuck={setDuck}
                  onEnglishLetters={setEnglishLetters}
                  count={visible.length}
                  onLanguages={setLanguages}
                  onShortcuts={setShortcuts}
                  onClear={clearHistory}
                  onFeedback={() => setFeedback(true)}
                />
              )}
            </div>
          )}
        </div>
      </main>

      {feedback && <Feedback onClose={() => setFeedback(false)} onSent={(text) => showToast({ text })} />}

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

/** A newer Utter is ready: one click downloads it and restarts. */
function UpdateCard({ version, onError }: { version: string; onError: (text: string) => void }) {
  const [busy, setBusy] = useState(false);
  const install = async () => {
    setBusy(true);
    try {
      await call("install_update");
    } catch (e) {
      setBusy(false);
      onError(String(e));
    }
  };
  return (
    <div className="update-card" role="status">
      <div>
        <strong>Utter {version} is ready</strong>
        <span>{busy ? "Downloading… Utter restarts by itself." : "Installs in under a minute."}</span>
      </div>
      <button className="btn primary" disabled={busy} onClick={install}>
        {busy ? "Updating…" : "Update"}
      </button>
    </div>
  );
}

/** Only shown when something needs you: setup isn't done, or the model is
 *  still loading. Ready, listening and writing show in the island instead. */
function StatusCard({ status }: { status: Status }) {
  const loading = !status.model_ready;
  if (!setupNeeded(status) && !loading) return null;
  const [tone, title, hint] = setupNeeded(status)
    ? ["warn", "Finish setting up", "A few quick steps on Home."]
    : ["loading", "Getting ready…", "Loading the speech models."];
  return (
    <div className={`status status-${tone}`} role="status" aria-live="polite">
      <div className="status-top">
        <span className="dot" aria-hidden />
        <span>{title}</span>
      </div>
      <p>{hint}</p>
    </div>
  );
}
