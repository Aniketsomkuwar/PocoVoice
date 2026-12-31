//! pocovoice — Handy-style push-to-talk dictation powered by TinyASR.

mod audio;
mod catalog;
mod cli;
mod config;
mod engine;
mod ffi;
mod hotkey;
mod paste;
mod pill;
#[cfg(feature = "smooth-local")]
mod smooth;

use crate::audio::{to_16k_mono, AudioRecorder, TARGET_RATE};
use crate::cli::{Cli, Command, Mode, ParaOption, PasteMethod};
use crate::config::Config;
use crate::engine::{AsrEngine, EngineOptions, LangMode};
use crate::hotkey::{ControlEvent, Hotkey};
use crate::paste::Paster;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

struct RunModel {
    id: String,
    title: String,
    path: PathBuf,
}

struct SharedPaths {
    vad: PathBuf,
    tinylid: Option<PathBuf>,
    para: Option<PathBuf>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match cli::parse_args(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\nRun 'pocovoice --help' for usage.");
            std::process::exit(2);
        }
    };
    if cli.help {
        print!("{}", cli::HELP);
        return;
    }
    if cli.version {
        println!("pocovoice {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let cfg = config::load_config();
    let models_dir = resolve_models_dir(cli.models_dir.as_deref());

    if let Some(cmd) = &cli.command {
        std::process::exit(run_models_command(cmd, &models_dir, &cfg));
    }

    if cli.list_devices {
        match audio::list_input_devices() {
            Ok(list) if !list.is_empty() => {
                println!("Input devices:");
                for d in list {
                    println!("  - {d}");
                }
            }
            Ok(_) => println!("No input devices found."),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if let Err(e) = run_app(cli, cfg, models_dir) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn resolve_models_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(d) = explicit {
        return d.to_path_buf();
    }
    if let Ok(d) = std::env::var("TINYASR_MODELS_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    config::default_models_dir()
}

fn default_threads() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4)
        .clamp(1, 8)
}

fn lang_label(lang: &LangMode) -> String {
    match lang {
        LangMode::Auto => "auto (tinylid)".to_string(),
        LangMode::Fixed(c) => format!("{c} (falls back to auto if the model lacks it)"),
    }
}

fn run_models_command(cmd: &Command, models_dir: &Path, cfg: &Config) -> i32 {
    match cmd {
        Command::ModelsList => {
            print_models_list(models_dir, cfg);
            0
        }
        Command::ModelsInstall { id, force } => match catalog::install(id, models_dir, *force) {
            Ok(path) => {
                let canonical = catalog::find(id).map(|e| e.id).unwrap_or(id.as_str());
                println!("\nModel '{}' is ready at {}", canonical, path.display());
                println!("Start dictation with:\n  pocovoice --model {canonical}");
                0
            }
            Err(e) => {
                eprintln!("error: {e}");
                1
            }
        },
        Command::ModelsUse { id } => {
            let installed = catalog::installed_ids(models_dir);
            let chosen = match installed.iter().find(|i| i.eq_ignore_ascii_case(id)) {
                Some(found) => found.clone(),
                None => {
                    if let Some(e) = catalog::find(id) {
                        eprintln!(
                            "error: model '{}' is not installed yet. Install it first:\n  pocovoice models install {}",
                            e.id, e.id
                        );
                    } else {
                        let avail = if installed.is_empty() {
                            "(none installed)".to_string()
                        } else {
                            installed.join(", ")
                        };
                        eprintln!(
                            "error: model '{id}' is not installed in {}.\nInstalled models: {avail}",
                            models_dir.display()
                        );
                    }
                    return 1;
                }
            };
            let mut newcfg = cfg.clone();
            newcfg.model = Some(chosen.clone());
            match config::save_config(&newcfg) {
                Ok(p) => {
                    println!("Default model set to '{chosen}' ({})", p.display());
                    0
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    1
                }
            }
        }
        Command::ModelsRemove { id } => {
            let installed = catalog::installed_ids(models_dir);
            let chosen = installed
                .iter()
                .find(|i| i.eq_ignore_ascii_case(id))
                .cloned()
                .unwrap_or_else(|| id.clone());
            match catalog::remove(&chosen, models_dir) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("error: {e}");
                    1
                }
            }
        }
    }
}

