# Utter

Free, private voice dictation for the Mac, in English and 22 Indian languages.
Hold **fn**, speak, let go, and your words appear wherever your cursor is.
Speech recognition runs entirely on your Mac, so nothing you say leaves it.

## Install

1. Download **Utter.dmg** from the [latest release](https://github.com/AshmikRagesh/Utter/releases/latest)
   and drag Utter into Applications.
2. Open it. macOS says it's from an unidentified developer, because Utter is free and not registered
   with Apple: open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.
   You only do this once.
3. Utter downloads its models once (2.4 GB; you can talk after the first 1.3 GB), then asks for the
   microphone and Accessibility.

Needs a Mac with Apple silicon (M1 or later) and macOS 14 or later. Found a bug or want a feature?
Use **Send Feedback…** in Utter's menu bar menu, or [open an issue](https://github.com/AshmikRagesh/Utter/issues).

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
- **Settings**: languages, microphone, shortcuts, permissions, clearing history.

### Smart formatting

Always on, free and offline: a small language model on the Mac fixes what speech recognition can't.
It keeps only your corrections ("at 5, no, 6" → "at 6", "sorry, Tuesday is what I meant"), drops
fillers and stutters, turns "first… second… third…" into bullet points, drops words you spell out
letter by letter and fixes words misheard as one of your Dictionary words ("Atter" → "Utter").
With Apple Intelligence on (macOS 26), Apple's on-device model does it, with nothing to download.
Otherwise Qwen3 1.7B (1.1 GB, downloaded with the speech models): against Qwen3 4B it kept
corrections, lists and questions as well at 2–4 times the speed, though it splits paragraphs less.

- It never answers or follows what you say: "can you explain photosynthesis" is written down, not
  explained. Every result is checked, and anything that isn't a faithful rewrite (an answer, a
  translation, a summary) is thrown away for the plain text.
- If the model is slow, missing or fails, you get the plain text. Formatting only ever adds to a
  dictation, never loses it.
- Dictations of four sentences or more are split into paragraphs, one per point, with a blank line
  between them.
- Short dictations go to the model only when there's something to fix: a correction word (no, sorry,
  actually, scratch that…), a numbered list, a filler, a stutter, a spelled-out word or a long
  sentence without punctuation. Everything else pastes straight away.
- The model starts loading the moment you press the talk key and reads its instructions while you
  talk, and is given at most 1.2 s after you stop (n-gram speculative decoding copies runs of
  words from the dictation instead of generating them). It quits after 15 idle minutes to give back
  its memory (about 1.5 GB).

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

English and all 22 official Indian languages are built in: no language downloads, no choices.
On first launch Utter downloads its models once (about 1.35 GB, plus 1.1 GB for smart formatting
without Apple Intelligence) behind one progress bar; after that it's fully offline. Models from
earlier versions (Whisper, per-language packs, Qwen3 4B) are deleted, about 4.5 GB.

- **English**: NVIDIA's Parakeet TDT 0.6B v2 (`parakeet.rs`). On 25 FLEURS recordings it gets 4.8%
  of words wrong (Whisper large-v3-turbo: 5.5%). It writes numbers as words and doesn't read your
  word list (use Corrections).
- **The 22 Indian languages**: AI4Bharat's 600M multilingual IndicConformer, int8, one 680 MB model
  for all of them (`indic.rs`). Characters wrong on FLEURS: Malayalam 7.3%, Kannada 4.5%, Hindi 4.3%,
  Tamil 13.5%, Odia 13.5%, Nepali 6.7% (Whisper: 95%, 55%, 10%, 30%, –, 26%). Sindhi comes out in
  Devanagari, as the model was trained.

Add the languages you speak in Settings (English by default). With several, each model writes the
piece down and the surest wins: a model hearing its own language is far surer than one hearing
another. On 225 FLEURS pieces of 6 s (English, Malayalam, Hindi, Nepali, Tamil) it picked right 224
times. Only the models your languages need are loaded (`transcribe.rs`). Short bits of Indian English
can sound surer to the Indian model (it writes them in Hindi or Malayalam letters), so an Indian
language must beat English by 0.15, and each committed piece is checked again (no lock-in).

