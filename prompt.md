# PocoVoice setup agent

You are configuring **PocoVoice** for the person who gave you this file. PocoVoice is a Windows push-to-talk dictation app: they hold a shortcut, speak, release, and the transcript is pasted into whatever window has focus. Everything runs locally through Telegram's TinyASR.

**Your job:** install (or find) `pocovoice.exe`, ask the user a few short questions, install the right speech model, write their settings, verify the result and start the app. Work through the phases in order and finish with a short summary of what you changed.

This file is self-contained. If you need more detail, the project is at <https://github.com/Aniketsomkuwar/PocoVoice>.

---

## Ground rules

- You need a shell on the user's **Windows 10 or 11 (x64)** PC. All examples below are PowerShell.
- Only get PocoVoice and its models through the commands in this file (GitHub release, `git clone` + `scripts\setup.ps1`, or `pocovoice models install`). Do not download executables or models from anywhere else.
- Do not edit PocoVoice's source code to configure it. Everything is done through its command line and `config.json`.
- Only use flags and config keys listed in the reference below. PocoVoice rejects unknown flags.
- Do not run `pocovoice` with no arguments as a blocking command — it keeps running in the foreground. Launch it detached with `Start-Process` (Phase 6).
- Ask before downloading large files. Every model is about 35 MB plus ~7 MB of shared files, once.
- If the user cannot answer a question, use the defaults: model `en-es-it-pt`, `hold` mode, shortcut `ctrl+space`, language `auto`, paste method `clipboard`, pill on.

---

## Phase 1 — Find or install PocoVoice

Check, in this order, and stop at the first hit:

```powershell
# 1. Already on PATH?
Get-Command pocovoice -ErrorAction SilentlyContinue

# 2. Installed in the usual place?
Test-Path "$env:LOCALAPPDATA\Programs\PocoVoice\pocovoice.exe"

# 3. Built from source in a folder nearby? (search the current directory and its children for target\release\pocovoice.exe)
```

**If nothing is found, install the release binary:**

```powershell
$dir = "$env:LOCALAPPDATA\Programs\PocoVoice"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest -Uri "https://github.com/Aniketsomkuwar/PocoVoice/releases/latest/download/pocovoice.exe" -OutFile "$dir\pocovoice.exe"
$exe = "$dir\pocovoice.exe"
```

**Alternative — build from source** (use this if the user prefers, if the release download fails, or if the machine is arm64/other):

```powershell
git clone https://github.com/Aniketsomkuwar/PocoVoice.git
Set-Location PocoVoice
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1 -SkipModels
$exe = (Resolve-Path "target\release\pocovoice.exe").Path
```

