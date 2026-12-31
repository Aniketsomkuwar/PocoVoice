# What is new

## Unreleased

- `prompt.md`: a self-contained setup prompt for any AI agent, so it can install PocoVoice, pick and install a model, write the settings, verify them and launch the app through the CLI.
- Built-in status pill: while `Ctrl+Space` is held a black capsule with a red dot, a live blood-red wave and the word "Listening" appears at the bottom centre of the screen above the taskbar; on release it shows a spinner and "Transcribing…" before fading away. Disable with `--pill off` or `"pill": false`.

## 0.1.0

First release.

- Hold `Ctrl+Space` to record, release to transcribe and paste (push-to-talk is the default; `--mode toggle` gives press-to-start / press-to-stop).
- On-device transcription with Telegram's TinyASR (INT4 Zipformer, ~30–38 MB per language pack) through the TinyASR Rust library.
- Clipboard + `Ctrl+V` paste that restores the previous clipboard text; `--paste type` and `--paste off` as alternatives.
- Automatic spoken-language detection with `tinylid`, or a fixed language with `--lang`.
- Model catalog and installer: 38 official TinyASR packs plus `tinyasr.blood` from `mahimairaja/tinyasr.blood`.
- Switch the active model at runtime with `Ctrl+Alt+M`, without restarting.
- Offline WAV transcription (`--wav file.wav`) for testing.
- Configuration in `%APPDATA%\pocovoice\config.json`.
