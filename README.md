# PocoVoice

A small, Handy-style push-to-talk dictation app written in Rust and powered by
[Telegram's TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)
(INT4 Zipformer, ~30-38 MB per language pack, 75 languages, on-device).

Press a global hotkey, speak, press again (or release in hold mode). TinyASR
transcribes the recording on your machine and the text is pasted into whatever
window has focus — no cloud, no account.

Inspired by [cjpais/Handy](https://github.com/cjpais/handy) (same
shortcut → record → transcribe → clipboard-paste flow), but using TinyASR and a
console interface.

## Features

- Global hotkey recording (`Ctrl+Space` by default), toggle or hold-to-talk
- TinyASR full-context transcription with punctuation, capitals, word timings
  and automatic paragraph breaks (`tinypar`)
- Spoken language detection with `tinylid`; fixed language with `--lang`
- Clipboard + `Ctrl+V` paste that restores the previous clipboard text
  (or direct typing with `--paste type`, or print-only with `--paste off`)
- **Switch models at runtime** with a second hotkey (`Ctrl+Alt+M` by default)
- Built-in model catalog and downloader: 38 official TinyASR packs plus
  `tinyasr.blood` from [`mahimairaja/tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood)
- Offline WAV transcription (`--wav file.wav`) for testing
- Configuration persisted in a JSON file

## Requirements

- Rust (developed with 1.101, `stable-x86_64-pc-windows-gnu`)
- On Windows with the GNU toolchain: MinGW `dlltool.exe`/`gcc` on `PATH`
  (for this machine: `C:\Users\2001s\.cargo\mingw64\bin`; `scripts\setup.ps1`
  adds it automatically)
- `curl` (already present on Windows 10/11, macOS and most Linux systems)
- Internet access the first time you install a model

## Build and install models

```powershell
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

This builds `target\release\pocovoice.exe` and installs the two
en/es/it/pt models (`en-es-it-pt` and `tinyasr.blood`). Or manually:

```powershell
$env:PATH = "C:\Users\2001s\.cargo\bin;C:\Users\2001s\.cargo\mingw64\bin;$env:PATH"
cargo build --release
.\target\release\pocovoice.exe models install en-es-it-pt
.\target\release\pocovoice.exe models install tinyasr.blood
```

Models and shared support files are stored in:

```
%APPDATA%\pocovoice\models\        (Windows)
~/.config/pocovoice/models/        (Linux)
~/Library/Application Support/pocovoice/models/  (macOS)
```

Files: `<id>.tzf` (model), `silero_vad.onnx` (VAD), `tinylid.bin` (language
detection), `tinypar.tpar` (paragraph model).

## Usage

```powershell
# Start dictation (uses the default model from config, else the first installed)
.\target\release\pocovoice.exe

# Pick a model for this run
.\target\release\pocovoice.exe --model tinyasr.blood

# Hold Ctrl+Space to talk (default); press-to-start/press-to-stop instead:
.\target\release\pocovoice.exe --mode toggle

# Test with an audio file (prints transcript to stdout, diagnostics to stderr)
.\target\release\pocovoice.exe --wav recording.wav --model en-es-it-pt

# List loaded model languages / input microphones
.\target\release\pocovoice.exe --list-langs
.\target\release\pocovoice.exe --list-devices
```

While running:

| Key | Action |
| --- | --- |
| `Ctrl+Space` | Hold to talk, release to transcribe and paste (default); toggle with `--mode toggle` |
| `Ctrl+Alt+M` | Switch to the next installed model (no restart) |
| `Esc` | Cancel the current recording |
| `Ctrl+C` | Quit |

## Managing models

```powershell
pocovoice models list                    # catalog + installed status
pocovoice models install <ID> [--force]  # download model + shared files
pocovoice models use <ID>                # set default model for future runs
pocovoice models remove <ID>             # delete an installed model
```

Installed models can be cycled at runtime with `Ctrl+Alt+M`; the banner shows
which one is active (`[id]`).

### `tinyasr.blood`

[`mahimairaja/tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood)
is an Apple-Silicon Metal/Blood engine for TinyASR. Its Hugging Face repo ships
the same `en-es-it-pt.tzf.gz` model used by the official TinyASR pack (identical
SHA-256), plus `silero_vad.onnx` and a macOS-only `tinyasr-blood` binary.

`models install tinyasr.blood` downloads the model from the
`mahimairaja/tinyasr.blood` repo and saves it as `tinyasr.blood.tzf`; this app
runs it with the cross-platform TinyASR Rust library (no Metal needed).

### Other languages

All 38 official packs are in the catalog — run `models list` for the full table
(`hi-mr-ur` for Hindi/Marathi/Urdu, `en-ru-uk`, `fr-de`, `ja`, `zh`, ...).
For example:

```powershell
pocovoice models install hi-mr-ur
pocovoice models use hi-mr-ur
```

If a fixed `--lang` is not supported by the current model, the app falls back
to automatic detection among that model's languages (when `tinylid.bin` is
available).

### Custom models

Any TinyASR `.tzf` file (uncompressed, e.g. from
`TelegramMessenger/TinyASR` checkpoints or your own export) placed in the
models directory as `<name>.tzf` is discovered as an installed model `<name>`,
can be selected with `--model <name>` or included in the cycle hotkey, or pass
a path directly: `--model C:\path\to\model.tzf`.

To add a new downloadable catalog entry, add a `ModelEntry` to
`src/catalog.rs` (repo, file path, gzip flag).

## Options

| Option | Description |
| --- | --- |
| `--model <ID\|PATH>` | Installed model id or path to a `.tzf` file |
| `--models-dir <DIR>` | Models directory (default: `<config dir>/models`; env `TINYASR_MODELS_DIR`) |
| `--lang <CODE\|auto>` | Recognition language, default `auto` (tinylid detection) |
| `--hotkey <SPEC>` | Record shortcut, default `ctrl+space` (e.g. `alt+space`, `f9`) |
| `--cycle-hotkey <SPEC>` | Switch model shortcut, default `ctrl+alt+m` (`none` disables) |
| `--mode <hold\|toggle>` | Shortcut behaviour, default `hold` (push-to-talk) |
| `--paste <clipboard\|type\|off>` | Insert method, default `clipboard` |
| `--paste-delay-ms <MS>` | Delay before Ctrl+V, default `80` |
| `--no-restore-clipboard` | Keep the transcript on the clipboard instead of restoring the old text |
| `--beam <N>` | Beam width of full-context passes, default `4` (`1` = greedy) |
| `--threads <N>` | Worker threads, default `min(8, logical cores)` |
| `--vad <PATH>` | `silero_vad.onnx` override |
| `--tinylid <PATH>` | `tinylid.bin` override |
| `--para <PATH\|none>`, `--no-para` | Paragraph model override / disable |
| `--wav <FILE>` | Transcribe a WAV file and exit |
| `--list-langs`, `--list-devices` | Inspect loaded model / microphones |

## Configuration

`models use <ID>` writes `model` to `config.json`:

- Windows: `%APPDATA%\pocovoice\config.json`
- Linux: `~/.config/pocovoice/config.json`
- macOS: `~/Library/Application Support/pocovoice/config.json`

Editable fields: `model`, `lang`, `hotkey`, `cycle_hotkey`, `mode`, `beam`,
`threads`. Command-line flags override config values.

## Verified locally

Tested on the five Handy recordings in
`C:\Users\2001s\AppData\Roaming\com.pais.handy\recordings` with both
`en-es-it-pt` and `tinyasr.blood`: transcripts matched between the two models,
automatic language detection picked `en`, and decoding ran ~20-25x faster than
real time:

| Recording | Audio | Decode (`en-es-it-pt`) |
| --- | --- | --- |
| handy-1798661329.wav | 18.30 s | 0.69 s |
| handy-1798661414.wav | 34.50 s | 1.61 s |
| handy-1798661526.wav | 28.86 s | 1.51 s |
| handy-1798665882.wav | 65.82 s | 2.92 s |
| handy-1798666076.wav | 34.05 s | 1.71 s |

Interactive hotkey flow was smoke-tested: `Ctrl+Space` opens the default
microphone and records, `Esc` cancels, and `Ctrl+Alt+M` switched from
`tinyasr.blood` to `en-es-it-pt` without restarting.

## Project layout

```
src/main.rs      app loop, CLI/config merge, model switching, WAV mode
src/cli.rs       argument parsing and --help
src/catalog.rs   model catalog, curl download + gunzip installer
src/config.rs    config.json + directory resolution
src/engine.rs    safe TinyASR wrapper (load, tinylid detection, file decode)
src/ffi.rs       raw C ABI declarations (include/tinyasr.h, include/tinylid.h)
src/audio.rs     cpal microphone capture, resampler to 16 kHz, WAV reader
src/hotkey.rs    rdev global keyboard listener (record / cycle / cancel)
src/paste.rs     arboard clipboard + enigo Ctrl+V, or direct typing
scripts/setup.ps1  build + install default models
```

The TinyASR library is linked as a normal Cargo dependency:
`tinyasr = { git = "https://github.com/dkaraush/tinyasr", features = ["c-api"] }`.

## Limitations

- Console app only: no tray icon, settings window or overlay (Handy has a UI).
- One model is loaded at a time; switching reloads the next installed model
  (takes about a second for the ~33 MB packs).
- Hotkey presses are not swallowed, so `Ctrl+Space`/`Ctrl+Alt+M` also reach the
  focused application. Choose shortcuts that do not conflict there.
- Windows will not let a normal process paste into elevated (administrator)
  apps; run `pocovoice` as administrator in that case (same limitation as
  Handy).
- Clipboard paste restores the previous *text* clipboard content; previously
  copied images/files are not preserved. Use `--no-restore-clipboard` or
  `--paste type` if that matters.
- No live streaming preview; recording is transcribed after stopping (the
  TinyASR full-context second pass gives the best accuracy).

## Credits and licenses

- [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) and the
  [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) — Apache-2.0
- [mahimairaja/tinyasr.blood](https://huggingface.co/mahimairaja/tinyasr.blood) — Apache-2.0
- Silero VAD — MIT
- This app's source — MIT
