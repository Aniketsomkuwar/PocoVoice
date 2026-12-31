//! Command-line parsing (hand-written, no external parser needed).

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Toggle,
    Hold,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "toggle" => Some(Mode::Toggle),
            "hold" | "push-to-talk" | "ptt" => Some(Mode::Hold),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteMethod {
    /// Put text on the clipboard and press Ctrl+V.
    Clipboard,
    /// Type the text directly (Unicode input injection).
    Type,
    /// Print only, do not insert text anywhere.
    Off,
}

impl PasteMethod {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "clipboard" | "paste" | "ctrl-v" => Some(Self::Clipboard),
            "type" | "typing" => Some(Self::Type),
            "off" | "none" | "print" => Some(Self::Off),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParaOption {
    /// `--para none` / `--no-para`: disable the paragraph model.
    Disabled,
    Path(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    ModelsList,
    ModelsInstall { id: String, force: bool },
    ModelsUse { id: String },
    ModelsRemove { id: String },
}

/// All values are `Option` so that "not given on the command line" and
/// "explicitly given" can be told apart when merging with the config file.
#[derive(Debug, Clone, Default)]
pub struct Cli {
    pub command: Option<Command>,
    pub model: Option<String>,
    pub vad: Option<PathBuf>,
    pub tinylid: Option<PathBuf>,
    pub para: Option<ParaOption>,
    pub models_dir: Option<PathBuf>,
    pub lang: Option<String>,
    pub beam: Option<u32>,
    pub threads: Option<u32>,
    pub hotkey: Option<String>,
    pub cycle_hotkey: Option<String>,
    pub mode: Option<Mode>,
    pub paste_method: Option<PasteMethod>,
    pub restore_clipboard: Option<bool>,
    pub paste_delay_ms: Option<u64>,
    pub pill: Option<bool>,
    pub list_langs: bool,
    pub list_devices: bool,
    pub wav: Option<PathBuf>,
    pub help: bool,
    pub version: bool,
}

pub const HELP: &str = "\
pocovoice - Handy-style push-to-talk dictation powered by TinyASR

USAGE:
    pocovoice [OPTIONS]
    pocovoice models <COMMAND>

MODEL COMMANDS:
    models list                      List catalog models, marking installed ones
    models install <ID> [--force]    Download a model plus shared VAD / LID / paragraph files
    models use <ID>                  Set the default model for future runs
    models remove <ID>               Delete an installed model

OPTIONS:
    --model <ID|PATH>        Model to use: installed id, or path to a .tzf file
                             Default: config model, else the only/first installed model
    --models-dir <DIR>       Models directory
                             Default: <config dir>/models  (env: TINYASR_MODELS_DIR)
    --lang <CODE|auto>       Recognition language. 'auto' uses tinylid language detection
                             Default: auto
    --mode <hold|toggle>     Shortcut behaviour (default: hold)
                             hold = push-to-talk (record while held)
                             toggle = press to start, press to stop
    --paste <clipboard|type|off>
                             How to insert the transcript (default: clipboard)
                             clipboard = set clipboard + Ctrl+V (restores old clipboard)
                             type      = type the text directly
                             off       = print only
    --paste-delay-ms <MS>    Delay between setting the clipboard and Ctrl+V (default: 80)
    --no-restore-clipboard   Leave the transcript on the clipboard after pasting
    --pill <on|off>          Show the built-in status pill while recording (default: on)
                             A black capsule with a red listening wave, bottom centre
    --no-pill                Same as --pill off
    --hotkey <SPEC>          Record/stop shortcut (default: ctrl+space)
                             Examples: ctrl+space, alt+space, ctrl+shift+space, f9
    --cycle-hotkey <SPEC>    Switch to the next installed model while running
                             (default: ctrl+alt+m, 'none' disables)
    --beam <N>               Beam width of full-context passes (default: 4, 1 = greedy)
    --threads <N>            Worker threads (default: min(8, logical cores))
    --vad <PATH>             silero_vad.onnx (default: <models-dir>/silero_vad.onnx)
    --tinylid <PATH>         tinylid.bin (default: <models-dir>/tinylid.bin)
    --para <PATH|none>       tinypar.tpar paragraph model
                             (default: <models-dir>/tinypar.tpar when present)
    --no-para                Disable the paragraph model
    --wav <FILE>             Transcribe a WAV file and exit (no hotkey, no paste)
    --list-langs             Print the loaded model's languages and exit
    --list-devices           List input microphones and exit
    -h, --help               Show this help
    -V, --version            Show version

CONFIG:
    %APPDATA%\\pocovoice\\config.json                  (Windows)
    ~/.config/pocovoice/config.json                    (Linux)
    ~/Library/Application Support/pocovoice/config.json (macOS)

QUICK START:
    pocovoice models install en-es-it-pt
    pocovoice models install tinyasr.blood
    pocovoice models install hi-mr-ur
    pocovoice models use en-es-it-pt
    pocovoice
";

fn split_option(arg: &str) -> (String, Option<String>) {
    if arg.starts_with("--") {
        if let Some((name, value)) = arg.split_once('=') {
            return (name.to_string(), Some(value.to_string()));
        }
    }
    (arg.to_string(), None)
}

fn option_value(
    args: &[String],
    i: &mut usize,
    inline: Option<&str>,
    name: &str,
) -> Result<String, String> {
    if let Some(v) = inline {
        return Ok(v.to_string());
    }
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("option '{name}' needs a value"))
}

fn parse_u32(v: &str, name: &str) -> Result<u32, String> {
    v.parse::<u32>()
        .map_err(|_| format!("option '{name}' expects a non-negative integer, got '{v}'"))
}

fn parse_u64(v: &str, name: &str) -> Result<u64, String> {
    v.parse::<u64>()
        .map_err(|_| format!("option '{name}' expects a non-negative integer, got '{v}'"))
}

pub fn parse_args(args: Vec<String>) -> Result<Cli, String> {
    let mut cli = Cli::default();
    if args.first().map(|a| a.eq_ignore_ascii_case("models")).unwrap_or(false) {
        return parse_models_command(&args[1..], cli);
    }

    let mut i = 0;
    while i < args.len() {
        let (name, inline) = split_option(&args[i]);
        match name.as_str() {
            "--model" => {
                cli.model = Some(option_value(&args, &mut i, inline.as_deref(), &name)?);
            }
            "--vad" => {
                cli.vad = Some(PathBuf::from(option_value(&args, &mut i, inline.as_deref(), &name)?));
            }
            "--tinylid" => {
                cli.tinylid = Some(PathBuf::from(option_value(&args, &mut i, inline.as_deref(), &name)?));
            }
            "--para" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("off") {
                    cli.para = Some(ParaOption::Disabled);
                } else {
                    cli.para = Some(ParaOption::Path(PathBuf::from(v)));
                }
            }
            "--no-para" => cli.para = Some(ParaOption::Disabled),
            "--models-dir" => {
                cli.models_dir = Some(PathBuf::from(option_value(&args, &mut i, inline.as_deref(), &name)?));
            }
            "--lang" => {
                cli.lang = Some(option_value(&args, &mut i, inline.as_deref(), &name)?);
            }
            "--beam" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.beam = Some(parse_u32(&v, &name)?);
            }
            "--threads" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.threads = Some(parse_u32(&v, &name)?);
            }
            "--hotkey" => {
                cli.hotkey = Some(option_value(&args, &mut i, inline.as_deref(), &name)?);
            }
            "--cycle-hotkey" => {
                cli.cycle_hotkey = Some(option_value(&args, &mut i, inline.as_deref(), &name)?);
            }
            "--mode" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.mode = Some(Mode::parse(&v).ok_or_else(|| format!("invalid mode '{v}' (expected hold or toggle)"))?);
            }
            "--paste" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.paste_method = Some(PasteMethod::parse(&v).ok_or_else(|| format!("invalid paste method '{v}' (expected clipboard, type or off)"))?);
            }
            "--paste-delay-ms" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.paste_delay_ms = Some(parse_u64(&v, &name)?);
            }
            "--no-restore-clipboard" => cli.restore_clipboard = Some(false),
            "--pill" => {
                let v = option_value(&args, &mut i, inline.as_deref(), &name)?;
                cli.pill = Some(match v.to_ascii_lowercase().as_str() {
                    "on" | "true" | "yes" | "1" => true,
                    "off" | "false" | "no" | "0" | "none" => false,
                    _ => return Err(format!("invalid pill value '{v}' (expected on or off)")),
                });
            }
            "--no-pill" => cli.pill = Some(false),
            "--list-langs" => cli.list_langs = true,
            "--list-devices" => cli.list_devices = true,
            "--wav" => {
                cli.wav = Some(PathBuf::from(option_value(&args, &mut i, inline.as_deref(), &name)?));
            }
            "-h" | "--help" => cli.help = true,
            "-V" | "--version" => cli.version = true,
            other => {
                return Err(format!(
                    "unknown argument '{other}'. Run 'pocovoice --help' for usage."
                ));
            }
        }
        i += 1;
    }
    Ok(cli)
}

