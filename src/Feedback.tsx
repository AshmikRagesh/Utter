import { useEffect, useRef, useState } from "react";
import { call } from "./api";
import { ChevronDownIcon, CloseIcon } from "./icons";

type Kind = "bug" | "feature" | "improvement";

const KINDS: { kind: Kind; label: string; title: string }[] = [
  { kind: "bug", label: "Bug", title: "What went wrong?" },
  { kind: "feature", label: "Feature", title: "What should Utter do?" },
  { kind: "improvement", label: "Improvement", title: "What could be better?" },
];

/** Report a bug or ask for a feature: opens a filled-in GitHub issue. */
export function Feedback({ onClose, onSent }: { onClose: () => void; onSent: (text: string) => void }) {
  const [kind, setKind] = useState<Kind>("bug");
  const [title, setTitle] = useState("");
  const [details, setDetails] = useState("");
  const [diagnostics, setDiagnostics] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const first = useRef<HTMLSelectElement>(null);
  const copy = KINDS.find((k) => k.kind === kind)!;

  useEffect(() => {
    first.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const send = async () => {
    try {
      await call("send_feedback", { kind, title, details, diagnostics: kind === "bug" && diagnostics });
      onSent(
        kind === "bug" && diagnostics
          ? "Opened in your browser. Diagnostics are on your clipboard: paste them in, then submit."
          : "Opened in your browser. Submit it there.",
      );
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };

  const ready = title.trim().length > 0;

  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="feedback-title">
        <header className="modal-head">
          <div>
            <h2 id="feedback-title">Send feedback</h2>
            <p>Every report is read. Thank you for helping make Utter better.</p>
          </div>
          <button className="icon-btn" aria-label="Close" onClick={onClose}>
            <CloseIcon size={14} />
          </button>
        </header>

        <label className="field">
          <span>Type</span>
          <span className="select">
            <select ref={first} value={kind} onChange={(e) => setKind(e.target.value as Kind)}>
              {KINDS.map((k) => (
                <option key={k.kind} value={k.kind}>
                  {k.label}
                </option>
              ))}
            </select>
            <ChevronDownIcon size={14} />
          </span>
        </label>

        <label className="field">
          <span>{copy.title}</span>
          <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="In a sentence" maxLength={120} />
        </label>

        <label className="field">
          <span>
            Details <em>optional</em>
          </span>
          <textarea value={details} onChange={(e) => setDetails(e.target.value)} rows={4} />
        </label>

        {kind === "bug" && (
          <label className="check">
            <input type="checkbox" checked={diagnostics} onChange={(e) => setDiagnostics(e.target.checked)} />
            <span>
              Include diagnostics
              <small>Timings and settings, never what you said. They go on your clipboard to paste in.</small>
            </span>
          </label>
        )}

        {error && <p className="modal-error">{error}</p>}

        <footer className="modal-foot">
          <small>Opens GitHub in your browser, where you can check it before it's sent.</small>
          <div>
            <button className="btn" onClick={onClose}>
              Cancel
            </button>
            <button className="btn primary" disabled={!ready} onClick={send}>
              Continue
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
