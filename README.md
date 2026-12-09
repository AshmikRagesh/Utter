# Utter

Free, private voice dictation for the Mac. Hold **fn**, speak, let go, and your
words appear wherever your cursor is. Speech recognition runs entirely on your
computer with [whisper.cpp](https://github.com/ggerganov/whisper.cpp), so
nothing you say leaves your machine.

## Using it

| Do this | What happens |
| --- | --- |
| Hold **fn**, speak, release | An island grows out of the notch and types your words out on one line as you say them (centered at first, then sliding left), then the finished text is pasted at the cursor |
| Double-tap **fn** | Hands-free: keep talking without holding anything (the timer gets a small lock), tap **fn** again to finish |
| **fn** with another key (fn + ←) | A normal shortcut; Utter stays out of the way |
| **Esc** while talking | Cancels, nothing is pasted |
| Scroll sideways on your words in the island | Reads back through what you've said so far |
| Click your words in the island | Stops and opens the dictation in Utter (also copied), instead of pasting |
| No text field selected | A card shows what you said, with **Copy** and **Dismiss** |

Every shortcut can be changed in Settings → Shortcuts: click one, then press the new key. Talk can
be a modifier on its own (fn, right ⌥, left ⌃…), a single key (B, F5) or a combination (⌃⌥Space).
Hands-free can get its own key (press to start, press again to finish) instead of the double-tap, and
Cancel can be any key or combination. Modifier keys are never swallowed, so their shortcuts keep
working. A talk key that types (B) is held back: pressed while typing (another key in the last
0.6 s) it's just a letter. macOS gives fn its own job ("Press 🌐 key to" in Keyboard settings); while
fn is a shortcut and that isn't "Do Nothing", the setup checklist and Settings say so and link there.

Utter lives in the menu bar. Closing its window keeps it running; quit from the
menu bar icon.

The Utter window has three pages:

- **Home**: everything you've dictated, grouped by day, searchable (⌘F), with copy and delete (undo
  for 5 seconds). On the right: words dictated, speaking pace, day streak and the last 7 days.
  Until setup is done, a checklist (model, microphone, Accessibility, freeing up fn) takes the place
  of the tip.
- **Dictionary**: names, brands and jargon Utter should spell right.
- **Settings**: language, smart formatting, shortcuts, permissions, the speech model, clearing history.

### Smart formatting

Optional, free and offline: a small language model on the Mac fixes what speech recognition can't.
It keeps only your corrections ("at 5, no, 6" → "at 6", "sorry, Tuesday is what I meant"), drops
fillers and stutters, turns "first… second… third…" into bullet points, drops words you spell out
letter by letter and fixes words misheard as one of your Dictionary words ("Atter" → "Utter"). Settings → Dictation → Smart formatting downloads the model once (2.5 GB), then it's an on/off
switch.

- It never answers or follows what you say: "can you explain photosynthesis" is written down, not
  explained. Every result is checked, and anything that isn't a faithful rewrite (an answer, a
  translation, a summary) is thrown away for the plain text.
- If the model is slow, missing or fails, you get the plain text. Formatting only ever adds to a
  dictation, never loses it.
- Dictations of four sentences or more are split into paragraphs, one per point, with a blank line
  between them.
- Short dictations go to the model only when there's something to fix: a correction word (no, sorry,
  actually, scratch that…), a numbered list, a filler, a stutter, a spelled-out word or a long
  sentence without punctuation. Everything else pastes straight away; Whisper already punctuates
  fluent speech well.
- The model starts loading the moment you press the talk key and reads its instructions while you
  talk, so it adds about 0.3–1.3 s when it runs (on an M5; n-gram speculative decoding copies runs of
  words from the dictation instead of generating them). It quits after 15 idle minutes to give back
  its memory (about 3 GB).

### Long dictations

Utter transcribes while you talk (`live.rs`). Every half second it looks at the audio not yet
written down: at each pause (0.6 s of silence after at least 2 s of speech, or the best gap after
20 s without one) everything up to the pause is transcribed for good, and in between the unfinished
part is transcribed as a preview. The island shows both as you speak. Each piece is transcribed with
the text before it as context.

With smart formatting on, finished paragraphs are formatted while you're still talking
(`formatter::Rolling`). When you stop, only the last few seconds of audio and the last paragraph are
left, so a one-minute dictation is ready about as fast as a short one.

