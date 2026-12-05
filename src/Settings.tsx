import { useEffect, useRef, useState, type ReactNode } from "react";
import { call } from "./api";
import {
  DEFAULT_SHORTCUTS,
  fnConflict,
  handsFreeLabel,
  keyLabel,
  LANGUAGES,
  MODEL_MB,
  sameShortcut,
  type Recorded,
  type Shortcut,
  type Shortcuts,
  type Status,
} from "./model";
import {
  AccessibilityIcon,
  CancelIcon,
  HandsFreeIcon,
  CheckIcon,
  ChevronDownIcon,
  ChipIcon,
  GlobeIcon,
  HistoryIcon,
  KeyboardIcon,
  MicIcon,
} from "./icons";

type Props = {
  status: Status;
  count: number;
  download: number | null;
  onDownload: () => void;
  onLanguage: (code: string) => void;
  onShortcuts: (shortcuts: Shortcuts) => void;
  onClear: () => void;
};

export function Settings({ status, count, download, onDownload, onLanguage, onShortcuts, onClear }: Props) {
  const [confirming, setConfirming] = useState(false);
  const mic = status.microphone;
  const key = keyLabel(status);

  return (
    <div className="narrow">
      <header className="page-head">
        <h1>Settings</h1>
      </header>

      <Group title="Dictation">
        <Row Icon={GlobeIcon} title="Language" body="The language you speak. Choosing it is faster and more accurate than detecting it.">
          <label className="select">
            <select value={status.language} onChange={(e) => onLanguage(e.target.value)} aria-label="Language">
              {LANGUAGES.map(([code, name]) => (
                <option key={code} value={code}>
                  {name}
                </option>
              ))}
            </select>
            <ChevronDownIcon size={14} />
          </label>
        </Row>
      </Group>

      <ShortcutsGroup status={status} onChange={onShortcuts} />

      <Group title="Permissions">
        <Row Icon={MicIcon} title="Microphone" body={`Utter only listens while you hold ${key}.`}>
          {mic === "allowed" ? (
            <Granted />
          ) : (
            <button className="btn primary" onClick={() => call("allow_microphone")}>
              {mic === "denied" ? "Open Settings" : "Allow"}
            </button>
          )}
        </Row>
        <Row Icon={AccessibilityIcon} title="Accessibility" body={`Lets ${key} work in every app, and lets Utter paste for you.`}>
          {status.accessibility ? (
            <Granted />
          ) : (
            <button className="btn primary" onClick={() => call("open_accessibility_settings")}>
              Open Settings
            </button>
          )}
        </Row>
      </Group>

      <Group title="Speech model">
        <Row
          Icon={ChipIcon}
          title={status.model_name || "Whisper large-v3-turbo"}
          body={`${MODEL_MB} MB. Runs on this Mac's GPU and works offline.`}
        >
          {download !== null ? (
            <div className="progress">
              <div className="progress-track">
                <span style={{ width: `${download * 100}%` }} />
              </div>
              <span className="progress-pct">{Math.round(download * 100)}%</span>
            </div>
          ) : !status.model_downloaded ? (
            <button className="btn primary" onClick={onDownload}>
              Download
            </button>
          ) : status.model_ready ? (
            <span className="granted">
              <CheckIcon size={14} strokeWidth={2.5} />
              Ready
            </span>
          ) : (
            <span className="muted">Loading…</span>
          )}
        </Row>
      </Group>

      <Group title="History">
        <Row
          Icon={HistoryIcon}
          title="Dictation history"
          body={
            count === 0
              ? "Nothing saved yet. Your dictations are kept only on this Mac."
              : `${count.toLocaleString()} ${count === 1 ? "dictation" : "dictations"}, kept only on this Mac.`
          }
        >
          {confirming ? (
            <span className="confirm">
              <button className="btn" onClick={() => setConfirming(false)}>
                Cancel
              </button>
              <button
                className="btn danger-solid"
                onClick={() => {
                  setConfirming(false);
                  onClear();
                }}
              >
                Delete all
              </button>
            </span>
          ) : (
            <button className="btn danger" disabled={count === 0} onClick={() => setConfirming(true)}>
              Clear history
            </button>
          )}
        </Row>
        {confirming && (
          <p className="confirm-note" role="alert">
            This deletes all {count.toLocaleString()} dictations from this Mac. You can't undo it.
          </p>
        )}
      </Group>

      <p className="about">
        Utter 0.1.0 · Speech recognition by whisper.cpp · Nothing you say leaves this Mac
      </p>
    </div>
  );
}

type Slot = keyof Shortcuts;

const SLOT_NAMES: Record<Slot, string> = { talk: "Talk", hands_free: "Hands-free", cancel: "Cancel" };

/** Why a recorded shortcut can't be used for this action, or null if it can. */
function problemWith(slot: Slot, got: Recorded, shortcuts: Shortcuts): string | null {
  for (const other of Object.keys(SLOT_NAMES) as Slot[]) {
    if (other !== slot && sameShortcut(shortcuts[other], got)) {
      return `${got.label} is already the ${SLOT_NAMES[other]} shortcut.`;
    }
  }
  if (slot === "talk" && got.typing && got.mods !== 0) {
    return `${got.label} types a capital letter. Use the key on its own, or add ⌃, ⌥ or ⌘.`;
  }
  if (slot === "hands_free" && got.typing) {
    return `${got.label} types text, so it would start Utter while you write. Try an F key, or add ⌃, ⌥ or ⌘.`;
  }
  if (slot === "cancel" && got.modifier) {
    return `Pick a key like Esc, or a combination like ⌃Q. ${got.label} on its own is used in too many shortcuts.`;
  }
  return null;
}

