//! Built-in status pill: a black capsule with a blood-red listening wave that
//! pops up at the bottom centre of the screen (above the taskbar) while the
//! dictation key is held, then a red spinner while the model transcribes.
//!
//! It is a Win32 layered window — topmost, click-through, never takes focus —
//! drawn on its own thread into a 32-bit canvas. When hidden the thread sleeps
//! on a channel, so it costs nothing while idle.
//!
//! Turn it off with `--pill off` or `"pill": "off"` in `config.json`.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

enum Cmd {
    Listening {
        buffer: Arc<Mutex<Vec<f32>>>,
        rate: u32,
    },
    Transcribing,
    Idle,
}

static TX: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);

fn send(cmd: Cmd) {
    if let Ok(guard) = TX.lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(cmd);
        }
    }
}

/// Start the pill thread. With `false`, every call below does nothing.
pub fn init(enabled: bool) {
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
    #[cfg(windows)]
    {
        if !enabled {
            return;
        }
        let mut guard = match TX.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *guard = Some(tx);
        drop(guard);
        let _ = thread::Builder::new()
            .name("pocovoice-pill".into())
            .spawn(move || win::run(rx));
    }
}

/// The dictation key went down: show the listening pill and its live wave.
pub fn start_recording(buffer: Arc<Mutex<Vec<f32>>>, rate: u32) {
    send(Cmd::Listening { buffer, rate });
}

/// Recording stopped: show the spinner while the model works.
pub fn transcribing() {
    send(Cmd::Transcribing);
}

/// Nothing is going on: hide the pill (the spinner stays at least a moment so it can be seen).
pub fn idle() {
    send(Cmd::Idle);
}

/// Five bar heights (0..1) for the last ~150 ms of audio, oldest first.
pub(crate) fn levels_from(buffer: &Arc<Mutex<Vec<f32>>>, rate: usize) -> [f32; 5] {
    let buf = match buffer.lock() {
        Ok(b) => b,
        Err(p) => p.into_inner(),
    };
    let n = buf.len();
    let win = (rate / 32).max(64);
    let mut out = [0.0f32; 5];
    if n < win {
        return out;
    }
    for (i, slot) in out.iter_mut().enumerate() {
        let end = n.saturating_sub((4 - i) * win);
        let start = end.saturating_sub(win);
        if end > start {
            let rms = (buf[start..end].iter().map(|s| s * s).sum::<f32>() / (end - start) as f32)
                .sqrt();
            *slot = (rms * 14.0).cbrt().clamp(0.0, 1.0);
        }
    }
    out
}

#[cfg(windows)]
mod win {
    use super::{levels_from, Cmd};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use std::sync::mpsc::{Receiver, TryRecvError};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GetDC,
        ReleaseDC, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER,
        ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CALCRECT, DT_LEFT, DT_NOPREFIX,
        DT_SINGLELINE, FF_DONTCARE, FW_SEMIBOLD, HDC, HGDIOBJ, OUT_TT_PRECIS, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        GetDpiForSystem, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, RegisterClassExW, ShowWindow, SystemParametersInfoW,
        UpdateLayeredWindow, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNA,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, WNDCLASSEXW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    type Rgb = (f32, f32, f32);

    // Palette: obsidian black capsule, blood-red highlights.
    const BODY: Rgb = (0.043, 0.024, 0.024);
    const BORDER: Rgb = (0.55, 0.10, 0.10);
    const GLOW: Rgb = (0.86, 0.15, 0.15);
    const BLOOD: Rgb = (0.94, 0.27, 0.27); // #ef4444
    const HOT: Rgb = (0.97, 0.44, 0.44); // #f87171
    const DEEP: Rgb = (0.56, 0.10, 0.10); // #8f1a1a
    const TRACK: Rgb = (0.27, 0.08, 0.08);
    const TEXT: Rgb = (0.96, 0.93, 0.93);

