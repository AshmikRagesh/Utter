import { useEffect, useRef, useState, type ReactNode } from "react";
import { call } from "./api";
import { LanguagePicker, PackRows, type PackDownloads } from "./Languages";
import {
  fnConflict,
  handsFreeLabel,
  keyLabel,
  FORMAT_MODEL_GB,
  MODEL_MB,
  PARAKEET_MB,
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
  VolumeIcon,
  WandIcon,
} from "./icons";

type Props = {
  status: Status;
  count: number;
  download: number | null;
  onDownload: () => void;
  formatDownload: number | null;
  onFormatDownload: () => void;
  parakeetDownload: number | null;
  onParakeetDownload: () => void;
  onParakeet: (on: boolean) => void;
  onFormatting: (on: boolean) => void;
  onMicrophone: (microphone: string) => void;
  onDuck: (on: boolean) => void;
  onLanguages: (codes: string[]) => void;
  packDownloads: PackDownloads;
  onPackDownload: (code: string) => void;
  onShortcuts: (shortcuts: Shortcuts) => void;
  onClear: () => void;
};

export function Settings(props: Props) {
  const { status, count, download, onDownload, onLanguages, onShortcuts, onClear } = props;
  const [confirming, setConfirming] = useState(false);
  const mic = status.microphone;
  const key = keyLabel(status);

  return (
    <div className="narrow">
      <header className="page-head">
        <h1>Settings</h1>
      </header>

      <Group title="Dictation">
        <Row
          Icon={GlobeIcon}
          title="Languages"
          body="Utter works out which one you're speaking. Add the ones you use so it never mixes them up."
        >
          <LanguagePicker value={status.languages} onChange={onLanguages} />
        </Row>
        <PackRows status={status} downloads={props.packDownloads} onDownload={props.onPackDownload} />
        {status.format_available && (
          <FormattingRow status={status} download={props.formatDownload} onDownload={props.onFormatDownload} onChange={props.onFormatting} />
        )}
        <Row
          Icon={MicIcon}
          title="Microphone"
          body="The built-in mic is best: Bluetooth headphones sound worse while their mic is on."
        >
          <MicrophonePicker status={status} onChange={props.onMicrophone} />
        </Row>
        <Row Icon={VolumeIcon} title="Lower other sound while you talk" body="Turns music and videos down while Utter listens, and back up when you stop.">
          <Switch label="Lower other sound while you talk" on={status.duck} onChange={props.onDuck} />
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
        <Row
          Icon={ChipIcon}
          title="Parakeet for English"
          body={
            status.parakeet_downloaded
              ? "Nvidia's English model writes your English: more accurate than Whisper and about twice as fast. It doesn't read your word list, so add Corrections for names it gets wrong."
              : `Nvidia's English model: more accurate than Whisper for English and about twice as fast. A one-time ${PARAKEET_MB} MB download that runs on this Mac.`
          }
        >
          {props.parakeetDownload !== null ? (
            <Progress value={props.parakeetDownload} />
          ) : !status.parakeet_downloaded ? (
            <button className="btn primary" onClick={props.onParakeetDownload}>
              Download
            </button>
          ) : (
            <Switch label="Parakeet for English" on={status.parakeet} onChange={props.onParakeet} />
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

/** Which microphone to record from. A chosen mic that isn't connected
 *  right now is still listed, so the choice isn't lost. */
function MicrophonePicker({ status, onChange }: { status: Status; onChange: (mic: string) => void }) {
  const others = status.microphones.filter((m) => !/MacBook|iMac|Built-in/.test(m));
  const missing = !["built-in", "system", ...others].includes(status.mic_choice);
  return (
    <label className="select">
      <select aria-label="Microphone" value={status.mic_choice} onChange={(e) => onChange(e.target.value)}>
        <option value="built-in">Built-in mic</option>
        {others.map((m) => (
          <option key={m} value={m}>
            {m}
          </option>
        ))}
        {missing && <option value={status.mic_choice}>{status.mic_choice} (not connected)</option>}
        <option value="system">Same as macOS</option>
      </select>
      <ChevronDownIcon size={14} />
    </label>
  );
}

/** Smart formatting: download its model once, then switch it on or off. */
function FormattingRow(props: {
  status: Status;
  download: number | null;
  onDownload: () => void;
  onChange: (on: boolean) => void;
}) {
  const { status, download, onDownload, onChange } = props;
  const body = status.format_downloaded
    ? "Adds punctuation, keeps only your corrections (“5, no, 6” → “6”) and turns spoken lists into bullet points. Runs on this Mac."
    : `Adds punctuation, keeps only your corrections and turns spoken lists into bullet points. A one-time ${FORMAT_MODEL_GB} GB download that runs on this Mac.`;
  return (
    <Row Icon={WandIcon} title="Smart formatting" body={body}>
      {download !== null ? (
        <Progress value={download} />
      ) : !status.format_downloaded ? (
        <button className="btn primary" onClick={onDownload}>
          Download
        </button>
      ) : (
        <Switch label="Smart formatting" on={status.formatting} onChange={onChange} />
      )}
    </Row>
  );
}

function Progress({ value }: { value: number }) {
  return (
    <div className="progress" role="progressbar" aria-valuenow={Math.round(value * 100)} aria-valuemin={0} aria-valuemax={100}>
      <div className="progress-track">
        <span style={{ width: `${value * 100}%` }} />
      </div>
      <span className="progress-pct">{Math.round(value * 100)}%</span>
    </div>
  );
}

function Switch({ label, on, onChange }: { label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <button className={`switch${on ? " on" : ""}`} role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)}>
      <span />
    </button>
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

type Option = { shortcut: Shortcut | null; name: string };

const key = (code: number, label: string, mods = 0): Shortcut => ({ code, mods, label });
const FN = key(63, "fn");
const RIGHT_OPTION = key(61, "right ⌥");
const RIGHT_COMMAND = key(54, "right ⌘");

/** The choices offered for each action. "Other…" records anything else. */
function optionsFor(slot: Slot, shortcuts: Shortcuts): Option[] {
  const talk = shortcuts.talk;
  switch (slot) {
    case "talk":
      return [
        { shortcut: FN, name: "fn (🌐)" },
        { shortcut: RIGHT_OPTION, name: "Right Option ⌥" },
        { shortcut: RIGHT_COMMAND, name: "Right Command ⌘" },
        { shortcut: key(11, "B"), name: "B (a quick tap still types b)" },
      ];
    case "hands_free":
      return [
        { shortcut: null, name: `Double-tap ${talk.label}` },
        ...[
          { shortcut: FN, name: "Tap fn (🌐)" },
          { shortcut: RIGHT_OPTION, name: "Tap right Option ⌥" },
          { shortcut: RIGHT_COMMAND, name: "Tap right Command ⌘" },
        ].filter((o) => !sameShortcut(o.shortcut, talk)),
      ];
    case "cancel":
      return [
        { shortcut: key(53, "Esc"), name: "Esc" },
        { shortcut: key(47, "⌘.", 0x100000), name: "⌘ . (Command-period)" },
      ];
  }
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

  /** Use a shortcut for an action. A talk key that was the hands-free key frees it: double-tap again. */
  const choose = (slot: Slot, shortcut: Shortcut | null) => {
    setProblem(null);
    const next = { ...shortcuts, [slot]: shortcut };
    if (slot === "talk" && sameShortcut(shortcut, shortcuts.hands_free)) next.hands_free = null;
    onChange(next);
  };

  const record = async (slot: Slot) => {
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
    choose(slot, { code, mods, label });
  };

  const picker = (slot: Slot) => (
    <ShortcutPicker
      name={SLOT_NAMES[slot]}
      value={shortcuts[slot]}
      options={optionsFor(slot, shortcuts)}
      recording={recording === slot}
      canRecord={status.accessibility}
      onChoose={(s) => choose(slot, s)}
      onRecord={() => record(slot)}
      onStop={stop}
    />
  );
  const problemFor = (slot: Slot) =>
    problem?.slot === slot && (
      <p className="srow-problem" role="alert">
        {problem.text}
      </p>
    );

  const hf = shortcuts.hands_free;
  return (
    <Group title="Shortcuts">
      <Row Icon={KeyboardIcon} title="Talk" body="Hold it, speak, let go. Your words appear at the cursor.">
        {picker("talk")}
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
          hf
            ? `${handsFreeLabel(shortcuts)} to keep talking without holding anything. ${handsFreeLabel(shortcuts).split(" ")[0]} it again to finish.`
            : `Double-tap ${talk} to keep talking without holding anything. Tap ${talk} again to finish.`
        }
      >
        {picker("hands_free")}
      </Row>
      {problemFor("hands_free")}
      <Row Icon={CancelIcon} title="Cancel" body="Stops Utter while it's listening. Nothing gets pasted.">
        {picker("cancel")}
      </Row>
      {problemFor("cancel")}
    </Group>
  );
}

const OTHER = "other";

/** A dropdown of suggested keys, plus "Other…" to press any key or combination. */
function ShortcutPicker(props: {
  name: string;
  value: Shortcut | null;
  options: Option[];
  recording: boolean;
  canRecord: boolean;
  onChoose: (s: Shortcut | null) => void;
  onRecord: () => void;
  onStop: () => void;
}) {
  const { name, value, options, recording, canRecord, onChoose, onRecord, onStop } = props;
  if (recording) {
    return (
      <button className="key-record" onClick={onStop} aria-label={`Press the keys for ${name}, or Esc to stop`}>
        <span>Press a key… (Esc to stop)</span>
      </button>
    );
  }
  let index = options.findIndex((o) => (o.shortcut === null ? value === null : sameShortcut(o.shortcut, value)));
  // A key recorded earlier that isn't one of the suggestions: list it first.
  const all = index === -1 && value ? [{ shortcut: value, name: value.label }, ...options] : options;
  if (index === -1) index = 0;
  return (
    <label className="select">
      <select
        aria-label={`${name} shortcut`}
        value={String(index)}
        onChange={(e) => (e.target.value === OTHER ? onRecord() : onChoose(all[Number(e.target.value)].shortcut))}
      >
        {all.map((o, i) => (
          <option key={i} value={i}>
            {o.name}
          </option>
        ))}
        <option value={OTHER} disabled={!canRecord}>
          {canRecord ? "Other… (press any key)" : "Other… (turn on Accessibility first)"}
        </option>
      </select>
      <ChevronDownIcon size={14} />
    </label>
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