- **English letters** (Settings, off by default): Indian languages typed the way people text them,
  ഞാൻ നാളെ വരാം → "Njan nale varam" (`xlit.rs`). AI4Bharat's IndicXlit, 46 MB, read straight from
  CTranslate2's model.bin and run with Accelerate, about a millisecond a word. A table of everyday
  words and casual-spelling rules fix its formal spellings ("kyaa" → "kya", कल "cull" → "kal"), and
  English words said in Indian speech keep their English spelling ("meeting", "school").

Both run on the CPU through ONNX Runtime: a 10 s piece takes about 0.2–0.4 s on an M-series Mac,
and Utter uses about 1.7 GB of memory with both loaded.

### Dictionary, microphone, volume

- **Corrections** (Dictionary): "when Utter writes X, write Y", whole words, any script.
- **Microphone** (Settings): the built-in mic by default; Bluetooth headphones drop to call
  quality while their mic is on.
- **Lower other sound while you talk** (Settings): music fades to 20% while Utter listens.

### Only what you said

Before transcribing, Silero voice detection (`vad.rs`, 885 KB, shipped in the app) checks the
recording for speech. Pressing the key and saying nothing, background noise, typing or music give
nothing at all, rather than the model making something up from the noise. When there is speech,
the silence around it is cut off first.

⌘1, ⌘2 and ⌘3 switch pages. Dictations and settings are saved in
`~/Library/Application Support/app.utter.desktop/` (`history.json`, `settings.json`) and never
leave the Mac.

## How it works

```
talk key (Swift CGEventTap) ─▶ mic opens (Rust, cpal) ─▶ Parakeet / IndicConformer (Rust, ONNX Runtime)
        │                                                        │
        └─ notch island UI (SwiftUI) ◀── level / text / problem ─┘──▶ cleanup ─▶ smart formatting
                                                                                      │
                                                                    paste (clipboard + ⌘V, restored after) ◀─┘
```

- **Rust (`src-tauri/src/`)**: `audio.rs` mic capture (open only while dictating), `transcribe.rs`
  picks the language and the model, `parakeet.rs` English, `indic.rs` the 22 Indian languages,
  `live.rs` transcription while you talk, `vad.rs` voice detection, `cleanup.rs` removes "um"/"uh", sound tags and silence hallucinations,
  `formatter.rs` smart formatting
  (Apple's on-device model, or llama.cpp's `llama-server` on 127.0.0.1 with Qwen3 1.7B; checks its answers),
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

Smart formatting runs in its own process because llama.cpp and whisper.cpp (still used for voice
detection) each bundle a copy of ggml, which can't be linked into one binary. `llama-server` is built from source by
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
  ~/Library/Application\ Support/app.utter.desktop/models /tmp/t.wav en
```

Languages: pass codes as the last argument (`ml`, or `en,ml` to let it pick).

Add smart formatting to that check (several .wav files can be given at once):

```bash
M=~/Library/Application\ Support/app.utter.desktop/models
UTTER_VAD_MODEL=$PWD/resources/ggml-silero-v6.2.0.bin \
UTTER_LLAMA_SERVER=$PWD/binaries/llama-server-aarch64-apple-darwin \
UTTER_FORMAT_MODEL="$M/Qwen3-1.7B-Q4_K_M.gguf" \
  cargo run --release --example transcribe -- "$M" /tmp/t.wav en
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
- **Quitting**: the speech models are freed before exit (`RunEvent::Exit`).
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

Smart formatting by [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT) with
[Qwen3 1.7B](https://huggingface.co/Qwen/Qwen3-1.7B) (Apache 2.0), or Apple's on-device model. Voice
detection by [Silero VAD](https://github.com/snakers4/silero-vad) (MIT), via
[whisper.cpp](https://github.com/ggerganov/whisper.cpp) (MIT).
Indian languages: [AI4Bharat IndicConformer](https://github.com/AI4Bharat/IndicConformerASR) (MIT),
the 600M model's int8 copy by
[yashwork-byte](https://huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx) (MIT), run with
[ONNX Runtime](https://onnxruntime.ai) (MIT) through `ort`. English by NVIDIA
[Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) (CC-BY-4.0), ONNX export by
[istupakov](https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx). English letters:
[AI4Bharat IndicXlit](https://github.com/AI4Bharat/IndicXlit) (MIT), CTranslate2 copy by
[Singla0009](https://huggingface.co/Singla0009/all-indic-transliteration) (MIT).

## License

Utter's code is [MIT](LICENSE). The models it downloads keep their own licenses, listed above.
