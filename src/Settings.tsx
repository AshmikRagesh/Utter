import { useState, type ReactNode } from "react";
import { call } from "./api";
import { fnConflict, HOTKEYS, keyLabel, LANGUAGES, MODEL_MB, type Hotkey, type Status } from "./model";
import {
  AccessibilityIcon,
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
  onHotkey: (hotkey: Hotkey) => void;
  onClear: () => void;
};

export function Settings({ status, count, download, onDownload, onLanguage, onHotkey, onClear }: Props) {
  const [confirming, setConfirming] = useState(false);
  const mic = status.microphone;
  const key = keyLabel(status.hotkey);
  const conflict = fnConflict(status);
  const about = HOTKEYS.find((k) => k.id === status.hotkey)?.about ?? "";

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

      <Group title="Shortcuts">
        <Row Icon={KeyboardIcon} title="Talk key" body={about}>
          <div className="segmented" role="radiogroup" aria-label="Talk key">
            {HOTKEYS.map((k) => (
              <button
                key={k.id}
                role="radio"
                aria-checked={status.hotkey === k.id}
                className={status.hotkey === k.id ? "on" : undefined}
                onClick={() => onHotkey(k.id)}
              >
                {k.key}
              </button>
            ))}
          </div>
        </Row>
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
        <Row title="Talk" body="Hold, speak, let go. Your words appear at the cursor.">
          <span className="keys">
            <kbd>{key}</kbd>
          </span>
        </Row>
        <Row title="Hands-free" body={`Double-tap to keep talking without holding. Tap ${key} again to finish.`}>
          <span className="keys">
            <kbd>{key}</kbd>
            <kbd>{key}</kbd>
          </span>
        </Row>
        <Row title="Cancel" body="While Utter is listening. Nothing gets pasted.">
          <span className="keys">
            <kbd>esc</kbd>
          </span>
        </Row>
      </Group>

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