`setup.ps1` needs [Rust](https://rustup.rs) (it adds `%USERPROFILE%\.cargo\bin` and `%USERPROFILE%\.cargo\mingw64\bin` to `PATH` itself). Do not run the install script without `-SkipModels`; install only the models the user picks in Phase 2.

Then confirm the binary runs:

```powershell
& $exe --version      # prints: pocovoice 0.1.0 (or newer)
```

Keep `$exe` set to the full path you found for the rest of this session.

---

## Phase 2 — Ask the user what they want

Ask these in **one** short message. Offer the bracketed defaults so the user can just say "defaults".

1. **What will you dictate?** → pick one model from the catalog:
   - `en-es-it-pt` — English / Spanish / Italian / Portuguese (default)
   - `hi-mr-ur` — Hindi / Marathi / Urdu
   - `en-ru-uk` — English / Russian / Ukrainian
   - anything else from the catalog in the reference below
   - More than one language pack? They can install several; one is active at a time and `Ctrl+Alt+M` cycles between installed models while running.
2. **Start recording by holding the shortcut, or press to start / press to stop?** → `hold` (default) or `toggle`.
3. **Which shortcut?** → default `ctrl+space`. Mention that the shortcut also reaches the focused app, so `ctrl+space` can trigger autocomplete in editors; `alt+space`, `ctrl+shift+space` or `f9` avoid that.
4. **How should the text be inserted?** → `clipboard` + Ctrl+V (default, restores your old clipboard), `type` (types the characters directly), or `off` (only prints the transcript).
5. **Show the status pill while recording?** (a black capsule at the bottom centre of the screen: red wave + "Listening", then "Transcribing…") → on (default) or off.
6. **Recognise one language or detect it automatically?** → `auto` (default) or a fixed code such as `en`, `hi`, `es`. Fixed is slightly more predictable for a single-language speaker.

Do not ask all of this again later; remember the answers.

---

## Phase 3 — Install and choose the model

Use the model id from Phase 2 (default `en-es-it-pt`).

```powershell
& $exe models install <ID>        # downloads the pack plus shared VAD / language-ID / paragraph files
& $exe models list                # confirm it shows "installed"
& $exe models use <ID>            # sets it as the default in config.json
```

- Installing a second model later: run `models install <OTHER-ID>` and `models use <OTHER-ID>`. Remove one with `models remove <ID>` (only if the user asks).
- Models live in `%APPDATA%\pocovoice\models` (`<id>.tzf` plus `silero_vad.onnx`, `tinylid.bin`, `tinypar.tpar`). A custom `.tzf` dropped into that folder shows up as a model named after its file stem and can be selected with `--model <name>`.
- If `curl` is missing (older Windows), `models install` fails with a clear error — tell the user to update Windows, or download the files manually from the URLs listed in the README.

---

## Phase 4 — Write the settings

PocoVoice reads `%APPDATA%\pocovoice\config.json` at startup. `models use` already wrote `model`; merge the rest instead of overwriting the file. Only include keys the user actually needs.

```powershell
$cfgPath = Join-Path $env:APPDATA "pocovoice\config.json"
$cfg = if (Test-Path $cfgPath) { Get-Content $cfgPath -Raw | ConvertFrom-Json } else { [pscustomobject]@{} }
# Map the Phase 2 answers onto the keys below, for example:
$cfg | Add-Member -NotePropertyName hotkey       -NotePropertyValue "ctrl+space" -Force
$cfg | Add-Member -NotePropertyName mode         -NotePropertyValue "hold"       -Force
$cfg | Add-Member -NotePropertyName lang         -NotePropertyValue "auto"       -Force
$cfg | Add-Member -NotePropertyName cycle_hotkey -NotePropertyValue "ctrl+alt+m" -Force
$cfg | Add-Member -NotePropertyName pill         -NotePropertyValue $true        -Force
[IO.File]::WriteAllText($cfgPath, ($cfg | ConvertTo-Json -Depth 5), (New-Object System.Text.UTF8Encoding($false)))
```

(Write UTF-8 **without BOM** as above; `Set-Content -Encoding UTF8` on Windows PowerShell 5 adds a BOM that PocoVoice will reject with a warning and ignore.)

Config keys (`null` or absent means "use the default"):

| Key | Values | Meaning |
| --- | --- | --- |
| `model` | installed model id or path | active model; `models use <ID>` sets it |
| `lang` | `"auto"` or a code like `"en"` | recognition language; auto uses tinylid |
| `hotkey` | e.g. `"ctrl+space"`, `"alt+space"`, `"ctrl+shift+space"`, `"f9"` | record shortcut |
| `cycle_hotkey` | same form as `hotkey`, or `"none"` | switch to the next installed model while running |
| `mode` | `"hold"` or `"toggle"` | push-to-talk or press-to-start / press-to-stop |
| `pill` | `true` / `false` | built-in status pill while recording (`--pill off` / `--no-pill` on the command line) |
| `beam` | integer, default 4 | beam width of the final pass (`1` = greedy, faster) |
| `threads` | integer, default min(8, cores) | worker threads |

Choices that are **command-line only** (see the reference): paste method, clipboard restore, paste delay. To make one of those persistent, put it in the shortcut or autostart entry you create in Phase 6, e.g. `"C:\...\pocovoice.exe" --paste type`.

---

## Phase 5 — Verify

Run these and check the output:

```powershell
& $exe --list-langs      # "Model: ..." plus the languages of the model from config.json
& $exe --list-devices    # microphones found; the default is marked "(default)"
```

Expected for `en-es-it-pt`: `Languages: en, es, it, pt`. If `--list-langs` reports an error such as a missing model or missing VAD, fix it (re-run `models install <ID>`) before going on.

Optional smoke test of the model end to end, if you have any `.wav` file of speech:

```powershell
& $exe --wav C:\path\to\speech.wav    # prints the transcript and a "[wav] model=... decode=... lang=..." line on stderr
```

If a PocoVoice instance is already running from before you changed the settings, **restart it** so it picks up the new `config.json`:

```powershell
Get-Process pocovoice -ErrorAction SilentlyContinue | Stop-Process -Force
```

---

## Phase 6 — Launch (and optionally start with Windows)

Launch it detached so your shell does not block:

```powershell
$exe = "$env:LOCALAPPDATA\Programs\PocoVoice\pocovoice.exe"   # or the path you resolved in Phase 1
Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe)
```

If the user wants PocoVoice to start automatically when they sign in, add a Startup shortcut (append any command-line-only flags such as `--paste type` to `Arguments`):

```powershell
$ws  = New-Object -ComObject WScript.Shell
$lnk = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) "PocoVoice.lnk"))
$lnk.TargetPath       = $exe
$lnk.Arguments        = ""            # e.g. "--paste type" or "--pill off"
$lnk.WorkingDirectory = Split-Path $exe
$lnk.Description      = "PocoVoice push-to-talk dictation"
$lnk.Save()
```

To undo it later: `Remove-Item (Join-Path ([Environment]::GetFolderPath('Startup')) "PocoVoice.lnk")`.

Warn the user that a console window stays open while PocoVoice runs — it is a console app and closing that window quits it.

---

## Phase 7 — Tell the user what you did

End with a compact summary:

- where the executable is and how it was obtained;
- which model(s) are installed and which one is active;
- the shortcut, mode, language, paste method and pill setting;
- how to use it: hold (or toggle) the shortcut, speak, release — text appears in the focused window; `Esc` cancels the recording; `Ctrl+Alt+M` switches between installed models; `Ctrl+C` quits;
- how to change a choice later: edit `%APPDATA%\pocovoice\config.json` (or hand this `prompt.md` to an agent again), command-line flags in the reference below, and that the model can only be changed while stopped via `models use`, or live with `Ctrl+Alt+M`.

---

## Reference

### Commands

```powershell
pocovoice models list                    # catalog models with installed status
pocovoice models install <ID> [--force]  # download model + shared files (~42 MB first time)
pocovoice models use <ID>                # set default model in config.json
pocovoice models remove <ID>             # delete an installed model
pocovoice --wav <FILE>                   # transcribe a WAV and exit (no hotkey, no paste)
pocovoice --list-langs                   # languages of the configured model, then exit
pocovoice --list-devices                 # microphones, then exit
pocovoice --help
pocovoice --version
```

Options for a run (all optional; command line beats `config.json`):

| Option | Meaning |
| --- | --- |
| `--model <ID\|PATH>` | model id or path to a `.tzf` file |
| `--models-dir <DIR>` | models folder (default `<config dir>\models`, env `TINYASR_MODELS_DIR`) |
| `--lang <CODE\|auto>` | recognition language (default `auto`) |
| `--hotkey <SPEC>` | record shortcut (default `ctrl+space`) |
| `--cycle-hotkey <SPEC>` | model-switch shortcut (default `ctrl+alt+m`, `none` disables) |
| `--mode <hold\|toggle>` | shortcut behaviour (default `hold`) |
| `--paste <clipboard\|type\|off>` | how to insert the transcript (default `clipboard`) |
| `--paste-delay-ms <MS>` | delay between setting the clipboard and Ctrl+V (default `80`) |
| `--no-restore-clipboard` | keep the transcript on the clipboard |
| `--pill <on\|off>`, `--no-pill` | built-in status pill while recording (default on) |
| `--beam <N>` | beam width of full-context passes (default `4`) |
| `--threads <N>` | worker threads (default min(8, cores)) |
| `--vad <PATH>` / `--tinylid <PATH>` / `--para <PATH\|none>` / `--no-para` | override shared model files |

Shortcut specs: modifiers `ctrl`, `alt`, `shift`, `win` (aliases `meta`, `cmd`) joined with `+` and one key — letters `a`–`z`, digits `0`–`9`, `space`, `enter`, `tab`, `esc`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, arrows (`up`, `down`, `left`, `right`), `f1`–`f12`, punctuation (`-`, `=`, `[`, `]`, `\`, `;`, `'`, `,`, `.`, `/`, `` ` ``), `capslock`.

### Model catalog (`models install <ID>`)

`en-es-it-pt` (default) · `hi-mr-ur` (Hindi / Marathi / Urdu) · `en-ru-uk` · `en-fa` · `en-km` · `am` · `ar` · `be` · `bg-sr-hr-bs-sl-mk` · `bn` · `el` · `fa` · `fr-de` · `gu-bn-pa-si-or-as` · `he` · `hu-fi-et` · `id-ms` · `ja` · `ka-hy` · `kk-ky` · `ko` · `ku` · `lt-lv` · `mn` · `my` · `nl-sv-no-da-is-af` · `pl-cs-sk` · `ro-sq` · `ta-te-kn-ml` · `tg` · `th-lo` · `tk` · `tr-az` · `tt-ba` · `uz` · `vi` · `yue` · `zh`

Run `pocovoice models list` for full titles and language lists. Each pack is ~35 MB and covers exactly the languages named in its id.

### Files

| Path | Contents |
| --- | --- |
| `%APPDATA%\pocovoice\config.json` | settings (see Phase 4) |
| `%APPDATA%\pocovoice\models\` | `<id>.tzf` packs and shared files |
| `%LOCALAPPDATA%\Programs\PocoVoice\pocovoice.exe` | release binary (if installed by you) |

Override the config directory with the environment variable `TINYASR_DICTATE_CONFIG_DIR`.

### Troubleshooting

- **`warning: ignoring invalid config ...`** — `config.json` is malformed or has a UTF-8 BOM. Rewrite it as valid JSON without a BOM.
- **`automatic language detection needs tinylid.bin`** — shared files are missing; run `pocovoice models install <ID>` again (it fetches them if absent).
- **Shortcut does nothing** — another app may own the shortcut; pick a different one (`alt+space`, `ctrl+shift+space`, `f9`). Changes only take effect after restarting PocoVoice.
- **Pasting does nothing in a specific app** — that app is probably running as administrator. Run PocoVoice as administrator too, or use `--paste type`.
- **No microphone listed** — check Windows privacy settings (Settings → Privacy & security → Microphone) and that the device is enabled in Sound settings.
- **Stopping PocoVoice:** close its console window or run `Get-Process pocovoice | Stop-Process`.
