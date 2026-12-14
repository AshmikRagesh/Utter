import { useEffect, useRef, useState, type ReactNode } from "react";
import { call } from "./api";
import { LanguagePicker, languagesBody } from "./Languages";
import {
  automaticNames,
  fnConflict,
  handsFreeLabel,
  keyLabel,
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
  CopyIcon,
  GlobeIcon,
  HistoryIcon,
  KeyboardIcon,
  LettersIcon,
  MicIcon,
  VolumeIcon,
} from "./icons";

type Props = {
  status: Status;
  count: number;
  onMicrophone: (microphone: string) => void;
  onDuck: (on: boolean) => void;
  onEnglishLetters: (on: boolean) => void;
  onLanguages: (codes: string[]) => void;
  onShortcuts: (shortcuts: Shortcuts) => void;
  onClear: () => void;
};

export function Settings(props: Props) {
  const { status, count, onLanguages, onShortcuts, onClear } = props;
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
          body={languagesBody(automaticNames())}
        >
          <LanguagePicker value={status.added_languages} onChange={onLanguages} />
        </Row>
        <Row Icon={LettersIcon} title="Write in English letters" body={LETTERS_BODY}>
          <Switch label="Write in English letters" on={status.english_letters} onChange={props.onEnglishLetters} />
        </Row>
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

      <Group title="Help">
        <DiagnosticsRow />
      </Group>

      <footer className="about">
        <p>Utter 0.1.0 · Free for everyone · Nothing you say leaves this Mac</p>
        <p className="credits">
          Built on open models: English by NVIDIA Parakeet TDT 0.6B v2 (CC-BY-4.0); Indian languages by
          AI4Bharat IndicConformer (MIT); English letters by AI4Bharat IndicXlit (MIT); voice detection by
          Silero VAD (MIT) via whisper.cpp (MIT); smart formatting by Qwen3 1.7B (Apache 2.0) via llama.cpp
          (MIT), or Apple's on-device model; ONNX Runtime (MIT).
        </p>
      </footer>
    </div>
  );
}

/** Copies Utter's log and this Mac's details, to send when something's wrong. */
function DiagnosticsRow() {
  const [copied, setCopied] = useState<string | null>(null);
  const copy = async () => {
    try {
      await call("copy_diagnostics");
      setCopied("Copied. Paste it into your message.");
    } catch (e) {
      setCopied(`Couldn't copy: ${e}`);
    }
    setTimeout(() => setCopied(null), 4000);
  };
  return (
    <Row
      Icon={CopyIcon}
      title="Something not working?"
      body={copied ?? "Copy Utter's diagnostics and send them with your message. They have timings and steps, never what you said."}
    >
      <button className="btn" onClick={copy}>
        Copy diagnostics
      </button>
    </Row>
  );
}

/** What "English letters" does. */
const LETTERS_BODY =
  "Type Indian languages the way you text them: ഞാൻ നാളെ വരാം becomes “Njan nale varam”. Only the letters change, not the language.";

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