fn print_models_list(models_dir: &Path, cfg: &Config) {
    println!("Models directory: {}", models_dir.display());
    println!(
        "Default model (config): {}",
        cfg.model.as_deref().unwrap_or("(not set - first installed model is used)")
    );
    println!();
    let installed = catalog::installed_ids(models_dir);
    println!(
        "  {:<20} {:<10} {:<32} {}",
        "ID", "STATUS", "LANGUAGES", "TITLE"
    );
    for e in catalog::CATALOG {
        let is_installed = installed.iter().any(|i| i.eq_ignore_ascii_case(e.id));
        let mut title = e.title.to_string();
        if !e.note.is_empty() {
            title.push_str(&format!("  [{}]", e.note));
        }
        println!(
            "  {:<20} {:<10} {:<32} {}",
            e.id,
            if is_installed { "installed" } else { "-" },
            e.languages,
            title
        );
    }
    for id in &installed {
        if catalog::find(id).is_none() {
            println!(
                "  {:<20} {:<10} {:<32} {}",
                id,
                "installed",
                "?",
                format!("{id} (custom model file)")
            );
        }
    }
    println!();
    if installed.is_empty() {
        println!("Nothing installed yet. Install a model with one of:");
        println!("  pocovoice models install en-es-it-pt");
        println!("  pocovoice models install tinyasr.blood");
        println!("  pocovoice models install hi-mr-ur");
    } else {
        println!("Set the default model: pocovoice models use <ID>");
        println!("Or, while running, press the cycle hotkey (default: ctrl+alt+m).");
    }
    let all: Vec<&str> = catalog::CATALOG.iter().map(|e| e.id).collect();
    println!("\nModel ids: {}", all.join(", "));
}

/// Build the list of models available for this run (installed `.tzf` files, plus
/// an explicit `--model <path>` if it is not in the models directory) and pick
/// the starting index.
fn gather_models(
    models_dir: &Path,
    explicit: Option<&str>,
    cfg_model: Option<&str>,
) -> Result<(Vec<RunModel>, usize), String> {
    let mut list: Vec<RunModel> = catalog::installed_ids(models_dir)
        .into_iter()
        .map(|id| {
            let entry = catalog::find(&id);
            RunModel {
                path: catalog::model_path(models_dir, &id),
                title: entry
                    .map(|e| e.title.to_string())
                    .unwrap_or_else(|| format!("{id} (custom model)")),
                id,
            }
        })
        .collect();

    let find_idx = |list: &[RunModel], want: &str| -> Option<usize> {
        list.iter().position(|m| m.id.eq_ignore_ascii_case(want))
    };

    let mut explicit_idx: Option<usize> = None;
    if let Some(w) = explicit {
        let p = PathBuf::from(w);
        if p.is_file() {
            if let Some(i) = list.iter().position(|m| m.path == p) {
                explicit_idx = Some(i);
            } else {
                let id = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom")
                    .to_string();
                list.insert(
                    0,
                    RunModel {
                        title: format!("{id} (from --model)"),
                        path: p,
                        id,
                    },
                );
                explicit_idx = Some(0);
            }
        } else if let Some(i) = find_idx(&list, w) {
            explicit_idx = Some(i);
        } else if let Some(e) = catalog::find(w) {
            return Err(format!(
                "model '{}' is not installed. Install it with:\n  pocovoice models install {}",
                e.id, e.id
            ));
        } else {
            let installed = if list.is_empty() {
                "(none)".to_string()
            } else {
                list.iter().map(|m| m.id.clone()).collect::<Vec<_>>().join(", ")
            };
            return Err(format!(
                "model '{w}' not found: it is neither an installed model id nor a path to a .tzf file.\n  models dir: {}\n  installed : {installed}",
                models_dir.display()
            ));
        }
    }

    if list.is_empty() {
        return Err(format!(
            "no models installed in {}.\nInstall one first, for example:\n  pocovoice models install en-es-it-pt",
            models_dir.display()
        ));
    }

    let start_idx = explicit_idx.unwrap_or_else(|| {
        if let Some(cm) = cfg_model {
            if let Some(i) = find_idx(&list, cm) {
                return i;
            }
            let p = PathBuf::from(cm);
            if let Some(i) = list.iter().position(|m| m.path == p) {
                return i;
            }
            eprintln!(
                "warning: default model '{cm}' from config is not installed; using '{}'",
                list[0].id
            );
        }
        0
    });

    Ok((list, start_idx))
}

fn build_options(
    model: &RunModel,
    shared: &SharedPaths,
    lang: &LangMode,
    beam: u32,
    threads: u32,
) -> EngineOptions {
    EngineOptions {
        model_path: model.path.clone(),
        vad_path: shared.vad.clone(),
        para_path: shared.para.clone(),
        tinylid_path: shared.tinylid.clone(),
        lang: lang.clone(),
        beam,
        threads,
    }
}

