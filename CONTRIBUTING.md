# Contributing

Thanks for wanting to make PocoVoice better.

## Getting set up

PocoVoice is a single Rust binary. You need [Rust](https://rustup.rs) and, on
Windows with the GNU toolchain, MinGW's `gcc` and `dlltool` on `PATH` (the
`stable-x86_64-pc-windows-gnu` toolchain needs them for crates such as
`windows-sys`). The MSVC toolchain works too.

```powershell
git clone https://github.com/Aniketsomkuwar/PocoVoice.git
cd PocoVoice
cargo build --release
.\target\release\pocovoice.exe --help
```

To get a model and try it:

```powershell
.\target\release\pocovoice.exe models install en-es-it-pt
.\target\release\pocovoice.exe
```

`scripts\setup.ps1` does both in one go and adds a local MinGW to `PATH` if it
finds one.

## What to keep in mind

- PocoVoice targets Windows. Keep code that touches the hotkey, microphone or
  clipboard working on Windows first.
- The console output is the UI. Keep messages short and in the existing
  `[TAG] message` style.
- Run `cargo build --release` before opening a pull request and describe what
  you heard when you tested with a microphone.
- Model catalog entries live in `src/catalog.rs` (`ModelEntry`). A new official
  TinyASR pack only needs a row there.

## Reporting a bug

Include the PocoVoice version (`pocovoice --version`), your Windows version,
the model in use, and the console output around the problem.
