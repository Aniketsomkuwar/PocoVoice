//! Global keyboard listener (rdev): record hotkey, cycle-model hotkey, Esc cancel.

use rdev::{listen, EventType, Key};
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEvent {
    /// Record hotkey pressed (combo just became complete).
    Press,
    /// Record hotkey (or a required modifier) released.
    Release,
    /// Escape pressed: discard the current recording.
    Cancel,
    /// Switch to the next installed model.
    Cycle,
    /// Quit the app (Ctrl+C).
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Hotkey {
    /// Parse specs like `ctrl+space`, `alt+space`, `ctrl+shift+space`, `f9`,
    /// `ctrl+alt+m`.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let parts: Vec<&str> = spec
            .split('+')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            return Err("empty hotkey".to_string());
        }
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut meta = false;
        let mut key: Option<Key> = None;

        for (idx, part) in parts.iter().enumerate() {
            let lower = part.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" | "option" | "opt" => alt = true,
                "shift" => shift = true,
                "meta" | "win" | "super" | "cmd" | "command" => meta = true,
                _ => {
                    if idx + 1 != parts.len() {
                        return Err(format!(
                            "unknown modifier '{part}' in hotkey '{spec}'"
                        ));
                    }
                    key = Some(
                        parse_key(&lower)
                            .ok_or_else(|| format!("unknown key '{part}' in hotkey '{spec}'"))?,
                    );
                }
            }
        }
        let key = key.ok_or_else(|| {
            format!("hotkey '{spec}' needs a non-modifier key, e.g. ctrl+space")
        })?;
        Ok(Self {
            key,
            ctrl,
            alt,
            shift,
            meta,
        })
    }

    fn modifiers_ok(&self, m: &ModState) -> bool {
        m.ctrl() == self.ctrl && m.alt() == self.alt && m.shift() == self.shift && m.meta() == self.meta
    }
}

fn parse_key(s: &str) -> Option<Key> {
    let key = match s {
        "space" | "spacebar" => Key::Space,
        "enter" | "return" => Key::Return,
        "tab" => Key::Tab,
        "esc" | "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "insert" | "ins" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "pgup" => Key::PageUp,
        "pagedown" | "pgdn" => Key::PageDown,
        "up" | "uparrow" => Key::UpArrow,
        "down" | "downarrow" => Key::DownArrow,
        "left" | "leftarrow" => Key::LeftArrow,
        "right" | "rightarrow" => Key::RightArrow,
        "`" | "backquote" => Key::BackQuote,
        "-" | "minus" => Key::Minus,
        "=" | "equal" => Key::Equal,
        "[" | "leftbracket" => Key::LeftBracket,
        "]" | "rightbracket" => Key::RightBracket,
        "\\" | "backslash" => Key::BackSlash,
        ";" | "semicolon" => Key::SemiColon,
        "'" | "quote" => Key::Quote,
        "," | "comma" => Key::Comma,
        "." | "dot" | "period" => Key::Dot,
        "/" | "slash" => Key::Slash,
        "capslock" | "caps" => Key::CapsLock,
        _ => {
            if let Some(rest) = s.strip_prefix('f') {
                if let Ok(n) = rest.parse::<u8>() {
                    return match n {
                        1 => Some(Key::F1),
                        2 => Some(Key::F2),
                        3 => Some(Key::F3),
                        4 => Some(Key::F4),
                        5 => Some(Key::F5),
                        6 => Some(Key::F6),
                        7 => Some(Key::F7),
                        8 => Some(Key::F8),
                        9 => Some(Key::F9),
                        10 => Some(Key::F10),
                        11 => Some(Key::F11),
                        12 => Some(Key::F12),
                        _ => None,
                    };
                }
            }
            let mut chars = s.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            match c {
                'a' => Key::KeyA,
                'b' => Key::KeyB,
                'c' => Key::KeyC,
                'd' => Key::KeyD,
                'e' => Key::KeyE,
                'f' => Key::KeyF,
                'g' => Key::KeyG,
                'h' => Key::KeyH,
                'i' => Key::KeyI,
                'j' => Key::KeyJ,
                'k' => Key::KeyK,
                'l' => Key::KeyL,
                'm' => Key::KeyM,
                'n' => Key::KeyN,
                'o' => Key::KeyO,
                'p' => Key::KeyP,
                'q' => Key::KeyQ,
                'r' => Key::KeyR,
                's' => Key::KeyS,
                't' => Key::KeyT,
                'u' => Key::KeyU,
                'v' => Key::KeyV,
                'w' => Key::KeyW,
                'x' => Key::KeyX,
                'y' => Key::KeyY,
                'z' => Key::KeyZ,
                '0' => Key::Num0,
                '1' => Key::Num1,
                '2' => Key::Num2,
                '3' => Key::Num3,
                '4' => Key::Num4,
                '5' => Key::Num5,
                '6' => Key::Num6,
                '7' => Key::Num7,
                '8' => Key::Num8,
                '9' => Key::Num9,
                _ => return None,
            }
        }
    };
    Some(key)
}

