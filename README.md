[<img src="docs/images/banner.svg?v=2" alt="PocoVoice — hold Ctrl+Space, speak, and the words appear where you type" width="100%">](docs/images/banner.svg?v=2)

# PocoVoice

**Hold a key, speak, let go — your words appear in whatever window you are typing in.**

PocoVoice is a free, private push-to-talk dictation app for Windows 10 and 11. It turns your voice into text using [Telegram's TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) speech models that run entirely on your own computer. No account, no cloud, no internet needed after setup. It follows the same shortcut → record → transcribe → paste flow as [cjpais/Handy](https://github.com/cjpais/Handy).

[Download](#getting-started) · [How to use](#how-to-use) · [Languages](#languages-and-models) · [Settings](#settings) · [Troubleshooting](#troubleshooting) · [What's new](CHANGELOG.md)

[<img src="docs/images/terminal.svg?v=2" alt="PocoVoice running in a console window" width="100%">](docs/images/terminal.svg?v=2)

## How to use

1. Hold **Ctrl + Space** and speak normally.
2. Let go. PocoVoice transcribes what you said and pastes it into the window you were typing in.
3. Press **Esc** while recording to throw it away.

While you hold the key, a small black pill appears at the bottom centre of the screen: a red dot, the word **Listening**, and a blood-red wave that moves with your voice. When you let go it turns into a spinner and **Transcribing…**, then disappears. It never takes focus, and clicks pass straight through it.

<img src="docs/images/pill.png" alt="PocoVoice status pill: a black capsule with a red dot, the word Listening and a red five-bar audio wave" width="420">

| Key | What it does |
| --- | --- |
| `Ctrl+Space`, held | record while you hold it; release to transcribe and paste |
| `Ctrl+Space`, pressed twice | in toggle mode: press once to start, again to stop |
| `Ctrl+Alt+M` | switch to the next installed language pack |
| `Esc` | cancel and discard the current recording |
| `Ctrl+C` | quit PocoVoice |

PocoVoice runs in a console window and closing that window quits it. You can leave the window in the background while you dictate.

## Getting started

PocoVoice is for **Windows 10 and 11 (x64)**.

### Use a release build

1. Download `pocovoice.exe` from the [latest release](https://github.com/Aniketsomkuwar/PocoVoice/releases/latest) and put it in a folder you know, for example `Downloads`.
2. Open **PowerShell** in that folder and install one language pack — for English, Spanish, Italian and Portuguese:

   ```powershell
   cd $HOME\Downloads
   .\pocovoice.exe models install en-es-it-pt
   ```

3. Start it:

   ```powershell
   .\pocovoice.exe
   ```

The first launch loads the model and waits for `Ctrl+Space`. A language pack is about 35 MB, plus a one-time download of about 7 MB for shared support files. If you run the exe without installing any pack first, it tells you which command to run.

*The status pill and the agent setup prompt below were added after the v0.1.0 release. If v0.1.0 is still the latest release, build from source to get them now.*

### Let an AI agent set it up for you

Hand [`prompt.md`](prompt.md) to any AI assistant that can run PowerShell on your PC. It asks a few short questions (what you dictate, your shortcut, hold or toggle, how the text should be inserted, whether you want the pill), then installs the right language pack, writes your settings, checks everything and starts PocoVoice — all through the command line.

### Build it yourself

You need [Rust](https://rustup.rs). Then:

```powershell
git clone https://github.com/Aniketsomkuwar/PocoVoice.git
cd PocoVoice
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

The script builds `target\release\pocovoice.exe` and installs the default `en-es-it-pt` and `tinyasr.blood` models. Pass `-SkipModels` to skip the downloads (or `-Models hi-mr-ur` to pick other packs). On the GNU Rust toolchain, MinGW's `gcc` and `dlltool` must be on `PATH`; the script adds `%USERPROFILE%\.cargo\mingw64\bin` when it exists. Models are downloaded with `curl`, which ships with Windows.

## Languages and models

PocoVoice uses one language pack at a time. You can install as many as you like and switch between them.

```powershell
pocovoice models list                    # see every available pack and what's installed
pocovoice models install hi-mr-ur        # download Hindi / Marathi / Urdu
pocovoice models install en-ru-uk        # download English / Russian / Ukrainian
pocovoice models use hi-mr-ur            # make it the default for future runs
pocovoice models remove hi-mr-ur         # delete an installed pack
```

If `pocovoice.exe` is in the folder you are in, write `.\pocovoice.exe` instead of `pocovoice`.

- The catalog contains all **38 official TinyASR packs** plus [`tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood), the English / Spanish / Italian / Portuguese pack republished from that project. Run `pocovoice models list` to see every pack and its languages.
- Installing your first pack also fetches the shared support files (speech detection, language detection and paragraph support). Later packs reuse them.
- While PocoVoice is running, `Ctrl+Alt+M` loads the next installed pack without restarting.
- Spoken language is detected automatically. If you only speak one language, pin it with `--lang en` (or `"lang": "en"` in `config.json`) for slightly more predictable results. The `en-es-it-pt` pack covers English, Spanish, Italian and Portuguese.
- Already have a `.tzf` model file? Put it in `%APPDATA%\pocovoice\models` as `<name>.tzf` and it appears as a model called `<name>`: select it with `--model <name>`, or pass a path directly with `--model C:\path\to\model.tzf`.

TinyASR adds capitals and punctuation, and splits long dictation into paragraphs when `tinypar.tpar` is present. The packs come from [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR); [`tinyasr.blood`](https://huggingface.co/mahimairaja/tinyasr.blood) ships the identical `en-es-it-pt.tzf.gz` as the official pack, plus a macOS build and Silero VAD, and runs in PocoVoice through the same cross-platform TinyASR library.

## Settings

Out of the box PocoVoice records while you hold `Ctrl+Space`, pastes with `Ctrl+V`, restores your previous clipboard text, detects the language and shows the status pill. You can change any of that.

**Common choices as command-line flags:**

| I want to… | Flag |
| --- | --- |
| Use a different shortcut | `--hotkey alt+space` (also `ctrl+shift+space`, `f9`, …) |
| Press to start, press again to stop | `--mode toggle` |
| Type the text out instead of pasting | `--paste type` |
| Only print the text, don't insert it anywhere | `--paste off` |
| Hide the status pill | `--pill off` or `--no-pill` |
| Dictate in one fixed language | `--lang en` (or `hi`, `es`, …) |
| Switch models with a different key | `--cycle-hotkey ctrl+alt+m` (`none` turns it off) |

**Keep your settings.** PocoVoice reads `%APPDATA%\pocovoice\config.json` at startup. You can edit that file to set any of these permanently:

| Key | Values | Default |
| --- | --- | --- |
| `model` | installed model id or path | first installed model |
| `lang` | `"auto"` or a language code such as `"en"` | `auto` |
| `hotkey` | shortcut such as `"ctrl+space"`, `"alt+space"`, `"f9"` | `"ctrl+space"` |
| `cycle_hotkey` | shortcut, or `"none"` to disable | `"ctrl+alt+m"` |
| `mode` | `"hold"` or `"toggle"` | `"hold"` |
| `pill` | `true` or `false` | `true` |
| `beam` | integer (`1` is fastest) | `4` |
| `threads` | integer | up to 8 CPU cores |

Example `config.json`:

```json
{
  "model": "en-es-it-pt",
  "hotkey": "ctrl+space",
  "mode": "hold",
  "pill": true
}
```

Save it as plain UTF-8 (no BOM). Command-line flags override the config file for that run. Paste method, clipboard restore and paste delay are command-line only; add them to a shortcut if you want them every time. Changes to `config.json` take effect after you restart PocoVoice.

**Try it on a recording.** Without using a microphone, you can transcribe a `.wav` file:

```powershell
.\pocovoice.exe --wav C:\path\to\speech.wav
```

It prints the transcript, plus a line with the model, audio length, decode time and detected language.

### All options

| Option | Meaning |
| --- | --- |
| `--model <ID\|PATH>` | Installed model id or path to a `.tzf` file |
| `--models-dir <DIR>` | Models folder (default `<config dir>\models`, or env `TINYASR_MODELS_DIR`) |
| `--lang <CODE\|auto>` | Recognition language; default `auto` (detect automatically) |
| `--hotkey <SPEC>` | Record shortcut, default `ctrl+space` |
| `--cycle-hotkey <SPEC>` | Switch-model shortcut, default `ctrl+alt+m` (`none` disables) |
| `--mode <hold\|toggle>` | Shortcut behaviour, default `hold` |
| `--paste <clipboard\|type\|off>` | How text is inserted, default `clipboard` |
| `--paste-delay-ms <MS>` | Delay before `Ctrl+V`, default `80` |
| `--no-restore-clipboard` | Keep the transcript on the clipboard instead of putting your old text back |
| `--pill <on\|off>`, `--no-pill` | Show the status pill while recording, default `on` |
| `--beam <N>` | Beam width of the final pass, default `4` (`1` = greedy, faster) |
| `--threads <N>` | Worker threads, default up to 8 logical cores |
| `--vad <PATH>` | Custom `silero_vad.onnx` |
| `--tinylid <PATH>` | Custom `tinylid.bin` (language detection) |
| `--para <PATH\|none>`, `--no-para` | Custom paragraph model, or turn it off |
| `--wav <FILE>` | Transcribe a WAV file and exit |
| `--list-langs` | Print the loaded model's languages and exit |
| `--list-devices` | List microphones and exit |
| `-h`, `--help` / `-V`, `--version` | Show help / version and exit |

Shortcut specs are modifiers `ctrl`, `alt`, `shift`, `win` joined with `+`, plus one key (letters, digits, `space`, `enter`, `tab`, `esc`, function keys `f1`–`f12`, arrows, punctuation and a few others). Examples: `ctrl+space`, `alt+space`, `ctrl+shift+space`, `f9`.

## Privacy

There is no account and no telemetry, and nothing you say is sent anywhere.

- **Audio stays in memory.** Recordings are kept in RAM until transcribed and are never written to disk by PocoVoice.
- **The internet is only for model downloads.** PocoVoice contacts Hugging Face only when you run `models install`. After that it works offline.
- **Your clipboard is restored.** To paste, the transcript is briefly put on the clipboard and pasted with `Ctrl+V`, then your previous clipboard text is put back. Previously copied images or files are not preserved — use `--paste type` or `--no-restore-clipboard` if that matters.
- **Files.** Models live in `%APPDATA%\pocovoice\models` and settings in `%APPDATA%\pocovoice\config.json`. PocoVoice writes nothing else.

## Troubleshooting

- **`Ctrl+Space` does nothing** — another app may already own that shortcut. Try `--hotkey alt+space` or `--hotkey f9`. Also restart PocoVoice after editing `config.json`.
- **No microphone listed, or nothing is recorded** — check Windows Settings → Privacy & security → Microphone, and that the microphone is enabled in Sound settings. `.\pocovoice.exe --list-devices` shows what PocoVoice can see.
- **Pasting does nothing in one particular app** — that app probably runs as administrator. Run PocoVoice as administrator too, or use `--paste type`.
- **`warning: ignoring invalid config`** — `config.json` is not valid JSON. Fix it, or delete the file to go back to defaults.
- **`automatic language detection needs tinylid.bin`** — shared support files are missing. Re-run `.\pocovoice.exe models install <ID>` (it fetches any that are absent).
- **`Ctrl+Alt+M` did nothing** — it only cycles through installed packs. With one pack installed it just prints a note; install a second one first.

## Known limits

- **Windows 10 and 11 only.** PocoVoice is built and tested there; other systems are not supported.
- **Console app only.** There is no tray icon or settings window; the short-lived status pill is the only thing drawn on screen.
- **One model at a time.** Switching reloads the next installed pack, which takes a moment.
- **Shortcuts are not captured.** `Ctrl+Space` and `Ctrl+Alt+M` also reach the focused application, so choose shortcuts that don't clash with it.
- **No live typing.** Text appears after you release the key, not word by word while you speak.
- **Elevated apps.** Windows does not let a normal process paste into an administrator window; run PocoVoice as administrator in that case.

## Speed and size

| | |
| --- | --- |
| Program file | one `pocovoice.exe`, about 2 MB |
| Language pack | 30–38 MB, one loaded at a time |
| Network | only while installing a model |

In tests on a desktop CPU with `en-es-it-pt`, five recordings between 18 and 66 seconds long took 0.7 to 2.9 seconds each to transcribe — roughly 20–25× faster than real time. `tinyasr.blood` gave identical transcripts in those tests.

## For developers

PocoVoice is a single Rust binary. The main parts:

| | |
| --- | --- |
| [`src/main.rs`](src/main.rs) | app loop, config merge, model switching, WAV mode, paste dispatch |
| [`src/cli.rs`](src/cli.rs) | argument parsing and `--help` |
| [`src/catalog.rs`](src/catalog.rs) | model catalog, `curl` download and gunzip installer |
| [`src/config.rs`](src/config.rs) | `config.json` and directory resolution |
| [`src/engine.rs`](src/engine.rs) | TinyASR wrapper: load, language detection, decode |
| [`src/ffi.rs`](src/ffi.rs) | raw C ABI declarations matching TinyASR's `tinyasr.h` and `tinylid.h` |
| [`src/audio.rs`](src/audio.rs) | `cpal` microphone capture, resampling to 16 kHz, WAV reader |
| [`src/hotkey.rs`](src/hotkey.rs) | `rdev` global keyboard listener (record / cycle / cancel) |
| [`src/paste.rs`](src/paste.rs) | `arboard` clipboard, `enigo` `Ctrl+V`, or direct typing |
| [`src/pill.rs`](src/pill.rs) | built-in status pill: layered Win32 window, live wave, Listening / Transcribing… |
| [`scripts/setup.ps1`](scripts/setup.ps1) | build and install the default models |

The TinyASR library is linked as a normal Cargo dependency: `tinyasr = { git = "https://github.com/dkaraush/tinyasr", features = ["c-api"] }`. To build PocoVoice itself on Windows with the default GNU toolchain, see [Building it yourself](#build-it-yourself). Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

PocoVoice's source is free software under the [MIT License](LICENSE). It is an independent project, not affiliated with or endorsed by Telegram, Microsoft or Handy. Windows is a trademark of Microsoft.

- [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) — Apache-2.0
- [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) — Apache-2.0
- [mahimairaja/tinyasr.blood](https://huggingface.co/mahimairaja/tinyasr.blood) — Apache-2.0
- Silero VAD — MIT
