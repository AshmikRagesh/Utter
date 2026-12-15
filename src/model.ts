// Shared types, wording helpers and stats for the Utter window.

export type Phase = "idle" | "recording" | "transcribing";

export type Entry = {
  text: string;
  at_ms: number;
  audio_seconds: number;
  took_ms: number;
};

/** One dictation, as the stats count it. Kept when history is cleared. */
export type Tally = {
  at_ms: number;
  words: number;
  audio_seconds: number;
};

export function tallyOf(e: Entry): Tally {
  return { at_ms: e.at_ms, words: wordCount(e.text), audio_seconds: e.audio_seconds };
}

export type Status = {
  phase: Phase;
  model_downloaded: boolean;
  model_ready: boolean;
  model_loading: boolean;
  history: Entry[];
  /** This version of Utter. */
  version: string;
  /** A newer version of Utter that can be installed, or null. */
  update: string | null;
  /** Every dictation ever, for the stats (see Tally). */
  tally: Tally[];
  /** Codes of the languages Utter listens for: the automatic ones and those you added. */
  languages: string[];
  /** Languages you added on top of the automatic ones (AUTOMATIC). */
  added_languages: string[];
  vocabulary: string;
  accessibility: boolean;
  microphone: "not_asked" | "denied" | "allowed";
  user_name: string;
  shortcuts: Shortcuts;
  /** macOS's own "Press 🌐 key to" setting: 0 do nothing, 1 input source, 2 emoji, 3 dictation, -1 default. */
  fn_usage: number;
  /** Dictionary corrections: when Utter writes `from`, it writes `to`. */
  replacements: Replacement[];
  /** The microphone to record from: "built-in", "system" or a mic's name. */
  mic_choice: string;
  /** The microphones connected now. */
  microphones: string[];
  /** Lower other sound while you talk. */
  duck: boolean;
  /** Indian languages are written in English letters (Manglish, Hinglish). */
  english_letters: boolean;
};

export type Replacement = { from: string; to: string };

/** A key, combo or lone modifier. Matches `Shortcut` in lib.rs and Shortcut.swift. */
export type Shortcut = { code: number; mods: number; label: string };

/** What the recorder reports: a shortcut plus what kind of key it is. */
export type Recorded = Shortcut & { typing: boolean; modifier: boolean };

export type Shortcuts = {
  /** Hold to talk. */
  talk: Shortcut;
  /** Start or finish hands-free. null: double-tap the talk key. */
  hands_free: Shortcut | null;
  /** Stop without pasting while Utter is listening. */
  cancel: Shortcut;
};

export const DEFAULT_SHORTCUTS: Shortcuts = {
  talk: { code: 63, mods: 0, label: "fn" },
  hands_free: null,
  cancel: { code: 53, mods: 0, label: "Esc" },
};

export function sameShortcut(a: Shortcut | null, b: Shortcut | null): boolean {
  return !!a && !!b && a.code === b.code && a.mods === b.mods;
}

/** How the talk key is written on screen: "fn", "right ⌥", "⌃⌥Space". */
export function keyLabel(status: Status): string {
  return status.shortcuts.talk.label;
}

/** How hands-free starts, as a short phrase: "Double-tap fn", "Press F5", "Tap right ⌘". */
export function handsFreeLabel(shortcuts: Shortcuts): string {
  const hf = shortcuts.hands_free;
  if (!hf) return `Double-tap ${shortcuts.talk.label}`;
  return `${hf.code >= 54 && hf.code <= 63 && hf.mods === 0 ? "Tap" : "Press"} ${hf.label}`;
}

/** Whether a shortcut is fn on its own, which macOS may also act on. */
function isFn(s: Shortcut | null): boolean {
  return !!s && s.code === 63 && s.mods === 0;
}

export function usesFn(status: Status): boolean {
  return isFn(status.shortcuts.talk) || isFn(status.shortcuts.hands_free);
}

/** What macOS also does when fn is pressed, or null if fn is free (or not the talk key). */
export function fnConflict(status: Status): string | null {
  if (!usesFn(status)) return null;
  switch (status.fn_usage) {
    case 0:
      return null;
    case 1:
      return "macOS also switches your input language when you press fn.";
    case 2:
      return "macOS also opens the emoji picker when you press fn.";
    case 3:
      return "macOS also starts its own Dictation when you press fn.";
    default:
      return "macOS may also open emoji or switch languages when you press fn.";
  }
}

/** Anything left before dictation works smoothly. */
export function setupNeeded(status: Status): boolean {
  return (
    !status.model_downloaded ||
    !status.accessibility ||
    status.microphone !== "allowed" ||
    fnConflict(status) !== null
  );
}

/** Typing speed used for "time saved": a typical adult types about 40 words a minute. */
export const TYPING_WPM = 40;

export function languageName(code: string): string {
  return LANGUAGES.find(([c]) => c === code)?.[1] ?? code;
}

/** What Utter listens for with no setup (transcribe::AUTOMATIC in Rust). */
export const AUTOMATIC = ["en", "hi", "bn", "ta", "te", "kn", "ml", "gu", "pa", "or"];

