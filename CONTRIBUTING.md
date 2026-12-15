# Contributing to Utter

Thanks for helping! Utter is free and open source (MIT).

## Reporting bugs and asking for features

Use **Send Feedback…** in Utter's menu bar menu, or
[open an issue](https://github.com/AshmikRagesh/Utter/issues/new/choose). For bugs, please include
**Copy diagnostics** from Settings → Help: it has timings and settings, never what you said.

The most useful reports for speech problems say which language you spoke, what you said, and what
Utter typed.

## Code

1. Read [docs/DEVELOPING.md](docs/DEVELOPING.md) to set up the build (macOS on Apple silicon).
2. Keep changes small and focused, one thing per pull request.
3. Run the tests before opening a pull request:

   ```bash
   cd src-tauri && cargo test --release --lib
   npx tsc --noEmit
   ```

4. For anything you can see, include a before and after screenshot.

Utter's promises are free, private and offline. Changes that send audio or text off the Mac, add
accounts or add tracking won't be merged.
