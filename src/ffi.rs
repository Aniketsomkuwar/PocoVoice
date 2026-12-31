//! Raw FFI bindings to TinyASR's C API.
//!
//! These match `include/tinyasr.h` and `include/tinylid.h` from
//! <https://github.com/dkaraush/tinyasr>. The symbols come from the `tinyasr`
//! crate (built with the `c-api` feature), linked as a normal Cargo dependency.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_float, c_int};

/// Opaque handles owned by the TinyASR library.
#[repr(C)]
pub struct tinyasr_models {
    _private: [u8; 0],
}
#[repr(C)]
pub struct tinyasr_file {
    _private: [u8; 0],
}
#[repr(C)]
pub struct tinylid_model {
    _private: [u8; 0],
}

extern "C" {
    // ---- tinyasr.h ----
    pub fn tinyasr_version() -> u32;

    pub fn tinyasr_load_file(
        asr_path: *const c_char,
        vad_path: *const c_char,
        err: *mut c_char,
        err_len: usize,
    ) -> *mut tinyasr_models;

    pub fn tinyasr_set_para_file(
        m: *mut tinyasr_models,
        para_path: *const c_char,
        err: *mut c_char,
        err_len: usize,
    ) -> c_int;

    pub fn tinyasr_free(m: *mut tinyasr_models);
    pub fn tinyasr_chunk_ms(m: *const tinyasr_models) -> u32;
    pub fn tinyasr_lang_count(m: *const tinyasr_models) -> u32;
    pub fn tinyasr_lang(m: *const tinyasr_models, i: u32) -> *const c_char;
    pub fn tinyasr_set_threads(m: *mut tinyasr_models, threads: u32);

    pub fn tinyasr_file_new(
        m: *const tinyasr_models,
        lang: *const c_char,
        beam: u32,
        err: *mut c_char,
        err_len: usize,
    ) -> *mut tinyasr_file;

    pub fn tinyasr_file_set_context(
        f: *mut tinyasr_file,
        title: *const c_char,
        description: *const c_char,
        caption: *const c_char,
        score: c_float,
    );

    pub fn tinyasr_file_push(f: *mut tinyasr_file, pcm: *const c_float, n: usize);
    pub fn tinyasr_file_finish(f: *mut tinyasr_file);
    pub fn tinyasr_file_next(f: *mut tinyasr_file) -> *const c_char;
    pub fn tinyasr_file_progress(f: *const tinyasr_file) -> c_float;
    pub fn tinyasr_file_position(f: *const tinyasr_file) -> c_float;
    pub fn tinyasr_file_free(f: *mut tinyasr_file);

    // ---- tinylid.h (spoken language identification) ----
    pub fn tinylid_load(model: *const u8, len: usize) -> *mut tinylid_model;
    pub fn tinylid_free(m: *mut tinylid_model);
    pub fn tinylid_num_languages(m: *const tinylid_model) -> u32;
    pub fn tinylid_language(m: *const tinylid_model, i: u32) -> *const c_char;
    pub fn tinylid_set_threads(m: *mut tinylid_model, threads: u32);
    pub fn tinylid_set_vad(m: *mut tinylid_model, vad: *const u8, len: usize) -> i32;
    pub fn tinylid_detect(
        m: *const tinylid_model,
        audio: *const c_float,
        n: usize,
        candidates: *const c_char,
        lang_out: *mut c_char,
        lang_len: usize,
        p_out: *mut c_float,
    ) -> i32;
}