#[derive(Default)]
struct ModState {
    ctrl_l: bool,
    ctrl_r: bool,
    shift_l: bool,
    shift_r: bool,
    alt: bool,
    alt_gr: bool,
    meta_l: bool,
    meta_r: bool,
}

impl ModState {
    fn ctrl(&self) -> bool {
        self.ctrl_l || self.ctrl_r
    }
    fn shift(&self) -> bool {
        self.shift_l || self.shift_r
    }
    fn alt(&self) -> bool {
        self.alt || self.alt_gr
    }
    fn meta(&self) -> bool {
        self.meta_l || self.meta_r
    }
    fn set(&mut self, key: Key, down: bool) {
        match key {
            Key::ControlLeft => self.ctrl_l = down,
            Key::ControlRight => self.ctrl_r = down,
            Key::ShiftLeft => self.shift_l = down,
            Key::ShiftRight => self.shift_r = down,
            Key::Alt => self.alt = down,
            Key::AltGr => self.alt_gr = down,
            Key::MetaLeft => self.meta_l = down,
            Key::MetaRight => self.meta_r = down,
            _ => {}
        }
    }
}

/// Spawn the global keyboard listener thread. The thread lives as long as the
/// process (rdev's `listen` blocks forever).
pub fn spawn_listener(trigger: Hotkey, cycle: Option<Hotkey>, tx: Sender<ControlEvent>) {
    thread::spawn(move || {
        let tx_quit = tx.clone();
        let mut mods = ModState::default();
        let mut trigger_active = false;
        let mut cycle_active = false;

        let result = listen(move |event| match event.event_type {
            EventType::KeyPress(key) => {
                if key == Key::Escape {
                    let _ = tx.send(ControlEvent::Cancel);
                }
                mods.set(key, true);
                if !trigger_active && key == trigger.key && trigger.modifiers_ok(&mods) {
                    trigger_active = true;
                    let _ = tx.send(ControlEvent::Press);
                }
                if let Some(c) = cycle {
                    if !cycle_active && key == c.key && c.modifiers_ok(&mods) {
                        cycle_active = true;
                        let _ = tx.send(ControlEvent::Cycle);
                    }
                }
            }
            EventType::KeyRelease(key) => {
                let was_trigger_key = key == trigger.key;
                mods.set(key, false);
                if trigger_active && (was_trigger_key || !trigger.modifiers_ok(&mods)) {
                    trigger_active = false;
                    let _ = tx.send(ControlEvent::Release);
                }
                if cycle_active {
                    let c = cycle.unwrap();
                    if key == c.key || !c.modifiers_ok(&mods) {
                        cycle_active = false;
                    }
                }
            }
            _ => {}
        });

        if let Err(e) = result {
            eprintln!("global hotkey listener stopped: {e:?}");
            let _ = tx_quit.send(ControlEvent::Quit);
        }
    });
}
