<p align="center">
  <img src="design/icon-1024.png" width="112" alt="">
</p>

<h1 align="center">Utter</h1>

<p align="center">
  <b>Free, private voice typing for the Mac, in English and 22 Indian languages.</b><br>
  Hold <kbd>fn</kbd>, talk, let go: your words appear wherever you're typing.
</p>

<p align="center">
  <a href="https://github.com/AshmikRagesh/Utter/releases/latest/download/Utter.dmg"><b>Download for Mac</b></a>
  &nbsp;·&nbsp;
  <a href="#install">How to install</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/AshmikRagesh/Utter/issues/new/choose">Report a bug or ask for a feature</a>
</p>

<p align="center">
  <a href="https://github.com/AshmikRagesh/Utter/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/AshmikRagesh/Utter?label=release&color=4c7dff"></a>
  <img alt="macOS 14+ on Apple silicon" src="https://img.shields.io/badge/macOS-14%2B%20·%20Apple%20silicon-222">
  <img alt="Works offline" src="https://img.shields.io/badge/works-offline-2ea44f">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-555"></a>
</p>

<p align="center">
  <img src="docs/demo.gif" width="820" alt="Utter in action: hold fn in Slack, talk, and the words are typed; then Hindi and Malayalam in WhatsApp">
</p>

<p align="center">
  <img src="docs/screens/window.png" width="820" alt="Utter's Home page: your dictations by day, words dictated, speaking pace, day streak and the last 7 days">
</p>

## Why Utter

- **Free, for everyone.** No account, no subscription, no word limit.
- **Private.** Speech is turned into text on your Mac. No audio or text is ever sent anywhere, and it
  works with Wi-Fi off.
- **Your languages, with no setup.** English, Hindi, Bengali, Tamil, Telugu, Kannada, Malayalam,
  Gujarati, Punjabi and Odia are recognised automatically. Add Marathi, Urdu or any other official
  Indian language in Settings.
- **Type the way you text.** Turn on *Write in English letters* and Indian languages come out in
  Roman script: *"Njan nale varam"*, *"Main tumhe baad mein call karta hoon"*.
- **Clean text.** Fillers and stutters go, corrections are followed ("Tuesday, no wait, Wednesday" →
  "Wednesday"), spoken lists become real lists.
- **Works in every app**: Slack, Gmail, WhatsApp, Notes, VS Code, your browser.

## How it looks

Utter lives in a black island under your Mac's notch. It shows you what's happening while you talk,
then gets out of the way.

**Listening.** Hold <kbd>fn</kbd> and talk. The island shows which app your words will go to, how long you've talked, and your voice.

<p align="center"><img src="docs/screens/island-listening.png" width="640" alt="The island while listening: the app icon, a timer and a voice wave"></p>

**Hands-free, with live text.** Double-tap <kbd>fn</kbd> and keep talking without holding anything. Your words appear as you say them.

<p align="center"><img src="docs/screens/island-live.png" width="640" alt="The island in hands-free mode with a lock, a timer and the words appearing live"></p>

**Writing.** Let go and your text is ready in a fraction of a second, cleaned up and formatted.

<p align="center"><img src="docs/screens/island-writing.png" width="640" alt="The island while writing the text"></p>

**Done.** Your words are typed at the cursor, in whatever app you're in.

<p align="center"><img src="docs/screens/island-done.png" width="640" alt="The island with a done mark"></p>

**No text field?** Nothing is lost. A card shows what you said, with **Copy** and **Dismiss** (<kbd>esc</kbd>).

<p align="center"><img src="docs/screens/island-card.png" width="640" alt="A card with your words and Copy and Dismiss buttons"></p>

**Copied.** One click and it's on your clipboard, ready to paste with <kbd>⌘V</kbd>.

<p align="center"><img src="docs/screens/island-copied.png" width="640" alt="The island saying Copied to clipboard, ⌘V"></p>

**Something's off?** Utter tells you plainly, like when the microphone is off, and how to fix it.

<p align="center"><img src="docs/screens/island-note.png" width="640" alt="The island telling you the microphone is off"></p>

## What people use it for

- **Replying to messages** in Slack, WhatsApp, Teams and email, faster than typing them.
- **Writing in your own language.** Talk in Hindi, Tamil, Malayalam or any of 22 Indian languages and
  get it in that script, or in English letters the way you'd text it.
- **Prompting AI tools.** Talk through a long, detailed prompt for ChatGPT, Claude or Cursor instead of
  typing a short one.
- **Notes and to-dos.** Get a thought down the moment you have it, in Notes, Notion or your task app.
- **Drafting documents.** Talk a first draft of a doc, a post or a report, and edit it after.
- **Typing when it's hard to type.** Sore wrists, a long day, or just thinking better out loud.

## Install

