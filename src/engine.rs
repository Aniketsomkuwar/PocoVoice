//! Safe wrapper around the TinyASR C API: model loading, language
//! detection (tinylid) and full-context file transcription.

use crate::ffi::*;
use serde::Deserialize;
use std::ffi::{c_char, CStr, CString};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum LangMode {
    /// Pick the language per recording with tinylid, among this model's languages.
    Auto,
    /// Use this language code when the model supports it; otherwise fall back to Auto.
    Fixed(String),
}

#[derive(Debug, Clone)]
pub struct EngineOptions {
    pub model_path: PathBuf,
    pub vad_path: PathBuf,
    pub para_path: Option<PathBuf>,
    pub tinylid_path: Option<PathBuf>,
    pub lang: LangMode,
    pub beam: u32,
    pub threads: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct Word {
    text: String,
    #[serde(default)]
    start: f32,
    #[serde(default)]
    end: f32,
    /// True when this word has no space before it (CJK characters, Khmer
    /// syllables, paragraph-break markers).
    #[serde(default)]
    join: bool,
}

pub struct Transcript {
    pub text: String,
    /// Language actually used ("" if nothing was recognised).
    pub lang: String,
    /// tinylid probability, when automatic detection was used.
    pub lang_prob: Option<f32>,
    pub decode_time: Duration,
}

struct FileHandle(*mut tinyasr_file);
impl Drop for FileHandle {
    fn drop(&mut self) {
        unsafe { tinyasr_file_free(self.0) };
    }
}

struct LidHandle {
    ptr: *mut tinylid_model,
}
impl Drop for LidHandle {
    fn drop(&mut self) {
        unsafe { tinylid_free(self.ptr) };
    }
}

pub struct AsrEngine {
    models: *mut tinyasr_models,
    langs: Vec<String>,
    lid: Option<LidHandle>,
    lang_mode: LangMode,
    beam: u32,
}

fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
    }
}