function ShortcutsGroup({ status, onChange }: { status: Status; onChange: (s: Shortcuts) => void }) {
  const shortcuts = status.shortcuts;
  const [recording, setRecording] = useState<Slot | null>(null);
  const [problem, setProblem] = useState<{ slot: Slot; text: string } | null>(null);
  const recordingRef = useRef<Slot | null>(null);
  const conflict = fnConflict(status);
  const talk = shortcuts.talk.label;

  const stop = () => {
    if (recordingRef.current) call("stop_recording");
  };

  // Leaving the page or the window stops recording, so keys aren't caught by surprise.
  useEffect(() => {
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("blur", stop);
      stop();
    };
  }, []);

  const record = async (slot: Slot) => {
    if (recordingRef.current === slot) {
      stop();
      return;
    }
    recordingRef.current = slot;
    setRecording(slot);
    setProblem(null);
    const got = await call<Recorded | null>("record_shortcut");
    if (recordingRef.current !== slot) return; // replaced by another recording
    recordingRef.current = null;
    setRecording(null);
    if (!got) return;
    const text = problemWith(slot, got, shortcuts);
    if (text) {
      setProblem({ slot, text });
      return;
    }
    const { code, mods, label } = got;
    onChange({ ...shortcuts, [slot]: { code, mods, label } });
  };

  const reset = (slot: Slot) => {
    stop();
    setProblem(null);
    onChange({ ...shortcuts, [slot]: DEFAULT_SHORTCUTS[slot] });
  };

  const field = (slot: Slot, placeholder?: string) => (
    <ShortcutField
      value={shortcuts[slot]}
      placeholder={placeholder}
      recording={recording === slot}
      changed={!sameShortcut(shortcuts[slot], DEFAULT_SHORTCUTS[slot]) && shortcuts[slot] !== DEFAULT_SHORTCUTS[slot]}
      disabled={!status.accessibility}
      name={SLOT_NAMES[slot]}
      onRecord={() => record(slot)}
      onReset={() => reset(slot)}
    />
  );
  const problemFor = (slot: Slot) =>
    problem?.slot === slot && (
      <p className="srow-problem" role="alert">
        {problem.text}
      </p>
    );

  return (
    <Group title="Shortcuts">
      <Row Icon={KeyboardIcon} title="Talk" body="Hold it, speak, let go. Your words appear at the cursor.">
        {field("talk")}
      </Row>
      {problemFor("talk")}
      {conflict && (
        <div className="srow-callout" role="note">
          <p>
            <strong>{conflict}</strong> In Keyboard settings, set “Press 🌐 key to” to “Do Nothing”.
          </p>
          <button className="btn" onClick={() => call("open_keyboard_settings")}>
            Open Keyboard Settings
          </button>
        </div>
      )}
      <Row
        Icon={HandsFreeIcon}
        title="Hands-free"
        body={
          shortcuts.hands_free
            ? `${handsFreeLabel(shortcuts)} to talk without holding anything. ${handsFreeLabel(shortcuts).split(" ")[0]} it again to finish.`
            : `Double-tap ${talk} to talk without holding anything. Tap ${talk} again to finish.`
        }
      >
        {field("hands_free", `${talk} ${talk}`)}
      </Row>
      {problemFor("hands_free")}
      <Row Icon={CancelIcon} title="Cancel" body="Stops Utter while it's listening. Nothing gets pasted.">
        {field("cancel")}
      </Row>
      {problemFor("cancel")}
      <p className="srow-foot">
        {status.accessibility
          ? "Click a shortcut, then press the key or keys you want. A modifier like right ⌥ works on its own. Esc stops."
          : "Turn on Accessibility below to change shortcuts."}
      </p>
    </Group>
  );
}

/** Shows a shortcut as keycaps; click to record a new one. */
function ShortcutField(props: {
  value: Shortcut | null;
  placeholder?: string;
  recording: boolean;
  changed: boolean;
  disabled: boolean;
  name: string;
  onRecord: () => void;
  onReset: () => void;
}) {
  const { value, placeholder, recording, changed, disabled, name, onRecord, onReset } = props;
  const shown = value?.label ?? placeholder ?? "";
  return (
    <span className="shortcut-field">
      {changed && !recording && (
        <button className="link-btn" onClick={onReset} aria-label={`Reset ${name} shortcut`}>
          Reset
        </button>
      )}
      <button
        className={`shortcut${recording ? " recording" : ""}${value ? "" : " placeholder"}`}
        onClick={onRecord}
        disabled={disabled}
        aria-label={recording ? `Recording ${name} shortcut. Press keys, or Esc to stop.` : `${name} shortcut: ${value ? shown : `double-tap ${placeholder?.split(" ")[0]}`}. Click to change.`}
      >
        {recording ? (
          <span className="shortcut-wait">Press keys…</span>
        ) : value ? (
          <kbd>{shown}</kbd>
        ) : (
          shown.split(" ").map((k, i) => <kbd key={i}>{k}</kbd>)
        )}
      </button>
    </span>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="group">
      <h2 className="group-title">{title}</h2>
      <div className="card rows">{children}</div>
    </section>
  );
}

function Row(props: { Icon?: typeof GlobeIcon; title: string; body: string; children: ReactNode }) {
  const { Icon, title, body, children } = props;
  return (
    <div className={`srow${Icon ? "" : " no-icon"}`}>
      {Icon && (
        <span className="srow-icon">
          <Icon size={16} />
        </span>
      )}
      <div className="srow-text">
        <h3>{title}</h3>
        <p>{body}</p>
      </div>
      <div className="srow-control">{children}</div>
    </div>
  );
}

function Granted() {
  return (
    <span className="granted">
      <CheckIcon size={14} strokeWidth={2.5} />
      Allowed
    </span>
  );
}
