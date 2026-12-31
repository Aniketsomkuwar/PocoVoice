//! Insert the transcript into the focused application: clipboard + Ctrl+V
//! (restoring the previous clipboard text afterwards) or direct typing.

use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::thread;
use std::time::Duration;

pub struct Paster {
    enigo: Enigo,
    restore_clipboard: bool,
    paste_delay_ms: u64,
}

impl Paster {
    pub fn new(restore_clipboard: bool, paste_delay_ms: u64) -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| format!("cannot initialize keyboard input simulation: {e}"))?;
        Ok(Self {
            enigo,
            restore_clipboard,
            paste_delay_ms,
        })
    }

    /// Put `text` on the clipboard and send Ctrl+V.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        let mut clipboard = Clipboard::new().map_err(|e| format!("clipboard unavailable: {e}"))?;
        let previous = if self.restore_clipboard {
            clipboard.get_text().ok()
        } else {
            None
        };
        clipboard
            .set_text(text.to_string())
            .map_err(|e| format!("cannot write to the clipboard: {e}"))?;

        if self.paste_delay_ms > 0 {
            thread::sleep(Duration::from_millis(self.paste_delay_ms));
        }
        self.enigo
            .key(Key::Control, Direction::Press)
            .map_err(|e| format!("cannot press Ctrl: {e}"))?;
        let result = self
            .enigo
            .key(Key::Unicode('v'), Direction::Click)
            .map_err(|e| format!("cannot send Ctrl+V: {e}"));
        let _ = self.enigo.key(Key::Control, Direction::Release);
        result?;

        if let Some(prev) = previous {
            let delay = self.paste_delay_ms.max(50) + 450;
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(delay));
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
            });
        }
        Ok(())
    }

    /// Type the text directly (Unicode injection, works regardless of layout).
    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        self.enigo
            .text(text)
            .map_err(|e| format!("cannot type the text: {e}"))
    }
}