fn err_text(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn path_to_cstring(path: &std::path::Path) -> Result<CString, String> {
    let s = path
        .to_str()
        .ok_or_else(|| format!("path is not valid UTF-8: {}", path.display()))?;
    CString::new(s).map_err(|_| format!("path contains a NUL byte: {}", path.display()))
}

impl AsrEngine {
    pub fn load(opts: &EngineOptions) -> Result<Self, String> {
        let c_model = path_to_cstring(&opts.model_path)?;
        let c_vad = path_to_cstring(&opts.vad_path)?;
        let mut err = [0 as c_char; 512];
        let models = unsafe {
            tinyasr_load_file(c_model.as_ptr(), c_vad.as_ptr(), err.as_mut_ptr(), err.len())
        };
        if models.is_null() {
            let msg = err_text(&err);
            let mut hint = String::new();
            if !opts.model_path.is_file() {
                hint.push_str(&format!("\n  model file not found: {}", opts.model_path.display()));
            }
            if !opts.vad_path.is_file() {
                hint.push_str(&format!(
                    "\n  VAD file not found: {} (run: pocovoice models install <ID>)",
                    opts.vad_path.display()
                ));
            }
            return Err(format!(
                "failed to load TinyASR model '{}': {}{}",
                opts.model_path.display(),
                if msg.is_empty() { "unknown error" } else { &msg },
                hint
            ));
        }

        // `engine` now owns `models`; dropping it frees the models on error.
        let mut engine = AsrEngine {
            models,
            langs: Vec::new(),
            lid: None,
            lang_mode: opts.lang.clone(),
            beam: opts.beam.max(1),
        };

        let n = unsafe { tinyasr_lang_count(engine.models) };
        for i in 0..n {
            let p = unsafe { tinyasr_lang(engine.models, i) };
            let code = cstr_to_string(p);
            if !code.is_empty() {
                engine.langs.push(code);
            }
        }

        unsafe { tinyasr_set_threads(engine.models, opts.threads.max(1)) };

        if let Some(para) = &opts.para_path {
            if para.is_file() {
                let c_para = path_to_cstring(para)?;
                let ok = unsafe {
                    tinyasr_set_para_file(engine.models, c_para.as_ptr(), err.as_mut_ptr(), err.len())
                };
                if ok == 0 {
                    eprintln!(
                        "warning: paragraph model '{}' was not loaded: {}",
                        para.display(),
                        err_text(&err)
                    );
                }
            } else {
                eprintln!("warning: paragraph model not found: {}", para.display());
            }
        }

        // Spoken language identification. Loaded whenever available: even with
        // a fixed --lang it provides the fallback when the selected model does
        // not support that language.
        if let Some(lid_path) = &opts.tinylid_path {
            if lid_path.is_file() {
                let model_bytes = fs::read(lid_path)
                    .map_err(|e| format!("cannot read {}: {e}", lid_path.display()))?;
                let vad_bytes = fs::read(&opts.vad_path)
                    .map_err(|e| format!("cannot read {}: {e}", opts.vad_path.display()))?;
                let ptr = unsafe { tinylid_load(model_bytes.as_ptr(), model_bytes.len()) };
                if ptr.is_null() {
                    eprintln!(
                        "warning: could not load the language identification model {}",
                        lid_path.display()
                    );
                } else {
                    let lid = LidHandle { ptr };
                    let r = unsafe { tinylid_set_vad(lid.ptr, vad_bytes.as_ptr(), vad_bytes.len()) };
                    if r != 0 {
                        eprintln!("warning: could not attach Silero VAD to tinylid");
                    } else {
                        unsafe { tinylid_set_threads(lid.ptr, opts.threads.max(1)) };
                        engine.lid = Some(lid);
                    }
                }
            } else if matches!(opts.lang, LangMode::Auto) && engine.langs.len() > 1 {
                eprintln!(
                    "warning: {} not found; automatic language detection unavailable",
                    lid_path.display()
                );
            }
        } else if matches!(opts.lang, LangMode::Auto) && engine.langs.len() > 1 {
            eprintln!("warning: no tinylid.bin file; automatic language detection unavailable");
        }

        if matches!(engine.lang_mode, LangMode::Auto) && engine.lid.is_none() && engine.langs.len() > 1 {
            return Err(format!(
                "automatic language detection needs tinylid.bin in the models folder\n  (run: pocovoice models install <ID>), or pass --lang <CODE>.\n  This model supports: {}",
                engine.langs.join(", ")
            ));
        }

        if let LangMode::Fixed(code) = &engine.lang_mode {
            if !engine.langs.iter().any(|l| l.eq_ignore_ascii_case(code)) {
                eprintln!(
                    "warning: language '{}' is not one of this model's languages ({})",
                    code,
                    engine.langs.join(", ")
                );
                if engine.lid.is_none() && engine.langs.len() > 1 {
                    return Err(format!(
                        "language '{}' is not supported by this model (supports: {}) and no tinylid.bin is available to pick another",
                        code,
                        engine.langs.join(", ")
                    ));
                }
            }
        }

        Ok(engine)
    }

    pub fn languages(&self) -> &[String] {
        &self.langs
    }

    /// Detect the spoken language among this model's languages.
    /// Ok(None): no speech, or detection is unavailable.
    fn detect_language(&self, pcm: &[f32]) -> Result<Option<(String, f32)>, String> {
        let Some(lid) = &self.lid else {
            return Ok(None);
        };
        if pcm.is_empty() || self.langs.is_empty() {
            return Ok(None);
        }
        let candidates = self.langs.join(",");
        let c_cand = CString::new(candidates).map_err(|e| e.to_string())?;
        let mut out = [0 as c_char; 64];
        let mut prob: f32 = 0.0;
        let r = unsafe {
            tinylid_detect(
                lid.ptr,
                pcm.as_ptr(),
                pcm.len(),
                c_cand.as_ptr(),
                out.as_mut_ptr(),
                out.len(),
                &mut prob,
            )
        };
        match r {
            1 => {
                let s = cstr_to_string(out.as_ptr());
                if s.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some((s, prob)))
                }
            }
            0 => Ok(None),
            _ => Err("language detection failed".to_string()),
        }
    }

    /// Decide which language to recognise in.
    /// Ok(None) means "no speech" (when tinylid ran and found none).
    fn choose_language(&self, pcm: &[f32]) -> Result<Option<(String, Option<f32>)>, String> {
        if self.langs.is_empty() {
            return Err("this model reports no languages".to_string());
        }
        if let LangMode::Fixed(code) = &self.lang_mode {
            if let Some(found) = self.langs.iter().find(|l| l.eq_ignore_ascii_case(code)) {
                return Ok(Some((found.clone(), None)));
            }
            // The chosen model does not support the configured language: fall back.
            if self.lid.is_some() {
                if let Some((l, p)) = self.detect_language(pcm)? {
                    return Ok(Some((l, Some(p))));
                }
                return Ok(None);
            }
            if self.langs.len() == 1 {
                return Ok(Some((self.langs[0].clone(), None)));
            }
            return Err(format!(
                "language '{}' is not supported by this model (supports: {})",
                code,
                self.langs.join(", ")
            ));
        }

        // Auto
        if self.lid.is_some() {
            return match self.detect_language(pcm)? {
                Some((l, p)) => Ok(Some((l, Some(p)))),
                None => Ok(None),
            };
        }
        if self.langs.len() == 1 {
            return Ok(Some((self.langs[0].clone(), None)));
        }
        if pcm.is_empty() {
            return Ok(None);
        }
        Err(format!(
            "automatic language detection is unavailable (tinylid.bin missing). Pass --lang <CODE>; this model supports: {}",
            self.langs.join(", ")
        ))
    }

    /// Transcribe 16 kHz mono float audio (full-context second pass).
    pub fn transcribe(&self, pcm_16k: &[f32]) -> Result<Transcript, String> {
        let started = Instant::now();
        if pcm_16k.is_empty() {
            return Ok(Transcript {
                text: String::new(),
                lang: String::new(),
                lang_prob: None,
                decode_time: started.elapsed(),
            });
        }
        let Some((lang, lang_prob)) = self.choose_language(pcm_16k)? else {
            return Ok(Transcript {
                text: String::new(),
                lang: String::new(),
                lang_prob: None,
                decode_time: started.elapsed(),
            });
        };
        let c_lang = CString::new(lang.clone()).map_err(|e| e.to_string())?;
        let mut err = [0 as c_char; 512];
        let f = unsafe {
            tinyasr_file_new(
                self.models,
                c_lang.as_ptr(),
                self.beam,
                err.as_mut_ptr(),
                err.len(),
            )
        };
        if f.is_null() {
            return Err(format!(
                "could not start transcription in language '{lang}': {}",
                err_text(&err)
            ));
        }
        let handle = FileHandle(f);
        unsafe {
            tinyasr_file_push(handle.0, pcm_16k.as_ptr(), pcm_16k.len());
            tinyasr_file_finish(handle.0);
        }
        let mut words: Vec<Word> = Vec::new();
        loop {
            let ptr = unsafe { tinyasr_file_next(handle.0) };
            if ptr.is_null() {
                break;
            }
            let json = cstr_to_string(ptr);
            let piece: Vec<Word> = serde_json::from_str(&json)
                .map_err(|e| format!("invalid transcript data from TinyASR: {e}"))?;
            words.extend(piece);
        }
        Ok(Transcript {
            text: join_words(&words),
            lang,
            lang_prob,
            decode_time: started.elapsed(),
        })
    }
}

impl Drop for AsrEngine {
    fn drop(&mut self) {
        self.lid = None;
        if !self.models.is_null() {
            let m = std::mem::replace(&mut self.models, std::ptr::null_mut());
            unsafe { tinyasr_free(m) };
        }
    }
}

/// Join TinyASR words: a space goes between words unless the word is marked
/// `join` (CJK/Khmer units, paragraph breaks) or text already ends with
/// whitespace/newline.
fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        let t = w.text.as_str();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() && !w.join {
            let last = out.chars().last();
            let need_space = !matches!(last, Some('\n') | Some(' ') | Some('\t'))
                && !t.starts_with('\n')
                && !t.starts_with(' ')
                && !t.starts_with('\t');
            if need_space {
                out.push(' ');
            }
        }
        out.push_str(t);
    }
    out.trim().to_string()
}
