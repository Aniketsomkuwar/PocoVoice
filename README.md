[<img src="docs/images/banner.svg?v=2" alt="PocoVoice — hold Ctrl+Space, speak, and the words appear where you type" width="100%">](docs/images/banner.svg?v=2)

# PocoVoice

<img src="docs/images/windows.svg?v=2" alt="Windows" width="16" height="16" align="top"> **Push-to-talk dictation for Windows**, written in Rust and powered by [Telegram's TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). Hold a key, speak, let go — and the words appear in whatever window has focus. Everything runs on your computer: no cloud, no account.

[Download](https://github.com/Aniketsomkuwar/PocoVoice/releases/latest) · [What is new](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

[<img src="docs/images/terminal.svg?v=2" alt="PocoVoice running in a console window" width="100%">](docs/images/terminal.svg?v=2)

PocoVoice takes the place of the keyboard for a spoken sentence. It is one small native program: a console window, a global hotkey, your microphone, and TinyASR — an INT4 Zipformer that runs on the processor and fits in about 30–38 MB per language pack. No browser engine, no background service, no account.

Inspired by [cjpais/Handy](https://github.com/cjpais/handy) (the same shortcut → record → transcribe → clipboard-paste flow), with TinyASR under the hood and a console interface.

## What it does

**Hold and speak.** Hold `Ctrl+Space` and talk; let go and PocoVoice stops the microphone, transcribes in a fraction of a second and pastes the text into the focused window. `--mode toggle` switches to press-to-start / press-to-stop. `Esc` throws the current recording away.

**See that it is listening.** While the key is held, a small black pill pops up at the bottom centre of the screen, just above the taskbar: a red dot, the word **Listening** and a live blood-red wave that moves with your voice. When you let go it turns into a spinner and **Transcribing…**, then disappears. It never takes focus and clicks pass straight through it. Turn it off with `--pill off` or `"pill": false` in `config.json`.

<img src="docs/images/pill.png" alt="PocoVoice status pill: a black capsule with a red dot, the word Listening and a red five-bar audio wave" width="420">

**It types where you are.** The transcript is put on the clipboard and pasted with `Ctrl+V`, then the previous clipboard text is restored. Prefer typing the characters directly? `--paste type`. Want the transcript only printed? `--paste off`.

**Small, local models.** The built-in catalog knows all 38 official TinyASR packs plus [`tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood). `models install <ID>` fetches a pack and its shared VAD, language-detection and paragraph files. Press `Ctrl+Alt+M` while running to switch to the next installed model without restarting.

**Punctuation and paragraphs.** TinyASR's full-context pass adds capitals, punctuation and word timings. When `tinypar.tpar` is present, long dictation is split into paragraphs. Fixed language with `--lang en`, or let `tinylid` detect the spoken language — the `en-es-it-pt` pack covers English, Spanish, Italian and Portuguese.

**Test without a microphone.** `--wav recording.wav` transcribes an audio file, prints the transcript to stdout and the diagnostics (`model`, `audio`, `decode`, `lang`) to stderr.

**The keyboard**

| Keys | |
| --- | --- |
| `Ctrl+Space`, held | record while held; release to transcribe and paste (default) |
| `Ctrl+Space`, pressed | in `--mode toggle`: first press starts, second press stops |
| `Ctrl+Alt+M` | load the next installed model without restarting |
| `Esc` | cancel the current recording |
| `Ctrl+C` | quit |

The hotkey, mode, paste method, beam width, threads and language can also be set in `config.json` and overridden per run on the command line.

## Getting it

PocoVoice is for **Windows 10 and 11 (x64)**. It is developed and tested there; the code is not tested on other systems.

Grab `pocovoice.exe` from the [latest release](https://github.com/Aniketsomkuwar/PocoVoice/releases/latest), then install a model and run it:

```powershell
pocovoice.exe models install en-es-it-pt
pocovoice.exe
```

The first launch with a model prints its languages and waits for `Ctrl+Space`. Models and shared files live in `%APPDATA%\pocovoice\models`; settings in `%APPDATA%\pocovoice\config.json`.

**Or let an AI agent set it up for you.** Hand [`prompt.md`](prompt.md) to any AI agent that can run PowerShell on your PC. It asks a few questions (what you dictate, shortcut, hold or toggle, paste method, overlay), then installs PocoVoice if needed, installs the right model, writes `config.json`, verifies everything with `--list-langs` / `--list-devices` / `--wav`, and launches the app — all through the CLI.

**Build it yourself.** Get [Rust](https://rustup.rs), then:

```powershell
git clone https://github.com/Aniketsomkuwar/PocoVoice.git
cd PocoVoice
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

The script builds `target\release\pocovoice.exe` and installs the default `en-es-it-pt` and `tinyasr.blood` models. With the GNU toolchain (`stable-x86_64-pc-windows-gnu`), MinGW's `gcc` and `dlltool` must be on `PATH`; the script adds `%USERPROFILE%\.cargo\mingw64\bin` when it exists. `curl` (bundled with Windows) downloads the models from Hugging Face.

## Managing models

```powershell
pocovoice models list                    # catalog and what is installed
pocovoice models install <ID> [--force]  # download a model plus shared files
pocovoice models use <ID>                # set the default model for future runs
pocovoice models remove <ID>             # delete an installed model
```

```powershell
pocovoice models install hi-mr-ur        # Hindi / Marathi / Urdu
pocovoice models install en-ru-uk        # English / Russian / Ukrainian
pocovoice --model tinyasr.blood          # override the model for one run
pocovoice --list-langs                   # languages of the loaded model
pocovoice --list-devices                 # input microphones
```

`tinyasr.blood` comes from [`mahimairaja/tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood): its Hugging Face repo ships the same `en-es-it-pt.tzf.gz` as the official pack, plus `silero_vad.onnx` and a macOS-only binary. PocoVoice downloads the model from that repo and runs it through the cross-platform TinyASR Rust library.

Any uncompressed `.tzf` placed in the models folder as `<name>.tzf` shows up as a custom model `<name>` and can be selected with `--model <name>`, or pass a path directly: `--model C:\path\to\model.tzf`.

## What it costs

| | |
| --- | --- |
| Program file | 2 MB, one `.exe` |
| Model pack | 30–38 MB (INT4 Zipformer), one loaded at a time |
| Decoding | ~20–25× faster than real time on the recordings tested below |
| Network | only while installing a model |

Measured on the five Handy recordings of the author's voice, on a desktop CPU, with `en-es-it-pt` (auto language detection picked `en` each time; `tinyasr.blood` gave identical transcripts):

| Recording | Audio | Decode (`en-es-it-pt`) |
| --- | --- | --- |
| handy-1798661329.wav | 18.30 s | 0.69 s |
| handy-1798661414.wav | 34.50 s | 1.61 s |
| handy-1798661526.wav | 28.86 s | 1.51 s |
| handy-1798665882.wav | 65.82 s | 2.92 s |
| handy-1798666076.wav | 34.05 s | 1.71 s |

## Privacy

There is no telemetry and no account.

- **Audio stays in memory.** Recordings are kept in RAM until transcribed and are never written to disk by PocoVoice. Nothing about what you say is sent anywhere.
- **The network is only for models.** PocoVoice talks to Hugging Face only when you run `models install` to download a pack. After that it runs offline.
- **Your clipboard is restored.** To paste, the transcript is briefly put on the clipboard and pasted with `Ctrl+V`; the previous clipboard text is put back. Previously copied images or files are not preserved — use `--paste type` or `--no-restore-clipboard` if that matters.
- **Your files.** Models live in `%APPDATA%\pocovoice\models` and settings in `%APPDATA%\pocovoice\config.json`. Nothing else is written.

## Known limits

- **Windows only.** PocoVoice is built and tested on Windows 10/11 x64; other systems are unsupported.
- Console app only: no tray icon or settings window. The short-lived status pill is the only thing it draws on screen.
- One model is loaded at a time; switching reloads the next installed model (about a second for a ~33 MB pack).
- Hotkey presses are not swallowed, so `Ctrl+Space` and `Ctrl+Alt+M` also reach the focused application. Choose shortcuts that do not conflict there.
- Windows does not let a normal process paste into an elevated (administrator) app; run PocoVoice as administrator in that case.
- No live streaming preview: recording is transcribed after you release the key (the TinyASR full-context pass gives the best accuracy).

## The code

| | |
| --- | --- |
| [`src/main.rs`](src/main.rs) | app loop, config merge, model switching, WAV mode, paste dispatch |
| [`src/cli.rs`](src/cli.rs) | argument parsing and `--help` |
| [`src/catalog.rs`](src/catalog.rs) | model catalog, `curl` download and gunzip installer |
| [`src/config.rs`](src/config.rs) | `config.json` and directory resolution |
| [`src/engine.rs`](src/engine.rs) | safe TinyASR wrapper: load, `tinylid` detection, decode |
| [`src/ffi.rs`](src/ffi.rs) | raw C ABI declarations (`include/tinyasr.h`, `include/tinylid.h`) |
| [`src/audio.rs`](src/audio.rs) | `cpal` microphone capture, resampler to 16 kHz, WAV reader |
| [`src/hotkey.rs`](src/hotkey.rs) | `rdev` global keyboard listener (record / cycle / cancel) |
| [`src/paste.rs`](src/paste.rs) | `arboard` clipboard, `enigo` `Ctrl+V`, or direct typing |
| [`src/pill.rs`](src/pill.rs) | built-in status pill: layered Win32 window, live wave, "Listening" / "Transcribing…" |
| [`scripts/setup.ps1`](scripts/setup.ps1) | build and install the default models |

The TinyASR library is linked as a normal Cargo dependency: `tinyasr = { git = "https://github.com/dkaraush/tinyasr", features = ["c-api"] }`.

## Options

| Option | Description |
| --- | --- |
| `--model <ID\|PATH>` | Installed model id or path to a `.tzf` file |
| `--models-dir <DIR>` | Models directory (default: `<config dir>/models`; env `TINYASR_MODELS_DIR`) |
| `--lang <CODE\|auto>` | Recognition language, default `auto` (`tinylid` detection) |
| `--hotkey <SPEC>` | Record shortcut, default `ctrl+space` (e.g. `alt+space`, `f9`) |
| `--cycle-hotkey <SPEC>` | Switch-model shortcut, default `ctrl+alt+m` (`none` disables) |
| `--mode <hold\|toggle>` | Shortcut behaviour, default `hold` (push-to-talk) |
| `--paste <clipboard\|type\|off>` | Insert method, default `clipboard` |
| `--paste-delay-ms <MS>` | Delay before `Ctrl+V`, default `80` |
| `--no-restore-clipboard` | Keep the transcript on the clipboard instead of restoring the old text |
| `--pill <on\|off>`, `--no-pill` | Show the status pill while recording (default `on`) |
| `--beam <N>` | Beam width of full-context passes, default `4` (`1` = greedy) |
| `--threads <N>` | Worker threads, default `min(8, logical cores)` |
| `--vad <PATH>` | `silero_vad.onnx` override |
| `--tinylid <PATH>` | `tinylid.bin` override |
| `--para <PATH\|none>`, `--no-para` | Paragraph model override / disable |
| `--wav <FILE>` | Transcribe a WAV file and exit |
| `--list-langs`, `--list-devices` | Inspect the loaded model / input microphones |

Editable `config.json` fields: `model`, `lang`, `hotkey`, `cycle_hotkey`, `mode`, `beam`, `threads`, `pill`. Command-line flags override them.

## Licence

PocoVoice's source is free software under the [MIT License](LICENSE).

- [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) and the [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) — Apache-2.0
- [mahimairaja/tinyasr.blood](https://huggingface.co/mahimairaja/tinyasr.blood) — Apache-2.0
- Silero VAD — MIT

PocoVoice is an independent project, not affiliated with or endorsed by Telegram, Microsoft or Handy. Windows is a trademark of Microsoft.