    // Logical layout (scaled by the display DPI).
    const PILL_W: f32 = 224.0;
    const PILL_H: f32 = 48.0;
    const MARGIN: f32 = 22.0; // room around the capsule for its glow
    const GAP: f32 = 12.0; // distance above the taskbar
    const MIN_LOADING_MS: u64 = 550;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Hidden,
        Listening,
        Transcribing,
    }

    /// The pill's own thread: owns the window, sleeps when hidden, paints ~60 fps when visible.
    pub fn run(rx: Receiver<Cmd>) {
        unsafe {
            let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let mut overlay = match Overlay::new() {
            Some(o) => o,
            None => return,
        };
        let mut mode = Mode::Hidden;
        let mut buffer: Option<(Arc<Mutex<Vec<f32>>>, u32)> = None;
        let mut levels = [0f32; 5];
        let mut since = Instant::now();
        let mut loading_since = Instant::now();
        let mut hide_at: Option<Instant> = None;

        loop {
            if mode == Mode::Hidden {
                overlay.hide();
                match rx.recv() {
                    Ok(Cmd::Listening { buffer: b, rate }) => {
                        buffer = Some((b, rate));
                        levels = [0.0; 5];
                        since = Instant::now();
                        hide_at = None;
                        mode = Mode::Listening;
                    }
                    Ok(Cmd::Transcribing) => {
                        loading_since = Instant::now();
                        hide_at = None;
                        mode = Mode::Transcribing;
                    }
                    Ok(Cmd::Idle) => {}
                    Err(_) => break,
                }
                continue;
            }

            // Commands that arrived while the pill is on screen.
            let mut hide_now = false;
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Listening { buffer: b, rate }) => {
                        if mode != Mode::Listening {
                            since = Instant::now();
                        }
                        buffer = Some((b, rate));
                        hide_at = None;
                        mode = Mode::Listening;
                    }
                    Ok(Cmd::Transcribing) => {
                        if mode != Mode::Transcribing {
                            loading_since = Instant::now();
                        }
                        hide_at = None;
                        mode = Mode::Transcribing;
                    }
                    Ok(Cmd::Idle) => {
                        if mode == Mode::Transcribing {
                            // Keep the spinner up long enough to be noticed.
                            let min = loading_since + Duration::from_millis(MIN_LOADING_MS);
                            hide_at = Some(min.max(Instant::now()));
                        } else {
                            hide_now = true;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        hide_now = true;
                        break;
                    }
                }
            }
            if hide_now {
                mode = Mode::Hidden;
                continue;
            }
            if let Some(t) = hide_at {
                if Instant::now() >= t {
                    mode = Mode::Hidden;
                    continue;
                }
            }

            if mode == Mode::Listening {
                if let Some((b, rate)) = &buffer {
                    let target = levels_from(b, (*rate).max(1) as usize);
                    for i in 0..5 {
                        levels[i] += (target[i] - levels[i]) * 0.35;
                    }
                }
            }
            let t = since.elapsed().as_secs_f32();
            overlay.frame(mode, t, &levels);
            thread::sleep(Duration::from_millis(16));
        }
        overlay.hide();
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn dib_info(w: i32, h: i32) -> BITMAPINFO {
        BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    struct TextMask {
        w: usize,
        h: usize,
        cov: Vec<u8>,
    }

    struct Masks {
        listening: TextMask,
        transcribing: TextMask,
    }

    impl Masks {
        fn new(scale: f32) -> Masks {
            let px = (14.0 * scale).round().max(9.0) as i32;
            Masks {
                listening: text_mask("Listening", px),
                transcribing: text_mask("Transcribing", px),
            }
        }
    }

    /// Rasterise a label once with GDI (grayscale antialiasing) and keep only the coverage mask.
    fn text_mask(label: &str, px: i32) -> TextMask {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let face = wide("Segoe UI");
            let font = CreateFontW(
                -px,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                FF_DONTCARE.0 as u32,
                PCWSTR(face.as_ptr()),
            );
            let old_font = SelectObject(dc, HGDIOBJ(font.0));
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            SetBkMode(dc, TRANSPARENT);
            let mut wtxt: Vec<u16> = label.encode_utf16().collect();
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            DrawTextW(
                dc,
                &mut wtxt,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX | DT_LEFT,
            );
            let w = ((rc.right - rc.left).max(1) + 2) as usize;
            let h = ((rc.bottom - rc.top).max(1) + 2) as usize;
            let mut cov = vec![0u8; w * h];
            let bmi = dib_info(w as i32, h as i32);
            let mut raw: *mut c_void = null_mut();
            if let Ok(dib) =
                CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut raw, None, 0)
            {
                let old_bmp = SelectObject(dc, HGDIOBJ(dib.0));
                let mut rc2 = RECT {
                    left: 0,
                    top: 0,
                    right: w as i32,
                    bottom: h as i32,
                };
                DrawTextW(
                    dc,
                    &mut wtxt,
                    &mut rc2,
                    DT_SINGLELINE | DT_NOPREFIX | DT_LEFT,
                );
                let src = std::slice::from_raw_parts(raw as *const u32, w * h);
                for (dst, p) in cov.iter_mut().zip(src.iter()) {
                    // White glyphs on black: the red channel is the coverage.
                    *dst = (*p & 0xFF) as u8;
                }
                SelectObject(dc, old_bmp);
                let _ = DeleteObject(HGDIOBJ(dib.0));
            }
            SelectObject(dc, old_font);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = DeleteDC(dc);
            TextMask { w, h, cov }
        }
    }

    struct Overlay {
        hwnd: HWND,
        w: i32,
        h: i32,
        scale: f32,
        mem_dc: HDC,
        bits: *mut u32,
        shown: bool,
        masks: Masks,
        canvas: Vec<[f32; 4]>,
        out: Vec<u32>,
    }

    impl Overlay {
        fn new() -> Option<Overlay> {
            unsafe {
                let hmodule = GetModuleHandleW(None).ok()?;
                let hinst = HINSTANCE(hmodule.0);
                let class = wide("PocoVoiceStatusPill");
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(wndproc),
                    hInstance: hinst,
                    lpszClassName: PCWSTR(class.as_ptr()),
                    ..Default::default()
                };
                RegisterClassExW(&wc);
                let scale = (GetDpiForSystem() as f32 / 96.0).clamp(1.0, 4.0);
                let w = ((PILL_W + 2.0 * MARGIN) * scale).round() as i32;
                let h = ((PILL_H + 2.0 * MARGIN) * scale).round() as i32;
                let title = wide("PocoVoice");
                let hwnd = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE,
                    PCWSTR(class.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_POPUP,
                    0,
                    0,
                    w,
                    h,
                    None,
                    None,
                    Some(hinst),
                    None,
                )
                .ok()?;
                let mem_dc = CreateCompatibleDC(None);
                let bmi = dib_info(w, h);
                let mut raw: *mut c_void = null_mut();
                let dib =
                    CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut raw, None, 0).ok()?;
                SelectObject(mem_dc, HGDIOBJ(dib.0));
                let masks = Masks::new(scale);
                Some(Overlay {
                    hwnd,
                    w,
                    h,
                    scale,
                    mem_dc,
                    bits: raw as *mut u32,
                    shown: false,
                    masks,
                    canvas: vec![[0.0; 4]; (w * h) as usize],
                    out: vec![0u32; (w * h) as usize],
                })
            }
        }

        fn frame(&mut self, mode: Mode, t: f32, levels: &[f32; 5]) {
            for p in self.canvas.iter_mut() {
                *p = [0.0; 4];
            }
            self.draw_chrome();
            match mode {
                Mode::Listening => self.draw_listening(t, levels),
                Mode::Transcribing => self.draw_transcribing(t),
                Mode::Hidden => {}
            }
            for (o, p) in self.out.iter_mut().zip(self.canvas.iter()) {
                let a = (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                let r = (p[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                let g = (p[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                let b = (p[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                *o = b | (g << 8) | (r << 16) | (a << 24);
            }
            self.present();
        }

        /// Soft red glow, black capsule and a thin red border — drawn with signed distances.
        fn draw_chrome(&mut self) {
            let w = self.w as usize;
            let h = self.h as usize;
            let s = self.scale;
            let cx = w as f32 * 0.5;
            let cy = (MARGIN + PILL_H * 0.5) * s;
            let hw = PILL_W * 0.5 * s;
            let hh = PILL_H * 0.5 * s;
            let rad = PILL_H * 0.5 * s;
            let border = (1.25 * s).max(1.0);
            let glow_r = MARGIN * s;
            for py in 0..h {
                for px in 0..w {
                    let x = px as f32 + 0.5;
                    let y = py as f32 + 0.5;
                    let d = sd_round_rect(x, y, cx, cy, hw, hh, rad);
                    let dst = &mut self.canvas[py * w + px];
                    if d > -border {
                        let g = (1.0 - d.max(0.0) / glow_r).clamp(0.0, 1.0);
                        let ga = g * g * 0.48;
                        if ga > 0.001 {
                            blend(dst, GLOW, ga);
                        }
                    }
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        blend(dst, BODY, cov * 0.94);
                        let cov_in = (0.5 - (d + border)).clamp(0.0, 1.0);
                        let ba = (cov - cov_in).max(0.0);
                        if ba > 0.0 {
                            blend(dst, BORDER, ba * 0.92);
                        }
                    }
                }
            }
        }

        fn draw_listening(&mut self, t: f32, levels: &[f32; 5]) {
            let (w, h, s) = (self.w as usize, self.h as usize, self.scale);
            let left = MARGIN * s;
            let cy = (MARGIN + PILL_H * 0.5) * s;

            // Pulsing red dot.
            let pulse = 0.5 + 0.5 * (t * 6.5).sin();
            circle(
                &mut self.canvas,
                w,
                h,
                left + 24.0 * s,
                cy,
                (3.7 + 0.7 * pulse) * s,
                BLOOD,
                0.85 + 0.15 * pulse,
            );

            // Label.
            let mask = &self.masks.listening;
            text(
                &mut self.canvas,
                w,
                h,
                mask,
                left + 36.0 * s,
                cy - mask.h as f32 * 0.5,
                TEXT,
                0.96,
            );

            // Live wave: five rounded bars driven by the microphone levels.
            let bar_w = 4.5 * s;
            let gap = 4.5 * s;
            let area = 5.0 * bar_w + 4.0 * gap;
            let x0 = left + PILL_W * s - 22.0 * s - area;
            for i in 0..5 {
                let lvl = levels[i].clamp(0.0, 1.0);
                // Taller with sound; a faint idle ripple keeps the wave alive when the room is quiet.
                let ripple = 1.6 * (t * 4.2 + i as f32 * 0.9).sin() * s;
                let bh = (8.0 + lvl * 16.5) * s + ripple;
                let bx = x0 + i as f32 * (bar_w + gap) + bar_w * 0.5;
                bar(
                    &mut self.canvas,
                    w,
                    h,
                    bx,
                    cy,
                    bar_w * 0.5,
                    (bh * 0.5).max(bar_w * 0.5),
                    HOT,
                    DEEP,
                );
            }
        }

        fn draw_transcribing(&mut self, t: f32) {
            let (w, h, s) = (self.w as usize, self.h as usize, self.scale);
            let left = MARGIN * s;
            let cy = (MARGIN + PILL_H * 0.5) * s;

            // Spinning ring.
            spinner(
                &mut self.canvas,
                w,
                h,
                left + 24.0 * s,
                cy,
                6.2 * s,
                2.1 * s,
                TRACK,
                BLOOD,
                t * 6.6,
                4.3,
            );

            // Label with three animated dots.
            let mask = &self.masks.transcribing;
            let tx = left + 38.0 * s;
            let ty = cy - mask.h as f32 * 0.5;
            text(&mut self.canvas, w, h, mask, tx, ty, TEXT, 0.96);
            let dots_x = tx + mask.w as f32 + 2.0 * s;
            let dots_y = cy + mask.h as f32 * 0.30;
            let n = ((t * 3.2) as usize) % 4;
            for i in 0..3 {
                let a = if i < n { 0.95 } else { 0.25 };
                circle(
                    &mut self.canvas,
                    w,
                    h,
                    dots_x + i as f32 * 5.5 * s,
                    dots_y,
                    1.55 * s,
                    BLOOD,
                    a,
                );
            }
        }

        fn present(&mut self) {
            unsafe {
                let dst = std::slice::from_raw_parts_mut(self.bits, self.out.len());
                dst.copy_from_slice(&self.out);

                let s = self.scale;
                let mut work = RECT::default();
                let _ = SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    Some(&mut work as *mut RECT as *mut c_void),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                );
                let x = work.left + ((work.right - work.left) - self.w) / 2;
                let y = work.bottom
                    - (GAP * s).round() as i32
                    - (MARGIN * s).round() as i32
                    - (PILL_H * s).round() as i32;

                let pt_dst = POINT { x, y };
                let size = SIZE {
                    cx: self.w,
                    cy: self.h,
                };
                let pt_src = POINT { x: 0, y: 0 };
                let blendf = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let screen = GetDC(None);
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    Some(screen),
                    Some(&pt_dst as *const POINT),
                    Some(&size as *const SIZE),
                    Some(self.mem_dc),
                    Some(&pt_src as *const POINT),
                    COLORREF(0),
                    Some(&blendf as *const BLENDFUNCTION),
                    ULW_ALPHA,
                );
                ReleaseDC(None, screen);
                if !self.shown {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNA);
                    self.shown = true;
                }
            }
        }

        fn hide(&mut self) {
            if self.shown {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.shown = false;
            }
        }
    }

    #[inline]
    fn blend(dst: &mut [f32; 4], c: Rgb, a: f32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let k = 1.0 - a;
        dst[0] = c.0 * a + dst[0] * k;
        dst[1] = c.1 * a + dst[1] * k;
        dst[2] = c.2 * a + dst[2] * k;
        dst[3] = a + dst[3] * k;
    }

    #[inline]
    fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
        (
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
        )
    }

    #[inline]
    fn sd_round_rect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
        let qx = (x - cx).abs() - (hw - r);
        let qy = (y - cy).abs() - (hh - r);
        let ax = qx.max(0.0);
        let ay = qy.max(0.0);
        (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn circle(
        canvas: &mut [[f32; 4]],
        w: usize,
        h: usize,
        cx: f32,
        cy: f32,
        radius: f32,
        color: Rgb,
        alpha: f32,
    ) {
        let x0 = ((cx - radius - 1.5).floor().max(0.0)) as usize;
        let y0 = ((cy - radius - 1.5).floor().max(0.0)) as usize;
        let x1 = (((cx + radius + 1.5).ceil()) as i32).min(w as i32 - 1);
        let y1 = (((cy + radius + 1.5).ceil()) as i32).min(h as i32 - 1);
        if x1 < 0 || y1 < 0 {
            return;
        }
        for py in y0..=y1 as usize {
            for px in x0..=x1 as usize {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt() - radius;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    blend(&mut canvas[py * w + px], color, cov * alpha);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar(
        canvas: &mut [[f32; 4]],
        w: usize,
        h: usize,
        cx: f32,
        cy: f32,
        hw: f32,
        hh: f32,
        top: Rgb,
        bottom: Rgb,
    ) {
        let r = hw.min(hh);
        let x0 = ((cx - hw - 1.5).floor().max(0.0)) as i32;
        let y0 = ((cy - hh - 1.5).floor().max(0.0)) as i32;
        let x1 = (((cx + hw + 1.5).ceil()) as i32).min(w as i32 - 1);
        let y1 = (((cy + hh + 1.5).ceil()) as i32).min(h as i32 - 1);
        if x1 < x0 || y1 < y0 || x1 < 0 || y1 < 0 {
            return;
        }
        for py in y0.max(0)..=y1 {
            for px in x0.max(0)..=x1 {
                let x = px as f32 + 0.5;
                let y = py as f32 + 0.5;
                let d = sd_round_rect(x, y, cx, cy, hw, hh, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let v = ((y - (cy - hh)) / (2.0 * hh)).clamp(0.0, 1.0);
                    blend(&mut canvas[py as usize * w + px as usize], mix(top, bottom, v), cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spinner(
        canvas: &mut [[f32; 4]],
        w: usize,
        h: usize,
        cx: f32,
        cy: f32,
        radius: f32,
        thick: f32,
        track: Rgb,
        arc: Rgb,
        a0: f32,
        sweep: f32,
    ) {
        let tau = std::f32::consts::TAU;
        let outer = radius + thick * 0.5 + 1.5;
        let x0 = ((cx - outer).floor().max(0.0)) as i32;
        let y0 = ((cy - outer).floor().max(0.0)) as i32;
        let x1 = (((cx + outer).ceil()) as i32).min(w as i32 - 1);
        let y1 = (((cy + outer).ceil()) as i32).min(h as i32 - 1);
        if x1 < 0 || y1 < 0 {
            return;
        }
        for py in y0.max(0)..=y1 {
            for px in x0.max(0)..=x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let d = (dist - radius).abs() - thick * 0.5;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let dst = &mut canvas[py as usize * w + px as usize];
                blend(dst, track, cov * 0.85);
                let ang = dy.atan2(dx);
                let da = (ang - a0).rem_euclid(tau);
                let signed = if da <= sweep {
                    -(da.min(sweep - da) * dist)
                } else {
                    ((da - sweep).min(tau - da)) * dist
                };
                let acov = (0.5 - signed).clamp(0.0, 1.0);
                if acov > 0.0 {
                    blend(dst, arc, cov * acov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        canvas: &mut [[f32; 4]],
        w: usize,
        h: usize,
        mask: &TextMask,
        x: f32,
        y: f32,
        color: Rgb,
        alpha: f32,
    ) {
        let ox = x.round() as i32;
        let oy = y.round() as i32;
        for row in 0..mask.h {
            let py = oy + row as i32;
            if py < 0 || py >= h as i32 {
                continue;
            }
            for col in 0..mask.w {
                let c = mask.cov[row * mask.w + col];
                if c == 0 {
                    continue;
                }
                let px = ox + col as i32;
                if px < 0 || px >= w as i32 {
                    continue;
                }
                blend(
                    &mut canvas[py as usize * w + px as usize],
                    color,
                    (c as f32 / 255.0) * alpha,
                );
            }
        }
    }
}