1. **[Download Utter.dmg](https://github.com/AshmikRagesh/Utter/releases/latest/download/Utter.dmg)**
   (20 MB), open it and drag Utter into **Applications**.
2. **Open Utter from Applications.** The first time, macOS stops it with *"Utter" Not Opened*. Click
   **Done**. This is expected: see the note below.
3. **Allow it once.** Open **System Settings → Privacy & Security**, scroll to the bottom and click
   **Open Anyway** next to *"Utter" was blocked*. Enter your Mac password, then click **Open Anyway**
   again. From now on Utter opens normally, updates included.
4. **Follow the setup on Home.** Utter downloads its speech models once (2.4 GB; you can start talking
   after the first 1.3 GB), then asks for the **Microphone** and **Accessibility** (so it can type
   for you and notice the fn key).

> [!NOTE]
> **Why macOS warns you.** Apple only skips that warning for apps whose maker pays for its developer
> program ($99 a year). Utter is free and made by one person, so it isn't registered. The warning
> doesn't mean anything is wrong with it: Utter's code is all here to read, and every release is
> built from it.
>
> **No Open Anyway button?** Open Utter once from Applications first, then look again. Or paste this
> in Terminal, which clears the "downloaded from the internet" flag:
> `xattr -dr com.apple.quarantine /Applications/Utter.app`

**Needs** a Mac with Apple silicon (M1 or later) and macOS 14 Sonoma or later. Intel Macs aren't
supported: the speech models would be too slow on them.

**Updates** install themselves: when there's a new version, Utter shows **Update** in its sidebar.
You can also use **Check for Updates…** in its menu bar menu.

## Using it

| Do this | What happens |
| --- | --- |
| Hold <kbd>fn</kbd>, talk, let go | Your words appear at the cursor. You see them live in an island under the notch as you talk. |
| Double-tap <kbd>fn</kbd> | Hands-free: keep talking without holding anything; tap <kbd>fn</kbd> again to finish. |
| <kbd>esc</kbd> while talking | Cancels. Nothing is typed. |
| No text field selected | A card shows what you said, with **Copy** and **Dismiss**. |

Every shortcut can be changed in **Settings → Shortcuts**. Utter lives in the menu bar; closing its
window keeps it running.

<p align="center">
  <img src="docs/settings.png" width="49%" alt="Settings: languages, English letters, microphone and shortcuts">
  <img src="docs/dictionary.png" width="49%" alt="Dictionary: words Utter should spell right, and corrections">
</p>

## Questions

<details>
<summary><b>Is it really free?</b></summary>

Yes. Everything runs on your own Mac, so there are no servers to pay for, and there's no paid tier.
The code is open source under the MIT license.
</details>

<details>
<summary><b>Why is the download 2.4 GB?</b></summary>

It's the AI models that turn speech into text: 630 MB for English, 650 MB for all 22 Indian
languages, 45 MB for English letters and 1.1 GB for smart formatting. They download once, on first
launch. You can start talking as soon as the speech models are in. Macs with Apple Intelligence turned
on use Apple's own model for formatting.
</details>

<details>
<summary><b>What does it send over the internet?</b></summary>

Nothing you say. It downloads its models once, and checks GitHub for new versions. See
[Privacy](#privacy).
</details>

<details>
<summary><b>macOS says Utter "can't be opened", "Not Opened" or is "damaged"</b></summary>

That's macOS being careful with apps outside Apple's paid developer program, not a problem with your
copy. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to the
note about Utter. If you don't see it, open Utter once from Applications first, then look again. If
it says "damaged", paste `xattr -dr com.apple.quarantine /Applications/Utter.app` in Terminal and
open it again.
</details>

<details>
<summary><b>Pressing fn opens the emoji picker</b></summary>

macOS uses fn for its own shortcut. Utter's setup shows this and links to **System Settings →
Keyboard → Press 🌐 key to**: set it to **Do Nothing**. Or pick another talk key in Utter's
Settings.
</details>

<details>
<summary><b>It typed the wrong language</b></summary>

Utter picks the language from how you sound, re-checking as you go. If your language isn't one of the
automatic ten, add it in **Settings → Languages**. If it still picks wrong, please
[report it](https://github.com/AshmikRagesh/Utter/issues/new/choose) with **Copy diagnostics** from
Settings → Help.
</details>

## Privacy

- Utter listens only while you hold the talk key (or in hands-free mode, until you finish).
- The recording is turned into text on your Mac and then thrown away. It's never saved or sent.
- Your dictation history, dictionary and settings stay in
  `~/Library/Application Support/app.utter.desktop` on your Mac. Delete them any time.
- Utter's only internet use is the one-time model download (from Hugging Face) and checking GitHub
  for updates.
- **Copy diagnostics** (Settings → Help) puts timings and settings on your clipboard, never what you
  said, and sends nothing itself.

## Feedback and bugs

Use **Send Feedback…** in Utter's menu bar menu (or Settings → Help): it opens a filled-in GitHub
issue. You can also [open an issue](https://github.com/AshmikRagesh/Utter/issues/new/choose)
directly. For a security problem, see [SECURITY.md](SECURITY.md).

## Build from source

Utter is built with [Tauri](https://tauri.app) (Rust + React). See
[docs/DEVELOPING.md](docs/DEVELOPING.md) for how it works, how to build it and how releases are made.
Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Stats in [Geist Mono](https://github.com/vercel/geist-font) (OFL). Smart formatting by [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT) with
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