fn run_app(cli: Cli, cfg: Config, models_dir: PathBuf) -> Result<(), String> {
    // Make sure the TinyASR crate (and its exported C ABI) is linked in.
    use tinyasr as _;

    // ---- merge config file + command line ----
    let lang_str = cli
        .lang
        .clone()
        .or_else(|| cfg.lang.clone())
        .unwrap_or_else(|| "auto".to_string());
    let lang_mode = if lang_str.eq_ignore_ascii_case("auto") {
        LangMode::Auto
    } else {
        LangMode::Fixed(lang_str.clone())
    };

    let hotkey_spec = cli
        .hotkey
        .clone()
        .or_else(|| cfg.hotkey.clone())
        .unwrap_or_else(|| "ctrl+space".to_string());
    let hotkey = Hotkey::parse(&hotkey_spec).map_err(|e| format!("invalid --hotkey: {e}"))?;

    let cycle_spec = cli
        .cycle_hotkey
        .clone()
        .or_else(|| cfg.cycle_hotkey.clone())
        .unwrap_or_else(|| "ctrl+alt+m".to_string());
    let cycle_lower = cycle_spec.to_ascii_lowercase();
    let cycle_hotkey = if ["none", "off", "disabled", ""].contains(&cycle_lower.as_str()) {
        None
    } else {
        Some(Hotkey::parse(&cycle_spec).map_err(|e| format!("invalid --cycle-hotkey: {e}"))?)
    };

    let mode = cli
        .mode
        .or_else(|| cfg.mode.as_deref().and_then(Mode::parse))
        .unwrap_or(Mode::Hold);
    let paste_method = cli.paste_method.unwrap_or(PasteMethod::Clipboard);
    let restore_clipboard = cli.restore_clipboard.unwrap_or(true);
    let paste_delay_ms = cli.paste_delay_ms.unwrap_or(80);
    let beam = cli.beam.or(cfg.beam).unwrap_or(4).max(1);
    let threads = cli.threads.or(cfg.threads).unwrap_or_else(default_threads).max(1);

    // ---- shared support files ----
    let vad = cli
        .vad
        .clone()
        .unwrap_or_else(|| models_dir.join("silero_vad.onnx"));
    let tinylid = match &cli.tinylid {
        Some(p) => Some(p.clone()),
        None => {
            let p = models_dir.join("tinylid.bin");
            if p.is_file() {
                Some(p)
            } else {
                None
            }
        }
    };
    let para = match &cli.para {
        Some(ParaOption::Disabled) => None,
        Some(ParaOption::Path(p)) => Some(p.clone()),
        None => {
            let p = models_dir.join("tinypar.tpar");
            if p.is_file() {
                Some(p)
            } else {
                None
            }
        }
    };
    let shared = SharedPaths {
        vad,
        tinylid,
        para,
    };

    // ---- models available for this run ----
    let explicit = cli.model.clone();
    let (models, start_idx) = gather_models(&models_dir, explicit.as_deref(), cfg.model.as_deref())?;

    let mut current_idx = start_idx;
    let mut engine = AsrEngine::load(&build_options(
        &models[current_idx],
        &shared,
        &lang_mode,
        beam,
        threads,
    ))?;

    if cli.list_langs {
        println!(
            "Model: {} ({})",
            models[current_idx].title,
            models[current_idx].path.display()
        );
        println!("Languages: {}", engine.languages().join(", "));
        if let LangMode::Fixed(code) = &lang_mode {
            let ok = engine
                .languages()
                .iter()
                .any(|l| l.eq_ignore_ascii_case(code));
            println!(
                "Selected language {code}: {}",
                if ok {
                    "supported by this model"
                } else {
                    "not in this model (automatic detection will be used when available)"
                }
            );
        }
        return Ok(());
    }

    // ---- offline WAV transcription mode ----
    if let Some(wav) = &cli.wav {
        let pcm = audio::read_wav_16k(wav)?;
        let audio_secs = pcm.len() as f32 / TARGET_RATE as f32;
        let tr = engine.transcribe(&pcm)?;
        let lang_info = if tr.lang.is_empty() {
            "n/a".to_string()
        } else {
            match tr.lang_prob {
                Some(p) => format!("{} ({:.2})", tr.lang, p),
                None => tr.lang.clone(),
            }
        };
        eprintln!(
            "[wav] model={} | audio={:.2}s | decode={:.2}s | lang={}",
            models[current_idx].id,
            audio_secs,
            tr.decode_time.as_secs_f32(),
            lang_info
        );
        if tr.text.is_empty() {
            eprintln!("(no speech recognised)");
        } else {
            println!("{}", tr.text);
        }
        return Ok(());
    }

    // ---- interactive mode ----
    let mut paster: Option<Paster> = if paste_method == PasteMethod::Off {
        None
    } else {
        match Paster::new(restore_clipboard, paste_delay_ms) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("warning: {e}; transcripts will only be printed");
                None
            }
        }
    };

    // Built-in status pill (black capsule, red listening wave). Off with
    // `--pill off` or `"pill": false` in config; always off in the local
    // `smooth-local` build, which drives the Smooth pill instead.
    let pill_enabled = !cfg!(feature = "smooth-local") && cli.pill.or(cfg.pill).unwrap_or(true);
    pill::init(pill_enabled);
    #[cfg(feature = "smooth-local")]
    smooth::idle();

    let (tx, rx) = mpsc::channel::<ControlEvent>();
    let tx_ctrlc = tx.clone();
    ctrlc::set_handler(move || {
        let _ = tx_ctrlc.send(ControlEvent::Quit);
    })
    .map_err(|e| format!("cannot install Ctrl+C handler: {e}"))?;
    hotkey::spawn_listener(hotkey, cycle_hotkey, tx);

    let installed_line = models
        .iter()
        .map(|m| {
            if m.id == models[current_idx].id {
                format!("[{}]", m.id)
            } else {
                m.id.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    println!(
        "PocoVoice {} — local push-to-talk dictation",
        env!("CARGO_PKG_VERSION")
    );
    println!("  models dir : {}", models_dir.display());
    println!(
        "  model      : {} ({})",
        models[current_idx].title,
        models[current_idx].path.display()
    );
    println!("  languages  : {}", engine.languages().join(", "));
    println!("  language   : {}", lang_label(&lang_mode));
    println!(
        "  shortcut   : {} ({})",
        hotkey_spec,
        if mode == Mode::Toggle { "toggle" } else { "push-to-talk" }
    );
    println!(
        "  cycle model: {}",
        if cycle_hotkey.is_some() {
            format!("{cycle_spec} (next installed model)")
        } else {
            "disabled".to_string()
        }
    );
    println!(
        "  paste      : {}",
        match paste_method {
            PasteMethod::Clipboard => {
                if paster.is_some() {
                    "clipboard + Ctrl+V"
                } else {
                    "off (keyboard simulation unavailable)"
                }
            }
            PasteMethod::Type => {
                if paster.is_some() {
                    "direct typing"
                } else {
                    "off (keyboard simulation unavailable)"
                }
            }
            PasteMethod::Off => "off (print only)",
        }
    );
    println!(
        "  pill       : {}",
        if pill_enabled {
            "on (bottom centre)"
        } else {
            "off"
        }
    );
    println!("  installed  : {installed_line}");
    println!(
        "\nPress {hotkey_spec} to start/stop recording. Esc cancels. {}Ctrl+C quits.",
        if cycle_hotkey.is_some() {
            format!("{cycle_spec} switches model. ")
        } else {
            String::new()
        }
    );

    let mut recorder = AudioRecorder::new();
    let mut recording = false;

    loop {
        let ev = match rx.recv() {
            Ok(e) => e,
            Err(_) => break,
        };
        match ev {
            ControlEvent::Quit => break,
            ControlEvent::Cancel => {
                if recording {
                    recorder.cancel();
                    recording = false;
                    #[cfg(feature = "smooth-local")]
                    smooth::stop_recording();
                    #[cfg(feature = "smooth-local")]
                    smooth::idle();
                    pill::idle();
                    println!("[CANCELLED] recording discarded");
                }
            }
            ControlEvent::Cycle => {
                if recording {
                    recorder.cancel();
                    recording = false;
                    #[cfg(feature = "smooth-local")]
                    smooth::stop_recording();
                    #[cfg(feature = "smooth-local")]
                    smooth::idle();
                    pill::idle();
                    println!("[CANCELLED] recording discarded");
                }
                if models.len() < 2 {
                    println!(
                        "[MODEL] only one model is available. Install more with: pocovoice models install <ID>"
                    );
                } else {
                    let next = (current_idx + 1) % models.len();
                    let opts = build_options(&models[next], &shared, &lang_mode, beam, threads);
                    match AsrEngine::load(&opts) {
                        Ok(new_engine) => {
                            engine = new_engine;
                            current_idx = next;
                            println!(
                                "[MODEL] switched to '{}' — {}\n  languages: {}",
                                models[next].id,
                                models[next].title,
                                engine.languages().join(", ")
                            );
                        }
                        Err(e) => eprintln!(
                            "[MODEL] could not load '{}': {e}\n  keeping '{}'",
                            models[next].id, models[current_idx].id
                        ),
                    }
                }
            }
            ControlEvent::Press => match mode {
                Mode::Toggle => {
                    if !recording {
                        start_recording(&mut recorder, &mut recording, &hotkey_spec);
                    } else {
                        stop_and_transcribe(
                            &mut recorder,
                            &mut recording,
                            &engine,
                            &mut paster,
                            paste_method,
                            &models[current_idx],
                            &lang_mode,
                        );
                    }
                }
                Mode::Hold => {
                    if !recording {
                        start_recording(&mut recorder, &mut recording, &hotkey_spec);
                    }
                }
            },
            ControlEvent::Release => {
                if mode == Mode::Hold && recording {
                    stop_and_transcribe(
                        &mut recorder,
                        &mut recording,
                        &engine,
                        &mut paster,
                        paste_method,
                        &models[current_idx],
                        &lang_mode,
                    );
                }
            }
        }
    }

    if recording {
        recorder.cancel();
    }
    #[cfg(feature = "smooth-local")]
    smooth::stop_recording();
    #[cfg(feature = "smooth-local")]
    smooth::idle();
    pill::idle();
    println!("\nBye.");
    Ok(())
}

fn start_recording(recorder: &mut AudioRecorder, recording: &mut bool, spec: &str) {
    // Show the listening wave as soon as the key goes down, without waiting
    // for the microphone to open.
    pill::start_recording(recorder.shared_buffer(), recorder.sample_rate());
    #[cfg(feature = "smooth-local")]
    smooth::start_recording(recorder.shared_buffer(), recorder.sample_rate());
    match recorder.start() {
        Ok(device) => {
            *recording = true;
            // The microphone may open at another rate than the default 16 kHz.
            pill::start_recording(recorder.shared_buffer(), recorder.sample_rate());
            #[cfg(feature = "smooth-local")]
            smooth::start_recording(recorder.shared_buffer(), recorder.sample_rate());
            println!("[REC] Recording on '{device}'... ({spec} to stop, Esc to cancel)");
        }
        Err(e) => {
            #[cfg(feature = "smooth-local")]
            smooth::stop_recording();
            #[cfg(feature = "smooth-local")]
            smooth::idle();
            pill::idle();
            eprintln!("error: cannot start recording: {e}");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stop_and_transcribe(
    recorder: &mut AudioRecorder,
    recording: &mut bool,
    engine: &AsrEngine,
    paster: &mut Option<Paster>,
    paste_method: PasteMethod,
    model: &RunModel,
    lang_mode: &LangMode,
) {
    let audio = recorder.stop();
    *recording = false;
    #[cfg(feature = "smooth-local")]
    smooth::stop_recording();
    #[cfg(feature = "smooth-local")]
    smooth::transcribing();
    pill::transcribing();
    let secs = audio.duration_secs();
    println!("[STOP] {:.2}s recorded", secs);
    if audio.samples.is_empty() || secs < 0.15 {
        #[cfg(feature = "smooth-local")]
        smooth::idle();
        pill::idle();
        println!("[SKIP] recording too short, nothing to transcribe");
        return;
    }
    let pcm = to_16k_mono(&audio.samples, audio.sample_rate);
    match engine.transcribe(&pcm) {
        Ok(tr) => {
            if tr.text.is_empty() {
                #[cfg(feature = "smooth-local")]
                smooth::idle();
                pill::idle();
                println!(
                    "[..] No speech recognised (model '{}', language: {})",
                    model.id,
                    lang_label(lang_mode)
                );
                return;
            }
            let lang_info = match tr.lang_prob {
                Some(p) => format!("lang={} ({:.2})", tr.lang, p),
                None => format!("lang={}", tr.lang),
            };
            println!(
                "[OK] {lang_info} | audio {:.2}s | decode {:.2}s",
                secs,
                tr.decode_time.as_secs_f32()
            );
            println!("[TEXT]");
            println!("{}", tr.text);

            match paste_method {
                PasteMethod::Clipboard => {
                    if let Some(p) = paster.as_mut() {
                        if let Err(e) = p.paste(&tr.text) {
                            eprintln!("warning: paste failed: {e}\n  transcript was printed above");
                        }
                    }
                }
                PasteMethod::Type => {
                    if let Some(p) = paster.as_mut() {
                        if let Err(e) = p.type_text(&tr.text) {
                            eprintln!("warning: typing failed: {e}\n  transcript was printed above");
                        }
                    }
                }
                PasteMethod::Off => {}
            }
        }
        Err(e) => eprintln!("error: transcription failed: {e}"),
    }
    #[cfg(feature = "smooth-local")]
    smooth::idle();
    pill::idle();
}
