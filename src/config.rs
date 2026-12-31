//! Persistent user configuration (`config.json`) and config/data directories.

use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    /// Selected model: an installed model id (file stem in models dir) or a path.
    #[serde(default)]
    pub model: Option<String>,
    /// "auto" or a language code.
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub hotkey: Option<String>,
    /// Cycle-model hotkey; "none" disables.
    #[serde(default)]
    pub cycle_hotkey: Option<String>,
    /// "toggle" or "hold".
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub beam: Option<u32>,
    #[serde(default)]
    pub threads: Option<u32>,
    /// Show the built-in status pill while recording (default: true).
    #[serde(default)]
    pub pill: Option<bool>,
}

pub fn config_dir() -> PathBuf {
    if let Ok(x) = env::var("TINYASR_DICTATE_CONFIG_DIR") {
        if !x.is_empty() {
            return PathBuf::from(x);
        }
    }
    config_dir_os()
}

#[cfg(windows)]
fn config_dir_os() -> PathBuf {
    match (env::var("APPDATA"), env::var("USERPROFILE")) {
        (Ok(a), _) if !a.is_empty() => PathBuf::from(a).join("pocovoice"),
        (_, Ok(h)) if !h.is_empty() => PathBuf::from(h).join("AppData").join("Roaming").join("pocovoice"),
        _ => PathBuf::from(".pocovoice"),
    }
}

#[cfg(target_os = "macos")]
fn config_dir_os() -> PathBuf {
    match env::var("HOME") {
        Ok(h) if !h.is_empty() => PathBuf::from(h)
            .join("Library")
            .join("Application Support")
            .join("pocovoice"),
        _ => PathBuf::from(".pocovoice"),
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn config_dir_os() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("pocovoice");
        }
    }
    match env::var("HOME") {
        Ok(h) if !h.is_empty() => PathBuf::from(h).join(".config").join("pocovoice"),
        _ => PathBuf::from(".pocovoice"),
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// Models directory when none is given on the command line or in the environment.
pub fn default_models_dir() -> PathBuf {
    config_dir().join("models")
}

pub fn load_config() -> Config {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(s) => match serde_json::from_str::<Config>(&s) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("warning: ignoring invalid config {}: {e}", path.display());
                Config::default()
            }
        },
        Err(_) => Config::default(),
    }
}

pub fn save_config(cfg: &Config) -> Result<PathBuf, String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let path = config_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}
