// Shared types, wording helpers and stats for the Utter window.

export type Phase = "idle" | "recording" | "transcribing";

export type Entry = {
  text: string;
  at_ms: number;
  audio_seconds: number;
  took_ms: number;
};

export type Status = {
  phase: Phase;
  model_downloaded: boolean;
  model_ready: boolean;
  model_loading: boolean;
  model_name: string;
  history: Entry[];
  language: string;
  vocabulary: string;
  accessibility: boolean;
  microphone: "not_asked" | "denied" | "allowed";
  user_name: string;
  hotkey: Hotkey;
  /** macOS's own "Press 🌐 key to" setting: 0 do nothing, 1 input source, 2 emoji, 3 dictation, -1 default. */
  fn_usage: number;
};

/** The key you hold to talk. Ids match `Hotkey` in lib.rs. */
export type Hotkey = "fn" | "right_option" | "right_command" | "b";

export const HOTKEYS: { id: Hotkey; key: string; about: string }[] = [
  { id: "fn", key: "fn", about: "Bottom left on Mac keyboards. It never types anything, so it's the easiest to hold." },
  { id: "right_option", key: "right ⌥", about: "Right of the space bar. Shortcuts and accents with ⌥ still work." },
  { id: "right_command", key: "right ⌘", about: "Right of the space bar. Shortcuts like ⌘C still work." },
  { id: "b", key: "B", about: "Hold B to talk. A quick tap still types a b." },
];

/** How the talk key is written on screen: "fn", "right ⌥", "B". */
export function keyLabel(hotkey: Hotkey): string {
  return HOTKEYS.find((k) => k.id === hotkey)?.key ?? "fn";
}

/** What macOS also does when fn is pressed, or null if fn is free (or not the talk key). */
export function fnConflict(status: Status): string | null {
  if (status.hotkey !== "fn") return null;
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

export const MODEL_MB = 574;

/** Typing speed used for "time saved": a typical adult types about 40 words a minute. */
export const TYPING_WPM = 40;

export const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["auto", "Detect automatically"],
  ["ar", "Arabic"],
  ["bn", "Bengali"],
  ["zh", "Chinese"],
  ["nl", "Dutch"],
  ["fr", "French"],
  ["de", "German"],
  ["hi", "Hindi"],
  ["id", "Indonesian"],
  ["it", "Italian"],
  ["ja", "Japanese"],
  ["ko", "Korean"],
  ["ml", "Malayalam"],
  ["pt", "Portuguese"],
  ["ru", "Russian"],
  ["es", "Spanish"],
  ["ta", "Tamil"],
  ["tr", "Turkish"],
  ["ur", "Urdu"],
];

export function wordCount(text: string): number {
  const t = text.trim();
  return t ? t.split(/\s+/).length : 0;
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
};

export function computeStats(history: Entry[], now = Date.now()): Stats {
  let words = 0;
  let seconds = 0;
  const perDay = new Map<string, number>();
  for (const e of history) {
    const w = wordCount(e.text);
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

  return {
    words,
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
