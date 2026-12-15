// Sample data for previewing the window in a browser. Never used inside the app.
// Add ?setup to the URL to see the setup checklist, ?empty for a new user.
import { DEFAULT_SHORTCUTS, tallyOf, type Entry, type Status } from "./model";

const params = new URLSearchParams(location.search);
const minute = 60_000;
const now = Date.now();

const samples = [
  "Can we move the design review to Thursday afternoon? I want the new onboarding flow ready before we show it.",
  "Remind me to send the invoice to the studio by end of day.",
  "The island feels much smoother now. Let's ship the build to the team and collect feedback over the weekend.",
  "Hey, thanks for the quick turnaround on the copy. Two small notes: shorten the headline, and make the button say Get started.",
  "Draft a reply saying I'm happy to join the panel, but I'll need the questions a week in advance.",
  "Grocery list: oat milk, eggs, spinach, coffee beans, and something for dinner on Friday.",
  "I think the bug is in the focus detection. Chrome reports a web area instead of a text field, so we fall back to the card.",
  "Book a table for four at eight.",
  "Let's keep the stats simple: total words, words per minute, and a day streak.",
  "Ping Priya about the Figma file and ask if the dark mode tokens are final.",
];

function sampleHistory(): Entry[] {
  if (params.has("empty")) return [];
  const offsets = [4, 38, 95, 180, 60 * 24 + 30, 60 * 24 + 200, 60 * 24 * 2 + 10, 60 * 24 * 4, 60 * 24 * 4 + 90, 60 * 24 * 9];
  return offsets.map((m, i) => {
    const text = samples[i % samples.length];
    return {
      text,
      at_ms: now - m * minute,
      audio_seconds: text.split(" ").length / 2.6,
      took_ms: 700 + i * 40,
    };
  });
}

let status: Status = {
  phase: "idle",
  model_downloaded: !params.has("setup"),
  model_ready: !params.has("setup"),
  model_loading: false,
  history: sampleHistory(),
  version: "0.1.1",
  update: params.has("update") ? "0.1.2" : null,
  tally: sampleHistory().map(tallyOf),
  languages: ["en", "hi", "bn", "ta", "te", "kn", "ml", "gu", "pa", "or"],
  added_languages: params.has("empty") || params.has("setup") ? [] : ["mr"],
  vocabulary: "Utter, Figma, Priya, Tauri",
  accessibility: !params.has("setup"),
  microphone: params.has("setup") ? "not_asked" : "allowed",
  user_name: "Alex",
  shortcuts: DEFAULT_SHORTCUTS,
  fn_usage: params.has("setup") || params.has("fn") ? -1 : 0,
  replacements: [{ from: "kubernetis", to: "Kubernetes" }],
  mic_choice: "built-in",
  microphones: ["MacBook Air Microphone", "AirPods Pro"],
  duck: true,
  english_letters: false,
};

let stopRecording: ((v: null) => void) | undefined;

const listeners = new Map<string, Set<(payload: unknown) => void>>();

function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((fn) => fn(payload));
}

export function mockOn(event: string, handler: (payload: unknown) => void): () => void {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event)!.add(handler);
  return () => listeners.get(event)?.delete(handler);
}

export async function mockCall(command: string, args?: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case "get_status":
      return { ...status, history: [...status.history] };
    case "set_languages":
      status = { ...status, added_languages: args?.languages as string[] };
      return;
    case "set_vocabulary":
      status = { ...status, vocabulary: String(args?.vocabulary) };
      return;
    case "delete_entry":
      status = { ...status, history: status.history.filter((e) => e.at_ms !== args?.atMs) };
      return;
    case "clear_history":
      status = { ...status, history: [] };
      return;
    case "set_shortcuts":
      status = { ...status, shortcuts: args?.shortcuts as Status["shortcuts"] };
      return;
    case "record_shortcut":
      // Pretend the user pressed ⌃⌥Space after a moment; stop_recording ends it early.
      return new Promise((resolve) => {
        stopRecording?.(null);
        const timer = setTimeout(() => {
          stopRecording = undefined;
          resolve({ code: 49, mods: 0xc0000, label: "⌃⌥Space", typing: false, modifier: false });
        }, 1800);
        stopRecording = (v) => {
          clearTimeout(timer);
          stopRecording = undefined;
          resolve(v);
        };
      });
    case "stop_recording":
      stopRecording?.(null);
      return;
    case "open_keyboard_settings":
      status = { ...status, fn_usage: 0 };
      return;
    case "allow_microphone":
      status = { ...status, microphone: "allowed" };
      return;
    case "open_accessibility_settings":
      status = { ...status, accessibility: true };
      return;
    case "download_model": {
      const total = 1.4e9;
      for (let done = 0; done <= total; done += total / 40) {
        emit("download-progress", { downloaded: done, total });
        await new Promise((r) => setTimeout(r, 60));
      }
      status = { ...status, model_downloaded: true, model_ready: true };
      emit("model-ready", true);
      return;
    }
    case "set_replacements":
      status = { ...status, replacements: args?.replacements as Status["replacements"] };
      return;
    case "set_microphone":
      status = { ...status, mic_choice: String(args?.microphone) };
      return;
    case "set_duck":
      status = { ...status, duck: args?.on as boolean };
      return;
    case "install_update":
      return;
    case "send_feedback":
      return;
    case "copy_diagnostics":
      return 400;
    case "set_english_letters":
      status = { ...status, english_letters: args?.on as boolean };
      return;
  }
}

// Simulate a dictation every so often with ?live.
if (params.has("live")) {
  setInterval(() => {
    emit("phase", "recording");
    setTimeout(() => emit("phase", "transcribing"), 2200);
    setTimeout(() => {
      const entry = { text: samples[Math.floor(Math.random() * samples.length)], at_ms: Date.now(), audio_seconds: 4, took_ms: 800 };
      status = { ...status, history: [entry, ...status.history] };
      emit("transcript", entry);
      emit("phase", "idle");
    }, 3000);
  }, 9000);
}
