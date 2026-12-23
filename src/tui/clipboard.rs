//! The clipboard, behind a trait so that tests need no display.

use std::sync::{Mutex, PoisonError};

/// An image as a clipboard gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub trait Clipboard: Send + Sync {
    /// The text it holds, `None` for none.
    fn text(&self) -> Result<Option<String>, String>;
    fn set_text(&self, text: String) -> Result<(), String>;
    /// The image it holds, `None` for none. Slow: a 4K screen is 33 MB, so
    /// call it from a blocking task.
    fn image(&self) -> Result<Option<Pixels>, String>;
}

/// The system's clipboard.
#[derive(Default)]
pub struct SystemClipboard {
    /// For text, opened on first use and kept open: opening one per copy is
    /// slow on Linux, and on X11 and Wayland the copied text lives only as
    /// long as the handle that set it.
    handle: Mutex<Option<arboard::Clipboard>>,
}

impl SystemClipboard {
    fn with<T>(
        &self,
        run: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, arboard::Error> {
        let mut handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        let handle = match &mut *handle {
            Some(handle) => handle,
            none => none.insert(arboard::Clipboard::new()?),
        };
        run(handle)
    }
}

impl Clipboard for SystemClipboard {
    fn text(&self) -> Result<Option<String>, String> {
        found(self.with(arboard::Clipboard::get_text)).map(|text| text.filter(|t| !t.is_empty()))
    }

    fn set_text(&self, text: String) -> Result<(), String> {
        self.with(|handle| handle.set_text(text))
            .map_err(|e| e.to_string())
    }

    fn image(&self) -> Result<Option<Pixels>, String> {
        // A handle of its own: reading must not hold up the interface.
        let image = found(arboard::Clipboard::new().and_then(|mut c| c.get_image()))?;
        image
            .map(|image| {
                Ok(Pixels {
                    width: u32::try_from(image.width).map_err(|e| e.to_string())?,
                    height: u32::try_from(image.height).map_err(|e| e.to_string())?,
                    rgba: image.bytes.into_owned(),
                })
            })
            .transpose()
    }
}

/// An empty clipboard, or one that holds something else, is not an error.
fn found<T>(result: Result<T, arboard::Error>) -> Result<Option<T>, String> {
    match result {
        Ok(content) => Ok(Some(content)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Added to a clipboard message in a remote shell, whose clipboard is not the
/// one of the screen in front of the user.
pub fn remote_hint() -> &'static str {
    let remote = ["SSH_CONNECTION", "SSH_TTY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    if remote {
        " Over SSH this is the clipboard of the remote machine: copy the image there, then \
         /attach it."
    } else {
        ""
    }
}
