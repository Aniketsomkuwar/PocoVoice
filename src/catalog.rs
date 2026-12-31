//! Built-in model catalog and installer.
//!
//! Models are TinyASR `.tzf` packs. They are downloaded from Hugging Face with
//! `curl`, decompressed with `flate2`, and stored as `<models_dir>/<id>.tzf`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct ModelEntry {
    /// Stable id; also the file stem of the installed `.tzf`.
    pub id: &'static str,
    pub title: &'static str,
    pub languages: &'static str,
    /// Hugging Face repo, e.g. `TelegramMessenger/TinyASR`.
    pub repo: &'static str,
    /// Path of the model file inside the repo.
    pub model_file: &'static str,
    pub model_gzip: bool,
    pub note: &'static str,
}

const HF_BASE: &str = "https://huggingface.co";

macro_rules! tzf {
    ($id:literal, $title:literal, $langs:literal) => {
        ModelEntry {
            id: $id,
            title: $title,
            languages: $langs,
            repo: "TelegramMessenger/TinyASR",
            model_file: concat!("models/", $id, ".tzf.gz"),
            model_gzip: true,
            note: "",
        }
    };
}

pub static CATALOG: &[ModelEntry] = &[
    tzf!(
        "en-es-it-pt",
        "English / Spanish / Italian / Portuguese",
        "en, es, it, pt"
    ),
    ModelEntry {
        id: "tinyasr.blood",
        title: "TinyASR Blood (English / Spanish / Italian / Portuguese)",
        languages: "en, es, it, pt",
        repo: "mahimairaja/tinyasr.blood",
        model_file: "en-es-it-pt.tzf.gz",
        model_gzip: true,
        note: "from mahimairaja/tinyasr.blood",
    },
    tzf!("am", "Amharic", "am"),
    tzf!("ar", "Arabic", "ar"),
    tzf!("be", "Belarusian", "be"),
    tzf!(
        "bg-sr-hr-bs-sl-mk",
        "Bulgarian / Serbian / Croatian / Bosnian / Slovenian / Macedonian",
        "bg, sr, hr, bs, sl, mk"
    ),
    tzf!("bn", "Bengali", "bn"),
    tzf!("el", "Greek", "el"),
    tzf!("en-fa", "English / Persian", "en, fa"),
    tzf!("en-km", "English / Khmer", "en, km"),
    tzf!("en-ru-uk", "English / Russian / Ukrainian", "en, ru, uk"),
    tzf!("fa", "Persian", "fa"),
    tzf!("fr-de", "French / German", "fr, de"),
    tzf!(
        "gu-bn-pa-si-or-as",
        "Gujarati / Bengali / Punjabi / Sinhala / Odia / Assamese",
        "gu, bn, pa, si, or, as"
    ),
    tzf!("he", "Hebrew", "he"),
    tzf!("hi-mr-ur", "Hindi / Marathi / Urdu", "hi, mr, ur"),
    tzf!("hu-fi-et", "Hungarian / Finnish / Estonian", "hu, fi, et"),
    tzf!("id-ms", "Indonesian / Malay", "id, ms"),
    tzf!("ja", "Japanese", "ja"),
    tzf!("ka-hy", "Georgian / Armenian", "ka, hy"),
    tzf!("kk-ky", "Kazakh / Kyrgyz", "kk, ky"),
    tzf!("ko", "Korean", "ko"),
    tzf!("ku", "Kurdish (Kurmanji / Sorani)", "ku-Kurmanji, ku-Sorani"),
    tzf!("lt-lv", "Lithuanian / Latvian", "lt, lv"),
    tzf!("mn", "Mongolian", "mn"),
    tzf!("my", "Burmese", "my"),
    tzf!(
        "nl-sv-no-da-is-af",
        "Dutch / Swedish / Norwegian / Danish / Icelandic / Afrikaans",
        "nl, sv, no, da, is, af"
    ),
    tzf!("pl-cs-sk", "Polish / Czech / Slovak", "pl, cs, sk"),
    tzf!("ro-sq", "Romanian / Albanian", "ro, sq"),
    tzf!(
        "ta-te-kn-ml",
        "Tamil / Telugu / Kannada / Malayalam",
        "ta, te, kn, ml"
    ),
    tzf!("tg", "Tajik", "tg"),
    tzf!("th-lo", "Thai / Lao", "th, lo"),
    tzf!("tk", "Turkmen", "tk"),
    tzf!("tr-az", "Turkish / Azerbaijani", "tr, az"),
    tzf!("tt-ba", "Tatar / Bashkir", "tt, ba"),
    tzf!("uz", "Uzbek (Latin / Cyrillic / Mixed)", "uz-Latn, uz-Cyrl"),
    tzf!("vi", "Vietnamese", "vi"),
    tzf!("yue", "Cantonese", "yue"),
    tzf!("zh", "Chinese (Simplified / Traditional)", "zh"),
];