### Languages

Choose the languages you speak (setup, or Settings → Languages). With several, Whisper tells which
one each piece of a dictation is in and picks among yours; with none, any language.

Whisper barely knows most Indian languages, so all 22 official ones have a **language pack**.
Twelve have their own: AI4Bharat's
IndicConformer (120M parameters, one per language, about 470 MB, downloaded when you add the
language, runs on the CPU through ONNX Runtime). On 25 FLEURS test recordings per language:

| Language  | Characters wrong, pack | Whisper large-v3-turbo |
|-----------|------------------------|------------------------|
| Malayalam | 7%                     | 95%                    |
| Kannada   | 4%                     | 55%                    |
| Tamil     | 13%                    | 30%                    |
| Hindi     | 4%                     | 10%                    |
| Nepali    | 7% (shared pack)       | 26%                    |

Own packs: Assamese, Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Odia, Punjabi, Tamil,
Telugu, Urdu. Bodo, Dogri, Konkani, Kashmiri, Maithili, Manipuri, Nepali, Sanskrit, Santali and
Sindhi share one download (about 680 MB): AI4Bharat's 600M multilingual IndicConformer, int8.
Sindhi comes out in Devanagari, as the model was trained.

With several languages chosen, every pack you have transcribes the piece and the surest wins
(Whisper only claims English, or a non-pack language, when it's 80%+ sure). On FLEURS this picks
right for Malayalam, Hindi and Nepali together, and for English, Chinese, Hindi and Malayalam (`indic.rs`,
`transcribe.rs`).

### English: Parakeet

Settings → Speech model → **Parakeet for English** (a one-time 660 MB download): NVIDIA's Parakeet
TDT 0.6B v2 writes your English instead of Whisper. On 25 FLEURS English recordings it gets 4.8% of
words wrong against Whisper's 5.5%, at about a quarter of a second a clip on the CPU. It writes
numbers as words, and doesn't read your word list (use Corrections) (`parakeet.rs`).

### Dictionary, microphone, volume

- **Corrections** (Dictionary): "when Utter writes X, write Y", whole words, any script.
- **Microphone** (Settings): the built-in mic by default; Bluetooth headphones drop to call
  quality while their mic is on.
- **Lower other sound while you talk** (Settings): music fades to 20% while Utter listens.

### Only what you said

Before Whisper runs, Silero voice detection (`vad.rs`, 885 KB, shipped in the app) checks the
recording for speech. Pressing the key and saying nothing, background noise, typing or music give
nothing at all, rather than Whisper making up "Thank you." or "Here's what I think." from the noise.
When there is speech, the silence around it is cut off before Whisper reads it.

⌘1, ⌘2 and ⌘3 switch pages. Dictations and settings are saved in
`~/Library/Application Support/app.utter.desktop/` (`history.json`, `settings.json`) and never
leave the Mac.

## How it works

```
talk key (Swift CGEventTap) ─▶ mic opens (Rust, cpal) ─▶ Whisper on the GPU (Rust, whisper-rs/Metal)
        │                                                        │
        └─ notch island UI (SwiftUI) ◀── level / text / problem ─┘──▶ cleanup ─▶ smart formatting (optional)
                                                                                      │
                                                                    paste (clipboard + ⌘V, restored after) ◀─┘
```

- **Rust (`src-tauri/src/`)**: `audio.rs` mic capture (open only while dictating), `transcribe.rs`
  Whisper large-v3-turbo (5-bit, 574 MB; about 0.8–1.2 s for a sentence on Apple silicon),
  `live.rs` transcription while you talk, `vad.rs` voice detection, `cleanup.rs` removes "um"/"uh", sound tags and silence hallucinations,
  `formatter.rs` smart formatting
  (runs llama.cpp's `llama-server` on 127.0.0.1 with Qwen3 4B Instruct and checks its answers),
  `model.rs` downloads the models,
  `notch.rs` is the bridge to Swift, `log.rs` the diagnostic log.
- **Swift (`src-tauri/notchkit/`)**: compiled by `build.rs` with `swiftc` into a static library.
  `KeyTap.swift` hold / double-tap / hands-free / cancel keys and recording new shortcuts,
  `Shortcut.swift` the shortcut type and key names, `Controller.swift` state machine, all user-facing wording and
  the island's exact size per state, `IslandView.swift` the SwiftUI island, `IslandPanel.swift` the
  window over the notch, `System.swift` focus detection, smart spacing, paste and sounds,
  `Bridge.swift` the C functions Rust calls.
- **Window (`src/`)**: React. `App.tsx` the sidebar, status and page switching, `Home.tsx`,
  `Dictionary.tsx`, `Settings.tsx` the pages, `model.ts` types, wording helpers and stats,
  `api.ts` the bridge to Rust, `mock.ts` sample data for designing in a browser.
- **Saving (`src-tauri/src/store.rs`)**: history and settings as JSON, written atomically.

The models download once into `~/Library/Application Support/app.utter.desktop/models/`.

Smart formatting runs in its own process because llama.cpp and whisper.cpp each bundle a copy of
ggml, which can't be linked into one binary. `llama-server` is built from source by
`scripts/build-llama-server.sh` (llama.cpp tag pinned in the script, Metal shaders built in, only
system libraries) into `src-tauri/binaries/`, and Tauri copies it into the app (`externalBin`).

## Develop

Needs Rust (`brew install rustup && rustup default stable`), Node.js, cmake and the Xcode command-line tools.

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
export SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk   # see note below
npm install
./scripts/build-llama-server.sh      # once (about a minute): the smart formatting engine
npm run tauri build -- --bundles app
osascript -e 'quit app "Utter"'; rm -rf /Applications/Utter.app
ditto src-tauri/target/release/bundle/macos/Utter.app /Applications/Utter.app && open /Applications/Utter.app
```

Other checks:

```bash
cd src-tauri && cargo test --release --lib     # cleanup rules and formatter checks
tail -f ~/Library/Logs/Utter/utter.log         # what happened, with timings (never what was said)
```

Design the window in a browser with sample data (no Rust needed): `npx vite`, then open
http://localhost:1420. Add `?setup` for the setup checklist, `?empty` for a new user, `?live` for a
fake dictation every 9 seconds.

Design the island without talking: show one state for 20 seconds with fake mic levels, and no mic,
keyboard or paste side effects.

```bash
defaults write app.utter.desktop utter.preview card   # listening | live | writing | done | card | note | copied
open /Applications/Utter.app
defaults delete app.utter.desktop utter.preview         # back to normal
```

Run real dictations through the whole app from audio files, without a mic or a key: each file is
played as a hands-free dictation a few seconds after launch, transcribed live, formatted and pasted
into whatever has focus, and `utter.log` gets the timings.

```bash
defaults write app.utter.desktop utter.testaudio /tmp/a.wav,/tmp/b.wav
open /Applications/Utter.app
defaults delete app.utter.desktop utter.testaudio      # back to the mic (takes effect on relaunch)
```

Headless check of the speech pipeline (no mic or hotkey):

```bash
say -o /tmp/t.aiff "Um, hello there, this is a test."
afconvert -f WAVE -d LEI16@48000 /tmp/t.aiff /tmp/t.wav
cd src-tauri && cargo run --release --example transcribe -- \
  ~/Library/Application\ Support/app.utter.desktop/models/ggml-large-v3-turbo-q5_0.bin /tmp/t.wav en
```

Languages: pass codes as the last argument (`ml`, or `en,ml` to let it detect), and
`UTTER_PACKS="$M/indic"` to use downloaded language packs.

Add smart formatting to that check (several .wav files can be given at once):

```bash
M=~/Library/Application\ Support/app.utter.desktop/models
UTTER_VAD_MODEL=$PWD/resources/ggml-silero-v6.2.0.bin \
UTTER_LLAMA_SERVER=$PWD/binaries/llama-server-aarch64-apple-darwin \
UTTER_FORMAT_MODEL="$M/Qwen3-4B-Instruct-2507-Q4_K_M.gguf" \
  cargo run --release --example transcribe -- "$M/ggml-large-v3-turbo-q5_0.bin" /tmp/t.wav en
```

### App icon

`design/icon.swift` draws Utter's mark (an opening quote: two solid drops, one white and one pale
blue, for words about to be said) on a cobalt tile with a gradient rim, a soft inner bevel and a
drop shadow. It's drawn in Core Graphics and writes all three uses of it from
one drawing: the app icon, the window logo (`src/assets/logo.png`) and the menu bar mark
(`src-tauri/icons/tray.png`, a template image).
The icon follows Apple's macOS template: 1024 px canvas, 824 px square with smoothed corners, 100 px
margin, shadow inside the canvas. macOS 26 shrinks icons that don't fill that shape onto a gray tile.
The mark keeps to the tile's centre and uses no thin lines, so it still reads at 16 px.
Other colors are in `design/alternates/`. To change it:

```bash
swiftc design/icon.swift -o /tmp/utter-icon && mkdir -p /tmp/utter-out   # if swiftc rejects the SDK, add -sdk with an older one from /Library/Developer/CommandLineTools/SDKs
/tmp/utter-icon /tmp/utter-out quote cobalt icon.png     # marks: quote, cursor, fold, tick; palettes: cobalt, white, night; add "plain" for no rim
cp /tmp/utter-out/icon.png design/icon-1024.png && cp /tmp/utter-out/logo.png src/assets/logo.png
cp /tmp/utter-out/tray.png src-tauri/icons/tray.png
npx tauri icon design/icon-1024.png && rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/64x64.png
```

### Build notes

- **`tapi error: malformed file ... MacOSX27.0.sdk`** when linking: the command-line tools default to a
  beta SDK. Set `SDKROOT` to the stable 26.5 SDK as above.
- **SwiftPM crashes** in these command-line tools, which is why `build.rs` calls `swiftc` directly.
- **Signing**: builds are signed with a local self-signed certificate, "Utter Local Signing" (in the
  login keychain), so macOS keeps the Microphone and Accessibility permissions across rebuilds. Ad-hoc
  signing would make macOS forget them after every build.
- **Hardened runtime**: signed builds run with it, which silences the microphone (no prompt, just zeros)
  unless `Entitlements.plist` declares `com.apple.security.device.audio-input`. Keep that file.
- **Quitting**: the Whisper model must be freed before exit (`RunEvent::Exit`), or the Metal backend aborts.
- **Minimum macOS 14** (`minimumSystemVersion` in `tauri.conf.json`). Without it Tauri targets 10.13 and
  whisper.cpp fails to compile on a clean build. With it, whisper.cpp's Metal code needs clang's runtime
  library (`___isPlatformVersionAtLeast`), which `build.rs` links explicitly.
- **Island buttons are drawn by hand** (`PillButton`): system buttons render dimmed because the island's
  window never becomes active.

## Permissions (macOS)

- **Microphone**: asked at first launch. The settings window and the island explain how to turn it on if
  it's off.
- **Accessibility**: needed for the talk key and pasting. The settings window has a button that opens the
  right page in System Settings.

## Next steps

- Check the island on screen and tune motion and sizes by eye.
- Verify that pasting into Electron and Chrome apps (Slack, VS Code, Claude) goes straight in, rather
  than showing the card.
- Menu-bar-only app (no Dock icon), launch at login, a sounds on/off setting.
- First dictation after launch: the mic takes about 0.4 s to open the first time, so the first word can
  be clipped.
- Windows support (`paste.rs` holds the old cross-platform paste code).

## Credits

Speech recognition by [whisper.cpp](https://github.com/ggerganov/whisper.cpp) (MIT) using
OpenAI's [Whisper](https://github.com/openai/whisper) models (MIT). Smart formatting by
[llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT) with
[Qwen3 4B Instruct 2507](https://huggingface.co/Qwen/Qwen3-4B-Instruct-2507) (Apache 2.0). Voice
detection by [Silero VAD](https://github.com/snakers4/silero-vad) (MIT), whisper.cpp's conversion.
Language packs: [AI4Bharat IndicConformer](https://github.com/AI4Bharat/IndicConformerASR) (MIT),
ONNX exports by [sulabhkatiyar](https://huggingface.co/sulabhkatiyar/indicconformer-120m-onnx)
(CC-BY-4.0), the 600M model's int8 copy by
[yashwork-byte](https://huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx) (MIT), run with
[ONNX Runtime](https://onnxruntime.ai) (MIT) through `ort`. English by NVIDIA
[Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) (CC-BY-4.0), ONNX export by
[istupakov](https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx).