fn parse_models_command(rest: &[String], mut cli: Cli) -> Result<Cli, String> {
    let mut positional: Vec<String> = Vec::new();
    let mut force = false;
    let mut i = 0;
    while i < rest.len() {
        let (name, inline) = split_option(&rest[i]);
        match name.as_str() {
            "--models-dir" => {
                cli.models_dir = Some(PathBuf::from(option_value(rest, &mut i, inline.as_deref(), &name)?));
            }
            "--force" | "-f" => force = true,
            "-h" | "--help" => cli.help = true,
            _ if name.starts_with('-') => {
                return Err(format!("unknown option '{name}' for 'models'. Run 'pocovoice --help'."));
            }
            _ => positional.push(rest[i].clone()),
        }
        i += 1;
    }
    if cli.help {
        return Ok(cli);
    }
    let sub = positional
        .first()
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| {
            "missing models subcommand. Usage: pocovoice models <list|install|use|remove> ..."
                .to_string()
        })?;
    match sub.as_str() {
        "list" | "ls" => cli.command = Some(Command::ModelsList),
        "install" | "add" | "download" => {
            let id = positional.get(1).cloned().ok_or_else(|| {
                "usage: pocovoice models install <ID> [--force]  (see 'models list' for ids)".to_string()
            })?;
            cli.command = Some(Command::ModelsInstall { id, force });
        }
        "use" | "select" => {
            let id = positional.get(1).cloned().ok_or_else(|| {
                "usage: pocovoice models use <ID>".to_string()
            })?;
            cli.command = Some(Command::ModelsUse { id });
        }
        "remove" | "rm" | "uninstall" => {
            let id = positional.get(1).cloned().ok_or_else(|| {
                "usage: pocovoice models remove <ID>".to_string()
            })?;
            cli.command = Some(Command::ModelsRemove { id });
        }
        other => {
            return Err(format!(
                "unknown models subcommand '{other}'. Expected: list, install, use or remove."
            ));
        }
    }
    Ok(cli)
}