/// Shared support files, always fetched from the official TelegramMessenger repo.
/// (local file name, path inside repo, is gzip)
pub const SHARED_FILES: &[(&str, &str, bool)] = &[
    ("silero_vad.onnx", "models/silero_vad.onnx.gz", true),
    ("tinylid.bin", "models/tinylid.bin.gz", true),
    ("tinypar.tpar", "models/tinypar.tpar.gz", true),
];

pub fn find(id: &str) -> Option<&'static ModelEntry> {
    CATALOG.iter().find(|e| e.id.eq_ignore_ascii_case(id))
}

pub fn model_url(entry: &ModelEntry) -> String {
    format!("{}/{}/resolve/main/{}", HF_BASE, entry.repo, entry.model_file)
}

pub fn shared_url(repo_path: &str) -> String {
    format!("{}/TelegramMessenger/TinyASR/resolve/main/{}", HF_BASE, repo_path)
}

pub fn model_path(models_dir: &Path, id: &str) -> PathBuf {
    models_dir.join(format!("{id}.tzf"))
}

/// Ids of models installed in `models_dir` (sorted, file stems of `*.tzf`).
pub fn installed_ids(models_dir: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    if let Ok(rd) = fs::read_dir(models_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension()
                .map(|e| e.eq_ignore_ascii_case("tzf"))
                .unwrap_or(false)
            {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    ids.push(stem.to_string());
                }
            }
        }
    }
    ids.sort();
    ids
}

fn curl_download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    println!("  downloading {url}");
    let status = Command::new("curl")
        .args(["-L", "--fail", "--silent", "--show-error", "--retry", "3", "-o"])
        .arg(dest)
        .arg(url)
        .status()
        .map_err(|e| format!("could not launch curl (needed to download models): {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(dest);
        return Err(format!("download failed: {url}"));
    }
    Ok(())
}

fn gunzip_file(src: &Path, dest: &Path) -> Result<(), String> {
    let input = fs::File::open(src).map_err(|e| format!("cannot open {}: {e}", src.display()))?;
    let mut decoder = flate2::read::GzDecoder::new(std::io::BufReader::new(input));
    let out = fs::File::create(dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    let mut writer = std::io::BufWriter::new(out);
    std::io::copy(&mut decoder, &mut writer)
        .map_err(|e| format!("cannot decompress {}: {e}", src.display()))?;
    writer.flush().map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
    Ok(())
}

/// Download `url` to `dest`, gunzipping it on the way if `gzip` is true.
/// Does nothing if `dest` already exists.
pub fn download_file(url: &str, dest: &Path, gzip: bool) -> Result<(), String> {
    if dest.exists() {
        println!("  already present: {}", dest.display());
        return Ok(());
    }
    let tmp = dest.with_extension("download.tmp");
    curl_download(url, &tmp)?;
    let result = if gzip {
        let r = gunzip_file(&tmp, dest);
        let _ = fs::remove_file(&tmp);
        r
    } else {
        fs::rename(&tmp, dest).map_err(|e| format!("cannot move download into place: {e}"))
    };
    result?;
    println!("  saved {}", dest.display());
    Ok(())
}

/// Make sure the shared files (Silero VAD, tinylid, tinypar) exist in `models_dir`.
pub fn ensure_shared(models_dir: &Path) -> Result<(), String> {
    for (name, repo_path, gzip) in SHARED_FILES {
        let dest = models_dir.join(name);
        if !dest.exists() {
            println!("Installing shared file {name}...");
            download_file(&shared_url(repo_path), &dest, *gzip)?;
        }
    }
    Ok(())
}

/// Download a catalog model (and shared files if missing) into `models_dir`.
/// Returns the installed `.tzf` path.
pub fn install(id: &str, models_dir: &Path, force: bool) -> Result<PathBuf, String> {
    let entry = find(id).ok_or_else(|| {
        format!("unknown model '{id}'. Run 'pocovoice models list' to see the available ids.")
    })?;
    fs::create_dir_all(models_dir).map_err(|e| format!("cannot create {}: {e}", models_dir.display()))?;
    let dest = model_path(models_dir, entry.id);
    if dest.exists() && !force {
        println!("Model '{}' is already installed at {}", entry.id, dest.display());
    } else {
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        println!(
            "Installing model '{}' — {} (from {})...",
            entry.id, entry.title, entry.repo
        );
        if let Err(e) = download_file(&model_url(entry), &dest, entry.model_gzip) {
            let _ = fs::remove_file(&dest);
            return Err(e);
        }
    }
    ensure_shared(models_dir)?;
    Ok(dest)
}

pub fn remove(id: &str, models_dir: &Path) -> Result<(), String> {
    let dest = model_path(models_dir, id);
    if !dest.exists() {
        return Err(format!("model '{id}' is not installed in {}", models_dir.display()));
    }
    fs::remove_file(&dest).map_err(|e| format!("cannot remove {}: {e}", dest.display()))?;
    println!("Removed {}", dest.display());
    Ok(())
}