/** The automatic languages, for a sentence: "Hindi, Bengali, … and Odia". */
export function automaticNames(): string {
  const names = AUTOMATIC.filter((c) => c !== "en").map(languageName);
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/** The languages Utter writes: English and the 22 official Indian languages. */
export const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["as", "Assamese"],
  ["bn", "Bengali"],
  ["brx", "Bodo"],
  ["doi", "Dogri"],
  ["gu", "Gujarati"],
  ["hi", "Hindi"],
  ["kn", "Kannada"],
  ["ks", "Kashmiri"],
  ["kok", "Konkani"],
  ["mai", "Maithili"],
  ["ml", "Malayalam"],
  ["mni", "Manipuri"],
  ["mr", "Marathi"],
  ["ne", "Nepali"],
  ["or", "Odia"],
  ["pa", "Punjabi"],
  ["sa", "Sanskrit"],
  ["sat", "Santali"],
  ["sd", "Sindhi"],
  ["ta", "Tamil"],
  ["te", "Telugu"],
  ["ur", "Urdu"],
];

export function wordCount(text: string): number {
  // Sound labels from early versions ("*whistling*") aren't words you said.
  return text.split(/\s+/).filter((w) => w && !/^(\*.+\*|\[.+\])$/.test(w)).length;
}

/** Local calendar day, e.g. "2026-12-05". */
export function dayKey(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function startOfDay(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

function addDays(ms: number, days: number): number {
  const d = new Date(ms);
  d.setDate(d.getDate() + days);
  return d.getTime();
}

export function dayLabel(ms: number, now = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  const d = new Date(ms);
  if (days < 7) return d.toLocaleDateString([], { weekday: "long" });
  const sameYear = d.getFullYear() === new Date(now).getFullYear();
  return d.toLocaleDateString([], {
    weekday: "short",
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

export function timeLabel(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

export function compact(n: number): string {
  if (n < 10_000) return n.toLocaleString();
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 100_000 ? 1 : 0).replace(/\.0$/, "")}K`;
  return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
}

export function duration(minutes: number): string {
  if (minutes < 1) return "under a minute";
  if (minutes < 60) return `${Math.round(minutes)} min`;
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  return m ? `${h} h ${m} min` : `${h} h`;
}

export type Stats = {
  words: number;
  wordsToday: number;
  wpm: number;
  /** Minutes saved compared with typing the same words. */
  savedMinutes: number;
  streak: number;
  bestStreak: number;
  talkedToday: boolean;
  /** Words per day for the last 7 days, oldest first; the last one is today. */
  week: { day: number; words: number }[];
  /** Words in the 7 days before `week`, to compare against. */
  lastWeekWords: number;
};

export function computeStats(tally: Tally[], now = Date.now()): Stats {
  let words = 0;
  let seconds = 0;
  const perDay = new Map<string, number>();
  for (const e of tally) {
    const w = e.words;
    words += w;
    seconds += e.audio_seconds;
    const key = dayKey(e.at_ms);
    perDay.set(key, (perDay.get(key) ?? 0) + w);
  }

  const today = startOfDay(now);
  const talkedToday = perDay.has(dayKey(today));

  // A streak is still alive if the last day you talked was yesterday.
  let streak = 0;
  let cursor = talkedToday ? today : addDays(today, -1);
  while (perDay.has(dayKey(cursor))) {
    streak += 1;
    cursor = addDays(cursor, -1);
  }

  let bestStreak = 0;
  let run = 0;
  let previous: number | null = null;
  for (const key of [...perDay.keys()].sort()) {
    const [y, m, d] = key.split("-").map(Number);
    const day = new Date(y, m - 1, d).getTime();
    run = previous !== null && dayKey(addDays(previous, 1)) === key ? run + 1 : 1;
    bestStreak = Math.max(bestStreak, run);
    previous = day;
  }

  const minutes = seconds / 60;
  const wpm = minutes > 0.05 ? Math.round(words / minutes) : 0;
  const savedMinutes = Math.max(0, words / TYPING_WPM - minutes);

  const week = Array.from({ length: 7 }, (_, i) => {
    const day = addDays(today, i - 6);
    return { day, words: perDay.get(dayKey(day)) ?? 0 };
  });

  let lastWeekWords = 0;
  for (let i = 7; i < 14; i++) lastWeekWords += perDay.get(dayKey(addDays(today, -i))) ?? 0;

  return {
    words,
    lastWeekWords,
    wordsToday: perDay.get(dayKey(today)) ?? 0,
    wpm,
    savedMinutes,
    streak,
    bestStreak,
    talkedToday,
    week,
  };
}

/** Words from the comma- or newline-separated vocabulary string, without duplicates. */
export function parseWords(vocabulary: string): string[] {
  const seen = new Set<string>();
  const words: string[] = [];
  for (const raw of vocabulary.split(/[,\n]/)) {
    const word = raw.trim();
    if (word && !seen.has(word.toLowerCase())) {
      seen.add(word.toLowerCase());
      words.push(word);
    }
  }
  return words;
}
